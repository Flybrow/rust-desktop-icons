use super::{
    code,
    guard::{lock, on, text},
    news,
};
use crate::player::{engine::Tell, orders::News, pane::Pane};
use std::{
    cell::{Cell, RefCell},
    path::Path,
    rc::Rc,
};
use webview2_com::{
    AcceleratorKeyPressedEventHandler, CoreWebView2EnvironmentOptions, CreateCoreWebView2ControllerCompletedHandler,
    CreateCoreWebView2EnvironmentCompletedHandler, Microsoft::Web::WebView2::Win32::*, ProcessFailedEventHandler,
    WebMessageReceivedEventHandler, WebResourceRequestedEventHandler,
};
use windows::{
    Win32::{
        Foundation::RECT,
        UI::{
            Input::KeyboardAndMouse::{VK_ESCAPE, VK_F11},
            Shell::SHCreateMemStream,
        },
    },
    core::*,
};

const HOME: &str = "https://app.rdi.desktop/";
const OLDEST: &str = "120.0.2210.55";
const SWITCHES: &str = "--autoplay-policy=no-user-gesture-required \
    --enable-features=NetworkServiceInProcess2 --disable-features=AudioServiceOutOfProcess \
    --mse-video-buffer-size-limit-mb=32 --mse-audio-buffer-size-limit-mb=4 --disk-cache-size=33554432";
const FATAL: [COREWEBVIEW2_PROCESS_FAILED_KIND; 3] = [
    COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED,
    COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED,
    COREWEBVIEW2_PROCESS_FAILED_KIND_FRAME_RENDER_PROCESS_EXITED,
];
const SOFT: &str = " --disable-gpu --in-process-gpu";

type View = (ICoreWebView2Controller, ICoreWebView2);

pub(super) struct Live {
    pub pane: Pane,
    pub tell: Tell,
    pub view: RefCell<Option<View>>,
    pub ready: Cell<bool>,
    pub play: Cell<bool>,
    pub sound: Cell<(f32, bool)>,
    pub again: Cell<bool>,
    from: Cell<f64>,
    begun: Cell<bool>,
    html: String,
}

impl Live {
    pub fn new(pane: Pane, tell: Tell, html: String) -> Self {
        let (play, sound) = (Cell::new(true), Cell::new((0., true)));
        Self {
            pane,
            tell,
            view: RefCell::default(),
            ready: Cell::new(false),
            play,
            sound,
            again: Cell::default(),
            from: Cell::default(),
            begun: Cell::default(),
            html,
        }
    }

    pub fn view(&self) -> Option<View> {
        self.view.borrow().clone()
    }

    fn failed(&self, e: &Error) {
        (self.tell)(News::Unreachable(code(e)));
    }

    pub fn start(self: &Rc<Self>, folder: &Path, soft: bool) -> Result<()> {
        let opts = CoreWebView2EnvironmentOptions::default();
        unsafe {
            opts.set_additional_browser_arguments(format!("{SWITCHES}{}", if soft { SOFT } else { "" }));
            opts.set_target_compatible_browser_version(OLDEST.into());
        }
        let weak = Rc::downgrade(self);
        let made = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |ok, env| {
            if let Some(live) = weak.upgrade() {
                ok.and_then(|_| live.environment(env.ok_or_else(Error::empty)?)).unwrap_or_else(|e| live.failed(&e));
            }
            Ok(())
        }));
        unsafe {
            CreateCoreWebView2EnvironmentWithOptions(None, &HSTRING::from(folder), &ICoreWebView2EnvironmentOptions::from(opts), &made)?
        };
        let weak = Rc::downgrade(self);
        self.pane.changed(move || _ = weak.upgrade().map(|l| l.fit()));
        Ok(())
    }

    fn environment(self: &Rc<Self>, env: ICoreWebView2Environment) -> Result<()> {
        let (weak, from) = (Rc::downgrade(self), env.clone());
        let made = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |ok, ctl| {
            match (weak.upgrade(), ctl) {
                (Some(live), Some(ctl)) => live.controller(&from, ctl).unwrap_or_else(|e| live.failed(&e)),
                (Some(live), None) => live.failed(&ok.err().unwrap_or_else(Error::empty)),
                (None, Some(ctl)) => unsafe { ctl.Close()? },
                _ => {}
            }
            Ok(())
        }));
        unsafe { env.CreateCoreWebView2Controller(self.pane.hwnd(), &made) }
    }

    fn controller(self: &Rc<Self>, env: &ICoreWebView2Environment, ctl: ICoreWebView2Controller) -> Result<()> {
        unsafe {
            let web = ctl.CoreWebView2()?;
            *self.view.borrow_mut() = Some((ctl.clone(), web.clone()));
            lock(&web, HOME)?;
            ctl.cast::<ICoreWebView2Controller2>()?.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR { A: 255, R: 0, G: 0, B: 0 })?;
            ctl.cast::<ICoreWebView2Controller4>()?.SetAllowExternalDrop(false)?;
            ctl.SetIsVisible(true)?;
            self.fit();
            self.serve(env, &web)?;
            self.listen(&web)?;
            self.keys(&ctl)?;
            web.Navigate(&HSTRING::from(HOME))
        }
    }

    unsafe fn serve(&self, env: &ICoreWebView2Environment, web: &ICoreWebView2) -> Result<()> {
        let (env, html) = (env.clone(), self.html.clone());
        let give = move |a: ICoreWebView2WebResourceRequestedEventArgs| {
            let body = SHCreateMemStream(Some(html.as_bytes()));
            a.SetResponse(&env.CreateWebResourceResponse(body.as_ref(), 200, w!("OK"), w!("Content-Type: text/html; charset=utf-8"))?)
        };
        web.AddWebResourceRequestedFilter(&HSTRING::from(format!("{HOME}*")), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)?;
        web.add_WebResourceRequested(&WebResourceRequestedEventHandler::create(on(give)), &mut 0)
    }

    unsafe fn listen(self: &Rc<Self>, web: &ICoreWebView2) -> Result<()> {
        let (heard, broken) = (Rc::downgrade(self), Rc::downgrade(self));
        let hear = move |a: ICoreWebView2WebMessageReceivedEventArgs| {
            let Some(live) = heard.upgrade() else { return Ok(()) };
            if text(|s| a.Source(s))? == HOME {
                live.heard(&text(|s| a.TryGetWebMessageAsString(s))?);
            }
            Ok(())
        };
        let fail = move |a: ICoreWebView2ProcessFailedEventArgs| {
            let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND_UTILITY_PROCESS_EXITED;
            a.ProcessFailedKind(&mut kind)?;
            if let (true, Some(live)) = (FATAL.contains(&kind), broken.upgrade()) {
                (live.tell)(News::Unreachable("crash".into()));
            }
            Ok(())
        };
        web.add_WebMessageReceived(&WebMessageReceivedEventHandler::create(on(hear)), &mut 0)?;
        web.add_ProcessFailed(&ProcessFailedEventHandler::create(on(fail)), &mut 0)
    }

    unsafe fn keys(self: &Rc<Self>, ctl: &ICoreWebView2Controller) -> Result<()> {
        let weak = Rc::downgrade(self);
        let press = move |a: ICoreWebView2AcceleratorKeyPressedEventArgs| {
            let (mut kind, mut key) = (COREWEBVIEW2_KEY_EVENT_KIND_KEY_UP, 0);
            a.KeyEventKind(&mut kind)?;
            a.VirtualKey(&mut key)?;
            let ours = [VK_ESCAPE, VK_F11].iter().any(|k| k.0 as u32 == key);
            if let (true, true, Some(live)) = (kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN, ours, weak.upgrade()) {
                (live.tell)(News::Key(key as u16));
            }
            Ok(())
        };
        ctl.add_AcceleratorKeyPressed(&AcceleratorKeyPressedEventHandler::create(on(press)), &mut 0)
    }

    pub fn fit(&self) {
        let Some((ctl, _)) = self.view() else { return };
        let (w, h) = self.pane.size();
        let _ = unsafe { ctl.SetBounds(RECT { left: 0, top: 0, right: w, bottom: h }) };
        let _ = unsafe { ctl.NotifyParentWindowPositionChanged() };
    }

    fn heard(&self, s: &str) {
        match s {
            "ready" => {
                self.ready.set(true);
                self.pane.show(true);
                self.send_sound();
                self.send_play();
            }
            "ended" if self.again.get() => {
                self.seek(0.);
                self.send_play();
            }
            "settled" => {
                let low = |w: ICoreWebView2_19| unsafe { w.SetMemoryUsageTargetLevel(COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW) };
                let _ = self.view().map(|(_, web)| web.cast().and_then(low));
            }
            _ => {
                self.begun.set(self.begun.get() || s == "playing");
                let _ = news(s).map(|n| (self.tell)(n));
            }
        }
    }

    pub fn say(&self, json: String) {
        if let Some((_, web)) = self.view().filter(|_| self.ready.get()) {
            let _ = unsafe { web.PostWebMessageAsJson(&HSTRING::from(json)) };
        }
    }

    pub fn seek(&self, to: f64) {
        let to = if to.is_finite() { to.max(0.) } else { 0. };
        if self.begun.get() {
            self.say(format!("[\"seek\",{to}]"));
        } else {
            self.from.set(to);
        }
    }

    pub fn send_play(&self) {
        let (on, begun) = (self.play.get(), self.begun.get());
        if self.ready.get() && on && !begun {
            self.begun.set(true);
            if self.from.get() > 0. {
                self.seek(self.from.get());
            }
        }
        self.say(format!(
            "[\"{}\"]",
            match on {
                true => "play",
                false if begun => "pause",
                false => "rest",
            }
        ));
    }

    pub fn send_sound(&self) {
        let (volume, muted) = self.sound.get();
        self.say(format!("[\"sound\",{volume},{muted}]"));
    }
}

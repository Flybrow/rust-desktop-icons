use webview2_com::{
    BasicAuthenticationRequestedEventHandler, ClientCertificateRequestedEventHandler, DownloadStartingEventHandler,
    LaunchingExternalUriSchemeEventHandler, Microsoft::Web::WebView2::Win32::*, NavigationStartingEventHandler,
    NewWindowRequestedEventHandler, PermissionRequestedEventHandler, take_pwstr,
};
use windows::{
    Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
    core::*,
};

type Handler<S, A> = Box<dyn FnMut(Option<S>, Option<A>) -> Result<()>>;

pub(super) fn on<S, A: 'static>(mut f: impl FnMut(A) -> Result<()> + 'static) -> Handler<S, A> {
    Box::new(move |_, args| args.map_or(Ok(()), &mut f))
}

pub(super) fn text(get: impl FnOnce(*mut PWSTR) -> Result<()>) -> Result<String> {
    let mut s = PWSTR::null();
    get(&mut s)?;
    Ok(take_pwstr(s))
}

fn yes(get: impl FnOnce(*mut BOOL) -> Result<()>) -> bool {
    let mut b = BOOL(0);
    get(&mut b).is_ok() && b.as_bool()
}

fn is_page(uri: &str) -> bool {
    uri.split_once("://").is_some_and(|(s, rest)| (s.eq_ignore_ascii_case("https") || s.eq_ignore_ascii_case("http")) && !rest.is_empty())
}

fn browse(uri: &str) {
    if !is_page(uri) {
        return;
    }
    #[cfg(debug_assertions)]
    if let Some(file) = std::env::var_os("RDI_BROWSE") {
        let _ = std::fs::write(file, uri);
        return;
    }
    unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(uri), None, None, SW_SHOWNORMAL) };
}

fn settle(set: &ICoreWebView2Settings) -> Result<()> {
    unsafe {
        set.SetAreDefaultContextMenusEnabled(false)?;
        set.SetAreDevToolsEnabled(false)?;
        set.SetAreDefaultScriptDialogsEnabled(false)?;
        set.SetAreHostObjectsAllowed(false)?;
        set.SetIsBuiltInErrorPageEnabled(false)?;
        set.SetIsStatusBarEnabled(false)?;
        set.SetIsZoomControlEnabled(false)?;
        set.cast::<ICoreWebView2Settings3>()?.SetAreBrowserAcceleratorKeysEnabled(false)?;
        let keep = set.cast::<ICoreWebView2Settings4>()?;
        keep.SetIsGeneralAutofillEnabled(false)?;
        keep.SetIsPasswordAutosaveEnabled(false)?;
        set.cast::<ICoreWebView2Settings5>()?.SetIsPinchZoomEnabled(false)?;
        set.cast::<ICoreWebView2Settings6>()?.SetIsSwipeNavigationEnabled(false)
    }
}

pub(super) fn lock(web: &ICoreWebView2, home: &str) -> Result<()> {
    let (mut t, home) = (0, home.to_string());
    unsafe {
        settle(&web.Settings()?)?;
        let leave = move |a: ICoreWebView2NavigationStartingEventArgs| {
            let uri = text(|s| a.Uri(s))?;
            if uri != home {
                a.SetCancel(true)?;
                if yes(|b| a.IsUserInitiated(b)) {
                    browse(&uri);
                }
            }
            Ok(())
        };
        web.add_NavigationStarting(&NavigationStartingEventHandler::create(on(leave)), &mut t)?;
        let window = |a: ICoreWebView2NewWindowRequestedEventArgs| {
            a.SetHandled(true)?;
            if yes(|b| a.IsUserInitiated(b)) {
                browse(&text(|s| a.Uri(s))?);
            }
            Ok(())
        };
        web.add_NewWindowRequested(&NewWindowRequestedEventHandler::create(on(window)), &mut t)?;
        let ask = |a: ICoreWebView2PermissionRequestedEventArgs| {
            let mut kind = COREWEBVIEW2_PERMISSION_KIND_UNKNOWN_PERMISSION;
            a.PermissionKind(&mut kind)?;
            let play = kind == COREWEBVIEW2_PERMISSION_KIND_AUTOPLAY;
            a.SetState(if play { COREWEBVIEW2_PERMISSION_STATE_ALLOW } else { COREWEBVIEW2_PERMISSION_STATE_DENY })
        };
        web.add_PermissionRequested(&PermissionRequestedEventHandler::create(on(ask)), &mut t)?;
        let download = |a: ICoreWebView2DownloadStartingEventArgs| {
            a.SetHandled(true)?;
            a.SetCancel(true)
        };
        web.cast::<ICoreWebView2_4>()?.add_DownloadStarting(&DownloadStartingEventHandler::create(on(download)), &mut t)?;
        let certificate = |a: ICoreWebView2ClientCertificateRequestedEventArgs| {
            a.SetHandled(true)?;
            a.SetCancel(true)
        };
        web.cast::<ICoreWebView2_5>()?
            .add_ClientCertificateRequested(&ClientCertificateRequestedEventHandler::create(on(certificate)), &mut t)?;
        let login = |a: ICoreWebView2BasicAuthenticationRequestedEventArgs| a.SetCancel(true);
        web.cast::<ICoreWebView2_10>()?
            .add_BasicAuthenticationRequested(&BasicAuthenticationRequestedEventHandler::create(on(login)), &mut t)?;
        let program = |a: ICoreWebView2LaunchingExternalUriSchemeEventArgs| a.SetCancel(true);
        web.cast::<ICoreWebView2_18>()?.add_LaunchingExternalUriScheme(&LaunchingExternalUriSchemeEventHandler::create(on(program)), &mut t)
    }
}

#[cfg(test)]
mod tests {
    use super::is_page;

    #[test]
    fn only_web_pages_go_to_the_browser() {
        assert!(is_page("https://www.youtube.com/watch?v=x") && is_page("HTTP://a.b/"));
        for bad in [
            "",
            "file:///C:/Windows/notepad.exe",
            "ms-settings:",
            "javascript:alert(1)",
            "https://",
            "C:\\a.exe",
            "mailto:a@b.c",
            "steam://run/1",
        ] {
            assert!(!is_page(bad), "{bad}");
        }
    }
}

use crate::{
    domain::system::Sys,
    win::{desktop_at, message_pos},
};
use std::{
    cell::Cell,
    path::{Path, PathBuf},
    rc::Rc,
};
use windows::{
    Win32::{
        Foundation::{COLORREF, DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, HWND, POINT, S_OK, SIZE},
        Graphics::Gdi::{DeleteObject, HBITMAP},
        System::{
            Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IDataObject},
            Ole::{DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE, IDropSource, IDropSource_Impl, IDropTarget},
            SystemServices::{MK_CONTROL, MK_LBUTTON, MK_RBUTTON, MODIFIERKEYS_FLAGS},
        },
        UI::Shell::*,
    },
    core::{BOOL, HRESULT, Result, implement},
};

const MK_ALT: u32 = 0x20;

pub struct DragImage {
    pub bitmap: HBITMAP,
    pub size: (i32, i32),
    pub offset: (i32, i32),
}

fn attach(data: &IDataObject, img: DragImage) {
    let shdi = SHDRAGIMAGE {
        sizeDragImage: SIZE { cx: img.size.0, cy: img.size.1 },
        ptOffset: POINT { x: img.offset.0, y: img.offset.1 },
        hbmpDragImage: img.bitmap,
        crColorKey: COLORREF(0xFFFF_FFFF),
    };
    let helper: Result<IDragSourceHelper2> = unsafe { CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER) };
    let r = helper.and_then(|h| unsafe {
        let _ = h.SetFlags(DSH_ALLOWDROPDESCRIPTIONTEXT.0 as u32);
        h.InitializeFromBitmap(&shdi, data)
    });
    if r.is_err() {
        let _ = unsafe { DeleteObject(img.bitmap.into()) };
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Landing {
    Explorer,
    Ours,
    Moves,
}

impl Landing {
    fn ours(self, keys: MODIFIERKEYS_FLAGS) -> bool {
        self == Landing::Ours || self == Landing::Moves && keys.0 & (MK_CONTROL.0 | MK_ALT) == 0
    }
}

fn taken(files: &[PathBuf], at: (i32, i32)) -> bool {
    let takes = |p: &Path| {
        Sys::of(p) == Some(Sys::RecycleBin)
            || super::to_the_bin(p)
            || super::holds_files(p)
            || files.iter().all(|f| super::document(f)) && super::launches(p)
    };
    files.iter().all(|f| Sys::of(f).is_none())
        && super::hide::Desk::open().and_then(|d| d.under(at)).is_some_and(|p| !files.contains(&p) && takes(&p))
}

#[implement(IDropSource)]
struct Source {
    desk: Landing,
    files: Vec<PathBuf>,
    landed: Rc<Cell<bool>>,
    over: Rc<Cell<bool>>,
    at: Rc<Cell<Option<(i32, i32)>>>,
}

pub struct Drag {
    pub landed: bool,
    pub over_desktop: bool,
    pub at: Option<(i32, i32)>,
}

impl IDropSource_Impl for Source_Impl {
    fn QueryContinueDrag(&self, escape: BOOL, keys: MODIFIERKEYS_FLAGS) -> HRESULT {
        if escape.as_bool() {
            return DRAGDROP_S_CANCEL;
        }
        if keys.0 & (MK_LBUTTON.0 | MK_RBUTTON.0) != 0 {
            return S_OK;
        }
        let at = message_pos();
        self.at.set(Some(at));
        self.over.set(desktop_at(at));
        if self.desk.ours(keys) && self.over.get() && !taken(&self.files, at) {
            self.landed.set(true);
            return DRAGDROP_S_CANCEL;
        }
        DRAGDROP_S_DROP
    }

    fn GiveFeedback(&self, _: DROPEFFECT) -> HRESULT {
        DRAGDROP_S_USEDEFAULTCURSORS
    }
}

pub fn drag_out(h: HWND, paths: &[PathBuf], image: Option<DragImage>, move_only: bool, desk: Landing) -> Drag {
    let Some(obj) = super::data::object(paths) else {
        if let Some(img) = image {
            let _ = unsafe { DeleteObject(img.bitmap.into()) };
        }
        return Drag { landed: false, over_desktop: false, at: None };
    };
    if let Some(img) = image {
        attach(&obj, img);
    }
    let effects = if move_only { DROPEFFECT_MOVE } else { DROPEFFECT_MOVE | DROPEFFECT_COPY | DROPEFFECT_LINK };
    let (landed, over, at) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(false)), Rc::new(Cell::new(None)));
    let source: IDropSource = Source { desk, files: paths.to_vec(), landed: landed.clone(), over: over.clone(), at: at.clone() }.into();
    let _ = unsafe { SHDoDragDrop(Some(h), &obj, &source, effects) };
    Drag { landed: landed.get(), over_desktop: over.get(), at: at.get() }
}

pub fn drop_target(p: &Path) -> Option<IDropTarget> {
    super::data::items(&[p.to_path_buf()], &BHID_SFUIObject)
}

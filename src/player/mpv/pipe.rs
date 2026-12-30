use std::{
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    sync::atomic::{AtomicU32, Ordering::Relaxed},
    time::{SystemTime, UNIX_EPOCH},
};
use windows::{
    Win32::{
        Foundation::*,
        Security::SECURITY_ATTRIBUTES,
        Storage::FileSystem::*,
        System::{IO::*, Pipes::*, Threading::*},
    },
    core::*,
};

const ROOM: u32 = 64 * 1024;
const WRITE_MS: u32 = 1000;

pub enum Heard {
    Bytes(usize),
    Quiet,
    Closed,
}

pub struct Pipe(pub(super) OwnedHandle);

pub fn raw(h: &OwnedHandle) -> HANDLE {
    HANDLE(h.as_raw_handle())
}

pub fn own(h: HANDLE) -> OwnedHandle {
    unsafe { OwnedHandle::from_raw_handle(h.0) }
}

impl Pipe {
    pub fn pair() -> Result<(Self, OwnedHandle)> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let name = HSTRING::from(format!(r"\\.\pipe\rdi.mpv.{}.{}.{now:x}", std::process::id(), NEXT.fetch_add(1, Relaxed)));
        let handed =
            SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, bInheritHandle: true.into(), ..Default::default() };
        let (open, kind) =
            (PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED | FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_TYPE_BYTE | PIPE_REJECT_REMOTE_CLIENTS);
        unsafe {
            let ours = CreateNamedPipeW(&name, open, kind, 1, ROOM, ROOM, 0, None);
            if ours == INVALID_HANDLE_VALUE {
                return Err(Error::from_thread());
            }
            let ours = Self(own(ours));
            let all = (GENERIC_READ | GENERIC_WRITE).0;
            Ok((ours, own(CreateFileW(&name, all, FILE_SHARE_NONE, Some(&handed), OPEN_EXISTING, FILE_FLAG_OVERLAPPED, None)?)))
        }
    }

    fn done(&self, ms: u32, start: impl FnOnce(HANDLE, *mut OVERLAPPED) -> Result<()>) -> Result<usize> {
        unsafe {
            let event = own(CreateEventW(None, true, false, None)?);
            let mut o = OVERLAPPED { hEvent: raw(&event), ..Default::default() };
            let (h, mut n) = (raw(&self.0), 0);
            start(h, &mut o).or_else(|e| if e.code() == ERROR_IO_PENDING.to_hresult() { Ok(()) } else { Err(e) })?;
            if WaitForSingleObject(raw(&event), ms) != WAIT_OBJECT_0 {
                let _ = CancelIoEx(h, Some(&o));
            }
            GetOverlappedResult(h, &o, &mut n, true)?;
            Ok(n as usize)
        }
    }

    pub fn read(&self, into: &mut [u8], ms: u32) -> Heard {
        match self.done(ms, |h, o| unsafe { ReadFile(h, Some(into), None, Some(o)) }) {
            Ok(n) => Heard::Bytes(n),
            Err(e) if e.code() == ERROR_OPERATION_ABORTED.to_hresult() => Heard::Quiet,
            Err(_) => Heard::Closed,
        }
    }

    pub fn write(&self, bytes: &[u8]) -> bool {
        self.done(WRITE_MS, |h, o| unsafe { WriteFile(h, Some(bytes), None, Some(o)) }).is_ok_and(|n| n == bytes.len())
    }
}

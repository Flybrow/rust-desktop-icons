use std::path::{Path, PathBuf};
use windows::{
    Win32::{
        Foundation::{CloseHandle, FILETIME, HANDLE},
        System::{
            ProcessStatus::{EnumProcesses, GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX},
            Threading::{
                GR_GDIOBJECTS, GR_USEROBJECTS, GetGuiResources, GetProcessHandleCount, GetProcessTimes, OpenProcess, PROCESS_NAME_WIN32,
                PROCESS_QUERY_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ, QueryFullProcessImageNameW,
            },
        },
    },
    core::{BOOL, PWSTR},
};

windows_core::link!("kernel32.dll" "system" fn QueryProcessCycleTime(process: HANDLE, cycles: *mut u64) -> BOOL);

#[derive(Clone, Copy, Debug, Default)]
pub struct Usage {
    pub gdi: u32,
    pub user: u32,
    pub handles: u32,
    pub private_mb: f64,
}

pub fn image(pid: u32) -> Option<PathBuf> {
    let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let (mut name, mut n) = ([0u16; 1024], 1024);
    let found = unsafe { QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(name.as_mut_ptr()), &mut n) };
    let _ = unsafe { CloseHandle(h) };
    found.ok().map(|_| PathBuf::from(String::from_utf16_lossy(&name[..n as usize])))
}

pub fn running(exe: &Path) -> usize {
    let (mut all, mut n) = (vec![0u32; 4096], 0);
    let _ = unsafe { EnumProcesses(all.as_mut_ptr(), size_of_val(&all[..]) as u32, &mut n) };
    all.truncate(n as usize / 4);
    all.into_iter().filter_map(image).filter(|p| p.as_os_str().eq_ignore_ascii_case(exe)).count()
}

pub fn cpu_ms(pid: u32) -> u64 {
    let Ok(h) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }) else { return 0 };
    let (mut a, mut b, mut k, mut u) = <(FILETIME, FILETIME, FILETIME, FILETIME)>::default();
    let _ = unsafe { GetProcessTimes(h, &mut a, &mut b, &mut k, &mut u) };
    let _ = unsafe { CloseHandle(h) };
    let t = |f: FILETIME| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) / 10_000;
    t(k) + t(u)
}

pub fn share(pid: u32, during: impl FnOnce()) -> f64 {
    let Ok(h) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }) else { return f64::MAX };
    let now = || {
        let mut c = 0;
        let _ = unsafe { QueryProcessCycleTime(h, &mut c) };
        (c, unsafe { std::arch::x86_64::_rdtsc() })
    };
    let from = now();
    during();
    let to = now();
    let _ = unsafe { CloseHandle(h) };
    (to.0 - from.0) as f64 * 100. / (to.1 - from.1) as f64
}

pub fn usage(pid: u32) -> Option<Usage> {
    let h = unsafe { OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, false, pid) }.ok()?;
    let mut handles = 0;
    let mut mem = PROCESS_MEMORY_COUNTERS_EX { cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32, ..Default::default() };
    unsafe {
        let _ = GetProcessHandleCount(h, &mut handles);
        let ok = GetProcessMemoryInfo(h, &mut mem as *mut _ as *mut PROCESS_MEMORY_COUNTERS, mem.cb).is_ok();
        let u = Usage {
            gdi: GetGuiResources(h, GR_GDIOBJECTS),
            user: GetGuiResources(h, GR_USEROBJECTS),
            handles,
            private_mb: mem.PrivateUsage as f64 / 1048576.0,
        };
        let _ = CloseHandle(h);
        ok.then_some(u)
    }
}

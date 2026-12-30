use super::pipe::{own, raw};
use std::{
    os::windows::io::OwnedHandle,
    path::{Path, PathBuf},
};
use windows::{
    Win32::{
        Foundation::*,
        System::{Diagnostics::Debug::*, JobObjects::*, Registry::*, Threading::*},
    },
    core::*,
};

const RUNTIME: [&str; 3] = ["msvcp140.dll", "vcruntime140.dll", "vcruntime140_1.dll"];
const BROWSER: PCWSTR = w!(r"SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}");

pub struct Running {
    process: OwnedHandle,
    job: OwnedHandle,
}

impl Running {
    pub fn stop(&self) {
        let _ = unsafe { TerminateJobObject(raw(&self.job), 1) };
    }

    pub fn ended(&self, ms: u32) -> Option<u32> {
        let mut code = 0;
        let over = unsafe { WaitForSingleObject(raw(&self.process), ms) } == WAIT_OBJECT_0;
        (over && unsafe { GetExitCodeProcess(raw(&self.process), &mut code) }.is_ok()).then_some(code)
    }
}

fn setting(root: HKEY, name: PCWSTR) -> Option<String> {
    let (mut text, mut size) = ([0u16; 512], 1024);
    let kind = RRF_RT_REG_SZ | RRF_SUBKEY_WOW6432KEY;
    unsafe { RegGetValueW(root, BROWSER, name, kind, None, Some(text.as_mut_ptr() as _), Some(&mut size)) }.ok().ok()?;
    Some(String::from_utf16_lossy(&text[..(size as usize / 2).saturating_sub(1)]))
}

fn browser() -> Option<PathBuf> {
    let at = |root| Some(PathBuf::from(setting(root, w!("location"))?).join(setting(root, w!("pv"))?));
    at(HKEY_LOCAL_MACHINE).or_else(|| at(HKEY_CURRENT_USER)).filter(|p| p.is_absolute())
}

pub fn dress(folder: &Path) {
    let missing: Vec<_> = RUNTIME.iter().filter(|n| !folder.join(n).exists()).collect();
    let Some(from) = (!missing.is_empty()).then(browser).flatten() else { return };
    for name in missing {
        let part = folder.join(format!("{name}.part"));
        let _ = std::fs::copy(from.join(name), &part).and_then(|_| std::fs::rename(&part, folder.join(name)));
    }
}

fn job() -> Result<OwnedHandle> {
    unsafe {
        let job = own(CreateJobObjectW(None, None)?);
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        SetInformationJobObject(raw(&job), JobObjectExtendedLimitInformation, &raw const limits as _, size_of_val(&limits) as u32)?;
        Ok(job)
    }
}

pub fn start(exe: &Path, args: &[String], handed: OwnedHandle) -> Result<Running> {
    let (job, folder) = (job()?, exe.parent().ok_or(E_INVALIDARG)?);
    let mut line: Vec<u16> = format!("\"{}\" {}\0", exe.display(), args.join(" ")).encode_utf16().collect();
    let (pipes, jobs, mut size) = ([raw(&handed)], [raw(&job)], 0);
    unsafe {
        let _ = InitializeProcThreadAttributeList(None, 2, None, &mut size);
        let mut room = vec![0usize; size.div_ceil(size_of::<usize>())];
        let list = LPPROC_THREAD_ATTRIBUTE_LIST(room.as_mut_ptr() as _);
        InitializeProcThreadAttributeList(Some(list), 2, None, &mut size)?;
        let given = |what: u32, of: &[HANDLE]| {
            UpdateProcThreadAttribute(list, 0, what as usize, Some(of.as_ptr() as _), size_of_val(of), None, None)
        };
        let mut info = STARTUPINFOEXW { lpAttributeList: list, ..Default::default() };
        info.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
        let (mut out, flags) = (PROCESS_INFORMATION::default(), EXTENDED_STARTUPINFO_PRESENT | CREATE_NO_WINDOW);
        let quiet = SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX);
        let made =
            given(PROC_THREAD_ATTRIBUTE_HANDLE_LIST, &pipes).and_then(|_| given(PROC_THREAD_ATTRIBUTE_JOB_LIST, &jobs)).and_then(|_| {
                let (exe, folder) = (HSTRING::from(exe), HSTRING::from(folder));
                CreateProcessW(&exe, Some(PWSTR(line.as_mut_ptr())), None, None, true, flags, None, &folder, &info.StartupInfo, &mut out)
            });
        SetErrorMode(quiet);
        DeleteProcThreadAttributeList(list);
        made?;
        drop(own(out.hThread));
        Ok(Running { process: own(out.hProcess), job })
    }
}

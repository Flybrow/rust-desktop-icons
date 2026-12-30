use super::{super::show::Com, *};
use std::sync::{Mutex, MutexGuard, PoisonError};
use windows::Win32::System::Threading::GetCurrentProcessId;

static ONE: Mutex<()> = Mutex::new(());

pub fn alone() -> (MutexGuard<'static, ()>, Com) {
    (ONE.lock().unwrap_or_else(PoisonError::into_inner), Com::new())
}

pub fn sessions() -> Result<usize> {
    unsafe {
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let list =
            all.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)?.GetSessionEnumerator()?;
        let ours = |i: i32| -> Result<bool> {
            let s: IAudioSessionControl2 = list.GetSession(i)?.cast()?;
            Ok(s.GetProcessId()? == GetCurrentProcessId() && s.GetState()? == AudioSessionStateActive)
        };
        Ok((0..list.GetCount()?).filter(|i| ours(*i).unwrap_or(false)).count())
    }
}

pub fn falls_silent() -> bool {
    (0..50).any(|_| {
        std::thread::sleep(Duration::from_millis(10));
        sessions() == Ok(0)
    })
}

#[test]
fn the_sound_card_is_held_only_while_a_speaker_is_open() {
    let _one = alone();
    let Ok(mut s) = Speaker::open() else { return };
    let (begun, mut asked) = (Instant::now(), 0);
    while begun.elapsed() < Duration::from_millis(300) {
        s.ready.wait(Duration::from_millis(100));
        s.fill(|out| asked += out.len() / s.channels).unwrap();
    }
    let (took, given) = (begun.elapsed().as_secs_f32(), asked as f32 / s.rate as f32);
    println!("{} Hz, {} channels, depth {}, {given} s in {took} s", s.rate, s.channels, s.depth);
    assert!((took - 0.05..took + 0.05).contains(&given), "{given} s in {took} s");
    assert!(sessions() == Ok(1) && !s.moved());
    drop(s);
    assert!(falls_silent());
}

#[test]
fn the_older_way_to_open_the_sound_card_works_too() {
    let _one = alone();
    unsafe {
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).unwrap();
        let Ok(device) = all.GetDefaultAudioEndpoint(eRender, eConsole) else { return };
        let o = usual(&device).unwrap();
        assert_eq!((o.rate, o.channels), (48_000, 2));
        assert!((48..=4800).contains(&o.period) && o.client.GetBufferSize().unwrap() >= o.period, "{}", o.period);
    }
}

#[test]
fn nothing_is_ever_heard_while_testing() {
    let mut all = [0.5; 9];
    hush(&mut all);
    assert_eq!(all, [0.; 9]);
}

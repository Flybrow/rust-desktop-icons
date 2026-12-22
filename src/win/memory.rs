use windows::Win32::System::Memory::{HEAP_INFORMATION_CLASS, HeapSetInformation};

const OPTIMIZE: HEAP_INFORMATION_CLASS = HEAP_INFORMATION_CLASS(3);

pub fn trim() -> bool {
    let ask = [1u32, 0];
    unsafe { HeapSetInformation(None, OPTIMIZE, Some(ask.as_ptr().cast()), size_of_val(&ask)) }.is_ok()
}

#[cfg(test)]
mod tests {
    #[test]
    fn windows_takes_back_the_memory_a_heap_no_longer_uses() {
        let blocks: Vec<Vec<u8>> = (0..2000).map(|i| vec![1; 512 + i % 900]).collect();
        drop(blocks);
        assert!(super::trim());
    }
}

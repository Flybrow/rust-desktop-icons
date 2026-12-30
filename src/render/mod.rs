mod blur;
pub mod border;
mod canvas;
mod coarse;
pub mod frost;
mod pixels;
mod resample;
mod row;
mod shrink;
mod turn;
pub mod upright;

pub use blur::blur;
pub use canvas::{Canvas, Radii};
pub use coarse::Coarse;
pub use pixels::{full_range, gray, opaque_if_flat, premultiplied, straight, tint};
pub use resample::{mix, resample};
pub use row::dim;
pub use shrink::shrink;
pub use turn::{blend, blend_fit, blit, blit_fit, reveal, rotate_cw};

pub fn premul(c: u32, a: u8) -> u32 {
    let k = |v: u32| v * a as u32 / 255;
    (a as u32) << 24 | k(c & 0xFF) << 16 | k(c >> 8 & 0xFF) << 8 | k(c >> 16 & 0xFF)
}

pub fn fade(p: u32, k: u32) -> u32 {
    let two = |v: u32| {
        let x = (v & 0xFF_00FF) * k;
        (x + 0x1_0001 + (x >> 8 & 0xFF_00FF)) >> 8 & 0xFF_00FF
    };
    two(p) | two(p >> 8) << 8
}

pub fn over(dst: u32, src: u32) -> u32 {
    src + fade(dst, 255 - (src >> 24))
}

pub fn lerp(a: u32, b: u32, k: u32) -> u32 {
    fade(a, 255 - k) + fade(b, k)
}

pub fn flat(c: u32) -> (u32, u32) {
    (c, c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blending() {
        assert_eq!(premul(0x00_FF_80_00, 128), 0x80_00_40_80);
        assert_eq!(over(0xFF_00_00_FF, 0xFF_FF_00_00), 0xFF_FF_00_00);
        assert_eq!(over(0xFF_00_00_FF, 0), 0xFF_00_00_FF);
        assert_eq!(lerp(0xFF_00_00_00, 0xFF_FF_FF_FF, 255), 0xFF_FF_FF_FF);
        assert_eq!(lerp(0x80_00_00_00, 0xFF_00_00_00, 0), 0x80_00_00_00);
        assert_eq!(over(0xFF_00_00_FE, 0x80_80_00_00), 0xFF_80_00_7E);
    }

    #[test]
    fn a_flat_icon_becomes_opaque() {
        let mut flat = vec![0x00_12_34_56u32, 0];
        opaque_if_flat(&mut flat, 2, (0, 0, 2, 1));
        assert_eq!(flat, [0xFF_12_34_56, 0]);
    }
}

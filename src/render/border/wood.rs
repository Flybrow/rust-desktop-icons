#[derive(Clone, Copy)]
pub(super) struct Grain {
    pub base: [f32; 3],
    pub dark: [f32; 3],
    pub light: [f32; 3],
    pub rings: f32,
    pub pores: f32,
}

pub(super) const OAK: Grain =
    Grain { base: [205., 168., 120.], dark: [164., 122., 76.], light: [227., 196., 150.], rings: 0.62, pores: 0.42 };
pub(super) const WALNUT: Grain = Grain { base: [96., 65., 45.], dark: [52., 33., 23.], light: [133., 94., 66.], rings: 0.72, pores: 0.5 };

fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ seed.wrapping_mul(0xC2B2_AE3D);
    h = (h ^ h >> 15).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ h >> 12).wrapping_mul(0x297A_2D39);
    ((h ^ h >> 15) & 0xFFFF) as f32 / 65535.
}

pub(super) fn noise(x: f32, y: f32, seed: u32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let ease = |t: f32| t * t * (3. - 2. * t);
    let (fx, fy) = (ease(x - ix), ease(y - iy));
    let at = |dx: i32, dy: i32| hash(ix as i32 + dx, iy as i32 + dy, seed);
    let (top, low) = (at(0, 0) + (at(1, 0) - at(0, 0)) * fx, at(0, 1) + (at(1, 1) - at(0, 1)) * fx);
    top + (low - top) * fy
}

pub(super) fn mix(a: [f32; 3], b: [f32; 3], k: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * k.clamp(0., 1.))
}

impl Grain {
    pub fn at(&self, u: f32, v: f32, seed: u32) -> [f32; 3] {
        let drift = (noise(u / 70., v / 30., seed) - 0.5) * 7. + (noise(u / 21., 3., seed ^ 7) - 0.5) * 1.6;
        let lines = noise(u / 260., (v + drift) / 1.7, seed ^ 11);
        let wide = noise(u / 180., (v + drift) / 6., seed ^ 23);
        let ring = (lines * 0.6 + wide * 0.4 - 0.34).max(0.) * 1.9;
        let pore = (noise(u / 9., (v + drift * 0.6) / 0.62, seed ^ 41) - 0.66).max(0.) * 2.9;
        let soft = noise(u / 34., v / 11., seed ^ 53);
        let c = mix(self.base, self.light, soft * 0.75);
        let c = mix(c, self.dark, ring * ring * self.rings);
        mix(c, self.dark, pore * self.pores)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_grain_runs_along_the_board() {
        let step = |du: f32, dv: f32| {
            let lum = |u: f32, v: f32| OAK.at(u, v, 5).iter().sum::<f32>();
            (0..400).map(|i| (lum(i as f32 * 3.1, 6.) - lum(i as f32 * 3.1 + du, 6. + dv)).abs()).sum::<f32>()
        };
        assert!(step(0., 2.) > 1.5 * step(2., 0.), "{} {}", step(0., 2.), step(2., 0.));
    }

    #[test]
    fn wood_colors_stay_between_their_dark_and_light_tones() {
        for g in [OAK, WALNUT] {
            for i in 0..2000 {
                let c = g.at(i as f32 * 1.7, (i % 23) as f32, i as u32 % 5);
                (0..3).for_each(|k| assert!(c[k] >= g.dark[k] - 0.5 && c[k] <= g.light[k] + 0.5, "{c:?}"));
            }
        }
    }
}

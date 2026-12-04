//! Texture height functions. Each pattern returns a raw height for a world point (x, y);
//! the caller normalises it to 0..1 over the face. A new pattern = one more `Pattern` arm.

use std::f64::consts::PI;

/// Deterministic random numbers (splitmix64), so a seed always gives the same pattern.
pub struct Rng(u64);
impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03)
    }
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// Uniform in [0, 1).
    pub fn f(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
    /// Uniform in [-1, 1).
    pub fn s(&mut self) -> f64 {
        self.f() * 2.0 - 1.0
    }
}

/// Smooth 2D gradient noise, roughly in -1..1, seeded.
#[derive(Clone)]
pub struct Noise {
    perm: [u8; 512],
}
impl Noise {
    pub fn new(seed: u64) -> Self {
        let mut p: Vec<u8> = (0..=255u8).collect();
        let mut r = Rng::new(seed ^ 0x5EED_0F_A015E);
        for i in (1..256).rev() {
            let j = (r.next_u64() % (i as u64 + 1)) as usize;
            p.swap(i, j);
        }
        let mut perm = [0u8; 512];
        for i in 0..512 {
            perm[i] = p[i & 255];
        }
        Noise { perm }
    }
    fn grad(&self, ix: i64, iy: i64, dx: f64, dy: f64) -> f64 {
        let h = self.perm[(self.perm[(ix & 255) as usize] as usize + (iy & 255) as usize) & 511];
        let a = h as f64 * (2.0 * PI / 256.0);
        a.cos() * dx + a.sin() * dy
    }
    pub fn at(&self, x: f64, y: f64) -> f64 {
        let x0 = x.floor();
        let y0 = y.floor();
        let (fx, fy) = (x - x0, y - y0);
        let (ix, iy) = (x0 as i64, y0 as i64);
        let fade = |t: f64| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
        let (u, v) = (fade(fx), fade(fy));
        let n00 = self.grad(ix, iy, fx, fy);
        let n10 = self.grad(ix + 1, iy, fx - 1.0, fy);
        let n01 = self.grad(ix, iy + 1, fx, fy - 1.0);
        let n11 = self.grad(ix + 1, iy + 1, fx - 1.0, fy - 1.0);
        let a = n00 + u * (n10 - n00);
        let b = n01 + u * (n11 - n01);
        (a + v * (b - a)) * 1.41
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Raindrops,
    Waves,
    Sand,
}

#[derive(Clone, Debug)]
pub struct Drop {
    pub x: f64,
    pub y: f64,
    pub amp: f64,
    pub lambda: f64,
    pub phase: f64,
}

/// Everything a pattern needs, already resolved from the user's settings.
#[derive(Clone)]
pub struct Pattern {
    pub kind: Kind,
    pub size: f64,
    pub var: f64, // 0..1
    pub drops: Vec<Drop>,
    pub spread: f64,
    pub dir: f64, // radians
    pub chop: f64,
    pub swell: f64,
    pub steep: f64,
    pub branch: f64,
    pub noise: Noise,
    pub noise2: Noise,
}

pub struct Footprint {
    pub x0: f64,
    pub x1: f64,
    pub y0: f64,
    pub y1: f64,
}
impl Footprint {
    pub fn w(&self) -> f64 {
        self.x1 - self.x0
    }
    pub fn l(&self) -> f64 {
        self.y1 - self.y0
    }
    pub fn cx(&self) -> f64 {
        0.5 * (self.x0 + self.x1)
    }
    pub fn cy(&self) -> f64 {
        0.5 * (self.y0 + self.y1)
    }
}

pub struct Settings {
    pub kind: Kind,
    pub size: f64,
    pub variation: f64, // 0..1
    pub seed: u64,
    pub drops: u32,
    pub spread: f64,
    pub direction_deg: f64,
    pub chop: f64,
    pub swell: f64,
    pub wind_deg: f64,
    pub steep: f64,
    pub branch: f64,
    pub drop_points: Vec<[f64; 2]>,
}

impl Pattern {
    pub fn new(s: &Settings, fp: &Footprint) -> Pattern {
        let mut rng = Rng::new(s.seed);
        let v = s.variation.clamp(0.0, 1.0);
        let mut drops = Vec::new();
        if s.kind == Kind::Raindrops {
            let fixed = !s.drop_points.is_empty();
            let n = if fixed { s.drop_points.len() } else { s.drops.max(1) as usize };
            let rad = 0.28 * fp.w().min(fp.l());
            for i in 0..n {
                // Regular layout: one in the centre, or a ring round it.
                let (rx, ry) = if n == 1 {
                    (fp.cx(), fp.cy())
                } else {
                    let a = 2.0 * PI * i as f64 / n as f64 + PI / 2.0;
                    (fp.cx() + rad * a.cos(), fp.cy() + rad * a.sin())
                };
                // Random spot anywhere on the face (kept off the very edge).
                let qx = fp.x0 + fp.w() * (0.08 + 0.84 * rng.f());
                let qy = fp.y0 + fp.l() * (0.08 + 0.84 * rng.f());
                let amp = 1.0 - 0.6 * v * rng.f();
                let lambda = s.size * (1.0 + 0.4 * v * rng.s());
                let phase = v * 2.0 * PI * rng.f();
                let (px, py) = if fixed {
                    (s.drop_points[i][0], s.drop_points[i][1])
                } else {
                    (rx + v * (qx - rx), ry + v * (qy - ry))
                };
                drops.push(Drop {
                    x: px,
                    y: py,
                    amp,
                    lambda,
                    phase,
                });
            }
        }
        Pattern {
            kind: s.kind,
            size: s.size,
            var: v,
            drops,
            spread: s.spread.max(0.1),
            dir: if s.kind == Kind::Sand { s.wind_deg } else { s.direction_deg }.to_radians(),
            chop: s.chop.clamp(0.0, 1.0),
            swell: s.swell.clamp(0.0, 1.0),
            steep: s.steep.clamp(0.0, 1.0),
            branch: s.branch.clamp(0.0, 1.0),
            noise: Noise::new(s.seed),
            noise2: Noise::new(s.seed.wrapping_add(7919)),
        }
    }

    /// Raw height at a world point; any scale, normalised later.
    pub fn raw(&self, x: f64, y: f64) -> f64 {
        match self.kind {
            Kind::Raindrops => {
                let mut h = 0.0;
                for d in &self.drops {
                    let r = ((x - d.x).powi(2) + (y - d.y).powi(2)).sqrt();
                    let env = (-(r / self.spread).powi(2)).exp();
                    h += d.amp * (2.0 * PI * r / d.lambda + d.phase).cos() * env;
                }
                h
            }
            Kind::Waves => {
                let l = self.size;
                let (c, s) = (self.dir.cos(), self.dir.sin());
                let u = x * c + y * s;
                let warp = self.var * l * 0.7 * self.noise.at(x / (3.0 * l), y / (3.0 * l));
                let phi = 2.0 * PI * (u + warp) / l;
                let base = 0.5 * (1.0 + phi.cos());
                let h1 = base.powf(1.0 + 3.0 * self.chop);
                let d2 = self.dir + 25f64.to_radians();
                let u2 = x * d2.cos() + y * d2.sin();
                let h2 = 0.5 * (1.0 + (2.0 * PI * u2 / (2.6 * l)).cos());
                let amp = 1.0 - 0.35 * self.var * (0.5 + 0.5 * self.noise2.at(x / (4.0 * l), y / (4.0 * l)));
                ((1.0 - 0.5 * self.swell) * h1 + 0.5 * self.swell * h2) * amp
            }
            Kind::Sand => {
                let l = self.size;
                let (c, s) = (self.dir.cos(), self.dir.sin());
                let u = x * c + y * s;
                let warp = self.var
                    * l
                    * (0.9 * self.noise.at(x / (2.5 * l), y / (2.5 * l))
                        + 0.25 * self.noise2.at(x / (0.8 * l), y / (0.8 * l)));
                let a = 0.85 * self.steep;
                let prof = |phi: f64| (phi + a * phi.sin()).sin();
                let p1 = prof(2.0 * PI * (u + warp) / l);
                let p2 = prof(2.0 * PI * (u + warp) / (1.12 * l));
                (1.0 - 0.5 * self.branch) * p1 + 0.5 * self.branch * p2
            }
        }
    }
}

/// 0 at the face edge rising smoothly to 1 at `width` inside it.
pub fn fade(fp: &Footprint, width: f64, x: f64, y: f64) -> f64 {
    if width <= 0.0 {
        return 1.0;
    }
    let d = (x - fp.x0).min(fp.x1 - x).min(y - fp.y0).min(fp.y1 - y).max(0.0);
    let t = (d / width).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

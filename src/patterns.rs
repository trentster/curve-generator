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
    /// Noise that repeats every (px, py) lattice cells (0 = no repeat).
    pub fn at_p(&self, x: f64, y: f64, px: i64, py: i64) -> f64 {
        let x0 = x.floor();
        let y0 = y.floor();
        let (fx, fy) = (x - x0, y - y0);
        let (ix, iy) = (x0 as i64, y0 as i64);
        let wx = |i: i64| if px > 0 { i.rem_euclid(px) } else { i };
        let wy = |i: i64| if py > 0 { i.rem_euclid(py) } else { i };
        let fade = |t: f64| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
        let (u, v) = (fade(fx), fade(fy));
        let n00 = self.grad(wx(ix), wy(iy), fx, fy);
        let n10 = self.grad(wx(ix + 1), wy(iy), fx - 1.0, fy);
        let n01 = self.grad(wx(ix), wy(iy + 1), fx, fy - 1.0);
        let n11 = self.grad(wx(ix + 1), wy(iy + 1), fx - 1.0, fy - 1.0);
        let a = n00 + u * (n10 - n00);
        let b = n01 + u * (n11 - n01);
        (a + v * (b - a)) * 1.41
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
    Wood,
    Hammered,
    Hills,
    Cells,
}

/// A cross peen groove's half-width and half-length, as parts of a round dent's radius.
pub const PEEN_WIDTH: f64 = 0.32;
pub const PEEN_LENGTH: f64 = 1.35;

/// How a hammer blow is shaped.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HammerStyle {
    /// Soft dents with wide rounded bands between them.
    Rounded,
    /// Smooth dishes meeting in sharp ridges, like hammered metal.
    Crisp,
    /// A flat-bottomed recess with a steep wall and a sharp rim.
    DeepWall,
    /// Straight-sided pits meeting in sharp, straight edges.
    Faceted,
    /// Long, narrow grooves from a wedge-shaped peen, laid across the blow's direction.
    CrossPeen,
}

/// How a Voronoi cell is shaped.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CellStyle {
    /// Domed cells, like river stones packed together.
    Pebbles,
    /// Flat cells with grooves between, like paving or dried mud.
    Paving,
    /// Only the borders, raised as thin ridges, like leaf veins or crackle glaze.
    Ridges,
}

/// A tile the texture repeats over exactly, so copies placed side by side meet without a seam.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Period {
    pub x0: f64,
    pub y0: f64,
    pub w: f64,
    pub l: f64,
}

/// 0 below a, 1 above b, smooth between.
pub fn smoothstep(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The most raindrops on one face (Drops: Auto stays under this).
pub const MAX_DROPS: usize = 200;

/// A knot in wood grain: the lines bend around it and tighten into rings inside it.
#[derive(Clone, Debug)]
pub struct Knot {
    pub x: f64,
    pub y: f64,
    pub r: f64,
    pub push: f64,
}

/// One hammer blow: a shallow round dent.
#[derive(Clone, Debug)]
pub struct Dent {
    pub x: f64,
    pub y: f64,
    pub r: f64,
    pub amp: f64,
    /// which way the blow leans (unit vector) and how far (0 = straight down .. ~0.7 at 45°)
    pub lean_dir: (f64, f64),
    pub lean: f64,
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
    /// Seamless: the texture repeats exactly every (w, l) from (x0, y0).
    pub period: Option<Period>,
    /// Hammered and Cells: the grid cell's width and length (mm).
    pub cell: (f64, f64),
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
    pub knots: Vec<Knot>,
    pub figure: f64,
    /// Dents on a grid of cells `size` wide from (gx0, gy0): cell (i, j) holds dents[j * gw + i].
    pub dents: Vec<Dent>,
    pub grid0: (f64, f64),
    pub gw: usize,
    pub gh: usize,
    pub roughness: f64,
    pub ridges: f64,
    pub terraces: u32,
    pub cell_style: CellStyle,
    pub groove: f64,
    pub hammer_style: HammerStyle,
    pub seed: u64,
    /// Voronoi seeds on a grid of cells `size` wide from grid0: cell (i, j) holds seeds[j * gw + i].
    pub seeds: Vec<(f64, f64)>,
}

#[derive(Clone, Copy, Debug)]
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
    /// Seamless: repeat exactly over this tile.
    pub period: Option<Period>,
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
    /// Wood grain: how many knots, their size (mm) and how wavy the grain runs (0..1).
    pub knots: u32,
    pub knot_size: f64,
    pub figure: f64,
    pub knot_spread: f64,
    /// Hammered: how far the dents overlap (0..1), and how much their sizes differ (0..1); the
    /// blow's shape, how far it leans (degrees from straight down) and which way (degrees).
    pub overlap: f64,
    pub size_variation: f64,
    pub hammer_style: HammerStyle,
    pub blow_angle: f64,
    pub blow_dir: f64,
    /// Hills: fine detail (0..1), sharp ridges (0..1), and flat terraces (0 = smooth).
    pub roughness: f64,
    pub ridges: f64,
    pub terraces: u32,
    /// Cells: the cell shape, and the groove (or ridge) width in mm.
    pub cell_style: CellStyle,
    pub groove: f64,
}

/// The size of the pattern's finest detail: what slices and points must be spaced against.
pub fn feature_size(kind: Kind, size: f64, groove: f64, terraces: u32, ridges: f64) -> f64 {
    match kind {
        Kind::Cells => size.min(1.5 * groove.max(0.1)),
        Kind::Hills => size / (1.0 + 0.5 * terraces as f64) * (1.0 - 0.5 * ridges.clamp(0.0, 1.0)),
        _ => size,
    }
}

impl Pattern {
    /// Noise at (x, y) with features `sx` × `sy` mm; seamless, its size is nudged so a whole
    /// number of features fit the tile, and it repeats with the tile.
    fn nz(&self, n: &Noise, x: f64, y: f64, sx: f64, sy: f64) -> f64 {
        match self.period {
            None => n.at(x / sx, y / sy),
            Some(p) => {
                let cx = (p.w / sx).round().max(1.0);
                let cy = (p.l / sy).round().max(1.0);
                n.at_p((x - p.x0) * cx / p.w, (y - p.y0) * cy / p.l, cx as i64, cy as i64)
            }
        }
    }

    /// How many waves of length `lambda` travelling in direction `dir` (radians) lie between
    /// the origin and (x, y); seamless, the waves are turned and stretched a little so a whole
    /// number fit the tile both ways.
    fn waves(&self, dir: f64, lambda: f64, x: f64, y: f64) -> f64 {
        match self.period {
            None => (x * dir.cos() + y * dir.sin()) / lambda,
            Some(p) => {
                let mut m = (dir.cos() * p.w / lambda).round();
                let n = (dir.sin() * p.l / lambda).round();
                if m == 0.0 && n == 0.0 {
                    m = 1.0;
                }
                m * (x - p.x0) / p.w + n * (y - p.y0) / p.l
            }
        }
    }

    /// The offset from a feature at (fx, fy) to (x, y); seamless, to its nearest copy.
    fn offset(&self, x: f64, y: f64, fx: f64, fy: f64) -> (f64, f64) {
        let (mut dx, mut dy) = (x - fx, y - fy);
        if let Some(p) = self.period {
            dx -= p.w * (dx / p.w).round();
            dy -= p.l * (dy / p.l).round();
        }
        (dx, dy)
    }

    /// The grid cells (Hammered dents, Voronoi seeds) within two cells of (x, y): each as its
    /// index and the shift to add to its stored position (seamless: copies from the next tiles).
    fn near_cells(&self, x: f64, y: f64, mut f: impl FnMut(usize, f64, f64)) {
        let (cx, cy) = self.cell;
        let gx = ((x - self.grid0.0) / cx).floor() as i64;
        let gy = ((y - self.grid0.1) / cy).floor() as i64;
        let (gw, gh) = (self.gw as i64, self.gh as i64);
        for j in (gy - 2)..=(gy + 2) {
            for i in (gx - 2)..=(gx + 2) {
                match self.period {
                    None => {
                        if i < 0 || j < 0 || i >= gw || j >= gh {
                            continue;
                        }
                        f((j * gw + i) as usize, 0.0, 0.0);
                    }
                    Some(p) => {
                        let (wi, wj) = (i.rem_euclid(gw), j.rem_euclid(gh));
                        f((wj * gw + wi) as usize, ((i - wi) / gw) as f64 * p.w, ((j - wj) / gh) as f64 * p.l);
                    }
                }
            }
        }
    }

    /// The size of this pattern's finest detail.
    pub fn feature(&self) -> f64 {
        feature_size(self.kind, self.size, self.groove, self.terraces, self.ridges)
    }

    pub fn new(s: &Settings, fp: &Footprint) -> Pattern {
        let mut rng = Rng::new(s.seed);
        let v = s.variation.clamp(0.0, 1.0);
        let mut drops = Vec::new();
        if s.kind == Kind::Raindrops && s.drop_points.is_empty() && s.drops == 0 {
            // Auto: drops laid on a staggered grid about 1.6 ring spreads apart, so the rings cover
            // the whole face evenly however big it is; Variation shuffles them off the grid.
            let mut gap = 1.6 * s.spread.max(0.1);
            let count = |g: f64| ((fp.w() / g).ceil() as usize + 1) * ((fp.l() / (0.866 * g)).ceil() as usize + 1);
            while count(gap) > MAX_DROPS {
                gap *= 1.1;
            }
            // (seamless: a whole number of drops across the tile, an even number of rows)
            let (nx, ny, gx, gy, ox, oy) = match s.period {
                Some(p) => {
                    let nx = (p.w / gap).round().max(1.0) as usize;
                    let ny = (((p.l / (0.866 * gap)) / 2.0).round().max(1.0) * 2.0) as usize;
                    let (gx, gy) = (p.w / nx as f64, p.l / ny as f64);
                    (nx, ny, gx, gy, p.x0 + 0.5 * gx, p.y0 + 0.5 * gy)
                }
                None => {
                    let (nx, ny) = ((fp.w() / gap).ceil() as usize + 1, (fp.l() / (0.866 * gap)).ceil() as usize + 1);
                    let (ox, oy) = (fp.cx() - 0.5 * (nx - 1) as f64 * gap, fp.cy() - 0.5 * (ny - 1) as f64 * 0.866 * gap);
                    (nx, ny, gap, 0.866 * gap, ox - 0.25 * gap, oy)
                }
            };
            for j in 0..ny {
                for i in 0..nx {
                    let stagger = if j % 2 == 1 { 0.5 * gx } else { 0.0 };
                    let x = ox + i as f64 * gx + stagger + 0.5 * v * gap * rng.s();
                    let y = oy + j as f64 * gy + 0.5 * v * gap * rng.s();
                    let amp = 1.0 - 0.6 * v * rng.f();
                    let lambda = s.size * (1.0 + 0.4 * v * rng.s());
                    let phase = 2.0 * PI * rng.f() * v.max(0.25);
                    drops.push(Drop { x, y, amp, lambda, phase });
                }
            }
        } else if s.kind == Kind::Raindrops {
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
        // Wood grain: knots placed by the seed (or at the picked points), kept off the edges.
        let mut knots = Vec::new();
        if s.kind == Kind::Wood {
            let fixed = !s.drop_points.is_empty();
            let n = if fixed { s.drop_points.len() } else { s.knots as usize };
            // Spread: each new knot is the best of several random tries, the one furthest from
            // the knots already placed (0 = wherever the seed puts it, 1 = evenly scattered).
            let tries = 1 + (s.knot_spread.clamp(0.0, 1.0) * 30.0).round() as usize;
            for i in 0..n {
                let (kx, ky) = if fixed {
                    (s.drop_points[i][0], s.drop_points[i][1])
                } else {
                    let mut best = (0.0, 0.0, -1.0);
                    for _ in 0..tries {
                        let cx = fp.x0 + fp.w() * (0.12 + 0.76 * rng.f());
                        let cy = fp.y0 + fp.l() * (0.12 + 0.76 * rng.f());
                        let gap = knots
                            .iter()
                            .map(|k: &Knot| ((cx - k.x).powi(2) + (cy - k.y).powi(2)).sqrt())
                            .fold(f64::MAX, f64::min);
                        if gap > best.2 {
                            best = (cx, cy, gap);
                        }
                    }
                    (best.0, best.1)
                };
                let r = s.knot_size.max(1.0) * 0.5 * (1.0 + 0.35 * v * rng.s());
                let push = rng.f();
                knots.push(Knot { x: kx, y: ky, r, push });
            }
        }
        // Hammered: one dent per cell of a grid `size` wide, over the face and a margin.
        let mut dents = Vec::new();
        let (mut gw, mut gh, mut grid0) = (0, 0, (0.0, 0.0));
        let mut cell = (s.size.max(1.0), s.size.max(1.0));
        if s.kind == Kind::Hammered {
            let c = s.size.max(1.0);
            let m = 2.0 * c + 0.05 * fp.w().max(fp.l());
            grid0 = (fp.x0 - m, fp.y0 - m);
            gw = ((fp.w() + 2.0 * m) / c).ceil() as usize + 1;
            gh = ((fp.l() + 2.0 * m) / c).ceil() as usize + 1;
            if let Some(p) = s.period {
                // seamless: whole cells across the tile, an even number of rows (they're offset)
                gw = (p.w / c).round().max(1.0) as usize;
                gh = ((p.l / c / 2.0).round().max(1.0) * 2.0) as usize;
                cell = (p.w / gw as f64, p.l / gh as f64);
                grid0 = (p.x0, p.y0);
            }
            let (cx, cy) = cell;
            let ov = s.overlap.clamp(0.0, 1.0);
            let mut lean_rng = Rng::new(s.seed.wrapping_add(104_729));
            for j in 0..gh {
                for i in 0..gw {
                    // rows offset by half a cell, like blows laid down in courses
                    let shift = if j % 2 == 1 { 0.5 * cx } else { 0.0 };
                    let x = grid0.0 + (i as f64 + 0.5) * cx + shift * (1.0 - v) + 0.45 * v * cx * rng.s();
                    let y = grid0.1 + (j as f64 + 0.5) * cy + 0.45 * v * cy * rng.s();
                    let r = c * (0.55 + 0.4 * ov) * (1.0 + 0.45 * s.size_variation.clamp(0.0, 1.0) * rng.s());
                    let amp = 1.0 - 0.4 * v * rng.f();
                    // (blows' lean drawn from their own stream, so the layout stays the same)
                    // (a cross peen's grooves stay roughly parallel: they turn only a little)
                    let turn = if s.hammer_style == HammerStyle::CrossPeen { 25.0 } else { 180.0 };
                    let a = (s.blow_dir + turn * v * lean_rng.s()).to_radians();
                    let lean = (s.blow_angle.clamp(0.0, 45.0) * (1.0 + 0.35 * v * lean_rng.s())).to_radians().sin();
                    dents.push(Dent { x, y, r, amp, lean_dir: (a.cos(), a.sin()), lean });
                }
            }
        }
        // Voronoi: one seed per grid cell, jittered, over the face and a margin.
        let mut seeds = Vec::new();
        if s.kind == Kind::Cells {
            let c = s.size.max(1.0);
            let m = 3.0 * c + 0.05 * fp.w().max(fp.l());
            grid0 = (fp.x0 - m, fp.y0 - m);
            gw = ((fp.w() + 2.0 * m) / c).ceil() as usize + 1;
            gh = ((fp.l() + 2.0 * m) / c).ceil() as usize + 1;
            if let Some(p) = s.period {
                gw = (p.w / c).round().max(1.0) as usize;
                gh = (p.l / c).round().max(1.0) as usize;
                cell = (p.w / gw as f64, p.l / gh as f64);
                grid0 = (p.x0, p.y0);
            }
            let (cx, cy) = cell;
            let jit = 0.15 + 0.85 * v;
            for j in 0..gh {
                for i in 0..gw {
                    let px = grid0.0 + (i as f64 + 0.5 + 0.5 * jit * rng.s()) * cx;
                    let py = grid0.1 + (j as f64 + 0.5 + 0.5 * jit * rng.s()) * cy;
                    seeds.push((px, py));
                }
            }
        }
        Pattern {
            period: s.period,
            cell,
            seeds,
            roughness: s.roughness.clamp(0.0, 1.0),
            ridges: s.ridges.clamp(0.0, 1.0),
            terraces: s.terraces.min(40),
            cell_style: s.cell_style,
            groove: s.groove.max(0.1),
            hammer_style: s.hammer_style,
            seed: s.seed,
            knots,
            figure: s.figure.clamp(0.0, 1.0),
            dents,
            grid0,
            gw,
            gh,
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
                let far = (3.0 * self.spread).powi(2);
                for d in &self.drops {
                    // seamless: each drop also rings from its copies in the neighbouring tiles;
                    // only the copies within reach of this point are visited
                    let (dx0, dy0) = (x - d.x, y - d.y);
                    let (ix0, ix1, iy0, iy1, w, l) = match self.period {
                        Some(p) => {
                            let reach = 3.0 * self.spread;
                            (
                                ((dx0 - reach) / p.w).ceil() as i64,
                                ((dx0 + reach) / p.w).floor() as i64,
                                ((dy0 - reach) / p.l).ceil() as i64,
                                ((dy0 + reach) / p.l).floor() as i64,
                                p.w,
                                p.l,
                            )
                        }
                        None => (0, 0, 0, 0, 0.0, 0.0),
                    };
                    for ix in ix0..=ix1 {
                        for iy in iy0..=iy1 {
                            let r2 = (dx0 - ix as f64 * w).powi(2) + (dy0 - iy as f64 * l).powi(2);
                            if r2 > far {
                                continue; // its rings have faded to nothing here
                            }
                            // (rounded at the very centre, so the drop's middle is a smooth dome,
                            // not a sharp point)
                            let r = (r2 + (0.15 * d.lambda).powi(2)).sqrt();
                            let mut env = (-(r2.sqrt() / self.spread).powi(2)).exp();
                            if self.period.is_some() {
                                // seamless: the rings end at exactly zero, so every copy that
                                // counts is counted and the tile repeats exactly
                                env = ((env - (-9.0f64).exp()) / (1.0 - (-9.0f64).exp())).max(0.0);
                            }
                            h += d.amp * (2.0 * PI * r / d.lambda + d.phase).cos() * env;
                        }
                    }
                }
                h
            }
            Kind::Waves => {
                let l = self.size;
                let warp = self.var * 0.7 * self.nz(&self.noise, x, y, 3.0 * l, 3.0 * l);
                let phi = 2.0 * PI * (self.waves(self.dir, l, x, y) + warp);
                let base = 0.5 * (1.0 + phi.cos());
                let h1 = base.powf(1.0 + 3.0 * self.chop);
                let d2 = self.dir + 25f64.to_radians();
                let h2 = 0.5 * (1.0 + (2.0 * PI * self.waves(d2, 2.6 * l, x, y)).cos());
                let amp = 1.0 - 0.35 * self.var * (0.5 + 0.5 * self.nz(&self.noise2, x, y, 4.0 * l, 4.0 * l));
                ((1.0 - 0.5 * self.swell) * h1 + 0.5 * self.swell * h2) * amp
            }
            Kind::Sand => {
                let l = self.size;
                let warp = self.var
                    * (0.9 * self.nz(&self.noise, x, y, 2.5 * l, 2.5 * l)
                        + 0.25 * self.nz(&self.noise2, x, y, 0.8 * l, 0.8 * l));
                let a = 0.85 * self.steep;
                let prof = |phi: f64| (phi + a * phi.sin()).sin();
                let p1 = prof(2.0 * PI * (self.waves(self.dir, l, x, y) + warp));
                let p2 = prof(2.0 * PI * (self.waves(self.dir, 1.12 * l, x, y) + warp / 1.12));
                (1.0 - 0.5 * self.branch) * p1 + 0.5 * self.branch * p2
            }
            Kind::Wood => {
                // Growth lines run along the grain direction; across it they repeat every `size`.
                let l = self.size;
                let (c, s) = (self.dir.cos(), self.dir.sin());
                let along = x * c + y * s;
                let across = -x * s + y * c;
                // slow wander along the board, plus finer figure (seamless: in tile terms)
                let (wander, mut phase) = match self.period {
                    None => {
                        let wander = l
                            * (1.5 * self.var * self.noise.at(along / (12.0 * l), across / (6.0 * l))
                                + 0.6 * self.figure * self.noise2.at(along / (3.0 * l), across / (2.0 * l)));
                        (wander, 0.0)
                    }
                    Some(_) => {
                        let wander = 1.5 * self.var * self.nz(&self.noise, x, y, 9.0 * l, 9.0 * l)
                            + 0.6 * self.figure * self.nz(&self.noise2, x, y, 2.5 * l, 2.5 * l);
                        // lines across the grain, a whole number of them per tile
                        (0.0, self.waves(self.dir + PI / 2.0, l, x, y) + wander)
                    }
                };
                if self.period.is_none() {
                    phase = (across + wander) / l;
                }
                // knots push the lines aside, and inside them the lines close into rings
                for k in &self.knots {
                    let (dx, dy) = self.offset(x, y, k.x, k.y);
                    // seamless: a knot's pull fades out before half a tile, so copies never clash
                    let reach = match self.period {
                        Some(p) => smoothstep(0.48 * p.w.min(p.l), 0.3 * p.w.min(p.l), (dx * dx + dy * dy).sqrt()),
                        None => 1.0,
                    };
                    // knot frame, stretched along the grain as knots are
                    let ka = (dx * c + dy * s) / 1.6;
                    let kc = -dx * s + dy * c;
                    let r2 = ka * ka + kc * kc;
                    // lines flow round the knot like water round a post: pushed aside beside it,
                    // back to straight further away
                    phase -= reach * kc * k.r * k.r / (r2 + k.r * k.r) / l * 1.6;
                    // inside the knot: tight rings
                    let rr = r2.sqrt();
                    let inner = (-(rr / (1.1 * k.r)).powi(4)).exp();
                    // (rings start from the line through the knot, so the blend never crowds lines)
                    let centre = match self.period {
                        None => (-k.x * s + k.y * c) / l,
                        Some(_) => phase + kc / l,
                    } + 0.25 * k.push;
                    phase = phase * (1.0 - inner) + (centre + rr / (1.1 * l)) * inner;
                }
                // latewood: a narrow ridge on each line, earlywood a wide soft valley
                let t = 0.5 * (1.0 + (2.0 * PI * phase).cos());
                t.powf(1.6)
            }
            Kind::Hills => {
                // Rolling ground: layers of noise, each half the size of the last.
                // Randomness sets how wild the biggest layer is: 0 is an even field of hills, all
                // one size and evenly spaced; 100 is natural ground with big and small hills.
                let l = self.size;
                let wild = self.var;
                let gain = 0.3 + 0.35 * self.roughness;
                let (mut amp, mut f, mut sum, mut norm) = (1.0, 1.0 / l, 0.0, 0.0);
                for o in 0..5 {
                    let n = if o % 2 == 0 { &self.noise } else { &self.noise2 };
                    let shift = 17.3 * o as f64;
                    let mut v = match self.period {
                        None => n.at(x * f + shift, y * f - shift),
                        Some(_) => self.nz(n, x + shift / f, y - shift / f, 1.0 / f, 1.0 / f),
                    };
                    if o == 0 {
                        // the even field: a whole number of hills across a seamless tile
                        let (lx, ly) = match self.period {
                            None => (l, l),
                            Some(p) => (p.w / (p.w / l).round().max(1.0), p.l / (p.l / l).round().max(1.0)),
                        };
                        let even = 0.62 * (2.0 * PI * x / lx).cos() * (2.0 * PI * y / ly).cos();
                        // wild ground: some hills bigger, some smaller, over a few hill widths
                        let big = 1.0 + 0.45 * wild * self.nz(&self.noise2, x + 91.0, y - 37.0, 3.0 * l, 3.0 * l);
                        v = (1.0 - wild) * even + wild * v * big;
                    }
                    // ridged noise folds each layer into sharp crests
                    let ridged = 1.0 - 2.0 * v.abs();
                    sum += amp * ((1.0 - self.ridges) * v + self.ridges * ridged);
                    norm += amp;
                    amp *= gain;
                    f *= 2.0;
                }
                let h = (sum / norm * 1.6).clamp(-1.0, 1.0);
                if self.terraces == 0 {
                    h
                } else {
                    // Terraces: flat treads joined by short smooth risers, like contour steps.
                    let n = self.terraces as f64;
                    let u = (h + 1.0) * 0.5 * n;
                    let step = u.floor();
                    let frac = u - step;
                    let rise = smoothstep(0.65, 1.0, frac);
                    ((step + rise) / n) * 2.0 - 1.0
                }
            }
            Kind::Cells => {
                // Voronoi: seeds on a jittered grid `size` apart; for each point, how far it is
                // inside its cell (half the gap between the nearest and second-nearest seed).
                let c = self.size;
                let (mut d1, mut d2) = (f64::MAX, f64::MAX);
                self.near_cells(x, y, |n, ox, oy| {
                    let (px, py) = self.seeds[n];
                    let d2s = (x - px - ox).powi(2) + (y - py - oy).powi(2);
                    if d2s < d1 {
                        d2 = d1;
                        d1 = d2s;
                    } else if d2s < d2 {
                        d2 = d2s;
                    }
                });
                let (d1, d2) = (d1.sqrt(), d2.sqrt());
                let inside = 0.5 * (d2 - d1); // distance to the cell's border
                // (Groove width is the whole groove or ridge: half of it each side of the border)
                let g = (0.5 * self.groove).min(0.45 * c);
                // a straight wall over the groove width, its sharp edges rounded off a little
                // (r: the rounding, as a share of the wall)
                let wall = |t: f64, r: f64| {
                    let a = |x: f64| (x * x + r * r).sqrt() - ((x - 1.0).powi(2) + r * r).sqrt();
                    ((a(t) - a(0.0)) / (a(1.0) - a(0.0))).clamp(0.0, 1.0)
                };
                match self.cell_style {
                    // flat-topped stones with straight-walled grooves between
                    CellStyle::Paving => wall(inside / g, 0.15),
                    CellStyle::Pebbles => {
                        // each cell a full round dome, rising steeply from the groove and rounding
                        // over its whole width
                        // (how far from border to seed this point is: 0 at the groove, 1 at the seed)
                        let e = (inside - 0.5 * g).max(0.0);
                        let t = (e / (e + d1).max(1e-9)).clamp(0.0, 1.0);
                        // (a smooth dome, rising at a finite angle from the groove)
                        let dome = 1.0 - (1.0 - t).powi(2);
                        dome * smoothstep(0.0, 0.5 * g, inside)
                    }
                    // thin ridges along the borders: straight walls up to a narrow rounded crest,
                    // flat floors between
                    CellStyle::Ridges => 1.0 - wall(inside / g, 0.15),
                }
            }
            Kind::Hammered => {
                // The deepest dent wins. Rounded: a soft maximum keeps wide rounded bands between
                // dents; the other styles meet in sharp ridges (as sharp as the surface can hold).
                let k = match self.hammer_style {
                    HammerStyle::Rounded => 10.0,
                    _ => 40.0,
                };
                let mut sum = 0.0;
                self.near_cells(x, y, |n, ox, oy| {
                    let d = &self.dents[n];
                    let (dx, dy) = (x - d.x - ox, y - d.y - oy);
                    // the blow's own frame: u along its lean, w across it. A leaning blow digs in
                    // steeply on its leading side and ramps out behind, and spreads a little across.
                    let u = dx * d.lean_dir.0 + dy * d.lean_dir.1;
                    let w = -dx * d.lean_dir.1 + dy * d.lean_dir.0;
                    if self.hammer_style == HammerStyle::CrossPeen {
                        // A wedge's mark: a long groove across the blow (w), narrow along it (u),
                        // rounded at the bottom, steeper on the side the blow leans into, and
                        // fading out at both ends.
                        let a = if u >= 0.0 { PEEN_WIDTH * d.r * (1.0 - 0.45 * d.lean) } else { PEEN_WIDTH * d.r * (1.0 + 0.6 * d.lean) };
                        let b = PEEN_LENGTH * d.r;
                        let (qu, qw) = ((u / a).powi(2), (w / b).powi(2));
                        if qu < 1.0 && qw < 1.0 {
                            let bowl = (1.0 - qu) * (1.0 - qw * qw * qw);
                            sum += (k * d.amp * bowl).exp() - 1.0;
                        }
                        return;
                    }
                    let a = if u >= 0.0 { d.r * (1.0 - 0.45 * d.lean) } else { d.r * (1.0 + 0.6 * d.lean) };
                    let b = d.r * (1.0 + 0.15 * d.lean);
                    let q = (u / a).powi(2) + (w / b).powi(2);
                    if q < 1.0 {
                        let bowl = match self.hammer_style {
                            // a spherical cap: deepest at the centre, meeting the face at its rim
                            HammerStyle::Rounded | HammerStyle::Crisp => 1.0 - q,
                            // flat bottom, then a steep wall up to a sharp rim
                            HammerStyle::DeepWall => 1.0 - smoothstep(0.55, 1.0, q.sqrt()),
                            // straight sides (a cone): pits meet in straight edges
                            HammerStyle::Faceted => 1.0 - q.sqrt(),
                            HammerStyle::CrossPeen => 0.0,
                        };
                        sum += (k * d.amp * bowl).exp() - 1.0;
                    }
                });
                let deepest = (1.0 + sum).ln() / k;
                -deepest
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

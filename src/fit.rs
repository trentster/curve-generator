//! Least-squares fit of a height profile to a clamped cubic B-spline with uniform knots.
//! Every slice shares the same knots, so the slices line up and the loft stays clean.

pub const DEG: usize = 3;

pub struct Fitter {
    pub knots: Vec<f64>,
    pub n: usize,       // control points
    pub xs: Vec<f64>,   // sample positions
    rows: Vec<(usize, [f64; 4])>, // first index + 4 basis values per sample
    chol: Vec<f64>,     // n x n lower factor
    pub greville: Vec<f64>,
}

fn basis(knots: &[f64], n: usize, x: f64) -> (usize, [f64; 4]) {
    // span index i with knots[i] <= x < knots[i+1], clamped to the last span
    let mut i = DEG;
    let last = n - 1;
    if x >= knots[n] {
        i = last;
    } else {
        while i < last && x >= knots[i + 1] {
            i += 1;
        }
    }
    // Cox-de Boor, The NURBS Book A2.2
    let mut nn = [0.0f64; 4];
    let mut left = [0.0f64; 4];
    let mut right = [0.0f64; 4];
    nn[0] = 1.0;
    for j in 1..=DEG {
        left[j] = x - knots[i + 1 - j];
        right[j] = knots[i + j] - x;
        let mut saved = 0.0;
        for r in 0..j {
            let den = right[r + 1] + left[j - r];
            let temp = if den.abs() < 1e-300 { 0.0 } else { nn[r] / den };
            nn[r] = saved + right[r + 1] * temp;
            saved = left[j - r] * temp;
        }
        nn[j] = saved;
    }
    (i - DEG, nn)
}

impl Fitter {
    pub fn new(a: f64, b: f64, n: usize) -> Fitter {
        let n = n.max(DEG + 1);
        let inner = n - DEG; // number of spans
        let mut knots = vec![a; DEG + 1];
        for k in 1..inner {
            knots.push(a + (b - a) * k as f64 / inner as f64);
        }
        knots.extend(std::iter::repeat(b).take(DEG + 1));
        let m = (6 * n).max(200);
        let xs: Vec<f64> = (0..m).map(|k| a + (b - a) * k as f64 / (m - 1) as f64).collect();
        let rows: Vec<(usize, [f64; 4])> = xs.iter().map(|&x| basis(&knots, n, x)).collect();
        // Normal matrix B^T B (banded, stored dense; n is at most a few hundred)
        let mut nm = vec![0.0f64; n * n];
        for (s, v) in &rows {
            for p in 0..4 {
                for q in 0..4 {
                    nm[(s + p) * n + s + q] += v[p] * v[q];
                }
            }
        }
        // tiny ridge keeps it well conditioned
        for i in 0..n {
            nm[i * n + i] += 1e-12;
        }
        // Cholesky (lower)
        let mut l = vec![0.0f64; n * n];
        for i in 0..n {
            let lo = i.saturating_sub(DEG + 1);
            for j in lo..=i {
                let mut sum = nm[i * n + j];
                for k in lo..j {
                    sum -= l[i * n + k] * l[j * n + k];
                }
                if i == j {
                    l[i * n + i] = sum.max(1e-300).sqrt();
                } else {
                    l[i * n + j] = sum / l[j * n + j];
                }
            }
        }
        let greville = (0..n)
            .map(|j| (knots[j + 1] + knots[j + 2] + knots[j + 3]) / 3.0)
            .collect();
        Fitter { knots, n, xs, rows, chol: l, greville }
    }

    /// Control values for samples `z` taken at `self.xs`; also returns the worst miss.
    pub fn fit(&self, z: &[f64]) -> (Vec<f64>, f64) {
        let n = self.n;
        let mut rhs = vec![0.0f64; n];
        for ((s, v), zz) in self.rows.iter().zip(z) {
            for p in 0..4 {
                rhs[s + p] += v[p] * zz;
            }
        }
        let l = &self.chol;
        let mut y = vec![0.0f64; n];
        for i in 0..n {
            let lo = i.saturating_sub(DEG + 1);
            let mut s = rhs[i];
            for k in lo..i {
                s -= l[i * n + k] * y[k];
            }
            y[i] = s / l[i * n + i];
        }
        let mut c = vec![0.0f64; n];
        for i in (0..n).rev() {
            let hi = (i + DEG + 2).min(n);
            let mut s = y[i];
            for k in i + 1..hi {
                s -= l[k * n + i] * c[k];
            }
            c[i] = s / l[i * n + i];
        }
        let mut worst = 0.0f64;
        for ((s, v), zz) in self.rows.iter().zip(z) {
            let mut e = 0.0;
            for p in 0..4 {
                e += v[p] * c[s + p];
            }
            worst = worst.max((e - zz).abs());
        }
        (c, worst)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fits_a_sine_closely() {
        let f = Fitter::new(-52.0, 52.0, 50);
        let z: Vec<f64> = f.xs.iter().map(|x| 1.5 * (2.0 * std::f64::consts::PI * x / 12.0).cos()).collect();
        let (c, worst) = f.fit(&z);
        assert_eq!(c.len(), 50);
        assert!(worst < 0.02, "worst {worst}");
        // Greville abscissae reproduce x exactly: ends at the domain ends
        assert!((f.greville[0] + 52.0).abs() < 1e-9 && (f.greville[49] - 52.0).abs() < 1e-9);
    }
}

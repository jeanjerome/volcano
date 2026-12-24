//! Fabrique de maillages : tout le décor est modelé ici, sans fichier 3D.
use crate::math::*;
use domain::Rng;
use std::f32::consts::{PI, TAU};

/// Matières reconnues par le nuanceur.
pub const MATTE: f32 = 0.0;
pub const TINTED: f32 = 1.0;
pub const GLOW: f32 = 2.0;
pub const GLOSS: f32 = 3.0;
pub const LEAF: f32 = 4.0;
pub const WOOD: f32 = 5.0;
/// Lave en mouvement. La couleur du sommet porte le repère de la coulée : écart à l'axe
/// (-1 à 1), distance parcourue depuis la source, décalage du motif.
pub const LAVA: f32 = 6.0;

#[derive(Clone, Copy)]
pub struct Paint(pub [f32; 3], pub f32);

pub fn rgb(hex: u32) -> [f32; 3] {
    [16, 8, 0].map(|s| (((hex >> s) & 255) as f32 / 255.0).powf(2.2))
}
pub fn paint(hex: u32, mat: f32) -> Paint {
    Paint(rgb(hex), mat)
}
impl Paint {
    pub fn shade(self, k: f32) -> Paint {
        Paint(self.0.map(|c| (c * k).min(1.5)), self.1)
    }
    pub fn mix(self, o: Paint, t: f32) -> Paint {
        Paint(std::array::from_fn(|i| self.0[i] + (o.0[i] - self.0[i]) * t), self.1)
    }
}

/// Sommet : position (3), normale (3), couleur (3), matière (1).
#[derive(Default, Clone)]
pub struct Mesh {
    pub v: Vec<f32>,
    at: Option<M4>,
}

impl Mesh {
    pub fn new() -> Self {
        Mesh::default()
    }
    pub fn build(f: impl FnOnce(&mut Mesh)) -> Self {
        let mut m = Mesh::new();
        f(&mut m);
        m
    }

    /// Dessine dans un repère local.
    pub fn with(&mut self, m: M4, f: impl FnOnce(&mut Mesh)) {
        let old = self.at;
        self.at = Some(old.unwrap_or(M4::ID) * m);
        f(self);
        self.at = old;
    }

    fn put(&mut self, p: V3, n: V3, c: Paint) {
        self.v.extend([p.0, p.1, p.2, n.0, n.1, n.2, c.0[0], c.0[1], c.0[2], c.1]);
    }

    pub fn tri(&mut self, a: V3, b: V3, c: V3, col: Paint) {
        let m = self.at.unwrap_or(M4::ID);
        let (a, b, c) = (m.point(a), m.point(b), m.point(c));
        let n = (b - a).cross(c - a).norm();
        for p in [a, b, c] {
            self.put(p, n, col);
        }
    }

    pub fn quad(&mut self, a: V3, b: V3, c: V3, d: V3, col: Paint) {
        self.tri(a, b, c, col);
        self.tri(a, c, d, col);
    }

    /// Triangle à normales douces ; l'ordre des sommets est rétabli au besoin.
    pub fn soft(&mut self, p: [V3; 3], n: [V3; 3], col: Paint) {
        self.blend(p, n, [col; 3]);
    }

    /// Comme `soft`, avec une couleur par sommet.
    pub fn blend(&mut self, p: [V3; 3], n: [V3; 3], col: [Paint; 3]) {
        let m = self.at.unwrap_or(M4::ID);
        let q = p.map(|p| m.point(p));
        let k = n.map(|n| m.dir(n).norm());
        let g = (q[1] - q[0]).cross(q[2] - q[0]);
        let order = if g.dot(k[0] + k[1] + k[2]) < 0.0 { [0, 2, 1] } else { [0, 1, 2] };
        for i in order {
            self.put(q[i], k[i], col[i]);
        }
    }

    /// Prisme vertical à arêtes adoucies.
    pub fn prism(&mut self, poly: &[(f32, f32)], y0: f32, y1: f32, bevel: f32, side: Paint, top: Paint) {
        let n = poly.len();
        let shrink = |k: f32| -> Vec<(f32, f32)> {
            let (cx, cz) = poly.iter().fold((0., 0.), |a, p| (a.0 + p.0 / n as f32, a.1 + p.1 / n as f32));
            poly.iter()
                .map(|p| {
                    let (dx, dz) = (p.0 - cx, p.1 - cz);
                    let l = (dx * dx + dz * dz).sqrt().max(1e-6);
                    (p.0 - dx / l * k, p.1 - dz / l * k)
                })
                .collect()
        };
        let inner = shrink(bevel);
        let c = inner.iter().fold(V3(0., y1, 0.), |a, p| a + V3(p.0 / n as f32, 0., p.1 / n as f32));
        for i in 0..n {
            let j = (i + 1) % n;
            let at = |p: (f32, f32), y: f32| V3(p.0, y, p.1);
            self.quad(at(poly[i], y0), at(poly[i], y1 - bevel), at(poly[j], y1 - bevel), at(poly[j], y0), side);
            if bevel > 0.0 {
                self.quad(at(poly[i], y1 - bevel), at(inner[i], y1), at(inner[j], y1), at(poly[j], y1 - bevel), top.shade(1.08));
            }
            self.tri(at(inner[i], y1), c, at(inner[j], y1), top);
        }
    }

    pub fn boxy(&mut self, c: V3, s: V3, col: Paint) {
        let (x, y, z) = (s.0 / 2., s.1 / 2., s.2 / 2.);
        let p = |a: f32, b: f32, d: f32| V3(c.0 + a * x, c.1 + b * y, c.2 + d * z);
        self.quad(p(-1., 1., 1.), p(1., 1., 1.), p(1., 1., -1.), p(-1., 1., -1.), col);
        self.quad(p(-1., -1., -1.), p(1., -1., -1.), p(1., -1., 1.), p(-1., -1., 1.), col);
        self.quad(p(-1., -1., 1.), p(1., -1., 1.), p(1., 1., 1.), p(-1., 1., 1.), col);
        self.quad(p(1., -1., -1.), p(-1., -1., -1.), p(-1., 1., -1.), p(1., 1., -1.), col);
        self.quad(p(1., -1., 1.), p(1., -1., -1.), p(1., 1., -1.), p(1., 1., 1.), col);
        self.quad(p(-1., -1., -1.), p(-1., -1., 1.), p(-1., 1., 1.), p(-1., 1., -1.), col);
    }

    /// Tronc de cône lisse, axe vertical.
    pub fn cyl(&mut self, r0: f32, r1: f32, y0: f32, y1: f32, n: usize, col: Paint) {
        let slope = (r0 - r1) / (y1 - y0).abs().max(1e-6);
        for i in 0..n {
            let (a, b) = (i as f32 / n as f32 * TAU, (i + 1) as f32 / n as f32 * TAU);
            let (da, db) = (V3(a.cos(), 0., a.sin()), V3(b.cos(), 0., b.sin()));
            let (na, nb) = (da + V3(0., slope, 0.), db + V3(0., slope, 0.));
            let up = |d: V3, r: f32, y: f32| V3(d.0 * r, y, d.2 * r);
            let (p, q, r, s) = (up(da, r0, y0), up(db, r0, y0), up(db, r1, y1), up(da, r1, y1));
            self.soft([p, q, r], [na, nb, nb], col);
            self.soft([p, r, s], [na, nb, na], col);
            if r1 > 1e-4 {
                self.tri(V3(0., y1, 0.), r, s, col);
            }
        }
    }

    /// Tige entre deux points.
    pub fn rod(&mut self, a: V3, b: V3, r0: f32, r1: f32, n: usize, col: Paint) {
        let d = b - a;
        let l = d.len();
        let up = V3(0., 1., 0.);
        let axis = up.cross(d);
        let ang = (up.dot(d) / l.max(1e-6)).clamp(-1., 1.).acos();
        let rot = if axis.len() < 1e-5 { if d.1 < 0. { M4::rx(PI) } else { M4::ID } } else { M4::axis(axis, ang) };
        self.with(M4::t(a.0, a.1, a.2) * rot, |m| m.cyl(r0, r1, 0., l, n, col));
    }

    /// Boule facettée, éventuellement cabossée.
    pub fn blob(&mut self, r: V3, bumps: f32, seg: usize, col: Paint, rng: &mut Rng) {
        let rings = seg / 2 + 1;
        let mut p = vec![];
        for i in 0..=rings {
            let phi = i as f32 / rings as f32 * PI;
            let mut row: Vec<V3> = (0..seg)
                .map(|j| {
                    let th = (j as f32 + (i % 2) as f32 * 0.5) / seg as f32 * TAU;
                    let k = 1.0 - bumps * rng.unit();
                    V3(phi.sin() * th.cos() * r.0 * k, phi.cos() * r.1 * k, phi.sin() * th.sin() * r.2 * k)
                })
                .collect();
            if i == 0 || i == rings {
                let pole = row[0];
                row.iter_mut().for_each(|q| *q = pole);
            }
            p.push(row);
        }
        for i in 0..rings {
            for j in 0..seg {
                let k = (j + 1) % seg;
                let tone = col.shade(0.94 + 0.12 * rng.unit());
                self.tri(p[i][j], p[i][k], p[i + 1][k], tone);
                self.tri(p[i][j], p[i + 1][k], p[i + 1][j], tone);
            }
        }
    }

    pub fn ball(&mut self, r: f32, n: usize, col: Paint) {
        for i in 0..n {
            for j in 0..2 * n {
                let at = |i: usize, j: usize| {
                    let (p, t) = (i as f32 / n as f32 * PI, j as f32 / n as f32 * PI);
                    V3(p.sin() * t.cos(), p.cos(), p.sin() * t.sin())
                };
                let (a, b, c, d) = (at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j));
                self.soft([a * r, b * r, c * r], [a, b, c], col);
                self.soft([a * r, c * r, d * r], [a, c, d], col);
            }
        }
    }

    /// Feuille longue et arquée, partant de l'origine vers +x.
    pub fn blade(&mut self, len: f32, width: f32, rise: f32, fall: f32, col: Paint) {
        let n = 5;
        let at = |i: usize| {
            let t = i as f32 / n as f32;
            (V3(len * t, rise * (t * PI * 0.8).sin() - fall * t * t, 0.), width * (t * PI).sin().max(0.04) * (1.0 - 0.3 * t))
        };
        for i in 0..n {
            let ((p, w), (q, x)) = (at(i), at(i + 1));
            let (side, fold) = (|w: f32| V3(0., 0., w / 2.), V3(0., width * 0.12, 0.));
            self.quad(p, q, q + side(x) + fold, p + side(w) + fold, col);
            self.quad(p, p - side(w) + fold, q - side(x) + fold, q, col.shade(0.86));
        }
    }
}

pub fn hexagon(r: f32) -> Vec<(f32, f32)> {
    (0..6).map(|i| (PI / 3.0 * i as f32 + PI / 6.0).sin_cos()).map(|(s, c)| (c * r, s * r)).collect()
}

pub fn rounded_rect(w: f32, h: f32, r: f32) -> Vec<(f32, f32)> {
    let mut v = vec![];
    for (k, (sx, sy)) in [(1., 1.), (-1., 1.), (-1., -1.), (1., -1.)].into_iter().enumerate() {
        for i in 0..=5 {
            let a = (k as f32 + i as f32 / 5.0) * PI / 2.0;
            v.push((sx * (w / 2. - r) + r * a.cos(), sy * (h / 2. - r) + r * a.sin()));
        }
    }
    v
}

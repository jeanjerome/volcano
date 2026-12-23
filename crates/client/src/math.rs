//! Juste ce qu'il faut d'algèbre pour la 3D. Matrices rangées par colonnes.
use std::ops::{Add, Mul, Sub};

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct V3(pub f32, pub f32, pub f32);

impl Add for V3 {
    type Output = V3;
    fn add(self, o: V3) -> V3 {
        V3(self.0 + o.0, self.1 + o.1, self.2 + o.2)
    }
}
impl Sub for V3 {
    type Output = V3;
    fn sub(self, o: V3) -> V3 {
        V3(self.0 - o.0, self.1 - o.1, self.2 - o.2)
    }
}
impl Mul<f32> for V3 {
    type Output = V3;
    fn mul(self, k: f32) -> V3 {
        V3(self.0 * k, self.1 * k, self.2 * k)
    }
}
impl V3 {
    pub fn dot(self, o: V3) -> f32 {
        self.0 * o.0 + self.1 * o.1 + self.2 * o.2
    }
    pub fn cross(self, o: V3) -> V3 {
        V3(self.1 * o.2 - self.2 * o.1, self.2 * o.0 - self.0 * o.2, self.0 * o.1 - self.1 * o.0)
    }
    pub fn len(self) -> f32 {
        self.dot(self).sqrt()
    }
    pub fn norm(self) -> V3 {
        self * (1.0 / self.len().max(1e-9))
    }
    pub fn lerp(self, o: V3, t: f32) -> V3 {
        self + (o - self) * t
    }
}

#[derive(Clone, Copy, Debug)]
pub struct M4(pub [f32; 16]);

impl Mul for M4 {
    type Output = M4;
    fn mul(self, o: M4) -> M4 {
        let mut r = [0.0; 16];
        for c in 0..4 {
            for l in 0..4 {
                r[c * 4 + l] = (0..4).map(|k| self.0[k * 4 + l] * o.0[c * 4 + k]).sum();
            }
        }
        M4(r)
    }
}

impl M4 {
    pub const ID: M4 = M4([1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.]);

    pub fn t(x: f32, y: f32, z: f32) -> M4 {
        let mut m = M4::ID;
        (m.0[12], m.0[13], m.0[14]) = (x, y, z);
        m
    }
    pub fn s3(x: f32, y: f32, z: f32) -> M4 {
        let mut m = M4::ID;
        (m.0[0], m.0[5], m.0[10]) = (x, y, z);
        m
    }
    pub fn s(k: f32) -> M4 {
        M4::s3(k, k, k)
    }
    pub fn rx(a: f32) -> M4 {
        let (s, c) = a.sin_cos();
        M4([1., 0., 0., 0., 0., c, s, 0., 0., -s, c, 0., 0., 0., 0., 1.])
    }
    pub fn ry(a: f32) -> M4 {
        let (s, c) = a.sin_cos();
        M4([c, 0., -s, 0., 0., 1., 0., 0., s, 0., c, 0., 0., 0., 0., 1.])
    }
    pub fn rz(a: f32) -> M4 {
        let (s, c) = a.sin_cos();
        M4([c, s, 0., 0., -s, c, 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.])
    }
    pub fn axis(a: V3, ang: f32) -> M4 {
        let V3(x, y, z) = a.norm();
        let (s, c) = ang.sin_cos();
        let k = 1.0 - c;
        M4([
            x * x * k + c, y * x * k + z * s, z * x * k - y * s, 0.,
            x * y * k - z * s, y * y * k + c, z * y * k + x * s, 0.,
            x * z * k + y * s, y * z * k - x * s, z * z * k + c, 0.,
            0., 0., 0., 1.,
        ])
    }
    pub fn persp(fovy: f32, aspect: f32, near: f32, far: f32) -> M4 {
        let f = 1.0 / (fovy / 2.0).tan();
        let mut m = [0.0; 16];
        (m[0], m[5]) = (f / aspect, f);
        m[10] = (far + near) / (near - far);
        m[11] = -1.0;
        m[14] = 2.0 * far * near / (near - far);
        M4(m)
    }
    pub fn ortho(h: f32, near: f32, far: f32) -> M4 {
        let mut m = M4::s3(1.0 / h, 1.0 / h, -2.0 / (far - near));
        m.0[14] = -(far + near) / (far - near);
        m
    }
    pub fn look(eye: V3, at: V3) -> M4 {
        let z = (eye - at).norm();
        let x = V3(0., 1., 0.).cross(z).norm();
        let y = z.cross(x);
        M4([x.0, y.0, z.0, 0., x.1, y.1, z.1, 0., x.2, y.2, z.2, 0., -x.dot(eye), -y.dot(eye), -z.dot(eye), 1.])
    }
    /// Un plan z = 0 gradué en pixels, origine au centre, avec une légère perspective.
    pub fn screen(w: f32, h: f32) -> M4 {
        let mut m = [0.0; 16];
        (m[0], m[5], m[10], m[11], m[15]) = (2.0 / w, 2.0 / h, -1.0 / 1400.0, -1.0 / 1500.0, 1.0);
        M4(m)
    }
    pub fn apply(&self, v: V3) -> [f32; 4] {
        let m = &self.0;
        std::array::from_fn(|l| m[l] * v.0 + m[4 + l] * v.1 + m[8 + l] * v.2 + m[12 + l])
    }
    pub fn point(&self, v: V3) -> V3 {
        let r = self.apply(v);
        V3(r[0], r[1], r[2])
    }
    pub fn dir(&self, v: V3) -> V3 {
        self.point(v) - self.point(V3(0., 0., 0.))
    }
}

pub fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0., 1.)).powi(3)
}
pub fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3.0 - 2.0 * t)
}
/// Dépasse un peu la cible avant de s'y poser.
pub fn spring(t: f32) -> f32 {
    let t = t.clamp(0., 1.) - 1.0;
    1.0 + 2.4 * t * t * t + 1.4 * t * t
}
/// Chute suivie de deux rebonds : hauteur restante, de 1 à 0.
pub fn drop_bounce(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    if t < 0.45 {
        1.0 - (t / 0.45).powi(2)
    } else if t < 0.78 {
        let u = (t - 0.45) / 0.33;
        0.16 * 4.0 * u * (1.0 - u)
    } else {
        let u = (t - 0.78) / 0.22;
        0.04 * 4.0 * u * (1.0 - u)
    }
}

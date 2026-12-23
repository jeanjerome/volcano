//! Synthèse des bruitages, sans dépendance au navigateur : chaque son est calculé
//! une fois en stéréo, puis rejoué.
//!
//! Un choc excite un groupe de résonateurs (les modes propres de l'objet frappé),
//! un souffle est un bruit au filtre mobile, et tous passent dans la même pièce.

use domain::Rng;
use std::f32::consts::{PI, TAU};

pub const RATE: f32 = 44_100.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Clip {
    Dice,
    Card,
    Bridge,
    Post,
    Citadel,
    Eruption,
    Chime,
    Omen,
    Turn,
    Win,
    No,
}

impl Clip {
    pub const ALL: [Clip; 11] = [
        Clip::Card,
        Clip::Turn,
        Clip::Dice,
        Clip::Post,
        Clip::Bridge,
        Clip::No,
        Clip::Chime,
        Clip::Citadel,
        Clip::Omen,
        Clip::Eruption,
        Clip::Win,
    ];

    /// Les deux voies, gauche et droite, avec une crête à 0,9.
    pub fn render(self) -> [Vec<f32>; 2] {
        match self {
            Clip::Dice => dice(),
            Clip::Card => card(),
            Clip::Bridge => bridge(),
            Clip::Post => post(),
            Clip::Citadel => citadel(),
            Clip::Eruption => eruption(),
            Clip::Chime => chime(),
            Clip::Omen => omen(),
            Clip::Turn => turn(),
            Clip::Win => win(),
            Clip::No => no(),
        }
    }
}

// ——— Matières : (rapport à la fondamentale, amplitude, durée relative) ———

type Modes = &'static [(f32, f32, f32)];

const MARIMBA: Modes = &[(1.0, 1.0, 1.0), (3.93, 0.28, 0.3), (9.4, 0.1, 0.1)];
const BAMBOO: Modes = &[(1.0, 1.0, 1.0), (2.32, 0.55, 0.6), (3.87, 0.35, 0.4), (6.1, 0.2, 0.25)];
const WOOD: Modes = &[(1.0, 1.0, 1.0), (1.71, 0.7, 0.8), (2.63, 0.5, 0.6), (4.2, 0.3, 0.4), (6.7, 0.15, 0.25)];
const STONE: Modes = &[(1.0, 1.0, 1.0), (1.37, 0.8, 0.9), (2.09, 0.7, 0.7), (2.91, 0.5, 0.6), (4.43, 0.4, 0.4), (6.89, 0.25, 0.3)];
const RESIN: Modes = &[(1.0, 1.0, 1.0), (1.62, 0.8, 0.8), (2.41, 0.6, 0.6), (3.17, 0.35, 0.5)];
const SKIN: Modes = &[(1.0, 1.0, 1.0), (1.59, 0.5, 0.6), (2.14, 0.35, 0.45), (2.65, 0.2, 0.35), (3.6, 0.12, 0.2)];
/// Bol de bronze : les paires de modes voisins battent lentement.
const BOWL: Modes = &[(1.0, 1.0, 1.0), (1.004, 0.7, 0.95), (2.71, 0.5, 0.7), (2.722, 0.35, 0.65), (5.15, 0.22, 0.4), (8.2, 0.08, 0.2)];
const SHELL: Modes = &[(1.0, 1.0, 1.0), (2.57, 0.4, 0.5), (4.9, 0.15, 0.25)];

struct Hit {
    at: f32,
    pan: f32,
    vol: f32,
    freq: f32,
    /// Temps, en secondes, pour que la fondamentale perde 60 dB.
    ring: f32,
    /// Durée du contact, en millisecondes : court, le choc est dur et brillant.
    contact: f32,
}

struct Mix {
    dry: [Vec<f32>; 2],
    rng: Rng,
}

impl Mix {
    fn new(len: f32, seed: u64) -> Self {
        let n = (len * RATE) as usize;
        Mix { dry: [vec![0.0; n], vec![0.0; n]], rng: Rng::new(seed) }
    }

    /// Tirage uniforme dans `a..b`.
    fn any(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.rng.unit()
    }

    fn hit(&mut self, modes: Modes, h: Hit) {
        let start = (h.at * RATE) as usize;
        let n = self.dry[0].len();
        if start >= n {
            return;
        }
        let (l, r) = pan(h.pan);
        let width = ((h.contact * 0.001 * RATE) as usize).max(2);
        // Une bosse lisse d'aire 1, un peu rugueuse comme un vrai contact.
        let push: Vec<f32> = (0..width)
            .map(|i| (1.0 - (TAU * (i as f32 + 0.5) / width as f32).cos()) / width as f32 * (1.0 + 0.5 * self.any(-1.0, 1.0)))
            .collect();
        for &(ratio, amp, len) in modes {
            let w = TAU * h.freq * ratio / RATE;
            if w > 0.9 * PI {
                continue;
            }
            let ring = h.ring * len;
            let decay = (-6.9 / (ring * RATE)).exp();
            let (a, b, k) = (2.0 * decay * w.cos(), decay * decay, w.sin() * amp * h.vol);
            let (mut y1, mut y2) = (0.0f32, 0.0f32);
            let end = (start + width + (ring * 1.3 * RATE) as usize).min(n);
            for (i, t) in (start..end).enumerate() {
                let y = a * y1 - b * y2 + k * push.get(i).copied().unwrap_or(0.0);
                (y2, y1) = (y1, y);
                self.dry[0][t] += y * l;
                self.dry[1][t] += y * r;
            }
        }
    }

    /// Bruit dans un filtre passe-bande. `shape` donne, pour un temps de 0 à 1,
    /// la fréquence du filtre, le volume et la position.
    fn breath(&mut self, at: f32, len: f32, q: f32, shape: impl Fn(f32) -> (f32, f32, f32)) {
        self.filtered(at, len, q, true, shape);
    }

    /// Comme `breath`, avec un filtre passe-bas : grondements et souffles graves.
    fn roar(&mut self, at: f32, len: f32, q: f32, shape: impl Fn(f32) -> (f32, f32, f32)) {
        self.filtered(at, len, q, false, shape);
    }

    fn filtered(&mut self, at: f32, len: f32, q: f32, band: bool, shape: impl Fn(f32) -> (f32, f32, f32)) {
        let start = (at * RATE) as usize;
        let count = (len * RATE) as usize;
        let (mut s1, mut s2) = (0.0f32, 0.0f32);
        let (mut g, mut vol, mut side) = (0.0, 0.0, (0.0, 0.0));
        for i in 0..count.min(self.dry[0].len().saturating_sub(start)) {
            if i % 32 == 0 {
                let (f, v, p) = shape(i as f32 / count as f32);
                g = (PI * f.clamp(20.0, 0.45 * RATE) / RATE).tan();
                vol = v;
                side = pan(p);
            }
            let x = self.rng.unit() * 2.0 - 1.0;
            let v1 = (s1 + g * (x - s2)) / (1.0 + g * (g + 1.0 / q));
            let v2 = s2 + g * v1;
            (s1, s2) = (2.0 * v1 - s1, 2.0 * v2 - s2);
            let y = vol * if band { v1 / q } else { v2 };
            self.dry[0][start + i] += y * side.0;
            self.dry[1][start + i] += y * side.1;
        }
    }

    /// Note grave dont la hauteur glisse de `from` à `to`.
    fn boom(&mut self, at: f32, len: f32, from: f32, to: f32, vol: f32) {
        let start = (at * RATE) as usize;
        let count = (len * RATE) as usize;
        let mut phase = 0.0f32;
        for i in 0..count.min(self.dry[0].len().saturating_sub(start)) {
            let u = i as f32 / count as f32;
            phase = (phase + (to + (from - to) * (-7.0 * u).exp()) / RATE).fract();
            let y = (phase * TAU).sin() * vol * (1.0 - u).powi(2) * (u * 150.0).min(1.0);
            self.dry[0][start + i] += y * 0.7;
            self.dry[1][start + i] += y * 0.7;
        }
    }

    /// Écrête en douceur : ajoute les harmoniques qui rendent un grave audible
    /// sur de petits haut-parleurs.
    fn drive(&mut self, k: f32) {
        for x in self.dry.iter_mut().flatten() {
            *x = (*x * k).tanh() / k.tanh();
        }
    }

    /// Ajoute la pièce, ôte le continu, éteint la fin et règle la crête.
    fn finish(self, wet: f32, size: f32) -> [Vec<f32>; 2] {
        let room = reverb(&self.dry, size);
        let mut out = self.dry;
        let mut peak = 1e-6f32;
        for (ch, tail) in out.iter_mut().zip(&room) {
            let (mut x1, mut y1) = (0.0, 0.0);
            let n = ch.len();
            let fade = 0.12 * RATE;
            for (i, (x, w)) in ch.iter_mut().zip(tail).enumerate() {
                let v = *x + wet * w;
                let y = v - x1 + 0.9965 * y1;
                (x1, y1) = (v, y);
                *x = y * ((n - 1 - i) as f32 / fade).min(1.0);
                peak = peak.max(x.abs());
            }
        }
        for x in out.iter_mut().flatten() {
            *x *= 0.9 / peak;
        }
        out
    }
}

/// Gains gauche et droite à puissance constante, de -1 à 1.
fn pan(p: f32) -> (f32, f32) {
    let a = (p.clamp(-1.0, 1.0) + 1.0) * PI / 4.0;
    (a.cos(), a.sin())
}

/// Réverbération de Schroeder : huit peignes amortis puis quatre passe-tout par voie.
fn reverb(dry: &[Vec<f32>; 2], size: f32) -> [Vec<f32>; 2] {
    const COMBS: [usize; 8] = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];
    const PASSES: [usize; 4] = [556, 441, 341, 225];
    [0, 1].map(|side| {
        let spread = side * 23;
        // Un peu de chaque voie passe dans l'autre, comme dans une vraie pièce.
        let feed: Vec<f32> = dry[side].iter().zip(&dry[1 - side]).map(|(a, b)| 0.7 * a + 0.3 * b).collect();
        let mut out = vec![0.0; feed.len()];
        for len in COMBS {
            let mut line = vec![0.0f32; len + spread];
            let (mut k, mut low) = (0, 0.0f32);
            for (x, y) in feed.iter().zip(&mut out) {
                let v = line[k];
                low = v * 0.68 + low * 0.32;
                line[k] = x + low * size;
                k = if k + 1 == line.len() { 0 } else { k + 1 };
                *y += v * 0.125;
            }
        }
        for len in PASSES {
            let mut line = vec![0.0f32; len + spread];
            let mut k = 0;
            for y in &mut out {
                let v = line[k];
                line[k] = *y + v * 0.5;
                *y = v - *y;
                k = if k + 1 == line.len() { 0 } else { k + 1 };
            }
        }
        out
    })
}

// ——— Les sons du jeu ———

/// Deux dés sur une table de bois. Les instants suivent les rebonds dessinés par
/// `scene::dice` : contacts à 45 %, 78 % et 100 % de 1,35 s, second dé 70 ms après.
fn dice() -> [Vec<f32>; 2] {
    let mut m = Mix::new(2.1, 11);
    for die in 0..2 {
        let late = die as f32 * 0.07;
        let tone = 2150.0 + 330.0 * die as f32;
        for (at, vol, side) in [(0.6075, 1.0, -0.4), (1.053, 0.5, -0.1), (1.35, 0.2, 0.05)] {
            // Un cube touche par un coin, puis bascule sur une arête.
            for (gap, k) in [(0.0, 1.0), (0.021, 0.45), (0.048, 0.22)] {
                let at = at + late + gap * m.any(0.8, 1.3);
                let (vol, p) = (vol * k, side + 0.15 * die as f32);
                let freq = tone * m.any(0.93, 1.08);
                m.hit(RESIN, Hit { at, pan: p, vol: vol * 0.9, freq, ring: 0.05, contact: 0.25 });
                let freq = 205.0 * m.any(0.94, 1.07);
                m.hit(WOOD, Hit { at, pan: p, vol, freq, ring: 0.2, contact: 1.1 });
            }
        }
    }
    m.finish(0.16, 0.7)
}

/// Une carte qui glisse sur le tapis puis se pose.
fn card() -> [Vec<f32>; 2] {
    let mut m = Mix::new(0.5, 23);
    m.breath(0.0, 0.17, 0.8, |u| (2300.0 + 3800.0 * u, 0.55 * (PI * u).sin().powi(2), 0.5 * u - 0.25));
    m.breath(0.135, 0.05, 0.7, |u| (1700.0 - 600.0 * u, 0.9 * (1.0 - u).powi(3), 0.2));
    m.hit(WOOD, Hit { at: 0.137, pan: 0.2, vol: 0.22, freq: 260.0, ring: 0.07, contact: 2.5 });
    m.finish(0.1, 0.6)
}

/// Des bambous que l'on cale l'un après l'autre.
fn bridge() -> [Vec<f32>; 2] {
    let mut m = Mix::new(1.5, 37);
    for (at, freq, vol, p) in [(0.2, 392.0, 1.0, -0.3), (0.31, 494.0, 0.7, 0.05), (0.42, 440.0, 0.85, 0.3), (0.475, 587.0, 0.35, 0.4)] {
        m.hit(BAMBOO, Hit { at, pan: p, vol, freq, ring: 0.26, contact: 0.7 });
        m.breath(at, 0.03, 1.2, |u| (freq * 5.0, 0.35 * vol * (1.0 - u).powi(4), p));
    }
    m.finish(0.22, 0.76)
}

/// Un pieu enfoncé dans le sable, à deux coups de maillet.
fn post() -> [Vec<f32>; 2] {
    let mut m = Mix::new(1.5, 41);
    for (at, vol, freq) in [(0.2, 1.0, 148.0), (0.43, 0.75, 161.0)] {
        m.hit(WOOD, Hit { at, pan: -0.05, vol, freq, ring: 0.3, contact: 1.6 });
        m.hit(BAMBOO, Hit { at, pan: 0.1, vol: vol * 0.25, freq: freq * 5.2, ring: 0.09, contact: 0.6 });
        m.boom(at, 0.22, 120.0, 62.0, 0.6 * vol);
        m.breath(at + 0.01, 0.2, 0.6, |u| (2600.0 - 1300.0 * u, 0.22 * vol * (1.0 - u).powi(3), 0.1));
    }
    m.finish(0.2, 0.74)
}

/// Un bloc de pierre que l'on traîne, qui tombe en place, et quelques graviers.
fn citadel() -> [Vec<f32>; 2] {
    let mut m = Mix::new(2.3, 53);
    for i in 0..26 {
        let at = 0.01 * i as f32 + m.any(0.0, 0.01);
        let (vol, freq) = (0.06 + 0.004 * i as f32, m.any(300.0, 620.0));
        m.hit(STONE, Hit { at, pan: -0.3 + 0.01 * i as f32, vol, freq, ring: 0.05, contact: 0.8 });
    }
    for (at, vol, freq) in [(0.3, 1.0, 118.0), (0.37, 0.5, 171.0)] {
        m.hit(STONE, Hit { at, pan: 0.0, vol, freq, ring: 0.38, contact: 1.4 });
        m.boom(at, 0.45, 105.0, 44.0, 0.9 * vol);
    }
    m.roar(0.3, 0.5, 0.7, |u| (900.0 - 700.0 * u, 0.6 * (1.0 - u).powi(3), 0.0));
    for _ in 0..13 {
        let late = m.any(0.0, 1.0);
        let (at, p, freq) = (0.45 + 0.75 * late * late, m.any(-0.7, 0.7), m.any(900.0, 2300.0));
        m.hit(STONE, Hit { at, pan: p, vol: 0.16 * (1.0 - 0.75 * late), freq, ring: 0.05, contact: 0.4 });
    }
    m.finish(0.28, 0.8)
}

/// Détonation, grondement irrégulier, chute de blocs et crépitement de lave.
fn eruption() -> [Vec<f32>; 2] {
    let mut m = Mix::new(5.2, 67);
    m.boom(0.0, 1.9, 125.0, 34.0, 1.1);
    m.roar(0.0, 1.3, 0.8, |u| (160.0 + 2600.0 * (-6.0 * u).exp(), 1.7 * (u * 90.0).min(1.0) * (1.0 - u).powi(2), 0.0));
    // Le panache pousse par bouffées : deux grondements indépendants, un de chaque côté.
    for p in [-0.65, 0.65] {
        let gusts: Vec<f32> = (0..34).map(|_| m.any(0.25, 1.0)).collect();
        m.roar(0.05, 4.4, 0.9, |u| {
            let x = u * 32.0;
            let (i, k) = (x as usize, x.fract());
            let gust = gusts[i] + (gusts[i + 1] - gusts[i]) * k * k * (3.0 - 2.0 * k);
            (130.0 + 260.0 * gust * (1.0 - u), 2.3 * gust * (u * 9.0).min(1.0) * (1.0 - u).powf(1.6), p)
        });
    }
    m.drive(1.5);
    for _ in 0..30 {
        let late = m.any(0.0, 1.0);
        let (at, p, big) = (0.45 + 2.9 * late, m.any(-0.9, 0.9), m.any(0.0, 1.0));
        let vol = (0.12 + 0.4 * big * big) * (1.0 - 0.7 * late);
        m.hit(STONE, Hit { at, pan: p, vol, freq: 620.0 - 440.0 * big, ring: 0.1 + 0.16 * big, contact: 0.7 + big });
    }
    for _ in 0..90 {
        let late = m.any(0.0, 1.0);
        let (at, p, f, v) = (0.3 + 3.6 * late, m.any(-1.0, 1.0), m.any(2200.0, 6500.0), m.any(0.02, 0.16));
        m.breath(at, 0.012, 2.0, |u| (f, v * (1.0 - late) * (1.0 - u).powi(2) * 3.0, p));
    }
    m.breath(0.1, 4.2, 0.5, |u| (3600.0 - 1800.0 * u, 0.1 * (u * 6.0).min(1.0) * (1.0 - u).powi(2), 0.0));
    m.finish(0.3, 0.86)
}

/// Un présage tiré : quelques coquillages suspendus qui s'entrechoquent.
fn chime() -> [Vec<f32>; 2] {
    let mut m = Mix::new(2.0, 71);
    for (i, freq) in [1174.7, 1480.0, 1760.0, 2349.3, 1975.5].into_iter().enumerate() {
        let (at, p) = (0.03 + 0.075 * i as f32 + m.any(0.0, 0.03), 0.3 * i as f32 - 0.6);
        m.hit(SHELL, Hit { at, pan: p, vol: 0.8 - 0.1 * i as f32, freq, ring: 0.9, contact: 0.35 });
    }
    m.finish(0.35, 0.84)
}

/// Un présage joué : un souffle monte pendant que la carte tourne, puis un bol de
/// bronze sonne quand sa scène sort du cadre, 0,75 s plus tard.
fn omen() -> [Vec<f32>; 2] {
    let mut m = Mix::new(4.2, 83);
    m.breath(0.0, 1.0, 2.2, |u| {
        let swell = if u < 0.72 { (u / 0.72).powi(2) } else { ((1.0 - u) / 0.28).powi(2) };
        (320.0 + 1500.0 * u * u, 1.3 * swell, (u * 9.0).sin() * 0.7)
    });
    m.hit(BOWL, Hit { at: 0.75, pan: -0.1, vol: 0.8, freq: 293.7, ring: 4.2, contact: 2.2 });
    m.hit(BOWL, Hit { at: 0.77, pan: 0.2, vol: 0.4, freq: 440.0, ring: 3.2, contact: 2.0 });
    m.hit(SKIN, Hit { at: 0.75, pan: 0.0, vol: 0.7, freq: 73.4, ring: 0.9, contact: 3.0 });
    for (i, freq) in [1174.7, 1760.0, 1480.0, 2349.3, 1975.5, 2960.0].into_iter().enumerate() {
        let (at, p) = (0.95 + 0.13 * i as f32 + m.any(0.0, 0.05), m.any(-0.8, 0.8));
        m.hit(SHELL, Hit { at, pan: p, vol: 0.17 - 0.015 * i as f32, freq, ring: 1.1, contact: 0.35 });
    }
    m.finish(0.4, 0.88)
}

fn marimba(m: &mut Mix, at: f32, freq: f32, vol: f32, p: f32) {
    // Les lames graves résonnent plus longtemps que les aiguës.
    let ring = 1.5 * (293.7 / freq).powf(0.6);
    m.hit(MARIMBA, Hit { at, pan: p, vol, freq, ring, contact: 1.1 });
    m.hit(WOOD, Hit { at, pan: p, vol: vol * 0.12, freq: 720.0, ring: 0.04, contact: 0.6 });
}

/// À toi de jouer : deux lames de marimba, une quinte montante.
fn turn() -> [Vec<f32>; 2] {
    let mut m = Mix::new(1.8, 97);
    marimba(&mut m, 0.0, 440.0, 0.8, -0.2);
    marimba(&mut m, 0.15, 659.3, 0.9, 0.2);
    m.finish(0.28, 0.82)
}

/// Victoire : tambours, phrase de marimba en ré et accord final au bol.
fn win() -> [Vec<f32>; 2] {
    const BEAT: f32 = 0.16;
    let mut m = Mix::new(5.4, 101);
    for (step, vol) in [(0, 1.0), (3, 0.6), (4, 0.8), (6, 0.6), (7, 0.7), (8, 1.0), (11, 0.6), (12, 0.9), (13, 0.7), (14, 0.8), (15, 0.9), (16, 1.2)] {
        let at = step as f32 * BEAT;
        m.hit(SKIN, Hit { at, pan: -0.15, vol: vol * 0.75, freq: 92.0, ring: 0.6, contact: 2.2 });
        m.breath(at, 0.03, 0.8, |u| (1100.0, 0.25 * vol * (1.0 - u).powi(3), -0.15));
    }
    let tune = [(0, 293.7), (2, 370.0), (3, 440.0), (4, 587.3), (6, 493.9), (7, 440.0), (8, 587.3), (10, 659.3), (11, 740.0), (12, 880.0), (14, 740.0), (15, 880.0)];
    for (step, freq) in tune {
        let at = step as f32 * BEAT + m.any(0.0, 0.008);
        marimba(&mut m, at, freq, 0.75, (freq - 550.0) / 900.0);
        marimba(&mut m, at + 0.006, freq / 2.0, 0.35, -0.3);
    }
    let end = 16.0 * BEAT;
    for (i, freq) in [293.7, 440.0, 587.3, 740.0, 1174.7].into_iter().enumerate() {
        marimba(&mut m, end + 0.018 * i as f32, freq, 0.7, 0.3 * i as f32 - 0.6);
    }
    m.hit(BOWL, Hit { at: end, pan: 0.0, vol: 0.45, freq: 293.7, ring: 3.5, contact: 1.8 });
    m.finish(0.32, 0.85)
}

/// Coup refusé : deux tapes étouffées sur un tronc creux.
fn no() -> [Vec<f32>; 2] {
    let mut m = Mix::new(0.7, 109);
    for (at, freq, vol) in [(0.0, 196.0, 0.9), (0.12, 155.6, 1.0)] {
        m.hit(BAMBOO, Hit { at, pan: 0.0, vol, freq, ring: 0.17, contact: 2.4 });
    }
    m.finish(0.12, 0.65)
}

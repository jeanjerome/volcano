//! Dauphins et requins de passage. Pur décor : chaque navigateur a les siens.
use crate::{app::*, gl::*, math::*, models};
use domain::Table;
use std::f32::consts::{PI, TAU};

/// Hauteur de l'eau, comme dans `gl`.
const SEA: f32 = -0.06;
/// Longueur et hauteur d'un bond de dauphin.
const LEAP: f32 = 2.0;
const HOP: f32 = 0.5;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// Une bande, avec son effectif et le nombre de bonds.
    Dolphins(usize, usize),
    Shark,
}

struct Visit {
    kind: Kind,
    from: V3,
    dir: V3,
    start: f64,
    /// Animaux hors de l'eau à l'image précédente, pour repérer les éclaboussures.
    out: [bool; 3],
}

#[derive(Default)]
pub struct Fauna {
    visit: Option<Visit>,
    next: Option<f64>,
}

/// Position et orientation d'un animal.
struct Pose {
    p: V3,
    yaw: f32,
    pitch: f32,
}

impl Kind {
    fn length(self) -> f32 {
        match self {
            Kind::Dolphins(_, leaps) => leaps as f32 * LEAP,
            Kind::Shark => 5.0,
        }
    }
    fn speed(self) -> f32 {
        match self {
            Kind::Dolphins(..) => 1.45,
            Kind::Shark => 0.75,
        }
    }
    fn size(self) -> f32 {
        match self {
            Kind::Dolphins(..) => 1.25,
            Kind::Shark => 1.35,
        }
    }
    fn count(self) -> usize {
        match self {
            Kind::Dolphins(n, _) => n,
            Kind::Shark => 1,
        }
    }
}

/// Décalage du k-ième animal de la bande : retard en secondes, écart latéral.
fn rank(k: usize) -> (f32, f32) {
    [(0.0, 0.0), (0.28, 0.46), (0.55, -0.42)][k]
}

impl Visit {
    /// `None` hors de la traversée.
    fn pose(&self, k: usize, age: f32) -> Option<Pose> {
        let (late, aside) = rank(k);
        let s = (age - late) * self.kind.speed();
        let len = self.kind.length();
        if !(0.0..=len).contains(&s) {
            return None;
        }
        let side = V3(-self.dir.2, 0., self.dir.0);
        // Hauteur, écart, et leurs pentes le long du trajet.
        let (y, dy, z, dz) = match self.kind {
            Kind::Dolphins(..) => {
                let a = s / LEAP * TAU;
                (-0.08 - HOP * a.cos(), HOP * TAU / LEAP * a.sin(), aside, 0.0)
            }
            Kind::Shark => {
                // Il monte, nage à fleur d'eau, silhouette visible, puis replonge.
                let up = smooth(s / 1.1) * smooth((len - s) / 1.1);
                let wag = s * 5.5;
                (-0.5 + 0.53 * up, 0.0, 0.3 * (s * 1.3).sin() + 0.02 * wag.sin(), 0.39 * (s * 1.3).cos() + 0.16 * wag.cos())
            }
        };
        let p = self.from + self.dir * s + side * z + V3(0., SEA + y, 0.);
        let d = self.dir + side * dz;
        Some(Pose { p, yaw: -d.2.atan2(d.0), pitch: dy.atan() })
    }

    fn over(&self, now: f64) -> bool {
        (now - self.start) as f32 > self.kind.length() / self.kind.speed() + 1.0
    }
}

/// Disques à contourner : îlots, pontons et récifs.
fn obstacles(a: &App, table: &Table) -> Vec<(V3, f32)> {
    let t = &a.topo;
    let mut v: Vec<(V3, f32)> = (0..t.hexes.len()).map(|i| (models::tile_pos(t, i), 1.4)).collect();
    for &e in &t.moorings {
        let ((p, _), c) = (models::edge_pos(t, e), models::tile_pos(t, t.edges[e].tiles[0]));
        v.push((p + V3(p.0 - c.0, 0., p.2 - c.2).norm() * 0.65, 1.0));
    }
    v.extend(models::reefs(table).into_iter().map(|(p, r)| (p, r + 0.35)));
    v
}

/// Cherche un passage libre et visible. Selon la vue, il peut ne pas y en avoir.
fn route(a: &App, table: &Table, kind: Kind) -> Option<(V3, V3)> {
    let r = || js_sys::Math::random() as f32;
    let (reach, len) = (models::reach(&a.topo), kind.length());
    let walls = obstacles(a, table);
    let (left, right, bottom) = a.margins();
    // En jeu, la mer reste dégagée à gauche, sous les fiches des joueurs.
    let cards = if a.screen == Screen::Game { 30. + 90. * a.view.as_ref().map_or(0, |v| v.players.len()) as f32 } else { f32::MAX };
    let (w, h) = a.r.size;
    let seen = |p: V3| {
        let q = a.project(p);
        let (x, y) = (q.0 + w / 2., h / 2. - q.1);
        let aside = x > 25. && x < left - 35. && y > cards && y < h - 25.;
        aside || (x > left + 25. && x < w - right - 25. && y > 25. && y < h - bottom - 15.)
    };
    (0..300).find_map(|_| {
        let (at, turn, far) = (r() * TAU, r() * TAU, reach + 0.6 + 3.2 * r());
        let (mid, dir) = (V3(at.cos() * far, 0., at.sin() * far), V3(turn.cos(), 0., turn.sin()));
        let from = mid - dir * (len / 2.);
        let path: Vec<V3> = (0..=14).map(|i| from + dir * (len * i as f32 / 14.)).collect();
        let free = path.iter().all(|p| walls.iter().all(|(c, r)| (p.0 - c.0).hypot(p.2 - c.2) > *r + if kind == Kind::Shark { 0.1 } else { 0.35 }));
        (free && path.iter().filter(|p| seen(**p)).count() >= 11).then_some((from, dir))
    })
}

impl App {
    /// Fait vivre la mer : une visite de temps en temps, jamais deux à la fois.
    pub fn swim(&mut self) {
        let r = || js_sys::Math::random();
        let now = self.now;
        let next = *self.fauna.next.get_or_insert(now + 5.0 + 7.0 * r());
        if let Some(mut v) = self.fauna.visit.take() {
            if v.over(now) {
                self.fauna.next = Some(now + 18.0 + 27.0 * r());
                return;
            }
            self.splash(&mut v);
            self.fauna.visit = Some(v);
        } else if now >= next {
            let kind = if r() < 0.6 { Kind::Dolphins(2 + (r() < 0.5) as usize, 2 + (r() < 0.6) as usize) } else { Kind::Shark };
            let Some(table) = self.view.as_ref().map(|v| &v.table) else { return };
            match route(self, table, kind) {
                Some((from, dir)) => self.fauna.visit = Some(Visit { kind, from, dir, start: now, out: [false; 3] }),
                None => self.fauna.next = Some(now + 2.0),
            }
        }
    }

    fn splash(&mut self, v: &mut Visit) {
        if v.kind == Kind::Shark {
            return;
        }
        let r = || js_sys::Math::random() as f32;
        for k in 0..v.kind.count() {
            let pose = v.pose(k, (self.now - v.start) as f32);
            let out = pose.as_ref().is_some_and(|q| q.p.1 > SEA);
            if let Some(q) = pose.filter(|_| out != v.out[k]) {
                // Le plongeon éclabousse plus que la sortie.
                for _ in 0..if out { 9 } else { 18 } {
                    let (a, s) = (r() * TAU, 0.15 + 0.4 * r());
                    self.sparks.push(Spark {
                        p: V3(q.p.0, SEA + 0.03, q.p.2) + V3(a.cos(), 0., a.sin()) * 0.06,
                        v: V3(a.cos() * s, 0.7 + 0.9 * r(), a.sin() * s) + v.dir * 0.35,
                        born: self.now,
                        life: 0.45 + 0.3 * r(),
                        size: 0.025 + 0.03 * r(),
                        col: [0.9, 0.97, 1.0],
                        light: 0.0,
                        fall: 4.5,
                        screen: false,
                    });
                }
            }
            v.out[k] = out;
        }
    }
}

pub fn draw(a: &App, f: &mut Frame) {
    let Some(v) = &a.fauna.visit else { return };
    let age = (a.now - v.start) as f32;
    let model = if v.kind == Kind::Shark { Model::Shark } else { Model::Dolphin };
    for k in 0..v.kind.count() {
        if let Some(q) = v.pose(k, age).filter(|q| q.p.1 > SEA - 0.48) {
            f.world.push(Draw::new(model, M4::t(q.p.0, q.p.1, q.p.2) * M4::ry(q.yaw) * M4::rz(q.pitch) * M4::s(v.kind.size())));
        }
    }
    if v.kind == Kind::Shark {
        wake(v, age, f);
    }
}

/// Deux traînées d'écume qui s'écartent derrière l'aileron.
fn wake(v: &Visit, age: f32, f: &mut Frame) {
    for i in 0..22 {
        let old = 0.1 + i as f32 * 0.075;
        let Some(q) = v.pose(0, age - old) else { continue };
        // L'écume suit l'émersion : rien tant que le dos est sous l'eau.
        let up = ((q.p.1 - SEA + 0.12) / 0.14).clamp(0., 1.);
        let u = old / 1.8;
        let side = V3(q.yaw.sin(), 0., q.yaw.cos());
        for s in [-1.0, 1.0] {
            let p = V3(q.p.0, SEA + 0.035, q.p.2) + side * (s * (0.1 + 0.24 * u));
            f.world_sprites.push(Sprite { p, size: 0.05 + 0.035 * u, col: [0.85, 0.95, 0.97], alpha: 0.5 * up * (1.0 - u) * (PI * (u + 0.25).min(0.5)).sin(), light: 0.0 });
        }
    }
}

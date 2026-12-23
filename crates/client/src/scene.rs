//! Compose l'image : place la caméra, le plateau, les pièces, les dés et les cartes.
use crate::{app::*, gl::*, math::*, models, models::Face};
use domain::*;
use std::f32::consts::{PI, TAU};

const FOV: f32 = 0.56;
const SPOT: [f32; 3] = [1.9, 1.55, 0.7];

pub fn compose(a: &mut App) -> Frame {
    let (w, h) = a.r.fit();
    let t = a.now as f32;
    camera(a, w, h);
    let mut f = Frame { vp: Some(a.vp), eye: a.eye, time: t % 1000.0, ..Frame::default() };
    let Some(v) = a.view.clone() else { return f };
    world(a, &v, &mut f, t);
    smoke(a, &v, &mut f, t);
    sparks(a, &mut f);
    if a.screen == Screen::Game {
        hand(a, &v, &mut f, t);
        flights(a, &mut f);
        dice(a, &mut f);
        show(a, &mut f, t);
    }
    f
}

fn camera(a: &mut App, w: f32, h: f32) {
    let home = a.screen != Screen::Game;
    if home {
        a.cam.goal.0 += a.dt * 0.06;
    }
    let k = 1.0 - (-a.dt * 7.0).exp();
    let k_yaw = if home { 1.0 } else { k };
    a.cam.yaw += (a.cam.goal.0 - a.cam.yaw) * k_yaw;
    a.cam.pitch += (a.cam.goal.1 - a.cam.pitch) * k;
    a.cam.zoom += (a.cam.goal.2 - a.cam.zoom) * k;
    let (left, right, bottom) = match a.screen {
        Screen::Home | Screen::Lobby => (470.0f32.min(w * 0.5), 0.0, 0.0),
        Screen::Game => (LEFT, RIGHT, BOTTOM),
    };
    // Distance qui fait tenir l'archipel dans l'espace laissé libre.
    let (tan, p) = ((FOV / 2.0).tan(), a.cam.pitch);
    let (fw, fh) = ((w - left - right).max(200.0), (h - bottom - 30.0).max(200.0));
    // Cadrage réglé sur l'archipel d'origine, mis à l'échelle de celui-ci.
    let k = models::reach(&a.topo) / models::REACH_REF;
    let across = 6.6 * k * w / (fw * tan * w / h);
    let along = (5.6 * k * p.sin() + 0.9 * p.cos()) * h / (fh * tan);
    let dist = across.max(along) * a.cam.zoom + 1.5;
    let (sy, cy) = a.cam.yaw.sin_cos();
    let eye = a.cam.aim + V3(sy * p.cos(), p.sin(), cy * p.cos()) * dist;
    let shift = M4::t((left - right) / w, bottom / h, 0.0);
    a.vp = shift * M4::persp(FOV, w / h, dist * 0.2, dist * 4.0 + 40.0) * M4::look(eye, a.cam.aim);
    a.eye = eye;
}

fn flat(p: V3, yaw: f32) -> M4 {
    M4::t(p.0, p.1, p.2) * M4::ry(yaw) * M4::rx(-PI / 2.0)
}

fn world(a: &App, v: &View, f: &mut Frame, t: f32) {
    let topo = &a.topo;
    f.world.push(Draw::new(Model::Board, M4::ID));

    // Galets numérotés, toujours lisibles depuis la caméra.
    for (i, tile) in v.table.tiles.iter().enumerate() {
        if tile.number > 0 {
            let p = models::tile_pos(&a.topo, i);
            f.world_decals.push(Decal { label: Label::Number(tile.number), at: flat(p + V3(0., 0.074, 0.), a.cam.yaw), w: 0.56, h: 0.56, alpha: 1.0 });
        }
        if v.table.fertile[i] {
            let p = models::tile_pos(&a.topo, i);
            let k = 0.75 + 0.25 * (t * 2.0).sin();
            f.world.push(Draw::new(Model::Halo, M4::t(p.0, p.1 + 0.012, p.2)).glow([0.5 * k, 1.35 * k, 0.35 * k], 1.0));
            for j in 0..5 {
                let u = (t * 0.35 + j as f32 * 0.2).fract();
                let g = j as f32 * 2.4 + i as f32;
                f.world_sprites.push(Sprite { p: p + V3(g.cos() * 0.6, u * 0.7, g.sin() * 0.6), size: 0.045, col: [0.7, 1.6, 0.5], alpha: (u * PI).sin(), light: 1.0 });
            }
        }
    }
    for (tile, start) in &a.pulses {
        let u = ((a.now - start) / 2.2) as f32;
        if u < 1.0 {
            let p = models::tile_pos(&a.topo, *tile);
            let k = (1.0 - u).max(0.0) * (0.6 + 0.4 * (u * 18.0).sin());
            f.world.push(Draw::new(Model::Halo, M4::t(p.0, p.1 + 0.014, p.2) * M4::s(1.0 + 0.06 * u)).glow([2.2 * k + 0.2, 1.5 * k + 0.15, 0.5 * k + 0.08], 1.0));
        }
    }

    for (k, &e) in topo.moorings.iter().enumerate() {
        let (p, _) = models::edge_pos(&a.topo, e);
        let c = models::tile_pos(&a.topo, topo.edges[e].tiles[0]);
        let out = V3(p.0 - c.0, 0., p.2 - c.2).norm();
        let sign = V3(p.0, 0.173, p.2) + out * models::SIGN_OUT;
        let label = Label::Mooring(v.table.moorings[k].map_or(5, |r| r as usize));
        f.world_decals.push(Decal { label, at: flat(sign, a.cam.yaw), w: 0.54, h: 0.54, alpha: 1.0 });
        let side = V3(-out.2, 0., out.0);
        let b = V3(p.0, 0., p.2) + out * 0.5 + side * 0.42;
        let bob = (t * 1.3 + k as f32 * 1.7).sin();
        f.world.push(Draw::new(
            Model::Boat,
            M4::t(b.0, -0.02 + 0.018 * bob, b.2) * M4::ry(-out.2.atan2(out.0) + 0.05 * bob) * M4::rx(0.07 * (t * 1.1 + k as f32).sin()),
        ));
    }

    let drop = |kind: Tool2, id: usize| -> (f32, f32) {
        let u = a.born.get(&(kind, id)).map_or(1.0, |b| ((a.now - b) / 0.75) as f32);
        let squash = if (0.42..0.7).contains(&u) { 1.0 - 0.18 * ((u - 0.42) / 0.28 * PI).sin() } else { 1.0 };
        (drop_bounce(u) * 2.4, squash)
    };
    for (e, owner) in v.table.bridges.iter().enumerate() {
        if let Some(p) = owner {
            let (pos, ang) = models::edge_pos(&a.topo, e);
            let (y, s) = drop(Tool2::Edge, e);
            f.world.push(Draw::new(Model::Bridge, M4::t(pos.0, pos.1 + y, pos.2) * M4::ry(ang) * M4::s3(1.08, 1.15 * s, 1.15)).tint(clan(*p)));
        }
    }
    for (n, b) in v.table.buildings.iter().enumerate() {
        if let Some((p, kind)) = b {
            let pos = models::node_pos(&a.topo, n);
            let (y, s) = drop(Tool2::Node, n);
            let m = if *kind == Building::Post { Model::Post } else { Model::Citadel };
            // Les maisons font face au joueur, avec un léger désordre naturel.
            let ang = 0.35 * ((n * 7 % 5) as f32 - 2.0) * 0.5;
            f.world.push(Draw::new(m, M4::t(pos.0, pos.1 + y, pos.2) * M4::ry(ang) * M4::s3(1.3, 1.3 * s, 1.3)).tint(clan(*p)));
        }
    }

    // Emplacements possibles et pièce fantôme sous la souris.
    let beat = 0.5 + 0.5 * (t * 3.4).sin();
    for s in a.spots() {
        let p = a.spot_pos(s);
        let on = a.hover == Some(s);
        let c = SPOT.map(|x| x * if on { 1.3 } else { 0.55 + 0.4 * beat });
        let m = match a.tool {
            Some(Tool::Ash) => {
                if !on {
                    continue;
                }
                Draw::new(Model::Halo, M4::t(p.0, p.1 + 0.02, p.2))
            }
            Some(Tool::Bridge) => Draw::new(Model::Dot, M4::t(p.0, p.1 + 0.025, p.2) * M4::ry(models::edge_pos(&a.topo, s).1) * M4::s3(2.0, 1.0, 0.62 + 0.1 * beat)),
            _ => Draw::new(Model::Dot, M4::t(p.0, p.1 + 0.025, p.2) * M4::s(1.0 + 0.18 * beat)),
        };
        if on {
            let lift = 0.05 + 0.03 * beat;
            let ghost = match a.tool {
                Some(Tool::Bridge) => Some(Draw::new(Model::Bridge, M4::t(p.0, p.1 + lift, p.2) * M4::ry(models::edge_pos(&a.topo, s).1))),
                Some(Tool::Post) => Some(Draw::new(Model::Post, M4::t(p.0, p.1 + lift, p.2) * M4::s(1.3))),
                Some(Tool::Citadel) => Some(Draw::new(Model::Citadel, M4::t(p.0, p.1 + 0.55 + lift, p.2) * M4::s(1.3))),
                _ => None,
            };
            if let Some(g) = ghost {
                f.world.push(g.tint(clan(a.seat)).glow([1.0, 0.92, 0.7], 0.3 + 0.15 * beat));
            }
        }
        f.world.push(m.glow(c, 1.0));
    }
}

fn smoke(a: &App, v: &View, f: &mut Frame, t: f32) {
    // Panache permanent du cratère.
    let crater = models::crater(&a.topo);
    for i in 0..16 {
        let u = (t * 0.11 + i as f32 / 16.0).fract();
        let g = i as f32 * 2.4;
        let p = crater + V3((g + u * 2.0).cos() * 0.14 * (1.0 + u) + u * u * 0.7, u * 1.5 - 0.05, (g + u * 2.0).sin() * 0.14 * (1.0 + u) - u * 0.25);
        let hot = (1.0 - u * 5.0).max(0.0);
        f.world_sprites.push(Sprite { p, size: 0.13 + 0.34 * u, col: [0.5 + hot, 0.45 + hot * 0.35, 0.46], alpha: 0.36 * (u * PI).sin(), light: 0.0 });
    }
    // Nuée de cendre posée sur une tuile, ou en route vers elle.
    if let Some(tile) = v.table.ash {
        let to = models::tile_pos(&a.topo, tile);
        let (pos, arc) = match a.ash_move {
            Some((from, start)) if a.now < start + 1.3 => {
                let u = smooth(((a.now - start) / 1.3) as f32);
                (from.lerp(to, u), (u * PI).sin() * 1.5)
            }
            _ => (to, 0.0),
        };
        for i in 0..26 {
            let g = i as f32 * 2.399;
            let r = 0.78 * ((i as f32 + 0.5) / 26.0).sqrt();
            let turn = g + t * 0.22;
            let y = 0.34 + 0.12 * (g * 1.7 + t * 0.7).sin() + 0.16 * (1.0 - r);
            let tone = 0.30 + 0.12 * (g * 3.1).sin();
            f.world_sprites.push(Sprite { p: pos + V3(turn.cos() * r, y + arc, turn.sin() * r), size: 0.34, col: [tone, tone * 0.92, tone * 0.95], alpha: 0.62, light: 0.0 });
        }
        for i in 0..5 {
            let u = (t * 0.5 + i as f32 * 0.2).fract();
            let g = i as f32 * 3.9 + (t * 0.5 + i as f32 * 0.2).floor();
            f.world_sprites.push(Sprite { p: pos + V3(g.cos() * 0.5, 0.35 + arc + u * 0.5, g.sin() * 0.5), size: 0.035, col: [2.2, 0.8, 0.2], alpha: (u * PI).sin(), light: 1.0 });
        }
    }
}

fn sparks(a: &App, f: &mut Frame) {
    for s in &a.sparks {
        let age = (a.now - s.born) as f32;
        if age < 0.0 {
            continue;
        }
        let p = s.p + s.v * age - V3(0., s.fall * age * age * 0.5, 0.);
        let u = age / s.life;
        let sp = Sprite { p, size: s.size * if s.light > 0.5 { 1.0 - 0.6 * u } else { 1.0 + 1.6 * u }, col: s.col, alpha: (1.0 - u) * if s.light > 0.5 { 1.0 } else { 0.55 }, light: s.light };
        if s.screen {
            f.over_sprites.push(sp);
        } else if p.1 > -0.1 {
            f.world_sprites.push(sp);
        }
    }
}

/// Une carte : cadre, scène en relief, titre et dos.
fn card(f: &mut Frame, face: Face, m: M4, pop: f32, spin: f32, dim: f32) {
    let (w, h) = models::CARD;
    let shade = |d: Draw| if dim > 0.0 { d.glow([0.035, 0.03, 0.04], dim) } else { d };
    f.over.push(shade(Draw::new(Model::Frame(face), m)));
    let floor = -h / 2.0 + 37.0;
    let scene = m * M4::t(0., floor - pop * 14.0, -10.0 + pop * 46.0) * M4::rx(0.12) * M4::ry(spin) * M4::s(78.0 * (1.0 + pop * 0.5));
    f.over.push(shade(Draw::new(Model::Scene(face), scene)));
    f.over_decals.push(Decal { label: Label::Title(face), at: m * M4::t(0., -h / 2.0 + 15.5, 0.6), w: w - 8.0, h: 25.0, alpha: 1.0 - dim });
    f.over_decals.push(Decal { label: Label::Back, at: m * M4::t(0., 0., -26.7) * M4::ry(PI), w, h, alpha: 1.0 });
}

fn hand(a: &mut App, v: &View, f: &mut Frame, t: f32) {
    if v.me.is_none() {
        return;
    }
    let (w, h) = a.r.size;
    let mouse = V3(a.mouse.0 - w / 2., h / 2. - a.mouse.1, 0.);
    let k = 1.0 - (-a.dt * 12.0).exp();
    for s in a.slots() {
        let key = match s {
            Slot::Good(i) => (0u8, i),
            Slot::Omen(i) => (1, i),
        };
        let over = a.card_hover == Some(s) && a.show.is_none();
        let lift = a.lift.entry(key).or_insert(0.0);
        *lift += (over as u8 as f32 - *lift) * k;
        let lift = *lift;
        let c = a.slot_px(s);
        let (face, dim) = match s {
            Slot::Good(i) => (Face::Good(Res::ALL[i]), if a.shown(i) == 0 { 0.42 } else { 0.0 }),
            Slot::Omen(i) => (Face::Omen(v.omens[i].0), if v.omens[i].1 || v.omens[i].0 == Omen::Legend { 0.0 } else { 0.25 }),
        };
        let phase = key.1 as f32 * 1.3 + key.0 as f32;
        let (tx, ty) = (((mouse.0 - c.0) / 52.0).clamp(-1., 1.) * lift, ((mouse.1 - c.1) / 73.0).clamp(-1., 1.) * lift);
        let m = M4::t(c.0, c.1 + 20.0 * lift + 1.5 * (t * 1.1 + phase).sin(), c.2 + 50.0 * lift)
            * M4::rx(-0.10 - 0.34 * ty)
            * M4::ry(0.07 * (t * 0.8 + phase).sin() + 0.5 * tx)
            * M4::s(1.0 + 0.1 * lift);
        let spin = 0.32 * (t * 0.6 + phase).sin() + lift * (t * 1.4 % TAU);
        let spin = if lift < 0.02 { 0.32 * (t * 0.6 + phase).sin() } else { spin };
        card(f, face, m, 0.75 * lift, spin, dim);
        // Épaisseur de la pile : on devine les cartes du dessous.
        if let Slot::Good(i) = s {
            for j in 1..a.shown(i).min(4) {
                let m = M4::t(c.0 + 3.5 * j as f32, c.1 - 3.0 * j as f32, c.2 - 30.0 * j as f32) * M4::rx(-0.1);
                f.over.push(Draw::new(Model::Frame(face), m).glow([0.04, 0.03, 0.03], 0.15));
            }
        }
    }
}

fn flights(a: &App, f: &mut Frame) {
    for fl in &a.flights {
        let u = ((a.now - fl.start) / fl.len) as f32;
        if u < 0.0 {
            continue;
        }
        let e = smooth(u);
        let mut p = fl.from.lerp(fl.to, e);
        let hop = (u * PI).sin();
        p.1 += hop * 70.0;
        p.2 += 150.0 + hop * 160.0;
        let size = fl.size.0 + (fl.size.1 - fl.size.0) * e + hop * 0.22;
        // La carte tournoie et finit de face ; sans face connue, elle ne montre que son dos.
        let turn = (1.0 - ease_out(u)) * TAU;
        let (face, turn) = match fl.face {
            Some(face) => (face, turn),
            None => (Face::Omen(Omen::Watcher), PI + 0.5 * (u * 6.0).sin()),
        };
        let m = M4::t(p.0, p.1, p.2) * M4::ry(turn) * M4::rx(-0.12) * M4::rz(0.25 * hop) * M4::s(size);
        card(f, face, m, 0.35 * hop, u * 3.0, 0.0);
    }
}

fn dice(a: &App, f: &mut Frame) {
    let Some(d) = &a.throw else { return };
    let t = (a.now - d.start) as f32;
    let c = a.free_center() + V3(0., -20., 260.);
    let floor = M4::t(c.0, c.1, c.2) * M4::rx(0.92);
    let out = ((t - THROW as f32) / 0.4).clamp(0., 1.);
    for (i, n) in [d.faces.0, d.faces.1].into_iter().enumerate() {
        let s = i as f32 * 2.0 - 1.0;
        let u = ((t - 0.07 * i as f32) / 1.35).clamp(0., 1.);
        let go = ease_out(u);
        let x = -620.0 * (1.0 - go) + s * 58.0;
        let z = (230.0 + 90.0 * s) * (1.0 - go) + s * 12.0;
        let y = 42.0 + 250.0 * drop_bounce(u);
        let roll = (1.0 - go) * -(11.0 + 2.0 * s);
        let yaw = 0.35 * s + d.spin * 0.6 + (1.0 - go) * 3.0;
        let k = 41.0 * (1.0 - out);
        if k < 0.5 {
            continue;
        }
        let m = floor * M4::t(x, y, z) * M4::ry(yaw) * M4::axis(V3(0.3 * s, 0.2, 1.0), roll) * models::die_face_up(n) * M4::s(k);
        f.over.push(Draw::new(Model::Die, m));
        let g = floor.point(V3(x, 0., z));
        f.over_sprites.push(Sprite { p: V3(g.0 + 6.0, g.1, -210.0), size: k * (2.1 + 0.004 * y), col: [0., 0., 0.], alpha: 0.75 - 0.0018 * y, light: 0.0 });
    }
}

fn show(a: &mut App, f: &mut Frame, t: f32) {
    let Some(s) = &a.show else { return };
    let u = (a.now - s.start) as f32;
    let c = a.free_center() + V3(0., 5., 320.);
    let (into, out) = (spring(u / 0.7), smooth((u - 2.45) / 0.45));
    let p = s.from.lerp(c, smooth(u / 0.55));
    let turn = (1.0 - ease_out(u / 0.9)) * -1.5 * TAU;
    // La scène sort du cadre, tourne sur elle-même, puis la carte s'efface.
    let pop = spring((u - 0.75) / 0.6) * (u > 0.75) as u8 as f32;
    let k = (0.3 + 1.2 * into) * (1.0 - out);
    let m = M4::t(p.0, p.1, p.2) * M4::ry(turn + 0.22 * (t * 1.1).sin()) * M4::rx(-0.14) * M4::s(k.max(0.001));
    let col = match s.face {
        Face::Omen(Omen::Tide) => [0.5, 1.2, 1.7],
        Face::Omen(Omen::Carpenters) => [1.5, 1.1, 0.6],
        Face::Omen(Omen::Tribute) => [1.7, 1.35, 0.5],
        Face::Omen(Omen::Legend) => [1.1, 0.8, 1.9],
        _ => [2.0, 0.85, 0.25],
    };
    let glow = pop.clamp(0., 1.) * (1.0 - out);
    f.over_sprites.push(Sprite { p: V3(c.0, c.1, -260.0), size: 430.0, col: [0.02, 0.01, 0.02], alpha: 0.75 * smooth(u / 0.4) * (1.0 - out), light: 0.0 });
    f.over_sprites.push(Sprite { p: V3(c.0, c.1, -240.0), size: 330.0, col, alpha: 0.34 * glow, light: 1.0 });
    for i in 0..26 {
        let g = i as f32 * 2.399;
        let v = (u * 0.55 + i as f32 * 0.113).fract();
        let r = 60.0 + 190.0 * v;
        f.over_sprites.push(Sprite { p: V3(c.0 + g.cos() * r, c.1 + g.sin() * r * 0.8 + 50.0 * v, 340.0), size: 5.0 + 3.0 * (i % 3) as f32, col, alpha: glow * (v * PI).sin(), light: 1.0 });
    }
    card(f, s.face, m, 0.75 * pop * (1.0 - out), 0.5 * (t * 0.9).sin() + pop * (u - 0.75) * 1.4, 0.0);
}

impl App {
    /// Cartes visibles dans la pile : celles en vol n'y sont pas encore.
    pub fn shown(&self, i: usize) -> u8 {
        let flying = self.flights.iter().filter(|f| f.mine == Some(i)).count() as u8;
        self.view.as_ref().map_or(0, |v| v.hand.0[i].saturating_sub(flying))
    }
}

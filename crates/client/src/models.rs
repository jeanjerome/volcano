//! Les objets du jeu : décor des îlots, volcan, pièces, dés, scènes des cartes.
use crate::{math::*, mesh::*};
use domain::{Omen, Res, Rng, Table, Topology, VOLCANO};
use std::f32::consts::{PI, TAU};

pub const TILE_TOP: f32 = 0.15;
/// Hauteur du chemin entre les îlots, où reposent passerelles et comptoirs.
pub const PATH_Y: f32 = 0.07;

pub fn node_pos(t: &Topology, n: usize) -> V3 {
    let k = &t.nodes[n];
    V3(k.x as f32 * 0.866_025_4, PATH_Y, k.y as f32 * 0.5)
}
pub fn tile_pos(t: &Topology, i: usize) -> V3 {
    let (x, y) = t.hexes[i].lattice();
    V3(x as f32 * 0.866_025_4, TILE_TOP, y as f32 * 0.5)
}
pub fn edge_pos(t: &Topology, e: usize) -> (V3, f32) {
    let k = &t.edges[e];
    let (a, b) = (node_pos(t, k.a), node_pos(t, k.b));
    ((a + b) * 0.5, -(b.2 - a.2).atan2(b.0 - a.0))
}
/// Bouche du cratère, d'où partent fumée, cendre et braises.
pub fn crater(t: &Topology) -> V3 {
    let p = tile_pos(t, VOLCANO);
    V3(p.0, CRATER_Y, p.2)
}
/// Distance du centre de l'archipel au plus lointain îlot.
pub fn reach(t: &Topology) -> f32 {
    (0..t.hexes.len()).map(|i| tile_pos(t, i)).map(|p| (p.0 * p.0 + p.2 * p.2).sqrt()).fold(0.0, f32::max)
}
/// Portée de l'archipel d'origine, pour laquelle cadrage et ombres ont été réglés.
pub const REACH_REF: f32 = 4.583;

// ——— Végétation et minéraux ———

fn bamboo(m: &mut Mesh, h: f32, r: f32, rng: &mut Rng) {
    let lean = V3(rng.unit() - 0.5, 0., rng.unit() - 0.5) * (h * 0.22);
    let green = paint(0x7fae3a, LEAF).mix(paint(0xc3bd55, LEAF), rng.unit() * 0.6);
    let joints = 5;
    let at = |t: f32| V3(lean.0 * t * t, h * t, lean.2 * t * t);
    for i in 0..joints {
        let (a, b) = (at(i as f32 / joints as f32), at((i + 1) as f32 / joints as f32));
        m.rod(a, b, r, r * 0.86, 7, green);
        m.with(M4::t(b.0, b.1, b.2), |m| m.cyl(r * 1.25, r * 1.25, -r * 0.35, r * 0.35, 7, green.shade(0.72)));
    }
    for i in 0..7 {
        let p = at(0.5 + 0.5 * i as f32 / 6.0);
        let turn = i as f32 * 2.4 + rng.unit();
        let leaf = paint(0x5a9a2e, LEAF).shade(0.8 + 0.45 * rng.unit());
        m.with(M4::t(p.0, p.1, p.2) * M4::ry(turn), |m| m.blade(h * 0.42, h * 0.1, h * 0.1, h * 0.18, leaf));
    }
}

fn coral(m: &mut Mesh, at: V3, dir: V3, len: f32, r: f32, depth: u32, col: Paint, rng: &mut Rng) {
    let end = at + dir * len;
    m.rod(at, end, r, r * 0.78, 6, col);
    if depth == 0 {
        m.with(M4::t(end.0, end.1, end.2), |m| m.ball(r * 1.05, 4, col.shade(1.35)));
        return;
    }
    let turn = rng.unit() * TAU;
    for k in 0..2 + (depth > 1) as usize {
        let a = turn + k as f32 * TAU / (2 + (depth > 1) as usize) as f32;
        let d = (dir + V3(a.cos(), 0.15, a.sin()) * 0.62).norm();
        coral(m, end, d, len * 0.74, r * 0.8, depth - 1, col, rng);
    }
}

fn taro(m: &mut Mesh, h: f32, rng: &mut Rng) {
    let n = 5;
    let spin = rng.unit() * TAU;
    for i in 0..n {
        let a = spin + i as f32 / n as f32 * TAU;
        let out = h * (0.38 + 0.2 * rng.unit());
        let tip = V3(a.cos() * out, h * (0.7 + 0.3 * rng.unit()), a.sin() * out);
        m.rod(V3(0., 0., 0.), tip, h * 0.035, h * 0.025, 5, paint(0x8d5a7a, LEAF));
        let green = paint(0x2f8a55, LEAF).mix(paint(0x7cc25c, LEAF), rng.unit() * 0.7);
        // Feuille en cœur, inclinée vers l'extérieur.
        m.with(M4::t(tip.0, tip.1, tip.2) * M4::ry(-a) * M4::rz(-0.5), |m| {
            let rim: Vec<V3> = (0..=14)
                .map(|k| {
                    let t = k as f32 / 14.0 * TAU;
                    let r = h * 0.34 * (0.62 + 0.38 * t.cos().abs().powf(0.7)) * if t.cos() > 0. { 1.35 } else { 0.8 };
                    V3(r * t.cos(), h * 0.05 * (2.0 * t).cos(), r * t.sin() * 0.95)
                })
                .collect();
            for w in rim.windows(2) {
                m.tri(V3(0., h * 0.03, 0.), w[0], w[1], green);
            }
            m.rod(V3(-h * 0.1, h * 0.035, 0.), V3(h * 0.42, h * 0.05, 0.), h * 0.012, h * 0.004, 4, green.shade(1.6));
        });
    }
}

/// Coquille d'huître perlière ouverte : charnière au fond, valve du haut relevée derrière la perle.
fn oyster(m: &mut Mesh, r: f32) {
    // Une valve en éventail autour de la charnière, creusée en son milieu. Le creux s'annule le
    // long de la charnière et sur le bord : les deux valves restent jointes sur toute la
    // charnière quand elles s'ouvrent. `side` vaut 1 pour celle du bas, creuse vers le haut,
    // et -1 pour son reflet, creux vers le bas. La nacre tapisse le creux, l'écorce le dos.
    let shell = |m: &mut Mesh, open: f32, side: f32| {
        m.with(M4::rx(open), |m| {
            let n = 12;
            let at = |i: usize, k: f32| {
                let a = PI * i as f32 / n as f32;
                let rib = 1.0 + 0.06 * (i % 2) as f32;
                V3(-a.cos() * r * k * rib, -side * r * 0.3 * a.sin() * (PI * k).sin(), -a.sin() * r * k * rib * 1.15)
            };
            let d = V3(0., -side * r * 0.05, 0.);
            for i in 0..n {
                let pearly = [0xf5dfe6, 0xdff0ee, 0xf3ead2][i % 3];
                for (k0, k1) in [(0.0, 0.25), (0.25, 0.5), (0.5, 0.75), (0.75, 1.0)] {
                    m.quad(at(i, k0), at(i, k1), at(i + 1, k1), at(i + 1, k0), paint(pearly, GLOSS));
                    m.quad(at(i, k0) + d, at(i + 1, k0) + d, at(i + 1, k1) + d, at(i, k1) + d, paint(0x7c6a78, MATTE));
                }
            }
        });
    };
    m.with(M4::ry(PI), |m| {
        shell(m, 0.0, 1.0);
        shell(m, 1.45, -1.0);
        m.with(M4::t(0., -r * 0.01, -r * 0.5), |m| m.ball(r * 0.27, 9, paint(0xfff4ee, GLOSS)));
    });
}

fn shard(m: &mut Mesh, h: f32, r: f32, rng: &mut Rng) {
    let n = 5;
    let lean = V3(rng.unit() - 0.5, 0., rng.unit() - 0.5) * (h * 0.7);
    let ring = |y: f32, k: f32, w: f32, rng: &mut Rng| -> Vec<V3> {
        (0..n)
            .map(|i| {
                let a = i as f32 / n as f32 * TAU + w;
                let q = r * k * (0.8 + 0.4 * rng.unit());
                V3(a.cos() * q + lean.0 * y, h * y, a.sin() * q + lean.2 * y)
            })
            .collect()
    };
    let (a, b) = (ring(0., 1.0, 0., rng), ring(0.62, 0.72, 0.3, rng));
    let tip = V3(lean.0 * 1.1, h, lean.2 * 1.1);
    for i in 0..n {
        let j = (i + 1) % n;
        let c = paint(0x2b2440, GLOSS).mix(paint(0x5d4b86, GLOSS), rng.unit() * 0.7);
        m.quad(a[i], b[i], b[j], a[j], c);
        m.tri(b[i], tip, b[j], c.shade(1.5));
    }
}

fn rock(m: &mut Mesh, p: V3, r: f32, hex: u32, rng: &mut Rng) {
    let spin = rng.unit() * TAU;
    m.with(M4::t(p.0, p.1, p.2) * M4::ry(spin), |m| m.blob(V3(r, r * 0.75, r * 0.85), 0.3, 7, paint(hex, MATTE), rng));
}

fn flame(m: &mut Mesh, h: f32) {
    m.cyl(h * 0.30, h * 0.36, 0., h * 0.22, 8, paint(0xff6a1a, GLOW));
    m.cyl(h * 0.36, 0., h * 0.22, h, 8, paint(0xff8a2a, GLOW));
    m.with(M4::t(h * 0.05, h * 0.1, h * 0.12), |m| m.cyl(h * 0.2, 0., 0., h * 0.62, 7, paint(0xffd25a, GLOW)));
}

// ——— Le plateau ———

/// Répartit des objets autour du galet numéroté, à l'écart des bords.
fn scatter(rng: &mut Rng, count: usize, near: f32, far: f32) -> Vec<V3> {
    let spin = rng.unit() * TAU;
    (0..count)
        .map(|i| {
            let a = spin + (i as f32 + 0.35 * rng.unit()) / count as f32 * TAU;
            let r = near + (far - near) * rng.unit();
            V3(a.cos() * r, 0., a.sin() * r)
        })
        .collect()
}

fn ground(res: Res) -> u32 {
    match res {
        Res::Bamboo => 0x4c7a32,
        Res::Coral => 0x3fb3ad,
        Res::Taro => 0x7a5636,
        Res::Pearl => 0xdcb677,
        Res::Obsidian => 0x4a4350,
    }
}

fn islet(m: &mut Mesh, res: Res, rng: &mut Rng) {
    let col = paint(ground(res), MATTE);
    m.prism(&hexagon(0.9), PATH_Y - 0.04, TILE_TOP, 0.03, col.shade(0.7), col);
    m.with(M4::t(0., TILE_TOP, 0.), |m| match res {
        Res::Bamboo => {
            for p in scatter(rng, 11, 0.56, 0.74) {
                let h = 0.3 + 0.2 * rng.unit();
                m.with(M4::t(p.0, 0., p.2), |m| bamboo(m, h, 0.021, rng));
            }
            for p in scatter(rng, 7, 0.4, 0.74) {
                rock(m, p, 0.05, 0x3c6628, rng);
            }
        }
        Res::Coral => {
            // Bassin peu profond, bordé de sable.
            m.prism(&hexagon(0.88), -0.01, 0.012, 0.01, paint(0xf0dcae, MATTE), paint(0xf0dcae, MATTE));
            m.prism(&hexagon(0.76), 0., 0.018, 0.0, paint(0x35b8b4, GLOSS), paint(0x49cbc4, GLOSS));
            let hues = [0xef5d60, 0xf58a6b, 0xe04f8a, 0xf7a35c];
            for (i, p) in scatter(rng, 9, 0.46, 0.66).into_iter().enumerate() {
                let len = 0.11 + 0.04 * rng.unit();
                m.with(M4::t(p.0, 0., p.2), |m| coral(m, V3(0., 0., 0.), V3(0., 1., 0.), len, 0.026, 2, paint(hues[i % 4], MATTE), rng));
            }
        }
        Res::Taro => {
            // Terrasses irriguées en gradins, chacune plus haute que celle qui l'entoure : deux dessus
            // à la même hauteur se disputeraient la profondeur et scintilleraient.
            for (r, y, c) in [(0.84, 0.035, 0x5b8f4a), (0.7, 0.043, 0x6d4a2e), (0.66, 0.05, 0x4f7f8a)] {
                m.prism(&hexagon(r), 0., y, 0.012, paint(c, MATTE).shade(0.8), paint(c, if c == 0x4f7f8a { GLOSS } else { MATTE }));
            }
            for p in scatter(rng, 11, 0.44, 0.7) {
                let h = 0.19 + 0.07 * rng.unit();
                m.with(M4::t(p.0, 0.03, p.2), |m| taro(m, h, rng));
            }
        }
        Res::Pearl => {
            for (i, p) in scatter(rng, 7, 0.54, 0.66).into_iter().enumerate() {
                let r = 0.12 + 0.05 * rng.unit();
                m.with(M4::t(p.0, 0.045, p.2) * M4::ry(rng.unit() * 1.6 - 0.8), |m| oyster(m, r));
                if i % 2 == 0 {
                    rock(m, p * 1.22, 0.05, 0xc9b189, rng);
                }
            }
            for p in scatter(rng, 9, 0.36, 0.74) {
                m.with(M4::t(p.0, 0.012, p.2), |m| m.ball(0.018, 5, paint(0xfff3ea, GLOSS)));
            }
        }
        Res::Obsidian => {
            for p in scatter(rng, 14, 0.44, 0.72) {
                let h = 0.16 + 0.3 * rng.unit() * rng.unit();
                m.with(M4::t(p.0, 0., p.2), |m| shard(m, h, 0.06 + h * 0.13, rng));
            }
            for p in scatter(rng, 8, 0.38, 0.76) {
                rock(m, p, 0.045, 0x38323d, rng);
            }
        }
    });
    // Galet de ponce qui porte le numéro.
    m.with(M4::t(0., TILE_TOP, 0.), |m| {
        let disc: Vec<(f32, f32)> = (0..22).map(|i| (i as f32 / 22.0 * TAU).sin_cos()).map(|(s, c)| (c * 0.32, s * 0.32)).collect();
        m.prism(&disc, 0., 0.07, 0.022, paint(0x8d8279, MATTE), paint(0xefe4d0, MATTE));
    });
}

pub const CRATER_Y: f32 = 1.12;

fn volcano(m: &mut Mesh, rng: &mut Rng) {
    m.prism(&hexagon(0.9), PATH_Y - 0.04, TILE_TOP, 0.03, paint(0x2a2427, MATTE), paint(0x3a3032, MATTE));
    let seg = 20;
    let prof = [(0.80, 0.0), (0.68, 0.16), (0.54, 0.36), (0.42, 0.58), (0.33, 0.80), (0.27, 1.0), (0.22, 1.0), (0.17, 0.86)];
    let rows: Vec<Vec<V3>> = prof
        .iter()
        .enumerate()
        .map(|(i, &(r, y))| {
            (0..seg)
                .map(|j| {
                    let a = j as f32 / seg as f32 * TAU;
                    let ridge = 1.0 + 0.09 * (a * 5.0).sin() * (1.0 - y * 0.5) + 0.07 * (rng.unit() - 0.5);
                    // La lèvre s'abaisse au niveau du lac là où une coulée déborde.
                    let breach = (i == 5 || i == 6) && FLOWS.iter().any(|f| f.top > 6.0 && f.from == j as f32);
                    let y = y * 0.97 - if breach { 0.09 } else { 0.0 };
                    V3(a.cos() * r * ridge, TILE_TOP + y + 0.05 * (rng.unit() - 0.5), a.sin() * r * ridge)
                })
                .collect()
        })
        .collect();
    let cols = [0x4a4a34, 0x4d4136, 0x46393a, 0x3d3034, 0x43302f, 0x6a3626, 0xb8441f];
    for i in 0..prof.len() - 1 {
        for j in 0..seg {
            let k = (j + 1) % seg;
            let c = paint(cols[i], MATTE).shade(0.85 + 0.35 * rng.unit());
            m.tri(rows[i][j], rows[i + 1][j], rows[i + 1][k], c);
            m.tri(rows[i][j], rows[i + 1][k], rows[i][k], c.shade(0.93));
        }
    }
    m.with(M4::t(0., TILE_TOP + 0.86, 0.), |m| m.cyl(0.2, 0.2, 0., 0.03, 16, paint(0xff7a1c, GLOW)));
    for f in &FLOWS {
        lava_flow(m, &rows, f);
    }
}

/// Coulée de lave : départ (en segments autour du cône), dérive latérale, rang où elle
/// commence et où elle s'arrête (0 au pied, 5 et 6 sur la lèvre), demi-largeur en haut et en bas.
struct Flow {
    from: f32,
    drift: f32,
    top: f32,
    end: f32,
    wide: (f32, f32),
}
const FLOWS: [Flow; 5] = [
    Flow { from: 1.0, drift: 0.8, top: 6.5, end: 0.12, wide: (0.040, 0.085) },
    Flow { from: 7.0, drift: -0.6, top: 6.5, end: 0.7, wide: (0.034, 0.066) },
    Flow { from: 14.0, drift: 0.7, top: 6.5, end: 0.12, wide: (0.042, 0.078) },
    // Bras secondaires, détachés à mi-pente de la première et de la troisième.
    Flow { from: 1.15, drift: -1.0, top: 3.3, end: 1.0, wide: (0.026, 0.042) },
    Flow { from: 14.2, drift: -1.1, top: 3.0, end: 0.5, wide: (0.026, 0.046) },
];

/// Point de la paroi au rang `s` et au segment `a`, pris sur les facettes mêmes du cône.
fn flank(rows: &[Vec<V3>], s: f32, a: f32) -> V3 {
    let seg = rows[0].len();
    let i = (s.max(0.0) as usize).min(rows.len() - 2);
    let (g, a) = (s - i as f32, a.rem_euclid(seg as f32));
    let (j, f) = (a as usize % seg, a.fract());
    let k = (j + 1) % seg;
    let (p, q, r, t) = (rows[i][j], rows[i + 1][j], rows[i + 1][k], rows[i][k]);
    if g >= f { p + (q - p) * g + (r - q) * f } else { p + (t - p) * f + (r - t) * g }
}

/// Langue de lave bombée, plaquée sur la paroi et effilée à son front.
fn lava_flow(m: &mut Mesh, rows: &[Vec<V3>], flow: &Flow) {
    const LONG: usize = 48;
    const WIDE: usize = 8;
    let seg = rows[0].len() as f32;
    let mut far = 0.0;
    let mut last: Option<V3> = None;
    let mut grid: Vec<Vec<(V3, Paint)>> = vec![];
    for l in 0..=LONG {
        let u = l as f32 / LONG as f32;
        let s = flow.top + (flow.end - flow.top) * u;
        let mid = flow.from + flow.drift * u * u + 0.12 * u * (u * 8.0 + flow.from).sin();
        let axis = flank(rows, s, mid);
        far += last.map_or(0.0, |p| (axis - p).len());
        last = Some(axis);
        // Le front s'arrondit au lieu de s'arrêter net.
        let nose = (1.0 - ((u - 0.88) / 0.12).max(0.0).powi(2)).max(0.0).sqrt();
        let half = (flow.wide.0 + (flow.wide.1 - flow.wide.0) * u) * nose * (1.0 + 0.14 * (u * 23.0 + flow.from).sin());
        let turn = half / axis.0.hypot(axis.2) * seg / TAU;
        let row = (0..=WIDE)
            .map(|w| {
                let x = w as f32 / WIDE as f32 * 2.0 - 1.0;
                let p = flank(rows, s, mid + x * turn);
                let out = V3(p.0, 0.6 * p.0.hypot(p.2), p.2).norm();
                // Les bords plongent sous la roche : la coulée s'y raccorde sans jour.
                let swell = -0.006 + 0.034 * (1.0 - x * x) * (0.35 + 0.65 * nose);
                (p + out * swell, Paint([x, far, flow.from], LAVA))
            })
            .collect();
        grid.push(row);
    }
    let normal = |l: usize, w: usize| {
        let along = grid[(l + 1).min(LONG)][w].0 - grid[l.saturating_sub(1)][w].0;
        let across = grid[l.min(LONG - 1)][(w + 1).min(WIDE)].0 - grid[l.min(LONG - 1)][w.saturating_sub(1)].0;
        let n = across.cross(along).norm();
        if n.dot(V3(grid[l][w].0 .0, 0.3, grid[l][w].0 .2)) < 0.0 { n * -1.0 } else { n }
    };
    for l in 0..LONG {
        for w in 0..WIDE {
            for t in [[(l, w), (l + 1, w), (l + 1, w + 1)], [(l, w), (l + 1, w + 1), (l, w + 1)]] {
                m.blend(t.map(|(l, w)| grid[l][w].0), t.map(|(l, w)| normal(l, w)), t.map(|(l, w)| grid[l][w].1));
            }
        }
    }
}

/// Tout le décor fixe d'une donne, fusionné en un seul maillage.
pub fn board(table: &Table) -> Mesh {
    let mut rng = Rng::new(seed(table));
    let t = table.topology();
    Mesh::build(|m| {
        for h in 0..t.hexes.len() {
            let p = tile_pos(t, h);
            m.with(M4::t(p.0, 0., p.2), |m| {
                m.prism(&hexagon(1.22), -0.35, -0.05, 0.05, paint(0xc9a874, MATTE), paint(0xd9bd8a, MATTE));
                m.prism(&hexagon(1.12), -0.3, 0.0, 0.04, paint(0xe2c795, MATTE), paint(0xead3a5, MATTE));
                m.prism(&hexagon(1.02), -0.3, PATH_Y, 0.02, paint(0x4b4142, MATTE), paint(0x5a4e4c, MATTE));
                match table.tiles[h].res {
                    None => volcano(m, &mut rng),
                    Some(r) => islet(m, r, &mut rng),
                }
            });
        }
        for &e in &t.moorings {
            let (p, a) = edge_pos(t, e);
            let c = tile_pos(t, t.edges[e].tiles[0]);
            let out = V3(p.0 - c.0, 0., p.2 - c.2).norm();
            m.with(M4::t(p.0, 0., p.2) * M4::ry(-out.2.atan2(out.0)), pier);
            let _ = a;
        }
        // Récifs épars au large, hors de portée des îlots.
        for (i, (p, s)) in reefs(table).into_iter().enumerate() {
            rock(m, p, s, 0x4a4346, &mut rng);
            if i % 3 == 0 {
                rock(m, p + V3(0.3, 0., 0.16), 0.16, 0x5a5052, &mut rng);
            }
        }
    })
}

/// Graine du décor, propre à chaque donne.
fn seed(table: &Table) -> u64 {
    table.tiles.iter().fold(7, |a, t| a * 31 + t.number as u64)
}

/// Position et rayon des récifs.
pub fn reefs(table: &Table) -> Vec<(V3, f32)> {
    let (mut rng, reach) = (Rng::new(seed(table) ^ 0x5EA), reach(table.topology()));
    (0..26)
        .map(|i| {
            let a = i as f32 * 2.399 + rng.unit();
            let r = reach + 2.8 + 5.5 * rng.unit();
            (V3(a.cos() * r, -0.1, a.sin() * r), 0.12 + 0.26 * rng.unit())
        })
        .collect()
}

/// Ponton de mouillage, tourné vers le large (+x).
fn pier(m: &mut Mesh) {
    let plank = paint(0xb08457, WOOD);
    for i in 0..8 {
        m.boxy(V3(0.12 + i as f32 * 0.085, 0.09, 0.), V3(0.07, 0.025, 0.24), plank.shade(0.85 + 0.05 * (i % 4) as f32));
    }
    for (x, z) in [(0.3, 0.12), (0.3, -0.12), (0.68, 0.12), (0.68, -0.12)] {
        m.with(M4::t(x, 0., z), |m| m.cyl(0.022, 0.018, -0.3, 0.16, 7, plank.shade(0.6)));
    }
    // Panneau du taux d'échange.
    m.with(M4::t(0.92, 0., 0.), |m| {
        m.cyl(0.05, 0.03, -0.3, 0.12, 8, plank.shade(0.7));
        let disc: Vec<(f32, f32)> = (0..20).map(|i| (i as f32 / 20.0 * TAU).sin_cos()).map(|(s, c)| (c * 0.3, s * 0.3)).collect();
        m.prism(&disc, 0.1, 0.17, 0.02, plank.shade(0.7), paint(0xf2dfb8, WOOD));
    });
}
pub const SIGN_OUT: f32 = 0.92;

// ——— Les pièces (leur couleur vient du clan) ———

const CLAN: Paint = Paint([1.0, 1.0, 1.0], TINTED);

pub fn bridge() -> Mesh {
    Mesh::build(|m| {
        let arch = |x: f32| 0.085 * (1.0 - (x / 0.36).powi(2));
        for i in 0..9 {
            let x = (i as f32 - 4.0) * 0.08;
            m.with(M4::t(x, 0.055 + arch(x), 0.) * M4::rz(-0.47 * x), |m| m.boxy(V3(0., 0., 0.), V3(0.066, 0.035, 0.2), CLAN.shade(if i % 2 == 0 { 1.0 } else { 0.82 })));
        }
        for z in [-0.1, 0.1] {
            for i in 0..8 {
                let (a, b) = ((i as f32 - 4.0) * 0.08, (i as f32 - 3.0) * 0.08);
                m.rod(V3(a, 0.035 + arch(a), z), V3(b, 0.035 + arch(b), z), 0.02, 0.02, 5, CLAN.shade(0.62));
                m.rod(V3(a, 0.15 + arch(a), z), V3(b, 0.15 + arch(b), z), 0.009, 0.009, 4, paint(0xe8d2a0, MATTE));
            }
            for x in [-0.32, 0.0, 0.32] {
                m.rod(V3(x, 0.0, z), V3(x, 0.18 + arch(x), z), 0.018, 0.014, 6, CLAN.shade(0.75));
            }
        }
    })
}

/// Comptoir : maison sur pilotis à toit pentu.
pub fn post() -> Mesh {
    Mesh::build(|m| {
        for (x, z) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)] {
            m.with(M4::t(x * 0.13, 0., z * 0.1), |m| m.cyl(0.024, 0.02, 0., 0.14, 6, paint(0x7a5636, WOOD)));
        }
        m.boxy(V3(0., 0.145, 0.), V3(0.36, 0.03, 0.32), paint(0xb08457, WOOD));
        m.boxy(V3(0., 0.23, 0.), V3(0.27, 0.15, 0.2), CLAN);
        m.boxy(V3(0., 0.21, 0.102), V3(0.07, 0.11, 0.01), paint(0x3a2418, WOOD));
        for x in [-0.09, 0.09] {
            m.boxy(V3(x, 0.24, 0.102), V3(0.045, 0.045, 0.008), paint(0xffc25a, GLOW));
        }
        // Toit de palmes à quatre pans : lisible sous tous les angles.
        let (r0, r1, y0, y1, top) = (0.215, 0.12, 0.27, 0.42, 0.60);
        let ring = |r: f32, y: f32| [V3(-r, y, r * 0.88), V3(r, y, r * 0.88), V3(r, y, -r * 0.88), V3(-r, y, -r * 0.88)];
        let (a, b, tip) = (ring(r0, y0), ring(r1, y1), V3(0., top, 0.));
        for i in 0..4 {
            let j = (i + 1) % 4;
            let c = CLAN.shade([0.95, 1.12, 0.75, 0.62][i]);
            m.quad(a[i], a[j], b[j], b[i], c.shade(0.85));
            m.tri(b[i], b[j], tip, c.shade(1.12));
            m.rod(a[i], b[i], 0.014, 0.012, 5, paint(0xf4dcaa, WOOD));
            m.rod(b[i], tip, 0.012, 0.01, 5, paint(0xf4dcaa, WOOD));
        }
        m.quad(a[0], a[1], a[2], a[3], CLAN.shade(0.4));
        m.with(M4::t(0., top + 0.015, 0.), |m| m.ball(0.034, 6, paint(0xf4dcaa, WOOD)));
    })
}

/// Citadelle : tour de basalte à deux étages, coiffée d'un brasier.
pub fn citadel() -> Mesh {
    Mesh::build(|m| {
        let stone = paint(0x6b6064, MATTE);
        let ring = |r: f32, n: usize| -> Vec<(f32, f32)> { (0..n).map(|i| (i as f32 / n as f32 * TAU).sin_cos()).map(|(s, c)| (c * r, s * r)).collect() };
        m.prism(&ring(0.26, 8), 0., 0.09, 0.02, stone.shade(0.8), stone);
        m.prism(&ring(0.2, 8), 0.08, 0.3, 0.015, CLAN, CLAN.shade(0.9));
        for i in 0..8 {
            let a = (i as f32 + 0.5) / 8.0 * TAU;
            m.with(M4::ry(a), |m| m.boxy(V3(0.187, 0.2, 0.), V3(0.012, 0.07, 0.034), paint(0xffb347, GLOW)));
        }
        m.cyl(0.285, 0.15, 0.29, 0.39, 8, CLAN.shade(0.62));
        m.prism(&ring(0.135, 8), 0.36, 0.55, 0.012, CLAN, CLAN.shade(0.9));
        m.prism(&ring(0.18, 8), 0.54, 0.585, 0.012, stone.shade(0.8), stone);
        for i in 0..6 {
            m.with(M4::ry(i as f32 / 6.0 * TAU), |m| m.boxy(V3(0.155, 0.605, 0.), V3(0.03, 0.05, 0.05), CLAN.shade(0.75)));
        }
        m.with(M4::t(0., 0.585, 0.), |m| flame(m, 0.17));
    })
}

/// Pirogue amarrée.
pub fn boat() -> Mesh {
    Mesh::build(|m| {
        let hull = |t: f32| (0.075 * (1.0 - (2.0 * t - 1.0).powi(4)).max(0.0), 0.05 * (2.0 * t - 1.0).powi(4));
        let n = 10;
        for i in 0..n {
            let (a, b) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
            let ((wa, ya), (wb, yb)) = (hull(a), hull(b));
            let (xa, xb) = ((a - 0.5) * 0.62, (b - 0.5) * 0.62);
            for s in [-1.0, 1.0] {
                m.quad(V3(xa, ya - 0.05, 0.), V3(xb, yb - 0.05, 0.), V3(xb, yb + 0.05, s * wb), V3(xa, ya + 0.05, s * wa), paint(0x8a4b2a, WOOD));
            }
        }
        m.rod(V3(-0.24, 0.05, 0.22), V3(0.24, 0.05, 0.22), 0.02, 0.012, 6, paint(0xb98a5a, WOOD));
        for x in [-0.12, 0.12] {
            m.rod(V3(x, 0.05, 0.), V3(x, 0.05, 0.22), 0.009, 0.009, 4, paint(0xb98a5a, WOOD));
        }
        m.rod(V3(0.02, -0.02, 0.), V3(0.02, 0.5, 0.), 0.012, 0.008, 5, paint(0xb98a5a, WOOD));
        m.tri(V3(0.02, 0.07, 0.), V3(0.02, 0.48, 0.), V3(-0.24, 0.12, 0.05), paint(0xf6ead0, LEAF));
    })
}

/// Corps fuselé le long de x. Chaque section donne (x, hauteur du centre, demi-largeur,
/// demi-hauteur) ; le dos est sombre et le ventre clair.
fn hull(m: &mut Mesh, ribs: &[(f32, f32, f32, f32)], back: Paint, belly: Paint) {
    let n = 14;
    let at = |i: usize, j: usize| {
        let ((x, y, w, h), a) = (ribs[i], j as f32 / n as f32 * TAU);
        (V3(x, y + a.sin() * h, a.cos() * w), V3(0., a.sin() * w, a.cos() * h).norm())
    };
    for i in 0..ribs.len() - 1 {
        for j in 0..n {
            let (p, q, r, s) = (at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j));
            let col = if ((j as f32 + 0.5) / n as f32 * TAU).sin() < -0.3 { belly } else { back };
            m.soft([p.0, q.0, r.0], [p.1, q.1, r.1], col);
            m.soft([p.0, r.0, s.0], [p.1, r.1, s.1], col);
        }
    }
}

/// Nageoire en éventail : un contour, épaissi de part et d'autre de son plan.
fn fin(m: &mut Mesh, rim: &[V3], thick: V3, col: Paint) {
    let c = rim.iter().fold(V3(0., 0., 0.), |a, p| a + *p * (1.0 / rim.len() as f32));
    for i in 0..rim.len() {
        let (a, b) = (rim[i], rim[(i + 1) % rim.len()]);
        m.tri(a, b, c + thick, col);
        m.tri(b, a, c - thick, col);
    }
}

/// Dauphin en plein bond, nez vers +x, le corps arqué.
pub fn dolphin() -> Mesh {
    let (back, belly) = (paint(0x5c7f99, GLOSS), paint(0xe6eef0, GLOSS));
    Mesh::build(|m| {
        let arch = |x: f32| -0.42 * x * x;
        let ribs = [(0.45, 0.012, 0.01), (0.43, 0.022, 0.017), (0.35, 0.03, 0.026), (0.32, 0.055, 0.052), (0.25, 0.078, 0.08), (0.13, 0.092, 0.1), (0.0, 0.092, 0.1), (-0.13, 0.072, 0.08), (-0.26, 0.038, 0.05), (-0.36, 0.018, 0.028), (-0.41, 0.008, 0.012)]
            .map(|(x, w, h)| (x, arch(x) - if x > 0.33 { 0.018 } else { 0.0 }, w, h));
        hull(m, &ribs, back, belly);
        let dark = back.shade(0.8);
        fin(m, &[V3(0.06, 0.09, 0.), V3(0.0, 0.17, 0.), V3(-0.07, 0.215, 0.), V3(-0.055, 0.15, 0.), V3(-0.06, 0.085, 0.)], V3(0., 0., 0.012), dark);
        let y = arch(-0.4);
        for s in [-1.0, 1.0] {
            fin(m, &[V3(-0.36, y + 0.01, 0.), V3(-0.43, y - 0.01, s * 0.1), V3(-0.51, y - 0.03, s * 0.17), V3(-0.47, y - 0.015, s * 0.07), V3(-0.44, y - 0.005, 0.)], V3(0., 0.01, 0.), dark);
            fin(m, &[V3(0.19, -0.05, s * 0.07), V3(0.12, -0.1, s * 0.15), V3(0.03, -0.14, s * 0.19), V3(0.08, -0.07, s * 0.08)], V3(0., 0.01, 0.), dark);
            m.with(M4::t(0.29, arch(0.29) + 0.012, s * 0.064), |m| m.ball(0.011, 5, paint(0x10151a, GLOSS)));
        }
    })
}

/// Requin, nez vers +x. L'origine est au centre du corps, le dos à 0,1 au-dessus.
pub fn shark() -> Mesh {
    let (back, belly) = (paint(0x43525c, GLOSS), paint(0xdfe5e4, GLOSS));
    Mesh::build(|m| {
        let ribs = [(0.55, 0.01, 0.008), (0.5, 0.04, 0.028), (0.4, 0.075, 0.058), (0.25, 0.105, 0.088), (0.08, 0.112, 0.1), (-0.1, 0.095, 0.09), (-0.28, 0.06, 0.062), (-0.44, 0.028, 0.034), (-0.54, 0.012, 0.02)]
            .map(|(x, w, h)| (x, 0.0, w, h));
        hull(m, &ribs, back, belly);
        let dark = back.shade(0.72);
        fin(m, &[V3(0.14, 0.09, 0.), V3(0.05, 0.22, 0.), V3(-0.05, 0.325, 0.), V3(-0.075, 0.31, 0.), V3(-0.065, 0.2, 0.), V3(-0.08, 0.08, 0.)], V3(0., 0., 0.018), dark);
        fin(m, &[V3(-0.5, 0., 0.), V3(-0.6, 0.12, 0.), V3(-0.72, 0.24, 0.), V3(-0.66, 0.08, 0.), V3(-0.61, 0.0, 0.), V3(-0.66, -0.12, 0.), V3(-0.56, -0.05, 0.)], V3(0., 0., 0.012), dark);
        for s in [-1.0, 1.0] {
            fin(m, &[V3(0.24, -0.005, s * 0.09), V3(0.12, -0.005, s * 0.24), V3(0.02, -0.01, s * 0.33), V3(0.08, -0.005, s * 0.1)], V3(0., 0.012, 0.), dark);
        }
    })
}

/// Anneau plat lumineux : emplacement possible.
pub fn ring(r0: f32, r1: f32, n: usize) -> Mesh {
    Mesh::build(|m| {
        for i in 0..n {
            let (a, b) = (i as f32 / n as f32 * TAU + PI / 6., (i + 1) as f32 / n as f32 * TAU + PI / 6.);
            let p = |a: f32, r: f32| V3(a.cos() * r, 0., a.sin() * r);
            m.quad(p(a, r0), p(a, r1), p(b, r1), p(b, r0), paint(0xffffff, GLOW));
        }
    })
}

/// Dé de basalte aux points de lave, aux coins arrondis.
pub fn die() -> Mesh {
    Mesh::build(|m| {
        let (n, r) = (10, 0.24);
        let faces: [(V3, V3, V3, u8); 6] = [
            (V3(0., 1., 0.), V3(1., 0., 0.), V3(0., 0., -1.), 1),
            (V3(0., -1., 0.), V3(1., 0., 0.), V3(0., 0., 1.), 6),
            (V3(0., 0., 1.), V3(1., 0., 0.), V3(0., 1., 0.), 2),
            (V3(0., 0., -1.), V3(-1., 0., 0.), V3(0., 1., 0.), 5),
            (V3(1., 0., 0.), V3(0., 0., -1.), V3(0., 1., 0.), 3),
            (V3(-1., 0., 0.), V3(0., 0., 1.), V3(0., 1., 0.), 4),
        ];
        for (f, u, v, pips) in faces {
            let at = |i: usize, j: usize| {
                let p = f + u * (i as f32 / n as f32 * 2. - 1.) + v * (j as f32 / n as f32 * 2. - 1.);
                let c = |x: f32| x.clamp(-1. + r, 1. - r);
                let core = V3(c(p.0), c(p.1), c(p.2));
                let d = (p - core).norm();
                (core + d * r, d)
            };
            for i in 0..n {
                for j in 0..n {
                    let ((a, na), (b, nb), (c, nc), (d, nd)) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
                    let col = paint(0x3a3036, GLOSS);
                    m.soft([a, b, c], [na, nb, nc], col);
                    m.soft([a, c, d], [na, nc, nd], col);
                }
            }
            let k = 0.46;
            let spots: &[(f32, f32)] = match pips {
                1 => &[(0., 0.)],
                2 => &[(-1., -1.), (1., 1.)],
                3 => &[(-1., -1.), (0., 0.), (1., 1.)],
                4 => &[(-1., -1.), (-1., 1.), (1., -1.), (1., 1.)],
                5 => &[(-1., -1.), (-1., 1.), (1., -1.), (1., 1.), (0., 0.)],
                _ => &[(-1., -1.), (-1., 0.), (-1., 1.), (1., -1.), (1., 0.), (1., 1.)],
            };
            for &(x, y) in spots {
                let c = f * 1.006 + u * (x * k) + v * (y * k);
                let s = if pips == 1 { 0.25 } else { 0.16 };
                for i in 0..12 {
                    let p = |i: usize| {
                        let a = i as f32 / 12.0 * TAU;
                        c + (u * a.cos() + v * a.sin()) * s
                    };
                    m.tri(c, p(i), p(i + 1), paint(0xffa23a, GLOW));
                }
            }
        }
    })
}

/// Rotation qui amène la face `n` vers le haut.
pub fn die_face_up(n: u8) -> M4 {
    match n {
        1 => M4::ID,
        6 => M4::rx(PI),
        2 => M4::rx(-PI / 2.),
        5 => M4::rx(PI / 2.),
        3 => M4::rz(PI / 2.),
        _ => M4::rz(-PI / 2.),
    }
}

// ——— Les cartes : un cadre épais et une vraie scène au fond ———

/// Dimensions en pixels.
pub const CARD: (f32, f32) = (104.0, 146.0);
const DEPTH: f32 = 26.0;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Face {
    Good(Res),
    Omen(Omen),
}

impl Face {
    pub const ALL: [Face; 10] = [
        Face::Good(Res::Bamboo),
        Face::Good(Res::Coral),
        Face::Good(Res::Taro),
        Face::Good(Res::Pearl),
        Face::Good(Res::Obsidian),
        Face::Omen(Omen::Watcher),
        Face::Omen(Omen::Carpenters),
        Face::Omen(Omen::Tide),
        Face::Omen(Omen::Tribute),
        Face::Omen(Omen::Legend),
    ];
    pub fn index(self) -> usize {
        Face::ALL.iter().position(|&f| f == self).unwrap()
    }
    pub fn title(self) -> &'static str {
        let (fr, en) = [
            ("BAMBOU", "BAMBOO"),
            ("CORAIL", "CORAL"),
            ("TARO", "TARO"),
            ("NACRE", "PEARL"),
            ("OBSIDIENNE", "OBSIDIAN"),
            ("GUETTEUR", "WATCHER"),
            ("CHARPENTIERS", "CARPENTERS"),
            ("GRANDE MARÉE", "GREAT TIDE"),
            ("TRIBUT", "TRIBUTE"),
            ("LÉGENDE", "LEGEND"),
        ][self.index()];
        crate::lang::t(fr, en)
    }
    /// Couleur du cadre, haut et bas du fond.
    fn hues(self) -> (u32, u32, u32) {
        match self {
            Face::Good(Res::Bamboo) => (0xdfe3b4, 0xbfe0a0, 0x4f8a3c),
            Face::Good(Res::Coral) => (0xf6d9cf, 0x8fe0dc, 0x1b7f93),
            Face::Good(Res::Taro) => (0xe9d9c0, 0xf4d58a, 0x8a5a34),
            Face::Good(Res::Pearl) => (0xf5ece0, 0xf7e3ea, 0xb98aa8),
            Face::Good(Res::Obsidian) => (0xcfc7d8, 0x9d86c9, 0x35284f),
            Face::Omen(Omen::Watcher) => (0x4a3136, 0xf08a4b, 0x5a2238),
            Face::Omen(Omen::Carpenters) => (0x4a3136, 0xf3c777, 0x9a5a35),
            Face::Omen(Omen::Tide) => (0x4a3136, 0x9be0ea, 0x145a86),
            Face::Omen(Omen::Tribute) => (0x4a3136, 0xf2d27a, 0x7c3b4e),
            Face::Omen(Omen::Legend) => (0x4a3136, 0x6b56b8, 0x1c1238),
        }
    }
}

/// Le cadre et son alcôve. La face regarde +z ; le dos est décoré à part.
pub fn card_frame(face: Face) -> Mesh {
    let (w, h) = CARD;
    let (rim, top, bottom) = face.hues();
    let (rim, top, bottom) = (paint(rim, MATTE), paint(top, MATTE), paint(bottom, MATTE));
    Mesh::build(|m| {
        let outer = rounded_rect(w, h, 11.0);
        // Ouverture décalée vers le haut : le titre tient dessous.
        let inner: Vec<(f32, f32)> = rounded_rect(w - 15.0, h - 40.0, 7.0).into_iter().map(|p| (p.0, p.1 + 12.0)).collect();
        let n = outer.len();
        let at = |p: (f32, f32), z: f32| V3(p.0, p.1, z);
        for i in 0..n {
            let j = (i + 1) % n;
            m.quad(at(outer[i], 0.), at(outer[j], 0.), at(inner[j], 0.), at(inner[i], 0.), rim);
            m.quad(at(outer[i], -DEPTH), at(outer[j], -DEPTH), at(outer[j], 0.), at(outer[i], 0.), rim.shade(0.7));
            m.quad(at(inner[i], 0.), at(inner[j], 0.), at(inner[j], -DEPTH + 3.), at(inner[i], -DEPTH + 3.), bottom.mix(top, 0.35).shade(0.8));
            m.tri(at(outer[j], -DEPTH), at(outer[i], -DEPTH), V3(0., 0., -DEPTH), paint(0x5a2a22, MATTE));
        }
        // Ciel en dégradé au fond.
        let (x, y0, y1) = (w / 2. - 7., -h / 2. + 31., h / 2. - 7.);
        for i in 0..8 {
            let (a, b) = (i as f32 / 8., (i + 1) as f32 / 8.);
            let (ya, yb) = (y0 + (y1 - y0) * a, y0 + (y1 - y0) * b);
            m.quad(V3(-x, ya, -DEPTH + 3.), V3(x, ya, -DEPTH + 3.), V3(x, yb, -DEPTH + 3.), V3(-x, yb, -DEPTH + 3.), bottom.mix(top, (a + b) / 2.));
        }
        // Sol de l'alcôve, légèrement en pente vers le spectateur.
        m.quad(V3(-x, y0 + 14., -DEPTH + 3.), V3(x, y0 + 14., -DEPTH + 3.), V3(x, y0 + 1., -1.), V3(-x, y0 + 1., -1.), bottom.shade(0.8));
    })
}

/// La scène d'une carte, posée à l'origine, haute d'environ une unité.
pub fn card_scene(face: Face) -> Mesh {
    let mut rng = Rng::new(face.index() as u64 * 97 + 5);
    let r = &mut rng;
    Mesh::build(|m| match face {
        Face::Good(Res::Bamboo) => {
            for (x, z, h) in [(-0.3, 0.0, 1.05), (-0.1, -0.12, 1.2), (0.1, 0.1, 0.95), (0.3, -0.05, 1.1)] {
                m.with(M4::t(x, 0., z), |m| bamboo(m, h, 0.05, r));
            }
        }
        Face::Good(Res::Coral) => {
            coral(m, V3(0., 0., 0.), V3(0., 1., 0.), 0.3, 0.075, 3, paint(0xf0585c, MATTE), r);
            m.with(M4::t(-0.32, 0., 0.12), |m| coral(m, V3(0., 0., 0.), V3(-0.2, 1., 0.).norm(), 0.17, 0.05, 2, paint(0xf7a35c, MATTE), r));
            m.with(M4::t(0.33, 0., 0.1), |m| coral(m, V3(0., 0., 0.), V3(0.2, 1., 0.).norm(), 0.18, 0.05, 2, paint(0xe04f8a, MATTE), r));
        }
        Face::Good(Res::Taro) => {
            taro(m, 0.92, r);
            m.blob(V3(0.17, 0.13, 0.17), 0.12, 9, paint(0x9a6a72, MATTE), r);
        }
        Face::Good(Res::Pearl) => m.with(M4::t(0., 0.3, 0.12) * M4::rx(0.35), |m| oyster(m, 0.46)),
        Face::Good(Res::Obsidian) => {
            for (x, z, h, w) in [(0., 0., 1.0, 0.19), (-0.26, 0.05, 0.62, 0.14), (0.27, 0.02, 0.7, 0.15), (0.1, 0.2, 0.36, 0.1), (-0.12, 0.2, 0.3, 0.1)] {
                m.with(M4::t(x, 0., z), |m| shard(m, h, w, r));
            }
        }
        Face::Omen(Omen::Watcher) => {
            // Tour de guet au bord du cratère, feu allumé.
            let w = paint(0x9a6b43, WOOD);
            for (x, z) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)] {
                m.rod(V3(x * 0.24, 0., z * 0.2), V3(x * 0.13, 0.62, z * 0.11), 0.032, 0.026, 6, w);
            }
            for y in [0.2, 0.42] {
                m.boxy(V3(0., y, 0.18 - y * 0.12), V3(0.38 - y * 0.25, 0.03, 0.03), w.shade(0.8));
            }
            m.boxy(V3(0., 0.63, 0.), V3(0.42, 0.045, 0.36), w.shade(1.1));
            for x in [-0.18, 0.18] {
                m.boxy(V3(x, 0.71, 0.16), V3(0.03, 0.13, 0.03), w.shade(0.8));
            }
            m.boxy(V3(0., 0.76, 0.16), V3(0.4, 0.025, 0.03), w.shade(0.8));
            m.with(M4::t(0., 0.65, 0.), |m| {
                m.cyl(0.07, 0.11, 0., 0.1, 8, paint(0x4a4044, MATTE));
                m.with(M4::t(0., 0.09, 0.), |m| flame(m, 0.34));
            });
        }
        Face::Omen(Omen::Carpenters) => {
            m.with(M4::t(0., 0.2, -0.05) * M4::ry(0.5) * M4::s(1.15), |m| {
                let mut b = bridge();
                for v in b.v.chunks_exact_mut(10) {
                    if v[9] == TINTED {
                        (v[6], v[7], v[8]) = (v[6] * 0.72, v[7] * 0.36, v[8] * 0.14);
                        v[9] = WOOD;
                    }
                }
                let at = M4::t(0., 0.2, -0.05) * M4::ry(0.5) * M4::s(1.15);
                for v in b.v.chunks_exact(10) {
                    let (p, n) = (at.point(V3(v[0], v[1], v[2])), at.dir(V3(v[3], v[4], v[5])).norm());
                    m.v.extend([p.0, p.1, p.2, n.0, n.1, n.2, v[6], v[7], v[8], v[9]]);
                }
            });
            // Maillet en suspens.
            m.with(M4::t(0.12, 0.62, 0.1) * M4::rz(0.7), |m| {
                m.cyl(0.03, 0.035, -0.2, 0.22, 7, paint(0xd8aa6c, WOOD));
                m.with(M4::t(0., 0.26, 0.) * M4::rz(PI / 2.), |m| m.cyl(0.09, 0.09, -0.15, 0.15, 10, paint(0x7a4a2a, WOOD)));
            });
        }
        Face::Omen(Omen::Tide) => {
            // Rouleau qui se referme, en tranches.
            let n = 16;
            for k in 0..3 {
                let (z, s) = (0.18 - 0.2 * k as f32, 1.0 - 0.16 * k as f32);
                let at = |i: usize, thick: f32| {
                    let t = i as f32 / n as f32;
                    let a = -0.5 * PI + t * 1.42 * PI;
                    let r = (0.42 - 0.2 * t) * s;
                    V3(-0.04 + a.cos() * (r + thick) * 0.8, 0.13 + 0.46 * s + a.sin() * (r + thick) * 0.82, z)
                };
                for i in 0..n {
                    let th = |i: usize| 0.2 * (1.0 - i as f32 / n as f32) + 0.03;
                    let c = paint(0x1d7fae, GLOSS).mix(paint(0xd9f6f7, GLOSS), (i as f32 / n as f32).powi(2)).shade(1.0 + 0.2 * k as f32);
                    let d = V3(0., 0., -0.17);
                    m.quad(at(i, 0.), at(i + 1, 0.), at(i + 1, th(i + 1)), at(i, th(i)), c);
                    m.quad(at(i, th(i)), at(i + 1, th(i + 1)), at(i + 1, th(i + 1)) + d, at(i, th(i)) + d, c.shade(1.2));
                    m.quad(at(i, 0.), at(i + 1, 0.), at(i + 1, 0.) + d, at(i, 0.) + d, c.shade(0.75));
                }
            }
            m.boxy(V3(0., 0.09, 0.), V3(0.84, 0.18, 0.5), paint(0x1d7fae, GLOSS));
        }
        Face::Omen(Omen::Tribute) => {
            // Panier tressé débordant de biens.
            for i in 0..5 {
                let (a, b) = (0.24 + 0.035 * i as f32, 0.24 + 0.035 * (i + 1) as f32);
                m.cyl(a, b, i as f32 * 0.075, (i + 1) as f32 * 0.075 - 0.008, 14, paint(if i % 2 == 0 { 0xc08a4a } else { 0x9a6a36 }, WOOD));
            }
            m.with(M4::t(-0.16, 0.36, 0.05) * M4::rz(0.25), |m| bamboo(m, 0.6, 0.035, r));
            m.with(M4::t(0.14, 0.34, -0.02), |m| shard(m, 0.45, 0.1, r));
            m.with(M4::t(0.02, 0.36, 0.1), |m| coral(m, V3(0., 0., 0.), V3(0., 1., 0.), 0.13, 0.04, 2, paint(0xf0585c, MATTE), r));
            for (x, z) in [(0.2, 0.18), (-0.1, 0.24), (0.05, 0.26)] {
                m.with(M4::t(x, 0.42, z), |m| m.ball(0.06, 7, paint(0xfff3ea, GLOSS)));
            }
        }
        Face::Omen(Omen::Legend) => {
            // Cœur de lave en lévitation au-dessus d'un socle.
            m.cyl(0.3, 0.24, 0., 0.09, 8, paint(0x5a4e5e, MATTE));
            m.cyl(0.2, 0.17, 0.09, 0.17, 8, paint(0x6c5f70, MATTE));
            m.with(M4::t(0., 0.6, 0.), |m| {
                for i in 0..6 {
                    let (a, b) = (i as f32 / 6. * TAU, (i + 1) as f32 / 6. * TAU);
                    let p = |a: f32| V3(a.cos() * 0.2, 0.05, a.sin() * 0.2);
                    let c = paint([0xff8a2a, 0xffb545, 0xff6a2a][i % 3], GLOW);
                    m.tri(p(a), V3(0., 0.36, 0.), p(b), c);
                    m.tri(p(a), p(b), V3(0., -0.3, 0.), c.shade(0.75));
                }
            });
            for i in 0..5 {
                let a = i as f32 / 5. * TAU;
                m.with(M4::t(a.cos() * 0.36, 0.5 + 0.14 * (a * 2.).sin(), a.sin() * 0.3), |m| shard(m, 0.13, 0.04, r));
            }
        }
    })
}

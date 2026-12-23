use crate::{EdgeId, NodeId, Rng, TileId, Topology, VOLCANO};
use std::sync::Arc;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Res {
    Bamboo,
    Coral,
    Taro,
    Pearl,
    Obsidian,
}

impl Res {
    pub const ALL: [Res; 5] = [Res::Bamboo, Res::Coral, Res::Taro, Res::Pearl, Res::Obsidian];
    pub fn name(self) -> &'static str {
        ["bambou", "corail", "taro", "nacre", "obsidienne"][self as usize]
    }
}

/// Un lot de ressources, indexé par `Res`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Goods(pub [u8; 5]);

impl Goods {
    pub const fn of(bamboo: u8, coral: u8, taro: u8, pearl: u8, obsidian: u8) -> Self {
        Goods([bamboo, coral, taro, pearl, obsidian])
    }
    pub fn one(r: Res) -> Self {
        Self::many(r, 1)
    }
    pub fn many(r: Res, n: u8) -> Self {
        let mut g = Goods::default();
        g.0[r as usize] = n;
        g
    }
    pub fn get(&self, r: Res) -> u8 {
        self.0[r as usize]
    }
    pub fn total(&self) -> u32 {
        self.0.iter().map(|&n| n as u32).sum()
    }
    pub fn is_empty(&self) -> bool {
        self.total() == 0
    }
    pub fn covers(&self, cost: &Goods) -> bool {
        (0..5).all(|i| self.0[i] >= cost.0[i])
    }
    pub fn add(&mut self, o: &Goods) {
        for i in 0..5 {
            self.0[i] = self.0[i].saturating_add(o.0[i]);
        }
    }
    /// L'appelant a vérifié `covers`.
    pub fn sub(&mut self, o: &Goods) {
        for i in 0..5 {
            self.0[i] -= o.0[i];
        }
    }
    pub fn missing(&self, cost: &Goods) -> Goods {
        let mut g = Goods::default();
        for i in 0..5 {
            g.0[i] = cost.0[i].saturating_sub(self.0[i]);
        }
        g
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Tile {
    /// `None` pour le volcan.
    pub res: Option<Res>,
    pub number: u8,
}

impl Tile {
    /// Nombre de combinaisons de deux dés (sur 36) qui activent la tuile.
    pub fn chances(&self) -> u8 {
        if self.number == 0 { 0 } else { 6 - (7i8 - self.number as i8).unsigned_abs() }
    }
}

/// Taux d'échange d'un mouillage : `None` = 3 contre 1 pour tout.
pub type Mooring = Option<Res>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Building {
    Post,
    Citadel,
}

/// Tout ce qui est visible sur la table. Les règles de placement vivent ici :
/// le serveur et le navigateur s'en servent tous les deux.
#[derive(Clone, PartialEq, Debug)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Table {
    /// Forme de l'archipel, propre à chaque partie.
    #[cfg_attr(feature = "serde", serde(with = "crate::topology::wire"))]
    topology: Arc<Topology>,
    pub tiles: Vec<Tile>,
    pub moorings: Vec<Mooring>,
    pub buildings: Vec<Option<(usize, Building)>>,
    pub bridges: Vec<Option<usize>>,
    /// Tuile étouffée par la cendre.
    pub ash: Option<TileId>,
    /// Tuiles enrichies par une cendre retombée.
    pub fertile: Vec<bool>,
}

impl Table {
    pub fn deal(rng: &mut Rng) -> Self {
        let (t, numbers) = loop {
            let t = Topology::random(rng);
            if let Some(numbers) = Self::spread_numbers(&t, rng) {
                break (t, numbers);
            }
        };
        let n = t.hexes.len();
        let mut lands: Vec<Res> = [(Res::Bamboo, 5), (Res::Coral, 4), (Res::Taro, 4), (Res::Pearl, 4), (Res::Obsidian, 4)]
            .iter()
            .flat_map(|&(r, k)| std::iter::repeat_n(r, k))
            .collect();
        rng.shuffle(&mut lands);

        let mut moorings: Vec<Mooring> = Res::ALL.iter().map(|&r| Some(r)).chain([None; 4]).collect();
        rng.shuffle(&mut moorings);

        let (nodes, edges) = (t.nodes.len(), t.edges.len());
        Table {
            topology: Arc::new(t),
            tiles: (0..n)
                .map(|i| if i == VOLCANO { Tile { res: None, number: 0 } } else { Tile { res: Some(lands[i - 1]), number: numbers[i - 1] } })
                .collect(),
            moorings,
            buildings: vec![None; nodes],
            bridges: vec![None; edges],
            ash: None,
            fertile: vec![false; n],
        }
    }

    /// Numéros des îlots, dans l'ordre des tuiles après le volcan. Les 6 et les 8 ne se touchent
    /// jamais ; deux numéros égaux non plus. `None` si l'archipel s'y prête trop mal.
    fn spread_numbers(t: &Topology, rng: &mut Rng) -> Option<[u8; 21]> {
        let mut numbers = [2, 3, 3, 4, 4, 5, 5, 5, 6, 6, 8, 8, 9, 9, 9, 10, 10, 10, 11, 11, 12];
        let pairs: Vec<(TileId, TileId)> = t.edges.iter().filter_map(|e| match e.tiles[..] {
            [a, b] if a != VOLCANO && b != VOLCANO => Some((a - 1, b - 1)),
            _ => None,
        }).collect();
        (0..10_000).find_map(|_| {
            rng.shuffle(&mut numbers);
            let clash = pairs.iter().any(|&(a, b)| {
                let (a, b) = (numbers[a], numbers[b]);
                a == b || (matches!(a, 6 | 8) && matches!(b, 6 | 8))
            });
            (!clash).then_some(numbers)
        })
    }

    pub fn topology(&self) -> &Arc<Topology> {
        &self.topology
    }

    /// Emplacement libre, sans voisin immédiat.
    pub fn is_open(&self, n: NodeId) -> bool {
        n < self.buildings.len() && self.buildings[n].is_none() && self.topology.neighbours(n).all(|m| self.buildings[m].is_none())
    }

    pub fn can_post(&self, who: usize, n: NodeId) -> bool {
        self.is_open(n) && self.topology.nodes[n].edges.iter().any(|&e| self.bridges[e] == Some(who))
    }

    pub fn can_citadel(&self, who: usize, n: NodeId) -> bool {
        self.buildings.get(n).copied().flatten() == Some((who, Building::Post))
    }

    /// Une passerelle prolonge le réseau, sans traverser le comptoir d'un rival.
    pub fn can_bridge(&self, who: usize, e: EdgeId) -> bool {
        if self.bridges.get(e) != Some(&None) {
            return false;
        }
        let edge = &self.topology.edges[e];
        [edge.a, edge.b].iter().any(|&n| match self.buildings[n] {
            Some((p, _)) => p == who,
            None => self.topology.nodes[n].edges.iter().any(|&f| self.bridges[f] == Some(who)),
        })
    }

    pub fn post_spots(&self, who: usize) -> Vec<NodeId> {
        (0..self.buildings.len()).filter(|&n| self.can_post(who, n)).collect()
    }
    pub fn citadel_spots(&self, who: usize) -> Vec<NodeId> {
        (0..self.buildings.len()).filter(|&n| self.can_citadel(who, n)).collect()
    }
    pub fn bridge_spots(&self, who: usize) -> Vec<EdgeId> {
        (0..self.bridges.len()).filter(|&e| self.can_bridge(who, e)).collect()
    }
    pub fn ash_spots(&self) -> Vec<TileId> {
        (0..self.tiles.len()).filter(|&t| t != VOLCANO && self.ash != Some(t)).collect()
    }

    pub fn owners_around(&self, tile: TileId) -> Vec<usize> {
        let mut v: Vec<usize> = self.topology.tile_nodes[tile].iter().filter_map(|&n| self.buildings[n].map(|b| b.0)).collect();
        v.sort_unstable();
        v.dedup();
        v
    }

    /// Meilleur taux d'échange avec la réserve.
    pub fn rate(&self, who: usize, give: Res) -> u8 {
        let t = &self.topology;
        t.moorings
            .iter()
            .zip(&self.moorings)
            .filter(|(&e, _)| [t.edges[e].a, t.edges[e].b].iter().any(|&n| matches!(self.buildings[n], Some((p, _)) if p == who)))
            .map(|(_, m)| match m {
                None => 3,
                Some(r) if *r == give => 2,
                _ => 4,
            })
            .min()
            .unwrap_or(4)
    }

    /// Longueur du plus long trajet continu de passerelles d'un clan.
    pub fn longest_crossing(&self, who: usize) -> u8 {
        fn walk(t: &Table, who: usize, at: NodeId, used: &mut [bool]) -> u8 {
            if matches!(t.buildings[at], Some((p, _)) if p != who) && used.iter().any(|&u| u) {
                return 0;
            }
            let mut best = 0;
            for &e in &t.topology.nodes[at].edges {
                if t.bridges[e] == Some(who) && !used[e] {
                    used[e] = true;
                    best = best.max(1 + walk(t, who, t.topology.edges[e].other(at), used));
                    used[e] = false;
                }
            }
            best
        }
        let mut used = vec![false; self.bridges.len()];
        (0..self.buildings.len()).map(|n| walk(self, who, n, &mut used)).max().unwrap_or(0)
    }
}

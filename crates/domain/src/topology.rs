//! Forme de l'archipel : 21 îlots et un volcan, tirés au hasard à chaque partie. La terre est
//! faite de trois bras identiques autour du centre ; le volcan prend ensuite la place d'un des
//! hexagones, au cœur des terres ou sur la côte. Sommets, arêtes et mouillages se déduisent de
//! la liste des hexagones.

use crate::Rng;
use std::collections::HashMap;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// Hexagone en coordonnées axiales, pointe en haut.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Hex {
    pub q: i32,
    pub r: i32,
}

impl Hex {
    pub const fn new(q: i32, r: i32) -> Self {
        Hex { q, r }
    }
    /// Rotation d'un tiers de tour autour du centre de l'archipel.
    pub fn third_turn(self) -> Self {
        Hex::new(-self.q - self.r, self.q)
    }
    /// Les trois positions qu'un tiers de tour échange entre elles.
    pub fn orbit(self) -> [Hex; 3] {
        let h = self.third_turn();
        [self, h, h.third_turn()]
    }
    /// Distance au centre de l'archipel, en hexagones.
    pub fn distance(self) -> i32 {
        self.q.abs().max(self.r.abs()).max((self.q + self.r).abs())
    }
    /// Centre sur la grille entière (unités : √3/2 en x, 1/2 en y).
    pub fn lattice(self) -> (i32, i32) {
        (2 * self.q + self.r, 3 * self.r)
    }
    pub fn neighbours(self) -> [Hex; 6] {
        [(1, 0), (0, 1), (-1, 1), (-1, 0), (0, -1), (1, -1)].map(|(q, r)| Hex::new(self.q + q, self.r + r))
    }
}

pub type NodeId = usize;
pub type EdgeId = usize;
pub type TileId = usize;

#[derive(Debug)]
pub struct Node {
    pub x: i32,
    pub y: i32,
    pub tiles: Vec<TileId>,
    pub edges: Vec<EdgeId>,
}

#[derive(Debug)]
pub struct Edge {
    pub a: NodeId,
    pub b: NodeId,
    pub tiles: Vec<TileId>,
}

impl Edge {
    pub fn other(&self, n: NodeId) -> NodeId {
        if self.a == n { self.b } else { self.a }
    }
    pub fn touches(&self, n: NodeId) -> bool {
        self.a == n || self.b == n
    }
}

/// Le graphe d'un archipel. Deux topologies sont égales si elles ont les mêmes hexagones.
#[derive(Debug)]
pub struct Topology {
    /// Le premier est le volcan.
    pub hexes: Vec<Hex>,
    pub tile_nodes: Vec<[NodeId; 6]>,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    /// Arêtes côtières qui accueillent un mouillage.
    pub moorings: Vec<EdgeId>,
}

impl PartialEq for Topology {
    fn eq(&self, other: &Self) -> bool {
        self.hexes == other.hexes
    }
}

/// Le volcan est toujours la tuile 0, où qu'il se trouve.
pub const VOLCANO: TileId = 0;
pub const MOORINGS: usize = 9;
pub const ISLETS: usize = 21;
/// Aucun îlot ne s'éloigne du centre de plus de ce nombre d'hexagones.
pub const REACH: i32 = 4;
/// En dessous, trop peu d'emplacements touchent trois îlots pour bien démarrer.
const MIN_TRIPLE_NODES: usize = 15;
const MIN_VOLCANO_NEIGHBOURS: usize = 4;

impl Topology {
    /// Graphe d'une liste d'hexagones distincts, d'un seul tenant, le volcan en tête.
    pub fn new(hexes: Vec<Hex>) -> Self {
        let mut node_at: HashMap<(i32, i32), NodeId> = HashMap::new();
        let mut edge_at: HashMap<(NodeId, NodeId), EdgeId> = HashMap::new();
        let mut nodes: Vec<Node> = vec![];
        let mut edges: Vec<Edge> = vec![];
        let mut tile_nodes = vec![];
        for (t, h) in hexes.iter().enumerate() {
            let (cx, cy) = h.lattice();
            let ids = [(0, -2), (1, -1), (1, 1), (0, 2), (-1, 1), (-1, -1)].map(|(dx, dy)| {
                let (x, y) = (cx + dx, cy + dy);
                let id = *node_at.entry((x, y)).or_insert_with(|| {
                    nodes.push(Node { x, y, tiles: vec![], edges: vec![] });
                    nodes.len() - 1
                });
                nodes[id].tiles.push(t);
                id
            });
            for i in 0..6 {
                let (a, b) = (ids[i].min(ids[(i + 1) % 6]), ids[i].max(ids[(i + 1) % 6]));
                let e = *edge_at.entry((a, b)).or_insert_with(|| {
                    edges.push(Edge { a, b, tiles: vec![] });
                    let e = edges.len() - 1;
                    nodes[a].edges.push(e);
                    nodes[b].edges.push(e);
                    e
                });
                edges[e].tiles.push(t);
            }
            tile_nodes.push(ids);
        }

        // On longe la côte extérieure et on répartit les mouillages à intervalles réguliers.
        // Un sommet côtier touche exactement deux arêtes côtières : le tour se referme.
        let first = (0..edges.len())
            .filter(|&e| edges[e].tiles.len() == 1)
            .min_by_key(|&e| (nodes[edges[e].a].y + nodes[edges[e].b].y, nodes[edges[e].a].x))
            .unwrap();
        let mut coast = vec![first];
        let mut at = edges[first].b;
        loop {
            let last = *coast.last().unwrap();
            let next = nodes[at].edges.iter().copied().find(|&e| e != last && edges[e].tiles.len() == 1).unwrap();
            if next == first {
                break;
            }
            at = edges[next].other(at);
            coast.push(next);
        }
        let moorings = (0..MOORINGS).map(|k| coast[(k * coast.len() / MOORINGS + 1) % coast.len()]).collect();

        Topology { hexes, tile_nodes, nodes, edges, moorings }
    }

    /// Tire un archipel jouable. Toujours le même pour la même suite de tirages.
    pub fn random(rng: &mut Rng) -> Self {
        (0..20_000).find_map(|_| Self::attempt(rng)).unwrap_or_else(Self::triskelion)
    }

    /// La forme d'origine : trois bras droits autour du volcan.
    pub fn triskelion() -> Self {
        let arm = [(1, 0), (1, -1), (2, 0), (2, -1), (2, -2), (3, 0), (3, -1)];
        let mut hexes = vec![Hex::new(0, 0)];
        hexes.extend(arm.into_iter().flat_map(|(q, r)| Hex::new(q, r).orbit()));
        Topology::new(hexes)
    }

    /// Un tirage : le centre, plus sept orbites d'un tiers de tour prises au hasard parmi celles à
    /// portée. Toutes les combinaisons valables ont la même chance de sortir.
    fn attempt(rng: &mut Rng) -> Option<Self> {
        let centre = Hex::new(0, 0);
        let mut orbits: Vec<Hex> = (-REACH..=REACH)
            .flat_map(|q| (-REACH..=REACH).map(move |r| Hex::new(q, r)))
            .filter(|&h| h != centre && h.distance() <= REACH && h.orbit().iter().all(|o| (h.q, h.r) <= (o.q, o.r)))
            .collect();
        rng.shuffle(&mut orbits);
        let mut land = vec![centre];
        land.extend(orbits[..ISLETS / 3].iter().flat_map(|h| h.orbit()));

        let near = |h: Hex| h.neighbours().iter().filter(|m| land.contains(m)).count();
        let mut reached = vec![centre];
        let mut i = 0;
        while let Some(&h) = reached.get(i) {
            reached.extend(h.neighbours().into_iter().filter(|n| land.contains(n) && !reached.contains(n)).collect::<Vec<_>>());
            i += 1;
        }
        // D'un seul tenant, et au plus un îlot pendant par bras.
        if reached.len() < land.len() || land.iter().filter(|&&h| near(h) < 2).count() > 3 {
            return None;
        }
        // Le volcan touche au moins quatre îlots : au cœur des terres ou sur la côte.
        let slopes: Vec<Hex> = land.iter().copied().filter(|&h| near(h) >= MIN_VOLCANO_NEIGHBOURS).collect();
        if slopes.is_empty() {
            return None;
        }
        let volcano = slopes[rng.below(slopes.len())];
        let mut hexes = vec![volcano];
        hexes.extend(land.into_iter().filter(|&h| h != volcano));
        let t = Topology::new(hexes);
        // Euler : sommets - arêtes + tuiles = 1 seulement sans lagune enclavée.
        let lagoon = t.nodes.len() + t.hexes.len() != t.edges.len() + 1;
        let triples = t.nodes.iter().filter(|n| n.tiles.len() == 3).count();
        (!lagoon && triples >= MIN_TRIPLE_NODES).then_some(t)
    }

    pub fn neighbours(&self, n: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        self.nodes[n].edges.iter().map(move |&e| self.edges[e].other(n))
    }

    pub fn edge_between(&self, a: NodeId, b: NodeId) -> Option<EdgeId> {
        self.nodes[a].edges.iter().copied().find(|&e| self.edges[e].touches(b))
    }
}

/// Sur le réseau, une topologie ne voyage que par sa liste d'hexagones.
#[cfg(feature = "serde")]
pub(crate) mod wire {
    use super::{Hex, Topology};
    use serde::{de::Error, Deserialize, Deserializer, Serialize, Serializer};
    use std::sync::Arc;

    pub fn serialize<S: Serializer>(t: &Arc<Topology>, s: S) -> Result<S::Ok, S::Error> {
        t.hexes.serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Arc<Topology>, D::Error> {
        let hexes = Vec::<Hex>::deserialize(d)?;
        let distinct = hexes.iter().enumerate().all(|(i, h)| !hexes[..i].contains(h));
        let joined = hexes.iter().all(|h| hexes.len() == 1 || h.neighbours().iter().any(|n| hexes.contains(n)));
        if hexes.len() != super::ISLETS + 1 || !distinct || !joined {
            return Err(D::Error::custom("archipel invalide"));
        }
        Ok(Arc::new(Topology::new(hexes)))
    }
}

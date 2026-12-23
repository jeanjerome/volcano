use crate::*;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// Ce que tout le monde sait d'un joueur.
#[derive(Clone, PartialEq, Debug)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Rival {
    pub cards: u8,
    pub omens: u8,
    pub embers: u8,
    pub watchers: u8,
    pub renown: u8,
    pub crossing: u8,
    pub owes: u8,
    /// Bridges, posts, citadels restants.
    pub stock: (u8, u8, u8),
}

/// La partie vue depuis un siège. C'est la seule forme qui quitte le serveur :
/// la main des autres, la pioche et la graine des dés n'y figurent pas.
#[derive(Clone, PartialEq, Debug)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct View {
    pub me: Option<usize>,
    pub table: Table,
    pub players: Vec<Rival>,
    pub hand: Goods,
    /// Mes présages ; `true` s'ils sont jouables (pas achetés ce tour-ci).
    pub omens: Vec<(Omen, bool)>,
    /// Mon renom réel, légendes comprises.
    pub my_renown: u8,
    pub bank: Goods,
    pub deck: u8,
    pub active: usize,
    pub phase: Phase,
    pub turn: u32,
    pub dice: Option<(u8, u8)>,
    /// Nombre de fois où chaque somme est sortie, de 2 à 12.
    pub rolls: [u16; 11],
    pub offer: Option<Offer>,
    pub offers_made: u8,
    pub free_bridges: u8,
    pub omen_played: bool,
    pub crossing: Option<usize>,
    pub watch: Option<usize>,
}

impl View {
    pub fn my_turn(&self) -> bool {
        self.me == Some(self.active)
    }
    pub fn my_embers(&self) -> u8 {
        self.me.map_or(0, |m| self.players[m].embers)
    }
    pub fn victims(&self, tile: TileId) -> Vec<usize> {
        self.table.owners_around(tile).into_iter().filter(|&p| p != self.active && self.players[p].cards > 0).collect()
    }
}

impl Game {
    pub fn view(&self, me: Option<usize>) -> View {
        let over = self.is_over();
        View {
            me,
            table: self.table.clone(),
            players: (0..self.players.len())
                .map(|p| {
                    let pl = &self.players[p];
                    Rival {
                        cards: pl.hand.total() as u8,
                        omens: pl.omens.len() as u8,
                        embers: pl.embers,
                        watchers: pl.watchers,
                        renown: if over { self.renown(p) } else { self.public_renown(p) },
                        crossing: self.table.longest_crossing(p),
                        owes: pl.owes,
                        stock: self.stock(p),
                    }
                })
                .collect(),
            hand: me.map_or(Goods::default(), |m| self.players[m].hand),
            omens: me.map_or(vec![], |m| self.players[m].omens.iter().map(|&(o, t)| (o, t < self.turn)).collect()),
            my_renown: me.map_or(0, |m| self.renown(m)),
            bank: self.bank,
            deck: self.deck_left() as u8,
            active: self.active,
            phase: self.phase,
            turn: self.turn,
            dice: self.dice,
            rolls: self.rolls,
            offer: self.offer.clone(),
            offers_made: self.offers_made,
            free_bridges: self.free_bridges,
            omen_played: self.omen_played,
            crossing: self.crossing,
            watch: self.watch,
        }
    }
}

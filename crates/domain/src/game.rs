use crate::{Building, EdgeId, Goods, NodeId, Res, Rng, Table, TileId, VOLCANO};
use std::fmt;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

pub const TARGET: u8 = 10;
pub const BANK: u8 = 20;
pub const STOCK_POSTS: u8 = 5;
pub const STOCK_CITADELS: u8 = 4;
pub const STOCK_BRIDGES: u8 = 16;
/// Au-delà, l'éruption brûle une partie de l'entrepôt.
pub const STOREHOUSE: u32 = 8;
pub const MAX_EMBERS: u8 = 6;
pub const EMBERS_PER_GOOD: u8 = 3;
pub const MIN_CROSSING: u8 = 5;
pub const MIN_WATCH: u8 = 3;

pub const COST_BRIDGE: Goods = Goods::of(1, 0, 0, 1, 0);
pub const COST_POST: Goods = Goods::of(1, 1, 1, 1, 0);
pub const COST_CITADEL: Goods = Goods::of(0, 1, 2, 0, 2);
pub const COST_OMEN: Goods = Goods::of(0, 1, 1, 0, 1);

/// Cartes Présage.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Omen {
    /// Déplace la cendre et prend une carte à un voisin.
    Watcher,
    /// Deux passerelles gratuites.
    Carpenters,
    /// Deux ressources au choix.
    Tide,
    /// Chaque rival donne jusqu'à deux cartes d'une ressource nommée.
    Tribute,
    /// Un point de renom, gardé secret.
    Legend,
}

impl Omen {
    pub const DECK: [(Omen, usize); 5] =
        [(Omen::Watcher, 12), (Omen::Carpenters, 3), (Omen::Tide, 3), (Omen::Tribute, 2), (Omen::Legend, 5)];
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Phase {
    /// Mise en place : poser un comptoir…
    SetupPost,
    /// …puis une passerelle qui en part.
    SetupBridge(NodeId),
    Roll,
    /// Éruption : des joueurs doivent encore se défausser.
    Discard,
    /// Le joueur actif place la cendre ; `rolled` dit s'il a déjà lancé les dés.
    Ash { rolled: bool },
    Main,
    Over(usize),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Answer {
    Pending,
    Yes,
    No,
    /// Contre-proposition : (ce que le rival donne, ce qu'il demande).
    Counter(Goods, Goods),
}

#[derive(Clone, PartialEq, Debug)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Offer {
    /// Ce que le joueur actif donne, ce qu'il demande.
    pub give: Goods,
    pub want: Goods,
    pub answers: Vec<Answer>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Action {
    Roll,
    Discard(Goods),
    MoveAsh { tile: TileId, victim: Option<usize> },
    Bridge(EdgeId),
    Post(NodeId),
    Citadel(NodeId),
    BuyOmen,
    PlayWatcher,
    PlayCarpenters,
    PlayTide(Res, Res),
    PlayTribute(Res),
    Bank { give: Res, want: Res },
    SpendEmbers(Res),
    Offer { give: Goods, want: Goods },
    Answer(Answer),
    Settle(usize),
    Withdraw,
    EndTurn,
}

#[derive(Clone, Copy, PartialEq, Debug)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Event {
    TurnStarted(usize),
    Rolled(usize, u8, u8),
    Produced { who: usize, tile: TileId, res: Res, n: u8 },
    Embers { who: usize, n: u8 },
    EmbersSpent { who: usize, res: Res },
    Eruption,
    Discarded { who: usize, n: u8 },
    AshMoved { who: usize, tile: TileId },
    AshSettled { tile: TileId },
    /// `res` n'est visible que du voleur et du volé.
    Stolen { by: usize, from: usize, res: Option<Res> },
    BuiltBridge { who: usize, edge: EdgeId },
    BuiltPost { who: usize, node: NodeId },
    BuiltCitadel { who: usize, node: NodeId },
    /// `omen` n'est visible que de l'acheteur.
    BoughtOmen { who: usize, omen: Option<Omen> },
    PlayedOmen { who: usize, omen: Omen },
    Gained { who: usize, res: Res, n: u8 },
    Tribute { by: usize, from: usize, res: Res, n: u8 },
    BankTrade { who: usize, give: Res, n: u8, want: Res },
    Offered { who: usize },
    Traded { a: usize, b: usize, a_gave: Goods, b_gave: Goods },
    Crossing(Option<usize>),
    Watch(usize),
    Won(usize),
}

impl Event {
    /// Version de l'événement que `viewer` a le droit de voir.
    pub fn seen_by(self, viewer: Option<usize>) -> Event {
        match self {
            Event::Stolen { by, from, .. } if viewer != Some(by) && viewer != Some(from) => Event::Stolen { by, from, res: None },
            Event::BoughtOmen { who, .. } if viewer != Some(who) => Event::BoughtOmen { who, omen: None },
            e => e,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Refusal {
    NotYourTurn,
    NotNow,
    BadSpot,
    TooPoor,
    NoPieceLeft,
    BankEmpty,
    DeckEmpty,
    NoSuchOmen,
    OmenTooFresh,
    OneOmenPerTurn,
    BadDiscard,
    PickVictim,
    BadTrade,
    TraderShort,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Refusal::NotYourTurn => "Ce n'est pas à toi de jouer.",
            Refusal::NotNow => "Impossible à ce moment du tour.",
            Refusal::BadSpot => "On ne peut pas construire ici.",
            Refusal::TooPoor => "Il te manque des ressources.",
            Refusal::NoPieceLeft => "Tu n'as plus de pièce de ce type.",
            Refusal::BankEmpty => "La réserve est vide pour cette ressource.",
            Refusal::DeckEmpty => "Il n'y a plus de présages.",
            Refusal::NoSuchOmen => "Tu n'as pas ce présage.",
            Refusal::OmenTooFresh => "Un présage acheté ce tour-ci attend le tour suivant.",
            Refusal::OneOmenPerTurn => "Un seul présage par tour.",
            Refusal::BadDiscard => "La défausse ne correspond pas au nombre demandé.",
            Refusal::PickVictim => "Choisis à qui prendre une carte.",
            Refusal::BadTrade => "Cet échange n'est pas valable.",
            Refusal::TraderShort => "L'un des deux n'a plus de quoi honorer l'échange.",
        })
    }
}

#[derive(Clone, Debug, Default)]
pub struct Player {
    pub hand: Goods,
    /// Présages en main, avec le numéro du tour d'achat.
    pub omens: Vec<(Omen, u32)>,
    pub embers: u8,
    pub watchers: u8,
    /// Cartes à défausser pendant une éruption.
    pub owes: u8,
}

/// Agrégat racine : l'état complet d'une partie, secrets compris.
#[derive(Clone, Debug)]
pub struct Game {
    pub table: Table,
    pub players: Vec<Player>,
    pub bank: Goods,
    pub(crate) deck: Vec<Omen>,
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
    setup_step: usize,
    first: usize,
    rng: Rng,
}

type Outcome = Result<Vec<Event>, Refusal>;

impl Game {
    pub fn new(players: usize, seed: u64) -> Self {
        assert!((2..=4).contains(&players));
        let mut rng = Rng::new(seed);
        let table = Table::deal(&mut rng);
        let mut deck: Vec<Omen> = Omen::DECK.iter().flat_map(|&(o, n)| std::iter::repeat_n(o, n)).collect();
        rng.shuffle(&mut deck);
        let first = rng.below(players);
        Game {
            table,
            players: vec![Player::default(); players],
            bank: Goods([BANK; 5]),
            deck,
            active: first,
            phase: Phase::SetupPost,
            turn: 0,
            dice: None,
            rolls: [0; 11],
            offer: None,
            offers_made: 0,
            free_bridges: 0,
            omen_played: false,
            crossing: None,
            watch: None,
            setup_step: 0,
            first,
            rng,
        }
    }

    pub fn deck_left(&self) -> usize {
        self.deck.len()
    }

    pub fn stock(&self, who: usize) -> (u8, u8, u8) {
        stock(&self.table, who)
    }

    /// Renom visible de tous (sans les légendes secrètes).
    pub fn public_renown(&self, who: usize) -> u8 {
        let built: u8 = self.table.buildings.iter().flatten().filter(|b| b.0 == who).map(|b| if b.1 == Building::Post { 1 } else { 2 }).sum();
        built + 2 * (self.crossing == Some(who)) as u8 + 2 * (self.watch == Some(who)) as u8
    }

    pub fn renown(&self, who: usize) -> u8 {
        self.public_renown(who) + self.players[who].omens.iter().filter(|o| o.0 == Omen::Legend).count() as u8
    }

    pub fn is_over(&self) -> bool {
        matches!(self.phase, Phase::Over(_))
    }

    /// Joue un coup. En cas de refus, l'état est inchangé.
    pub fn play(&mut self, who: usize, action: Action) -> Outcome {
        if who >= self.players.len() {
            return Err(Refusal::NotYourTurn);
        }
        let mut ev = vec![];
        match action {
            Action::Discard(g) => self.discard(who, g, &mut ev)?,
            Action::Answer(a) => self.answer(who, a)?,
            _ if who != self.active => return Err(Refusal::NotYourTurn),
            Action::Roll => self.roll(&mut ev)?,
            Action::MoveAsh { tile, victim } => self.move_ash(tile, victim, &mut ev)?,
            Action::Bridge(e) => self.bridge(e, &mut ev)?,
            Action::Post(n) => self.post(n, &mut ev)?,
            Action::Citadel(n) => self.citadel(n, &mut ev)?,
            Action::EndTurn => self.end_turn(&mut ev)?,
            Action::PlayWatcher => self.play_watcher(&mut ev)?,
            _ if self.phase != Phase::Main => return Err(Refusal::NotNow),
            Action::BuyOmen => self.buy_omen(&mut ev)?,
            Action::PlayCarpenters => {
                if stock(&self.table, who).0 == 0 || self.table.bridge_spots(who).is_empty() {
                    return Err(Refusal::NoPieceLeft);
                }
                self.use_omen(Omen::Carpenters, &mut ev)?;
                self.free_bridges = 2.min(stock(&self.table, who).0);
            }
            Action::PlayTide(a, b) => {
                let mut g = Goods::one(a);
                g.add(&Goods::one(b));
                if !self.bank.covers(&g) {
                    return Err(Refusal::BankEmpty);
                }
                self.use_omen(Omen::Tide, &mut ev)?;
                self.bank.sub(&g);
                self.players[who].hand.add(&g);
                for r in Res::ALL {
                    if g.get(r) > 0 {
                        ev.push(Event::Gained { who, res: r, n: g.get(r) });
                    }
                }
            }
            Action::PlayTribute(res) => {
                self.use_omen(Omen::Tribute, &mut ev)?;
                for from in (0..self.players.len()).filter(|&p| p != who) {
                    let n = self.players[from].hand.get(res).min(2);
                    if n > 0 {
                        self.players[from].hand.sub(&Goods::many(res, n));
                        self.players[who].hand.add(&Goods::many(res, n));
                        ev.push(Event::Tribute { by: who, from, res, n });
                    }
                }
            }
            Action::Bank { give, want } => {
                let n = self.table.rate(who, give);
                if give == want {
                    return Err(Refusal::BadTrade);
                }
                if self.players[who].hand.get(give) < n {
                    return Err(Refusal::TooPoor);
                }
                self.take_from_bank(who, want)?;
                self.pay(who, &Goods::many(give, n));
                ev.push(Event::BankTrade { who, give, n, want });
            }
            Action::SpendEmbers(res) => {
                if self.players[who].embers < EMBERS_PER_GOOD {
                    return Err(Refusal::TooPoor);
                }
                self.take_from_bank(who, res)?;
                self.players[who].embers -= EMBERS_PER_GOOD;
                ev.push(Event::EmbersSpent { who, res });
            }
            Action::Offer { give, want } => {
                // Ni cadeau, ni extorsion, ni ressource des deux côtés à la fois.
                if !fair_shape(&give, &want) {
                    return Err(Refusal::BadTrade);
                }
                if !self.players[who].hand.covers(&give) {
                    return Err(Refusal::TooPoor);
                }
                let answers = (0..self.players.len()).map(|p| if p == who { Answer::No } else { Answer::Pending }).collect();
                self.offer = Some(Offer { give, want, answers });
                self.offers_made += 1;
                ev.push(Event::Offered { who });
            }
            Action::Settle(with) => self.settle(with, &mut ev)?,
            Action::Withdraw => {
                self.offer.take().ok_or(Refusal::NotNow)?;
            }
        }
        // On ne gagne que pendant son propre tour.
        if !self.is_over() && self.turn > 0 && self.renown(self.active) >= TARGET {
            self.phase = Phase::Over(self.active);
            self.offer = None;
            ev.push(Event::Won(self.active));
        }
        Ok(ev)
    }

    fn pay(&mut self, who: usize, cost: &Goods) {
        self.players[who].hand.sub(cost);
        self.bank.add(cost);
    }

    fn take_from_bank(&mut self, who: usize, res: Res) -> Result<(), Refusal> {
        if self.bank.get(res) == 0 {
            return Err(Refusal::BankEmpty);
        }
        self.bank.sub(&Goods::one(res));
        self.players[who].hand.add(&Goods::one(res));
        Ok(())
    }

    fn afford(&self, cost: &Goods) -> Result<(), Refusal> {
        if self.players[self.active].hand.covers(cost) { Ok(()) } else { Err(Refusal::TooPoor) }
    }

    fn roll(&mut self, ev: &mut Vec<Event>) -> Result<(), Refusal> {
        if self.phase != Phase::Roll {
            return Err(Refusal::NotNow);
        }
        let (a, b) = (1 + self.rng.below(6) as u8, 1 + self.rng.below(6) as u8);
        self.dice = Some((a, b));
        self.rolls[(a + b - 2) as usize] += 1;
        ev.push(Event::Rolled(self.active, a, b));
        if a + b == 7 {
            self.erupt(ev);
        } else {
            self.produce(a + b, ev);
            self.phase = Phase::Main;
        }
        Ok(())
    }

    fn erupt(&mut self, ev: &mut Vec<Event>) {
        ev.push(Event::Eruption);
        // Vivre au pied du volcan rapporte une braise à chaque éruption.
        for who in self.table.owners_around(VOLCANO) {
            self.give_ember(who, ev);
        }
        let mut anyone = false;
        for p in &mut self.players {
            let n = p.hand.total();
            p.owes = if n > STOREHOUSE { (n / 2) as u8 } else { 0 };
            anyone |= p.owes > 0;
        }
        self.phase = if anyone { Phase::Discard } else { Phase::Ash { rolled: true } };
    }

    fn give_ember(&mut self, who: usize, ev: &mut Vec<Event>) {
        if self.players[who].embers < MAX_EMBERS {
            self.players[who].embers += 1;
            ev.push(Event::Embers { who, n: 1 });
        }
    }

    fn produce(&mut self, number: u8, ev: &mut Vec<Event>) {
        let t = self.table.topology().clone();
        let count = self.players.len();
        let mut got = vec![false; count];
        for tile in 1..self.table.tiles.len() {
            if self.table.tiles[tile].number != number {
                continue;
            }
            if self.table.ash == Some(tile) {
                // La cendre retombe : rien cette fois, mais le sol devient fertile.
                self.table.ash = None;
                self.table.fertile[tile] = true;
                ev.push(Event::AshSettled { tile });
                continue;
            }
            let Some(res) = self.table.tiles[tile].res else { continue };
            let bonus = std::mem::take(&mut self.table.fertile[tile]) as u8;
            let mut spent = false;
            for k in 0..count {
                let who = (self.active + k) % count;
                let due: u8 = t.tile_nodes[tile]
                    .iter()
                    .filter_map(|&n| self.table.buildings[n])
                    .filter(|b| b.0 == who)
                    .map(|b| if b.1 == Building::Post { 1 } else { 2 })
                    .sum();
                if due == 0 {
                    continue;
                }
                spent = true;
                let n = (due + bonus).min(self.bank.get(res));
                if n > 0 {
                    self.bank.sub(&Goods::many(res, n));
                    self.players[who].hand.add(&Goods::many(res, n));
                    got[who] = true;
                    ev.push(Event::Produced { who, tile, res, n });
                }
            }
            // La fertilité attend qu'un clan vive sur l'îlot.
            self.table.fertile[tile] = bonus == 1 && !spent;
        }
        for (who, got) in got.into_iter().enumerate() {
            if !got {
                self.give_ember(who, ev);
            }
        }
    }

    fn discard(&mut self, who: usize, g: Goods, ev: &mut Vec<Event>) -> Result<(), Refusal> {
        if self.phase != Phase::Discard || self.players[who].owes == 0 {
            return Err(Refusal::NotNow);
        }
        if g.total() != self.players[who].owes as u32 || !self.players[who].hand.covers(&g) {
            return Err(Refusal::BadDiscard);
        }
        self.pay(who, &g);
        self.players[who].owes = 0;
        ev.push(Event::Discarded { who, n: g.total() as u8 });
        if self.players.iter().all(|p| p.owes == 0) {
            self.phase = Phase::Ash { rolled: true };
        }
        Ok(())
    }

    /// Rivaux à qui l'on peut prendre une carte en couvrant cette tuile.
    pub fn victims(&self, tile: TileId) -> Vec<usize> {
        self.table.owners_around(tile).into_iter().filter(|&p| p != self.active && !self.players[p].hand.is_empty()).collect()
    }

    fn move_ash(&mut self, tile: TileId, victim: Option<usize>, ev: &mut Vec<Event>) -> Result<(), Refusal> {
        let Phase::Ash { rolled } = self.phase else { return Err(Refusal::NotNow) };
        if tile >= self.table.tiles.len() || tile == VOLCANO || self.table.ash == Some(tile) {
            return Err(Refusal::BadSpot);
        }
        let around = self.victims(tile);
        let from = match (around.as_slice(), victim) {
            ([], _) => None,
            ([only], None) => Some(*only),
            (v, Some(p)) if v.contains(&p) => Some(p),
            _ => return Err(Refusal::PickVictim),
        };
        self.table.ash = Some(tile);
        ev.push(Event::AshMoved { who: self.active, tile });
        if let Some(from) = from {
            let mut k = self.rng.below(self.players[from].hand.total() as usize) as i32;
            for r in Res::ALL {
                k -= self.players[from].hand.get(r) as i32;
                if k < 0 {
                    self.players[from].hand.sub(&Goods::one(r));
                    self.players[self.active].hand.add(&Goods::one(r));
                    ev.push(Event::Stolen { by: self.active, from, res: Some(r) });
                    break;
                }
            }
        }
        self.phase = if rolled { Phase::Main } else { Phase::Roll };
        Ok(())
    }

    fn bridge(&mut self, e: EdgeId, ev: &mut Vec<Event>) -> Result<(), Refusal> {
        let who = self.active;
        match self.phase {
            Phase::SetupBridge(from) => {
                if e >= self.table.bridges.len() || self.table.bridges[e].is_some() || !self.table.topology().edges[e].touches(from) {
                    return Err(Refusal::BadSpot);
                }
                self.table.bridges[e] = Some(who);
                ev.push(Event::BuiltBridge { who, edge: e });
                self.next_setup(ev);
                return Ok(());
            }
            Phase::Main => {}
            _ => return Err(Refusal::NotNow),
        }
        if self.stock(who).0 == 0 {
            return Err(Refusal::NoPieceLeft);
        }
        if self.free_bridges == 0 {
            self.afford(&COST_BRIDGE)?;
        }
        if !self.table.can_bridge(who, e) {
            return Err(Refusal::BadSpot);
        }
        if self.free_bridges > 0 {
            self.free_bridges -= 1;
        } else {
            self.pay(who, &COST_BRIDGE);
        }
        self.table.bridges[e] = Some(who);
        if self.stock(who).0 == 0 || self.table.bridge_spots(who).is_empty() {
            self.free_bridges = 0;
        }
        self.drop_stale_offer();
        ev.push(Event::BuiltBridge { who, edge: e });
        self.review_crossing(ev);
        Ok(())
    }

    fn post(&mut self, n: NodeId, ev: &mut Vec<Event>) -> Result<(), Refusal> {
        let who = self.active;
        match self.phase {
            Phase::SetupPost => {
                if !self.table.is_open(n) {
                    return Err(Refusal::BadSpot);
                }
                self.table.buildings[n] = Some((who, Building::Post));
                ev.push(Event::BuiltPost { who, node: n });
                // Le second comptoir livre une première récolte.
                if self.setup_step >= self.players.len() {
                    let t = self.table.topology().clone();
                    for &tile in &t.nodes[n].tiles {
                        if let Some(res) = self.table.tiles[tile].res {
                            self.take_from_bank(who, res)?;
                            ev.push(Event::Produced { who, tile, res, n: 1 });
                        }
                    }
                }
                self.phase = Phase::SetupBridge(n);
                return Ok(());
            }
            Phase::Main => {}
            _ => return Err(Refusal::NotNow),
        }
        if self.stock(who).1 == 0 {
            return Err(Refusal::NoPieceLeft);
        }
        self.afford(&COST_POST)?;
        if !self.table.can_post(who, n) {
            return Err(Refusal::BadSpot);
        }
        self.pay(who, &COST_POST);
        self.table.buildings[n] = Some((who, Building::Post));
        self.drop_stale_offer();
        ev.push(Event::BuiltPost { who, node: n });
        // Un comptoir peut couper la traversée d'un rival.
        self.review_crossing(ev);
        Ok(())
    }

    fn citadel(&mut self, n: NodeId, ev: &mut Vec<Event>) -> Result<(), Refusal> {
        let who = self.active;
        if self.phase != Phase::Main {
            return Err(Refusal::NotNow);
        }
        if self.stock(who).2 == 0 {
            return Err(Refusal::NoPieceLeft);
        }
        self.afford(&COST_CITADEL)?;
        if !self.table.can_citadel(who, n) {
            return Err(Refusal::BadSpot);
        }
        self.pay(who, &COST_CITADEL);
        self.table.buildings[n] = Some((who, Building::Citadel));
        self.drop_stale_offer();
        ev.push(Event::BuiltCitadel { who, node: n });
        Ok(())
    }

    fn next_setup(&mut self, ev: &mut Vec<Event>) {
        let n = self.players.len();
        self.setup_step += 1;
        if self.setup_step == 2 * n {
            self.active = self.first;
            self.begin_turn(ev);
            return;
        }
        // Aller puis retour : le dernier servi rejoue aussitôt.
        let k = if self.setup_step < n { self.setup_step } else { 2 * n - 1 - self.setup_step };
        self.active = (self.first + k) % n;
        self.phase = Phase::SetupPost;
    }

    fn begin_turn(&mut self, ev: &mut Vec<Event>) {
        self.turn += 1;
        self.phase = Phase::Roll;
        self.offer = None;
        self.offers_made = 0;
        self.free_bridges = 0;
        self.omen_played = false;
        ev.push(Event::TurnStarted(self.active));
    }

    fn end_turn(&mut self, ev: &mut Vec<Event>) -> Result<(), Refusal> {
        if self.phase != Phase::Main {
            return Err(Refusal::NotNow);
        }
        self.active = (self.active + 1) % self.players.len();
        self.begin_turn(ev);
        Ok(())
    }

    fn buy_omen(&mut self, ev: &mut Vec<Event>) -> Result<(), Refusal> {
        self.afford(&COST_OMEN)?;
        let omen = self.deck.pop().ok_or(Refusal::DeckEmpty)?;
        self.pay(self.active, &COST_OMEN);
        self.players[self.active].omens.push((omen, self.turn));
        self.drop_stale_offer();
        ev.push(Event::BoughtOmen { who: self.active, omen: Some(omen) });
        Ok(())
    }

    fn use_omen(&mut self, omen: Omen, ev: &mut Vec<Event>) -> Result<(), Refusal> {
        let mine = &mut self.players[self.active].omens;
        if !mine.iter().any(|o| o.0 == omen) {
            return Err(Refusal::NoSuchOmen);
        }
        if self.omen_played {
            return Err(Refusal::OneOmenPerTurn);
        }
        let k = mine.iter().position(|o| o.0 == omen && o.1 < self.turn).ok_or(Refusal::OmenTooFresh)?;
        mine.remove(k);
        self.omen_played = true;
        ev.push(Event::PlayedOmen { who: self.active, omen });
        Ok(())
    }

    /// Seul présage jouable avant le lancer.
    fn play_watcher(&mut self, ev: &mut Vec<Event>) -> Result<(), Refusal> {
        let rolled = match self.phase {
            Phase::Roll => false,
            Phase::Main => true,
            _ => return Err(Refusal::NotNow),
        };
        self.use_omen(Omen::Watcher, ev)?;
        let who = self.active;
        self.players[who].watchers += 1;
        let mine = self.players[who].watchers;
        let best = self.watch.map_or(MIN_WATCH - 1, |h| self.players[h].watchers);
        if mine > best && self.watch != Some(who) {
            self.watch = Some(who);
            ev.push(Event::Watch(who));
        }
        self.offer = None;
        self.phase = Phase::Ash { rolled };
        Ok(())
    }

    fn answer(&mut self, who: usize, a: Answer) -> Result<(), Refusal> {
        if who == self.active || self.phase != Phase::Main {
            return Err(Refusal::NotNow);
        }
        let hand = self.players[who].hand;
        let offer = self.offer.as_mut().ok_or(Refusal::NotNow)?;
        match &a {
            Answer::Yes if !hand.covers(&offer.want) => return Err(Refusal::TooPoor),
            Answer::Counter(give, want) => {
                if !fair_shape(give, want) {
                    return Err(Refusal::BadTrade);
                }
                if !hand.covers(give) {
                    return Err(Refusal::TooPoor);
                }
            }
            Answer::Pending => return Err(Refusal::NotNow),
            _ => {}
        }
        offer.answers[who] = a;
        Ok(())
    }

    fn settle(&mut self, with: usize, ev: &mut Vec<Event>) -> Result<(), Refusal> {
        let a = self.active;
        let offer = self.offer.as_ref().ok_or(Refusal::NotNow)?;
        if with == a || with >= self.players.len() {
            return Err(Refusal::BadTrade);
        }
        let (a_gave, b_gave) = match offer.answers[with] {
            Answer::Yes => (offer.give, offer.want),
            Answer::Counter(give, want) => (want, give),
            _ => return Err(Refusal::BadTrade),
        };
        if !self.players[a].hand.covers(&a_gave) || !self.players[with].hand.covers(&b_gave) {
            return Err(Refusal::TraderShort);
        }
        self.players[a].hand.sub(&a_gave);
        self.players[a].hand.add(&b_gave);
        self.players[with].hand.sub(&b_gave);
        self.players[with].hand.add(&a_gave);
        self.offer = None;
        ev.push(Event::Traded { a, b: with, a_gave, b_gave });
        Ok(())
    }

    /// Une offre que son auteur ne peut plus payer disparaît.
    fn drop_stale_offer(&mut self) {
        if self.offer.as_ref().is_some_and(|o| !self.players[self.active].hand.covers(&o.give)) {
            self.offer = None;
        }
    }

    fn review_crossing(&mut self, ev: &mut Vec<Event>) {
        let len: Vec<u8> = (0..self.players.len()).map(|p| self.table.longest_crossing(p)).collect();
        let top = *len.iter().max().unwrap();
        let holder = if top < MIN_CROSSING {
            None
        } else if self.crossing.is_some_and(|h| len[h] == top) {
            self.crossing
        } else {
            let mut best = (0..len.len()).filter(|&p| len[p] == top);
            // À égalité entre prétendants, personne ne prend le titre.
            match (best.next(), best.next()) {
                (Some(p), None) => Some(p),
                _ => None,
            }
        };
        if holder != self.crossing {
            self.crossing = holder;
            ev.push(Event::Crossing(holder));
        }
    }
}

fn fair_shape(give: &Goods, want: &Goods) -> bool {
    !give.is_empty() && !want.is_empty() && (0..5).all(|i| give.0[i] == 0 || want.0[i] == 0)
}

/// Pièces restantes : (passerelles, comptoirs, citadelles).
pub fn stock(table: &Table, who: usize) -> (u8, u8, u8) {
    let count = |k: Building| table.buildings.iter().filter(|b| **b == Some((who, k))).count() as u8;
    let bridges = table.bridges.iter().filter(|b| **b == Some(who)).count() as u8;
    (STOCK_BRIDGES - bridges, STOCK_POSTS - count(Building::Post), STOCK_CITADELS - count(Building::Citadel))
}

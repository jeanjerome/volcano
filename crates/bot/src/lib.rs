//! Adversaires gérés par l'ordinateur.
//!
//! Un bot ne reçoit que la `View` de son siège : il n'a aucun moyen de tricher
//! et joue avec exactement les mêmes informations qu'un humain.

use domain::*;
use std::collections::VecDeque;

/// Prochain coup du siège `view.me`, ou `None` s'il n'a rien à décider.
pub fn decide(view: &View) -> Option<Action> {
    let me = view.me?;
    let mind = Mind { v: view, me };
    match view.phase {
        Phase::Over(_) => None,
        Phase::Discard => (view.players[me].owes > 0).then(|| mind.discard()),
        Phase::Main if view.active != me => {
            let offer = view.offer.as_ref()?;
            (offer.answers[me] == Answer::Pending).then(|| mind.answer(offer))
        }
        _ if view.active != me => None,
        Phase::SetupPost => (0..view.table.buildings.len())
            .filter(|&n| view.table.is_open(n))
            .max_by(|&a, &b| mind.site(a).total_cmp(&mind.site(b)))
            .map(Action::Post),
        Phase::SetupBridge(n) => view.table.topology().nodes[n]
            .edges
            .iter()
            .copied()
            .filter(|&e| view.table.bridges[e].is_none())
            .max_by(|&a, &b| mind.beyond(n, a).total_cmp(&mind.beyond(n, b)))
            .map(Action::Bridge),
        Phase::Roll => Some(if mind.wants_watcher() { Action::PlayWatcher } else { Action::Roll }),
        Phase::Ash { .. } => Some(mind.ash()),
        Phase::Main => Some(mind.main()),
    }
}

struct Mind<'a> {
    v: &'a View,
    me: usize,
}

impl Mind<'_> {
    /// Production actuelle par ressource, en chances sur 36.
    fn income(&self) -> [f32; 5] {
        let mut inc = [0.0; 5];
        for (n, b) in self.v.table.buildings.iter().enumerate() {
            let Some((who, kind)) = b else { continue };
            if *who != self.me {
                continue;
            }
            for &t in &self.v.table.topology().nodes[n].tiles {
                let tile = &self.v.table.tiles[t];
                if let Some(r) = tile.res {
                    inc[r as usize] += tile.chances() as f32 * if *kind == Building::Post { 1.0 } else { 2.0 };
                }
            }
        }
        inc
    }

    /// Valeur d'un emplacement de comptoir : rendement, puis diversité.
    fn site(&self, n: NodeId) -> f32 {
        let inc = self.income();
        let mut score = 0.0;
        let mut seen = [false; 5];
        for &t in &self.v.table.topology().nodes[n].tiles {
            let tile = &self.v.table.tiles[t];
            let Some(r) = tile.res else { continue };
            let p = tile.chances() as f32;
            score += p * if inc[r as usize] == 0.0 { 1.45 } else { 1.0 };
            if !std::mem::replace(&mut seen[r as usize], true) {
                score += 0.7;
            }
        }
        for (k, &e) in self.v.table.topology().moorings.iter().enumerate() {
            if self.v.table.topology().edges[e].touches(n) {
                score += match self.v.table.moorings[k] {
                    None => 1.2,
                    Some(r) => 0.4 + inc[r as usize] * 0.25,
                };
            }
        }
        score
    }

    fn beyond(&self, from: NodeId, e: EdgeId) -> f32 {
        let to = self.v.table.topology().edges[e].other(from);
        self.v.table.topology()
            .neighbours(to)
            .filter(|&n| n != from && self.v.table.is_open(n))
            .map(|n| self.site(n))
            .fold(0.0, f32::max)
    }

    /// Première passerelle vers le meilleur site atteignable.
    fn road_to_site(&self) -> Option<(EdgeId, usize)> {
        let (t, table) = (self.v.table.topology(), &self.v.table);
        let mut best: Option<(f32, EdgeId, usize)> = None;
        for start in table.bridge_spots(self.me) {
            let mut seen = vec![false; t.nodes.len()];
            let mut queue = VecDeque::new();
            for n in [t.edges[start].a, t.edges[start].b] {
                let mine = t.nodes[n].edges.iter().any(|&f| table.bridges[f] == Some(self.me)) || matches!(table.buildings[n], Some((p, _)) if p == self.me);
                seen[n] = true;
                if !mine {
                    queue.push_back((n, 1usize));
                }
            }
            while let Some((n, d)) = queue.pop_front() {
                if table.is_open(n) {
                    let s = self.site(n) / (d as f32 + 0.8);
                    if best.is_none_or(|b| s > b.0) {
                        best = Some((s, start, d));
                    }
                }
                if d >= 4 || table.buildings[n].is_some_and(|b| b.0 != self.me) {
                    continue;
                }
                for &e in &t.nodes[n].edges {
                    let m = t.edges[e].other(n);
                    if table.bridges[e].is_none() && !seen[m] {
                        seen[m] = true;
                        queue.push_back((m, d + 1));
                    }
                }
            }
        }
        best.map(|b| (b.1, b.2))
    }

    /// Les constructions visées, de la plus à la moins désirable.
    fn goals(&self) -> Vec<Goods> {
        let (table, stock) = (&self.v.table, self.v.players[self.me].stock);
        let mut g = vec![];
        let site = stock.1 > 0 && !table.post_spots(self.me).is_empty();
        if site {
            g.push(COST_POST);
        }
        if stock.2 > 0 && !table.citadel_spots(self.me).is_empty() {
            g.push(COST_CITADEL);
        }
        if !site && stock.1 > 0 && stock.0 > 0 && self.road_to_site().is_some() {
            let mut both = COST_BRIDGE;
            both.add(&COST_POST);
            g.push(both);
        }
        if self.v.deck > 0 {
            g.push(COST_OMEN);
        }
        // Le but le plus proche d'abord ; le tri est stable.
        g.sort_by_key(|c| self.v.hand.missing(c).total());
        g
    }

    fn goal(&self) -> Goods {
        self.goals().first().copied().unwrap_or(COST_POST)
    }

    fn discard(&self) -> Action {
        let (mut hand, goal) = (self.v.hand, self.goal());
        let mut out = Goods::default();
        for _ in 0..self.v.players[self.me].owes {
            let r = Res::ALL
                .into_iter()
                .filter(|&r| hand.get(r) > 0)
                .max_by_key(|&r| (hand.get(r) as i32 - goal.get(r) as i32) * 10 + hand.get(r) as i32)
                .unwrap();
            hand.sub(&Goods::one(r));
            out.add(&Goods::one(r));
        }
        Action::Discard(out)
    }

    fn threat(&self, p: usize) -> f32 {
        1.0 + self.v.players[p].renown as f32 * 0.25 + self.v.players[p].omens as f32 * 0.1
    }

    fn harm(&self, tile: TileId) -> f32 {
        let table = &self.v.table;
        let p = table.tiles[tile].chances() as f32;
        self.v.table.topology().tile_nodes[tile]
            .iter()
            .filter_map(|&n| table.buildings[n])
            .map(|(who, k)| {
                let w = if k == Building::Post { 1.0 } else { 2.0 };
                if who == self.me { -2.5 * w * p } else { w * p * self.threat(who) }
            })
            .sum::<f32>()
            + if self.v.victims(tile).is_empty() { 0.0 } else { 2.0 }
    }

    fn ash(&self) -> Action {
        let tile = self.v.table.ash_spots().into_iter().max_by(|&a, &b| self.harm(a).total_cmp(&self.harm(b))).unwrap();
        let victim = self
            .v
            .victims(tile)
            .into_iter()
            .max_by(|&a, &b| (self.threat(a) * self.v.players[a].cards as f32).total_cmp(&(self.threat(b) * self.v.players[b].cards as f32)));
        Action::MoveAsh { tile, victim }
    }

    fn holds(&self, o: Omen) -> bool {
        !self.v.omen_played && self.v.omens.iter().any(|&(x, ready)| x == o && ready)
    }

    fn wants_watcher(&self) -> bool {
        if !self.holds(Omen::Watcher) {
            return false;
        }
        let smothered = self.v.table.ash.is_some_and(|t| self.v.table.owners_around(t).contains(&self.me));
        let title = self.v.watch != Some(self.me) && self.v.players[self.me].watchers + 1 >= MIN_WATCH;
        smothered || title || self.v.players.iter().any(|p| p.renown + 3 >= TARGET)
    }

    fn main(&self) -> Action {
        let (v, me, table) = (self.v, self.me, &self.v.table);
        let stock = v.players[me].stock;
        if v.free_bridges > 0 {
            let e = self.road_to_site().map(|r| r.0).or_else(|| table.bridge_spots(me).first().copied());
            return e.map_or(Action::EndTurn, Action::Bridge);
        }
        // Une offre en cours : conclure dès que possible, sinon la retirer.
        if let Some(offer) = &v.offer {
            for (p, a) in offer.answers.iter().enumerate() {
                match a {
                    Answer::Yes => return Action::Settle(p),
                    Answer::Counter(give, want) if v.hand.covers(want) && self.worth(give, want) > 0.6 => return Action::Settle(p),
                    _ => {}
                }
            }
            return Action::Withdraw;
        }
        if stock.2 > 0 && v.hand.covers(&COST_CITADEL) {
            if let Some(n) = table.citadel_spots(me).into_iter().max_by(|&a, &b| self.site(a).total_cmp(&self.site(b))) {
                return Action::Citadel(n);
            }
        }
        if stock.1 > 0 && v.hand.covers(&COST_POST) {
            if let Some(n) = table.post_spots(me).into_iter().max_by(|&a, &b| self.site(a).total_cmp(&self.site(b))) {
                return Action::Post(n);
            }
        }
        let goal = self.goal();
        let missing = v.hand.missing(&goal);
        if self.holds(Omen::Tide) && (1..=2).contains(&missing.total()) {
            let need: Vec<Res> = Res::ALL.into_iter().flat_map(|r| std::iter::repeat_n(r, missing.get(r) as usize)).collect();
            let (a, b) = (need[0], *need.get(1).unwrap_or(&Res::Obsidian));
            let mut g = Goods::one(a);
            g.add(&Goods::one(b));
            if v.bank.covers(&g) {
                return Action::PlayTide(a, b);
            }
        }
        if self.holds(Omen::Tribute) {
            if let Some(r) = Res::ALL.into_iter().max_by_key(|&r| missing.get(r)).filter(|&r| missing.get(r) > 0) {
                if v.players.iter().enumerate().filter(|(p, _)| *p != me).map(|(_, p)| p.cards as u32).sum::<u32>() >= 8 {
                    return Action::PlayTribute(r);
                }
            }
        }
        let road = if table.post_spots(me).is_empty() && stock.1 > 0 { self.road_to_site() } else { None };
        if self.holds(Omen::Carpenters) && stock.0 >= 2 && road.is_some() {
            return Action::PlayCarpenters;
        }
        if stock.0 > 0 && v.hand.covers(&COST_BRIDGE) {
            if let Some((e, _)) = road {
                return Action::Bridge(e);
            }
            // Convoiter la Grande Traversée quand elle est à portée.
            let len = v.players[me].crossing;
            let rival = v.crossing.map_or(MIN_CROSSING - 1, |h| v.players[h].crossing);
            if v.crossing != Some(me) && len + 2 > rival && stock.0 > 1 {
                if let Some(e) = table.bridge_spots(me).into_iter().find(|&e| {
                    let mut t = table.clone();
                    t.bridges[e] = Some(me);
                    t.longest_crossing(me) > len
                }) {
                    return Action::Bridge(e);
                }
            }
        }
        if let Some(r) = Res::ALL.into_iter().filter(|&r| missing.get(r) > 0 && v.bank.get(r) > 0).max_by_key(|&r| missing.get(r)) {
            if v.my_embers() >= EMBERS_PER_GOOD {
                return Action::SpendEmbers(r);
            }
            let spare = |g: Res| v.hand.get(g).saturating_sub(goal.get(g));
            if let Some(give) = Res::ALL.into_iter().filter(|&g| g != r && spare(g) >= table.rate(me, g)).max_by_key(|&g| spare(g)) {
                return Action::Bank { give, want: r };
            }
            // Une seule proposition par tour, pour ne pas harceler la table.
            if v.offers_made == 0 && missing.total() <= 2 && v.my_renown < TARGET - 1 {
                if let Some(give) = Res::ALL.into_iter().filter(|&g| g != r && spare(g) > 0).max_by_key(|&g| spare(g)) {
                    let n = if spare(give) >= 3 { 2 } else { 1 };
                    return Action::Offer { give: Goods::many(give, n), want: Goods::one(r) };
                }
            }
        }
        if v.deck > 0 && v.hand.covers(&COST_OMEN) && (goal == COST_OMEN || v.hand.total() > 6) {
            return Action::BuyOmen;
        }
        if self.holds(Omen::Watcher) {
            return Action::PlayWatcher;
        }
        Action::EndTurn
    }

    /// Intérêt d'un échange : positif si ce que je reçois me sert plus.
    fn worth(&self, get: &Goods, give: &Goods) -> f32 {
        let goal = self.goal();
        let need = self.v.hand.missing(&goal);
        let inc = self.income();
        let mut s = 0.0;
        for r in Res::ALL {
            let i = r as usize;
            let rarity = 1.0 / (1.0 + inc[i] * 0.25);
            let useful = get.0[i].min(need.0[i]) as f32;
            s += useful * 1.6 + (get.0[i] as f32 - useful) * (0.45 + 0.5 * rarity);
            let spare = self.v.hand.0[i].saturating_sub(goal.0[i]);
            let painless = give.0[i].min(spare) as f32;
            s -= painless * (0.5 + 0.5 * rarity) + (give.0[i] as f32 - painless) * 1.7;
        }
        s
    }

    fn answer(&self, offer: &Offer) -> Action {
        let leader = self.v.players[self.v.active].renown;
        if leader + 2 >= TARGET || !self.v.hand.covers(&offer.want) {
            return Action::Answer(Answer::No);
        }
        let caution = 0.1 + leader as f32 * 0.05;
        if self.worth(&offer.give, &offer.want) > caution {
            return Action::Answer(Answer::Yes);
        }
        // Un poil trop court : demander une carte de plus.
        let mut more = offer.give;
        if let Some(r) = Res::ALL.into_iter().find(|&r| offer.give.get(r) == 1) {
            more.add(&Goods::one(r));
            if self.worth(&more, &offer.want) > caution {
                return Action::Answer(Answer::Counter(offer.want, more));
            }
        }
        Action::Answer(Answer::No)
    }
}

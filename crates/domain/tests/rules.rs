use domain::*;

fn started(seed: u64) -> Game {
    let mut g = Game::new(3, seed);
    while g.turn == 0 {
        let who = g.active;
        match g.phase {
            Phase::SetupPost => {
                let n = (0..g.table.buildings.len()).find(|&n| g.table.is_open(n) && g.table.topology().nodes[n].tiles.len() == 3).unwrap();
                g.play(who, Action::Post(n)).unwrap();
            }
            Phase::SetupBridge(n) => {
                let e = g.table.topology().nodes[n].edges.iter().copied().find(|&e| g.table.bridges[e].is_none()).unwrap();
                g.play(who, Action::Bridge(e)).unwrap();
            }
            _ => unreachable!(),
        }
    }
    g
}

fn give(g: &mut Game, who: usize, goods: Goods) {
    g.bank.sub(&goods);
    g.players[who].hand.add(&goods);
}

fn main_phase(seed: u64) -> Game {
    let mut g = started(seed);
    g.phase = Phase::Main;
    g
}

#[test]
fn archipelagos_are_playable_and_varied() {
    let (mut shapes, mut layouts) = (std::collections::HashSet::new(), std::collections::HashSet::new());
    let mut off_centre = 0;
    for seed in 0..300 {
        let table = Table::deal(&mut Rng::new(seed));
        let t = table.topology();
        assert_eq!(t.hexes.len(), ISLETS + 1);
        // Euler : sommets - arêtes + faces = 1 pour une île d'un seul tenant, sans lagune.
        assert_eq!(t.nodes.len() as i32 - t.edges.len() as i32 + t.hexes.len() as i32, 1);
        // Trois bras identiques : un tiers de tour ne change pas l'archipel.
        assert!(t.hexes.iter().all(|h| t.hexes.contains(&h.third_turn()) && h.distance() <= REACH));
        let near = |h: &Hex| h.neighbours().iter().filter(|n| t.hexes.contains(n)).count();
        assert!(t.hexes.iter().filter(|h| near(h) < 2).count() <= 3, "trop d'îlots pendants");
        // Le volcan touche au moins quatre îlots ; les îlots ont tous une ressource.
        let volcano = t.hexes[VOLCANO];
        assert!(near(&volcano) >= 4);
        assert!(table.tiles.iter().enumerate().all(|(i, tile)| tile.res.is_none() == (i == VOLCANO)));
        off_centre += (volcano != Hex::new(0, 0)) as u32;
        assert!(t.nodes.iter().filter(|n| n.tiles.len() == 3).count() >= 15);
        assert_eq!(t.moorings.len(), MOORINGS);
        let mut ends: Vec<_> = t.moorings.iter().flat_map(|&e| [t.edges[e].a, t.edges[e].b]).collect();
        ends.sort();
        ends.dedup();
        assert_eq!(ends.len(), 2 * MOORINGS, "deux mouillages se touchent");
        assert!(t.moorings.iter().all(|&e| t.edges[e].tiles.len() == 1));
        let mut land: Vec<(i32, i32)> = t.hexes.iter().map(|h| (h.q, h.r)).collect();
        land.sort();
        shapes.insert(land.clone());
        layouts.insert((volcano.q, volcano.r, land));
    }
    assert!(shapes.len() > 100, "seulement {} formes sur 300 donnes", shapes.len());
    assert!(layouts.len() > 250, "seulement {} dispositions sur 300 donnes", layouts.len());
    assert!(off_centre > 50, "le volcan quitte trop rarement le centre : {off_centre} fois sur 300");
}

#[test]
fn same_seed_same_archipelago() {
    let (a, b) = (Table::deal(&mut Rng::new(9)), Table::deal(&mut Rng::new(9)));
    assert_eq!(a.topology().hexes, b.topology().hexes);
    assert_ne!(a.topology().hexes, Table::deal(&mut Rng::new(10)).topology().hexes);
}

#[test]
fn numbers_are_well_spread() {
    for seed in 0..200 {
        let b = Table::deal(&mut Rng::new(seed));
        for e in &b.topology().edges {
            if let [x, y] = e.tiles[..] {
                let (p, q) = (b.tiles[x].number, b.tiles[y].number);
                assert!(p != q && !(matches!(p, 6 | 8) && matches!(q, 6 | 8)));
            }
        }
    }
}

#[test]
fn setup_goes_there_and_back_with_a_first_harvest() {
    let g = started(3);
    assert_eq!(g.table.buildings.iter().flatten().count(), 6);
    assert_eq!(g.table.bridges.iter().flatten().count(), 6);
    assert!(g.players.iter().all(|p| (2..=3).contains(&p.hand.total())));
    assert_eq!(g.phase, Phase::Roll);
}

#[test]
fn a_refused_move_changes_nothing() {
    let mut g = main_phase(5);
    let before = format!("{g:?}");
    let me = g.active;
    g.play(me, Action::Citadel(0)).unwrap_err();
    g.play(me, Action::PlayWatcher).unwrap_err();
    g.play(me, Action::Settle(1)).unwrap_err();
    g.play((me + 1) % 3, Action::EndTurn).unwrap_err();
    g.play(me, Action::Roll).unwrap_err();
    assert_eq!(before, format!("{g:?}"));
}

#[test]
fn posts_need_distance_and_a_bridge() {
    let mut g = main_phase(5);
    let me = g.active;
    give(&mut g, me, Goods([5; 5]));
    let home = g.table.buildings.iter().position(|b| matches!(b, Some((p, _)) if *p == me)).unwrap();
    let next = g.table.topology().neighbours(home).next().unwrap();
    assert_eq!(g.play(me, Action::Post(next)), Err(Refusal::BadSpot));
    let e = g.table.bridge_spots(me)[0];
    let owned = g.players[me].hand;
    g.play(me, Action::Bridge(e)).unwrap();
    assert_eq!(owned.missing(&g.players[me].hand).total(), 0);
    assert_eq!(owned.total() - g.players[me].hand.total(), COST_BRIDGE.total());
}

#[test]
fn ash_smothers_then_enriches() {
    let mut g = main_phase(5);
    let me = g.active;
    let tile = (1..22).find(|&t| g.table.owners_around(t).contains(&me)).unwrap();
    g.phase = Phase::Ash { rolled: true };
    g.play(me, Action::MoveAsh { tile, victim: g.victims(tile).first().copied() }).unwrap();
    let (number, res) = (g.table.tiles[tile].number, g.table.tiles[tile].res.unwrap());
    let harvest = |g: &mut Game| loop {
        // Cherche un lancer donnant ce numéro en rejouant depuis des graines différentes.
        g.phase = Phase::Roll;
        let mut trial = g.clone();
        let ev = trial.play(me, Action::Roll).unwrap();
        if trial.dice.map(|(a, b)| a + b) == Some(number) {
            *g = trial;
            return ev;
        }
        *g = { let mut t = trial; t.table = g.table.clone(); t.players = g.players.clone(); t.bank = g.bank; t };
    };
    let ev = harvest(&mut g);
    assert!(ev.contains(&Event::AshSettled { tile }));
    assert!(g.table.fertile[tile] && g.table.ash.is_none());
    let ev = harvest(&mut g);
    assert!(ev.iter().any(|e| matches!(e, Event::Produced { who, tile: t, res: r, n } if *who == me && *t == tile && *r == res && *n >= 2)));
    assert!(!g.table.fertile[tile]);
}

#[test]
fn trades_need_both_sides() {
    let mut g = main_phase(8);
    let (a, b) = (g.active, (g.active + 1) % 3);
    for p in 0..3 {
        let h = g.players[p].hand;
        g.bank.add(&h);
        g.players[p].hand = Goods::default();
    }
    give(&mut g, a, Goods::many(Res::Bamboo, 2));
    give(&mut g, b, Goods::many(Res::Pearl, 1));
    let (two, one) = (Goods::many(Res::Bamboo, 2), Goods::one(Res::Pearl));
    assert_eq!(g.play(a, Action::Offer { give: two, want: Goods::default() }), Err(Refusal::BadTrade));
    g.play(a, Action::Offer { give: Goods::one(Res::Bamboo), want: one }).unwrap();
    assert_eq!(g.play(a, Action::Settle(b)), Err(Refusal::BadTrade));
    g.play(b, Action::Answer(Answer::Counter(one, two))).unwrap();
    g.play(a, Action::Settle(b)).unwrap();
    assert_eq!((g.players[a].hand, g.players[b].hand), (one, two));
}

#[test]
fn omens_wait_a_turn_and_one_per_turn() {
    let mut g = main_phase(9);
    let me = g.active;
    g.players[me].omens = vec![(Omen::Tide, g.turn)];
    assert_eq!(g.play(me, Action::PlayTide(Res::Taro, Res::Taro)), Err(Refusal::OmenTooFresh));
    g.players[me].omens = vec![(Omen::Tide, 0), (Omen::Tide, 0)];
    g.play(me, Action::PlayTide(Res::Taro, Res::Pearl)).unwrap();
    assert_eq!(g.play(me, Action::PlayTide(Res::Taro, Res::Taro)), Err(Refusal::OneOmenPerTurn));
}

#[test]
fn longest_crossing_counts_loops_and_breaks_on_rivals() {
    let mut t = Table::deal(&mut Rng::new(1));
    let topo = t.topology().clone();
    let ring = topo.tile_nodes[VOLCANO];
    for i in 0..6 {
        t.bridges[topo.edge_between(ring[i], ring[(i + 1) % 6]).unwrap()] = Some(0);
    }
    assert_eq!(t.longest_crossing(0), 6);
    t.buildings[ring[0]] = Some((1, Building::Post));
    assert_eq!(t.longest_crossing(0), 6, "une boucle peut partir du point coupé");
    t.buildings[ring[3]] = Some((1, Building::Post));
    assert_eq!(t.longest_crossing(0), 3);
}

#[test]
fn eruption_burns_big_storehouses_and_feeds_the_foothills() {
    let mut g = started(11);
    let rich = (g.active + 1) % 3;
    for p in 0..3 {
        let h = g.players[p].hand;
        g.bank.add(&h);
        g.players[p].hand = Goods::default();
    }
    give(&mut g, rich, Goods([2, 2, 2, 2, 1]));
    loop {
        let mut t = g.clone();
        t.play(t.active, Action::Roll).unwrap();
        if t.phase == Phase::Discard {
            g = t;
            break;
        }
        let keep = g.clone();
        g = t;
        (g.table, g.players, g.bank, g.phase) = (keep.table, keep.players, keep.bank, keep.phase);
    }
    assert_eq!(g.players[rich].owes, 4);
    assert_eq!(g.play(rich, Action::Discard(Goods([1; 5]))), Err(Refusal::BadDiscard));
    g.play(rich, Action::Discard(Goods([1, 1, 1, 1, 0]))).unwrap();
    assert_eq!(g.phase, Phase::Ash { rolled: true });
}

#[test]
fn every_roll_is_counted_under_its_sum() {
    let mut g = started(5);
    let mut expected = [0u16; 11];
    for _ in 0..40 {
        g.phase = Phase::Roll;
        g.play(g.active, Action::Roll).unwrap();
        let (a, b) = g.dice.unwrap();
        expected[(a + b - 2) as usize] += 1;
    }
    assert_eq!(g.rolls, expected);
    assert_eq!(g.view(Some(1)).rolls, expected);
}

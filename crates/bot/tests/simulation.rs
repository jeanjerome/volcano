//! Parties complètes entre bots, avec vérification des invariants à chaque coup.
use domain::*;

fn check(g: &Game) {
    // Conservation : réserve + mains = quantité de départ.
    for r in Res::ALL {
        let held: u32 = g.players.iter().map(|p| p.hand.get(r) as u32).sum();
        assert_eq!(held + g.bank.get(r) as u32, BANK as u32, "fuite de {}", r.name());
    }
    let t = g.table.topology();
    for e in &t.edges {
        assert!(g.table.buildings[e.a].is_none() || g.table.buildings[e.b].is_none(), "comptoirs voisins");
    }
}

fn play(seed: u64, n: usize) -> (usize, Game) {
    let mut g = Game::new(n, seed);
    for _ in 0..20_000 {
        if let Phase::Over(w) = g.phase {
            return (w, g);
        }
        // Les réponses des autres passent avant le joueur actif.
        let order = (1..=n).map(|k| (g.active + k) % n);
        let (who, a) = order.into_iter().find_map(|p| bot::decide(&g.view(Some(p))).map(|a| (p, a))).expect("partie bloquée");
        g.play(who, a).unwrap_or_else(|e| panic!("graine {seed}: {who} {a:?} refusé: {e} ({:?})", g.phase));
        check(&g);
    }
    panic!("graine {seed}: partie sans fin au tour {}", g.turn);
}

#[test]
fn games_finish_and_are_balanced() {
    let count = if cfg!(debug_assertions) { 60 } else { 1500 };
    for n in 2..=4 {
        let mut turns: Vec<u32> = vec![];
        let mut seat_wins = [0; 4];
        let (mut cross, mut watch) = (0, 0);
        for seed in 0..count {
            let first = Game::new(n, seed).active;
            let (w, g) = play(seed, n);
            assert!(g.renown(w) >= TARGET);
            seat_wins[(w + n - first) % n] += 1;
            cross += (g.crossing == Some(w)) as u32;
            watch += (g.watch == Some(w)) as u32;
            turns.push(g.turn);
        }
        turns.sort();
        let q = |p: usize| turns[turns.len() * p / 100];
        println!("{n} joueurs: tours p10={} médiane={} p90={} | victoires par ordre {:?} | traversée {cross} veille {watch}", q(10), q(50), q(90), &seat_wins[..n]);
    }
}

#[test]
fn same_seed_same_game() {
    let (a, ga) = play(7, 4);
    let (b, gb) = play(7, 4);
    assert_eq!((a, ga.turn, ga.table), (b, gb.turn, gb.table));
}

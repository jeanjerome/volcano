use application::*;
use domain::*;

fn hub() -> Hub {
    let mut r = Rng::new(42);
    Hub::new(Box::new(move || r.next_u64()), vec![])
}

fn welcome(out: &Outbox, c: Conn) -> (String, String, usize) {
    out.iter()
        .rev()
        .find_map(|(to, m)| match m {
            ServerMsg::Welcome { code, token, seat } if *to == c => Some((code.clone(), token.clone(), *seat)),
            _ => None,
        })
        .unwrap()
}

fn view(out: &Outbox, c: Conn) -> Option<View> {
    out.iter().rev().find_map(|(to, m)| match m {
        ServerMsg::State { view, .. } if *to == c => Some((**view).clone()),
        _ => None,
    })
}

fn refused(out: &Outbox) -> bool {
    out.iter().any(|(_, m)| matches!(m, ServerMsg::Refused(_)))
}

/// Ana (connexion 1), Bo (connexion 2) et un bot. Rend le code, les jetons et l'état initial.
fn table(h: &mut Hub) -> (String, [String; 2], Outbox) {
    let (code, ana, _) = welcome(&h.handle(1, ClientMsg::Create { name: "Ana".into() }, 0.0), 1);
    let (_, bo, seat) = welcome(&h.handle(2, ClientMsg::Join { code: code.to_lowercase(), name: "Bo".into() }, 0.0), 2);
    assert_eq!(seat, 1);
    h.handle(1, ClientMsg::AddBot, 0.0);
    assert!(refused(&h.handle(2, ClientMsg::Start, 0.0)), "seul l'hôte lance la partie");
    let out = h.handle(1, ClientMsg::Start, 0.0);
    (code, [ana, bo], out)
}

#[test]
fn full_game_keeps_every_secret() {
    let mut h = hub();
    let (_, _, mut out) = table(&mut h);
    let mut last: [Option<View>; 2] = [None, None];
    let (mut now, mut thefts, mut purchases) = (0.0, 0, 0);
    for _ in 0..60_000 {
        for (to, m) in &out {
            let ServerMsg::State { view, events } = m else { continue };
            let me = *to as usize - 1;
            assert_eq!(view.me, Some(me));
            let json = serde_json::to_value(view.as_ref()).unwrap();
            for p in json["players"].as_array().unwrap() {
                let mut keys: Vec<&str> = p.as_object().unwrap().keys().map(|k| k.as_str()).collect();
                keys.sort();
                assert_eq!(keys, ["cards", "crossing", "embers", "omens", "owes", "renown", "stock", "watchers"]);
            }
            for e in events {
                match *e {
                    Event::Stolen { by, from, res } => {
                        thefts += 1;
                        assert_eq!(res.is_some(), by == me || from == me);
                    }
                    Event::BoughtOmen { who, omen } => {
                        purchases += 1;
                        assert_eq!(omen.is_some(), who == me);
                    }
                    _ => {}
                }
            }
        }
        for c in [1u64, 2] {
            if let Some(v) = view(&out, c) {
                last[c as usize - 1] = Some(v);
            }
        }
        if last.iter().flatten().any(|v| matches!(v.phase, Phase::Over(_))) {
            assert!(thefts > 0 && purchases > 0);
            return;
        }
        now += 0.5;
        out = h.tick(now);
        if out.is_empty() {
            for c in [1u64, 2] {
                if let Some(a) = last[c as usize - 1].as_ref().and_then(bot::decide) {
                    out = h.handle(c, ClientMsg::Play(a), now);
                    assert!(!refused(&out), "{a:?}: {out:?}");
                    break;
                }
            }
        }
    }
    panic!("partie inachevée");
}

#[test]
fn cheating_is_refused() {
    let mut h = hub();
    let (_, _, out) = table(&mut h);
    let v = view(&out, 1).unwrap();
    // Jouer hors de son tour, relancer, se servir dans la réserve : tout est refusé.
    let (on, off) = if v.active == 0 { (1, 2) } else { (2, 1) };
    let out = h.handle(off, ClientMsg::Play(Action::Roll), 0.0);
    assert!(matches!(out[..], [(_, ServerMsg::Refused(Why::Rule(Refusal::NotYourTurn)))]), "{out:?}");
    for a in [
        Action::Roll,
        Action::EndTurn,
        Action::BuyOmen,
        Action::PlayTide(Res::Coral, Res::Coral),
        Action::SpendEmbers(Res::Pearl),
        Action::Bank { give: Res::Taro, want: Res::Coral },
        Action::Post(9999),
        Action::Bridge(9999),
        Action::MoveAsh { tile: 9999, victim: Some(99) },
        Action::Settle(99),
    ] {
        assert!(refused(&h.handle(on, ClientMsg::Play(a), 0.0)), "{a:?}");
    }
    // Un inconnu ne peut ni jouer, ni entrer en cours de partie, ni voler un siège.
    assert!(refused(&h.handle(9, ClientMsg::Play(Action::Roll), 0.0)));
}

#[test]
fn a_player_can_come_back() {
    let mut h = hub();
    let (code, [_, bo], out) = table(&mut h);
    let before = view(&out, 2).unwrap();
    h.disconnect(2, 1.0);
    let o = h.handle(7, ClientMsg::Resume { code: code.clone(), token: "faux".into() }, 2.0);
    assert!(matches!(o[0].1, ServerMsg::Gone(_)));
    let o = h.handle(8, ClientMsg::Join { code: code.clone(), name: "Bo".into() }, 2.0);
    assert!(refused(&o));
    let o = h.handle(5, ClientMsg::Resume { code, token: bo }, 3.0);
    assert_eq!(view(&o, 5).unwrap(), before);
}

#[test]
fn the_computer_stands_in_for_an_absent_player() {
    let mut h = hub();
    let (_, _, out) = table(&mut h);
    h.disconnect(2, 0.0);
    let mut last = view(&out, 1).unwrap();
    let mut now = 0.0;
    while last.turn < 4 {
        now += 0.5;
        assert!(now < 600.0, "la table reste bloquée");
        let mut o = h.tick(now);
        if let Some(a) = o.is_empty().then(|| bot::decide(&last)).flatten() {
            o = h.handle(1, ClientMsg::Play(a), now);
        }
        if let Some(v) = view(&o, 1) {
            last = v;
        }
    }
    assert!(now > 40.0);
}

#[test]
fn the_archipelago_travels_with_the_view() {
    let mut h = hub();
    let (_, _, out) = table(&mut h);
    let v = view(&out, 1).unwrap();
    let json = serde_json::to_string(&v).unwrap();
    let back: View = serde_json::from_str(&json).unwrap();
    assert_eq!(back, v);
    assert_eq!(back.table.topology().edges.len(), v.table.topology().edges.len());
    assert_eq!(back.table.topology().moorings, v.table.topology().moorings);
    // Une liste d'hexagones incomplète est refusée.
    let mut bad: serde_json::Value = serde_json::from_str(&json).unwrap();
    bad["table"]["topology"].as_array_mut().unwrap().pop();
    assert!(serde_json::from_value::<View>(bad).is_err());
}

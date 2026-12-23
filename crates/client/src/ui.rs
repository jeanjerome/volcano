//! Interface HTML : panneaux, fenêtres et textes. Chaque zone n'est réécrite que si elle change.
use crate::{app::*, icons, models::Face};
use domain::*;

pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;")
}

pub fn omen_name(o: Omen) -> &'static str {
    ["Guetteur", "Charpentiers", "Grande Marée", "Tribut", "Légende"][Face::Omen(o).index() - 5]
}
pub fn omen_text(o: Omen) -> &'static str {
    [
        "Déplace la nuée de cendre et prend une carte au hasard à un voisin.",
        "Pose deux passerelles sans rien payer.",
        "La mer apporte deux ressources au choix.",
        "Nomme une ressource : chaque rival en donne jusqu'à deux.",
        "Vaut un point de renom, gardé secret jusqu'à la victoire.",
    ][Face::Omen(o).index() - 5]
}

/// Un lot de ressources, dans l'ordre des piles de la main.
fn goods(g: &Goods) -> String {
    HAND.iter().filter(|&&r| g.get(r) > 0).map(|&r| format!("<span class='lot'>{}{}</span>", g.get(r), icons::res(r as usize))).collect()
}
/// Coût d'une construction, dans l'ordre des piles de la main.
fn cost(g: &Goods) -> String {
    HAND.iter().flat_map(|&r| std::iter::repeat_n(icons::res(r as usize), g.get(r) as usize)).collect()
}

fn set(a: &mut App, id: &'static str, html: String) {
    if a.cache.get(id) != Some(&html) {
        if let Some(e) = web_sys::window().unwrap().document().unwrap().get_element_by_id(id) {
            e.set_inner_html(&html);
            if id == "log" {
                e.set_scroll_top(e.scroll_height());
            }
        }
        a.cache.insert(id, html);
    }
}

pub fn refresh(a: &mut App) {
    let body = web_sys::window().unwrap().document().unwrap().body().unwrap();
    let _ = body.set_attribute("data-screen", ["home", "lobby", "game"][a.screen as usize]);
    let _ = body.set_attribute("data-panel", if a.panel { "open" } else { "folded" });
    let _ = body.set_attribute("data-journal", if a.journal { "on" } else { "off" });
    let _ = body.style().set_property("--droite", &format!("{:.1}px", a.right));
    let page = match a.screen {
        Screen::Home => home(a),
        Screen::Lobby => lobby(a),
        Screen::Game => String::new(),
    };
    set(a, "page", page);
    let notice = a.notice.as_ref().map_or(String::new(), |n| format!("<p>{}</p>", esc(&n.0)));
    set(a, "notice", notice);
    if a.screen != Screen::Game {
        for id in ["clans", "banner", "bar", "badges", "dialog", "offer", "caption", "log", "aid", "tabs", "tally", "unfold"] {
            set(a, id, String::new());
        }
        return;
    }
    let v = a.view.clone().unwrap();
    let html = clans(a, &v);
    set(a, "clans", html);
    let html = banner(a, &v);
    set(a, "banner", html);
    let html = bar(a, &v);
    set(a, "bar", html);
    let html = badges(a, &v);
    set(a, "badges", html);
    let html = offer(a, &v);
    set(a, "offer", html);
    let html = dialog(a, &v);
    set(a, "dialog", html);
    let html = a.show.as_ref().map_or(String::new(), |s| format!("<p>{}</p>", s.caption));
    set(a, "caption", html);
    let html = tabs(a);
    set(a, "tabs", html);
    let html = if a.panel { String::new() } else { format!("<button data-do='panel' aria-label='Déplier le panneau' title='Déplier le panneau'>{}{}</button>", icons::svg(icons::UNFOLD), dot(a)) };
    set(a, "unfold", html);
    let html = if a.tally { tally(&v) } else { String::new() };
    set(a, "tally", html);
    let html = if a.journal { a.log.iter().map(|l| format!("<li>{l}</li>")).collect() } else { String::new() };
    set(a, "log", html);
    let mute = if a.sound.on() { "Couper le son" } else { "Remettre le son" };
    set(
        a,
        "aid",
        format!("<button data-do='rules'>Règles</button><button data-do='view'>Recentrer</button><button data-do='mute'>{mute}</button><button data-do='leave'>Quitter</button>"),
    );
}

/// Pastille : un message attend dans le journal caché.
fn dot(a: &App) -> &'static str {
    if a.unread { "<i class='dot' role='img' aria-label='Nouveau message'></i>" } else { "" }
}

fn tabs(a: &App) -> String {
    let tab = |cmd: &str, icon: &str, label: &str, on: bool, extra: &str| format!("<button data-do='{cmd}' aria-pressed='{on}'>{}<span>{label}</span>{extra}</button>", icons::svg(icon));
    format!(
        "{}{}<button data-do='panel' class='fold' aria-label='Replier le panneau' title='Replier le panneau'>{}</button>",
        tab("journal", icons::LOG, "Journal", a.journal, dot(a)),
        tab("tally", icons::ROLLS, "Tirages", a.tally, ""),
        icons::svg(icons::FOLD)
    )
}

/// Répartition des lancers : un bloc de lave par lancer, empilé sous sa somme, devant le
/// volcan que dessine la répartition attendue de deux dés.
fn tally(v: &View) -> String {
    const STEP: f32 = 22.0;
    const BASE: f32 = 112.0;
    const ROOM: f32 = 94.0;
    let n: u16 = v.rolls.iter().sum();
    let head = format!("<header><b>Tirages</b><small>{n} lancer{}</small></header>", if n > 1 { "s" } else { "" });
    if n == 0 {
        return format!("{head}<p class='soft'>Les dés n'ont pas encore roulé.</p>");
    }
    let mean = |sum: usize| n as f32 * (6 - sum.abs_diff(7)) as f32 / 36.0;
    let top = v.rolls.iter().copied().max().unwrap_or(0) as f32;
    let unit = (ROOM / top.max(mean(7))).min(12.0);
    let x = |sum: f32| (sum - 1.5) * STEP;
    let peak = BASE - mean(7) * unit;
    // L'attendu tombe à zéro pour 1 et 13 : deux pentes droites, coupées aux bords du cadre.
    let slope = format!("M{} {BASE}L{} {peak:.1}L{} {BASE}", x(1.0), x(7.0), x(13.0));
    let last = v.dice.map(|(a, b)| (a + b) as usize);
    let (mut bars, mut labels) = (String::new(), String::new());
    for (i, &k) in v.rolls.iter().enumerate() {
        let sum = i + 2;
        let c = x(sum as f32);
        // Sous 4 px, les blocs se fondent en une seule colonne.
        let (count, tall) = if unit >= 4.0 { (k, unit) } else { (k.min(1), unit * k as f32) };
        for b in 0..count {
            let fresh = last == Some(sum) && b + 1 == count;
            bars += &format!("<rect class='{}' x='{:.1}' y='{:.1}' width='16' height='{:.1}' rx='1.5'/>", if fresh { "fresh" } else { "" }, c - 8.0, BASE - (b + 1) as f32 * tall, (tall - 1.5).max(1.0));
        }
        if k > 0 {
            labels += &format!("<text class='n' x='{c}' y='{:.1}'>{k}</text>", BASE - k as f32 * unit - 4.0);
        }
        let hint = format!("Somme {sum} : {k} fois, {} attendu", format!("{:.1}", mean(sum)).replace('.', ","));
        labels += &format!("<text class='{}' x='{c}' y='{}'>{sum}</text><rect class='hit' x='{:.1}' y='0' width='{STEP}' height='130'><title>{hint}</title></rect>", if sum == 7 { "seven" } else { "" }, BASE + 15.0, c - STEP / 2.0);
    }
    let read: Vec<String> = v.rolls.iter().enumerate().map(|(i, k)| format!("{} : {k}", i + 2)).collect();
    format!(
        "{head}<svg viewBox='0 0 242 130' role='img' aria-label='Nombre de sorties par somme. {}'><path class='mount' d='{slope}'/>{bars}<path class='ridge' d='{slope}'/>{labels}</svg><p class='soft'>En pointillé, la répartition attendue</p>",
        read.join(", ")
    )
}

fn home(a: &App) -> String {
    let name = esc(&recall("nom"));
    let hash = web_sys::window().unwrap().location().hash().unwrap_or_default().trim_start_matches('#').chars().filter(|c| c.is_ascii_alphabetic()).take(4).collect::<String>().to_uppercase();
    let net = if a.has_server {
        let join = format!(
            "<div class='row'><input id='code' maxlength='4' placeholder='Code' value='{hash}' data-enter='join' autocomplete='off' aria-label='Code de la partie'><button data-do='join' class='{}'>Rejoindre</button></div>",
            if hash.is_empty() { "" } else { "main" }
        );
        let create = "<button data-do='create' class='main wide'>Ouvrir une table</button>";
        format!("<h2>Sur le réseau local</h2>{}", if hash.is_empty() { format!("{create}{join}") } else { format!("{join}{create}").replace("main wide", "wide") })
    } else {
        String::new()
    };
    format!(
        "<div class='sheet'><h1>Volcano</h1><p class='lead'>Un archipel, un volcan, et des rivaux qui veulent les mêmes îlots que toi.</p>\
         <label for='nom'>Ton prénom</label><input id='nom' maxlength='16' value='{name}' autocomplete='off' data-enter='{}'>{net}\
         <h2>Contre l'ordinateur</h2><div class='row three'><button data-do='solo:1'>1 rival</button><button data-do='solo:2'>2 rivaux</button><button data-do='solo:3'>3 rivaux</button></div></div>",
        if a.has_server { if hash.is_empty() { "create" } else { "join" } } else { "solo:2" }
    )
}

fn lobby(a: &App) -> String {
    let Some(l) = &a.lobby else { return "<div class='sheet'><h1>Volcano</h1><p>Connexion…</p></div>".into() };
    let host = a.seat == l.host;
    let mut seats = String::new();
    for i in 0..4 {
        match l.seats.get(i) {
            Some(s) => {
                let tag = if i == a.seat { "toi" } else if s.bot { "ordinateur" } else if !s.online { "déconnecté" } else if i == l.host { "hôte" } else { "" };
                let kick = if host && i != a.seat { format!("<button class='x' data-do='kick:{i}' aria-label='Retirer {}'>×</button>", esc(&s.name)) } else { String::new() };
                seats += &format!("<li class='c{i}'><b>{}</b><small>{tag}</small>{kick}</li>", esc(&s.name));
            }
            None => {
                let add = if host && i == l.seats.len() { "<button data-do='bot'>Ajouter l'ordinateur</button>" } else { "" };
                seats += &format!("<li class='free'><span>Place libre</span>{add}</li>");
            }
        }
    }
    let url = l.urls.first().map_or(String::new(), |u| {
        format!("<p class='url'>Sur les autres ordinateurs, ouvrir<br><b>{}</b> <button data-do='copy'>Copier le lien</button></p>", esc(u))
    });
    let go = if !host {
        "<p class='wait'>L'hôte lancera la partie quand tout le monde sera là.</p>".to_string()
    } else if l.seats.len() < 2 {
        "<button class='main wide' disabled>Il manque au moins un joueur</button>".to_string()
    } else {
        "<button class='main wide' data-do='start'>Lancer la partie</button>".to_string()
    };
    format!("<div class='sheet'><h1>Volcano</h1><p class='code'>Code de la table<b>{}</b></p>{url}<ul class='seats'>{seats}</ul>{go}<button class='link' data-do='quit'>Quitter la table</button></div>", esc(&l.code))
}

fn clans(a: &App, v: &View) -> String {
    let mut s = String::new();
    for (i, p) in v.players.iter().enumerate() {
        let me = i == a.seat;
        let seat = a.lobby.as_ref().and_then(|l| l.seats.get(i));
        let state = match seat {
            Some(s) if s.bot => "ordinateur",
            Some(s) if !s.online => "déconnecté",
            _ if me => "toi",
            _ => "",
        };
        let titles = format!(
            "{}{}",
            if v.crossing == Some(i) { "<em>Grande Traversée</em>" } else { "" },
            if v.watch == Some(i) { "<em>Veille du volcan</em>" } else { "" }
        );
        let renown = if me { v.my_renown } else { p.renown };
        let pips: String = (0..TARGET).map(|k| if k < renown { "<i class='on'></i>" } else { "<i></i>" }).collect();
        s += &format!(
            "<li id='clan{i}' class='c{i}{}'><header><b>{}</b><small>{state}</small><strong title='Points de renom'>{renown}</strong></header><div class='pips'>{pips}</div>\
             <dl><div title='Cartes ressource'>{}<span>{}</span></div><div title='Présages en main'>{}<span>{}</span></div><div title='Braises'>{}<span>{}</span></div>\
             <div title='Plus longue suite de passerelles'>{}<span>{}</span></div></dl>{}</li>",
            if v.active == i && !matches!(v.phase, Phase::Over(_)) { " active" } else { "" },
            a.name_of(i),
            icons::svg(icons::CARDS),
            p.cards,
            icons::svg(icons::OMEN),
            p.omens,
            icons::svg(icons::EMBER),
            p.embers,
            icons::svg(icons::BRIDGE),
            p.crossing,
            if titles.is_empty() { titles } else { format!("<footer>{titles}</footer>") },
        );
    }
    s
}

fn banner(a: &App, v: &View) -> String {
    if a.offline() {
        return "<p class='alert'>Connexion perdue. Nouvelle tentative…</p>".into();
    }
    let who = format!("<b class='c{}'>{}</b>", v.active, a.name_of(v.active));
    let mine = v.my_turn();
    let owing: Vec<String> = v.players.iter().enumerate().filter(|(_, p)| p.owes > 0).map(|(i, _)| a.name_of(i)).collect();
    let text = match (mine, v.phase) {
        (_, Phase::Over(w)) => format!("<b class='c{w}'>{}</b> remporte la partie", a.name_of(w)),
        (true, Phase::SetupPost) => "Pose un comptoir sur un carrefour lumineux".into(),
        (true, Phase::SetupBridge(_)) => "Relie-le par une passerelle".into(),
        (true, Phase::Roll) => "À toi : lance les dés".into(),
        (true, Phase::Ash { .. }) => "Choisis l'îlot à couvrir de cendre".into(),
        (true, Phase::Main) if v.free_bridges > 0 => format!("Passerelles offertes : encore {}", v.free_bridges),
        (true, Phase::Main) => match a.tool {
            Some(Tool::Bridge) => "Choisis un chemin pour la passerelle".into(),
            Some(Tool::Post) => "Choisis un carrefour pour le comptoir".into(),
            Some(Tool::Citadel) => "Choisis le comptoir à transformer".into(),
            _ => "À toi : construis, échange, ou termine ton tour".into(),
        },
        (_, Phase::Discard) => format!("Éruption ! {} : entrepôt à alléger", owing.join(", ")),
        (_, Phase::SetupPost | Phase::SetupBridge(_)) => format!("{who} s'installe"),
        (_, Phase::Roll) => format!("{who} va lancer les dés"),
        (_, Phase::Ash { .. }) => format!("{who} déplace la cendre"),
        (_, Phase::Main) => format!("Au tour de {who}"),
    };
    let dice = match v.dice {
        Some((x, y)) if a.throw.is_none() || a.now > a.busy_until => format!("<span class='sum' title='Dernier lancer'>{}</span>", x + y),
        _ => String::new(),
    };
    format!("<p class='{}'>{dice}{text}</p>", if mine { "mine" } else { "" })
}

fn bar(a: &App, v: &View) -> String {
    let (mine, main) = (v.my_turn(), v.my_turn() && v.phase == Phase::Main && v.free_bridges == 0);
    let st = v.players[a.seat].stock;
    let btn = |cmd: &str, icon: &str, label: &str, c: &Goods, left: u8, on: bool, active: bool| {
        let ok = on && left > 0 && v.hand.covers(c);
        format!(
            "<button data-do='{cmd}' class='build{}' {}>{}<span>{label}</span><small>{}</small><b>{left}</b></button>",
            if active && ok { " active" } else { "" },
            if ok { "" } else { "disabled" },
            icons::svg(icon),
            cost(c)
        )
    };
    let end = if mine && v.phase == Phase::Roll {
        format!("<button data-do='roll' class='main go'>{}<span>Lancer les dés</span></button>", icons::svg(icons::DICE))
    } else {
        format!("<button data-do='end' class='go {}' {}>{}<span>Finir mon tour</span></button>", if main { "main" } else { "" }, if main { "" } else { "disabled" }, icons::svg(icons::NEXT))
    };
    format!(
        "{}{}{}{}<button data-do='trade' class='build' {}>{}<span>Échanger</span><small class='txt'>joueurs, réserve, braises</small></button>{end}",
        btn("tool:0", icons::BRIDGE, "Passerelle", &COST_BRIDGE, st.0, main, a.tool == Some(Tool::Bridge)),
        btn("tool:1", icons::POST, "Comptoir", &COST_POST, st.1, main, a.tool == Some(Tool::Post)),
        btn("tool:2", icons::CITADEL, "Citadelle", &COST_CITADEL, st.2, main, a.tool == Some(Tool::Citadel)),
        btn("omen", icons::OMEN, "Présage", &COST_OMEN, v.deck, main, false),
        if main && v.offer.is_none() { "" } else { "disabled" },
        icons::svg(icons::TRADE),
    )
}

/// Compteurs posés au coin des piles de cartes.
fn badges(a: &App, v: &View) -> String {
    let (w, h) = a.r.size;
    let mut s = String::new();
    for i in 0..5 {
        let p = a.slot_px(Slot::Good(i));
        let n = a.shown(i);
        s += &format!("<b class='{}' style='left:{:.0}px;top:{:.0}px'>{n}</b>", if n == 0 { "nil" } else { "" }, p.0 + w / 2. + 38., h / 2. - p.1 - 78.);
    }
    let _ = v;
    s
}

fn offer(a: &App, v: &View) -> String {
    let Some(o) = &v.offer else { return String::new() };
    let mine = v.my_turn();
    let mut s = format!("<div class='offer'><p><b class='c{}'>{}</b> donne {} contre {}</p>", v.active, if mine { "Tu".into() } else { a.name_of(v.active) }, goods(&o.give), goods(&o.want));
    if mine {
        s = s.replace("</b> donne", "</b> donnes");
        s += "<ul>";
        for (i, ans) in o.answers.iter().enumerate().filter(|(i, _)| *i != a.seat) {
            let what = match ans {
                Answer::Pending => "<span>réfléchit…</span>".to_string(),
                Answer::No => "<span>refuse</span>".into(),
                Answer::Yes => format!("<span>accepte</span><button class='main' data-do='settle:{i}'>Conclure</button>"),
                Answer::Counter(give, want) => {
                    format!("<span>propose {} contre {}</span><button data-do='settle:{i}' {}>Conclure</button>", goods(give), goods(want), if v.hand.covers(want) { "" } else { "disabled" })
                }
            };
            s += &format!("<li><b class='c{i}'>{}</b>{what}</li>", a.name_of(i));
        }
        s += "</ul><button data-do='withdraw'>Retirer l'offre</button>";
    } else {
        s += &match &o.answers[a.seat] {
            Answer::Pending => format!(
                "<div class='row'><button class='main' data-do='yes' {}>Accepter</button><button data-do='counter'>Contre-proposer</button><button data-do='no'>Refuser</button></div>",
                if v.hand.covers(&o.want) { "" } else { "disabled" }
            ),
            Answer::Yes => "<p class='soft'>Tu as accepté. La décision lui revient.</p>".into(),
            Answer::No => "<p class='soft'>Tu as refusé.</p>".into(),
            Answer::Counter(g, w) => format!("<p class='soft'>Tu proposes {} contre {}.</p>", goods(g), goods(w)),
        };
    }
    s + "</div>"
}

fn stepper(verb: &str, i: usize, n: u8, max: u8, extra: &str) -> String {
    format!(
        "<div class='step{}'>{}<span>{}</span><button data-do='{verb}:{i}:0' {} aria-label='Retirer'>−</button><b>{n}</b><button data-do='{verb}:{i}:1' {} aria-label='Ajouter'>+</button>{extra}</div>",
        if n > 0 { " on" } else { "" },
        icons::res(i),
        Res::ALL[i].name(),
        if n > 0 { "" } else { "disabled" },
        if n < max { "" } else { "disabled" },
    )
}

fn window(title: &str, body: String, close: bool) -> String {
    format!("<div class='veil'><div class='win' role='dialog' aria-label='{title}'><h2>{title}</h2>{body}{}</div></div>", if close { "<button class='x' data-do='close' aria-label='Fermer'>×</button>" } else { "" })
}

fn dialog(a: &App, v: &View) -> String {
    if let (Phase::Over(w), Dialog::None) = (v.phase, &a.dialog) {
        return if a.now < a.busy_until { String::new() } else { ending(a, v, w) };
    }
    match &a.dialog {
        Dialog::None => String::new(),
        Dialog::Board => "<button class='float' data-do='results'>Revoir les résultats</button>".into(),
        Dialog::Rules => window("Comment on joue", rules(), true),
        Dialog::Leave => window(
            "Quitter la partie ?",
            "<p>L'ordinateur jouera à ta place et tu ne pourras pas revenir.</p><div class='row'><button data-do='close'>Rester</button><button class='main' data-do='quit'>Quitter</button></div>".into(),
            false,
        ),
        Dialog::Discard(g) => {
            let owes = v.players[a.seat].owes as u32;
            let steps: String = HAND.iter().map(|&r| r as usize).map(|i| stepper("drop", i, g.0[i], if g.total() < owes { v.hand.0[i] } else { g.0[i] }, &format!("<small>sur {}</small>", v.hand.0[i]))).collect();
            window(
                "Éruption !",
                format!("<p>Ton entrepôt déborde : jette {owes} cartes dans le cratère.</p>{steps}<button class='main wide' data-do='burn' {}>Jeter {} / {owes}</button>", if g.total() == owes { "" } else { "disabled" }, g.total()),
                false,
            )
        }
        Dialog::Victim(_, who) => {
            let b: String = who.iter().map(|p| format!("<button class='c{p} pickc' data-do='victim:{p}'><b>{}</b><small>{} cartes</small></button>", a.name_of(*p), v.players[*p].cards)).collect();
            window("À qui prendre une carte ?", format!("<div class='row'>{b}</div>"), true)
        }
        Dialog::Omen(o, ready, picks) => {
            let max = match o {
                Omen::Tide => 2,
                Omen::Tribute => 1,
                _ => 0,
            };
            let mut s = format!("<p>{}</p>", omen_text(*o));
            let when = v.my_turn() && !v.omen_played && (v.phase == Phase::Main && v.free_bridges == 0 || v.phase == Phase::Roll && *o == Omen::Watcher);
            if *o != Omen::Legend {
                if max > 0 && *ready && when {
                    s += "<div class='picks'>";
                    for r in HAND {
                        let n = picks.iter().filter(|p| **p == r).count();
                        s += &format!("<button data-do='pick:{}' class='{}'>{}<span>{}</span>{}</button>", r as usize, if n > 0 { "active" } else { "" }, icons::res(r as usize), r.name(), if n > 1 { "<b>×2</b>" } else { "" });
                    }
                    s += "</div>";
                }
                if !*ready {
                    s += "<p class='soft'>Acheté ce tour-ci : il sera jouable au prochain.</p>";
                } else if v.my_turn() && v.omen_played {
                    s += "<p class='soft'>Tu as déjà joué un présage ce tour-ci.</p>";
                } else if !when {
                    s += "<p class='soft'>À jouer pendant ton tour.</p>";
                }
                s += &format!("<button class='main wide' data-do='invoke' {}>Jouer ce présage</button>", if *ready && when && picks.len() == max { "" } else { "disabled" });
            }
            window(omen_name(*o), s, true)
        }
        Dialog::Trade { give, want, counter } => {
            let left: String = HAND.iter().map(|&r| r as usize).map(|i| stepper("give", i, give.0[i], v.hand.0[i], &format!("<small>sur {}</small>", v.hand.0[i]))).collect();
            let right: String = HAND.iter().map(|&r| r as usize).map(|i| stepper("want", i, want.0[i], 9, "")).collect();
            let ok = !give.is_empty() && !want.is_empty();
            let mut s = format!("<div class='cols'><section><h3>Je donne</h3>{left}</section><section><h3>Je reçois</h3>{right}</section></div>");
            if *counter {
                s += &format!("<button class='main wide' data-do='propose' {}>Envoyer la contre-proposition</button>", if ok { "" } else { "disabled" });
                return window("Contre-proposition", s, true);
            }
            let kinds: Vec<Res> = Res::ALL.into_iter().filter(|&r| give.get(r) > 0).collect();
            let bank = match kinds.as_slice() {
                [r] if want.total() == 1 && give.get(*r) == v.table.rate(a.seat, *r) => {
                    let w = Res::ALL.into_iter().find(|&r| want.get(r) > 0).unwrap();
                    v.bank.get(w) > 0
                }
                _ => false,
            };
            s += &format!(
                "<div class='row'><button class='{}' data-do='propose' {}>Proposer aux joueurs</button><button class='{}' data-do='bank' {}>Échanger avec la réserve</button></div>",
                if bank { "" } else { "main" },
                if ok { "" } else { "disabled" },
                if bank { "main" } else { "" },
                if bank { "" } else { "disabled" }
            );
            let rates: String = HAND.iter().map(|&r| format!("<span>{}{} pour 1</span>", icons::res(r as usize), v.table.rate(a.seat, r))).collect();
            s += &format!("<p class='rates'>Réserve : {rates}</p>");
            let e = v.my_embers();
            let picks: String = HAND.iter().map(|&r| r as usize).map(|i| format!("<button data-do='ember:{i}' {} aria-label='Obtenir : {}'>{}</button>", if e >= EMBERS_PER_GOOD && v.bank.0[i] > 0 { "" } else { "disabled" }, Res::ALL[i].name(), icons::res(i))).collect();
            s += &format!("<div class='embers'><p>{}<span>Tu as <b>{e}</b> braise{}.<br>{EMBERS_PER_GOOD} braises valent une ressource.</span></p>{picks}</div>", icons::svg(icons::EMBER), if e > 1 { "s" } else { "" });
            window("Échanger", s, true)
        }
    }
}

fn ending(a: &App, v: &View, winner: usize) -> String {
    let mut order: Vec<usize> = (0..v.players.len()).collect();
    order.sort_by_key(|&p| (p != winner, std::cmp::Reverse(v.players[p].renown)));
    let rows: String = order
        .iter()
        .map(|&p| {
            let built = v.table.buildings.iter().flatten().filter(|b| b.0 == p);
            let (posts, cits) = built.fold((0, 0), |s, b| if b.1 == Building::Post { (s.0 + 1, s.1) } else { (s.0, s.1 + 1) });
            let titles = 2 * ((v.crossing == Some(p)) as u8 + (v.watch == Some(p)) as u8);
            let legends = v.players[p].renown - posts - 2 * cits - titles;
            format!("<tr><td><b class='c{p}'>{}</b></td><td>{posts}</td><td>{cits}</td><td>{titles}</td><td>{legends}</td><td><strong>{}</strong></td></tr>", a.name_of(p), v.players[p].renown)
        })
        .collect();
    let again = if a.lobby.as_ref().is_some_and(|l| l.host == a.seat) { "<button class='main' data-do='again'>Rejouer</button>" } else { "<p class='soft'>L'hôte peut relancer une partie.</p>" };
    window(
        &if winner == a.seat { "Victoire !".to_string() } else { format!("{} l'emporte", a.name_of(winner)) },
        format!("<table><thead><tr><th></th><th>Comptoirs</th><th>Citadelles</th><th>Titres</th><th>Légendes</th><th>Renom</th></tr></thead><tbody>{rows}</tbody></table><div class='row'>{again}<button data-do='board'>Voir le plateau</button><button data-do='quit'>Quitter</button></div>"),
        false,
    )
}

fn rules() -> String {
    let line = |name: &str, c: &Goods, gain: &str| format!("<tr><td><b>{name}</b></td><td class='cost'>{}</td><td>{gain}</td></tr>", cost(c));
    let omens: String = Omen::DECK.iter().map(|&(o, n)| format!("<li><b>{}</b> ({n}) : {}</li>", omen_name(o), omen_text(o))).collect();
    format!(
        "<div class='rules'><p><b>Le premier à {TARGET} points de renom gagne</b>, pendant son propre tour.</p>\
         <h3>Un tour</h3><ol><li>Lance les dés. Chaque îlot qui porte la somme donne sa ressource aux comptoirs voisins (1 carte) et aux citadelles (2 cartes).</li><li>Construis et échange autant que tu veux, dans l'ordre de ton choix.</li><li>Passe la main.</li></ol>\
         <h3>Construire</h3><table>{}{}{}{}</table><p>Deux comptoirs ne sont jamais voisins, et chacun doit toucher une de tes passerelles.</p>\
         <h3>Le volcan</h3><p>Sur un 7, il entre en éruption. Qui a plus de {STOREHOUSE} cartes en jette la moitié. Le joueur actif pose la nuée de cendre sur un îlot et prend une carte à un voisin.</p>\
         <p>L'îlot couvert ne produit plus. Quand son numéro sort, la cendre retombe et le sol devient <b>fertile</b> : la récolte suivante y donne une carte de plus à chacun.</p>\
         <h3>Les braises</h3><p>Un lancer ne te rapporte rien ? Tu gagnes une braise ({MAX_EMBERS} au plus). Un comptoir au pied du volcan en donne une à chaque éruption. {EMBERS_PER_GOOD} braises valent une ressource au choix.</p>\
         <h3>Échanger</h3><p>Avec les joueurs, tout se négocie. La réserve prend 4 cartes identiques pour 1. Un comptoir sur un mouillage obtient mieux : 3 pour 1, ou 2 pour 1 sur la ressource du panneau.</p>\
         <h3>Les titres</h3><p><b>Grande Traversée</b> : la plus longue suite d'au moins {MIN_CROSSING} passerelles, 2 points. <b>Veille du volcan</b> : le plus de Guetteurs joués, au moins {MIN_WATCH}, 2 points.</p>\
         <h3>Les présages</h3><p>Un seul par tour, jamais celui qu'on vient d'acheter.</p><ul>{omens}</ul></div>",
        line("Passerelle", &COST_BRIDGE, "prolonge ton réseau"),
        line("Comptoir", &COST_POST, "1 point"),
        line("Citadelle", &COST_CITADEL, "2 points, remplace un comptoir"),
        line("Présage", &COST_OMEN, "une carte secrète"),
    )
}

/// Traduit un événement en ligne de journal.
pub fn describe(a: &App, e: &Event) -> Option<String> {
    let n = |p: usize| format!("<b class='c{p}'>{}</b>", a.name_of(p));
    let r = |res: Res, k: u8| goods(&Goods::many(res, k));
    Some(match *e {
        Event::Rolled(p, x, y) => format!("{} lance <b>{}</b>", n(p), x + y),
        Event::Produced { who, res, n: k, .. } => format!("{} reçoit {}", n(who), r(res, k)),
        Event::EmbersSpent { who, res } => format!("{} change ses braises en {}", n(who), r(res, 1)),
        Event::Eruption => "<em>Le volcan entre en éruption !</em>".into(),
        Event::Discarded { who, n: k } => format!("{} jette {k} cartes", n(who)),
        Event::AshSettled { tile } => format!("<em>La cendre retombe : l'îlot {} devient fertile</em>", a.view.as_ref()?.table.tiles[tile].res?.name()),
        Event::AshMoved { who, tile } => format!("{} couvre de cendre un îlot {}", n(who), a.view.as_ref()?.table.tiles[tile].res?.name()),
        Event::Stolen { by, from, res } => format!("{} prend {} à {}", n(by), res.map_or("une carte".into(), |x| r(x, 1)), n(from)),
        Event::BuiltBridge { who, .. } => format!("{} pose une passerelle", n(who)),
        Event::BuiltPost { who, .. } => format!("{} fonde un comptoir", n(who)),
        Event::BuiltCitadel { who, .. } => format!("{} élève une citadelle", n(who)),
        Event::BoughtOmen { who, omen } => format!("{} tire un présage{}", n(who), omen.map_or(String::new(), |o| format!(" : {}", omen_name(o)))),
        Event::PlayedOmen { who, omen } => format!("{} joue <b>{}</b>", n(who), omen_name(omen)),
        Event::Gained { who, res, n: k } => format!("{} reçoit {}", n(who), r(res, k)),
        Event::Tribute { by, from, res, n: k } => format!("{} donne {} à {}", n(from), r(res, k), n(by)),
        Event::BankTrade { who, give, n: k, want } => format!("{} change {} contre {}", n(who), r(give, k), r(want, 1)),
        Event::Traded { a: x, b: y, a_gave, b_gave } => format!("{} échange {} contre {} avec {}", n(x), goods(&a_gave), goods(&b_gave), n(y)),
        Event::Crossing(Some(p)) => format!("{} tient la <b>Grande Traversée</b>", n(p)),
        Event::Crossing(None) => "<em>La Grande Traversée n'appartient plus à personne</em>".into(),
        Event::Watch(p) => format!("{} assure la <b>Veille du volcan</b>", n(p)),
        Event::Won(p) => format!("{} remporte la partie !", n(p)),
        Event::TurnStarted(_) | Event::Embers { .. } | Event::Offered { .. } => return None,
    })
}

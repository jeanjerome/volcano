//! Interface HTML : panneaux, fenêtres et textes. Chaque zone n'est réécrite que si elle change.
use crate::{
    app::*,
    icons,
    lang::{self, t, tr},
    };
use domain::*;

pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;")
}

pub fn omen_name(o: Omen) -> &'static str {
    match o {
        Omen::Watcher => t("Guetteur", "Watcher"),
        Omen::Carpenters => t("Charpentiers", "Carpenters"),
        Omen::Tide => t("Grande Marée", "Great Tide"),
        Omen::Tribute => t("Tribut", "Tribute"),
        Omen::Legend => t("Légende", "Legend"),
    }
}
pub fn omen_text(o: Omen) -> &'static str {
    match o {
        Omen::Watcher => t("Déplace la nuée de cendre et prend une carte au hasard à un voisin.", "Move the ash cloud and take a random card from a neighbour."),
        Omen::Carpenters => t("Pose deux passerelles sans rien payer.", "Build two bridges for free."),
        Omen::Tide => t("La mer apporte deux ressources au choix.", "The sea brings two resources of your choice."),
        Omen::Tribute => t("Nomme une ressource : chaque rival en donne jusqu'à deux.", "Name a resource: each rival gives you up to two of it."),
        Omen::Legend => t("Vaut un point de renom, gardé secret jusqu'à la victoire.", "Worth one point of renown, kept secret until victory."),
    }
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
    let doc = web_sys::window().unwrap().document().unwrap();
    for (id, key, text) in [
        ("sea", "aria-label", t("Plateau de jeu en 3D", "3D game board")),
        ("mot", "aria-label", "Message"),
        ("mot", "placeholder", t("Écrire à la table", "Message the table")),
    ] {
        if let Some(e) = doc.get_element_by_id(id) {
            let _ = e.set_attribute(key, text);
        }
    }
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
    let html = if a.panel { String::new() } else { format!("<button data-do='panel' aria-label='{0}' title='{0}'>{1}{2}</button>", t("Déplier le panneau", "Expand the panel"), icons::svg(icons::UNFOLD), dot(a)) };
    set(a, "unfold", html);
    let html = if a.tally { tally(&v) } else { String::new() };
    set(a, "tally", html);
    let html = if a.journal { a.log.iter().map(|l| format!("<li>{}</li>", entry(a, l))).collect() } else { String::new() };
    set(a, "log", html);
    let mute = if a.sound.on() { t("Couper le son", "Mute") } else { t("Remettre le son", "Unmute") };
    set(
        a,
        "aid",
        format!(
            "<button data-do='rules'>{}</button><button data-do='view'>{}</button><button data-do='mute'>{mute}</button>{}<button data-do='leave'>{}</button>",
            t("Règles", "Rules"),
            t("Recentrer", "Recentre"),
            switch(""),
            t("Quitter", "Leave"),
        ),
    );
}

/// Bouton vers l'autre langue, nommé dans cette langue.
fn switch(class: &str) -> String {
    let l = lang::current().other();
    format!("<button data-do='lang' lang='{}' class='{class}'>{}</button>", l.code(), l.label())
}

/// Pastille : un message attend dans le journal caché.
fn dot(a: &App) -> &'static str {
    if a.unread { t("<i class='dot' role='img' aria-label='Nouveau message'></i>", "<i class='dot' role='img' aria-label='New message'></i>") } else { "" }
}

fn tabs(a: &App) -> String {
    let tab = |cmd: &str, icon: &str, label: &str, on: bool, extra: &str| format!("<button data-do='{cmd}' aria-pressed='{on}'>{}<span>{label}</span>{extra}</button>", icons::svg(icon));
    format!(
        "{0}{1}<button data-do='panel' class='fold' aria-label='{2}' title='{2}'>{3}</button>",
        tab("journal", icons::LOG, t("Journal", "Log"), a.journal, dot(a)),
        tab("tally", icons::ROLLS, t("Tirages", "Rolls"), a.tally, ""),
        t("Replier le panneau", "Collapse the panel"),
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
    let (s, s_en) = (if n > 1 { "s" } else { "" }, if n == 1 { "" } else { "s" });
    let head = tr!("<header><b>Tirages</b><small>{n} lancer{s}</small></header>", "<header><b>Rolls</b><small>{n} roll{s_en}</small></header>");
    if n == 0 {
        return tr!("{head}<p class='soft'>Les dés n'ont pas encore roulé.</p>", "{head}<p class='soft'>The dice haven't been rolled yet.</p>");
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
        let due = format!("{:.1}", mean(sum));
        let due_fr = due.replace('.', ",");
        let hint = tr!("Somme {sum} : {k} fois, {due_fr} attendu", "Sum {sum}: rolled {k}×, {due} expected");
        labels += &format!("<text class='{}' x='{c}' y='{}'>{sum}</text><rect class='hit' x='{:.1}' y='0' width='{STEP}' height='130'><title>{hint}</title></rect>", if sum == 7 { "seven" } else { "" }, BASE + 15.0, c - STEP / 2.0);
    }
    let read: Vec<String> = v.rolls.iter().enumerate().map(|(i, k)| format!("{} : {k}", i + 2)).collect();
    format!(
        "{head}<svg viewBox='0 0 242 130' role='img' aria-label='{} {}'><path class='mount' d='{slope}'/>{bars}<path class='ridge' d='{slope}'/>{labels}</svg><p class='soft'>{}</p>",
        t("Nombre de sorties par somme.", "Number of times each sum was rolled."),
        read.join(", "),
        t("En pointillé, la répartition attendue", "Dotted line: expected distribution"),
    )
}

fn home(a: &App) -> String {
    let name = esc(&recall("nom"));
    let hash = web_sys::window().unwrap().location().hash().unwrap_or_default().trim_start_matches('#').chars().filter(|c| c.is_ascii_alphabetic()).take(4).collect::<String>().to_uppercase();
    let net = if a.has_server {
        let class = if hash.is_empty() { "" } else { "main" };
        let join = tr!(
            "<div class='row'><input id='code' maxlength='4' placeholder='Code' value='{hash}' data-enter='join' autocomplete='off' aria-label='Code de la partie'><button data-do='join' class='{class}'>Rejoindre</button></div>",
            "<div class='row'><input id='code' maxlength='4' placeholder='Code' value='{hash}' data-enter='join' autocomplete='off' aria-label='Game code'><button data-do='join' class='{class}'>Join</button></div>",
        );
        let create = t("<button data-do='create' class='main wide'>Ouvrir une table</button>", "<button data-do='create' class='main wide'>Open a table</button>");
        let title = t("Sur le réseau local", "On the local network");
        format!("<h2>{title}</h2>{}", if hash.is_empty() { format!("{create}{join}") } else { format!("{join}{create}").replace("main wide", "wide") })
    } else {
        String::new()
    };
    let enter = if a.has_server { if hash.is_empty() { "create" } else { "join" } } else { "solo:2" };
    let switch = switch("link");
    tr!(
        "<div class='sheet'><h1>Volcano</h1><p class='lead'>Un archipel, un volcan, et des rivaux qui veulent les mêmes îlots que toi.</p>\
         <label for='nom'>Ton prénom</label><input id='nom' maxlength='16' value='{name}' autocomplete='off' data-enter='{enter}'>{net}\
         <h2>Contre l'ordinateur</h2><div class='row three'><button data-do='solo:1'>1 rival</button><button data-do='solo:2'>2 rivaux</button><button data-do='solo:3'>3 rivaux</button></div>{switch}</div>",
        "<div class='sheet'><h1>Volcano</h1><p class='lead'>An archipelago, a volcano, and rivals who want the same islets as you.</p>\
         <label for='nom'>Your name</label><input id='nom' maxlength='16' value='{name}' autocomplete='off' data-enter='{enter}'>{net}\
         <h2>Against the computer</h2><div class='row three'><button data-do='solo:1'>1 rival</button><button data-do='solo:2'>2 rivals</button><button data-do='solo:3'>3 rivals</button></div>{switch}</div>",
    )
}

fn lobby(a: &App) -> String {
    let Some(l) = &a.lobby else { return t("<div class='sheet'><h1>Volcano</h1><p>Connexion…</p></div>", "<div class='sheet'><h1>Volcano</h1><p>Connecting…</p></div>").into() };
    let host = a.seat == l.host;
    let mut seats = String::new();
    for i in 0..4 {
        match l.seats.get(i) {
            Some(s) => {
                let tag = if i == a.seat { t("toi", "you") } else if s.bot { t("ordinateur", "computer") } else if !s.online { t("déconnecté", "offline") } else if i == l.host { t("hôte", "host") } else { "" };
                let kick = if host && i != a.seat { format!("<button class='x' data-do='kick:{i}' aria-label='{} {}'>×</button>", t("Retirer", "Remove"), a.name_of(i)) } else { String::new() };
                seats += &format!("<li class='c{i}'><b>{}</b><small>{tag}</small>{kick}</li>", a.name_of(i));
            }
            None => {
                let add = if host && i == l.seats.len() { t("<button data-do='bot'>Ajouter l'ordinateur</button>", "<button data-do='bot'>Add a computer player</button>") } else { "" };
                seats += &format!("<li class='free'><span>{}</span>{add}</li>", t("Place libre", "Free seat"));
            }
        }
    }
    let url = l.urls.first().map_or(String::new(), |u| {
        let u = esc(u);
        tr!(
            "<p class='url'>Sur les autres ordinateurs, ouvrir<br><b>{u}</b> <button data-do='copy'>Copier le lien</button></p>",
            "<p class='url'>On the other computers, open<br><b>{u}</b> <button data-do='copy'>Copy link</button></p>",
        )
    });
    let go = if !host {
        t("<p class='wait'>L'hôte lancera la partie quand tout le monde sera là.</p>", "<p class='wait'>The host will start the game once everyone is here.</p>").to_string()
    } else if l.seats.len() < 2 {
        t("<button class='main wide' disabled>Il manque au moins un joueur</button>", "<button class='main wide' disabled>At least one more player needed</button>").to_string()
    } else {
        t("<button class='main wide' data-do='start'>Lancer la partie</button>", "<button class='main wide' data-do='start'>Start the game</button>").to_string()
    };
    format!(
        "<div class='sheet'><h1>Volcano</h1><p class='code'>{}<b>{}</b></p>{url}<ul class='seats'>{seats}</ul>{go}<div class='links'><button class='link' data-do='quit'>{}</button>{}</div></div>",
        t("Code de la table", "Table code"),
        esc(&l.code),
        t("Quitter la table", "Leave the table"),
        switch("link"),
    )
}

fn clans(a: &App, v: &View) -> String {
    let mut s = String::new();
    for (i, p) in v.players.iter().enumerate() {
        let me = i == a.seat;
        let seat = a.lobby.as_ref().and_then(|l| l.seats.get(i));
        let state = match seat {
            Some(s) if s.bot => t("ordinateur", "computer"),
            Some(s) if !s.online => t("déconnecté", "offline"),
            _ if me => t("toi", "you"),
            _ => "",
        };
        let titles = format!(
            "{}{}",
            if v.crossing == Some(i) { t("<em>Grande Traversée</em>", "<em>Great Crossing</em>") } else { "" },
            if v.watch == Some(i) { t("<em>Veille du volcan</em>", "<em>Volcano Watch</em>") } else { "" }
        );
        let renown = if me { v.my_renown } else { p.renown };
        let pips: String = (0..TARGET).map(|k| if k < renown { "<i class='on'></i>" } else { "<i></i>" }).collect();
        s += &format!(
            "<li id='clan{i}' class='c{i}{}'><header><b>{}</b><small>{state}</small><strong title='{}'>{renown}</strong></header><div class='pips'>{pips}</div>\
             <dl><div title='{}'>{}<span>{}</span></div><div title='{}'>{}<span>{}</span></div><div title='{}'>{}<span>{}</span></div>\
             <div title='{}'>{}<span>{}</span></div></dl>{}</li>",
            if v.active == i && !matches!(v.phase, Phase::Over(_)) { " active" } else { "" },
            a.name_of(i),
            t("Points de renom", "Points of renown"),
            t("Cartes ressource", "Resource cards"),
            icons::svg(icons::CARDS),
            p.cards,
            t("Présages en main", "Omens in hand"),
            icons::svg(icons::OMEN),
            p.omens,
            t("Braises", "Embers"),
            icons::svg(icons::EMBER),
            p.embers,
            t("Plus longue suite de passerelles", "Longest run of bridges"),
            icons::svg(icons::BRIDGE),
            p.crossing,
            if titles.is_empty() { titles } else { format!("<footer>{titles}</footer>") },
        );
    }
    s
}

fn banner(a: &App, v: &View) -> String {
    if a.offline() {
        return t("<p class='alert'>Connexion perdue. Nouvelle tentative…</p>", "<p class='alert'>Connection lost. Retrying…</p>").into();
    }
    let who = format!("<b class='c{}'>{}</b>", v.active, a.name_of(v.active));
    let mine = v.my_turn();
    let owing: Vec<String> = v.players.iter().enumerate().filter(|(_, p)| p.owes > 0).map(|(i, _)| a.name_of(i)).collect();
    let text = match (mine, v.phase) {
        (_, Phase::Over(w)) => {
            let name = a.name_of(w);
            tr!("<b class='c{w}'>{name}</b> remporte la partie", "Victory for <b class='c{w}'>{name}</b>")
        },
        (true, Phase::SetupPost) => t("Pose un comptoir sur un carrefour lumineux", "Place an outpost on a glowing junction").into(),
        (true, Phase::SetupBridge(_)) => t("Relie-le par une passerelle", "Connect it with a bridge").into(),
        (true, Phase::Roll) => t("À toi : lance les dés", "Your turn: roll the dice").into(),
        (true, Phase::Ash { .. }) => t("Choisis l'îlot à couvrir de cendre", "Choose the islet to cover with ash").into(),
        (true, Phase::Main) if v.free_bridges > 0 => {
            let n = v.free_bridges;
            tr!("Passerelles offertes : encore {n}", "Free bridges left: {n}")
        },
        (true, Phase::Main) => match a.tool {
            Some(Tool::Bridge) => t("Choisis un chemin pour la passerelle", "Choose a path for the bridge").into(),
            Some(Tool::Post) => t("Choisis un carrefour pour le comptoir", "Choose a junction for the outpost").into(),
            Some(Tool::Citadel) => t("Choisis le comptoir à transformer", "Choose the outpost to upgrade").into(),
            _ => t("À toi : construis, échange, ou termine ton tour", "Your turn: build, trade, or end your turn").into(),
        },
        (_, Phase::Discard) => {
            let names = owing.join(", ");
            tr!("Éruption ! {names} : entrepôt à alléger", "Eruption! {names}: storehouse to lighten")
        },
        (_, Phase::SetupPost | Phase::SetupBridge(_)) => tr!("{who} s'installe", "{who} is settling in"),
        (_, Phase::Roll) => tr!("{who} va lancer les dés", "{who} is about to roll"),
        (_, Phase::Ash { .. }) => tr!("{who} déplace la cendre", "{who} is moving the ash"),
        (_, Phase::Main) => tr!("Au tour de {who}", "{who} is playing"),
    };
    let dice = match v.dice {
        Some((x, y)) if a.throw.is_none() || a.now > a.busy_until => format!("<span class='sum' title='{}'>{}</span>", t("Dernier lancer", "Last roll"), x + y),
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
        format!("<button data-do='roll' class='main go'>{}<span>{}</span></button>", icons::svg(icons::DICE), t("Lancer les dés", "Roll the dice"))
    } else {
        format!("<button data-do='end' class='go {}' {}>{}<span>{}</span></button>", if main { "main" } else { "" }, if main { "" } else { "disabled" }, icons::svg(icons::NEXT), t("Finir mon tour", "End my turn"))
    };
    format!(
        "{}{}{}{}<button data-do='trade' class='build' {}>{}<span>{}</span><small class='txt'>{}</small></button>{end}",
        btn("tool:0", icons::BRIDGE, t("Passerelle", "Bridge"), &COST_BRIDGE, st.0, main, a.tool == Some(Tool::Bridge)),
        btn("tool:1", icons::POST, t("Comptoir", "Outpost"), &COST_POST, st.1, main, a.tool == Some(Tool::Post)),
        btn("tool:2", icons::CITADEL, t("Citadelle", "Citadel"), &COST_CITADEL, st.2, main, a.tool == Some(Tool::Citadel)),
        btn("omen", icons::OMEN, t("Présage", "Omen"), &COST_OMEN, v.deck, main, false),
        if main && v.offer.is_none() { "" } else { "disabled" },
        icons::svg(icons::TRADE),
        t("Échanger", "Trade"),
        t("joueurs, réserve, braises", "players, bank, embers"),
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
    let (p, name, give, want) = (v.active, a.name_of(v.active), goods(&o.give), goods(&o.want));
    let mut s = if mine {
        tr!("<div class='offer'><p><b class='c{p}'>Tu</b> donnes {give} contre {want}</p>", "<div class='offer'><p><b class='c{p}'>You</b> give {give} for {want}</p>")
    } else {
        tr!("<div class='offer'><p><b class='c{p}'>{name}</b> donne {give} contre {want}</p>", "<div class='offer'><p><b class='c{p}'>{name}</b> gives {give} for {want}</p>")
    };
    if mine {
        s += "<ul>";
        for (i, ans) in o.answers.iter().enumerate().filter(|(i, _)| *i != a.seat) {
            let what = match ans {
                Answer::Pending => t("<span>réfléchit…</span>", "<span>is thinking…</span>").to_string(),
                Answer::No => t("<span>refuse</span>", "<span>declines</span>").into(),
                Answer::Yes => tr!("<span>accepte</span><button class='main' data-do='settle:{i}'>Conclure</button>", "<span>accepts</span><button class='main' data-do='settle:{i}'>Deal</button>"),
                Answer::Counter(give, want) => {
                    let (off, give, want) = (if v.hand.covers(want) { "" } else { "disabled" }, goods(give), goods(want));
                    tr!("<span>propose {give} contre {want}</span><button data-do='settle:{i}' {off}>Conclure</button>", "<span>offers {give} for {want}</span><button data-do='settle:{i}' {off}>Deal</button>")
                }
            };
            s += &format!("<li><b class='c{i}'>{}</b>{what}</li>", a.name_of(i));
        }
        s += t("</ul><button data-do='withdraw'>Retirer l'offre</button>", "</ul><button data-do='withdraw'>Withdraw the offer</button>");
    } else {
        s += &match &o.answers[a.seat] {
            Answer::Pending => {
                let off = if v.hand.covers(&o.want) { "" } else { "disabled" };
                tr!(
                    "<div class='row'><button class='main' data-do='yes' {off}>Accepter</button><button data-do='counter'>Contre-proposer</button><button data-do='no'>Refuser</button></div>",
                    "<div class='row'><button class='main' data-do='yes' {off}>Accept</button><button data-do='counter'>Counter-offer</button><button data-do='no'>Decline</button></div>",
                )
            }
            Answer::Yes => t("<p class='soft'>Tu as accepté. La décision lui revient.</p>", "<p class='soft'>You accepted. The decision is theirs.</p>").into(),
            Answer::No => t("<p class='soft'>Tu as refusé.</p>", "<p class='soft'>You declined.</p>").into(),
            Answer::Counter(g, w) => {
                let (g, w) = (goods(g), goods(w));
                tr!("<p class='soft'>Tu proposes {g} contre {w}.</p>", "<p class='soft'>You offer {g} for {w}.</p>")
            }
        };
    }
    s + "</div>"
}

fn cards(n: u8) -> String {
    let (s, s_en) = (if n > 1 { "s" } else { "" }, if n == 1 { "" } else { "s" });
    tr!("{n} carte{s}", "{n} card{s_en}")
}

/// Rappel de ce que la main contient, à côté d'un compteur.
fn of(n: u8) -> String {
    tr!("<small>sur {n}</small>", "<small>of {n}</small>")
}

fn stepper(verb: &str, i: usize, n: u8, max: u8, extra: &str) -> String {
    format!(
        "<div class='step{}'>{}<span>{}</span><button data-do='{verb}:{i}:0' {} aria-label='{}'>−</button><b>{n}</b><button data-do='{verb}:{i}:1' {} aria-label='{}'>+</button>{extra}</div>",
        if n > 0 { " on" } else { "" },
        icons::res(i),
        lang::res(Res::ALL[i]),
        if n > 0 { "" } else { "disabled" },
        t("Retirer", "Remove"),
        if n < max { "" } else { "disabled" },
        t("Ajouter", "Add"),
    )
}

fn window(title: &str, body: String, close: bool) -> String {
    format!("<div class='veil'><div class='win' role='dialog' aria-label='{title}'><h2>{title}</h2>{body}{}</div></div>", if close { t("<button class='x' data-do='close' aria-label='Fermer'>×</button>", "<button class='x' data-do='close' aria-label='Close'>×</button>") } else { "" })
}

fn dialog(a: &App, v: &View) -> String {
    if let (Phase::Over(w), Dialog::None) = (v.phase, &a.dialog) {
        return if a.now < a.busy_until { String::new() } else { ending(a, v, w) };
    }
    match &a.dialog {
        Dialog::None => String::new(),
        Dialog::Board => t("<button class='float' data-do='results'>Revoir les résultats</button>", "<button class='float' data-do='results'>Back to the results</button>").into(),
        Dialog::Rules => window(t("Comment on joue", "How to play"), rules(), true),
        Dialog::Leave => window(
            t("Quitter la partie ?", "Leave the game?"),
            t("<p>L'ordinateur jouera à ta place et tu ne pourras pas revenir.</p><div class='row'><button data-do='close'>Rester</button><button class='main' data-do='quit'>Quitter</button></div>", "<p>The computer will play in your place and you won't be able to come back.</p><div class='row'><button data-do='close'>Stay</button><button class='main' data-do='quit'>Leave</button></div>").into(),
            false,
        ),
        Dialog::Discard(g) => {
            let owes = v.players[a.seat].owes as u32;
            let steps: String = HAND.iter().map(|&r| r as usize).map(|i| stepper("drop", i, g.0[i], if g.total() < owes { v.hand.0[i] } else { g.0[i] }, &of(v.hand.0[i]))).collect();
            let (n, off) = (g.total(), if g.total() == owes { "" } else { "disabled" });
            window(
                t("Éruption !", "Eruption!"),
                tr!(
                    "<p>Ton entrepôt déborde : jette {owes} cartes dans le cratère.</p>{steps}<button class='main wide' data-do='burn' {off}>Jeter {n} / {owes}</button>",
                    "<p>Your storehouse is overflowing: throw {owes} cards into the crater.</p>{steps}<button class='main wide' data-do='burn' {off}>Throw {n} / {owes}</button>",
                ),
                false,
            )
        }
        Dialog::Victim(_, who) => {
            let b: String = who.iter().map(|p| format!("<button class='c{p} pickc' data-do='victim:{p}'><b>{}</b><small>{}</small></button>", a.name_of(*p), cards(v.players[*p].cards))).collect();
            window(t("À qui prendre une carte ?", "Who do you take a card from?"), format!("<div class='row'>{b}</div>"), true)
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
                        s += &format!("<button data-do='pick:{}' class='{}'>{}<span>{}</span>{}</button>", r as usize, if n > 0 { "active" } else { "" }, icons::res(r as usize), lang::res(r), if n > 1 { "<b>×2</b>" } else { "" });
                    }
                    s += "</div>";
                }
                if !*ready {
                    s += t("<p class='soft'>Acheté ce tour-ci : il sera jouable au prochain.</p>", "<p class='soft'>Bought this turn: you can play it on your next one.</p>");
                } else if v.my_turn() && v.omen_played {
                    s += t("<p class='soft'>Tu as déjà joué un présage ce tour-ci.</p>", "<p class='soft'>You have already played an omen this turn.</p>");
                } else if !when {
                    s += t("<p class='soft'>À jouer pendant ton tour.</p>", "<p class='soft'>Play it during your turn.</p>");
                }
                s += &format!("<button class='main wide' data-do='invoke' {}>{}</button>", if *ready && when && picks.len() == max { "" } else { "disabled" }, t("Jouer ce présage", "Play this omen"));
            }
            window(omen_name(*o), s, true)
        }
        Dialog::Trade { give, want, counter } => {
            let left: String = HAND.iter().map(|&r| r as usize).map(|i| stepper("give", i, give.0[i], v.hand.0[i], &of(v.hand.0[i]))).collect();
            let right: String = HAND.iter().map(|&r| r as usize).map(|i| stepper("want", i, want.0[i], 9, "")).collect();
            let ok = !give.is_empty() && !want.is_empty();
            let mut s = format!("<div class='cols'><section><h3>{}</h3>{left}</section><section><h3>{}</h3>{right}</section></div>", t("Je donne", "I give"), t("Je reçois", "I get"));
            if *counter {
                s += &format!("<button class='main wide' data-do='propose' {}>{}</button>", if ok { "" } else { "disabled" }, t("Envoyer la contre-proposition", "Send the counter-offer"));
                return window(t("Contre-proposition", "Counter-offer"), s, true);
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
                "<div class='row'><button class='{}' data-do='propose' {}>{}</button><button class='{}' data-do='bank' {}>{}</button></div>",
                if bank { "" } else { "main" },
                if ok { "" } else { "disabled" },
                t("Proposer aux joueurs", "Offer to the players"),
                if bank { "main" } else { "" },
                if bank { "" } else { "disabled" },
                t("Échanger avec la réserve", "Trade with the bank"),
            );
            let rates: String = HAND.iter().map(|&r| format!("<span>{}{} {}</span>", icons::res(r as usize), v.table.rate(a.seat, r), t("pour 1", "for 1"))).collect();
            s += &tr!("<p class='rates'>Réserve : {rates}</p>", "<p class='rates'>Bank: {rates}</p>");
            let e = v.my_embers();
            let picks: String = HAND.iter().map(|&r| r as usize).map(|i| format!("<button data-do='ember:{i}' {} aria-label='{} {}'>{}</button>", if e >= EMBERS_PER_GOOD && v.bank.0[i] > 0 { "" } else { "disabled" }, t("Obtenir :", "Get:"), lang::res(Res::ALL[i]), icons::res(i))).collect();
            let (svg, p, p_en) = (icons::svg(icons::EMBER), if e > 1 { "s" } else { "" }, if e == 1 { "" } else { "s" });
            s += &tr!(
                "<div class='embers'><p>{svg}<span>Tu as <b>{e}</b> braise{p}.<br>{EMBERS_PER_GOOD} braises valent une ressource.</span></p>{picks}</div>",
                "<div class='embers'><p>{svg}<span>You have <b>{e}</b> ember{p_en}.<br>{EMBERS_PER_GOOD} embers are worth one resource.</span></p>{picks}</div>",
            );
            window(t("Échanger", "Trade"), s, true)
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
    let again = if a.lobby.as_ref().is_some_and(|l| l.host == a.seat) { t("<button class='main' data-do='again'>Rejouer</button>", "<button class='main' data-do='again'>Play again</button>") } else { t("<p class='soft'>L'hôte peut relancer une partie.</p>", "<p class='soft'>The host can start another game.</p>") };
    let name = a.name_of(winner);
    window(
        &if winner == a.seat { t("Victoire !", "Victory!").to_string() } else { tr!("{name} l&#39;emporte", "{name} wins") },
        tr!(
            "<table><thead><tr><th></th><th>Comptoirs</th><th>Citadelles</th><th>Titres</th><th>Légendes</th><th>Renom</th></tr></thead><tbody>{rows}</tbody></table><div class='row'>{again}<button data-do='board'>Voir le plateau</button><button data-do='quit'>Quitter</button></div>",
            "<table><thead><tr><th></th><th>Outposts</th><th>Citadels</th><th>Titles</th><th>Legends</th><th>Renown</th></tr></thead><tbody>{rows}</tbody></table><div class='row'>{again}<button data-do='board'>View the board</button><button data-do='quit'>Leave</button></div>",
        ),
        false,
    )
}

fn rules() -> String {
    let line = |name: &str, c: &Goods, gain: &str| format!("<tr><td><b>{name}</b></td><td class='cost'>{}</td><td>{gain}</td></tr>", cost(c));
    let omens: String = Omen::DECK.iter().map(|&(o, n)| format!("<li><b>{}</b> ({n}){} {}</li>", omen_name(o), t(" :", ":"), omen_text(o))).collect();
    let table = [
        line(t("Passerelle", "Bridge"), &COST_BRIDGE, t("prolonge ton réseau", "extends your network")),
        line(t("Comptoir", "Outpost"), &COST_POST, "1 point"),
        line(t("Citadelle", "Citadel"), &COST_CITADEL, t("2 points, remplace un comptoir", "2 points, replaces an outpost")),
        line(t("Présage", "Omen"), &COST_OMEN, t("une carte secrète", "a secret card")),
    ]
    .concat();
    tr!(
        "<div class='rules'><p><b>Le premier à {TARGET} points de renom gagne</b>, pendant son propre tour.</p>\
         <h3>Un tour</h3><ol><li>Lance les dés. Chaque îlot qui porte la somme donne sa ressource aux comptoirs voisins (1 carte) et aux citadelles (2 cartes).</li><li>Construis et échange autant que tu veux, dans l'ordre de ton choix.</li><li>Passe la main.</li></ol>\
         <h3>Construire</h3><table>{table}</table><p>Deux comptoirs ne sont jamais voisins, et chacun doit toucher une de tes passerelles.</p>\
         <h3>Le volcan</h3><p>Sur un 7, il entre en éruption. Qui a plus de {STOREHOUSE} cartes en jette la moitié. Le joueur actif pose la nuée de cendre sur un îlot et prend une carte à un voisin.</p>\
         <p>L'îlot couvert ne produit plus. Quand son numéro sort, la cendre retombe et le sol devient <b>fertile</b> : la récolte suivante y donne une carte de plus à chacun.</p>\
         <h3>Les braises</h3><p>Un lancer ne te rapporte rien ? Tu gagnes une braise ({MAX_EMBERS} au plus). Un comptoir au pied du volcan en donne une à chaque éruption. {EMBERS_PER_GOOD} braises valent une ressource au choix.</p>\
         <h3>Échanger</h3><p>Avec les joueurs, tout se négocie. La réserve prend 4 cartes identiques pour 1. Un comptoir sur un mouillage obtient mieux : 3 pour 1, ou 2 pour 1 sur la ressource du panneau.</p>\
         <h3>Les titres</h3><p><b>Grande Traversée</b> : la plus longue suite d'au moins {MIN_CROSSING} passerelles, 2 points. <b>Veille du volcan</b> : le plus de Guetteurs joués, au moins {MIN_WATCH}, 2 points.</p>\
         <h3>Les présages</h3><p>Un seul par tour, jamais celui qu'on vient d'acheter.</p><ul>{omens}</ul></div>",
        "<div class='rules'><p><b>The first to reach {TARGET} points of renown wins</b>, during their own turn.</p>\
         <h3>A turn</h3><ol><li>Roll the dice. Every islet bearing the sum gives its resource to neighbouring outposts (1 card) and citadels (2 cards).</li><li>Build and trade as much as you like, in any order.</li><li>Pass the dice.</li></ol>\
         <h3>Building</h3><table>{table}</table><p>Two outposts are never adjacent, and each one must touch one of your bridges.</p>\
         <h3>The volcano</h3><p>On a 7, it erupts. Anyone with more than {STOREHOUSE} cards throws away half of them. The active player places the ash cloud on an islet and takes a card from a neighbour.</p>\
         <p>A covered islet stops producing. When its number comes up, the ash settles and the soil becomes <b>fertile</b>: the next harvest there gives everyone one extra card.</p>\
         <h3>Embers</h3><p>A roll brings you nothing? You gain an ember ({MAX_EMBERS} at most). An outpost at the foot of the volcano gives one at each eruption. {EMBERS_PER_GOOD} embers are worth one resource of your choice.</p>\
         <h3>Trading</h3><p>With the players, everything is negotiable. The bank takes 4 identical cards for 1. An outpost on a mooring gets a better rate: 3 for 1, or 2 for 1 on the resource shown on the sign.</p>\
         <h3>Titles</h3><p><b>Great Crossing</b>: the longest run of at least {MIN_CROSSING} bridges, 2 points. <b>Volcano Watch</b>: the most Watchers played, at least {MIN_WATCH}, 2 points.</p>\
         <h3>Omens</h3><p>Only one per turn, and never one you have just bought.</p><ul>{omens}</ul></div>",
    )
}

/// Met une ligne du journal en mots. L'anglais est au passé, qui s'accorde aussi avec « You ».
fn entry(a: &App, e: &Entry) -> String {
    match e {
        Entry::Event(e) => describe(a, e).unwrap_or_default(),
        Entry::Said(p, text) => format!("<b class='c{p}'>{}</b> {}", a.name_of(*p), esc(text)),
        Entry::Lost(n) => {
            let n = esc(n);
            tr!("<em>{n} a perdu la connexion.</em>", "<em>{n} lost the connection.</em>")
        }
        Entry::Back(n) => {
            let n = esc(n);
            tr!("<em>{n} est de retour.</em>", "<em>{n} is back.</em>")
        }
        Entry::Left(n) => {
            let n = esc(n);
            tr!("<em>{n} a quitté la table, l'ordinateur prend sa place.</em>", "<em>{n} left the table; the computer takes over.</em>")
        }
    }
}

fn describe(a: &App, e: &Event) -> Option<String> {
    let n = |p: usize| format!("<b class='c{p}'>{}</b>", a.name_of(p));
    let r = |res: Res, k: u8| goods(&Goods::many(res, k));
    let islet = |tile: usize| Some(lang::res(a.view.as_ref()?.table.tiles[tile].res?));
    // Le joueur dont parle la ligne, quand il y en a un.
    let who = match *e {
        Event::Rolled(p, ..) | Event::Crossing(Some(p)) | Event::Watch(p) | Event::Won(p) => n(p),
        Event::Produced { who, .. }
        | Event::EmbersSpent { who, .. }
        | Event::Discarded { who, .. }
        | Event::AshMoved { who, .. }
        | Event::BuiltBridge { who, .. }
        | Event::BuiltPost { who, .. }
        | Event::BuiltCitadel { who, .. }
        | Event::BoughtOmen { who, .. }
        | Event::PlayedOmen { who, .. }
        | Event::Gained { who, .. }
        | Event::BankTrade { who, .. } => n(who),
        _ => String::new(),
    };
    Some(match *e {
        Event::Rolled(_, x, y) => {
            let sum = x + y;
            tr!("{who} lance <b>{sum}</b>", "{who} rolled <b>{sum}</b>")
        }
        Event::Produced { res, n: k, .. } | Event::Gained { res, n: k, .. } => {
            let g = r(res, k);
            tr!("{who} reçoit {g}", "{who} received {g}")
        }
        Event::EmbersSpent { res, .. } => {
            let g = r(res, 1);
            tr!("{who} change ses braises en {g}", "{who} turned embers into {g}")
        }
        Event::Eruption => t("<em>Le volcan entre en éruption !</em>", "<em>The volcano erupts!</em>").into(),
        Event::Discarded { n: k, .. } => {
            let c = cards(k);
            tr!("{who} jette {c}", "{who} threw away {c}")
        }
        Event::AshSettled { tile } => {
            let res = islet(tile)?;
            tr!("<em>La cendre retombe : l'îlot {res} devient fertile</em>", "<em>The ash settles: the {res} islet becomes fertile</em>")
        }
        Event::AshMoved { tile, .. } => {
            let res = islet(tile)?;
            tr!("{who} couvre de cendre un îlot {res}", "{who} covered a {res} islet with ash").replace("a obsidian", "an obsidian")
        }
        Event::Stolen { by, from, res } => {
            let (by, from, what) = (n(by), n(from), res.map_or(t("une carte", "a card").into(), |x| r(x, 1)));
            tr!("{by} prend {what} à {from}", "{by} took {what} from {from}")
        }
        Event::BuiltBridge { .. } => tr!("{who} pose une passerelle", "{who} built a bridge"),
        Event::BuiltPost { .. } => tr!("{who} fonde un comptoir", "{who} founded an outpost"),
        Event::BuiltCitadel { .. } => tr!("{who} élève une citadelle", "{who} raised a citadel"),
        Event::BoughtOmen { omen: None, .. } => tr!("{who} tire un présage", "{who} drew an omen"),
        Event::BoughtOmen { omen: Some(o), .. } => {
            let o = omen_name(o);
            tr!("{who} tire un présage : {o}", "{who} drew an omen: {o}")
        }
        Event::PlayedOmen { omen, .. } => {
            let o = omen_name(omen);
            tr!("{who} joue <b>{o}</b>", "{who} played <b>{o}</b>")
        }
        Event::Tribute { by, from, res, n: k } => {
            let (by, from, g) = (n(by), n(from), r(res, k));
            tr!("{from} donne {g} à {by}", "{from} gave {g} to {by}")
        }
        Event::BankTrade { give, n: k, want, .. } => {
            let (give, want) = (r(give, k), r(want, 1));
            tr!("{who} change {give} contre {want}", "{who} exchanged {give} for {want}")
        }
        Event::Traded { a: x, b: y, a_gave, b_gave } => {
            let (x, y, give, want) = (n(x), n(y), goods(&a_gave), goods(&b_gave));
            tr!("{x} échange {give} contre {want} avec {y}", "{x} traded {give} for {want} with {y}")
        }
        Event::Crossing(Some(_)) => tr!("{who} tient la <b>Grande Traversée</b>", "{who} took the <b>Great Crossing</b>"),
        Event::Crossing(None) => t("<em>La Grande Traversée n'appartient plus à personne</em>", "<em>The Great Crossing no longer belongs to anyone</em>").into(),
        Event::Watch(_) => tr!("{who} assure la <b>Veille du volcan</b>", "{who} took over the <b>Volcano Watch</b>"),
        Event::Won(_) => tr!("{who} remporte la partie !", "{who} won the game!"),
        Event::TurnStarted(_) | Event::Embers { .. } | Event::Offered { .. } => return None,
    })
}

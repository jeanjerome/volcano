use crate::{ClientMsg, Lobby, Seat, ServerMsg};
use domain::{Action, Answer, Event, Game, Phase};
use std::collections::HashMap;

pub type Conn = u64;
pub type Outbox = Vec<(Conn, ServerMsg)>;

pub const MAX_SEATS: usize = 4;
/// Un joueur coupé est remplacé par l'ordinateur après ce délai (secondes)…
const STAND_IN_AFTER: f64 = 45.0;
/// …et un salon sans personne est oublié après celui-ci.
const FORGET_AFTER: f64 = 3.0 * 3600.0;
/// Temps laissé aux humains pour répondre à l'offre d'un bot.
const OFFER_PATIENCE: f64 = 20.0;

const BOT_NAMES: [&str; 6] = ["Basalte", "Scorie", "Ponce", "Magma", "Tuf", "Cendrine"];

struct Chair {
    name: String,
    token: String,
    bot: bool,
    conn: Option<Conn>,
    gone_since: f64,
}

struct Room {
    host: usize,
    chairs: Vec<Chair>,
    game: Option<Game>,
    bots_wait_until: f64,
    offer_since: f64,
    last_seen: f64,
}

/// Source de hasard fournie par l'infrastructure (port sortant).
pub type Entropy = Box<dyn FnMut() -> u64 + Send>;

pub struct Hub {
    rooms: HashMap<String, Room>,
    conns: HashMap<Conn, (String, usize)>,
    entropy: Entropy,
    urls: Vec<String>,
}

impl Hub {
    pub fn new(entropy: Entropy, urls: Vec<String>) -> Self {
        Hub { rooms: HashMap::new(), conns: HashMap::new(), entropy, urls }
    }

    pub fn handle(&mut self, conn: Conn, msg: ClientMsg, now: f64) -> Outbox {
        let mut out = vec![];
        if let Err(why) = self.dispatch(conn, msg, now, &mut out) {
            out.push((conn, ServerMsg::Refused(why)));
        }
        out
    }

    fn dispatch(&mut self, conn: Conn, msg: ClientMsg, now: f64, out: &mut Outbox) -> Result<(), String> {
        match msg {
            ClientMsg::Create { name } => {
                let name = clean(&name, 16).ok_or("Choisis un nom.")?;
                self.vacate(conn, now, out);
                let code = self.fresh_code();
                let room = Room { host: 0, chairs: vec![], game: None, bots_wait_until: 0.0, offer_since: 0.0, last_seen: now };
                self.rooms.insert(code.clone(), room);
                self.sit(conn, code, name, now, out);
                return Ok(());
            }
            ClientMsg::Join { code, name } => {
                let name = clean(&name, 16).ok_or("Choisis un nom.")?;
                let code = code.trim().to_uppercase();
                let room = self.rooms.get(&code).ok_or("Aucune partie ne porte ce code.")?;
                if room.game.is_some() {
                    return Err("Cette partie a déjà commencé.".into());
                }
                if room.chairs.len() >= MAX_SEATS {
                    return Err("La table est complète.".into());
                }
                if room.chairs.iter().any(|c| c.name.to_lowercase() == name.to_lowercase()) {
                    return Err("Ce nom est déjà pris à cette table.".into());
                }
                self.vacate(conn, now, out);
                self.sit(conn, code, name, now, out);
                return Ok(());
            }
            ClientMsg::Resume { code, token } => {
                let found = self.rooms.get(&code).and_then(|r| r.chairs.iter().position(|c| !c.bot && c.token == token));
                let Some(seat) = found else {
                    out.push((conn, ServerMsg::Gone("Cette partie n'existe plus.".into())));
                    return Ok(());
                };
                let room = self.rooms.get_mut(&code).unwrap();
                if let Some(old) = room.chairs[seat].conn.replace(conn).filter(|&c| c != conn) {
                    self.conns.remove(&old);
                    out.push((old, ServerMsg::Gone("Tu as repris la partie depuis une autre page.".into())));
                }
                room.last_seen = now;
                self.conns.insert(conn, (code.clone(), seat));
                out.push((conn, ServerMsg::Welcome { code: code.clone(), token, seat }));
                self.tell_lobby(&code, out);
                if let Some(g) = &self.rooms[&code].game {
                    out.push((conn, ServerMsg::State { view: Box::new(g.view(Some(seat))), events: vec![] }));
                }
                return Ok(());
            }
            ClientMsg::Leave => {
                self.vacate(conn, now, out);
                return Ok(());
            }
            _ => {}
        }

        let (code, seat) = self.conns.get(&conn).cloned().ok_or("Rejoins d'abord une partie.")?;
        let fresh_seed = (self.entropy)();
        let bot_token = self.token();
        let room = self.rooms.get_mut(&code).ok_or("Cette partie n'existe plus.")?;
        room.last_seen = now;
        let host_only = || if seat == room.host { Ok(()) } else { Err("Seul l'hôte peut faire cela.") };
        match msg {
            ClientMsg::AddBot => {
                host_only()?;
                if room.game.is_some() || room.chairs.len() >= MAX_SEATS {
                    return Err("La table est complète.".into());
                }
                let name = BOT_NAMES.iter().find(|n| room.chairs.iter().all(|c| c.name != **n)).unwrap();
                room.chairs.push(Chair { name: name.to_string(), token: bot_token, bot: true, conn: None, gone_since: now });
                self.tell_lobby(&code, out);
            }
            ClientMsg::Kick(who) => {
                host_only()?;
                if room.game.is_some() || who >= room.chairs.len() || who == room.host {
                    return Err("Impossible de retirer ce joueur.".into());
                }
                if let Some(c) = room.chairs[who].conn {
                    out.push((c, ServerMsg::Gone("L'hôte t'a retiré de la table.".into())));
                }
                self.unseat(&code, who);
                self.tell_lobby(&code, out);
            }
            ClientMsg::Start | ClientMsg::Rematch => {
                host_only()?;
                if room.game.as_ref().is_some_and(|g| !g.is_over()) {
                    return Err("La partie est en cours.".into());
                }
                if room.chairs.len() < 2 {
                    return Err("Il faut au moins deux joueurs.".into());
                }
                room.game = Some(Game::new(room.chairs.len(), fresh_seed));
                room.bots_wait_until = now + 2.5;
                self.tell_lobby(&code, out);
                self.tell_state(&code, &[], out);
            }
            ClientMsg::Play(action) => {
                let game = room.game.as_mut().ok_or("La partie n'a pas commencé.")?;
                let events = game.play(seat, action).map_err(|e| e.to_string())?;
                room.pace(&events, now);
                self.tell_state(&code, &events, out);
            }
            ClientMsg::Say(text) => {
                if let Some(text) = clean(&text, 160) {
                    for c in room.chairs.iter().filter_map(|c| c.conn) {
                        out.push((c, ServerMsg::Said { seat, text: text.clone() }));
                    }
                }
            }
            _ => unreachable!(),
        }
        Ok(())
    }

    pub fn disconnect(&mut self, conn: Conn, now: f64) -> Outbox {
        let mut out = vec![];
        if let Some((code, seat)) = self.conns.remove(&conn) {
            if let Some(room) = self.rooms.get_mut(&code) {
                room.chairs[seat].conn = None;
                room.chairs[seat].gone_since = now;
            }
            self.tell_lobby(&code, &mut out);
        }
        out
    }

    /// À appeler régulièrement : fait jouer l'ordinateur et oublie les salons vides.
    pub fn tick(&mut self, now: f64) -> Outbox {
        let mut out = vec![];
        self.rooms.retain(|_, r| r.chairs.iter().any(|c| c.conn.is_some()) || now - r.last_seen < FORGET_AFTER);
        let codes: Vec<String> = self.rooms.keys().cloned().collect();
        for code in codes {
            let room = self.rooms.get_mut(&code).unwrap();
            if let Some(events) = room.bot_move(now) {
                self.tell_state(&code, &events, &mut out);
            }
        }
        out
    }

    fn sit(&mut self, conn: Conn, code: String, name: String, now: f64, out: &mut Outbox) {
        let token = self.token();
        let room = self.rooms.get_mut(&code).unwrap();
        room.last_seen = now;
        let seat = room.chairs.len();
        room.chairs.push(Chair { name, token: token.clone(), bot: false, conn: Some(conn), gone_since: now });
        self.conns.insert(conn, (code.clone(), seat));
        out.push((conn, ServerMsg::Welcome { code: code.clone(), token, seat }));
        self.tell_lobby(&code, out);
    }

    /// Quitte volontairement : le siège se libère, ou passe à l'ordinateur.
    fn vacate(&mut self, conn: Conn, now: f64, out: &mut Outbox) {
        let Some((code, seat)) = self.conns.remove(&conn) else { return };
        let Some(room) = self.rooms.get_mut(&code) else { return };
        room.chairs[seat].conn = None;
        room.chairs[seat].gone_since = now;
        if room.game.is_some() {
            room.chairs[seat].bot = true;
            if room.host == seat {
                if let Some(h) = room.chairs.iter().position(|c| !c.bot) {
                    room.host = h;
                }
            }
        } else {
            self.unseat(&code, seat);
        }
        let empty = self.rooms[&code].chairs.iter().all(|c| c.bot);
        if empty {
            self.rooms.remove(&code);
        } else {
            self.tell_lobby(&code, out);
        }
    }

    fn unseat(&mut self, code: &str, seat: usize) {
        let room = self.rooms.get_mut(code).unwrap();
        if let Some(c) = room.chairs.remove(seat).conn {
            self.conns.remove(&c);
        }
        if room.host > seat {
            room.host -= 1;
        } else if room.host == seat {
            room.host = room.chairs.iter().position(|c| !c.bot).unwrap_or(0);
        }
        for (i, c) in room.chairs.iter().enumerate() {
            if let Some(c) = c.conn {
                self.conns.insert(c, (code.to_string(), i));
            }
        }
        // Les sièges ont pu glisser : chacun réapprend le sien via `Welcome`.
    }

    fn tell_lobby(&self, code: &str, out: &mut Outbox) {
        let Some(room) = self.rooms.get(code) else { return };
        let lobby = Lobby {
            code: code.to_string(),
            host: room.host,
            seats: room.chairs.iter().map(|c| Seat { name: c.name.clone(), bot: c.bot, online: c.bot || c.conn.is_some() }).collect(),
            started: room.game.is_some(),
            urls: self.urls.clone(),
        };
        for (seat, chair) in room.chairs.iter().enumerate() {
            if let Some(c) = chair.conn {
                if room.game.is_none() {
                    out.push((c, ServerMsg::Welcome { code: code.to_string(), token: chair.token.clone(), seat }));
                }
                out.push((c, ServerMsg::Lobby(lobby.clone())));
            }
        }
    }

    /// Chaque siège reçoit sa propre vue : les secrets des autres ne partent jamais.
    fn tell_state(&self, code: &str, events: &[Event], out: &mut Outbox) {
        let room = &self.rooms[code];
        let Some(game) = &room.game else { return };
        for (seat, chair) in room.chairs.iter().enumerate() {
            if let Some(c) = chair.conn {
                let events = events.iter().map(|e| e.seen_by(Some(seat))).collect();
                out.push((c, ServerMsg::State { view: Box::new(game.view(Some(seat))), events }));
            }
        }
    }

    fn fresh_code(&mut self) -> String {
        // Sans I, O, 0 ni 1 : le code se dicte à voix haute sans erreur.
        const LETTERS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ";
        loop {
            let mut n = (self.entropy)();
            let code: String = (0..4)
                .map(|_| {
                    let c = LETTERS[(n % LETTERS.len() as u64) as usize] as char;
                    n /= LETTERS.len() as u64;
                    c
                })
                .collect();
            if !self.rooms.contains_key(&code) {
                return code;
            }
        }
    }

    fn token(&mut self) -> String {
        format!("{:016x}{:016x}", (self.entropy)(), (self.entropy)())
    }
}

impl Room {
    /// Laisse aux animations le temps de se jouer avant le prochain coup de bot.
    fn pace(&mut self, events: &[Event], now: f64) {
        let wait: f64 = events
            .iter()
            .map(|e| match e {
                Event::Rolled(..) => 2.9,
                Event::PlayedOmen { .. } => 3.0,
                Event::AshMoved { .. } => 1.5,
                Event::Offered { .. } => {
                    self.offer_since = now;
                    1.0
                }
                Event::BuiltPost { .. } | Event::BuiltCitadel { .. } | Event::BuiltBridge { .. } | Event::Traded { .. } => 1.1,
                _ => 0.7,
            })
            .fold(0.7, f64::max);
        self.bots_wait_until = now + wait;
    }

    fn bot_move(&mut self, now: f64) -> Option<Vec<Event>> {
        if now < self.bots_wait_until || !self.chairs.iter().any(|c| c.conn.is_some()) {
            return None;
        }
        let game = self.game.as_ref()?;
        let n = self.chairs.len();
        let played_by_machine = |p: usize| {
            let c = &self.chairs[p];
            c.bot || (c.conn.is_none() && now - c.gone_since > STAND_IN_AFTER)
        };
        // Les réponses des autres d'abord, puis le joueur actif.
        for k in 1..=n {
            let p = (game.active + k) % n;
            if !played_by_machine(p) {
                continue;
            }
            if p == game.active && game.phase == Phase::Main {
                let undecided = game.offer.as_ref().is_some_and(|o| o.answers.iter().any(|a| *a == Answer::Pending));
                if undecided && now - self.offer_since < OFFER_PATIENCE {
                    continue;
                }
            }
            let Some(action) = bot::decide(&game.view(Some(p))) else { continue };
            let events = match self.game.as_mut().unwrap().play(p, action) {
                Ok(ev) => ev,
                // Filet de sécurité : un bot indécis passe son tour plutôt que de bloquer la table.
                Err(_) => self.game.as_mut().unwrap().play(p, Action::EndTurn).unwrap_or_default(),
            };
            self.pace(&events, now);
            return Some(events);
        }
        None
    }
}

fn clean(s: &str, max: usize) -> Option<String> {
    let s: String = s.chars().filter(|c| !c.is_control()).take(max).collect();
    let s = s.trim().to_string();
    (!s.is_empty()).then_some(s)
}

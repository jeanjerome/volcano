//! État du client : ce qu'on voit, ce qu'on tient à la souris, ce qui s'anime.
use crate::{fauna::Fauna, gl::*, lang::{self, t, tr}, link::Link, math::*, mesh::rgb, models, models::Face, sound::Sound, ui};
use application::{ClientMsg, Lobby, ServerMsg};
use domain::*;
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{HtmlCanvasElement, HtmlInputElement};

pub const CLANS: [(u32, &str); 4] = [(0xe03a1e, "Rouge"), (0xf7b41c, "Safran"), (0x2f6df6, "Azur"), (0xf06ec0, "Hibiscus")];
pub fn clan(p: usize) -> [f32; 3] {
    rgb(CLANS[p % 4].0)
}

/// Zones couvertes par l'interface, en pixels.
pub const LEFT: f32 = 250.0;
pub const RIGHT: f32 = 290.0;
/// Marge de droite quand le panneau est replié.
pub const FOLDED: f32 = 12.0;
pub const BOTTOM: f32 = 222.0;

/// Ordre des piles de ressources dans la main, de gauche à droite : bambou et nacre, qui
/// font une passerelle, viennent d'abord, côte à côte.
pub const HAND: [Res; 5] = [Res::Bamboo, Res::Pearl, Res::Coral, Res::Taro, Res::Obsidian];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Bridge,
    Post,
    Citadel,
    Ash,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Slot {
    Good(usize),
    Omen(usize),
}

#[derive(Clone, PartialEq, Debug)]
pub enum Dialog {
    None,
    Rules,
    Trade { give: Goods, want: Goods, counter: bool },
    Discard(Goods),
    Victim(usize, Vec<usize>),
    /// Présage choisi dans la main, avec les ressources déjà désignées.
    Omen(Omen, bool, Vec<Res>),
    Leave,
    /// Résultats masqués pour regarder le plateau final.
    Board,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Screen {
    Home,
    Lobby,
    Game,
}

/// Une ligne du journal, mise en mots à l'affichage : elle suit un changement de langue.
pub enum Entry {
    Event(Event),
    Said(usize, String),
    Lost(String),
    Back(String),
    Left(String),
}

pub struct Flight {
    /// `None` : on ne voit que le dos.
    pub face: Option<Face>,
    pub from: V3,
    pub to: V3,
    pub start: f64,
    pub len: f64,
    pub size: (f32, f32),
    /// Ressource attendue dans ma main à l'arrivée.
    pub mine: Option<usize>,
}

pub struct Throw {
    pub faces: (u8, u8),
    pub start: f64,
    pub spin: f32,
}
pub const THROW: f64 = 2.3;

pub struct Show {
    pub face: Face,
    pub from: V3,
    pub start: f64,
    pub caption: String,
}
pub const SHOW: f64 = 2.9;

pub struct Spark {
    pub p: V3,
    pub v: V3,
    pub born: f64,
    pub life: f32,
    pub size: f32,
    pub col: [f32; 3],
    pub light: f32,
    pub fall: f32,
    pub screen: bool,
}

pub struct Camera {
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub aim: V3,
    /// Valeurs visées ; l'image les rejoint en douceur.
    pub goal: (f32, f32, f32),
}

pub struct App {
    pub r: Renderer,
    pub link: Link,
    pub inbox: VecDeque<ServerMsg>,
    pub sound: Sound,
    pub now: f64,
    pub dt: f32,
    pub screen: Screen,
    pub seat: usize,
    pub code: String,
    pub token: String,
    pub lobby: Option<Lobby>,
    pub view: Option<View>,
    /// Forme de l'archipel affiché, celui de la partie ou celui de l'accueil.
    pub topo: Arc<Topology>,
    pub notice: Option<(String, f64)>,
    pub log: Vec<Entry>,
    pub dialog: Dialog,
    pub tool: Option<Tool>,
    pub hover: Option<usize>,
    pub card_hover: Option<Slot>,
    pub lift: HashMap<(u8, usize), f32>,
    pub mouse: (f32, f32),
    pub cam: Camera,
    pub vp: M4,
    pub eye: V3,
    pub busy_until: f64,
    pub flights: Vec<Flight>,
    pub throw: Option<Throw>,
    pub show: Option<Show>,
    pub sparks: Vec<Spark>,
    pub fauna: Fauna,
    pub born: HashMap<(Tool2, usize), f64>,
    pub pulses: Vec<(usize, f64)>,
    pub ash_move: Option<(V3, f64)>,
    pub cache: HashMap<&'static str, String>,
    /// Panneau latéral déplié, et ce qu'il montre.
    pub panel: bool,
    pub journal: bool,
    pub tally: bool,
    /// Un message d'un joueur est arrivé pendant que le journal était caché.
    pub unread: bool,
    /// Marge de droite du moment ; elle glisse quand le panneau se plie.
    pub right: f32,
    pub has_server: bool,
    pub solo: bool,
    staged: bool,
    drag: Option<(f32, f32, bool)>,
    retry_at: f64,
    last_beat: f64,
    dirty: bool,
    was_busy: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tool2 {
    Edge,
    Node,
}

fn store() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}
/// Un réglage enregistré ; ceux gardés sous l'ancien nom du jeu, Fumerolles, restent lus.
pub fn recall(k: &str) -> String {
    let s = store();
    ["volcano", "fumerolles"].iter().find_map(|p| s.as_ref()?.get_item(&format!("{p}.{k}")).ok().flatten()).unwrap_or_default()
}
fn keep(k: &str, v: &str) {
    if let Some(s) = store() {
        let _ = s.set_item(&format!("volcano.{k}"), v);
    }
}
pub fn field(id: &str) -> String {
    web_sys::window()
        .unwrap()
        .document()
        .unwrap()
        .get_element_by_id(id)
        .and_then(|e| e.dyn_into::<HtmlInputElement>().ok())
        .map(|e| e.value())
        .unwrap_or_default()
}

impl App {
    pub fn new(canvas: HtmlCanvasElement) -> Result<Self, JsValue> {
        let mut r = Renderer::new(canvas)?;
        let demo = Game::new(4, crate::link::random());
        let topo = demo.table.topology().clone();
        r.set(Model::Board, &models::board(&demo.table));
        r.coast(&topo)?;
        let win = web_sys::window().unwrap();
        let has_server = win.location().protocol().unwrap_or_default().starts_with("http")
            && js_sys::Reflect::get(&win, &"VOLCANO_SOLO".into()).map(|v| v.is_falsy()).unwrap_or(true);
        let panel = recall("panneau") != "0";
        let mut app = App {
            r,
            link: Link::None,
            inbox: VecDeque::new(),
            sound: Sound::new(recall("muet") != "1"),
            now: 0.0,
            dt: 0.016,
            screen: Screen::Home,
            seat: 0,
            code: recall("code"),
            token: recall("jeton"),
            lobby: None,
            view: Some(demo.view(None)),
            topo,
            notice: None,
            log: vec![],
            dialog: Dialog::None,
            tool: None,
            hover: None,
            card_hover: None,
            lift: HashMap::new(),
            mouse: (-1.0, -1.0),
            cam: Camera { yaw: 0.5, pitch: 0.72, zoom: 1.0, aim: V3(0., 0.1, 0.), goal: (0.5, 0.72, 1.0) },
            vp: M4::ID,
            eye: V3(0., 0., 0.),
            busy_until: 0.0,
            flights: vec![],
            throw: None,
            show: None,
            sparks: vec![],
            fauna: Fauna::default(),
            born: HashMap::new(),
            pulses: vec![],
            ash_move: None,
            cache: HashMap::new(),
            panel,
            journal: recall("journal") != "0",
            tally: recall("tirages") == "1",
            unread: false,
            right: if panel { RIGHT } else { FOLDED },
            has_server,
            solo: false,
            staged: false,
            drag: None,
            retry_at: 0.0,
            last_beat: 0.0,
            dirty: true,
            was_busy: false,
        };
        // Un rechargement de page en pleine partie ramène directement à la table.
        if has_server && !app.token.is_empty() {
            app.resume();
        }
        Ok(app)
    }

    fn resume(&mut self) {
        self.link = Link::connect();
        let (code, token) = (self.code.clone(), self.token.clone());
        self.send(ClientMsg::Resume { code, token });
    }

    pub fn send(&mut self, m: ClientMsg) {
        let got = self.link.send(m, self.now);
        self.inbox.extend(got);
    }
    pub fn play(&mut self, a: Action) {
        self.send(ClientMsg::Play(a));
    }
    pub fn say(&mut self, text: impl Into<String>) {
        self.notice = Some((text.into(), self.now + 3.6));
        self.dirty = true;
    }
    pub fn connected(&mut self) {
        self.dirty = true;
    }
    pub fn cut_off(&mut self) {
        if self.token.is_empty() || self.screen == Screen::Home {
            if self.screen != Screen::Home || self.token.is_empty() {
                self.say(t("Le serveur ne répond pas.", "The server isn't responding."));
            }
            return;
        }
        self.retry_at = self.now + 1.5;
        self.dirty = true;
    }
    pub fn offline(&self) -> bool {
        !self.solo && matches!(self.link, Link::None | Link::Net { open: false, .. })
    }

    pub fn name_of(&self, p: usize) -> String {
        self.lobby.as_ref().and_then(|l| l.seats.get(p)).map_or("?".into(), |s| {
            ui::esc(match s.name.as_str() {
                n if s.bot => lang::bot(n),
                "Toi" | "You" if self.solo => t("Toi", "You"),
                n => n,
            })
        })
    }

    // ——— Boucle principale ———

    pub fn background_beat(&mut self) {
        let t = web_sys::window().unwrap().performance().unwrap().now() / 1000.0;
        if t - self.last_beat > 0.9 {
            self.step(t);
        }
    }

    pub fn frame(&mut self, t: f64) {
        self.step(t);
        self.sound.warm();
        self.swim();
        let f = crate::scene::compose(self);
        self.r.render(&f);
    }

    fn step(&mut self, t: f64) {
        self.dt = ((t - self.now) as f32).clamp(0.0, 0.1);
        self.now = t;
        self.last_beat = t;
        let got = self.link.tick(t);
        self.inbox.extend(got);
        if matches!(self.link, Link::None) && self.retry_at > 0.0 && t > self.retry_at {
            self.retry_at = 0.0;
            self.resume();
        }
        self.pump();
        if self.notice.as_ref().is_some_and(|n| t > n.1) {
            self.notice = None;
            self.dirty = true;
        }
        let landed = self.flights.iter().any(|f| f.mine.is_some() && t >= f.start + f.len);
        self.flights.retain(|f| t < f.start + f.len);
        self.dirty |= landed;
        if self.show.as_ref().is_some_and(|s| t > s.start + SHOW) {
            self.show = None;
            self.dirty = true;
        }
        if self.throw.as_ref().is_some_and(|s| t > s.start + THROW + 0.5) {
            self.throw = None;
            self.dirty = true;
        }
        let edge = if self.panel { RIGHT } else { FOLDED };
        if self.right != edge {
            self.right += (edge - self.right) * (1.0 - (-14.0 * self.dt).exp());
            if (edge - self.right).abs() < 0.5 {
                self.right = edge;
            }
            self.dirty = true;
        }
        // Certaines zones attendent la fin d'une animation : on les redessine à ce moment-là.
        let busy = t < self.busy_until;
        self.dirty |= self.was_busy && !busy;
        self.was_busy = busy;
        self.sparks.retain(|s| t < s.born + s.life as f64);
        self.pulses.retain(|p| t < p.1 + 2.2);
        if std::mem::take(&mut self.dirty) {
            ui::refresh(self);
        }
    }

    /// Traite les messages dans l'ordre, en laissant chaque animation se finir.
    fn pump(&mut self) {
        // Trop de retard (onglet caché) : on rattrape sans animer.
        while self.inbox.len() > 12 {
            let m = self.inbox.pop_front().unwrap();
            self.receive(m, false);
        }
        while self.now >= self.busy_until {
            let Some(m) = self.inbox.pop_front() else { return };
            if let ServerMsg::State { events, .. } = &m {
                if !std::mem::take(&mut self.staged) && self.stage(&events.clone()) {
                    self.staged = true;
                    self.inbox.push_front(m);
                    return;
                }
            }
            self.receive(m, true);
        }
    }

    /// Joue d'abord ce qui doit précéder le résultat : dés et présages.
    fn stage(&mut self, events: &[Event]) -> bool {
        for e in events {
            match *e {
                Event::Rolled(_, a, b) => {
                    self.throw = Some(Throw { faces: (a, b), start: self.now, spin: js_sys::Math::random() as f32 });
                    self.sound.dice();
                    self.busy_until = self.now + THROW - 0.7;
                    return true;
                }
                Event::PlayedOmen { who, omen } => {
                    let (name, title, text) = (self.name_of(who), ui::omen_name(omen), ui::omen_text(omen));
                    let caption = tr!("<b>{name}</b> joue <b>{title}</b><span>{text}</span>", "<b>{name}</b> plays <b>{title}</b><span>{text}</span>");
                    self.show = Some(Show { face: Face::Omen(omen), from: self.seat_px(who), start: self.now, caption });
                    self.sound.omen();
                    self.busy_until = self.now + SHOW - 0.5;
                    self.dirty = true;
                    return true;
                }
                _ => {}
            }
        }
        false
    }

    fn receive(&mut self, m: ServerMsg, animate: bool) {
        self.dirty = true;
        match m {
            ServerMsg::Welcome { code, token, seat } => {
                self.seat = seat;
                if !self.solo {
                    keep("code", &code);
                    keep("jeton", &token);
                }
                (self.code, self.token) = (code, token);
                if self.screen == Screen::Home {
                    self.screen = Screen::Lobby;
                    self.log.clear();
                }
            }
            ServerMsg::Lobby(l) => {
                if let Some(old) = &self.lobby {
                    if self.screen == Screen::Game {
                        for (a, b) in old.seats.iter().zip(&l.seats) {
                            if a.online && !b.online {
                                self.log.push(Entry::Lost(a.name.clone()));
                            } else if !a.online && b.online && !b.bot {
                                self.log.push(Entry::Back(a.name.clone()));
                            } else if !a.bot && b.bot {
                                self.log.push(Entry::Left(a.name.clone()));
                            }
                        }
                    }
                }
                self.lobby = Some(l);
            }
            ServerMsg::State { view, events } => self.advance(*view, &events, animate),
            ServerMsg::Said { seat, text } => {
                self.log.push(Entry::Said(seat, text));
                if seat != self.seat {
                    self.sound.card(0);
                    self.unread = !(self.panel && self.journal);
                }
            }
            ServerMsg::Refused(why) => {
                self.sound.no();
                self.say(lang::why(why));
            }
            ServerMsg::Gone(why) => {
                self.go_home();
                self.say(lang::why(why));
            }
        }
    }

    fn go_home(&mut self) {
        self.link.close();
        if !self.solo {
            keep("code", "");
            keep("jeton", "");
        }
        self.token.clear();
        self.code.clear();
        self.solo = false;
        self.screen = Screen::Home;
        self.lobby = None;
        self.dialog = Dialog::None;
        self.tool = None;
        self.retry_at = 0.0;
        self.inbox.clear();
        self.busy_until = 0.0;
        self.staged = false;
        self.unread = false;
        self.flights.clear();
        self.cam.goal = (self.cam.yaw, 0.72, 1.0);
        self.dirty = true;
    }

    fn advance(&mut self, view: View, events: &[Event], animate: bool) {
        let fresh = self.screen != Screen::Game || self.view.as_ref().is_none_or(|v| v.table.tiles != view.table.tiles || v.table.topology() != view.table.topology());
        if fresh {
            self.r.set(Model::Board, &models::board(&view.table));
            self.topo = view.table.topology().clone();
            let _ = self.r.coast(&self.topo);
            self.born.clear();
            self.fauna = Fauna::default();
            self.flights.clear();
            self.log.clear();
            self.dialog = Dialog::None;
            self.screen = Screen::Game;
            // Un tour complet, même plusieurs fois l'orbite de l'accueil, ramène face au plateau.
            self.cam.yaw = self.cam.yaw.rem_euclid(std::f32::consts::TAU) - std::f32::consts::TAU;
            self.cam.goal = (0.0, 0.88, 1.0);
        }
        let was_mine = self.view.as_ref().is_some_and(|v| v.my_turn()) && !fresh;
        let old_ash = self.view.as_ref().and_then(|v| v.table.ash);
        self.view = Some(view);
        for (k, e) in events.iter().enumerate() {
            if !matches!(e, Event::TurnStarted(_) | Event::Embers { .. } | Event::Offered { .. }) {
                self.log.push(Entry::Event(*e));
            }
            if animate {
                self.animate(e, k, old_ash);
            }
        }
        if self.log.len() > 120 {
            self.log.drain(..self.log.len() - 120);
        }
        let v = self.view.as_ref().unwrap();
        let mine = v.my_turn();
        if mine && !was_mine && animate {
            self.sound.turn();
        }
        // Les étapes imposées choisissent l'outil et la fenêtre à la place du joueur.
        let owes = v.players[self.seat].owes;
        let forced = if !mine {
            None
        } else {
            match v.phase {
                Phase::SetupPost => Some(Tool::Post),
                Phase::SetupBridge(_) => Some(Tool::Bridge),
                Phase::Ash { .. } => Some(Tool::Ash),
                Phase::Main if v.free_bridges > 0 => Some(Tool::Bridge),
                _ => None,
            }
        };
        let done = events.iter().any(|e| matches!(e, Event::BuiltBridge { .. } | Event::BuiltPost { .. } | Event::BuiltCitadel { .. }));
        if forced.is_some() || !mine || v.phase != Phase::Main || done {
            self.tool = forced;
        }
        self.dialog = match (&self.dialog, v.phase) {
            (Dialog::Discard(g), Phase::Discard) if owes > 0 => Dialog::Discard(*g),
            (_, Phase::Discard) if owes > 0 => Dialog::Discard(Goods::default()),
            (Dialog::Discard(_), _) => Dialog::None,
            (Dialog::Victim(..), p) if !matches!(p, Phase::Ash { .. }) || !mine => Dialog::None,
            (Dialog::Trade { counter: true, .. }, _) if v.offer.is_none() || mine => Dialog::None,
            (Dialog::Trade { counter: false, .. } | Dialog::Omen(_, true, _), _) if !mine => Dialog::None,
            (Dialog::Trade { counter: false, .. }, _) if v.offer.is_some() => Dialog::None,
            (d, _) => d.clone(),
        };
        self.hover = None;
    }

    fn animate(&mut self, e: &Event, k: usize, old_ash: Option<usize>) {
        let now = self.now;
        let wait = |a: &mut App, s: f64| a.busy_until = a.busy_until.max(now + s);
        match *e {
            Event::Produced { who, tile, res, n } => {
                let from = self.project(models::tile_pos(&self.topo, tile) + V3(0., 0.3, 0.));
                for i in 0..n {
                    self.fly(Some(Face::Good(res)), from, who, k as f64 * 0.1 + i as f64 * 0.12, Some(res));
                }
                self.pulses.push((tile, now));
                self.sound.card(k);
                wait(self, 1.0);
            }
            Event::Gained { who, res, n } => {
                for i in 0..n {
                    self.fly(Some(Face::Good(res)), self.bank_px(), who, i as f64 * 0.15, Some(res));
                }
            }
            Event::EmbersSpent { who, res } => {
                let from = self.project(models::crater(&self.topo));
                self.fly(Some(Face::Good(res)), from, who, 0.0, Some(res));
                self.burst(models::crater(&self.topo), 24, false);
                self.sound.card(0);
            }
            Event::BankTrade { who, give, n, want } => {
                for i in 0..n {
                    self.fly_px(Some(Face::Good(give)), self.seat_px(who), self.bank_px(), i as f64 * 0.07);
                }
                self.fly(Some(Face::Good(want)), self.bank_px(), who, 0.5, Some(want));
                self.sound.card(0);
            }
            Event::Stolen { by, from, res } => {
                let a = self.seat_px(from);
                self.fly(res.map(Face::Good), a, by, 0.3, res);
                self.sound.card(1);
                wait(self, 1.0);
            }
            Event::Tribute { by, from, res, n } => {
                for i in 0..n {
                    self.fly(Some(Face::Good(res)), self.seat_px(from), by, i as f64 * 0.12, Some(res));
                }
                wait(self, 0.8);
            }
            Event::Traded { a, b, a_gave, b_gave } => {
                for (from, to, g) in [(a, b, a_gave), (b, a, b_gave)] {
                    let mut i = 0.0;
                    for r in HAND {
                        for _ in 0..g.get(r) {
                            self.fly(Some(Face::Good(r)), self.seat_px(from), to, i, Some(r));
                            i += 0.1;
                        }
                    }
                }
                self.sound.card(0);
                wait(self, 0.8);
            }
            Event::Discarded { who, n } => {
                let to = self.project(models::crater(&self.topo));
                for i in 0..n {
                    self.fly_px(None, self.seat_px(who), to, i as f64 * 0.08);
                }
            }
            Event::BoughtOmen { who, omen } => {
                self.fly(omen.map(Face::Omen), self.bank_px(), who, 0.0, None);
                self.sound.chime();
                wait(self, 0.8);
            }
            Event::BuiltBridge { edge, .. } => {
                self.born.insert((Tool2::Edge, edge), now);
                self.sound.bridge();
                wait(self, 0.5);
            }
            Event::BuiltPost { node, .. } | Event::BuiltCitadel { node, .. } => {
                self.born.insert((Tool2::Node, node), now);
                let p = models::node_pos(&self.topo, node);
                self.dust(p);
                if matches!(e, Event::BuiltCitadel { .. }) {
                    self.sound.citadel();
                } else {
                    self.sound.post();
                }
                wait(self, 0.6);
            }
            Event::Eruption => {
                self.burst(models::crater(&self.topo), 130, true);
                self.sound.eruption();
                wait(self, 1.1);
            }
            Event::AshMoved { .. } => {
                let from = old_ash.map_or(models::crater(&self.topo), |t| models::tile_pos(&self.topo, t));
                self.ash_move = Some((from, now));
                wait(self, 0.8);
            }
            Event::AshSettled { tile } => {
                self.pulses.push((tile, now));
                self.dust(models::tile_pos(&self.topo, tile));
            }
            Event::Won(_) => {
                self.burst(models::crater(&self.topo), 260, true);
                self.sound.win();
                wait(self, 1.5);
            }
            _ => {}
        }
    }

    // ——— Particules et cartes volantes ———

    fn fly(&mut self, face: Option<Face>, from: V3, who: usize, delay: f64, res: Option<Res>) {
        let mine = who == self.seat;
        let to = match (mine, face) {
            (true, Some(Face::Good(r))) => self.slot_px(Slot::Good(r as usize)),
            (true, _) => self.slot_px(Slot::Omen(self.view.as_ref().map_or(0, |v| v.omens.len().saturating_sub(1)))),
            _ => self.seat_px(who),
        };
        self.flights.push(Flight {
            face,
            from,
            to,
            start: self.now + delay,
            len: if mine { 1.05 } else { 0.85 },
            size: (0.3, if mine { 1.0 } else { 0.3 }),
            mine: if mine { res.map(|r| r as usize) } else { None },
        });
    }
    fn fly_px(&mut self, face: Option<Face>, from: V3, to: V3, delay: f64) {
        self.flights.push(Flight { face, from, to, start: self.now + delay, len: 0.8, size: (0.6, 0.12), mine: None });
    }

    fn burst(&mut self, at: V3, n: usize, big: bool) {
        let r = || js_sys::Math::random() as f32;
        for _ in 0..n {
            let (a, s) = (r() * 6.283, 0.3 + r() * if big { 1.5 } else { 0.6 });
            self.sparks.push(Spark {
                p: at,
                v: V3(a.cos() * s, 2.2 + r() * if big { 3.6 } else { 1.0 }, a.sin() * s),
                born: self.now + r() as f64 * if big { 0.7 } else { 0.2 },
                life: 1.0 + r() * 1.2,
                size: 0.035 + 0.05 * r(),
                col: if r() < 0.5 { [2.2, 0.75, 0.15] } else { [2.2, 1.3, 0.35] },
                light: 1.0,
                fall: 4.2,
                screen: false,
            });
        }
        if big {
            for _ in 0..26 {
                let a = r() * 6.283;
                self.sparks.push(Spark {
                    p: at,
                    v: V3(a.cos() * 0.35, 1.0 + r() * 1.1, a.sin() * 0.35),
                    born: self.now + r() as f64 * 0.8,
                    life: 2.0 + r(),
                    size: 0.3 + 0.35 * r(),
                    col: [0.16, 0.13, 0.14],
                    light: 0.0,
                    fall: 0.0,
                    screen: false,
                });
            }
        }
    }

    fn dust(&mut self, at: V3) {
        for i in 0..14 {
            let a = i as f32 * 0.449;
            self.sparks.push(Spark {
                p: at,
                v: V3(a.cos() * 0.7, 0.25, a.sin() * 0.7),
                born: self.now + 0.2,
                life: 0.7,
                size: 0.11,
                col: [0.86, 0.78, 0.66],
                light: 0.0,
                fall: 0.0,
                screen: false,
            });
        }
    }

    // ——— Repères à l'écran (pixels, origine au centre, y vers le haut) ———

    /// Bords de l'écran occupés par l'interface : gauche, droite, bas.
    pub fn margins(&self) -> (f32, f32, f32) {
        match self.screen {
            Screen::Home | Screen::Lobby => (470.0f32.min(self.r.size.0 * 0.5), 0.0, 0.0),
            Screen::Game => (LEFT, self.right, BOTTOM),
        }
    }

    pub fn project(&self, p: V3) -> V3 {
        let q = self.vp.apply(p);
        V3(q[0] / q[3] * self.r.size.0 / 2., q[1] / q[3] * self.r.size.1 / 2., 0.)
    }
    pub fn free_center(&self) -> V3 {
        V3((LEFT - self.right) / 2., BOTTOM / 2., 0.)
    }
    fn bank_px(&self) -> V3 {
        V3(self.free_center().0, self.r.size.1 / 2. + 90., 0.)
    }
    pub fn seat_px(&self, p: usize) -> V3 {
        if p == self.seat && self.screen == Screen::Game {
            return self.slot_px(Slot::Good(HAND[2] as usize));
        }
        let doc = web_sys::window().unwrap().document().unwrap();
        doc.get_element_by_id(&format!("clan{p}")).map_or(self.free_center(), |e| {
            let r = e.get_bounding_client_rect();
            V3((r.x() + r.width() / 2.) as f32 - self.r.size.0 / 2., self.r.size.1 / 2. - (r.y() + r.height() / 2.) as f32, 0.)
        })
    }

    pub fn slots(&self) -> Vec<Slot> {
        let n = self.view.as_ref().map_or(0, |v| v.omens.len());
        HAND.iter().map(|&r| Slot::Good(r as usize)).chain((0..n).map(Slot::Omen)).collect()
    }
    pub fn slot_px(&self, s: Slot) -> V3 {
        let n = self.view.as_ref().map_or(0, |v| v.omens.len()) as f32;
        let room = (self.r.size.0 - LEFT - self.right - 20.0).max(560.0);
        let gap = 110.0f32.min(room / 5.2);
        let tight = if n > 0. { ((room - 5. * gap - 26.) / n).clamp(26., 84.) } else { 0. };
        let width = 5. * gap + if n > 0. { 26. + (n - 1.) * tight + gap } else { 0. };
        let x0 = self.free_center().0 - width / 2. + gap / 2.;
        let y = -self.r.size.1 / 2. + 80.;
        match s {
            Slot::Good(i) => {
                let rank = HAND.iter().position(|&r| r as usize == i).unwrap_or(i);
                V3(x0 + rank as f32 * gap, y, 0.)
            }
            Slot::Omen(i) => V3(x0 + 5. * gap + 26. + i as f32 * tight, y, i as f32 * 6.),
        }
    }
    fn slot_at(&self, x: f32, y: f32) -> Option<Slot> {
        if self.screen != Screen::Game {
            return None;
        }
        let (px, py) = (x - self.r.size.0 / 2., self.r.size.1 / 2. - y);
        self.slots().into_iter().rev().find(|&s| {
            let c = self.slot_px(s);
            (px - c.0).abs() < models::CARD.0 / 2. && (py - c.1).abs() < models::CARD.1 / 2.
        })
    }

    // ——— Souris ———

    fn on_table(&self, x: f32, y: f32) -> Option<V3> {
        // Rayon de l'œil vers le plan des chemins.
        let (nx, ny) = (x / self.r.size.0 * 2. - 1., 1. - y / self.r.size.1 * 2.);
        let m = &self.vp.0;
        // Résout vp·(X, h, Z) = (nx·w, ny·w, ·, w) pour X et Z.
        let h = 0.12;
        let row = |l: usize| (m[l], m[4 + l] * h + m[12 + l], m[8 + l]);
        let (a, b, c) = (row(0), row(1), row(3));
        let (a1, k1, c1) = (a.0 - nx * c.0, a.1 - nx * c.1, a.2 - nx * c.2);
        let (a2, k2, c2) = (b.0 - ny * c.0, b.1 - ny * c.1, b.2 - ny * c.2);
        let det = a1 * c2 - a2 * c1;
        (det.abs() > 1e-6).then(|| V3((-k1 * c2 + k2 * c1) / det, h, (-a1 * k2 + a2 * k1) / det))
    }

    pub fn spots(&self) -> Vec<usize> {
        let (Some(v), Some(tool)) = (&self.view, self.tool) else { return vec![] };
        if self.screen != Screen::Game || self.offline() {
            return vec![];
        }
        let t = &v.table;
        match (tool, v.phase) {
            (Tool::Post, Phase::SetupPost) => (0..t.buildings.len()).filter(|&n| t.is_open(n)).collect(),
            (Tool::Bridge, Phase::SetupBridge(n)) => t.topology().nodes[n].edges.iter().copied().filter(|&e| t.bridges[e].is_none()).collect(),
            (Tool::Post, _) => t.post_spots(self.seat),
            (Tool::Bridge, _) => t.bridge_spots(self.seat),
            (Tool::Citadel, _) => t.citadel_spots(self.seat),
            (Tool::Ash, _) => t.ash_spots(),
        }
    }
    pub fn spot_pos(&self, s: usize) -> V3 {
        match self.tool {
            Some(Tool::Bridge) => models::edge_pos(&self.topo, s).0,
            Some(Tool::Ash) => models::tile_pos(&self.topo, s),
            _ => models::node_pos(&self.topo, s),
        }
    }

    pub fn point(&mut self, x: f32, y: f32) {
        if let Some((ox, oy, moved)) = self.drag {
            let (dx, dy) = (x - self.mouse.0, y - self.mouse.1);
            let far = (x - ox).abs() + (y - oy).abs() > 6.0;
            if far || moved {
                self.cam.goal.0 -= dx * 0.006;
                self.cam.goal.1 = (self.cam.goal.1 + dy * 0.005).clamp(0.5, 1.45);
                self.drag = Some((ox, oy, true));
            }
        }
        self.mouse = (x, y);
        self.card_hover = self.slot_at(x, y);
        self.hover = if self.card_hover.is_some() || self.drag.is_some_and(|d| d.2) {
            None
        } else {
            let reach = if self.tool == Some(Tool::Ash) { 0.9 } else { 0.5 };
            self.on_table(x, y).and_then(|p| {
                let gap = |s: &usize| {
                    let q = self.spot_pos(*s);
                    ((p.0 - q.0).powi(2) + (p.2 - q.2).powi(2)).sqrt()
                };
                self.spots().into_iter().min_by(|a, b| gap(a).total_cmp(&gap(b))).filter(|s| gap(s) < reach)
            })
        };
        let hand = self.hover.is_some() || matches!(self.card_hover, Some(Slot::Omen(_)));
        let body = web_sys::window().unwrap().document().unwrap().get_element_by_id("sea").unwrap();
        let _ = body.set_attribute("class", if hand { "hand" } else { "" });
    }
    pub fn press(&mut self, x: f32, y: f32) {
        self.point(x, y);
        self.drag = Some((x, y, false));
    }
    pub fn release(&mut self, x: f32, y: f32) {
        let moved = self.drag.take().is_some_and(|d| d.2);
        self.point(x, y);
        if moved {
            return;
        }
        if let Some(Slot::Omen(i)) = self.card_hover {
            let (omen, ready) = self.view.as_ref().unwrap().omens[i];
            self.dialog = Dialog::Omen(omen, ready, vec![]);
            self.dirty = true;
        } else if let Some(s) = self.hover {
            match self.tool {
                Some(Tool::Bridge) => self.play(Action::Bridge(s)),
                Some(Tool::Post) => self.play(Action::Post(s)),
                Some(Tool::Citadel) => self.play(Action::Citadel(s)),
                Some(Tool::Ash) => {
                    let who = self.view.as_ref().unwrap().victims(s);
                    if who.len() > 1 {
                        self.dialog = Dialog::Victim(s, who);
                        self.dirty = true;
                    } else {
                        self.play(Action::MoveAsh { tile: s, victim: None });
                    }
                }
                None => {}
            }
        }
    }
    pub fn leave(&mut self) {
        self.card_hover = None;
        self.hover = None;
        self.mouse = (-1.0, -1.0);
    }
    pub fn zoom(&mut self, d: f32) {
        self.cam.goal.2 = (self.cam.goal.2 * (d * 0.0011).exp()).clamp(0.45, 1.5);
    }

    // ——— Boutons ———

    pub fn command(&mut self, cmd: &str) {
        self.dirty = true;
        let mut it = cmd.split(':');
        let (verb, args): (&str, Vec<usize>) = (it.next().unwrap(), it.filter_map(|a| a.parse().ok()).collect());
        let arg = args.first().copied().unwrap_or(0);
        let name = || {
            let n = field("nom").trim().to_string();
            keep("nom", &n);
            n
        };
        match verb {
            "solo" => {
                let name = name();
                self.link = Link::solo();
                self.solo = true;
                self.send(ClientMsg::Create { name: if name.is_empty() { t("Toi", "You").into() } else { name } });
                for _ in 0..arg.clamp(1, 3) {
                    self.send(ClientMsg::AddBot);
                }
                self.send(ClientMsg::Start);
            }
            "create" | "join" => {
                let name = name();
                if name.is_empty() {
                    self.say(t("Écris d'abord ton prénom.", "Enter your name first."));
                    return;
                }
                if matches!(self.link, Link::None | Link::Solo(_)) {
                    self.link = Link::connect();
                }
                self.solo = false;
                self.send(if verb == "create" { ClientMsg::Create { name } } else { ClientMsg::Join { code: field("code"), name } });
            }
            "bot" => self.send(ClientMsg::AddBot),
            "kick" => self.send(ClientMsg::Kick(arg)),
            "start" => self.send(ClientMsg::Start),
            "again" => self.send(ClientMsg::Rematch),
            "leave" => self.dialog = Dialog::Leave,
            "quit" => {
                self.send(ClientMsg::Leave);
                self.go_home();
            }
            "rules" => self.dialog = Dialog::Rules,
            "board" => self.dialog = Dialog::Board,
            "results" => self.dialog = Dialog::None,
            "mute" => {
                self.sound.toggle();
                keep("muet", if self.sound.on() { "0" } else { "1" });
            }
            "panel" | "journal" | "tally" => {
                let (on, key) = match verb {
                    "panel" => (&mut self.panel, "panneau"),
                    "journal" => (&mut self.journal, "journal"),
                    _ => (&mut self.tally, "tirages"),
                };
                *on = !*on;
                keep(key, if *on { "1" } else { "0" });
                self.unread &= !(self.panel && self.journal);
            }
            "lang" => {
                // La page est réécrite : on garde ce qui vient d'y être saisi.
                if self.screen == Screen::Home {
                    name();
                }
                let code = field("code");
                lang::choose(lang::current().other());
                keep("langue", lang::current().code());
                let _ = self.r.reletter();
                self.notice = None;
                ui::refresh(self);
                if let Some(e) = web_sys::window().unwrap().document().unwrap().get_element_by_id("code") {
                    e.unchecked_into::<HtmlInputElement>().set_value(&code);
                }
            }
            "view" => self.cam.goal = (0.0, 0.88, 1.0),
            "close" => {
                if !matches!(self.dialog, Dialog::Discard(_)) {
                    self.dialog = Dialog::None;
                }
                let free = self.view.as_ref().is_some_and(|v| v.phase == Phase::Main && v.free_bridges == 0);
                if free {
                    self.tool = None;
                    self.hover = None;
                }
            }
            "chat" => {
                let text = field("mot");
                if let Some(e) = web_sys::window().unwrap().document().unwrap().get_element_by_id("mot") {
                    e.unchecked_into::<HtmlInputElement>().set_value("");
                }
                self.send(ClientMsg::Say(text));
            }
            "roll" => self.play(Action::Roll),
            "end" => {
                self.tool = None;
                self.play(Action::EndTurn);
            }
            "tool" => {
                let tool = [Tool::Bridge, Tool::Post, Tool::Citadel][arg.min(2)];
                self.tool = if self.tool == Some(tool) { None } else { Some(tool) };
                self.hover = None;
                if self.tool.is_some() && self.spots().is_empty() {
                    self.tool = None;
                    self.say([
                        t("Aucun chemin libre à prolonger.", "No free path to extend."),
                        t("Aucun emplacement libre : prolonge d'abord tes passerelles.", "No free spot: extend your bridges first."),
                        t("Il te faut un comptoir à transformer.", "You need an outpost to upgrade."),
                    ][arg.min(2)]);
                }
            }
            "omen" => self.play(Action::BuyOmen),
            "trade" => self.dialog = Dialog::Trade { give: Goods::default(), want: Goods::default(), counter: false },
            "counter" => {
                if let Some(o) = self.view.as_ref().and_then(|v| v.offer.clone()) {
                    self.dialog = Dialog::Trade { give: o.want, want: o.give, counter: true };
                }
            }
            // give:i:±, want:i:±, drop:i:±  (1 = ajouter, 0 = retirer)
            "give" | "want" | "drop" => {
                let (i, up) = (arg.min(4), args.get(1) == Some(&1));
                let hand = self.view.as_ref().map_or(Goods::default(), |v| v.hand);
                let owes = self.view.as_ref().map_or(0, |v| v.players[self.seat].owes) as u32;
                let step = |g: &mut Goods, max: u8| g.0[i] = if up { (g.0[i] + 1).min(max) } else { g.0[i].saturating_sub(1) };
                match &mut self.dialog {
                    Dialog::Trade { give, want, .. } if verb == "give" => {
                        step(give, hand.0[i]);
                        want.0[i] = 0;
                    }
                    Dialog::Trade { give, want, .. } if verb == "want" => {
                        step(want, 9);
                        give.0[i] = 0;
                    }
                    Dialog::Discard(g) if !up || g.total() < owes => step(g, hand.0[i]),
                    _ => {}
                }
            }
            "burn" => {
                if let Dialog::Discard(g) = self.dialog {
                    self.play(Action::Discard(g));
                }
            }
            "bank" => {
                if let Dialog::Trade { give, want, .. } = &self.dialog {
                    let pick = |g: &Goods| Res::ALL.into_iter().find(|&r| g.get(r) > 0);
                    if let (Some(give), Some(want)) = (pick(give), pick(want)) {
                        self.play(Action::Bank { give, want });
                        self.dialog = Dialog::Trade { give: Goods::default(), want: Goods::default(), counter: false };
                    }
                }
            }
            "propose" => {
                if let Dialog::Trade { give, want, counter } = self.dialog {
                    self.play(if counter { Action::Answer(Answer::Counter(give, want)) } else { Action::Offer { give, want } });
                    self.dialog = Dialog::None;
                }
            }
            "ember" => self.play(Action::SpendEmbers(Res::ALL[arg.min(4)])),
            "yes" => self.play(Action::Answer(Answer::Yes)),
            "no" => self.play(Action::Answer(Answer::No)),
            "settle" => self.play(Action::Settle(arg)),
            "withdraw" => self.play(Action::Withdraw),
            "victim" => {
                if let Dialog::Victim(tile, _) = self.dialog {
                    self.play(Action::MoveAsh { tile, victim: Some(arg) });
                    self.dialog = Dialog::None;
                }
            }
            "pick" => {
                if let Dialog::Omen(o, _, picks) = &mut self.dialog {
                    let max = if *o == Omen::Tide { 2 } else { 1 };
                    if picks.len() == max {
                        picks.remove(0);
                    }
                    picks.push(Res::ALL[arg.min(4)]);
                }
            }
            "invoke" => {
                if let Dialog::Omen(o, _, p) = self.dialog.clone() {
                    let a = match (o, p.as_slice()) {
                        (Omen::Watcher, _) => Action::PlayWatcher,
                        (Omen::Carpenters, _) => Action::PlayCarpenters,
                        (Omen::Tide, [a, b]) => Action::PlayTide(*a, *b),
                        (Omen::Tribute, [a]) => Action::PlayTribute(*a),
                        _ => return,
                    };
                    self.dialog = Dialog::None;
                    self.play(a);
                }
            }
            "copy" => {
                if let Some(u) = self.lobby.as_ref().and_then(|l| l.urls.first()) {
                    let link = format!("{u}/#{}", self.code);
                    if let Some(c) = js_sys::Reflect::get(&web_sys::window().unwrap().navigator(), &"clipboard".into()).ok().filter(|c| !c.is_undefined()) {
                        let _ = c.unchecked_into::<web_sys::Clipboard>().write_text(&link);
                        self.say(t("Adresse copiée.", "Address copied."));
                    } else {
                        self.say(t("Sélectionne l'adresse pour la copier.", "Select the address to copy it."));
                    }
                }
            }
            _ => {}
        }
    }
}

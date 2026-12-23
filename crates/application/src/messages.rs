use domain::{Action, Event, Refusal, View};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum ClientMsg {
    Create { name: String },
    Join { code: String, name: String },
    /// Reprendre son siège après une coupure.
    Resume { code: String, token: String },
    AddBot,
    Kick(usize),
    Start,
    Play(Action),
    Say(String),
    /// Relancer une partie avec la même table.
    Rematch,
    Leave,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Seat {
    pub name: String,
    pub bot: bool,
    pub online: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lobby {
    pub code: String,
    pub host: usize,
    pub seats: Vec<Seat>,
    pub started: bool,
    /// Adresses à ouvrir depuis les autres appareils.
    pub urls: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum ServerMsg {
    Welcome { code: String, token: String, seat: usize },
    Lobby(Lobby),
    State { view: Box<View>, events: Vec<Event> },
    Said { seat: usize, text: String },
    Refused(Why),
    /// Le siège demandé n'existe plus : retour à l'accueil.
    Gone(Why),
}

/// Pourquoi le serveur refuse ou renvoie. Le texte est écrit par le client, dans la langue du joueur.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Why {
    NameMissing,
    UnknownCode,
    AlreadyStarted,
    TableFull,
    NameTaken,
    GameGone,
    OpenedElsewhere,
    NotSeated,
    HostOnly,
    CannotKick,
    Kicked,
    InProgress,
    TooFewPlayers,
    NotStarted,
    Rule(Refusal),
}

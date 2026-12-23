//! Langue de l'interface. Tous les textes vivent dans le client : le serveur n'envoie que des
//! motifs, car deux joueurs d'une même table peuvent lire des langues différentes.
use application::Why;
use domain::{Refusal, Res};
use std::cell::Cell;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Fr,
    En,
}

thread_local!(static NOW: Cell<Lang> = const { Cell::new(Lang::En) });

impl Lang {
    pub fn code(self) -> &'static str {
        if self == Lang::Fr { "fr" } else { "en" }
    }
    pub fn other(self) -> Lang {
        if self == Lang::Fr { Lang::En } else { Lang::Fr }
    }
    /// Nom de la langue, écrit dans cette langue.
    pub fn label(self) -> &'static str {
        if self == Lang::Fr { "Français" } else { "English" }
    }
    /// Reconnaît « fr », « fr-CA », « en-GB »…
    fn parse(tag: &str) -> Option<Lang> {
        match tag.split(['-', '_']).next()?.to_ascii_lowercase().as_str() {
            "fr" => Some(Lang::Fr),
            "en" => Some(Lang::En),
            _ => None,
        }
    }
    /// Le choix du joueur, sinon la première langue du navigateur que le jeu parle, sinon l'anglais.
    pub fn detect(chosen: &str) -> Lang {
        Lang::parse(chosen)
            .or_else(|| web_sys::window()?.navigator().languages().iter().find_map(|l| Lang::parse(&l.as_string()?)))
            .unwrap_or(Lang::En)
    }
}

pub fn current() -> Lang {
    NOW.get()
}
pub fn choose(l: Lang) {
    NOW.set(l);
    if let Some(e) = web_sys::window().and_then(|w| w.document()).and_then(|d| d.document_element()) {
        let _ = e.set_attribute("lang", l.code());
    }
}

/// Le texte fixe de la langue courante.
pub fn t(fr: &'static str, en: &'static str) -> &'static str {
    if current() == Lang::Fr { fr } else { en }
}
/// Comme `t`, avec des variables entre accolades.
macro_rules! tr {
    ($fr:literal, $en:literal $(,)?) => {
        match $crate::lang::current() {
            $crate::lang::Lang::Fr => format!($fr),
            $crate::lang::Lang::En => format!($en),
        }
    };
}
pub(crate) use tr;

pub fn res(r: Res) -> &'static str {
    match r {
        Res::Bamboo => t("bambou", "bamboo"),
        Res::Coral => t("corail", "coral"),
        Res::Taro => "taro",
        Res::Pearl => t("nacre", "pearl"),
        Res::Obsidian => t("obsidienne", "obsidian"),
    }
}

/// Les noms de l'ordinateur sont des mots français sur le réseau.
pub fn bot(name: &str) -> &str {
    match name {
        "Basalte" => t("Basalte", "Basalt"),
        "Scorie" => t("Scorie", "Scoria"),
        "Ponce" => t("Ponce", "Pumice"),
        "Tuf" => t("Tuf", "Tuff"),
        "Cendrine" => t("Cendrine", "Cinder"),
        _ => name,
    }
}

pub fn why(w: Why) -> &'static str {
    match w {
        Why::NameMissing => t("Choisis un nom.", "Choose a name."),
        Why::UnknownCode => t("Aucune partie ne porte ce code.", "No game has this code."),
        Why::AlreadyStarted => t("Cette partie a déjà commencé.", "This game has already started."),
        Why::TableFull => t("La table est complète.", "The table is full."),
        Why::NameTaken => t("Ce nom est déjà pris à cette table.", "That name is already taken at this table."),
        Why::GameGone => t("Cette partie n'existe plus.", "This game no longer exists."),
        Why::OpenedElsewhere => t("Tu as repris la partie depuis une autre page.", "You resumed the game from another page."),
        Why::NotSeated => t("Rejoins d'abord une partie.", "Join a game first."),
        Why::HostOnly => t("Seul l'hôte peut faire cela.", "Only the host can do that."),
        Why::CannotKick => t("Impossible de retirer ce joueur.", "This player can't be removed."),
        Why::Kicked => t("L'hôte t'a retiré de la table.", "The host removed you from the table."),
        Why::InProgress => t("La partie est en cours.", "The game is in progress."),
        Why::TooFewPlayers => t("Il faut au moins deux joueurs.", "At least two players are needed."),
        Why::NotStarted => t("La partie n'a pas commencé.", "The game hasn't started."),
        Why::Rule(r) => match r {
            Refusal::NotYourTurn => t("Ce n'est pas à toi de jouer.", "It's not your turn."),
            Refusal::NotNow => t("Impossible à ce moment du tour.", "You can't do that at this point in the turn."),
            Refusal::BadSpot => t("On ne peut pas construire ici.", "You can't build here."),
            Refusal::TooPoor => t("Il te manque des ressources.", "You don't have enough resources."),
            Refusal::NoPieceLeft => t("Tu n'as plus de pièce de ce type.", "You have no pieces of this kind left."),
            Refusal::BankEmpty => t("La réserve est vide pour cette ressource.", "The bank has run out of this resource."),
            Refusal::DeckEmpty => t("Il n'y a plus de présages.", "There are no omens left."),
            Refusal::NoSuchOmen => t("Tu n'as pas ce présage.", "You don't have this omen."),
            Refusal::OmenTooFresh => t("Un présage acheté ce tour-ci attend le tour suivant.", "An omen bought this turn has to wait until the next one."),
            Refusal::OneOmenPerTurn => t("Un seul présage par tour.", "Only one omen per turn."),
            Refusal::BadDiscard => t("La défausse ne correspond pas au nombre demandé.", "That isn't the number of cards you must discard."),
            Refusal::PickVictim => t("Choisis à qui prendre une carte.", "Choose who to take a card from."),
            Refusal::BadTrade => t("Cet échange n'est pas valable.", "This trade isn't valid."),
            Refusal::TraderShort => t("L'un des deux n'a plus de quoi honorer l'échange.", "One of the two can no longer afford this trade."),
        },
    }
}

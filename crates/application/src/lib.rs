//! Cas d'usage : ouvrir un salon, s'asseoir, jouer, revenir après une coupure.
//!
//! Cette couche ne connaît ni WebSocket ni navigateur. On lui donne des
//! messages et l'heure ; elle rend les messages à livrer. Le serveur s'en sert
//! pour le réseau local, et le navigateur pour les parties en solo.

mod hub;
mod messages;

pub use hub::*;
pub use messages::*;

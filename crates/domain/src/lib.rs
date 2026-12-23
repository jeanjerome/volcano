//! Volcano — moteur de règles.
//!
//! Domaine pur : aucune entrée/sortie, aucune horloge, aucun réseau. Le même
//! code tourne sur le serveur (qui fait autorité) et dans le navigateur
//! (compilé en Wasm, pour montrer les coups possibles sans aller-retour).

mod board;
mod game;
mod rng;
mod topology;
mod view;

pub use board::*;
pub use game::*;
pub use rng::Rng;
pub use topology::*;
pub use view::*;

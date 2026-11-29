//! Cloud sync et format des sauvegardes.
//!
//! - **Synchronisation** de la config d'une instance entre appareils (PC,
//!   téléphone) : `doc` (le bloc envoyé), `config` (ce qui part, lu et écrit
//!   sur le disque), `refs` (mods, packs et shaders décrits pour être
//!   retéléchargés, jamais envoyés), `merge` (fusion réglage par réglage),
//!   `push_pull` (les commandes). Refonte du 2026-11-28 : 600 Kio par compte,
//!   assez pour 20 000 comptes sur la place réservée du serveur.
//! - **Sauvegardes** des mondes, sur le PC seulement : `chunks` en est le
//!   format (morceaux adressés par leur contenu, voir `crate::backup`).
//!
//! Les mondes ne passent jamais par la sync : deux appareils sur lesquels on
//! a joué donnent deux versions d'un même monde, qu'aucune fusion ne
//! réconcilie.

pub mod archive;
pub mod chunks;
pub mod config;
pub mod doc;
pub mod merge;
pub mod profile;
pub mod push_pull;
pub mod refs;

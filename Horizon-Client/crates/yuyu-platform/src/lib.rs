//! Ce qui change d'un système à l'autre, derrière une seule interface pour le reste du client.
//!
//! | Sujet | PC (Windows) | Android | iOS |
//! |---|---|---|---|
//! | Canal avec le launcher | Tube nommé (`YUYU_GAME_PIPE`) | Socket local (processus `:game`) | Appels directs |
//! | Fichiers | Dossier de l'instance | Dossier de jeu de l'app | Dossier de jeu de l'app |
//!
//! Le protocole du canal ne change pas (docs/launcher/canal-launcher-jeu.md) : seul le transport
//! dépend du système.

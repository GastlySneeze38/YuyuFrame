# Le client YuyuFrame pour Horizon

Le client en jeu de YuyuFrame (modules, menu, éditeur de HUD) pour Horizon, le Minecraft 26.3 réécrit
en Rust. C'est le pendant de `Minecraft-Client/` (l'agent Java).

**État : phase 1 codée (2026-12-05), pas encore essayée en jeu.** Le launcher le compile et
l'ajoute aux instances Horizon, **en build de développement seulement**. Une touche (Maj droite)
ouvre un écran vide, avec journal, réglages, canal avec le launcher et protection contre les
paniques. Conception et ordre de travail : [`docs/client-horizon/`](../../docs/client-horizon/README.md),
en particulier la [feuille de route](../../docs/client-horizon/feuille-de-route.md).

## Ce que c'est

Un **mod natif Horizon** : du source Rust que le launcher compile sur la machine du joueur, contre le
build d'Horizon qu'il fait tourner. Sur Android et iOS, le même code est lié directement dans le
moteur (le fork `horizon-android/`).

## Le dossier

```
Horizon-Client/
├── horizon-mod.toml      l'identité du mod (id, version) et le build épinglé ([native])
├── Cargo.toml            yuyu-horizon-mod : la crate du mod, la seule qui parle à Horizon
├── src/
│   ├── lib.rs            l'entrée : les accroches du jeu, chacune passée par guard::run
│   ├── guard.rs          catch_unwind : une accroche qui panique est notée et coupée
│   ├── log.rs            le journal, <instance>/horizon/yuyuframe.log
│   ├── settings.rs       config/yuyuframe/client.properties
│   ├── channel.rs        le fil du canal avec le launcher (ready, token)
│   ├── screen.rs         l'écran ouvert par la touche
│   └── brackets/         les implémentations des points d'accroche, choisies par build
└── crates/               les crates pures, leur propre workspace, sans Horizon
    ├── yuyu-hook-points/ les points d'accroche : ce qu'on veut faire dans le jeu, pas comment
    │                     Horizon le nomme
    ├── yuyu-client/      le client lui-même : les modules, les écrans, les réglages
    ├── yuyu-ui/          le socle de l'interface (theme/, context/ : survol et clics, entrées,
    │                     modales) et ses composants (widgets/ par rôle : base, controls, layout,
    │                     overlays, feedback), réexporté par yuyu-client ; `yuyu_ui::prelude`
    ├── yuyu-graphics/    la bibliothèque graphique, qui dessine toute l'interface (faite pour
    │                     être publiée ; son arborescence : docs/client-horizon/bibliotheque-graphique.md)
    ├── yuyu-graphics-demo/ l'écran de tests de la bibliothèque, partagé par le client et l'aperçu
    ├── yuyu-graphics-preview/ l'aperçu hors jeu de la bibliothèque (winit)
    └── yuyu-platform/    ce qui dépend du système : journal, réglages (.properties), canal
```

## Les règles

- **Seules la crate du mod et ses brackets parlent à Horizon.** Les crates de `crates/` n'en
  dépendent jamais ; le test `crates/yuyu-client/tests/couches.rs` le vérifie.
- **Un module ne connaît que les points d'accroche.** Un point sans bracket sur un build masque les modules
  qui en ont besoin, sans arrêter le client ([brackets](../../docs/client-horizon/brackets.md)).
- **Pas de mixin ni d'interne du moteur**, sauf celui de la bibliothèque graphique
  ([bibliothèque graphique](../../docs/client-horizon/bibliotheque-graphique.md)).
- **Toute entrée du jeu dans notre code passe par `catch_unwind`** : une panique coupe l'accroche
  fautive et s'écrit au journal, le jeu continue.
- **Pas de `rust-toolchain.toml`** : un mod natif est compilé par la chaîne Rust du build épinglé
  (Rust 1.99.1 pour le build actuel).

## Le build épinglé

`horizon-mod.toml`, section `[native]` : nightly `f037744` du 2026-11-21, `horizon-mixins`
`e59da90`. C'est un build dont le SDK et le source sont déjà sur la machine de développement, et sur
lequel le launcher a vérifié un vrai mod (Earshot). Pour en changer : les deux commits viennent du
`sdk.json` du nouveau build, et `.horizon/sdk/` doit être refait.

## Préparer le SDK

La crate du mod dépend de `.horizon/sdk/api/crates/horizon-mod-api` : le source de l'API du build
épinglé. Il n'est pas dans le dépôt (`.gitignore`). Pour l'avoir :

- extraire l'archive `api-source.tar.xz` de la publication `sdk-<commit>` du dépôt
  `horizon-rust/horizon` dans `.horizon/sdk/api/` ;
- ou laisser `cargo horizon-mod` (l'outil des auteurs de mods d'Horizon) le faire : n'importe
  laquelle de ses commandes, lancée dans ce dossier, va chercher le SDK du build épinglé.

Ce dossier ne sert qu'à l'éditeur (complétion, erreurs à la frappe) : la vraie compilation est
celle du launcher, qui n'en a pas besoin. En attendant, la référence exacte de l'API du build est le
code généré que le launcher garde :
`%APPDATA%\YuyuFrame\horizon\native\gen\<commit12>\target\release\build\horizon-mod-vocab-*\out\mod_api_generated.rs`,
et le source du build dans `%APPDATA%\YuyuFrame\horizon\native\source\<commit>\`.

## Vérifier

Les crates pures, sans SDK :

```
cargo test --manifest-path crates/Cargo.toml
```

Le mod entier, par la chaîne du launcher (depuis `Launcher-Yuyuframe/Backend`, compilateur et SDK
déjà installés par un lancement Horizon ; `YF_NATIVE_BASE` = un dossier qui contient
`.build-commit`, le commit visé) :

```
cargo test --lib compile_le_client -- --ignored --nocapture
```

## Essayer en jeu

En build de développement (`run-dev.bat`), le launcher relit ce dossier à chaque lancement d'une
instance Horizon : modifier le client puis relancer la partie suffit. Il faut avoir accepté les mods
natifs (Paramètres → Stockage) et laissé « Avec le client » dans l'engrenage à côté du choix
d'instance, sur l'accueil (il n'y paraît pour Horizon que là où le client peut se charger). Dans le jeu :
Maj droite ouvre l'écran, Échap le ferme, tout est noté dans `<instance>/horizon/yuyuframe.log`.
L'écran est celui de tests de la bibliothèque graphique : un clic sur un onglet change de page
(Quads, Formes, Scène, Texte, Images, Verre, Échelle, Composants ; ou Tab jusqu'à la barre puis
← →), la page Composants se manipule à la souris et au clavier, Échap ferme d'abord ce qui est
ouvert dans l'écran (fenêtre, liste, champ) puis l'écran ; le pied dit quel moteur dessine et ce
qu'a coûté l'image précédente (le compteur). L'écran porte le thème de YuyuFrame
(`yuyu_client::theme`) ; la liste « Thème » de la page Composants passe au thème neutre de la
bibliothèque. Le même écran, sans Horizon :
`cargo run --release --manifest-path crates/Cargo.toml -p yuyu-graphics-preview` (F1-F4 =
échelle, F5 = repli ; `-- --png <fichier> [repli] [quads|formes|scene|texte|images|verre|echelle|composants] [souris X Y] [theme 0|1]`
pour une capture, 0 = YuyuFrame, 1 = neutre). Pour
la panique volontaire : `dev.panic_key=true` dans `<instance>/config/yuyuframe/client.properties`,
puis P dans l'écran.

## Questions ouvertes

À trancher au début des phases concernées :

1. **Le wgpu du jeu dans `yuyu-graphics`** (phase 2). La bibliothèque doit utiliser exactement le wgpu
   du jeu (`mod_render::wgpu`), sinon elle ne peut pas se servir de son `device`. Déclarer
   `wgpu` dans `yuyu-graphics` ne marche pas : la route « registry » compilerait sa propre copie,
   un autre type que celui du jeu. Le wgpu du jeu passera donc par la crate du mod.
2. **Le partage du code de `content-core`** (phase 3) : les dépendances d'un mod natif ne doivent pas
   sortir de son dossier. Les crates partagées avec la DLL de l'agent Java devront être jointes au
   mod au moment où le launcher le prépare.

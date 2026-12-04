# Le client YuyuFrame pour Horizon

Le client en jeu de YuyuFrame (modules, menu, éditeur de HUD) pour Horizon, le Minecraft 26.3 réécrit
en Rust. C'est le pendant de `Minecraft-Client/` (l'agent Java).

**État : squelette, rien ne tourne encore (2026-12-04).** Conception et ordre de travail :
[`docs/client-horizon/`](../../docs/client-horizon/README.md), en particulier la
[feuille de route](../../docs/client-horizon/feuille-de-route.md).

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
│   ├── lib.rs            l'entrée : enregistre le client auprès du jeu
│   └── brackets/         les implémentations des points d'accroche, choisies par build
└── crates/               les crates pures, leur propre workspace, sans Horizon
    ├── yuyu-hook-points/ les points d'accroche : ce qu'on veut faire dans le jeu, pas comment
    │                     Horizon le nomme
    ├── yuyu-client/      le client lui-même : les modules, l'interface, les réglages
    ├── yuyu-graphics/    la bibliothèque graphique, qui dessine toute l'interface (faite pour
    │                     être publiée)
    └── yuyu-platform/    ce qui dépend du système (canal avec le launcher, fichiers)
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

Sans ce dossier, seules les crates pures se compilent.

## Vérifier

```
cargo test --manifest-path crates/Cargo.toml
```

Compile et teste les crates pures, sans SDK. La crate du mod, elle, ne se compile qu'avec
`.horizon/sdk/` en place, et le vrai build est celui du launcher (`minecraft/launcher/horizon/native/`).

## Questions ouvertes

À trancher au début des phases concernées :

1. **Le wgpu du jeu dans `yuyu-graphics`** (phase 2). La bibliothèque doit utiliser exactement le wgpu
   du jeu (`mod_render::wgpu`, 30.0.1 dans le fork), sinon elle ne peut pas se servir de son
   `device`. Deux pistes : passer par le réexport de `mod_render`, ou déclarer `wgpu = "=30.0.1"`
   et vérifier que le launcher le lie à la copie du jeu (`facade_crates`).
2. **`capabilities = []`** dans `horizon-mod.toml` : à confirmer au premier build par le launcher.
3. **Le partage du code de `content-core`** (phase 3) : les dépendances d'un mod natif ne doivent pas
   sortir de son dossier. Les crates partagées avec la DLL de l'agent Java devront être jointes au
   mod au moment où le launcher le prépare.

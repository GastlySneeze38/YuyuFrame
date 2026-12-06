//! Le GPU du client : la scène de l'image en cours, la porte qui la dessine, et la garde qui
//! retombe sur le moteur de repli quand la porte ne s'ouvre pas.
//!
//! Le déroulé d'une image (docs/client-horizon/bibliotheque-graphique.md § Les portes) :
//!
//! 1. nos accroches de dessin remplissent une [`Scene`] et la **proposent** ([`offer`]) ;
//! 2. la porte retenue pour ce build (`brackets/gpu/`) demande au jeu de passer par elle
//!    ([`ask`]) puis, appelée au milieu de son image, **dessine** la scène ([`draw`]) ;
//! 3. sans porte (point `gpu` à `none`), ou tant que la porte ne s'est jamais ouverte, la scène
//!    revient à l'accroche, qui la dessine par le moteur de repli.
//!
//! **La garde.** Une porte peut compiler et ne plus jamais s'ouvrir (Horizon a changé ce qui
//! l'appelle, sortie HDR…). Après [`NEVER_OPENED_LIMIT`] images proposées sans qu'elle se soit
//! ouverte une seule fois, elle est tenue pour cassée pour la partie : plus rien ne lui est
//! demandé, et le repli dessine tout. Une fois ouverte, elle n'est plus mise en doute (une image
//! sautée, fenêtre réduite, n'est pas une panne).

use std::sync::{LazyLock, Mutex, MutexGuard};

use yuyuframe_gui::{DrawStats, Scene};

use crate::log;

/// Le nom de la porte compilée dans ce client, `None` sans porte.
pub const DOOR: Option<&str> = if cfg!(yuyu_gpu = "menu_blur") { Some("menu_blur") } else { None };

/// Images proposées à une porte qui ne s'est encore jamais ouverte, avant de la tenir pour cassée
/// (deux secondes à 60 images par seconde).
const NEVER_OPENED_LIMIT: u32 = 120;

/// Demandes de flou reçues par le jeu sans que la porte s'ouvre, avant de la tenir pour cassée.
/// La porte s'ouvre d'ordinaire à la première, dans la même image ; chaque demande ratée est une
/// image floutée pour rien.
const ASKED_LIMIT: u32 = 3;

struct State {
    scene: Scene,
    /// Une scène attend la porte pour cette image.
    pending: bool,
    /// La porte s'est ouverte au moins une fois.
    opened: bool,
    /// La porte ne s'est jamais ouverte : on ne lui demande plus rien.
    broken: bool,
    /// Images proposées sans que la porte se soit jamais ouverte.
    unanswered: u32,
    /// Demandes de flou faites par la porte sans qu'elle se soit jamais ouverte ([`ask`]).
    asked: u32,
    /// Ce qu'a coûté la dernière image dessinée par la porte (le compteur de l'écran de tests).
    last: Option<DrawStats>,
    /// Seulement avec une porte : sans elle, le moteur GPU n'est pas compilé.
    #[cfg(yuyu_gpu = "menu_blur")]
    renderer: Option<yuyuframe_gui::engine::gpu::GpuRenderer>,
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(|| {
    Mutex::new(State {
        scene: Scene::default(),
        pending: false,
        opened: false,
        broken: false,
        unanswered: 0,
        asked: 0,
        last: None,
        #[cfg(yuyu_gpu = "menu_blur")]
        renderer: None,
    })
});

/// Une panique pendant un dessin ne doit pas bloquer les images suivantes.
fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Propose la scène de cette image à la porte. Rend la scène quand l'accroche doit la dessiner
/// elle-même par le moteur de repli : pas de porte, porte cassée, ou porte pas encore ouverte (la
/// première image est alors dessinée deux fois, le repli recouvrant le GPU : invisible).
pub fn offer(scene: Scene) -> Option<Scene> {
    let Some(door) = DOOR else { return Some(scene) };
    let mut state = state();
    // Cassée, ou coupée par une panique au milieu d'une image.
    if state.broken || crate::guard::disabled(crate::guard::Hook::GpuDoor) {
        state.pending = false;
        return Some(scene);
    }
    if !state.opened {
        state.unanswered += 1;
        if state.unanswered > NEVER_OPENED_LIMIT {
            state.broken = true;
            state.pending = false;
            log::warn(&format!(
                "Porte GPU « {door} » jamais ouverte après {NEVER_OPENED_LIMIT} images : l'interface passe au moteur de repli pour cette partie"
            ));
            return Some(scene);
        }
        state.scene = scene.clone();
        state.pending = true;
        return Some(scene);
    }
    state.scene = scene;
    state.pending = true;
    None
}

/// Ce qu'a coûté la dernière image dessinée par la porte, tant qu'elle dessine (`None` quand le
/// repli a repris la main).
pub fn last_stats() -> Option<DrawStats> {
    let state = state();
    if state.broken || !state.opened || crate::guard::disabled(crate::guard::Hook::GpuDoor) {
        return None;
    }
    state.last
}

/// Une scène attend-elle la porte pour cette image ? La porte s'en sert pour demander au jeu de
/// passer par elle, et ne doit demander que si la réponse est oui : chaque demande d'une porte
/// jamais ouverte est comptée.
///
/// Une demande que le jeu a reçue mais qui n'ouvre pas la porte (sortie HDR, qui floute sans
/// passer par elle) donne un vrai flou au rayon factice : après [`ASKED_LIMIT`] demandes sans
/// ouverture, la porte est tenue pour cassée tout de suite, sans attendre [`NEVER_OPENED_LIMIT`].
pub fn ask() -> bool {
    let mut state = state();
    if DOOR.is_none() || !state.pending || state.broken {
        return false;
    }
    if !state.opened {
        state.asked += 1;
        if state.asked > ASKED_LIMIT {
            state.broken = true;
            state.pending = false;
            log::warn(&format!(
                "Porte GPU « {} » demandée {ASKED_LIMIT} fois sans s'ouvrir (sortie HDR ?) : l'interface passe au moteur de repli pour cette partie",
                DOOR.unwrap_or("?")
            ));
            return false;
        }
    }
    true
}

/// Le cache de pipelines de la carte graphique, à côté du journal : `<instance>/horizon/`.
#[cfg(yuyu_gpu = "menu_blur")]
fn pipeline_cache_path() -> std::path::PathBuf {
    std::env::var_os("HORIZON_HOME").map(std::path::PathBuf::from).unwrap_or_else(|| std::path::PathBuf::from("horizon")).join("yuyuframe-pipelines.bin")
}

/// Dessine la scène en attente dans l'image que donne la porte. Appelé par la porte seulement.
#[cfg(yuyu_gpu = "menu_blur")]
pub fn draw(frame: yuyuframe_gui::engine::gpu::GpuFrame<'_>) {
    let mut state = state();
    if !state.pending {
        return;
    }
    state.pending = false;
    let first = !state.opened;
    let State { scene, renderer, .. } = &mut *state;
    let renderer = renderer.get_or_insert_with(|| {
        let cache = std::fs::read(pipeline_cache_path()).ok();
        yuyuframe_gui::engine::gpu::GpuRenderer::with_pipeline_cache(frame.device, cache.as_deref())
    });
    let timestamps = frame.device.features().contains(yuyuframe_gui::engine::gpu::wgpu::Features::TIMESTAMP_QUERY);
    let stats = renderer.draw(frame, scene);
    if first {
        // Tous les pipelines viennent d'être préparés : le cache de la carte (Vulkan seulement)
        // est gardé pour la partie suivante, écrit hors du fil de rendu.
        if let Some(data) = renderer.pipeline_cache_data() {
            std::thread::spawn(move || {
                if let Err(e) = std::fs::write(pipeline_cache_path(), data) {
                    log::warn(&format!("Cache des pipelines non écrit : {e}"));
                }
            });
        }
    }
    state.last = Some(stats);
    if !state.opened {
        state.opened = true;
        log::info(&format!(
            "Porte GPU « {} » ouverte : l'interface est dessinée par le GPU ({} rectangles, {} appels de dessin, fond {}, temps GPU {})",
            DOOR.unwrap_or("?"),
            stats.quads,
            stats.draw_calls,
            if stats.backdrop { "lisible (verre)" } else { "illisible (verre opaque)" },
            if timestamps { "mesuré" } else { "non mesurable (le jeu n'active pas l'horodatage)" }
        ));
    }
}

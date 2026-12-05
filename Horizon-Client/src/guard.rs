//! Toute entrée du jeu dans notre code passe par ici : une panique n'atteint jamais le jeu.
//!
//! Une accroche qui panique est écrite au journal avec son message et l'endroit du code, puis
//! **coupée pour la partie** : la suivante ne refait pas la même erreur soixante fois par seconde.
//! Les autres accroches continuent, et le jeu aussi.
//!
//! L'endroit de la panique ne se lit qu'au moment où elle part : un crochet de panique
//! (`set_hook`) le note, seulement pour nos accroches et sur leur fil, puis passe la main au
//! crochet d'avant, pour ne rien changer au comportement du jeu.

use std::cell::{Cell, RefCell};
use std::panic::{self, AssertUnwindSafe};
use std::sync::Once;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::log;

/// Les accroches du client. Une case par accroche dans [`DISABLED`].
#[derive(Clone, Copy, Debug)]
pub enum Hook {
    Register,
    RegisterConfigs,
    ConfigLoading,
    ClientTick,
    ScreenRender,
    ScreenKey,
    /// La porte vers le GPU (`brackets/gpu/`), appelée par le jeu au milieu de son image.
    GpuDoor,
    ScreenMousePress,
    ScreenMouseRelease,
    ScreenScroll,
    ScreenChar,
}

impl Hook {
    const COUNT: usize = 11;

    fn name(self) -> &'static str {
        match self {
            Hook::Register => "register",
            Hook::RegisterConfigs => "register_configs",
            Hook::ConfigLoading => "config_loading",
            Hook::ClientTick => "client_tick_pre",
            Hook::ScreenRender => "screen_render_post",
            Hook::ScreenKey => "screen_key_pressed_pre",
            Hook::GpuDoor => "porte GPU",
            Hook::ScreenMousePress => "screen_mouse_button_pressed_pre",
            Hook::ScreenMouseRelease => "screen_mouse_button_released_pre",
            Hook::ScreenScroll => "screen_mouse_scrolled_pre",
            Hook::ScreenChar => "screen_char_typed_pre",
        }
    }
}

/// Les accroches coupées après une panique.
static DISABLED: [AtomicBool; Hook::COUNT] = [const { AtomicBool::new(false) }; Hook::COUNT];

thread_local! {
    /// Vrai pendant qu'une de nos accroches tourne sur ce fil.
    static INSIDE: Cell<bool> = const { Cell::new(false) };
    /// L'endroit de la dernière panique de nos accroches sur ce fil.
    static WHERE: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Pose le crochet de panique, une fois. Celui d'avant (le jeu, ou celui par défaut) est
/// toujours appelé ensuite.
fn install_hook() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let previous = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            if INSIDE.with(Cell::get) {
                let at = info.location().map(|l| format!("{}:{}", l.file(), l.line()));
                WHERE.with(|w| *w.borrow_mut() = at);
            }
            previous(info);
        }));
    });
}

/// L'accroche a-t-elle été coupée par une panique ?
pub fn disabled(hook: Hook) -> bool {
    DISABLED[hook as usize].load(Ordering::Relaxed)
}

/// Fait tourner l'accroche `hook`. Rend `fallback` si elle est coupée ou si elle panique.
pub fn run<T>(hook: Hook, fallback: T, body: impl FnOnce() -> T) -> T {
    let slot = &DISABLED[hook as usize];
    if slot.load(Ordering::Relaxed) {
        return fallback;
    }
    install_hook();
    let outer = INSIDE.with(|i| i.replace(true));
    let result = panic::catch_unwind(AssertUnwindSafe(body));
    INSIDE.with(|i| i.set(outer));
    match result {
        Ok(value) => value,
        Err(payload) => {
            slot.store(true, Ordering::Relaxed);
            let message = payload
                .downcast_ref::<&str>()
                .map(|s| s.to_string())
                .or_else(|| payload.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "panique sans message".into());
            let at = WHERE.with(|w| w.borrow_mut().take()).unwrap_or_else(|| "endroit inconnu".into());
            log::error(&format!(
                "Panique dans l'accroche {} ({at}) : {message}\nL'accroche est coupée jusqu'à la fin de la partie ; le jeu continue.",
                hook.name()
            ));
            fallback
        }
    }
}

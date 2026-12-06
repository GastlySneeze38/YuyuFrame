//! Le client YuyuFrame pour Horizon : le point d'entrée du mod.
//!
//! Le launcher compile cette crate contre le build épinglé et appelle les accroches du jeu
//! (`Hooks`). Ce fichier ne contient pas de logique : il relie le jeu au client.
//!
//! - `brackets/` : les implémentations des points d'accroche, choisies par les empreintes de
//!   `surface.json` (docs/client-horizon/brackets.md) ;
//! - `yuyu_client` : le client lui-même (modules, interface), qui ne connaît que les points
//!   d'accroche (`yuyu_hook_points`) ;
//! - `yuyuframe_gui` : la bibliothèque graphique ;
//! - `yuyu_platform` : journal, réglages, canal avec le launcher.
//!
//! Règle : **toute entrée du jeu dans notre code passe par [`guard::run`]**, pour qu'une panique
//! coupe l'accroche fautive sans fermer le jeu.

mod brackets;
mod canvas;
mod channel;
mod gpu;
mod guard;
mod log;
mod screen;
mod settings;

/// Ce que les helpers des mixins de la porte GPU appellent (`brackets/gpu/menu_blur/*.rs`) : ils
/// sont compilés dans les copies des fonctions du jeu et nomment la crate du client.
#[cfg(yuyu_gpu = "menu_blur")]
#[doc(hidden)]
pub use brackets::gpu::menu_blur as gpu_door;

use std::sync::atomic::{AtomicBool, Ordering};

use guard::Hook;
use mod_api::{
    self, ClientHost, ClientTickPreEvent, Config, ConfigKind, ConfigLoadingEvent, ConfigReloadingEvent, Flow,
    HostSide, Hooks, KeyRegistration, MenuBackgroundEvent, RegisterConfigsEvent, Registrar, RegistrationContext,
    ScreenCharTypedPreEvent, ScreenKeyPressedPreEvent, ScreenMouseButtonPressedPreEvent, ScreenMouseButtonReleasedPreEvent,
    ScreenMouseScrolledPreEvent, ScreenRenderPostEvent,
};

/// L'identifiant du mod, celui de `horizon-mod.toml`.
const MOD_ID: &str = "yuyuframe";

/// Le client, tel que le jeu le voit.
#[derive(Default)]
struct YuyuFrame {
    /// L'écran était ouvert au tick précédent : sert à noter sa fermeture (Échap) au journal.
    screen_open: AtomicBool,
}

impl YuyuFrame {
    fn config(&self, config: &mod_api::ConfigFile) {
        if config.mod_id == MOD_ID && config.file == settings::FILE {
            settings::load(&config.text);
        }
    }
}

#[mod_api::horizon_mod]
impl Hooks for YuyuFrame {
    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        guard::run(Hook::Register, (), || {
            let mut key = KeyRegistration::new(screen::KEY_ID, screen::DEFAULT_KEY);
            // Le libellé est une clé de traduction ; sans traduction, le jeu l'affiche tel quel.
            key.label = "YuyuFrame : ouvrir le menu".into();
            registrar.register_key_mapping(key);
            log::info("Touche du menu déclarée (Maj droite par défaut, réglable dans les commandes)");
        })
    }

    fn register_configs(&self, _: HostSide, event: &mut RegisterConfigsEvent<'_>) {
        guard::run(Hook::RegisterConfigs, (), || {
            let mut config = Config::new(MOD_ID, ConfigKind::Client, settings::DEFAULT);
            config.file = settings::FILE.into();
            event.configs.push(config);
        })
    }

    fn config_loading(&self, _: HostSide, event: &mut ConfigLoadingEvent<'_>) {
        guard::run(Hook::ConfigLoading, (), || self.config(event.config))
    }

    fn config_reloading(&self, _: HostSide, event: &mut ConfigReloadingEvent<'_>) {
        guard::run(Hook::ConfigLoading, (), || self.config(event.config))
    }

    fn client_tick_pre(&self, host: &mut dyn ClientHost, _: &mut ClientTickPreEvent) {
        guard::run(Hook::ClientTick, (), || {
            channel::start();
            if host.consume_click(MOD_ID, screen::KEY_ID) {
                if host.mod_screen_open(screen::ID) {
                    log::info("Écran YuyuFrame ouvert");
                } else {
                    log::info("Écran YuyuFrame refusé par le jeu (un autre écran est ouvert)");
                }
            }
            let open = host.mod_screen() == Some(screen::ID);
            if self.screen_open.swap(open, Ordering::Relaxed) != open {
                // Ouvert ou fermé : rien de ce qui était enfoncé avant ne compte.
                screen::closed();
                if !open {
                    log::info("Écran YuyuFrame fermé");
                }
            }
        })
    }

    fn screen_render_post(&self, host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        guard::run(Hook::ScreenRender, (), || {
            if host.mod_screen() == Some(screen::ID) {
                let gui_scale = host.gui_scale().filter(|s| *s > 0).unwrap_or(2) as f32;
                screen::draw(&mut *event.draw, event.screen.mouse, gui_scale);
            }
        })
    }

    // La porte GPU s'en sert pour se faire appeler (brackets/gpu/). `guard::run` est dans la porte.
    fn menu_background(&self, _: &dyn ClientHost, event: &mut MenuBackgroundEvent<'_>) {
        brackets::gpu::menu_background(event.radius);
    }

    fn screen_key_pressed_pre(&self, host: &dyn ClientHost, event: &mut ScreenKeyPressedPreEvent<'_>) -> Flow {
        guard::run(Hook::ScreenKey, Flow::Continue, || {
            if host.mod_screen() != Some(screen::ID) {
                return Flow::Continue;
            }
            if event.key == "key.keyboard.p" && settings::flag(settings::DEV_PANIC_KEY) {
                panic!("panique volontaire (touche P, réglage {})", settings::DEV_PANIC_KEY);
            }
            if screen::key(host, event.key, event.modifiers) { Flow::Cancel } else { Flow::Continue }
        })
    }

    // Les entrées de l'écran : la souris, la molette et le texte vont à l'interface
    // (`screen.rs`), qui dit si elle les prend.
    fn screen_mouse_button_pressed_pre(&self, host: &dyn ClientHost, event: &mut ScreenMouseButtonPressedPreEvent<'_>) -> Flow {
        guard::run(Hook::ScreenMousePress, Flow::Continue, || {
            if host.mod_screen() != Some(screen::ID) {
                return Flow::Continue;
            }
            screen::mouse_pressed(event.button, event.modifiers);
            Flow::Cancel
        })
    }

    fn screen_mouse_button_released_pre(&self, host: &dyn ClientHost, event: &mut ScreenMouseButtonReleasedPreEvent<'_>) -> Flow {
        guard::run(Hook::ScreenMouseRelease, Flow::Continue, || {
            if host.mod_screen() != Some(screen::ID) {
                return Flow::Continue;
            }
            screen::mouse_released(event.button, event.modifiers);
            Flow::Cancel
        })
    }

    fn screen_mouse_scrolled_pre(&self, host: &dyn ClientHost, event: &mut ScreenMouseScrolledPreEvent<'_>) -> Flow {
        guard::run(Hook::ScreenScroll, Flow::Continue, || {
            if host.mod_screen() != Some(screen::ID) {
                return Flow::Continue;
            }
            screen::scrolled(event.scroll[1]);
            Flow::Cancel
        })
    }

    fn screen_char_typed_pre(&self, host: &dyn ClientHost, event: &mut ScreenCharTypedPreEvent<'_>) -> Flow {
        guard::run(Hook::ScreenChar, Flow::Continue, || {
            if host.mod_screen() != Some(screen::ID) {
                return Flow::Continue;
            }
            if screen::typed(event.c) { Flow::Cancel } else { Flow::Continue }
        })
    }
}

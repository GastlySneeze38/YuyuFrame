//! La porte `menu_blur` : le GPU par le flou des menus du jeu.
//!
//! `draw_overlay` (`horizon-client-render/src/gfx.rs`) dessine le HUD du jeu, appelle
//! `MenuBlur::apply` **si l'image demande un flou**, puis dessine les écrans. `apply` est remplaçable
//! (`#[replaceable]`) et reçoit le `device`, la `queue`, l'encodeur, l'image et sa vue : tout ce
//! que demande `GpuFrame`. D'où une accroche et deux mixins (`menu_blur.mixins.toml`) :
//!
//! - l'accroche `menu_background` de l'API des mods (appelée par `Game::menu_blur`, avant son
//!   filtre `1.0..=64.0`) : sans flou demandé par le jeu, et si une scène attend, elle demande le
//!   rayon [`SENTINEL`] pour que `apply` soit appelé ([`menu_background`]) ;
//! - `HEAD` sur `MenuBlur::apply` : rayon [`SENTINEL`], il dessine la scène et annule le flou
//!   ([`at_blur`]) ; vrai flou, il le laisse faire ;
//! - `AFTER_CALL` sur `self.blur` dans `apply` : après un vrai flou, il dessine la scène par-dessus
//!   le monde flouté ([`after_blur`]).
//!
//! L'image que reçoit `apply` est aussi le **fond** du verre (`GpuFrame::backdrop`) : le jeu ne passe
//! par là que si elle accepte la copie.
//!
//! Limites (docs/client-horizon/bibliotheque-graphique.md § La porte menu_blur) : on dessine
//! **sous** les écrans du jeu ; en sortie HDR le jeu floute par un autre chemin, non remplaçable,
//! qui ne passe pas par `apply` : la porte ne s'ouvre pas, et `gpu.rs` la tient pour cassée après
//! quelques demandes sans réponse (le repli dessine).
//!
//! Chaque entrée passe par `guard::run` : une panique coupe la porte, le jeu continue.

use std::ops::ControlFlow;

use yuyuframe_gui::engine::gpu::{wgpu, GpuFrame};
use yuyuframe_gui::{DoorCaps, Layer};

use crate::guard::{self, Hook};

/// Le rayon que la porte fait demander au jeu. Il doit passer le filtre du jeu (`1.0..=64.0`) et
/// ne jamais être un vrai flou : le réglage du joueur est un entier de 0 à 10, celui-ci ne l'est
/// pas (63 + 7/16, exact en `f32`).
pub const SENTINEL: f32 = 63.4375;

/// Ce que permet cette porte. Le fond est lisible : le jeu n'appelle `menu_blur` que si son image
/// accepte la copie (`COPY_SRC`), et c'est elle que `apply` reçoit (le monde et le HUD, flouté si
/// le jeu a vraiment flouté).
const CAPS: DoorCaps = DoorCaps { layer: Layer::AboveHudBelowScreens, backdrop: true };

/// Accroche `menu_background` : le rayon de flou que le jeu s'apprête à demander pour l'image.
pub fn menu_background(radius: &mut Option<f32>) {
    guard::run(Hook::GpuDoor, (), || {
        if radius.is_none() && crate::gpu::ask() {
            *radius = Some(SENTINEL);
        }
    })
}

/// `HEAD` de `MenuBlur::apply` : le rayon factice dessine la scène et annule le flou.
#[allow(clippy::too_many_arguments)]
pub fn at_blur(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    encoder: &mut wgpu::CommandEncoder,
    frame: &wgpu::Texture,
    target: &wgpu::TextureView,
    size: [u32; 2],
    radius: f32,
) -> ControlFlow<()> {
    if radius != SENTINEL {
        return ControlFlow::Continue(());
    }
    draw(device, queue, encoder, frame, target, size);
    ControlFlow::Break(())
}

/// `AFTER_CALL` de `self.blur` dans `MenuBlur::apply` : après un vrai flou du jeu.
pub fn after_blur(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    encoder: &mut wgpu::CommandEncoder,
    frame: &wgpu::Texture,
    target: &wgpu::TextureView,
    size: [u32; 2],
) {
    draw(device, queue, encoder, frame, target, size);
}

fn draw(device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, frame: &wgpu::Texture, target: &wgpu::TextureView, size: [u32; 2]) {
    guard::run(Hook::GpuDoor, (), || {
        // `apply` dessine dans la vue non sRGB de l'image (celle que le flou du jeu écrit).
        let format = frame.format().remove_srgb_suffix();
        crate::gpu::draw(GpuFrame { device, queue, encoder, target, format, size, caps: CAPS, backdrop: Some(frame) });
    })
}

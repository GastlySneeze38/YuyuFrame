//! Ce que chaque composant garde d'une image à l'autre, sous son identifiant : ses animations
//! communes (survol, appui, éclat, onde), une valeur animée libre, et son état propre (texte d'un
//! champ, liste ouverte…). Un composant absent pendant [`FORGET_FRAMES`] images est oublié.

use std::any::Any;
use std::collections::HashMap;

use super::id::Id;
use super::Ui;
use crate::ui::anim::{Follow, Transition, UI_OUT};
use crate::ui::theme::Motion;

/// Une image sans ce composant pendant ce nombre d'images : on oublie son état.
pub const FORGET_FRAMES: u64 = 120;

/// Les animations communes à tout ce qui se clique (`UiInteractive`).
pub(crate) struct Anim {
    pub(crate) hover: Follow,
    pub(crate) press: Follow,
    /// L'éclat du clic.
    pub(crate) pulse: Transition,
    pub(crate) pulsing: bool,
    /// L'onde d'un bouton : secondes depuis le clic.
    pub(crate) ripple: Option<f32>,
    /// Une valeur libre qui suit sa cible (interrupteur, indicateur d'onglet…).
    value: Follow,
    seen: u64,
}

impl Anim {
    /// Aux vitesses du thème en cours (celles de sa création : changer de thème ne les refait
    /// pas pour un composant déjà vu).
    fn new(frame: u64, motion: &Motion) -> Self {
        Self {
            hover: Follow::new(0.0, motion.hover),
            press: Follow::with_speeds(0.0, motion.press, motion.release),
            pulse: Transition::with(motion.click_pulse_s, 0.0, UI_OUT, UI_OUT),
            pulsing: false,
            ripple: None,
            value: Follow::new(f32::NAN, motion.unfold),
            seen: frame,
        }
    }
}

#[derive(Default)]
pub(crate) struct Memory {
    anims: HashMap<Id, Anim>,
    values: HashMap<Id, (Box<dyn Any + Send>, u64)>,
    pub(crate) frame: u64,
}

impl Memory {
    /// Les animations de `id`, marquées vues pour cette image.
    pub(crate) fn anim(&mut self, id: Id, motion: &Motion) -> &mut Anim {
        let frame = self.frame;
        let anim = self.anims.entry(id).or_insert_with(|| Anim::new(frame, motion));
        anim.seen = frame;
        anim
    }

    /// Oublie ce qui n'a pas servi depuis longtemps.
    pub(crate) fn end(&mut self) {
        let frame = self.frame;
        self.anims.retain(|_, a| frame - a.seen <= FORGET_FRAMES);
        self.values.retain(|_, (_, seen)| frame - *seen <= FORGET_FRAMES);
    }
}

impl Ui<'_> {
    /// L'onde d'un clic : sa progression de 0 à 1, tant qu'elle dure `duration` secondes.
    pub fn ripple(&mut self, id: Id, duration: f32) -> Option<f32> {
        let anim = self.state.memory.anims.get_mut(&id)?;
        match anim.ripple {
            Some(t) if t < duration => Some(t / duration),
            Some(_) => {
                anim.ripple = None;
                None
            }
            None => None,
        }
    }

    /// Une valeur animée propre au composant, qui rejoint `target` à la vitesse `speed` (la
    /// première fois, elle y est déjà).
    pub fn animate(&mut self, id: Id, target: f32, speed: f32) -> f32 {
        let dt = self.input.dt;
        let anim = self.state.memory.anim(id, &self.theme.motion);
        if anim.value.get().is_nan() {
            anim.value = Follow::new(target, speed);
        }
        anim.value.set_target(target);
        anim.value.advance(dt)
    }

    /// L'état propre d'un composant (texte d'un champ, liste ouverte…), créé au premier appel.
    pub fn memory<T: Default + Send + 'static>(&mut self, id: Id) -> &mut T {
        let memory = &mut self.state.memory;
        let frame = memory.frame;
        let entry = memory.values.entry(id).or_insert_with(|| (Box::new(T::default()), frame));
        if !entry.0.is::<T>() {
            *entry = (Box::new(T::default()), frame);
        }
        entry.1 = frame;
        entry.0.downcast_mut::<T>().expect("type vérifié")
    }
}

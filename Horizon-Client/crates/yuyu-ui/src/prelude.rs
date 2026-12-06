//! Ce qu'un écran utilise presque toujours, d'un seul `use yuyu_ui::prelude::*;` : le contexte,
//! le thème et ses mesures, les composants (modules et fonctions principales).

pub use crate::context::{id, id_with, Id, Response, Ui, UiState};
pub use crate::input::{Button, Input, InputQueue, Key};
pub use crate::theme::{fixed, space, Effects, GlassLevel, Metrics, Mode, Motion, Palette, Radius, Text, Theme};
pub use crate::widgets::{
    badge, button, checkbox, color_picker, dialog, dropdown, header, icon_button, icons, keybind, label, panel, progress, scroll_area, slider, surface, tabs, text_field, toggle,
};
pub use crate::widgets::{button_with, close_button, divider, nav_item, status_dot, toggle_with, Align, Dialog, FieldOptions, Icon, Surface, Variant};

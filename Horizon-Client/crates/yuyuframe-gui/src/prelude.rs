//! Ce qu'un écran utilise presque toujours, d'un seul `use yuyuframe_gui::prelude::*;` : les
//! types du dessin (rectangle, couleur, scène, texte) et, avec `ui`, le contexte, le thème et ses
//! mesures, les composants (modules et fonctions principales).

pub use crate::{Color, Face, Fill, Glass, Layout, Quad, Rect, Scene, Shadow, TextStyle};

#[cfg(feature = "ui")]
pub use crate::ui::context::{id, id_with, Id, Response, Ui, UiState};
#[cfg(feature = "ui")]
pub use crate::ui::input::{Button, Input, InputQueue, Key};
#[cfg(feature = "ui")]
pub use crate::ui::theme::{fixed, space, Effects, GlassLevel, Metrics, Mode, Motion, Palette, Radius, Text, Theme};
#[cfg(feature = "ui")]
pub use crate::ui::widgets::{
    badge, button, checkbox, color_picker, dialog, document, dropdown, gallery, header, icon_button, icons, image, keybind, label, link, panel, pixel_grid, progress, scroll_area, skeleton, slider,
    surface, tabs, text_field, title, toggle,
};
#[cfg(feature = "ui")]
pub use crate::ui::widgets::{
    button_with, close_button, display_title, display_title_colored, divider, nav_item, skeleton_lines, status_dot, toggle_with, Align, Block, Dialog, DocumentResponse, FieldOptions, Fit, Icon,
    ImageOptions, PixelGridResponse, Surface, Variant,
};

//! Un document par blocs (le rendu de `ModrinthMarkdown` du client Java, avec `InlineIconRow` et
//! `InlineBannerImage`) : titres, paragraphes en texte riche, puces, séparateurs, rangées d'images
//! et bannières, empilés dans une largeur. La lecture d'un format (le Markdown de Modrinth) reste à
//! l'écran : ici, seulement des blocs. À poser dans une zone qui défile : il rend sa hauteur.

use crate::image::{Remote, RemoteImages};
use crate::text::Span;
use crate::ui::context::{id_with, Id, Ui};
use crate::ui::theme::{Radius, Text};
use crate::ui::widgets::base::image::{image, Fit, ImageOptions, Source};
use crate::{Face, Fill, Quad, Rect};

/// Un bloc d'un document.
#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    /// Un titre, niveau 1 (le plus grand) à 3.
    Heading { level: u8, text: String },
    /// Un paragraphe : des morceaux de texte riche (liens compris).
    Paragraph(Vec<Span>),
    /// Une ligne de liste à puce, `depth` crans en retrait (0 = premier niveau).
    Item { spans: Vec<Span>, depth: u8 },
    /// Un trait de séparation.
    Separator,
    /// Une rangée de petites images (badges, logos) à hauteur fixe, chacune à son ratio, sans
    /// retour à la ligne (ce qui ne tient pas est laissé).
    Images { urls: Vec<String>, centered: bool },
    /// Une image sur toute la largeur, à son ratio (plafonnée en hauteur).
    Banner(String),
}

/// Ce qui est arrivé au document pendant l'image.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DocumentResponse {
    /// Sa hauteur, en pixels d'interface (pour la zone qui défile).
    pub height: f32,
    /// Le lien cliqué ([`Span::link`]), s'il y en a un.
    pub clicked_link: Option<u32>,
    /// Le lien sous le pointeur.
    pub hovered_link: Option<u32>,
}

/// Le document `blocks`, coin haut-gauche en `at`, dans la largeur `width`. Les images sont
/// demandées à `images`.
pub fn document(ui: &mut Ui<'_>, id: Id, at: [f32; 2], width: f32, blocks: &[Block], images: &RemoteImages) -> DocumentResponse {
    let theme = ui.theme;
    let p = theme.palette;
    let gap = theme.space(8.0);
    let mut y = at[1];
    let mut out = DocumentResponse::default();
    for (index, block) in blocks.iter().enumerate() {
        let block_id = id_with(id, index as u64);
        if index > 0 {
            y += gap;
        }
        match block {
            Block::Heading { level, text } => {
                let role = match level {
                    0 | 1 => Text::Title,
                    2 => Text::Subtitle,
                    _ => Text::CardTitle,
                };
                let laid = ui.text(text, &theme.text(role, Face::Strong), Some(width));
                ui.scene.push_text([at[0], y], &laid, p.text_primary);
                y += laid.size[1];
            }
            Block::Paragraph(spans) => {
                y += paragraph(ui, block_id, [at[0], y], width, spans, &mut out);
            }
            Block::Item { spans, depth } => {
                let indent = theme.space(14.0) * (f32::from(*depth) + 1.0);
                let style = theme.text(Text::Body, Face::Body);
                // La puce, centrée sur la première ligne.
                let line_h = style.size * style.line_height;
                let dot = theme.space(4.0);
                let dot_x = at[0] + indent - theme.space(9.0);
                let bullet = Rect::new(dot_x, y + (line_h - dot) / 2.0, dot, dot);
                ui.scene.push(Quad::new(bullet, Fill::Solid(p.text_secondary)).radius(dot / 2.0));
                y += paragraph(ui, block_id, [at[0] + indent, y], (width - indent).max(1.0), spans, &mut out);
            }
            Block::Separator => {
                let h = theme.hairline();
                ui.scene.push(Quad::new(Rect::new(at[0], y + gap / 2.0, width, h), Fill::Solid(p.divider)));
                y += gap + h;
            }
            Block::Images { urls, centered } => {
                let h = theme.space(28.0);
                let spacing = theme.space(8.0);
                let widths: Vec<f32> = urls
                    .iter()
                    .map(|url| match images.get(url) {
                        Remote::Ready(img) => {
                            let [w, ih] = img.size();
                            h * w as f32 / ih.max(1) as f32
                        }
                        _ => h,
                    })
                    .collect();
                // Ce qui tient sur la ligne.
                let mut shown = 0;
                let mut total = 0.0f32;
                for w in &widths {
                    let next = total + if shown > 0 { spacing } else { 0.0 } + w;
                    if next > width {
                        break;
                    }
                    total = next;
                    shown += 1;
                }
                let mut x = if *centered { at[0] + (width - total) / 2.0 } else { at[0] };
                let options = ImageOptions::default().fit(Fit::Contain).radius(theme.radius(Radius::Xs));
                for (i, url) in urls.iter().take(shown).enumerate() {
                    image(ui, id_with(block_id, i as u64), Rect::new(x, y, widths[i], h), Source::Remote(images, url), options);
                    x += widths[i] + spacing;
                }
                y += h;
            }
            Block::Banner(url) => {
                let ratio = match images.get(url) {
                    Remote::Ready(img) => {
                        let [w, h] = img.size();
                        h as f32 / w.max(1) as f32
                    }
                    _ => 9.0 / 16.0,
                };
                let h = (width * ratio).min(theme.space(320.0));
                let options = ImageOptions::default().fit(Fit::Contain).radius(theme.radius(Radius::Sm));
                image(ui, block_id, Rect::new(at[0], y, width, h), Source::Remote(images, url), options);
                y += h;
            }
        }
    }
    out.height = y - at[1];
    out
}

/// Un paragraphe de texte riche ; ses liens se survolent et se cliquent. Rend sa hauteur.
fn paragraph(ui: &mut Ui<'_>, id: Id, at: [f32; 2], width: f32, spans: &[Span], out: &mut DocumentResponse) -> f32 {
    let theme = ui.theme;
    let p = theme.palette;
    // Les liens à la couleur de l'accent, sauf s'ils en ont une à eux.
    let spans: Vec<Span> = spans
        .iter()
        .map(|s| if s.link.is_some() && s.color.is_none() { s.clone().color(p.accent_light()) } else { s.clone() })
        .collect();
    let style = theme.text(Text::Body, Face::Body);
    let laid = ui.text_rich(&spans, &style, Some(width));
    ui.scene.push_text(at, &laid, p.text_secondary);
    let has_links = spans.iter().any(|s| s.link.is_some());
    if has_links {
        let rect = Rect::new(at[0], at[1], laid.size[0].max(1.0), laid.size[1]);
        let r = ui.interact(id, rect);
        let local = ui.input.pointer.map(|q| [q[0] - at[0], q[1] - at[1]]);
        let link = if r.hovered { local.and_then(|q| laid.link_at(q)) } else { None };
        if link.is_some() {
            out.hovered_link = link;
        }
        if r.clicked && link.is_some() {
            out.clicked_link = link;
        }
    }
    laid.size[1]
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::ui::context::{id, UiState};
    use crate::ui::input::{Button, Event, InputQueue};
    use crate::ui::theme::Theme;
    use crate::Scene;

    fn blocks() -> Vec<Block> {
        vec![
            Block::Heading { level: 1, text: "Titre".into() },
            Block::Paragraph(vec![Span::new("Un lien ici "), Span::new("CLIQUER").link(7)]),
            Block::Separator,
            Block::Item { spans: vec![Span::new("Premier point")], depth: 0 },
            Block::Images { urls: vec!["https://a".into(), "https://b".into()], centered: false },
            Block::Banner("https://c".into()),
        ]
    }

    #[test]
    fn les_blocs_s_empilent_et_les_liens_se_cliquent() {
        let images = RemoteImages::with_fetch(Arc::new(|_: &str| Err("hors ligne".into())));
        let theme = Theme::default();
        let mut state = UiState::default();
        let mut q = InputQueue::default();
        let run = |q: &mut InputQueue, state: &mut UiState| {
            let mut scene = Scene::new([400.0, 800.0]);
            let mut ui = Ui::begin(&mut scene, &theme, q.frame(None, 1.0 / 60.0), state);
            let r = document(&mut ui, id("doc"), [0.0, 0.0], 400.0, &blocks(), &images);
            ui.finish();
            r
        };
        let first = run(&mut q, &mut state);
        assert!(first.height > 200.0, "{}", first.height);
        // Trouver le lien : la fin de la première ligne du paragraphe, juste sous le titre.
        let mut hit = None;
        'search: for y in (20..120).step_by(2) {
            for x in (0..400).step_by(4) {
                q.push(Event::Pointer([x as f32, y as f32]));
                run(&mut q, &mut state);
                if run(&mut q, &mut state).hovered_link == Some(7) {
                    hit = Some([x as f32, y as f32]);
                    break 'search;
                }
            }
        }
        assert!(hit.is_some(), "le lien se survole");
        q.push(Event::Press(Button::Primary));
        run(&mut q, &mut state);
        q.push(Event::Release(Button::Primary));
        assert_eq!(run(&mut q, &mut state).clicked_link, Some(7));
    }
}

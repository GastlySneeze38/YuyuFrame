//! La page du texte : tailles, graisses, langues, retour à la ligne, alignements, défilement.

use yuyuframe_gui::layout::style::{column, grow, row, text as text_style};
use yuyuframe_gui::layout::taffy::prelude::{auto, length, AlignItems, NodeId, Size, Style};
use yuyuframe_gui::{Color, Face, Fill, Layout, Quad, Rect, Scene, TextAlign, TextCache, TextStyle};

use crate::ui::{CARD, LINE, MUTED, TEXT, VIOLET};

pub fn draw(scene: &mut Scene, area: Rect, time: f32, texts: &mut TextCache) {
    const SIZES: [f32; 6] = [7.0, 8.0, 10.0, 12.0, 16.0, 20.0];
    const LANGUAGES: [&str; 6] = [
        "Français : Ça, été, où, œuvre — à bientôt !",
        "Deutsch : Größe, Straße, Übung",
        "Polski : Zażółć gęślą jaźń",
        "Русский : Съешь же ещё этих булок",
        "Español : ¿Qué tal, señor? ¡Olé!",
        "Português : Ação, coração, não",
    ];
    let mut layout = Layout::new();
    let mut colored: Vec<(NodeId, Color)> = Vec::new();
    let mut add = |layout: &mut Layout, text: &str, style: TextStyle, color: Color| {
        let node = layout.text(text_style(), text, style);
        colored.push((node, color));
        node
    };

    // Colonne de gauche : tailles et graisses.
    let mut left = vec![add(&mut layout, "Tailles", TextStyle::new(9.0, Face::Strong), VIOLET)];
    for size in SIZES {
        left.push(add(&mut layout, &format!("{size} px — Portez ce vieux whisky"), TextStyle::new(size, Face::Body), TEXT));
    }
    left.push(add(&mut layout, "Graisses", TextStyle::new(9.0, Face::Strong), VIOLET));
    left.push(add(&mut layout, "Geist Regular : le texte courant", TextStyle::new(10.0, Face::Body), TEXT));
    left.push(add(&mut layout, "Geist SemiBold : les libellés", TextStyle::new(10.0, Face::Strong), TEXT));
    left.push(add(&mut layout, "UNBOUNDED : LES TITRES", TextStyle::new(10.0, Face::Display), TEXT));
    let left_col = layout.node(grow(column(4.0)), &left);

    // Colonne de droite : langues, paragraphe, défilement.
    let mut right = vec![add(&mut layout, "Langues", TextStyle::new(9.0, Face::Strong), VIOLET)];
    for line in LANGUAGES {
        right.push(add(&mut layout, line, TextStyle::new(8.0, Face::Body), TEXT));
    }
    right.push(add(&mut layout, "Retour à la ligne et alignements", TextStyle::new(9.0, Face::Strong), VIOLET));
    let paragraph = "Le texte revient à la ligne dans la largeur de sa colonne, que Taffy lui donne. Il se mesure avec la même mise en forme que celle qui le dessine.";
    right.push(add(&mut layout, paragraph, TextStyle::new(7.5, Face::Body), MUTED));
    right.push(add(&mut layout, "Centré, dans toute la largeur", TextStyle::new(8.0, Face::Strong).align(TextAlign::Center), TEXT));
    right.push(add(&mut layout, "À droite", TextStyle::new(8.0, Face::Body).align(TextAlign::Right), TEXT));
    let scroller = layout.leaf(Style { size: Size { width: auto(), height: length(40.0) }, flex_shrink: 0.0, ..Style::default() });
    right.push(scroller);
    let right_col = layout.node(grow(column(4.0)), &right);

    let root = layout.node(Style { size: Size { width: length(area.w), height: length(area.h) }, align_items: Some(AlignItems::START), ..row(16.0) }, &[left_col, right_col]);
    layout.compute(root, [area.w, area.h], texts);

    for (node, color) in colored {
        if let Some(laid) = layout.text_of(node, texts) {
            let r = layout.rect(node);
            scene.push_text([area.x + r.x, area.y + r.y], &laid, color);
        }
    }

    // Un texte qui défile dans un cadre à découpe arrondie : les lignes passent sous les coins.
    let frame = layout.rect(scroller);
    let frame = Rect::new(area.x + frame.x, area.y + frame.y, frame.w, frame.h);
    scene.push(Quad::new(frame, Fill::Solid(CARD)).radius(10.0).border(1.0, LINE));
    let long = "Ce texte défile dans un cadre : ce qui sort du cadre est découpé, coins arrondis compris, par le GPU (ou au rectangle par le jeu, moteur de repli). Les lignes passent sous le bord sans le traverser. Puis tout recommence, en boucle.";
    let laid = texts.get(long, &TextStyle::new(7.5, Face::Body), Some((frame.w - 16.0).max(10.0)));
    let travel = laid.size[1] + frame.h;
    let offset = (time * 8.0) % travel;
    scene.push_clip_rounded(frame.inset(1.0), 9.0);
    scene.push(Quad::new(Rect::new(frame.x, frame.y + frame.h - offset - 6.0, frame.w, 4.0), Fill::Solid(VIOLET.with_alpha(0.6))));
    scene.push_text([frame.x + 4.0, frame.y + frame.h - offset], &laid, TEXT);
    scene.pop_clip();
}

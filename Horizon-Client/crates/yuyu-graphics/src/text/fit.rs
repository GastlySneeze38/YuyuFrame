//! L'ajustement d'un texte à une largeur (`UiText.fit` du client Java) : un titre ou un pseudo qui
//! rapetisse pour tenir sur sa ligne plutôt que d'être coupé.

use super::{layout, TextStyle};

/// Le style de `style` dont la taille est réduite (jusqu'à `min_size` au plus) pour que `text`
/// tienne sur une ligne de `max_width`. Rend le style tel quel s'il tient déjà.
///
/// La largeur d'un texte est presque proportionnelle à sa taille : une règle de trois donne la
/// taille, une ou deux vérifications rattrapent ce que l'approche manque (crénage, arrondis).
pub fn fit(text: &str, style: &TextStyle, max_width: f32, min_size: f32) -> TextStyle {
    let mut out = *style;
    if max_width.is_nan() || max_width <= 0.0 || style.size.is_nan() || style.size <= 0.0 {
        return out;
    }
    let min_size = min_size.clamp(1.0, style.size);
    let mut width = layout(text, &out, None).size[0];
    for _ in 0..3 {
        if width <= max_width || out.size <= min_size {
            break;
        }
        // Un peu sous la règle de trois, pour finir du bon côté.
        out.size = (out.size * max_width / width * 0.995).max(min_size);
        width = layout(text, &out, None).size[0];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::Face;

    #[test]
    fn un_titre_trop_large_rapetisse_pour_tenir() {
        let style = TextStyle::new(32.0, Face::Display);
        let fitted = fit("CLASSEMENT DE LA SAISON", &style, 200.0, 8.0);
        assert!(fitted.size < 32.0);
        assert!(layout("CLASSEMENT DE LA SAISON", &fitted, None).size[0] <= 200.0);
        assert!(fitted.size > 10.0, "pas plus petit qu'il ne faut : {}", fitted.size);
        assert_eq!(fit("OK", &style, 200.0, 8.0), style, "ce qui tient ne bouge pas");
        assert_eq!(fit("CLASSEMENT DE LA SAISON", &style, 20.0, 12.0).size, 12.0, "jamais sous le minimum");
    }
}

//! Les réglages du client au format `.properties` de Java, comme ceux de l'agent : le launcher les
//! lit et les écrit déjà (`Backend/src/instances/settings/agent_options.rs`), donc il n'a rien de
//! nouveau à apprendre pour régler le client Horizon sans lancer le jeu.
//!
//! On écrit comme `Properties.store` : tout ce qui sort de l'ASCII imprimable devient `\uXXXX`.
//! Le fichier est donc de l'ASCII pur, et se lit pareil en ISO-8859-1 (le launcher) et en UTF-8
//! (le jeu, qui donne le texte des fichiers de `config/`).

/// Des réglages, dans l'ordre du fichier. Une clé n'y figure qu'une fois.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Properties {
    entries: Vec<(String, String)>,
}

impl Properties {
    /// Vide. Constant, pour pouvoir servir de valeur de départ à un `static`.
    pub const fn new() -> Self {
        Self { entries: Vec::new() }
    }

    /// Lit un fichier. Une ligne illisible est ignorée, jamais une erreur : un fichier abîmé ne
    /// doit pas empêcher le client de démarrer, il retombe sur ses valeurs par défaut.
    pub fn parse(text: &str) -> Self {
        let mut out = Self::new();
        for line in logical_lines(text) {
            let (key, value) = split_entry(&line);
            out.set(&unescape(key), &unescape(value));
        }
        out
    }

    /// Le texte du fichier, une ligne par réglage, dans l'ordre.
    pub fn to_text(&self) -> String {
        let mut out = String::from("#YuyuFrame - options du client Horizon\n");
        for (key, value) in &self.entries {
            out.push_str(&escape(key, true));
            out.push('=');
            out.push_str(&escape(value, false));
            out.push('\n');
        }
        out
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    /// Pose une valeur : remplace celle de la clé, sinon l'ajoute à la fin.
    pub fn set(&mut self, key: &str, value: &str) {
        match self.entries.iter_mut().find(|(k, _)| k == key) {
            Some(entry) => entry.1 = value.to_string(),
            None => self.entries.push((key.to_string(), value.to_string())),
        }
    }

    pub fn remove(&mut self, key: &str) {
        self.entries.retain(|(k, _)| k != key);
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.entries.iter().map(|(k, v)| (k.as_str(), v.as_str()))
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Les lignes logiques : commentaires et lignes vides retirés, lignes continuées (`\` final en
/// nombre impair) recollées sans les blancs de tête de la suite.
fn logical_lines(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current: Option<String> = None;
    for raw in text.lines() {
        let trimmed = raw.trim_start_matches(BLANKS);
        let line = match current.take() {
            Some(mut start) => {
                start.push_str(trimmed);
                start
            }
            None => {
                if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('!') {
                    continue;
                }
                trimmed.to_string()
            }
        };
        let trailing = line.chars().rev().take_while(|c| *c == '\\').count();
        if trailing % 2 == 1 {
            current = Some(line[..line.len() - 1].to_string());
        } else {
            out.push(line);
        }
    }
    if let Some(last) = current {
        out.push(last);
    }
    out
}

const BLANKS: [char; 3] = [' ', '\t', '\u{c}'];

/// Sépare la clé de la valeur : au premier `=`, `:` ou blanc non échappé, blancs autour compris.
fn split_entry(line: &str) -> (&str, &str) {
    let mut escaped = false;
    for (i, c) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match c {
            '\\' => escaped = true,
            '=' | ':' => return (&line[..i], line[i + 1..].trim_start_matches(BLANKS)),
            ' ' | '\t' | '\u{c}' => {
                // Une clé finie par un blanc peut encore être suivie de son `=` ou `:`.
                let rest = line[i..].trim_start_matches(BLANKS);
                let rest = rest.strip_prefix(['=', ':']).unwrap_or(rest);
                return (&line[..i], rest.trim_start_matches(BLANKS));
            }
            _ => {}
        }
    }
    (line, "")
}

fn unescape(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('f') => out.push('\u{c}'),
            Some('u') => {
                let hex: String = chars.by_ref().take(4).collect();
                match u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                    Some(decoded) => out.push(decoded),
                    // `\uXXXX` d'une moitié de paire ou mal formé : gardé tel quel.
                    None => {
                        out.push_str("\\u");
                        out.push_str(&hex);
                    }
                }
            }
            Some(other) => out.push(other),
            None => {}
        }
    }
    recombine_surrogates(out)
}

/// Java écrit un caractère hors du plan de base en deux `\uXXXX` (une paire de demi-caractères),
/// que `unescape` laisse tels quels : on les recolle ici.
fn recombine_surrogates(text: String) -> String {
    if !text.contains("\\u") {
        return text;
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(at) = rest.find("\\u") {
        out.push_str(&rest[..at]);
        let pair = rest.get(at + 2..at + 6).zip(rest.get(at + 8..at + 12)).filter(|_| rest.get(at + 6..at + 8) == Some("\\u"));
        let decoded = pair.and_then(|(hi, lo)| {
            let hi = u16::from_str_radix(hi, 16).ok()?;
            let lo = u16::from_str_radix(lo, 16).ok()?;
            char::decode_utf16([hi, lo]).next()?.ok()
        });
        match decoded {
            Some(c) => {
                out.push(c);
                rest = &rest[at + 12..];
            }
            None => {
                out.push_str("\\u");
                rest = &rest[at + 2..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn escape(text: &str, is_key: bool) -> String {
    let mut out = String::with_capacity(text.len());
    for (i, c) in text.chars().enumerate() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\u{c}' => out.push_str("\\f"),
            '=' | ':' | '#' | '!' => {
                out.push('\\');
                out.push(c);
            }
            ' ' if is_key || i == 0 => out.push_str("\\ "),
            ' '..='~' => out.push(c),
            _ => {
                let mut units = [0u16; 2];
                for unit in c.encode_utf16(&mut units) {
                    out.push_str(&format!("\\u{unit:04X}"));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lit_les_reglages_de_l_agent() {
        let p = Properties::parse("#commentaire\nfps.enabled=true\nfps.hud.anchor : TOP_LEFT\n\nfps.setting.couleur #FFFFFF\n");
        assert_eq!(p.get("fps.enabled"), Some("true"));
        assert_eq!(p.get("fps.hud.anchor"), Some("TOP_LEFT"));
        assert_eq!(p.get("fps.setting.couleur"), Some("#FFFFFF"));
        assert_eq!(p.len(), 3);
    }

    #[test]
    fn aller_retour_avec_accents_et_signes() {
        let mut p = Properties::new();
        p.set("chat.setting.préfixe", " a=b:c #! é 😀\\");
        p.set("clé avec espace", "x");
        let text = p.to_text();
        assert!(text.is_ascii(), "{text}");
        assert_eq!(Properties::parse(&text), p);
    }

    #[test]
    fn comme_java_pour_les_caracteres_hors_ascii() {
        let mut p = Properties::new();
        p.set("k", "é😀");
        assert!(p.to_text().ends_with("k=\\u00E9\\uD83D\\uDE00\n"));
    }

    #[test]
    fn lignes_continuees() {
        let p = Properties::parse("liste=a,\\\n    b,\\\n    c\nautre=1\n");
        assert_eq!(p.get("liste"), Some("a,b,c"));
        assert_eq!(p.get("autre"), Some("1"));
    }

    #[test]
    fn la_derniere_valeur_l_emporte_et_l_ordre_reste() {
        let mut p = Properties::parse("a=1\nb=2\na=3\n");
        assert_eq!(p.iter().collect::<Vec<_>>(), [("a", "3"), ("b", "2")]);
        p.remove("a");
        assert_eq!(p.iter().collect::<Vec<_>>(), [("b", "2")]);
    }

    #[test]
    fn une_cle_sans_valeur() {
        let p = Properties::parse("seule\n");
        assert_eq!(p.get("seule"), Some(""));
    }
}

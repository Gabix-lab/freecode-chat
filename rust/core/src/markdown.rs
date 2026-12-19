//! Minimális markdown: kódbblokkok, **félkövér** és `inline kód`.
//! A szolgáltatás válaszai markdownban jönnek; ez a modul szakaszokra és
//! stílusdarabokra bontja a szöveget, amit a felület jelenít meg.

/// Egy szövegrész stílusa a normál (nem kódblokk) szakaszban.
#[derive(Clone, Debug, PartialEq)]
pub enum Inline {
    Text(String),
    Bold(String),
    Code(String),
}

impl Inline {
    pub fn text(&self) -> &str {
        match self {
            Inline::Text(t) | Inline::Bold(t) | Inline::Code(t) => t,
        }
    }
}

/// A megjelenítendő szakasz: vagy kódblokk, vagy formázott szöveg.
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub code: bool,
    /// A szakasz teljes szövege (kódblokknál a kód, szövegnél a jelölők
    /// nélküli szöveg).
    pub text: String,
    /// Szövegszakasznál a stílusdarabok; kódblokknál üres.
    pub spans: Vec<Inline>,
}

/// A markdown szöveg feldolgozása megjeleníthető szakaszokká.
///
/// A ``` jelölések közötti rész kódblokk: az első sor (a nyelv megnevezése)
/// kimarad. Az üres szakaszok nem kerülnek a listába.
pub fn parse(source: &str) -> Vec<Section> {
    let mut out = Vec::new();
    for (index, raw) in source.split("```").enumerate() {
        let is_code = index % 2 == 1;
        if is_code {
            let trimmed = raw.trim_matches('\n');
            let body = match trimmed.find('\n') {
                Some(pos) => &trimmed[pos + 1..],
                None => trimmed,
            };
            if body.trim().is_empty() {
                continue;
            }
            out.push(Section {
                code: true,
                text: body.to_string(),
                spans: Vec::new(),
            });
        } else {
            let trimmed = raw.trim_matches('\n');
            if trimmed.trim().is_empty() {
                continue;
            }
            let spans = parse_inline(trimmed);
            let mut text = String::new();
            for span in &spans {
                text.push_str(span.text());
            }
            out.push(Section {
                code: false,
                text,
                spans,
            });
        }
    }
    out
}

fn parse_inline(text: &str) -> Vec<Inline> {
    let mut spans: Vec<Inline> = Vec::new();
    let mut plain = String::new();
    let mut i = 0usize;
    while i < text.len() {
        let rest = &text[i..];
        if rest.starts_with("**") {
            match text[i + 2..].find("**") {
                Some(rel) if rel > 0 => {
                    flush_plain(&mut plain, &mut spans);
                    let end = i + 2 + rel;
                    spans.push(Inline::Bold(text[i + 2..end].to_string()));
                    i = end + 2;
                }
                _ => {
                    let ch = rest.chars().next().unwrap();
                    plain.push(ch);
                    i += ch.len_utf8();
                }
            }
        } else if rest.starts_with('`') {
            match text[i + 1..].find('`') {
                Some(rel) if rel > 0 => {
                    flush_plain(&mut plain, &mut spans);
                    let end = i + 1 + rel;
                    spans.push(Inline::Code(text[i + 1..end].to_string()));
                    i = end + 1;
                }
                _ => {
                    plain.push('`');
                    i += 1;
                }
            }
        } else {
            let ch = rest.chars().next().unwrap();
            plain.push(ch);
            i += ch.len_utf8();
        }
    }
    flush_plain(&mut plain, &mut spans);
    spans
}

fn flush_plain(plain: &mut String, spans: &mut Vec<Inline>) {
    if !plain.is_empty() {
        spans.push(Inline::Text(std::mem::take(plain)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_text_and_code_blocks() {
        let source = "Előtte\n```rust\nfn main() {\n    println!(\"Szia\");\n}\n```\nUtótte";
        let sections = parse(source);
        assert_eq!(3, sections.len());
        assert!(!sections[0].code);
        assert_eq!("Előtte", sections[0].text);
        assert!(sections[1].code);
        assert_eq!("fn main() {\n    println!(\"Szia\");\n}", sections[1].text);
        assert!(sections[1].spans.is_empty());
        assert_eq!("Utótte", sections[2].text);
    }

    #[test]
    fn inline_bold_and_code_spans() {
        let sections = parse("Szia **világ**, ez `kód` itt.");
        assert_eq!(1, sections.len());
        assert_eq!(
            vec![
                Inline::Text("Szia ".to_string()),
                Inline::Bold("világ".to_string()),
                Inline::Text(", ez ".to_string()),
                Inline::Code("kód".to_string()),
                Inline::Text(" itt.".to_string()),
            ],
            sections[0].spans
        );
        assert_eq!("Szia világ, ez kód itt.", sections[0].text);
    }

    #[test]
    fn unclosed_markers_stay_literal() {
        let sections = parse("Csillag ** és `jel");
        assert_eq!(1, sections.len());
        assert_eq!(
            vec![Inline::Text("Csillag ** és `jel".to_string())],
            sections[0].spans
        );
        assert_eq!("Csillag ** és `jel", sections[0].text);

        let empty_bold = parse("****");
        assert_eq!(1, empty_bold.len());
        assert_eq!(
            vec![Inline::Text("****".to_string())],
            empty_bold[0].spans
        );
    }

    #[test]
    fn empty_and_blank_sections_are_skipped() {
        assert!(parse("").is_empty());
        assert!(parse("  \n\n").is_empty());
        assert!(parse("```\n\n```").is_empty());
        let sections = parse("```\ncsak kód\n```");
        assert_eq!(1, sections.len());
        assert!(sections[0].code);
        // Nyelves sor nélkül az egész sor a kód.
        assert_eq!("csak kód", sections[0].text);
    }

    #[test]
    fn code_without_language_line_keeps_first_line() {
        let sections = parse("```\nlet x = 1;\n```");
        assert_eq!(1, sections.len());
        assert!(sections[0].code);
        assert_eq!("let x = 1;", sections[0].text);
    }

    #[test]
    fn multibyte_characters_are_preserved() {
        let sections = parse("Árvíztűrő **tükörfúrógép** `őű`.");
        assert_eq!(
            vec![
                Inline::Text("Árvíztűrő ".to_string()),
                Inline::Bold("tükörfúrógép".to_string()),
                Inline::Text(" ".to_string()),
                Inline::Code("őű".to_string()),
                Inline::Text(".".to_string()),
            ],
            sections[0].spans
        );
    }
}

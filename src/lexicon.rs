use Class::*;
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Owner,
    Pronoun,
    Verb,
    Negation,
    Condition,
    Correction,
    Query,
    Question,
    Noun,
    Classifier,
    Number,
}

#[derive(Debug, Clone)]
pub struct Evidence {
    pub span: Range<usize>,
    pub surface: String,
    pub class: Class,
    pub concept: String,
    pub compatibility: Option<String>,
}

pub struct Lexicon(Vec<Evidence>);
impl Lexicon {
    pub fn load(extra: &str) -> Result<Self, String> {
        let mut rows: Vec<Evidence> = vec![];
        for line in include_str!("../resources/thai.txt")
            .lines()
            .chain(extra.lines())
        {
            let fields: Vec<_> = line.split_whitespace().collect();
            if fields.is_empty() {
                continue;
            }
            let error = || format!("invalid resource row {line:?}");
            let [surface, kind, id, link] = fields[..] else {
                return Err(error());
            };
            let class = match (kind, id) {
                ("owner", _) => Owner,
                ("pronoun", "third") => Pronoun,
                ("verb", "possess") => Verb,
                ("negation", "not") => Negation,
                ("condition", "if") => Condition,
                ("correction", "replace") => Correction,
                ("query", "how_many") => Query,
                ("question", "polar" | "mark") => Question,
                ("noun", _) => Noun,
                ("classifier", _) => Classifier,
                ("number", n)
                    if n.bytes().all(|b| b.is_ascii_digit()) && n.parse::<u32>().is_ok() =>
                {
                    Number
                }
                _ => return Err(error()),
            };
            if !id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
                || (class == Noun) != (link != "-")
                || surface.starts_with(is_digit)
                || rows.iter().any(|r| {
                    r.class == class
                        && ((r.surface == surface && r.concept == id)
                            || (class == Noun
                                && r.concept == id
                                && r.compatibility.as_deref() != Some(link)))
                })
            {
                return Err(error());
            }
            rows.push(Evidence {
                span: 0..0,
                surface: surface.into(),
                class,
                concept: id.into(),
                compatibility: (class == Noun).then(|| link.into()),
            });
        }
        for r in &rows {
            if let Some(c) = &r.compatibility
                && !rows
                    .iter()
                    .any(|x| x.class == Classifier && x.concept == *c)
            {
                return Err(format!("missing classifier {c}"));
            }
        }
        Ok(Self(rows))
    }
    pub fn label<'a>(&'a self, class: Class, id: &'a str) -> &'a str {
        self.0
            .iter()
            .find(|r| r.class == class && r.concept == id)
            .map_or(id, |r| r.surface.as_str())
    }
    pub fn scan(&self, input: &str) -> Vec<Evidence> {
        let mut edges = vec![];
        let mut digits_end = 0;
        for (i, c) in input.char_indices() {
            if i < digits_end || c.is_whitespace() {
                continue;
            }
            let tail = &input[i..];
            if is_digit(c) {
                let raw = &tail[..tail.find(|c| !is_digit(c)).unwrap_or(tail.len())];
                digits_end = i + raw.len();
                let ascii: String = raw
                    .chars()
                    .map(|c| {
                        if c.is_ascii() {
                            c
                        } else {
                            char::from(b'0' + (c as u32 - '๐' as u32) as u8)
                        }
                    })
                    .collect();
                if let Ok(n) = ascii.parse::<u32>() {
                    edges.push(Evidence {
                        span: i..digits_end,
                        surface: raw.into(),
                        class: Number,
                        concept: n.to_string(),
                        compatibility: None,
                    });
                }
            } else {
                for row in &self.0 {
                    if tail.starts_with(&row.surface) {
                        edges.push(Evidence {
                            span: i..i + row.surface.len(),
                            ..row.clone()
                        });
                    }
                }
            }
        }
        edges
    }
}
fn is_digit(c: char) -> bool {
    c.is_ascii_digit() || ('๐'..='๙').contains(&c)
}

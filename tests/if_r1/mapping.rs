// ชุดวิจัยแยก ไม่มีการสร้าง Session หรือแก้ Turn ของผู้ใช้
use super::{Class, Lexicon, Transformation};
pub use Origin::*;
use std::ops::Range;
type Span = Range<usize>;
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum Origin {
    Copy,
    Join,
    Split,
}
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum Policy {
    Exact,
    Join,
    Split,
}
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct Limits {
    pub bytes: usize,
    pub derived: usize,
    pub segments: usize,
    pub changes: usize,
    pub probes: usize,
    pub attempts: usize,
    pub steps: usize,
    pub hits: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            bytes: 1024,
            derived: 2048,
            segments: 1024,
            changes: 341,
            probes: 32,
            attempts: 64,
            steps: 4096,
            hits: 128,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    Protected,
    Boundary,
    Resource,
    Incomplete(&'static str),
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LexicalRow {
    pub class: Class,
    pub concept: String,
    pub compatibility: Option<String>,
    pub form: Transformation,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub src: Span,
    pub derived: bool,
    // แยกรูปที่ใช้ค้นจาก RAW[src] ไม่ใช้ span ของแม่แบบในคลัง
    pub lookup: String,
    pub row: LexicalRow,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report<'a> {
    pub raw: &'a str,
    pub text: String,
    pub map: Vec<(Span, Span, Origin)>,
    base: &'static str,
    extra: &'a str,
    policy: Policy,
    limits: Limits,
    probes: Vec<Span>,
    pub changed: usize,
    pub attempts: usize,
    pub steps: usize,
    pub hits: Vec<Hit>,
}
impl Report<'_> {
    // อนุญาตเฉพาะช่วงไม่ว่างที่เริ่มและจบตรงขอบกลุ่มในแผนที่เดียวกัน
    fn translate(&self, q: Span, reverse: bool) -> Option<Span> {
        if q.is_empty() {
            return None;
        }
        let pair = |(s, d, _): &(Span, Span, Origin)| {
            if reverse {
                (d.clone(), s.clone())
            } else {
                (s.clone(), d.clone())
            }
        };
        let start = self
            .map
            .iter()
            .map(pair)
            .find(|(a, _)| a.start == q.start)?
            .1
            .start;
        let end = self
            .map
            .iter()
            .map(pair)
            .find(|(a, _)| a.end == q.end)?
            .1
            .end;
        Some(start..end)
    }
    pub fn project(&self, q: Span) -> Option<Span> {
        self.translate(q, true)
    }
    pub fn forward(&self, q: Span) -> Option<Span> {
        self.translate(q, false)
    }
    pub fn compatible(&self, path: &[(Span, Span)]) -> bool {
        !path.is_empty()
            && path.len() <= self.map.len()
            && path
                .iter()
                .all(|(src, dst)| self.forward(src.clone()).as_ref() == Some(dst))
            && path.windows(2).all(|p| p[0].0.end <= p[1].0.start)
    }
    // การทับซ้อนของทางคำในผลตรวจเดียวกัน ไม่รับรองว่าเป็นคู่แข่งทางความหมาย
    pub fn rivals(&self, i: usize, j: usize) -> bool {
        let (Some(a), Some(b)) = (self.hits.get(i), self.hits.get(j)) else {
            return false;
        };
        a.src.start < b.src.end
            && b.src.start < a.src.end
            && (a.src != b.src
                || a.row.class != b.row.class
                || a.row.concept != b.row.concept
                || a.row.compatibility != b.row.compatibility)
    }
    pub fn replay(
        &self,
        raw: &str,
        extra: &str,
        policy: Policy,
        limits: Limits,
        q: &[Span],
    ) -> bool {
        diagnose(raw, extra, policy, limits, q).as_ref() == Ok(self)
    }
}

// เฉพาะช่วง RAW ที่ผู้ทดลองระบุ ไม่ตัดคำหรือเสนอทางอ่านให้ Engine
pub fn diagnose<'a>(
    raw: &'a str,
    extra: &'a str,
    policy: Policy,
    limits: Limits,
    q: &[Span],
) -> Result<Report<'a>, Failure> {
    use Failure::*;
    let hard = Limits::default();
    macro_rules! guard {
        ($field:ident,$required:expr) => {
            if $required > limits.$field.min(hard.$field) {
                return Err(Incomplete(stringify!($field)));
            }
        };
    }
    guard!(bytes, raw.len());
    guard!(probes, q.len());
    if extra.len() > 4096 {
        return Err(Incomplete("resource"));
    }
    if raw.contains(['«', '»']) {
        return Err(Protected);
    }
    let mut r = Report {
        raw,
        text: String::new(),
        map: vec![],
        base: include_str!("../../resources/thai.txt"),
        extra,
        policy,
        limits,
        probes: q.to_vec(),
        changed: 0,
        attempts: 0,
        steps: 0,
        hits: vec![],
    };
    let mut i = 0;
    while i < raw.len() {
        guard!(segments, r.map.len() + 1);
        let tail = &raw[i..];
        let (width, out, kind) = match policy {
            Policy::Join if tail.starts_with("\u{e4d}\u{e32}") => (6, "\u{e33}", Join),
            Policy::Split if tail.starts_with('\u{e33}') => (3, "\u{e4d}\u{e32}", Split),
            _ => {
                let n = tail.chars().next().unwrap().len_utf8();
                (n, &tail[..n], Copy)
            }
        };
        if kind != Copy {
            guard!(changes, r.changed + 1);
            r.changed += 1
        }
        let j = r.text.len();
        guard!(derived, j + out.len());
        r.text.push_str(out);
        r.map.push((i..i + width, j..r.text.len(), kind));
        i += width;
    }
    if q.is_empty() {
        return Ok(r);
    }
    // สร้างคลังแยกต่อคำขอที่มีช่วงค้น ไม่แชร์งบหรือเก็บข้ามรอบ
    let lex = Lexicon::load(extra).map_err(|_| Resource)?;
    for src in q {
        let dst = r.forward(src.clone()).ok_or(Boundary)?;
        let original = &raw[src.clone()];
        let mapped = &r.text[dst];
        for (word, derived) in [(original, false), (mapped, true)] {
            if derived && word == original {
                continue;
            }
            guard!(attempts, r.attempts + 1);
            r.attempts += 1;
            let mut overflow = false;
            lex.visit_exact(
                word,
                || {
                    if r.steps >= limits.steps.min(hard.steps) {
                        return Err("steps");
                    }
                    r.steps += 1;
                    Ok(())
                },
                |row| {
                    if r.hits.len() >= limits.hits.min(hard.hits) {
                        overflow = true
                    } else {
                        r.hits.push(Hit {
                            src: src.clone(),
                            derived,
                            lookup: word.to_owned(),
                            row: LexicalRow {
                                class: row.class,
                                concept: row.concept.clone(),
                                compatibility: row.compatibility.clone(),
                                form: row.transformation,
                            },
                        })
                    }
                },
            )
            .map_err(Incomplete)?;
            if overflow {
                return Err(Incomplete("hits"));
            }
        }
    }
    Ok(r)
}

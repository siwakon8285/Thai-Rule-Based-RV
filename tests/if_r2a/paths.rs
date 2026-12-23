// ตรวจเฉพาะช่วงและลำดับที่ผู้ทดลองส่งเข้ามา ไม่แบ่งคำหรือสร้าง Candidate
use super::{
    Lexicon,
    mapping::{Failure, Hit, LexicalRow, Limits, Origin, Policy, Report, diagnose},
};
use std::{collections::BTreeMap, ops::Range};
type Span = Range<usize>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cap {
    pub groups: usize,
    pub projections: usize,
    pub bytes: usize,
    pub lookups: usize,
    pub steps: usize,
    pub edges: usize,
    pub checks: usize,
    pub states: usize,
}
impl Default for Cap {
    fn default() -> Self {
        Self {
            groups: 6,
            projections: 2048,
            bytes: 131072,
            lookups: 512,
            steps: 16384,
            edges: 512,
            checks: 8192,
            states: 2048,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Unsupported,
    Invalid,
    Incomplete(&'static str),
}
impl From<Failure> for Fault {
    fn from(f: Failure) -> Self {
        match f {
            Failure::Protected => Self::Unsupported,
            Failure::Incomplete(kind) => Self::Incomplete(kind),
            Failure::Resource | Failure::Boundary => Self::Invalid,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Study<'a> {
    pub exact: Report<'a>,
    pub derived: Result<Graph, Fault>,
}
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Work {
    pub projections: usize,
    pub bytes: usize,
    pub lookups: usize,
    pub steps: usize,
    pub edges: usize,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Graph {
    raw: String,
    pub groups: Vec<(Span, Origin)>,
    pub probes: Vec<Probe>,
    pub work: Work,
    cap: Cap,
    all: u64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Probe {
    src: Span,
    pub blocked: u64,
    pub miss: u64,
    pub edges: Vec<Edge>,
}
// บิตที่ w ระบุว่าชุดการเลือก w รองรับคำนี้ ใน w บิตกลุ่ม 0 คือคัดลอก 1 คือแปลง
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edge {
    pub hit: Hit,
    pub support: u64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Path {
    pub picks: Vec<usize>,
    pub support: u64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trace {
    pub slots: Vec<usize>,
    pub absent: Vec<usize>,
    pub paths: Vec<Path>,
    pub states: usize,
    pub checks: usize,
}

macro_rules! spend {
    ($work:ident,$cap:expr,$field:ident,$amount:expr) => {{
        let n = $amount;
        if $work.$field + n > ($cap).$field.min(Cap::default().$field) {
            return Err(Fault::Incomplete(stringify!($field)));
        }
        $work.$field += n;
    }};
}

pub fn study<'a>(raw: &'a str, extra: &'a str, q: &[Span], cap: Cap) -> Result<Study<'a>, Fault> {
    // ค้นฐานด้วย Copy เท่านั้น ไม่ให้การฉายขอบหรืองบส่วนขยายตัดหลักฐานเดิม
    let exact = diagnose(raw, extra, Policy::Exact, Limits::default(), q)?;
    let derived = extend(&exact, extra, q, cap);
    Ok(Study { exact, derived })
}

fn extend(exact: &Report<'_>, extra: &str, q: &[Span], cap: Cap) -> Result<Graph, Fault> {
    let raw = exact.raw;
    let mut groups = vec![];
    for policy in [Policy::Join, Policy::Split] {
        let m = diagnose(raw, extra, policy, Limits::default(), &[])?;
        for (src, _, kind) in m.map {
            if kind != Origin::Copy {
                if groups.len() >= cap.groups.min(Cap::default().groups) {
                    return Err(Fault::Incomplete("groups"));
                }
                groups.push((src, kind));
            }
        }
    }
    groups.sort_by_key(|(s, _)| s.start);
    if groups.windows(2).any(|p| p[0].0.end > p[1].0.start) {
        return Err(Fault::Unsupported);
    }
    let count = 1usize << groups.len();
    let all = u64::MAX >> (64 - count);
    let lex = Lexicon::load(extra).map_err(|_| Fault::Invalid)?;
    let mut probes = vec![];
    let mut work = Work::default();
    for src in q {
        let mut probe = Probe {
            src: src.clone(),
            blocked: 0,
            miss: 0,
            edges: vec![],
        };
        // เก็บชุดการเลือกของรูปเดียวกันร่วมกันเฉพาะตำแหน่งนี้ ไม่รวมคำต่างบทบาท
        let mut forms = BTreeMap::<String, u64>::new();
        for w in 0..count {
            spend!(work, cap, projections, 1);
            if let Some(word) = project(raw, src, &groups, w) {
                spend!(work, cap, bytes, word.len());
                *forms.entry(word).or_default() |= 1u64 << w;
            } else {
                probe.blocked |= 1u64 << w
            }
        }
        for (word, support) in forms {
            let before = probe.edges.len();
            if word == raw[src.clone()] {
                // ช่วงเดียวกันอาจถูกขอหลายครั้งใน M1 ใช้แถวคำจริงหนึ่งครั้งต่อช่วง
                for hit in exact.hits.iter().filter(|h| h.src == *src) {
                    if !probe.edges.iter().any(|e| e.hit == *hit) {
                        probe.edges.push(Edge {
                            hit: hit.clone(),
                            support,
                        });
                    }
                }
            } else {
                spend!(work, cap, lookups, 1);
                let mut overflow = false;
                lex.visit_exact(
                    &word,
                    || {
                        if work.steps >= cap.steps.min(Cap::default().steps) {
                            return Err("steps");
                        }
                        work.steps += 1;
                        Ok(())
                    },
                    |row| {
                        if work.edges >= cap.edges.min(Cap::default().edges) {
                            overflow = true;
                            return;
                        }
                        work.edges += 1;
                        let hit = Hit {
                            src: src.clone(),
                            derived: true,
                            lookup: word.clone(),
                            row: LexicalRow {
                                class: row.class,
                                concept: row.concept.clone(),
                                compatibility: row.compatibility.clone(),
                                form: row.transformation,
                            },
                        };
                        probe.edges.push(Edge { hit, support });
                    },
                )
                .map_err(Fault::Incomplete)?;
                if overflow {
                    return Err(Fault::Incomplete("edges"));
                }
            }
            if probe.edges.len() == before {
                probe.miss |= support
            }
        }
        probes.push(probe);
    }
    Ok(Graph {
        raw: raw.to_owned(),
        groups,
        probes,
        work,
        cap,
        all,
    })
}

// Copy ยอมให้ใช้ขอบ RAW ภายในคู่เดิมได้ ส่วนการแปลงใช้ได้ทั้งกลุ่มเท่านั้น
fn project(raw: &str, src: &Span, groups: &[(Span, Origin)], w: usize) -> Option<String> {
    let mut out = String::new();
    let mut pos = src.start;
    for (i, (g, kind)) in groups.iter().enumerate() {
        if w & (1 << i) == 0 || g.end <= src.start || g.start >= src.end {
            continue;
        }
        if g.start < src.start || g.end > src.end {
            return None;
        }
        out.push_str(&raw[pos..g.start]);
        out.push_str(match kind {
            Origin::Join => "\u{e33}",
            Origin::Split => "\u{e4d}\u{e32}",
            Origin::Copy => return None,
        });
        pos = g.end;
    }
    out.push_str(&raw[pos..src.end]);
    Some(out)
}

impl Graph {
    // ช่วงที่ฉายกลับต้องมีปลายทั้งสองตรงขอบจริงของชุดการเลือกเดียวกัน
    pub fn reverse(&self, w: usize, dst: Span) -> Option<Span> {
        if w >= 1 << self.groups.len() || dst.is_empty() {
            return None;
        }
        let boundary = |at: usize| {
            let (mut src, mut out) = (0, 0);
            for (i, (g, kind)) in self.groups.iter().enumerate() {
                if w & (1 << i) == 0 {
                    continue;
                }
                let left = out + g.start - src;
                if at <= left {
                    break;
                }
                out = left
                    + match kind {
                        Origin::Join => 3,
                        Origin::Split => 6,
                        Origin::Copy => return None,
                    };
                if at < out {
                    return None;
                }
                src = g.end;
            }
            let offset = src.checked_add(at.checked_sub(out)?)?;
            self.raw.is_char_boundary(offset).then_some(offset)
        };
        Some(boundary(dst.start)?..boundary(dst.end)?)
    }

    // ตรวจทางศัพท์ตามลำดับที่กำหนด ช่องว่างระหว่างช่วงไม่ได้หมายถึงการเดิน Partial จริง
    // absent หมายถึงค้นช่วงนี้แล้วไม่มีแถวตรงเท่านั้น ขอบที่ฉายไม่ได้ไม่ใช่หลักฐานเชิงลบ
    pub fn paths(&self, slots: &[usize], absent: &[usize]) -> Result<Trace, Fault> {
        if slots.len() > 32 {
            return Err(Fault::Incomplete("slots"));
        }
        if absent.len() > 32 {
            return Err(Fault::Incomplete("guards"));
        }
        if slots.is_empty() || slots.iter().chain(absent).any(|&i| i >= self.probes.len()) {
            return Err(Fault::Invalid);
        }
        let mut t = Trace {
            slots: slots.to_vec(),
            absent: absent.to_vec(),
            paths: vec![],
            states: 0,
            checks: 0,
        };
        let mut support = self.all;
        for &i in absent {
            spend!(t, self.cap, checks, 1);
            support &= self.probes[i].miss;
        }
        if support == 0 {
            return Ok(t);
        }
        spend!(t, self.cap, states, 1);
        t.paths.push(Path {
            picks: vec![],
            support,
        });
        let mut end = 0;
        for &i in slots {
            let probe = &self.probes[i];
            spend!(t, self.cap, checks, 1);
            if probe.src.start < end {
                t.paths.clear();
                break;
            }
            end = probe.src.end;
            for path in std::mem::take(&mut t.paths) {
                for (j, edge) in probe.edges.iter().enumerate() {
                    spend!(t, self.cap, checks, 1);
                    let common = path.support & edge.support;
                    if common == 0 {
                        continue;
                    }
                    spend!(t, self.cap, states, 1);
                    let mut picks = path.picks.clone();
                    picks.push(j);
                    t.paths.push(Path {
                        picks,
                        support: common,
                    });
                }
            }
            if t.paths.is_empty() {
                break;
            }
        }
        Ok(t)
    }
}

impl Study<'_> {
    pub fn replay(
        &self,
        raw: &str,
        extra: &str,
        q: &[Span],
        cap: Cap,
        plan: (&[usize], &[usize]),
        t: &Trace,
    ) -> Result<bool, Fault> {
        if self.exact.raw != raw {
            return Ok(false);
        }
        let fresh = study(raw, extra, q, cap)?;
        let g = fresh.derived.as_ref().map_err(|e| *e)?;
        let trace = g.paths(plan.0, plan.1)?;
        Ok(fresh == *self && trace == *t)
    }
}

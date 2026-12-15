use super::*;
use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Actor,
    Experiencer,
    Predicate,
    Item,
    Condition,
    Quantity,
    Classifier,
    Operator,
    Time,
    Degree,
    Ending,
    Address,
    Argument,
    Destination,
    Object,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Anchor {
    pub edge: usize,
    pub role: Role,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Domain {
    Event,
    Possession,
    State,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GapKind {
    Unknown,
    Unbound(usize),
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gap {
    pub span: Range<usize>,
    pub kind: GapKind,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    Supply(Role),
    Explain(Range<usize>),
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Blocked {
    Intent,
    FactWrite,
    CorrectionFocus,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartialReading {
    pub domain: Domain,
    pub anchors: Vec<Anchor>,
    pub missing: Vec<Role>,
    pub unexplained: Vec<Gap>,
    pub blocked: Vec<Blocked>,
    pub request: Request,
}

// เลขขอบชี้กลับไปยังรูปคำ รหัสแนวคิด และช่วงไบต์ของทางอ่านนั้น
pub(super) fn role(class: Class, state: bool) -> Role {
    use Class::*;
    match class {
        Owner | Pronoun if state => Role::Experiencer,
        Owner | Pronoun => Role::Actor,
        Place => Role::Destination,
        Object => Role::Object,
        Activity | Motion | Transitive | Verb | Feel | Correction | Social | Action | Copula
        | Name => Role::Predicate,
        State => Role::Condition,
        Noun => Role::Item,
        Number | Query => Role::Quantity,
        Classifier => Role::Classifier,
        Negation | Condition | Operator | Modal => Role::Operator,
        Time => Role::Time,
        Degree => Role::Degree,
        Particle | Question => Role::Ending,
        Address => Role::Address,
        _ => Role::Argument,
    }
}

impl Turn {
    // ผลรวมช่วงที่ไม่มีขอบใดครอบคลุม แม้ยังไม่มีหลักฐานพอสร้างกรอบ
    pub(super) fn collect_unmatched(&mut self) {
        let mut gaps = vec![];
        let mut cursor = 0;
        for edge in &self.evidence {
            if edge.span.start > cursor {
                self.unknown_gap(cursor, edge.span.start, &mut gaps);
            }
            cursor = cursor.max(edge.span.end);
        }
        self.unknown_gap(cursor, self.input.len(), &mut gaps);
        self.unmatched = gaps.into_iter().map(|g| g.span).collect();
    }
    fn unknown_gap(&self, start: usize, end: usize, gaps: &mut Vec<Gap>) {
        let raw = &self.input[start..end];
        let clean = raw.trim();
        if !clean.is_empty() {
            let i = start + raw.len() - raw.trim_start().len();
            gaps.push(Gap {
                span: i..i + clean.len(),
                kind: GapKind::Unknown,
            });
        }
    }

    // หลักฐานบางส่วนใช้ตั้งคำถามเท่านั้น ห้ามส่งกรอบที่ตัดส่วนไม่รู้จักทิ้งเข้า prepare
    pub(super) fn inspect_path(&mut self, path: &[usize]) -> Result<(), &'static str> {
        use Class::*;
        if self.work.partial >= self.limits.partial {
            return Err("limit.partial");
        }
        self.work.partial += 1;
        // คำตอบรับแบบอิสระไม่ใช่ส่วนของประโยคบอกเล่า ทางอ่านเป็นคำสุภาพยังอยู่ใน lattice
        if path.iter().any(|&i| self.evidence[i].class == Social) {
            return Ok(());
        }
        let class = |i: usize| self.evidence[path[i]].class;
        let Some(head) = (0..path.len()).find(|&i| {
            matches!(
                class(i),
                Verb | Feel | State | Activity | Motion | Transitive
            )
        }) else {
            return Ok(());
        };
        let (domain, argument) = match class(head) {
            Verb => (Domain::Possession, Some((Noun, Role::Item))),
            Feel | State => (Domain::State, Some((State, Role::Condition))),
            Motion => (Domain::Event, Some((Place, Role::Destination))),
            Transitive => (Domain::Event, Some((Object, Role::Object))),
            _ => (Domain::Event, None),
        };
        let state = domain == Domain::State;
        let actor = (0..head).find(|&i| matches!(class(i), Owner | Pronoun));
        let item = argument.and_then(|(kind, _)| (head..path.len()).find(|&i| class(i) == kind));
        if actor.is_none() {
            let other_evidence = item.is_some_and(|i| i > head)
                || (state
                    && item.is_some()
                    && path.iter().any(|&i| self.evidence[i].class == Degree))
                || (domain == Domain::Event && (0..head).any(|i| class(i) == Operator));
            if !other_evidence || (0..head).any(|i| matches!(class(i), Address | Noun | Social)) {
                return Ok(());
            }
        }
        let mut missing = vec![];
        if actor.is_none()
            || (domain != Domain::Possession && actor.is_some_and(|i| class(i) == Pronoun))
        {
            missing.push(if state {
                Role::Experiencer
            } else {
                Role::Actor
            });
        }
        if let Some((_, slot)) = argument
            && item.is_none()
        {
            missing.push(slot);
        }
        let mut gaps = vec![];
        let mut anchors = vec![];
        let mut offset = 0;
        let mut quantity = false;
        let mut unit = false;
        for (i, &edge) in path.iter().enumerate() {
            let word = &self.evidence[edge];
            self.unknown_gap(offset, word.span.start, &mut gaps);
            offset = word.span.end;
            let bound = match word.class {
                Owner | Pronoun => Some(i) == actor,
                Verb | Feel | Activity | Motion | Transitive => i == head,
                State | Noun | Object | Place => Some(i) == item,
                Number | Query
                    if domain == Domain::Possession && i > item.unwrap_or(head) && !quantity =>
                {
                    quantity = true;
                    true
                }
                Classifier if quantity && !unit => {
                    unit = true;
                    true
                }
                Condition | Negation | Operator => i < head,
                Time => true,
                Degree => state && i > head,
                Particle | Question => i > head,
                _ => false,
            };
            if bound {
                anchors.push(Anchor {
                    edge,
                    role: role(word.class, state),
                });
            } else {
                gaps.push(Gap {
                    span: word.span.clone(),
                    kind: GapKind::Unbound(edge),
                });
            }
        }
        self.unknown_gap(offset, self.input.len(), &mut gaps);
        // ตัวเลขล้นขอบเขตไม่ใช่ช่องจำนวนที่ผู้ใช้ละไว้
        if gaps.iter().any(|g| {
            g.kind == GapKind::Unknown
                && self.input[g.span.clone()]
                    .chars()
                    .all(|c| c.is_ascii_digit() || ('๐'..='๙').contains(&c))
        }) {
            return Ok(());
        }
        if quantity && !unit {
            missing.push(Role::Classifier);
        }
        let request = if let Some(g) = gaps.first() {
            // คำสั้นอาจเป็นเพียงส่วนหนึ่งของคำที่ไม่รู้จัก ถามถึงทั้งช่วงโดยไม่ลบหลักฐานย่อย
            let mut span = g.span.clone();
            for next in &gaps[1..] {
                if span.end != next.span.start {
                    break;
                }
                span.end = next.span.end;
            }
            Request::Explain(span)
        } else if let Some(slot) = missing.first() {
            Request::Supply(*slot)
        } else {
            return Ok(());
        };
        self.charge_candidate(1)?;
        self.partials.push(PartialReading {
            domain,
            anchors,
            missing,
            unexplained: gaps,
            blocked: vec![
                Blocked::Intent,
                Blocked::FactWrite,
                Blocked::CorrectionFocus,
            ],
            request,
        });
        Ok(())
    }

    pub(super) fn competing_fragments(&mut self) -> Result<bool, &'static str> {
        // เลือกเฉพาะคำถามที่จะถามกลับ เก็บทุกทางอ่าน ห้ามใช้ความครอบคลุมนี้ตัดสิน Fact
        let Some((best, _)) = self.partials.iter().enumerate().max_by_key(|(_, p)| {
            (
                p.anchors.iter().filter(|a| a.role != Role::Ending).count(),
                std::cmp::Reverse(p.unexplained.len()),
            )
        }) else {
            return Ok(false);
        };
        self.partials.swap(0, best);
        let first = &self.partials[0];
        for other in &self.partials[1..] {
            self.work.compare(self.limits)?;
            if first.domain != other.domain {
                return Ok(true);
            }
            let meaningful = |a: &&Anchor| a.role != Role::Ending;
            let subset = other
                .anchors
                .iter()
                .filter(meaningful)
                .all(|a| first.anchors.contains(a));
            if subset
                && other.anchors.iter().filter(meaningful).count()
                    < first.anchors.iter().filter(meaningful).count()
            {
                continue;
            }
            let gap_key = |g: &Gap| {
                (
                    g.span.clone(),
                    match g.kind {
                        GapKind::Unknown => None,
                        GapKind::Unbound(i) => Some(&self.evidence[i].concept),
                    },
                )
            };
            if first.missing != other.missing
                || first.request != other.request
                || !first
                    .unexplained
                    .iter()
                    .all(|gap| other.unexplained.iter().any(|g| gap_key(gap) == gap_key(g)))
                || first
                    .anchors
                    .iter()
                    .filter(|a| a.role != Role::Ending)
                    .map(|a| (a.role, &self.evidence[a.edge].concept))
                    .ne(other
                        .anchors
                        .iter()
                        .filter(|a| a.role != Role::Ending)
                        .map(|a| (a.role, &self.evidence[a.edge].concept)))
            {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

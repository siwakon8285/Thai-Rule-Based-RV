use super::*;
use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Confirmation,
    Referent,
    Actor,
    Location,
    Associate,
    Phenomenon,
    Caretaker,
    Giver,
    Recipient,
    Theme,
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
    Assistant,
    Knowledge,
    Fragment,
    Identity,
    Interest,
    Event,
    Possession,
    State,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GapKind {
    UncertainBoundary(usize),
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
    Scope,
    Review(ClauseRelation),
    AnswerPart(Attribute),
    BoundLabel,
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
        Reply => Role::Confirmation,
        Refer => Role::Predicate,
        Owner | Pronoun if state => Role::Experiencer,
        Owner | Pronoun => Role::Actor,
        Place => Role::Destination,
        Object => Role::Object,
        Activity | Motion | Transitive | Verb | Feel | Correction | Social | Action | Copula
        | Understand | Speech | Feature | Compare | Greater | Name | Rename | Former => {
            Role::Predicate
        }
        State => Role::Condition,
        Noun => Role::Item,
        Number | Query => Role::Quantity,
        Classifier => Role::Classifier,
        Negation | Condition | Operator | Modal | Total | Recall => Role::Operator,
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
        if self.independent_question(path)? {
            return Ok(());
        }
        // คำตอบรับแบบอิสระไม่ใช่ส่วนของประโยคบอกเล่า ทางอ่านเป็นคำสุภาพยังอยู่ใน lattice
        if path.iter().any(|&i| self.evidence[i].class == Social) {
            return Ok(());
        }
        // เก็บหลักฐานดิบ แต่ไม่ผูกคำย่อยที่มีช่วงไร้ขอบเขตทั้งสองด้าน
        let embedded = |i: usize| {
            let word = &self.evidence[path[i]];
            let left = if i == 0 {
                0
            } else {
                self.evidence[path[i - 1]].span.end
            };
            let right = path
                .get(i + 1)
                .map_or(self.input.len(), |&j| self.evidence[j].span.start);
            let attached = |c: char| c.is_alphanumeric() || matches!(c, 'ก'..='๎');
            let before = self.input[left..word.span.start].ends_with(attached);
            let after = self.input[word.span.end..right].starts_with(attached);
            if matches!(word.class, Noun | Object | Place) {
                before
                    || after
                    || path.get(i + 1).is_some_and(|&j| {
                        self.evidence[j].class == Modifier
                            && word.span.end == self.evidence[j].span.start
                    })
            } else {
                before && after
            }
        };
        let class = |i: usize| self.evidence[path[i]].class;
        // ยึดเฉพาะส่วนต้นที่ต่อเนื่อง ไม่ดึงคำนามจากอนุประโยคถัดไปมาเติมช่อง
        let contiguous = |len: usize| {
            let mut end = 0;
            path.len() >= len
                && path[..len].iter().all(|&edge| {
                    let e = &self.evidence[edge];
                    let ok = self.input[end..e.span.start].trim().is_empty();
                    end = e.span.end;
                    ok
                })
        };
        let prefix = |kinds: &[Class]| {
            contiguous(kinds.len()) && kinds.iter().enumerate().all(|(i, &kind)| class(i) == kind)
        };
        // ทางไม่ครบเก็บเพียงขอบสถานที่และช่องบุคคล ไม่ย้ายไปเป็นผู้ประสบหรือเจ้าของ
        let mut at = 0;
        for kind in interpret::CLAUSE_HEADER {
            if path
                .get(at)
                .is_some_and(|&i| self.evidence[i].class == kind)
            {
                at += 1
            }
        }
        if path.len() > at + 1
            && class(at) == Place
            && matches!(class(at + 1), Owner | Label | Quoted)
            && contiguous(at + 2)
        {
            let mut anchors = Vec::new();
            let mut gaps = Vec::new();
            let mut offset = 0;
            for (i, &edge) in path.iter().enumerate() {
                let w = &self.evidence[edge];
                self.unknown_gap(offset, w.span.start, &mut gaps);
                offset = w.span.end;
                if i <= at + 1 {
                    anchors.push(Anchor {
                        edge,
                        role: if i == at {
                            Role::Location
                        } else if i == at + 1 {
                            Role::Associate
                        } else {
                            role(w.class, false)
                        },
                    });
                } else {
                    gaps.push(Gap {
                        span: w.span.clone(),
                        kind: GapKind::Unbound(edge),
                    });
                }
            }
            self.unknown_gap(offset, self.input.len(), &mut gaps);
            let request = gaps.first().map_or(Request::Supply(Role::Predicate), |g| {
                Request::Explain(g.span.start..self.input.trim_end().len())
            });
            self.charge_candidate(1)?;
            self.partials.push(PartialReading {
                domain: Domain::Fragment,
                anchors,
                missing: if gaps.is_empty() {
                    vec![Role::Predicate]
                } else {
                    vec![]
                },
                unexplained: gaps,
                blocked: vec![
                    Blocked::Intent,
                    Blocked::FactWrite,
                    Blocked::CorrectionFocus,
                ],
                request,
            });
            return Ok(());
        }
        // มีเพียงต้นประโยคต่อเนื่อง ยังไม่ยืนยันชนิดเหตุหรือบทบาทของฝ่ายที่สอง
        if matches!(
            path.first().map(|&i| self.evidence[i].class),
            Some(Owner | Label | Quoted | Pronoun)
        ) && prefix(&[class(0), Transfer])
            && !self.rules.contains(&"event.unresolved_arguments")
        {
            self.rules.push("event.unresolved_arguments");
        }
        let concept = prefix(&[Noun, Copula]);
        let aggregate = prefix(&[Owner, Verb, Noun, Total, Query]);
        // กิจกรรมต่อจากกริยาเคลื่อนที่อาจเป็นส่วนเติมเต็ม แม้ยังอ่านจุดหมายไม่ครบ
        let activity_tail = |i: usize| {
            i > 0
                && class(i) == Activity
                && class(i - 1) == Motion
                && self.input
                    [self.evidence[path[i - 1]].span.end..self.evidence[path[i]].span.start]
                    .trim()
                    .is_empty()
        };
        let mut seen_actor = false;
        let mut seen_predicate = false;
        let limit = (0..path.len())
            .find(|&i| {
                let start = if i == 0 {
                    0
                } else {
                    self.evidence[path[i - 1]].span.end
                };
                if self.input[start..self.evidence[path[i]].span.start].contains([
                    ';', ',', '.', '!', '?', '。', '！', '？', '；', '，', '\n', ':',
                ]) {
                    return true;
                }
                match class(i) {
                    Boundary => true,
                    Activity if activity_tail(i) => false,
                    Owner | Pronoun => {
                        let stop = seen_actor || seen_predicate;
                        seen_actor = true;
                        stop
                    }
                    Verb | Activity | Motion | Transitive | State | Name | Rename
                        if !embedded(i) =>
                    {
                        let stop = seen_predicate;
                        seen_predicate = true;
                        stop
                    }
                    _ => false,
                }
            })
            .unwrap_or(path.len());
        let head = (0..limit)
            .find(|&i| {
                !embedded(i)
                    && matches!(
                        class(i),
                        Verb | Feel | State | Activity | Motion | Transitive | Name | Rename
                    )
            })
            .or_else(|| {
                (0..limit).find(|&i| {
                    class(i) == Operator
                        && !embedded(i)
                        && matches!(self.evidence[path[i]].concept.as_str(), "prefer" | "desire")
                })
            })
            .unwrap_or(limit);
        let head = if concept { 1 } else { head };
        let (domain, argument) = if concept {
            (Domain::Knowledge, Some((Noun, Role::Argument)))
        } else if head == limit {
            if limit == 0
                || class(0) != Owner
                || self.evidence[path[0]].span.start
                    != self.input.len() - self.input.trim_start().len()
                || !(1..limit).all(|i| matches!(class(i), Operator | Negation | Time))
                || self.unmatched.is_empty()
            {
                return Ok(());
            }
            (Domain::Fragment, None)
        } else {
            match class(head) {
                Name | Rename => (Domain::Identity, Some((Label, Role::Argument))),
                Operator => (Domain::Interest, Some((Noun, Role::Argument))),
                Verb => (Domain::Possession, Some((Noun, Role::Item))),
                Feel | State => (Domain::State, Some((State, Role::Condition))),
                Motion => (Domain::Event, Some((Place, Role::Destination))),
                Transitive => (Domain::Event, Some((Object, Role::Object))),
                _ => (Domain::Event, None),
            }
        };
        let state = domain == Domain::State;
        let actor = (0..head).find(|&i| !embedded(i) && matches!(class(i), Owner | Pronoun));
        let item = argument.and_then(|(kind, _)| {
            (head..limit).find(|&i| {
                !embedded(i)
                    && (class(i) == kind
                        || (domain == Domain::Interest && class(i) == Object && i == head + 1)
                        || (matches!(domain, Domain::Identity | Domain::Interest)
                            && class(i) == Quoted
                            && i == head + 1
                            && self.input[self.evidence[path[head]].span.end
                                ..self.evidence[path[i]].span.start]
                                .trim()
                                .is_empty()))
                    && (class(head) != Transitive
                        || self.evidence[path[i]].compatibility
                            == self.evidence[path[head]].compatibility)
            })
        });
        if actor.is_none() && !concept {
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
        if domain == Domain::Fragment {
            missing.push(Role::Predicate)
        }
        if actor.is_none() && !concept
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
            let bound = i < limit
                && !embedded(i)
                && match word.class {
                    Noun | Copula if concept => i <= 1,
                    Total if aggregate => i == 3,
                    Classifier
                        if aggregate && self.rules.contains(&"knowledge.incompatible_unit") =>
                    {
                        false
                    }
                    Owner | Pronoun => Some(i) == actor,
                    Activity if i == head + 1 && activity_tail(i) => true,
                    Verb | Feel | Activity | Motion | Transitive | Name | Rename => i == head,
                    State | Noun | Object | Place | Label | Quoted => Some(i) == item,
                    Number | Query
                        if domain == Domain::Possession
                            && i > item.unwrap_or(head)
                            && !quantity =>
                    {
                        quantity = true;
                        true
                    }
                    Classifier if quantity && !unit => {
                        unit = true;
                        true
                    }
                    Condition | Negation | Operator => i <= head,
                    Time => true,
                    Degree => (state || domain == Domain::Interest) && i > head,
                    Particle | Question => i > head,
                    _ => false,
                };
            if bound {
                anchors.push(Anchor {
                    edge,
                    role: if i == head + 1 && activity_tail(i) {
                        Role::Argument
                    } else {
                        role(word.class, state)
                    },
                });
            } else {
                gaps.push(Gap {
                    span: word.span.clone(),
                    kind: if embedded(i) && matches!(class(i), Noun | Object | Place) {
                        GapKind::UncertainBoundary(edge)
                    } else {
                        GapKind::Unbound(edge)
                    },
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
        let unclear_scope = matches!(domain, Domain::State | Domain::Interest)
            && actor.is_some()
            && item.is_some()
            && limit == path.len()
            && !gaps.iter().any(|g| g.kind == GapKind::Unknown)
            && ((1..limit).any(|i| class(i - 1) == Negation && class(i) == Negation)
                || ((0..limit).any(|i| {
                    class(i) == Negation && self.evidence[path[i]].concept == "attenuated"
                }) && (0..limit).any(|i| class(i) == Degree)));
        let request = if unclear_scope {
            Request::Scope
        } else if domain == Domain::Identity
            && gaps.iter().any(|g| {
                self.input[g.span.clone()]
                    .char_indices()
                    .any(|(offset, ch)| {
                        matches!(ch, '«' | '»')
                            && !self.evidence.iter().any(|e| {
                                e.class == Class::Quoted
                                    && e.span.contains(&(g.span.start + offset))
                            })
                    })
            })
        {
            Request::BoundLabel
        } else if let Some(g) = gaps.first() {
            // คำสั้นอาจเป็นเพียงส่วนหนึ่งของคำที่ไม่รู้จัก ถามถึงทั้งช่วงโดยไม่ลบหลักฐานย่อย
            let mut span = g.span.clone();
            for next in &gaps[1..] {
                if span.end != next.span.start {
                    break;
                }
                span.end = next.span.end;
            }
            if quantity && matches!(g.kind, GapKind::UncertainBoundary(_)) && span.end > g.span.end
            {
                span.start = g.span.end;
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

    // ทางอ่านเต็มระบุตำแหน่งช่องได้ แต่ยังไม่มีหลักฐานพอจะรับค่า
    pub(super) fn ungrounded_label(&mut self) -> Result<(), &'static str> {
        if self.work.partial >= self.limits.partial {
            return Err("limit.partial");
        }
        self.work.partial += 1;
        self.charge_candidate(1)?;
        let c = &mut self.candidates[0];
        c.decision = Decision::RejectedUngrounded;
        let edge = c.slot.as_ref().expect("ตรวจช่องชื่อแล้ว").edge;
        self.partials.push(PartialReading {
            domain: Domain::Identity,
            anchors: c
                .anchors
                .iter()
                .filter(|a| a.edge != edge)
                .cloned()
                .collect(),
            missing: vec![Role::Argument],
            unexplained: vec![Gap {
                span: self.evidence[edge].span.clone(),
                kind: GapKind::Unbound(edge),
            }],
            blocked: vec![
                Blocked::Intent,
                Blocked::FactWrite,
                Blocked::CorrectionFocus,
            ],
            request: Request::BoundLabel,
        });
        Ok(())
    }

    pub(super) fn competing_fragments(&mut self) -> Result<bool, &'static str> {
        // แม้คำถามกลับเหมือนกัน ต้องไม่รวมสองคู่ที่มีผู้กระทำหรือความหมายต่างกัน
        if let Some(first) = self.clauses.first().filter(|p| p[0].predicate.is_some()) {
            for other in &self.clauses[1..] {
                self.work.compare(self.limits)?;
                if first.iter().zip(other).any(|(a, b)| {
                    a.actor != b.actor
                        || a.predicate != b.predicate
                        || a.scope != b.scope
                        || a.act != b.act
                        || a.relation != b.relation
                        || a.span != b.span
                }) {
                    return Ok(true);
                }
            }
        }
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
            // ความต่างหลังขอบอนุประโยคไม่เปลี่ยนคำถามของส่วนแรก
            let boundary=first.unexplained.first().is_some_and(|gap|{
                matches!(gap.kind,GapKind::Unbound(i) if self.evidence[i].class==Class::Boundary)
            });
            // เมื่อถามทั้งส่วนท้ายที่ยังผูกไม่ได้ การแบ่งคำย่อยในส่วนนั้นไม่เปลี่ยนคำถาม
            let unbound_tail = first.domain == Domain::Fragment
                && first
                    .anchors
                    .last()
                    .is_some_and(|a| a.role == Role::Associate);
            if (boundary || unbound_tail)
                && first.anchors == other.anchors
                && first.request == other.request
                && first.missing == other.missing
                && first.domain == other.domain
            {
                continue;
            }
            if first.domain == Domain::Assistant && first.request != other.request {
                return Ok(true);
            }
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
                        GapKind::Unbound(i) | GapKind::UncertainBoundary(i) => {
                            Some(&self.evidence[i].concept)
                        }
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClauseRelation {
    Contrast,
    Coordination,
    Independent,
    Extension,
    Conditional,
    Reject,
    Correction,
    Withdrawal,
    Unknown,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClauseEvidence {
    pub connector: Option<usize>,
    pub predicate: Option<Predicate>,
    pub act: Option<Act>,
    pub relation: Option<ClauseRelation>,
    pub span: Range<usize>,
    pub edges: Vec<usize>,
    pub actor: Option<Entity>,
    pub scope: Vec<Operator>,
    pub domain: Domain,
    pub unknown_count: bool,
}

impl Turn {
    // ตอบได้เฉพาะคำถามเกี่ยวกับระบบที่จบก่อนเครื่องหมายแบ่งส่วนจริง
    fn independent_question(&mut self, path: &[usize]) -> Result<bool, &'static str> {
        let (left, right, connector) = if let Some((a, b)) = self.input.split_once([';', '；']) {
            (a, b, None)
        } else if let Some(&edge) = path.iter().find(|&&i| {
            self.evidence[i].class == Class::Boundary && self.evidence[i].concept == "contrast"
        }) {
            let span = &self.evidence[edge].span;
            (
                &self.input[..span.start],
                &self.input[span.end..],
                Some(edge),
            )
        } else {
            return Ok(false);
        };
        if right.trim().is_empty() {
            return Ok(false);
        }
        let n = path.partition_point(|&i| self.evidence[i].span.end <= left.len());
        let mut cursor = 0;
        for &i in &path[..n] {
            let e = &self.evidence[i];
            if !self.input[cursor..e.span.start].trim().is_empty() {
                return Ok(false);
            }
            cursor = e.span.end;
        }
        if !left[cursor..].trim().is_empty() {
            return Ok(false);
        }
        let kinds: Vec<_> = path[..n].iter().map(|&i| self.evidence[i].class).collect();
        let token = |i: usize| &self.evidence[path[i]];
        let (end, ending) = Ending::read(&kinds, token);
        let Some((Frame::Assistant(attribute), Act::AskInfo, _)) =
            interpret::conversation(&kinds[..end], token, ending)
        else {
            return Ok(false);
        };
        let cursor_left = cursor;
        let right_start = self.input.len() - right.trim_start().len();
        let ids = &path[n + usize::from(connector.is_some())..];
        if ids
            .first()
            .is_some_and(|&i| self.evidence[i].span.start < right_start)
        {
            return Ok(false);
        }
        // ทางอ่านสั้นที่ทิ้งช่องว่างไว้ในคำเดียวกัน เช่น มา ใน มาลี
        // ยังอยู่ใน lattice แต่ไม่ใช้คัดค้านขอบที่ครอบคลุมช่องนั้นพอดี
        for (pos, &i) in ids.iter().enumerate() {
            let w = &self.evidence[i];
            let next = ids
                .get(pos + 1)
                .map_or(self.input.len(), |&j| self.evidence[j].span.start);
            let through = self.input[..next].trim_end().len();
            // กรรมที่มีทางอ่านเป็นคำนามแนวคิดเดียวกันต้องใช้บทบาทสิ่งของหลังคำครอบครอง
            if pos > 0
                && self.evidence[ids[pos - 1]].class == Class::Verb
                && w.class == Class::Object
                && self
                    .evidence
                    .iter()
                    .any(|e| e.class == Class::Noun && e.span == w.span && e.concept == w.concept)
            {
                return Ok(true);
            }
            if w.span.end < through
                && self
                    .evidence
                    .iter()
                    .any(|e| e.span.start == w.span.start && e.span.end == through)
            {
                return Ok(true);
            }
            if pos + 1 == ids.len()
                && pos > 0
                && w.class == Class::Social
                && w.concept == "ack"
                && self
                    .evidence
                    .iter()
                    .any(|e| e.class == Class::Particle && e.span == w.span)
            {
                return Ok(true);
            }
        }
        if self.clauses.len() >= 16 {
            return Err("limit.clauses");
        }
        self.charge_candidate(3)?;
        let mut gaps = vec![];
        for &i in &path[n..] {
            let e = &self.evidence[i];
            self.unknown_gap(cursor, e.span.start, &mut gaps);
            gaps.push(Gap {
                span: e.span.clone(),
                kind: GapKind::Unbound(i),
            });
            cursor = e.span.end;
        }
        self.unknown_gap(cursor, self.input.len(), &mut gaps);
        let first = ClauseEvidence {
            connector: None,
            predicate: None,
            span: self.evidence[path[0]].span.start..cursor_left,
            edges: path[..n].to_vec(),
            actor: None,
            scope: vec![],
            domain: Domain::Assistant,
            unknown_count: false,
            act: Some(Act::AskInfo),
            relation: None,
        };
        let mut second = self.question_tail(ids, right_start..self.input.trim_end().len());
        second.connector = connector;
        // คำเชื่อมขัดแย้งอย่างเดียวไม่อนุญาตให้ตอบแยกส่วน
        if connector.is_some() && second.relation == Some(ClauseRelation::Independent) {
            second.relation = Some(ClauseRelation::Contrast);
        }
        let relation = second.relation.clone().unwrap();
        if second.act.is_some()
            && matches!(
                relation,
                ClauseRelation::Independent | ClauseRelation::Withdrawal
            )
        {
            gaps.clear();
        }
        self.clauses.push([first, second]);
        self.partials.push(PartialReading {
            domain: Domain::Assistant,
            anchors: path[..n]
                .iter()
                .map(|&edge| Anchor {
                    edge,
                    role: role(self.evidence[edge].class, false),
                })
                .collect(),
            missing: vec![],
            unexplained: gaps,
            blocked: vec![
                Blocked::FactWrite,
                Blocked::CorrectionFocus,
                Blocked::Intent,
            ],
            request: if relation == ClauseRelation::Independent {
                Request::AnswerPart(attribute)
            } else {
                Request::Review(relation)
            },
        });
        Ok(true)
    }
}

impl Turn {
    // ต้องมีหลักฐานด้านขวาที่รองรับความเป็นอิสระทั้งส่วนก่อนอนุญาตให้ตอบ
    fn question_tail(&self, ids: &[usize], span: Range<usize>) -> ClauseEvidence {
        use Class::*;
        use ClauseRelation as R;
        let mut result = ClauseEvidence {
            connector: None,
            predicate: None,
            span: span.clone(),
            edges: ids.to_vec(),
            actor: None,
            scope: vec![],
            domain: Domain::Fragment,
            unknown_count: false,
            act: None,
            relation: Some(R::Unknown),
        };
        let mut at = span.start;
        for &i in ids {
            let e = &self.evidence[i];
            if !self.input[at..e.span.start].trim().is_empty() {
                return result;
            }
            at = e.span.end;
        }
        let kinds: Vec<_> = ids.iter().map(|&i| self.evidence[i].class).collect();
        let token = |i: usize| &self.evidence[ids[i]];
        let (end, ending) = Ending::read(&kinds, token);
        if end == 0 || ending.explicit_question() || ending.confirmation != Confirmation::None {
            return result;
        }
        let body = &kinds[..end];
        if at < span.end {
            return result;
        }
        // รู้หน้าที่ส่วนขยายนามได้โดยไม่ยืนยันแนวคิดของคำประสม
        if body == [Owner, Verb, Noun, Modifier] && token(2).span.end == token(3).span.start {
            result.actor = Some(Entity::named(&token(0).concept));
            result.domain = Domain::Possession;
            result.relation = Some(R::Independent);
            return result;
        }
        if let Some(mut part) = self.clause_evidence(&ids[..end], None) {
            part.span = span;
            part.edges = ids.to_vec();
            part.relation = Some(R::Independent);
            return part;
        }
        // คำเรียกระบบชี้ผู้รับคำสั่ง ห้ามตัดประธานผู้ใช้หรือบุคคลอื่นออก
        let directive = body.strip_prefix(&[Address]).unwrap_or(body);
        let offset = body.len() - directive.len();
        let relation = match directive {
            [Reply, Activity | Object | Noun] if token(offset).concept == "cancel" => {
                result.domain = Domain::Event;
                R::Independent
            }
            [Answer, Manner] => R::Extension,
            [Reply] | [Reply, QuestionObject] if token(offset).concept == "cancel" => R::Withdrawal,
            [Negation, Class::Operator, Answer]
            | [Negation, Class::Operator, Answer, QuestionObject]
                if token(offset).concept == "not" && token(offset + 1).concept == "obligation" =>
            {
                result.scope = vec![super::Operator::Negate, super::Operator::Obligation];
                R::Withdrawal
            }
            [Condition, ..] | [Answer, Condition, ..] => {
                result.scope.push(super::Operator::Conditional);
                result.act = Some(Act::Hypothesis);
                R::Conditional
            }
            [Correction, ..] => {
                result.act = Some(Act::Correct);
                R::Correction
            }
            [Negation, ..] => {
                result.scope.push(super::Operator::Negate);
                R::Reject
            }
            [Reply] if token(offset).concept == "no" => R::Reject,
            _ => R::Unknown,
        };
        if relation == R::Withdrawal {
            result.act = Some(Act::Withdraw);
            result.domain = Domain::Assistant
        }
        result.relation = Some(relation);
        result
    }
}

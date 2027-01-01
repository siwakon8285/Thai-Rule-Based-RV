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
    Knowledge(Box<KnowledgePrompt>),
    Evidence(Explanation),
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

// ตรวจเฉพาะความสัมพันธ์ทางความหมายของขอบในทางเดียวกัน
// ผู้เรียกยังต้องตรวจขอบคำ ลำดับ Scope และสิทธิ์แยกจากผลนี้
#[derive(Debug, Clone, Copy)]
pub(super) enum Slot<'a> {
    Content,
    ObjectOf(&'a Evidence),
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Binding<'a> {
    Item(&'a str),
    Activity(&'a str),
    Object(&'a str),
    Incompatible,
    Unbound,
}

impl Slot<'_> {
    pub(super) fn bind(self, word: &Evidence) -> Binding<'_> {
        use Class::*;
        match (self, word.class) {
            (Self::Content, Noun | Object) => Binding::Item(&word.concept),
            (Self::Content, Quoted) => Binding::Item(&word.surface),
            (Self::Content, Activity) => Binding::Activity(&word.concept),
            (Self::ObjectOf(head), Object) if head.class == Transitive => {
                if head.compatibility == word.compatibility {
                    Binding::Object(&word.concept)
                } else {
                    Binding::Incompatible
                }
            }
            _ => Binding::Unbound,
        }
    }
}

// สิ่งที่ยังอธิบายไม่ได้บนทางนี้ เก็บขอบคู่ที่ขัดกันเพื่อไม่ใช้ rules รวมของ Turn
#[derive(Debug, PartialEq, Eq)]
enum Residual {
    Unknown,
    Boundary(usize),
    Unbound(usize),
    QuantityUnit { quantity: usize, unit: usize },
    Incompatible { predicate: usize, object: usize },
}

impl Gap {
    fn residual(
        &self,
        t: &Turn,
        predicate: Option<usize>,
        item: Option<usize>,
        anchors: &[Anchor],
    ) -> Residual {
        match self.kind {
            GapKind::Unknown => Residual::Unknown,
            GapKind::UncertainBoundary(edge) => Residual::Boundary(edge),
            GapKind::Unbound(edge) => {
                let word = &t.evidence[edge];
                // อธิบายเหตุเฉพาะกรรมที่ติดหัวจริง ไม่ข้ามช่องอื่นหรืออนุประโยค
                if let Some(predicate) = predicate {
                    let head = &t.evidence[predicate];
                    if Slot::ObjectOf(head).bind(word) == Binding::Incompatible
                        && t.continuous(head.span.end..word.span.start)
                    {
                        return Residual::Incompatible {
                            predicate,
                            object: edge,
                        };
                    }
                }
                if let Some(item) = item
                    && word.class == Class::Classifier
                    && let Some(q) = anchors.iter().find(|a| a.role == Role::Quantity)
                {
                    match count_link(t, Some(item), q.edge, edge) {
                        CountLink::Incompatible => {
                            return Residual::Incompatible {
                                predicate: item,
                                object: edge,
                            };
                        }
                        CountLink::QuantityUnit => {
                            return Residual::QuantityUnit {
                                quantity: q.edge,
                                unit: edge,
                            };
                        }
                        _ => {}
                    }
                }
                Residual::Unbound(edge)
            }
        }
    }
}

// ขอบทั้งสองมีหลักฐานแยกกัน จำนวนกับหน่วยอาจต่อเนื่องแม้ยังโยงกับรายการไม่ได้
#[derive(Debug, PartialEq, Eq)]
enum CountLink {
    Detached,
    QuantityUnit,
    Supported,
    Incompatible,
}

fn count_link(t: &Turn, item: Option<usize>, quantity: usize, unit: usize) -> CountLink {
    let u = &t.evidence[unit];
    if !matches!(t.evidence[quantity].class, Class::Number | Class::Query)
        || u.class != Class::Classifier
        || !t.continuous_path(&[quantity, unit])
    {
        return CountLink::Detached;
    }
    let Some(i) = item.filter(|&i| t.continuous_path(&[i, quantity])) else {
        return CountLink::QuantityUnit;
    };
    if interpret::quantity_classifier_compatible(&t.evidence[i], u) {
        CountLink::Supported
    } else {
        CountLink::Incompatible
    }
}

// ข้อสรุประดับส่วนของข้อความ ใช้ชี้สิ่งที่จะถาม ไม่ได้ยืนยันเหตุการณ์หรือเจ้าของ
#[derive(Debug, PartialEq, Eq)]
enum SubjectMatter {
    Knowledge(KnowledgePrompt),
    Activity(usize),
    Motion {
        head: usize,
        activity: Option<usize>,
        destination: Option<usize>,
    },
    Relation {
        head: usize,
        argument: usize,
    },
    Count {
        item: Option<usize>,
        amount: Option<usize>,
        unit: Option<usize>,
        item_amount: bool,
    },
    Open,
}

// ยืมทางเดิมทั้งทางเพื่อคงช่วง คำกำกับและเหตุที่ยังผูกไม่ได้
#[derive(Debug)]
pub(super) struct FragmentUse<'a> {
    source: &'a PartialReading,
    content: SubjectMatter,
    question: Option<usize>,
    // บทบาทที่จำเป็นต่อกรอบอาจยังไม่จำเป็นต่อการอ้างเนื้อหาเพื่อถาม
    ask_role: Option<Role>,
}

impl FragmentUse<'_> {
    fn new<'a>(t: &Turn, p: &'a PartialReading) -> FragmentUse<'a> {
        let edge = |role| p.anchors.iter().find(|a| a.role == role).map(|a| a.edge);
        let question = p
            .anchors
            .iter()
            .filter(|a| matches!(t.evidence[a.edge].class, Class::Query | Class::Question))
            .max_by_key(|a| a.role == Role::Quantity)
            .map(|a| a.edge);
        let content = match p.domain {
            Domain::Knowledge if t.status == Status::Partial => t
                .knowledge_relation(p)
                .map_or(SubjectMatter::Open, SubjectMatter::Knowledge),
            Domain::Possession => {
                let item = edge(Role::Item);
                let amount = edge(Role::Quantity);
                let unit = edge(Role::Classifier).filter(|&u| {
                    amount.is_some_and(|q| {
                        matches!(
                            count_link(t, item, q, u),
                            CountLink::Supported | CountLink::QuantityUnit
                        )
                    })
                });
                let item_amount = item
                    .zip(amount)
                    .is_some_and(|(i, q)| t.continuous_path(&[i, q]));
                SubjectMatter::Count {
                    item,
                    amount,
                    unit,
                    item_amount,
                }
            }
            Domain::Event | Domain::Interest => {
                let head = if p.domain == Domain::Interest {
                    p.anchors
                        .iter()
                        .find(|a| {
                            a.role == Role::Operator
                                && matches!(
                                    t.evidence[a.edge].concept.as_str(),
                                    "prefer" | "desire"
                                )
                        })
                        .map(|a| a.edge)
                } else {
                    edge(Role::Predicate)
                };
                // ใน Production inspect_path ผูกกรรมหลัง supports_argument ผ่านแล้ว
                // ทวนช่วงระหว่างขอบที่ผูกจริง ส่วน Legacy ยืนยันได้เฉพาะคู่ตรง
                let linked = |h: usize, a: usize| {
                    let start = t.evidence[h].span.end;
                    let end = t.evidence[a].span.start;
                    if !t.sc1_scope {
                        return t.continuous(start..end);
                    }
                    let mut cursor = start;
                    for anchor in &p.anchors {
                        let span = &t.evidence[anchor.edge].span;
                        if span.start >= start && span.end <= end {
                            if !t.continuous(cursor..span.start) {
                                return false;
                            }
                            cursor = span.end;
                        }
                    }
                    t.continuous(cursor..end)
                };
                let argument = edge(Role::Object)
                    .or_else(|| edge(Role::Item))
                    .or_else(|| edge(Role::Argument));
                match (head, argument) {
                    (Some(h), _)
                        if t.evidence[h].class == Class::Motion
                            && edge(Role::Destination)
                                .or_else(|| edge(Role::Argument))
                                .is_some_and(|d| linked(h, d)) =>
                    {
                        SubjectMatter::Motion {
                            head: h,
                            activity: edge(Role::Argument),
                            destination: edge(Role::Destination),
                        }
                    }
                    (Some(h), Some(a))
                        if (p.domain == Domain::Interest
                            || t.evidence[h].class == Class::Transitive)
                            && linked(h, a) =>
                    {
                        SubjectMatter::Relation {
                            head: h,
                            argument: a,
                        }
                    }
                    (Some(h), _) if t.evidence[h].class == Class::Activity => {
                        SubjectMatter::Activity(h)
                    }
                    _ => SubjectMatter::Open,
                }
            }
            _ => SubjectMatter::Open,
        };
        let ask_role = match p.request {
            Request::Supply(role) if p.missing.contains(&role) => Some(role),
            _ => None,
        };
        FragmentUse {
            source: p,
            content,
            question,
            ask_role,
        }
    }

    // คำถามจำนวนและจำนวนที่ระบุใช้หลักฐานคนละชนิด ทั้งคู่ยังต้องตรวจหน่วย
    fn amount(&self, t: &Turn) -> Option<usize> {
        let SubjectMatter::Count {
            amount: Some(q), ..
        } = self.content
        else {
            return None;
        };
        match t.evidence[q].class {
            Class::Number => Some(q),
            Class::Query if self.question == Some(q) => Some(q),
            _ => None,
        }
    }

    pub(super) fn request(&self, t: &Turn) -> Plan {
        if let Some(role) = self.ask_role {
            // ผ่านการเทียบทางและเลือกทางที่ครอบคลุมแล้ว แต่ช่องที่ขาดอาจไม่พอให้ประกอบกรอบ
            if matches!(role, Role::Classifier | Role::Object | Role::Destination)
                && !self
                    .completion(t)
                    .is_some_and(|parts| parts.accepts(t, Some(role)))
            {
                return Plan::AskMissing(Request::Scope);
            }
            // รอบ Partial ไม่รักษา Focus จึงต้องระบุเจ้าของด้วยเมื่อใช้สรรพนามอ้างบุคคลอื่น
            if role == Role::Classifier
                && self
                    .source
                    .anchors
                    .iter()
                    .any(|a| a.role == Role::Actor && t.evidence[a.edge].class == Class::Pronoun)
            {
                return Plan::AskMissing(Request::Supply(role));
            }
            return if role == Role::Classifier && self.amount(t).is_some() {
                Plan::NeedClassifier
            } else {
                Plan::AskMissing(Request::Supply(role))
            };
        }
        match &self.source.request {
            Request::Review(ClauseRelation::Withdrawal) => Plan::Withdrawn,
            Request::Review(_) => Plan::Clarify,
            Request::Explain(_)
                if t.sc1_scope
                    && !t.rules.contains(&"event.unresolved_arguments")
                    && let Some(request) = t.evidence_request() =>
            {
                Plan::AskMissing(request)
            }
            request => Plan::AskMissing(request.clone()),
        }
    }
}

impl Turn {
    pub(super) fn fragments_for_response(&self) -> Vec<FragmentUse<'_>> {
        self.partials
            .iter()
            .map(|p| FragmentUse::new(self, p))
            .collect()
    }
}

// แผนใช้เพื่อการสื่อสารเท่านั้น ดัชนีอ้าง Evidence ของ Turn เดิม
// PartialReading ยังเก็บหลักฐานก่อนประเมิน เพื่อให้ตรวจย้อนกลับได้ทุกทาง
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnowledgePrompt {
    pub subject: usize,
    pub predicate: usize,
    pub ending: Ending,
    pub suffix: Option<Range<usize>>,
    pub action: KnowledgeAction,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KnowledgeAction {
    MissingArgument,
    CheckForce {
        argument: usize,
    },
    ClarifyTail {
        argument: usize,
        relation: ConceptRelation,
        question: Range<usize>,
        residual: Range<usize>,
    },
}

impl KnowledgePrompt {
    pub(super) fn render(&self, t: &Turn) -> String {
        let quote = |span: &Range<usize>| display_raw(&t.input[span.clone()]);
        let word = |edge: usize| quote(&t.evidence[edge].span);
        let position = || {
            self.suffix.as_ref().map_or_else(
                || "ท้ายประโยค".to_owned(),
                |span| format!("ก่อนคำลงท้าย «{}»", quote(span)),
            )
        };
        match &self.action {
            KnowledgeAction::MissingArgument => format!(
                "ถ้าอยากรู้ความหมายของ «{}» ให้เติม «อะไร»{}แล้วส่งคำถามเต็มอีกครั้งครับ หากต้องการตรวจหมวดหมู่ ช่วยระบุชื่อกลุ่มด้วยครับ",
                word(self.subject),
                position()
            ),
            KnowledgeAction::CheckForce { argument } => format!(
                "ถ้าต้องการถามว่า «{}» {} «{}» หรือเปล่า ช่วยเติม «ไหม»{}แล้วส่งคำถามเต็มอีกครั้งครับ",
                word(self.subject),
                word(self.predicate),
                word(*argument),
                position()
            ),
            KnowledgeAction::ClarifyTail {
                question, residual, ..
            } => format!(
                "ดูเหมือนคุณถามว่า «{}» แต่ผมยังไม่แน่ใจว่า «{}» หมายถึงอะไร ถ้าพิมพ์เกิน ช่วยส่งเฉพาะคำถามเต็มอีกครั้งครับ",
                quote(question),
                quote(residual)
            ),
        }
    }
}

impl Turn {
    // เทียบแผนรายทางหลังผ่านการแข่งขันแล้ว ขอบแกนต้องเป็นขอบเดียวกัน
    // ส่วนท้ายรูปคำรวมกับแยกใช้ช่วงเดียวกันและต้องตรงกันทุกมิติของ Ending
    pub(super) fn shared_knowledge_request(&self, paths: &[FragmentUse<'_>]) -> Option<Request> {
        if self.status != Status::Partial
            || self.pending.is_some()
            || self.chosen.is_some()
            || !self.candidates.is_empty()
            || !self.issues.is_empty()
            || paths.len() != self.partials.len()
        {
            return None;
        }
        let (first, rest) = paths.split_first()?;
        let SubjectMatter::Knowledge(plan) = &first.content else {
            return None;
        };
        if rest.iter().any(|p| {
            p.content != first.content
                || p.source.blocked != first.source.blocked
                || p.source.missing != first.source.missing
                || p.source.request != first.source.request
        }) {
            return None;
        }
        Some(Request::Knowledge(Box::new(plan.clone())))
    }

    fn knowledge_relation(&self, p: &PartialReading) -> Option<KnowledgePrompt> {
        let [subject, predicate, endings @ ..] = p.anchors.as_slice() else {
            return None;
        };
        // อ่านเฉพาะสองบทบาทหลักกับท้ายที่ Ending::read รองรับ ไม่เดิน lattice ซ้ำ
        if endings.len() > 4
            || subject.role != Role::Item
            || predicate.role != Role::Predicate
            || !endings.iter().all(|a| a.role == Role::Ending)
            || !self.continuous_prefix(&[subject.edge, predicate.edge])
        {
            return None;
        }
        let left = &self.evidence[subject.edge];
        let link = &self.evidence[predicate.edge];
        if left.class != Class::Noun || link.class != Class::Copula {
            return None;
        }
        // ผูก Argument เฉพาะเมื่อมีขอบติดกับคำเชื่อมจริงบนทางนั้น
        let (argument, residual, mut end) = match (&p.request, p.unexplained.as_slice()) {
            (Request::Supply(Role::Argument), []) if p.missing == [Role::Argument] => {
                (None, &[][..], link.span.end)
            }
            (
                Request::Explain(target),
                [
                    Gap {
                        kind: GapKind::Unbound(edge),
                        span,
                    },
                    rest @ ..,
                ],
            ) if target == span
                && self.evidence[*edge].span == *span
                && self.continuous(link.span.end..span.start) =>
            {
                (Some(*edge), rest, span.end)
            }
            _ => return None,
        };
        let mut kinds = [Class::Question; 4];
        for (i, a) in endings.iter().enumerate() {
            let word = &self.evidence[a.edge];
            if !self.continuous(end..word.span.start) {
                return None;
            }
            kinds[i] = word.class;
            end = word.span.end;
        }
        let (0, ending) =
            Ending::read(&kinds[..endings.len()], |i| &self.evidence[endings[i].edge])
        else {
            return None;
        };
        let suffix = endings
            .first()
            .map(|a| self.evidence[a.edge].span.start..end);
        let plan = |action| {
            Some(KnowledgePrompt {
                subject: subject.edge,
                predicate: predicate.edge,
                ending,
                suffix: suffix.clone(),
                action,
            })
        };
        let relation =
            |right, force| interpret::concept_relation(&[left.class, link.class, right], force);
        // การเติมวางก่อนคำลงท้ายเดิม ตรวจรูปที่ได้กับกฎ Full โดยไม่สร้าง Inquiry
        let can_insert = !ending.explicit_question()
            && !ending.rough
            && (suffix.is_none() || ending.polite || ending.softened)
            && (ending.confirmation == Confirmation::None || ending.softened)
            && residual.is_empty()
            && self.continuous(end..self.input.len());
        let Some(argument) = argument else {
            if can_insert && relation(Class::What, ending) == Some(ConceptRelation::Definition) {
                return plan(KnowledgeAction::MissingArgument);
            }
            return None;
        };
        let right = self.evidence[argument].class;
        let kind = relation(right, ending)?;
        if kind == ConceptRelation::Unmarked {
            if can_insert
                && relation(
                    right,
                    Ending {
                        polar: true,
                        ..ending
                    },
                ) == Some(ConceptRelation::Taxonomy)
            {
                return plan(KnowledgeAction::CheckForce { argument });
            }
            return None;
        }
        let [
            Gap {
                kind: GapKind::Unknown,
                span: tail,
            },
        ] = residual
        else {
            return None;
        };
        if end == tail.start
            || !self.continuous(end..tail.start)
            || !self.continuous(tail.end..self.input.len())
            || Self::clause_separator(&self.input[tail.clone()])
        {
            return None;
        }
        plan(KnowledgeAction::ClarifyTail {
            argument,
            relation: kind,
            question: left.span.start..end,
            residual: tail.clone(),
        })
    }
}

// ช่วงทั้งหมดอยู่ในทางเดียวกัน ใช้เพื่อถามเท่านั้น ไม่มีสิทธิ์ตั้งหัวข้อหรือแก้ข้อมูล
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Explanation {
    Boundary(Range<usize>),
    Competing(Range<usize>),
    Relation {
        link: Range<usize>,
        word: Range<usize>,
    },
    Scope {
        marker: Range<usize>,
        word: Range<usize>,
    },
    Unknown {
        gap: Range<usize>,
        word: Range<usize>,
    },
    Incompatible {
        head: Range<usize>,
        object: Range<usize>,
        other: Option<Extra>,
    },
    Tail {
        prefix: Range<usize>,
        gap: Range<usize>,
    },
    CheckSplit {
        prefix: Range<usize>,
        gap: Range<usize>,
    },
    Actor {
        head: Range<usize>,
        word: Option<Range<usize>>,
    },
    Restate,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Extra {
    Scope(Range<usize>),
    Unbound(Range<usize>),
    Unknown(Range<usize>),
}

// แยกการเดินผ่านช่องว่างเพื่อค้นคำ ออกจากการยืนยันความสัมพันธ์ภายในกรอบ
fn line_boundary(gap: &str) -> bool {
    gap.contains([
        '\n', '\r', '\u{b}', '\u{c}', '\u{85}', '\u{2028}', '\u{2029}',
    ])
}

pub(super) fn grammatical_gap(raw: &str, span: Range<usize>) -> bool {
    raw.get(span)
        .is_some_and(|gap| gap.trim().is_empty() && !line_boundary(gap))
}

impl Turn {
    pub(super) fn continuous(&self, span: Range<usize>) -> bool {
        grammatical_gap(&self.input, span)
    }

    // ตรวจเฉพาะระหว่างหลักฐาน ไม่รวมช่องว่างล้อมข้อความหรือภายในคำอ้าง
    pub(super) fn continuous_path(&self, path: &[usize]) -> bool {
        path.windows(2).all(|pair| {
            self.continuous(self.evidence[pair[0]].span.end..self.evidence[pair[1]].span.start)
        })
    }

    pub(super) fn continuous_prefix(&self, path: &[usize]) -> bool {
        path.first()
            .is_some_and(|&i| self.input[..self.evidence[i].span.start].trim().is_empty())
            && self.continuous_path(path)
    }

    // อธิบายเฉพาะคู่ที่มีหลักฐานร่วมทางเดียวกัน ถ้าคู่แข่งขันต่างกันไม่เลือกแทนผู้ใช้
    pub(super) fn count_question(&self, paths: &[FragmentUse<'_>]) -> Option<Request> {
        let mut question = None;
        for path in paths {
            let p = path.source;
            if p.domain != Domain::Possession {
                return None;
            }
            if !matches!(
                path.content,
                SubjectMatter::Count {
                    item_amount: true,
                    ..
                }
            ) || path.amount(self).is_none()
            {
                continue;
            }
            let gaps = self.scoped_gaps(p);
            let Some((_, Residual::Incompatible { predicate, object })) =
                unresolved(self, &p.anchors, gaps)
                    .find(|(_, r)| matches!(r, Residual::Incompatible { .. }))
            else {
                continue;
            };
            let unknown = gaps.iter().find(|g| g.kind == GapKind::Unknown)?;
            let detail = Explanation::Incompatible {
                head: self.evidence[predicate].span.clone(),
                object: self.evidence[object].span.clone(),
                other: Some(Extra::Unknown(unknown.span.clone())),
            };
            if question.as_ref().is_some_and(|q| q != &detail) {
                return None;
            }
            question = Some(detail);
        }
        question.map(Request::Evidence)
    }

    pub(super) fn evidence_request(&self) -> Option<Request> {
        let detail = self.sc1_explanation.as_ref()?;
        if self.partials.len() == 1 {
            return Some(Request::Evidence(detail.clone()));
        }
        // ไม่ยืนยันบทบาทตามทางใดทางหนึ่ง แม้การจัดลำดับคำถามเลือกทางนั้น
        let question = match detail {
            Explanation::Tail { prefix, gap }
                if self.partials.iter().all(|p| {
                    p.unexplained
                        .last()
                        .is_some_and(|g| g.span == *gap && g.kind == GapKind::Unknown)
                }) =>
            {
                Explanation::CheckSplit {
                    prefix: prefix.clone(),
                    gap: gap.clone(),
                }
            }
            _ => self
                .contested_word()
                .map_or(Explanation::Restate, Explanation::Competing),
        };
        Some(Request::Evidence(question))
    }

    // ใช้รูปคำร่วมเมื่อทุกทางกล่าวถึงช่วงเดียวกัน แต่ผูกเป็นกรรมได้เพียงบางทาง
    fn contested_word(&self) -> Option<Range<usize>> {
        let mut common = None;
        let mut unbound = false;
        for p in &self.partials {
            if let Some(a) = p
                .anchors
                .iter()
                .find(|a| matches!(a.role, Role::Object | Role::Item))
            {
                let span = &self.evidence[a.edge].span;
                if common.is_some_and(|prev| prev != span) {
                    return None;
                }
                common = Some(span);
            } else {
                unbound = true;
            }
        }
        let span = common?;
        (unbound
            && self.partials.iter().all(|p| {
                p.anchors
                    .iter()
                    .any(|a| matches!(a.role, Role::Object | Role::Item))
                    || p.unexplained
                        .iter()
                        .any(|g| matches!(g.kind, GapKind::Unbound(_)) && g.span == *span)
            }))
        .then(|| span.clone())
    }

    fn sc_frame(&self, p: &PartialReading) -> bool {
        p.domain == Domain::Interest
            || (p.domain == Domain::Event
                && p.anchors.iter().any(|a| {
                    a.role == Role::Predicate && self.evidence[a.edge].class == Class::Transitive
                }))
    }

    // ให้คำลงท้ายแบบรวมและแยกใช้ความหมายจากไวยากรณ์เดิม เฉพาะท้ายที่อ่านได้ครบ
    fn fragment_ending(&self, p: &PartialReading) -> (usize, Option<(Range<usize>, Ending)>) {
        let n = p.anchors.len();
        let start = p
            .anchors
            .iter()
            .rposition(|a| a.role != Role::Ending)
            .map_or(0, |i| i + 1);
        if start == n {
            return (n, None);
        }
        let tail = &p.anchors[start..];
        let token = |i: usize| &self.evidence[tail[i].edge];
        let span = token(0).span.start..token(tail.len() - 1).span.end;
        if !self.input[span.end..].trim().is_empty()
            || (1..tail.len()).any(|i| !self.continuous(token(i - 1).span.end..token(i).span.start))
        {
            return (n, None);
        }
        let kinds: Vec<_> = (0..tail.len()).map(|i| token(i).class).collect();
        match Ending::read(&kinds, token) {
            (0, ending) => (start, Some((span, ending))),
            _ => (n, None),
        }
    }

    fn clause_separator(raw: &str) -> bool {
        line_boundary(raw)
            || raw.contains([';', ',', '.', '!', '?', '。', '！', '？', '；', '，', ':'])
    }

    // เทียบถึงขอบที่หยุดผูกบทบาท รวมตัวขอบด้วย ส่วนที่เหลือยังอยู่ในทางอ่านเดิม
    fn scoped_gaps<'a>(&self, p: &'a PartialReading) -> &'a [Gap] {
        let end = p
            .anchors
            .last()
            .map_or(0, |a| self.evidence[a.edge].span.end);
        // unknown_gap ตัดช่องว่างออก จึงตรวจขอบใน RAW ระหว่างหลักฐานด้วย
        // ไม่สร้าง Unknown จาก LF และไม่รวมช่วงหลังขอบเข้ากับกรอบแรก
        let mut cursor = end;
        for (i, g) in p.unexplained.iter().enumerate() {
            if g.span.start < end {
                continue;
            }
            if Self::clause_separator(&self.input[cursor..g.span.start]) {
                return &p.unexplained[..i];
            }
            cursor = g.span.end;
            if match g.kind {
                GapKind::Unbound(edge) => self.evidence[edge].class == Class::Boundary,
                GapKind::Unknown => Self::clause_separator(&self.input[g.span.clone()]),
                GapKind::UncertainBoundary(_) => false,
            } {
                return &p.unexplained[..=i];
            }
        }
        &p.unexplained
    }

    // ตรวจส่วนย่อยในทิศเดียว บทบาทที่ขาดร่วมกันยังต้องตรงกันทุกช่อง
    fn covers_count(&self, richer: &PartialReading, part: &PartialReading) -> bool {
        if richer.domain != Domain::Possession
            || part.domain != richer.domain
            || !richer.anchors.iter().any(|a| a.role == Role::Quantity)
            || richer.missing.contains(&Role::Item)
            || !part.missing.contains(&Role::Item)
            || part.missing.len() != richer.missing.len() + 1
            || !part
                .missing
                .iter()
                .filter(|&&r| r != Role::Item)
                .eq(&richer.missing)
            || part.unexplained.len() != richer.unexplained.len() + 1
        {
            return false;
        }
        let Some(item) = richer.anchors.iter().find(|a| a.role == Role::Item) else {
            return false;
        };
        let word = &self.evidence[item.edge];
        // นับเป็นหลักฐานส่วนย่อยเฉพาะคำที่ยังไม่ผูกจริง ไม่ตัดขอบไม่แน่นอนหรือคู่ขัด
        let Some(gap) =
            unresolved(self, &part.anchors, &part.unexplained).position(|(span, reason)| {
                let Residual::Unbound(i) = reason else {
                    return false;
                };
                span == &word.span
                    && self.evidence[i].span == word.span
                    && Slot::Content.bind(&self.evidence[i]) == Binding::Item(&word.concept)
            })
        else {
            return false;
        };
        self.compare_fragment(richer, part, Some(gap))
    }

    fn same_fragment(&self, a: &PartialReading, b: &PartialReading) -> bool {
        self.compare_fragment(a, b, None)
    }

    // ตัดเฉพาะคู่บทบาทกับช่องที่พิสูจน์แล้วออกจากการเทียบ ไม่แก้ทางอ่านต้นฉบับ
    fn compare_fragment(
        &self,
        a: &PartialReading,
        b: &PartialReading,
        covered_gap: Option<usize>,
    ) -> bool {
        let key = |i: usize| {
            let w = &self.evidence[i];
            (&w.span, w.class, &w.concept, &w.compatibility)
        };
        let role = |x: &Anchor| (x.role, key(x.edge));
        // ใช้ผลการผูกบนทางนั้นเหมือนตอนอธิบาย ไม่ตัดสินจากชนิดศัพท์ลำพัง
        // คงความต่างระหว่างขอบไม่แน่นอน คำที่ยังผูกไม่ได้ และกรรมที่ขัดกับหัวโดยตรง
        #[derive(PartialEq)]
        enum GapMeaning<'a, K> {
            Unknown,
            UnboundItem(&'a str),
            UncertainItem(&'a str),
            Unbound(K),
            Uncertain(K),
            QuantityUnit(K, K),
            Incompatible(K, K),
        }
        let meaning = |reason: Residual| match reason {
            Residual::QuantityUnit { quantity, unit } => {
                GapMeaning::QuantityUnit(key(quantity), key(unit))
            }
            Residual::Unknown => GapMeaning::Unknown,
            Residual::Incompatible { predicate, object } => {
                GapMeaning::Incompatible(key(predicate), key(object))
            }
            Residual::Boundary(i) | Residual::Unbound(i) => {
                let w = &self.evidence[i];
                let item = matches!(w.class, Class::Noun | Class::Object);
                match (matches!(reason, Residual::Boundary(_)), item) {
                    (true, true) => GapMeaning::UncertainItem(w.concept.as_str()),
                    (false, true) => GapMeaning::UnboundItem(w.concept.as_str()),
                    (true, false) => GapMeaning::Uncertain(key(i)),
                    (false, false) => GapMeaning::Unbound(key(i)),
                }
            }
        };
        let (na, ea) = self.fragment_ending(a);
        let (nb, eb) = self.fragment_ending(b);
        let (ga, gb) = if covered_gap.is_some() {
            (&a.unexplained[..], &b.unexplained[..])
        } else {
            (self.scoped_gaps(a), self.scoped_gaps(b))
        };
        a.domain == b.domain
            && ea == eb
            && (covered_gap.is_some() || a.missing == b.missing)
            && a.blocked == b.blocked
            && a.anchors[..na]
                .iter()
                .filter(|x| covered_gap.is_none() || x.role != Role::Item)
                .map(role)
                .eq(b.anchors[..nb].iter().map(role))
            && unresolved(self, &a.anchors, ga)
                .map(|(span, r)| (span, meaning(r)))
                .eq(unresolved(self, &b.anchors, gb)
                    .enumerate()
                    .filter(|(i, _)| Some(*i) != covered_gap)
                    .map(|(_, (span, r))| (span, meaning(r))))
    }

    pub(super) fn competition_question(&self) -> Option<Request> {
        if !self.sc1_scope
            || self.partials.len() < 2
            || !self.candidates.is_empty()
            || !self.clauses.is_empty()
            || !self.issues.is_empty()
            || !self
                .partials
                .iter()
                .all(|p| self.sc_frame(p) && matches!(p.request, Request::Explain(_)))
        {
            return None;
        }
        match self.evidence_request()? {
            r @ Request::Evidence(Explanation::CheckSplit { .. } | Explanation::Competing(_)) => {
                Some(r)
            }
            _ => None,
        }
    }

    fn explanation(
        &self,
        path: &[usize],
        head: usize,
        proposed: Option<usize>,
        assessment: &FragmentUse<'_>,
    ) -> Option<Explanation> {
        let p = assessment.source;
        use Explanation::*;
        let at = |pos: usize| &self.evidence[path[pos]];
        let predicate = at(head);
        let scope = |edge: usize| {
            matches!(
                self.evidence[edge].class,
                Class::Negation
                    | Class::Time
                    | Class::Degree
                    | Class::Condition
                    | Class::Operator
                    | Class::Modifier
            )
        };
        let mut reasons = unresolved(self, &p.anchors, &p.unexplained);
        let (first, reason) = reasons.next()?;
        let second = reasons.next();
        if let Request::Explain(span) = &p.request
            && p.unexplained.iter().any(|gap| {
                matches!(gap.kind, GapKind::UncertainBoundary(_))
                    && gap.span.start >= span.start
                    && gap.span.end <= span.end
            })
        {
            return Some(Boundary(span.clone()));
        }
        if p.missing.contains(&Role::Actor) {
            let word = proposed
                .map(|i| at(i).span.clone())
                .or_else(|| match reason {
                    Residual::Incompatible { object, .. } => {
                        Some(self.evidence[object].span.clone())
                    }
                    _ => None,
                });
            return Some(Actor {
                head: predicate.span.clone(),
                word,
            });
        }
        if !p
            .anchors
            .iter()
            .any(|a| a.role == Role::Actor && self.evidence[a.edge].class == Class::Owner)
            || matches!(reason, Residual::Boundary(_))
        {
            return None;
        }
        if let SubjectMatter::Relation {
            head: bound,
            argument,
        } = assessment.content
            && bound == path[head]
        {
            let word = &self.evidence[argument];
            // การถามเฉพาะท้ายต้องมีหลักฐานของอนุประโยคก่อนหน้าครบ
            if matches!(reason, Residual::Unknown)
                && second.is_none()
                && first.start >= word.span.end
            {
                let prefix = at(0).span.start..at(path.len() - 1).span.end;
                return Some(
                    if p.missing.is_empty()
                        && prefix.end <= first.start
                        && interpret::complete_prefix(self, path)
                    {
                        Tail {
                            prefix,
                            gap: first.clone(),
                        }
                    } else {
                        Restate
                    },
                );
            }
            return Some(match reason {
                Residual::Unbound(edge) if scope(edge) => Scope {
                    marker: first.clone(),
                    word: word.span.clone(),
                },
                Residual::Unbound(_) => Relation {
                    link: word.span.clone(),
                    word: first.clone(),
                },
                _ => Restate,
            });
        }
        if let Residual::Incompatible { predicate, object } = reason {
            let other = match second {
                Some((s, Residual::Unknown)) => Some(Extra::Unknown(s.clone())),
                Some((s, Residual::Unbound(i))) if scope(i) => Some(Extra::Scope(s.clone())),
                Some((s, Residual::Unbound(_))) => Some(Extra::Unbound(s.clone())),
                _ => None,
            };
            return Some(Incompatible {
                head: self.evidence[predicate].span.clone(),
                object: self.evidence[object].span.clone(),
                other,
            });
        }
        let Some(i) = proposed else {
            if second.is_some() || first.start < predicate.span.end {
                return None;
            }
            let word = predicate.span.clone();
            return match reason {
                Residual::Unknown => Some(Unknown {
                    gap: first.clone(),
                    word,
                }),
                Residual::Unbound(edge) if scope(edge) => Some(Scope {
                    marker: first.clone(),
                    word,
                }),
                _ => None,
            };
        };
        if first.start < predicate.span.end
            || !p
                .unexplained
                .iter()
                .any(|gap| gap.kind == GapKind::Unbound(path[i]))
        {
            return Some(Restate);
        }
        let word = at(i).span.clone();
        Some(match reason {
            Residual::Unbound(edge) if scope(edge) => Scope {
                marker: first.clone(),
                word,
            },
            Residual::Unbound(_) => Relation {
                link: first.clone(),
                word,
            },
            Residual::Unknown => Unknown {
                gap: first.clone(),
                word,
            },
            _ => Restate,
        })
    }
}

// อ่านเฉพาะหลักฐานของ Partial ทางเดียว ไม่อนุมานหัวจากทางอื่นใน lattice
fn unresolved<'a>(
    t: &'a Turn,
    anchors: &'a [Anchor],
    gaps: &'a [Gap],
) -> impl Iterator<Item = (&'a Range<usize>, Residual)> + use<'a> {
    let predicate = anchors
        .iter()
        .find(|a| a.role == Role::Predicate)
        .map(|a| a.edge);
    let item = anchors
        .iter()
        .find(|a| a.role == Role::Item)
        .map(|a| a.edge);
    gaps.iter()
        .map(move |gap| (&gap.span, gap.residual(t, predicate, item, anchors)))
}

// รวมเฉพาะช่วงที่แสดง ไม่รวมความหมายของคำติดกันหรือเปลี่ยนสิทธิ์
fn explain(t: &Turn, anchors: &[Anchor], gaps: &[Gap], quantity: bool) -> Option<Request> {
    if gaps.is_empty() {
        return None;
    }
    let mut evidence = unresolved(t, anchors, gaps);
    let (first, reason) = evidence.next()?;
    let mut span = first.clone();
    for (next, _) in evidence {
        if span.end != next.start {
            break;
        }
        span.end = next.end;
    }
    if quantity && matches!(reason, Residual::Boundary(_)) && span.end > first.end {
        span.start = first.end;
    }
    Some(Request::Explain(span))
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
        let contiguous = |len: usize| path.len() >= len && self.continuous_prefix(&path[..len]);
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
        let concept = prefix(&[Noun, Copula]);
        let aggregate = prefix(&[Owner, Verb, Noun, Total, Query]);
        // มีเพียงต้นประโยคต่อเนื่อง ยังไม่ยืนยันชนิดเหตุหรือบทบาทของฝ่ายที่สอง
        if matches!(
            path.first().map(|&i| self.evidence[i].class),
            Some(Owner | Label | Quoted | Pronoun)
        ) && prefix(&[class(0), Transfer])
            && !self.rules.contains(&"event.unresolved_arguments")
        {
            self.rules.push("event.unresolved_arguments");
        }
        // กิจกรรมต่อจากกริยาเคลื่อนที่อาจเป็นส่วนเติมเต็ม แม้ยังอ่านจุดหมายไม่ครบ
        let activity_tail = |i: usize| {
            i > 0
                && class(i) == Activity
                && class(i - 1) == Motion
                && self.continuous_path(&path[i - 1..=i])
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
                let before = &self.input[start..self.evidence[path[i]].span.start];
                if Self::clause_separator(if i == 0 { before.trim_start() } else { before }) {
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
                if embedded(i) {
                    return false;
                }
                let word = &self.evidence[path[i]];
                let quoted = || {
                    class(i) == Quoted
                        && i == head + 1
                        && self.continuous(self.evidence[path[head]].span.end..word.span.start)
                };
                match domain {
                    // Activity เป็นหัว Event อยู่แล้ว ไม่ลดเป็น Item
                    Domain::Interest => {
                        if self.sc1_scope {
                            return matches!(Slot::Content.bind(word), Binding::Item(_));
                        }
                        matches!(Slot::Content.bind(word), Binding::Item(_))
                            && match word.class {
                                Object => i == head + 1,
                                Quoted => quoted(),
                                _ => true,
                            }
                    }
                    Domain::Event if class(head) == Transitive => matches!(
                        Slot::ObjectOf(&self.evidence[path[head]]).bind(word),
                        Binding::Object(_)
                    ),
                    Domain::Identity => class(i) == kind || quoted(),
                    _ => class(i) == kind,
                }
            })
        });
        // เก็บผู้สมัครไว้เป็นหลักฐานของส่วนที่พบ แม้ยังยืนยันบทบาทไม่ได้
        let proposed = item;
        let scope_end = head;
        let (item, scope_end) = if self.sc1_scope
            && (domain == Domain::Interest
                || (domain == Domain::Event && class(head) == Transitive))
        {
            let supported =
                proposed.filter(|&i| interpret::supports_argument(self, &path[head..=i]));
            (supported, supported.map_or(head, |i| i - 1))
        } else {
            (item, scope_end)
        };
        if actor.is_none() && !concept {
            let other_evidence = proposed.is_some_and(|i| i > head)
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
        let mut amount = None;
        let mut unit = None;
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
                    Activity => {
                        i == head && matches!(Slot::Content.bind(word), Binding::Activity(_))
                    }
                    Verb | Feel | Motion | Transitive | Name | Rename => i == head,
                    State | Noun | Object | Place | Label | Quoted => Some(i) == item,
                    Number | Query
                        if domain == Domain::Possession
                            && i > item.unwrap_or(head)
                            && amount.is_none() =>
                    {
                        amount = Some(edge);
                        true
                    }
                    Classifier
                        if unit.is_none()
                            && let Some(q) = amount =>
                    {
                        let link = count_link(self, item.map(|i| path[i]), q, edge);
                        if link != CountLink::Detached {
                            unit = Some(edge);
                        }
                        link == CountLink::Supported
                            || (link == CountLink::QuantityUnit && item.is_none())
                    }
                    Condition | Negation | Operator => i <= scope_end,
                    Time => true,
                    Degree => (state || domain == Domain::Interest) && i > head,
                    Particle | Question => i > head,
                    _ => false,
                };
            // ขอบกลางที่ยังระบุขอบเขตไม่ได้ไม่ควรกลายเป็น Time หรือ Degree ของหัวโดยปริยาย
            let bound =
                bound && !(item.is_none() && head < i && proposed.is_some_and(|end| i < end));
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
        let quantity = amount.is_some();
        if quantity && unit.is_none() {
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
        } else if let Some(request) = explain(self, &anchors, &gaps, quantity) {
            request
        } else if let Some(slot) = missing.first() {
            Request::Supply(*slot)
        } else {
            return Ok(());
        };
        self.charge_candidate(1)?;
        let reading = PartialReading {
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
        };
        if self.sc1_scope
            && matches!(reading.request, Request::Explain(_))
            && (domain == Domain::Interest
                || (domain == Domain::Event && self.evidence[path[head]].class == Transitive))
        {
            // หากมีคู่แข่ง ใช้ทางที่ประกอบส่วนต้นได้เฉพาะเพื่อถามยืนยันการแบ่งข้อความ
            let assessment = FragmentUse::new(self, &reading);
            let detail = self.explanation(path, head, proposed, &assessment);
            if self.partials.is_empty() || matches!(detail, Some(Explanation::Tail { .. })) {
                self.sc1_explanation = detail;
            } else if !matches!(self.sc1_explanation, Some(Explanation::Tail { .. })) {
                self.sc1_explanation = Some(Explanation::Restate);
            }
        }
        self.partials.push(reading);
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

    pub(super) fn incomplete_count_owner(&self, p: &PartialReading) -> Option<usize> {
        if p.domain != Domain::Possession
            || !p.missing.contains(&Role::Classifier)
            || !p.anchors.iter().any(|a| a.role == Role::Quantity)
        {
            return None;
        }
        p.anchors
            .iter()
            .find(|a| a.role == Role::Actor && self.evidence[a.edge].class == Class::Owner)
            .map(|a| a.edge)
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
        // ตรวจการแข่งขันก่อนจัดลำดับคำถาม ใช้งบเปรียบเทียบเดิมครั้งเดียวต่อคู่
        let semantic = if self.partials.len() > 1
            && (self.sc1_scope
                || self
                    .partials
                    .iter()
                    .any(|p| self.incomplete_count_owner(p).is_some()))
            && self.partials.iter().any(|p| {
                self.sc_frame(p)
                    || (p.domain == Domain::Possession
                        && p.anchors.iter().any(|a| a.role == Role::Quantity))
            }) {
            let first = self
                .partials
                .iter()
                .max_by_key(|p| p.anchors.iter().filter(|a| a.role != Role::Ending).count())
                .unwrap();
            let mut conflict = false;
            for other in self.partials.iter().filter(|p| !std::ptr::eq(*p, first)) {
                self.work.compare(self.limits)?;
                if !self.same_fragment(first, other) && !self.covers_count(first, other) {
                    conflict = true;
                    break;
                }
            }
            Some(conflict)
        } else {
            None
        };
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
        if let Some(conflict) = semantic {
            return Ok(conflict);
        }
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
        if !self.continuous_prefix(&path[..n]) {
            return Ok(false);
        }
        let mut cursor = self.evidence[path[n - 1]].span.end;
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
        if ids
            .first()
            .is_none_or(|&i| self.evidence[i].span.start != span.start)
            || ids
                .last()
                .is_none_or(|&i| self.evidence[i].span.end != span.end)
            || !self.continuous_path(ids)
        {
            return result;
        }
        let kinds: Vec<_> = ids.iter().map(|&i| self.evidence[i].class).collect();
        let token = |i: usize| &self.evidence[ids[i]];
        let (end, ending) = Ending::read(&kinds, token);
        if end == 0 || ending.explicit_question() || ending.confirmation != Confirmation::None {
            return result;
        }
        let body = &kinds[..end];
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

#[cfg(test)]
mod sc1 {
    use super::*;

    // อ่านจากทางที่เกิดขึ้นจริง ไม่ใช้กฎรวมของ Turn เพื่อเดาสาเหตุ
    fn causes(t: &Turn) -> Vec<&'static str> {
        let p = &t.partials[0];
        unresolved(t, &p.anchors, &p.unexplained)
            .map(|(_, reason)| match reason {
                Residual::Unknown => "unknown",
                Residual::Boundary(_) => "boundary",
                Residual::QuantityUnit { .. } => "quantity-unit",
                Residual::Unbound(_) => "unbound",
                Residual::Incompatible { .. } => "incompatible",
            })
            .collect()
    }

    #[test]
    fn mixed_reasons() {
        for (raw, expected) in [
            ("ผมชอบดื่มข้าวไม่", vec!["incompatible", "unbound"]),
            ("ผมดื่มข้าว XYZ", vec!["incompatible", "unknown"]),
            ("ผมชอบชาXYZ", vec!["boundary", "unknown"]),
            ("ผมชอบไม่", vec!["unbound"]),
        ] {
            let t = Engine::default().turn(&mut Session::default(), raw);
            assert_eq!(t.status, Status::Partial);
            assert!(t.chosen.is_none());
            assert_eq!(t.revision_after, 0);
            assert_eq!(causes(&t), expected, "{raw}");
        }
    }

    #[test]
    fn resource_roles() {
        for (verb, item, activity) in [("วาด", "ภาพ", "ปั่น"), ("XYZ", "QRT", "PLN")]
        {
            let rows = format!(
                "{verb} transitive draw visual\n{item} object picture visual\n{activity} activity cycle -"
            );
            let e = Engine::with_resources(&rows).unwrap();
            for (tail, expected) in [
                (
                    item.to_owned(),
                    Frame::Interest {
                        actor: Entity::Speaker,
                        item: "picture".into(),
                    },
                ),
                (
                    activity.to_owned(),
                    Frame::Event {
                        actor: Entity::Speaker,
                        activity: "cycle".into(),
                        argument: None,
                    },
                ),
                (
                    format!("{verb}{item}"),
                    Frame::Event {
                        actor: Entity::Speaker,
                        activity: "draw".into(),
                        argument: Some(Argument::Object("picture".into())),
                    },
                ),
            ] {
                for prefix in ["ผมชอบ", "ผมไม่ชอบ"] {
                    let raw = format!("{prefix}{tail}");
                    let t = e.turn(&mut Session::default(), &raw);
                    assert_eq!(t.status, Status::Understood, "{raw}");
                    let c = t.chosen.unwrap();
                    assert_eq!(c.frame, expected);
                    assert_eq!(c.scope.contains(&Operator::Negate), prefix == "ผมไม่ชอบ");
                    let partial = e.turn(&mut Session::default(), &format!("{raw} JJJ"));
                    assert!(partial.chosen.is_none());
                    assert_eq!(partial.revision_after, 0);
                    let (role, concept) = if tail == activity {
                        (Role::Predicate, "cycle")
                    } else {
                        (Role::Object, "picture")
                    };
                    assert!(
                        partial.partials.iter().any(|p| {
                            p.blocked.contains(&Blocked::FactWrite)
                                && p.anchors.iter().any(|a| {
                                    a.role == role && partial.evidence[a.edge].concept == concept
                                })
                                && p.anchors
                                    .iter()
                                    .any(|a| partial.evidence[a.edge].class == Class::Negation)
                                    == prefix.contains("ไม่")
                                && p.unexplained.iter().any(|g| {
                                    g.kind == GapKind::Unknown
                                        && &partial.input[g.span.clone()] == "JJJ"
                                })
                        }),
                        "{raw}"
                    );
                }
            }
        }
    }

    #[test]
    fn fixed_raw_transfer() {
        for raw in ["ผมวาดภาพ", "ผมชอบวาดภาพ"] {
            for (row, expected) in [
                ("", "unknown"),
                ("QRT object picture visual", "unknown"),
                ("ภาพ object picture other", "incompatible"),
                ("ภาพ object picture visual", "bound"),
            ] {
                let e =
                    Engine::with_resources(&format!("วาด transitive draw visual\n{row}")).unwrap();
                let mut session = Session::default();
                let seed = e.turn(&mut session, "ผมมีแมวสองตัว");
                assert_eq!(seed.revision_after, 1);
                let t = e.turn(&mut session, raw);
                if expected == "bound" {
                    assert!(
                        matches!(t.chosen.unwrap().frame, Frame::Event{argument:Some(Argument::Object(ref o)),..} if o=="picture")
                    );
                } else {
                    assert_eq!(t.status, Status::Partial);
                    let p = &t.partials[0];
                    assert!(p.missing.contains(&Role::Object));
                    assert!(
                        p.anchors
                            .iter()
                            .any(|a| a.role == Role::Predicate
                                && t.evidence[a.edge].concept == "draw")
                    );
                    assert_eq!(causes(&t), [expected]);
                    assert_eq!(session.revision(), 1);
                    assert!(t.chosen.is_none() && t.focus_after.is_none());
                }
            }
        }
    }

    #[test]
    fn scope_and_budget() {
        let e = Engine::default();
        for raw in [
            "ผมชอบไม่ชา",
            "ผมชอบชาไม่",
            "ผมดื่มไม่ข้าว",
            "ผมดื่ม XYZ ข้าว",
            "เขาชอบชา",
        ] {
            let t = e.turn(&mut Session::default(), raw);
            assert!(t.chosen.is_none() && t.revision_after == 0);
            if !t.partials.is_empty() {
                assert!(!causes(&t).contains(&"incompatible"));
            }
        }
        for engine in [
            e.clone().with_budget(0),
            e.clone().with_work_limits(0, 256, 2048),
            e.with_lexical_limits(0, 0),
        ] {
            let t = engine.turn(&mut Session::default(), "ผมชอบดื่มข้าวไม่");
            assert_eq!(t.status, Status::Incomplete);
            assert!(t.chosen.is_none() && t.revision_after == 0);
        }
    }

    #[test]
    fn predicate_competes_with_item() {
        let e = Engine::with_resources("XYZ transitive draw visual\nQRT object picture visual")
            .unwrap();
        let t = e.turn(&mut Session::default(), "ผมชอบQRT XYZQZZ");
        assert!(t.chosen.is_none() && t.revision_after == 0);
        assert!(!t.partials.is_empty());
        assert!(t.partials.iter().all(|p| {
            !p.anchors
                .iter()
                .any(|a| t.evidence[a.edge].concept == "picture")
        }));
        assert!(t.evidence.iter().any(|w| w.class == Class::Transitive));
    }

    #[test]
    fn residual_path_ownership() {
        let t = Engine::default().turn(&mut Session::default(), "ผมชอบดื่มข้าวไม่");
        let p = &t.partials[0];
        let mut reasons = unresolved(&t, &p.anchors, &p.unexplained);
        let (span, Residual::Incompatible { predicate, object }) = reasons.next().unwrap() else {
            panic!("ต้องระบุขอบคู่ที่ไม่ตรงชนิด")
        };
        assert_eq!(t.evidence[predicate].surface, "ดื่ม");
        assert_eq!(t.evidence[object].span, *span);
        assert_eq!(&t.input[span.clone()], "ข้าว");
        assert!(
            matches!(reasons.next(), Some((_, Residual::Unbound(i))) if t.evidence[i].class==Class::Negation)
        );
        assert_eq!(p.request, Request::Explain(span.start..t.input.len()));
        // เมื่อไม่มีหัวของทางนี้ ห้ามใช้กริยาจากทั้ง Turn มาอธิบาย
        assert!(matches!(
            unresolved(&t, &[], &p.unexplained).next(),
            Some((_, Residual::Unbound(_)))
        ));
    }

    #[test]
    fn quantity_classifier_incompatibility_is_preserved_in_partial_path() {
        let t = Engine::default().turn(&mut Session::default(), "ผมมีหนังสือ2ตัว XYZ");
        assert!(t.partials.iter().any(|p| {
            p.unexplained
                .iter()
                .any(|gap| &t.input[gap.span.clone()] == "ตัว")
                && p.unexplained
                    .iter()
                    .any(|gap| &t.input[gap.span.clone()] == "XYZ")
        }));
        let partial = t
            .partials
            .iter()
            .find(|p| {
                p.unexplained
                    .iter()
                    .any(|gap| &t.input[gap.span.clone()] == "ตัว")
            })
            .unwrap();
        assert!(matches!(
            unresolved(&t, &partial.anchors, &partial.unexplained).next(),
            Some((_, Residual::Incompatible { .. }))
        ));
        assert_eq!(t.status, Status::Ambiguous);
        assert_eq!(t.revision_after, 0);
    }
}

#[cfg(test)]
mod sc1_qa01 {
    use super::*;

    fn controlled(rows: &str) -> Engine {
        Engine {
            sc1_scope: true,
            ..Engine::with_resources(rows).unwrap()
        }
    }

    #[test]
    fn unresolved_argument() {
        let e = controlled("PX transitive paint pigment\nVZ object red pigment");
        for (raw, argument, slot) in [
            ("ผมดื่มไม่ชา", "ชา", Role::Object),
            ("ผมPXไม่VZ", "VZ", Role::Object),
            ("ผมPXข้าว VZ", "VZ", Role::Object),
            ("ผมPX XXX VZ", "VZ", Role::Object),
            ("ผมชอบไม่แมว", "แมว", Role::Argument),
            ("ผมชอบ XXX ชา", "ชา", Role::Argument),
        ] {
            let t = e.turn(&mut Session::default(), raw);
            assert_eq!(t.status, Status::Partial, "{raw}");
            assert!(t.chosen.is_none() && t.revision_after == 0);
            assert!(!t.partials.is_empty());
            for p in &t.partials {
                assert!(p.anchors.iter().any(|a| a.role == Role::Actor));
                assert!(
                    p.anchors
                        .iter()
                        .any(|a| matches!(a.role, Role::Operator | Role::Predicate))
                );
                assert!(
                    !p.anchors
                        .iter()
                        .any(|a| t.evidence[a.edge].surface == argument),
                    "{raw} {p:?}"
                );
                assert!(p.missing.contains(&slot));
                assert!(
                    p.unexplained
                        .iter()
                        .any(|g| g.span.end <= raw.len() - argument.len())
                );
                assert!(p.unexplained.iter().any(
                    |g| matches!(g.kind, GapKind::Unbound(i) if t.evidence[i].surface==argument)
                ));
            }
        }
    }

    #[test]
    fn supported_scope() {
        let e =
            controlled("PX transitive paint pigment\nVZ object red pigment\nRQ operator desire -");
        for (base, object, role) in [
            ("ผมดื่ม ชา", "ชา", Role::Object),
            ("ถ้าผมไม่ชอบดื่มชา", "ชา", Role::Object),
            ("เมื่อวานผมไม่ดื่มชา", "ชา", Role::Object),
            ("ผมชอบอยากแมว", "แมว", Role::Item),
            ("ผมชอบอยากชา", "ชา", Role::Object),
            ("ผมชอบRQ VZ", "VZ", Role::Object),
            ("ผมไม่ชอบPX VZ", "VZ", Role::Object),
        ] {
            let full = e.turn(&mut Session::default(), base);
            assert_eq!(full.status, Status::Understood, "{base}");
            let t = e.turn(&mut Session::default(), &format!("{base} JJJ"));
            assert_eq!(t.status, Status::Partial, "{base}");
            let p = &t.partials[0];
            assert!(
                p.anchors
                    .iter()
                    .any(|a| a.role == role && t.evidence[a.edge].surface == object),
                "{base}"
            );
            assert!(p.missing.is_empty());
            for class in [
                Class::Condition,
                Class::Negation,
                Class::Operator,
                Class::Time,
            ] {
                assert_eq!(
                    p.anchors
                        .iter()
                        .filter(|a| t.evidence[a.edge].class == class)
                        .count(),
                    full.evidence.iter().filter(|w| w.class == class).count(),
                    "{base} {class:?}"
                );
            }
            assert_eq!(p.unexplained.len(), 1);
            assert_eq!(&t.input[p.unexplained[0].span.clone()], "JJJ");
            assert_eq!(p.unexplained[0].kind, GapKind::Unknown);
            assert!(t.chosen.is_none() && t.revision_after == 0);
        }
    }

    #[test]
    fn intervening_evidence() {
        let e =
            controlled("UV transitive weave fibre\nWX object silk fibre\nRC object clay mineral");
        for (raw, middle, last) in [
            ("ผมชอบUVRC WX", "RC", "WX"),
            ("ผมUV วันนี้ WX", "วันนี้", "WX"),
            ("ผมUV ไม่ WX", "ไม่", "WX"),
            ("ผมชอบ นิดหน่อย แมว", "นิดหน่อย", "แมว"),
            ("ผมชอบ XYZ แมว", "XYZ", "แมว"),
            ("ผมชอบดื่มไม่ชา", "ไม่", "ชา"),
        ] {
            let t = e.turn(&mut Session::default(), raw);
            assert_eq!(t.status, Status::Partial, "{raw}");
            for p in &t.partials {
                let g = p
                    .unexplained
                    .iter()
                    .find(|g| &t.input[g.span.clone()] == middle)
                    .unwrap();
                assert_eq!(g.kind == GapKind::Unknown, middle == "XYZ");
                assert!(
                    p.unexplained.iter().any(
                        |g| matches!(g.kind,GapKind::Unbound(i) if t.evidence[i].surface==last)
                    )
                );
                assert!(p.blocked.contains(&Blocked::FactWrite));
                if middle == "RC" {
                    let mut reasons = unresolved(&t, &p.anchors, &p.unexplained);
                    assert!(matches!(
                        reasons.next(),
                        Some((_, Residual::Incompatible { .. }))
                    ));
                    assert!(matches!(reasons.next(), Some((_, Residual::Unbound(_)))));
                    assert!(reasons.next().is_none());
                }
            }
        }
    }

    #[test]
    fn impact() {
        for raw in [
            "ผมดื่มไม่ชา",
            "ผมPXไม่VZ",
            "ผมดื่มข้าว ชา",
            "ผมดื่ม XYZ ชา",
            "ผมชอบไม่แมว",
            "ผมชอบอยากชา JJJ",
            "ผมดื่มวันนี้ชา",
            "ผมดื่มไม่ชา JJJ",
            "ผมอยากเลี้ยงแมว",
            "ผมชอบ XXX ชา",
        ] {
            let rows = "PX transitive paint pigment\nVZ object red pigment";
            let a = Engine::with_resources(rows)
                .unwrap()
                .turn(&mut Session::default(), raw);
            let b = controlled(rows).turn(&mut Session::default(), raw);
            assert_eq!(a.evidence, b.evidence);
            if raw == "ผมดื่มไม่ชา" {
                assert_eq!(a.partials[0].request, Request::Explain(18..27));
                assert_eq!(b.partials[0].request, Request::Explain(18..33));
                assert_eq!(b.partials[0].missing, [Role::Object]);
                assert_eq!(
                    b.partials[0]
                        .unexplained
                        .iter()
                        .map(|g| g.span.clone())
                        .collect::<Vec<_>>(),
                    [18..27, 27..33]
                );
            }
            assert!(
                a.chosen.is_none()
                    && b.chosen.is_none()
                    && a.candidates.is_empty()
                    && b.candidates.is_empty()
            );
            assert_eq!(
                (b.revision_after, b.context_after),
                (a.revision_after, a.context_after)
            );
            assert!(b.focus_after.is_none() && b.topic_after.is_none() && b.pending.is_none());
            eprintln!(
                "{raw} {:?} {:?} → {:?} {:?} {}",
                a.status, a.plan, b.status, b.plan, b.response
            );
        }
    }
}

#[cfg(test)]
mod sc_mig {
    use super::*;

    fn engine(rows: &str) -> Engine {
        Engine {
            sc1_scope: true,
            ..Engine::with_resources(rows).unwrap()
        }
    }

    #[test]
    fn s06_lexical_evidence() {
        let e = engine("");
        let mut s = Session::default();
        e.turn(&mut s, "ผมชอบเลี้ยงสัตว์");
        e.turn(&mut s, "ผมชอบอะไร");
        let t = e.turn(&mut s, "ผมอยากเลี้ยงแมว");
        let p = &t.partials[0];
        assert_eq!(t.status, Status::Partial);
        assert!(t.chosen.is_none() && p.missing.contains(&Role::Argument));
        assert!(!p.anchors.iter().any(|a| a.role == Role::Item));
        assert!(
            t.response.contains("«แมว»") && t.response.contains("«เลี้ยง»"),
            "{}",
            t.response
        );
        assert!(!t.response.contains("คุณอยากเลี้ยงแมว"));
        assert_eq!(t.revision_before, t.revision_after);
    }

    #[test]
    fn scope_and_lexicon() {
        for (raw, words) in [
            ("ผมดื่มไม่ชา", ["«ไม่»", "«ชา»"]),
            ("ผมชอบไม่แมว", ["«ไม่»", "«แมว»"]),
            ("ผมดื่มวันนี้ชา", ["«วันนี้»", "«ชา»"]),
        ] {
            let t = engine("").turn(&mut Session::default(), raw);
            assert!(
                words.iter().all(|w| t.response.contains(w)),
                "{}",
                t.response
            );
            assert!(t.status == Status::Partial && t.chosen.is_none() && t.revision_after == 0);
            assert!(!t.response.contains("ไม่ทราบว่า"));
        }
    }

    #[test]
    fn transferred_reason_and_scope() {
        let rows = "ขัด transitive polish gem\nพลอย object jewel gem\nลินิน object linen textile\nโปรด operator prefer -\nใคร่ operator desire -";
        let e = engine(rows);
        for (raw, quotes, expected) in [
            ("ผมขัดไม่พลอย", ["«ไม่»", "«พลอย»"], Status::Partial),
            ("ผมโปรดไม่พลอย", ["«ไม่»", "«พลอย»"], Status::Partial),
            ("ผมขัดลินิน พลอย", ["«ลินิน»", "«พลอย»"], Status::Partial),
            ("ผมขัดลินินไม่", ["«ลินิน»", "«ไม่»"], Status::Partial),
            ("ผมขัดลินิน ZJB", ["«ลินิน»", "«ZJB»"], Status::Partial),
            ("ผมขัด ZJB พลอย", ["«ZJB»", "«พลอย»"], Status::Partial),
            (
                "ผมโปรดใคร่พลอย ZJB",
                ["«ผมโปรดใคร่พลอย»", "«ZJB»"],
                Status::Ambiguous,
            ),
        ] {
            let t = e.turn(&mut Session::default(), raw);
            assert_eq!(t.status, expected, "{raw}");
            assert!(t.chosen.is_none() && t.revision_after == 0 && t.pending.is_none());
            assert!(
                quotes.iter().all(|q| t.response.contains(q)),
                "{raw} {} {:?} {:?}",
                t.response,
                t.partials,
                t.evidence
            );
            assert!(!t.response.contains("ผิด") && !t.response.contains("บันทึก"));
        }
    }

    #[test]
    fn insufficient_and_incomplete() {
        let e = engine("");
        for raw in ["วันนี้ชา", "ผมวันนี้ชา"] {
            let t = e.turn(&mut Session::default(), raw);
            assert_eq!(t.status, Status::Unsupported);
        }
        for raw in ["เขาดื่มวันนี้ชา", "ดื่มวันนี้ชา"]
        {
            let t = e.turn(&mut Session::default(), raw);
            assert!(t.response.contains("ใคร"), "{}", t.response);
            assert!(t.chosen.is_none());
        }
        for raw in ["ผมไม่ไม่ชอบชา JJJ", "ผมชอบชา กาแฟ JJJ"]
        {
            let t = e.turn(&mut Session::default(), raw);
            assert!(t.chosen.is_none() && !t.response.contains("ส่วนที่ต่อท้าย"));
        }
        for e in [
            e.clone().with_budget(0),
            e.clone().with_work_limits(0, 256, 2048),
            e.with_lexical_limits(0, 0),
        ] {
            let t = e.turn(&mut Session::default(), "ผมดื่มวันนี้ชา");
            assert_eq!(t.status, Status::Incomplete);
            assert_eq!(t.plan, Plan::Retry);
            assert!(t.chosen.is_none() && t.revision_after == 0);
        }
    }

    #[test]
    fn tail_requires_a_clause() {
        let e = engine("");
        let full = e.turn(&mut Session::default(), "ผมชอบอยากชา");
        let c = full.chosen.unwrap();
        assert_eq!(c.scope, [Operator::Prefer, Operator::Desire]);
        assert!(matches!(c.frame,Frame::Interest{ref item,..} if item=="tea"));
        let t = e.turn(&mut Session::default(), "ผมชอบอยากชา JJJ");
        assert!(
            matches!(t.plan,Plan::AskMissing(Request::Evidence(Explanation::Tail{prefix,gap})) if prefix==(0..33) && gap==(34..37))
        );
        assert!(t.chosen.is_none() && t.revision_after == 0);
        let e = engine("โปรด operator prefer -\nใคร่ operator desire -\nพลอย object jewel gem");
        let t = e.turn(&mut Session::default(), "ผมโปรดใคร่พลอย ZJB");
        assert!(t.partials.len() > 1);
        assert!(matches!(
            t.plan,
            Plan::AskMissing(Request::Evidence(Explanation::CheckSplit { .. }))
        ));
        assert!(!t.response.contains("ชอบ"));
    }

    #[test]
    fn alternative_arguments_and_boundaries() {
        let e = engine("");
        for raw in ["ผมดื่มชา กาแฟ", "ผมดื่มกาแฟ ชา"]
        {
            let t = e.turn(&mut Session::default(), raw);
            assert!(t.chosen.is_none() && t.revision_after == 0);
            assert!(
                t.response.contains("«ชา»") && t.response.contains("«กาแฟ»"),
                "{}",
                t.response
            );
            assert!(!t.response.contains("คุณดื่ม"));
        }
        let t = e.turn(&mut Session::default(), "ผมดื่มชาZZK");
        assert!(
            t.partials
                .iter()
                .all(|p| p.anchors.iter().all(|a| a.role != Role::Object))
        );
        assert!(!matches!(
            t.plan,
            Plan::AskMissing(Request::Evidence(Explanation::Tail { .. }))
        ));
        let t = e.turn(&mut Session::default(), "ผมชอบอยากชา Z\u{202e}Z");
        assert!(!t.response.contains('\u{202e}'));
        assert!(t.input.contains('\u{202e}'));
    }
    #[test]
    fn raw_boundary_is_not_a_confirmed_word() {
        let e = engine("พลอย object jewel gem\nโปรด operator prefer -");
        let t = e.turn(&mut Session::default(), "ผมโปรดZJBพลอย");
        assert!(
            t.response.contains("«ZJBพลอย»") && !t.response.contains("«ชอบ»"),
            "{}",
            t.response
        );
        assert!(t.response.contains("แบ่ง"));
        assert!(t.partials[0].missing.contains(&Role::Argument));
    }
    #[test]
    fn unknown_and_known_without_proposed_item() {
        let e = engine("โปรด operator prefer -\nขัด transitive polish gem");
        for (raw, head) in [("ผมโปรด ZJB", "«โปรด»"), ("ผมขัด ZJB", "«ขัด»")]
        {
            let t = e.turn(&mut Session::default(), raw);
            assert!(
                t.response.contains(head) && t.response.contains("«ZJB»"),
                "{}",
                t.response
            );
            assert!(t.chosen.is_none() && t.revision_after == 0);
        }
        let t = e.turn(&mut Session::default(), "ผมโปรดไม่");
        assert!(
            t.response.contains("«โปรด»")
                && t.response.contains("«ไม่»")
                && t.response.contains("ขยาย")
        );
    }
}

#[cfg(test)]
mod sc_qa02 {
    use super::*;

    fn engine(rows: &str) -> Engine {
        Engine {
            sc1_scope: true,
            ..Engine::with_resources(rows).unwrap()
        }
    }

    fn competition(e: &Engine, raw: &str, word: &str) {
        let t = e.turn(&mut Session::default(), raw);
        assert!(t.partials.len() >= 2, "{raw} {:?}", t.partials);
        assert_eq!(t.status, Status::Ambiguous, "{raw} {}", t.response);
        assert!(
            t.rules.contains(&"memory.ambiguous") && !t.rules.contains(&"memory.partial"),
            "{:?}",
            t.rules
        );
        assert!(t.response.contains(word), "{}", t.response);
        assert!(t.chosen.is_none() && t.pending.is_none() && t.candidates.is_empty());
        assert_eq!(t.revision_before, t.revision_after);
    }

    #[test]
    fn split() {
        competition(
            &engine("โปรด operator prefer -\nใคร่ operator desire -\nพลอย object jewel gem"),
            "ผมโปรดใคร่พลอย ZJB",
            "«ZJB»",
        );
    }
    #[test]
    fn pigment() {
        competition(
            &engine(
                "PX transitive paint pigment\nVZ object red pigment\nRX negation not -\nRX object copper pigment",
            ),
            "ผมPX RX VZ",
            "«RX»",
        );
    }
    #[test]
    fn fibre() {
        for extra in ["", "\nVQ object linen fibre"] {
            let rows = format!(
                "WX transitive weave fibre\nVQ object silk fibre\nVQ negation not -\nZK object cotton fibre{extra}"
            );
            for r in [
                rows.clone(),
                rows.lines().rev().collect::<Vec<_>>().join("\n"),
            ] {
                competition(&engine(&r), "ผมWX VQ ZK", "«VQ»");
            }
        }
    }
    #[test]
    fn transfer() {
        for raw in ["ผมหลอม JK โลหะ", "ผมชอบ JK โลหะ"] {
            competition(
                &engine(
                    "หลอม transitive melt metal\nJK object tin metal\nJK negation not -\nโลหะ object alloy metal",
                ),
                raw,
                "«JK»",
            );
        }
    }
    #[test]
    fn budget() {
        let e = engine(
            "WX transitive weave fibre\nVQ object silk fibre\nVQ negation not -\nZK object cotton fibre",
        );
        let raw = "ผมWX VQ ZK";
        let t = e
            .clone()
            .with_work_limits(2048, 2048, 0)
            .turn(&mut Session::default(), raw);
        assert_eq!((t.status, t.plan), (Status::Incomplete, Plan::Retry));
        assert!(t.chosen.is_none() && t.rules.contains(&"limit.group") && t.revision_after == 0);
        competition(&e.with_work_limits(2048, 2048, 1), raw, "«VQ»");
    }

    #[test]
    fn interrupted_suffix() {
        let e = engine("");
        let raw = "ผมชอบ ZJB นะครับ ?";
        let mut t = e.turn(&mut Session::default(), raw);
        // จำลองทางที่ข้าม RAW โดยคงขอบทุกคำไว้ตำแหน่งเดิม
        for separator in ["X", "\n", ","] {
            t.input.replace_range(38..39, separator);
            assert!(t.partials.iter().all(|p| t.fragment_ending(p).1.is_none()));
            assert!(!t.same_fragment(&t.partials[0], &t.partials[1]));
        }
        let limited = e
            .with_work_limits(2048, 2048, 0)
            .turn(&mut Session::default(), raw);
        assert_eq!(
            (limited.status, limited.plan),
            (Status::Incomplete, Plan::Retry)
        );
        assert!(limited.chosen.is_none() && limited.revision_after == 0);
    }

    #[test]
    fn spaced_ending() {
        check_suffix("", "ผมชอบ", "นะครับ");
    }

    #[test]
    fn transferred_suffix() {
        let rows = "NX particle soft -\nHY particle polite -\nNXHY particle soft_polite -\nQR transitive braid cord";
        for prefix in ["ผมQR", "ผมชอบ"] {
            check_suffix(rows, prefix, "NXHY");
            let e = engine(&rows.replace("soft_polite", "soft_ask"));
            let t = e.turn(&mut Session::default(), &format!("{prefix} ZJB NXHY ?"));
            assert_eq!(t.status, Status::Ambiguous);
            assert!(t.chosen.is_none());
        }
    }

    fn check_suffix(rows: &str, prefix: &str, suffix: &str) {
        let e = engine(rows);
        for space in [" ", "", "  ", "\t"] {
            let raw = format!("{prefix} ZJB {suffix}{space}?");
            let t = e.turn(&mut Session::default(), &raw);
            assert_eq!(t.status, Status::Partial, "{raw}");
            assert_eq!(t.input, raw);
            assert!(t.chosen.is_none() && t.pending.is_none() && t.revision_after == 0);
            let start = prefix.len() + 1;
            let mut lengths = Vec::new();
            for p in &t.partials {
                assert_eq!(p.unexplained.len(), 1);
                let g = &p.unexplained[0];
                assert_eq!(g.span, start..start + 3);
                assert_eq!(g.kind, GapKind::Unknown);
                assert_eq!(p.missing, t.partials[0].missing);
                let (n, ending) = t.fragment_ending(p);
                lengths.push(p.anchors.len() - n);
                assert_eq!(
                    ending,
                    Some((
                        start + 4..raw.len(),
                        Ending {
                            polite: true,
                            softened: true,
                            question_mark: true,
                            ..Ending::default()
                        }
                    ))
                );
            }
            assert!(lengths.contains(&2) && lengths.contains(&3));
        }
    }

    #[test]
    fn equivalent_ending() {
        let t = engine("").turn(&mut Session::default(), "ผมชอบ ZJB นะครับ");
        assert!(t.partials.len() >= 2, "{:?}", t.partials);
        assert_eq!(t.status, Status::Partial);
    }

    #[test]
    fn time_against_object() {
        let e = engine(
            "หลอม transitive melt metal\nJK object tin metal\nJK time past -\nโลหะ object alloy metal",
        );
        competition(&e, "ผมหลอม JK โลหะ", "«JK»");
        competition(&e, "ผมชอบ JK โลหะ", "«JK»");
    }

    #[test]
    fn single_reading() {
        let e = engine("หลอม transitive melt metal\nJK object tin metal\nโลหะ object alloy metal");
        for raw in ["ผมหลอม JK โลหะ", "ผมหลอม โลหะ JK", "ผมชอบ JK โลหะ"]
        {
            let t = e.turn(&mut Session::default(), raw);
            assert_eq!(t.status, Status::Partial);
            assert!(t.partials.len() == 1 && t.chosen.is_none());
            assert!(
                t.response.contains("«JK»") && t.response.contains("«โลหะ»"),
                "{}",
                t.response
            );
        }
    }

    #[test]
    fn ranking_is_not_meaning() {
        let mut t = engine("").turn(&mut Session::default(), "ผมดื่มไม่ชา");
        let mut other = t.partials[0].clone();
        other.request = Request::Scope;
        t.partials.push(other);
        assert_eq!(t.competing_fragments(), Ok(false));
        // เปลี่ยนเฉพาะความแน่นอนของขอบคำ แม้ช่วงและแนวคิดตรงกัน
        let g = &mut t.partials[1].unexplained[0];
        let GapKind::Unbound(edge) = g.kind else {
            panic!("ต้องเป็นคำที่ยังผูกไม่ได้")
        };
        g.kind = GapKind::UncertainBoundary(edge);
        assert_eq!(t.competing_fragments(), Ok(true));
    }

    #[test]
    fn grounded_prefix() {
        let e = engine("โปรด operator prefer -\nใคร่ operator desire -\nพลอย object jewel gem");
        let t = e.turn(&mut Session::default(), "ผมโปรดใคร่พลอย");
        assert_eq!(t.status, Status::Understood);
        assert_eq!(
            t.chosen.unwrap().scope,
            [Operator::Prefer, Operator::Desire]
        );
    }
}

#[cfg(test)]
mod semantic_foundation {
    use super::*;

    #[test]
    fn unresolved_paths_preserve_evidence_without_claiming_an_object() {
        for rows in [
            "VX noun book volume\nVX object book readable",
            "VX object book readable\nVX noun book volume",
        ] {
            let e = Engine::with_resources(&format!("PX transitive scan readable\n{rows}"))
                .unwrap()
                .with_production_semantics();
            for raw in [
                "ผมอ่านแต่มาลีมีหนังสือ",
                "ผมอ่านซอร์กหนังสือซอร์ก",
                "ผมPXแต่เขามีVX",
                "ผมPX และ VX",
                "ผมอ่าน, มาลีมีหนังสือ",
                "ผมPXZTVXZT",
                "ผมPXZTVXZT นะครับ",
                "ผมPX ZT VX",
            ] {
                let mut s = Session::default();
                e.turn(&mut s, "ผมมีปลา 8 ตัว");
                let t = e.turn(&mut s, raw);
                assert_eq!(t.status, Status::Partial, "{raw}");
                assert!(t.partials.len() >= 2 && t.chosen.is_none() && t.pending.is_none());
                assert!(
                    t.focus_after.is_none() && t.reasoning.is_none() && t.topic_after.is_none()
                );
                assert_eq!((t.revision_before, t.revision_after), (1, 1));
                assert_eq!(t.input, raw);
                let mut classes = Vec::new();
                for p in &t.partials {
                    assert!(p.missing.contains(&Role::Object));
                    assert!(p.blocked.contains(&Blocked::FactWrite));
                    assert!(
                        p.anchors
                            .iter()
                            .all(|a| !matches!(a.role, Role::Object | Role::Item))
                    );
                    for g in &p.unexplained {
                        let text = &raw[g.span.clone()];
                        if let GapKind::Unbound(i) | GapKind::UncertainBoundary(i) = g.kind {
                            assert_eq!(text, t.evidence[i].surface);
                            classes.push(t.evidence[i].class);
                        }
                    }
                }
                assert!(classes.contains(&Class::Noun) && classes.contains(&Class::Object));
                assert_eq!(e.turn(&mut s, "ผมมีปลากี่ตัว").plan, Plan::Recall(8));
            }
        }
    }

    #[test]
    fn differing_concepts_and_bound_roles_still_compete() {
        for (object, raw) in [
            ("image visual", "ผมPXZTVXZT"),
            ("book readable", "ผมดื่ม VX"),
            ("book readable", "ผมPX VX แต่เขามีVX"),
            ("book readable", "ผมPX VX ZT"),
        ] {
            let e = Engine::with_resources(&format!(
                "PX transitive scan readable\nVX noun book volume\nVX object {object}"
            ))
            .unwrap()
            .with_production_semantics();
            let t = e.turn(&mut Session::default(), raw);
            assert_eq!(t.status, Status::Ambiguous);
            assert!(t.chosen.is_none() && t.revision_after == 0);
        }
    }
}

#[cfg(test)]
mod foundation {
    use super::*;
    #[test]
    fn relationship_edges() {
        let e = Engine::default().with_production_semantics();
        for link in [" ", "\t", " XYZ ", " ไม่ ", " เมื่อวาน ", "\n", "\r\n", ","]
        {
            for unit in ["ตัว", "เล่ม"] {
                let raw = format!("ผมมีแมว2{link}{unit} ZZ");
                let t = e.turn(&mut Session::default(), &raw);
                let p = &t.partials[0];
                let role = |r| {
                    p.anchors
                        .iter()
                        .find(|a| a.role == r)
                        .map(|a| &t.evidence[a.edge].span)
                };
                let connected = matches!(link, " " | "\t");
                let reasons = unresolved(&t, &p.anchors, &p.unexplained).collect::<Vec<_>>();
                println!("{raw:?} {p:?} {reasons:?} {:?}", t.plan);
                assert_eq!(role(Role::Item), Some(&(12..21)));
                assert_eq!(role(Role::Quantity), Some(&(21..22)));
                let start = 22 + link.len();
                assert_eq!(
                    role(Role::Classifier).cloned(),
                    (connected && unit == "ตัว").then_some(start..start + unit.len())
                );
                assert_eq!(reasons.iter().any(|(_,r)|matches!(r,Residual::Incompatible{predicate,object} if t.evidence[*predicate].span==(12..21)&&t.evidence[*object].span==(start..start+unit.len()))),connected&&unit=="เล่ม");
                assert!(
                    t.chosen.is_none()
                        && t.revision_after == 0
                        && p.blocked.contains(&Blocked::FactWrite)
                );
            }
        }
    }
    #[test]
    fn transfer_links() {
        for rows in [
            "NX noun fish animal\nUK classifier animal -\nUK classifier piece -",
            "UK classifier piece -\nUK classifier animal -\nNX noun fish animal",
        ] {
            let engine = Engine::with_resources(rows)
                .unwrap()
                .with_production_semantics();
            for q in ["3", "กี่"] {
                for gap in ["", " XYZ ", "\n", "\r\n", " ไม่ "] {
                    let raw = format!("ผมมีNX{gap}{q} UK ZZ");
                    let t = engine.turn(&mut Session::default(), &raw);
                    assert!(
                        t.chosen.is_none() && t.revision_after == 0 && t.proof_source.is_none()
                    );
                    let mut found = [false; 3];
                    for p in &t.partials {
                        let reasons =
                            unresolved(&t, &p.anchors, &p.unexplained).collect::<Vec<_>>();
                        println!("{raw:?} {p:?} {reasons:?} {:?}", t.plan);
                        found[0] |= p.anchors.iter().any(|a| {
                            a.role == Role::Classifier && t.evidence[a.edge].concept == "animal"
                        });
                        for (_, r) in reasons {
                            match r {
                                Residual::Incompatible { predicate, object } => {
                                    assert_eq!(t.evidence[predicate].span, 12..14);
                                    assert_eq!(t.evidence[object].concept, "piece");
                                    found[1] = true;
                                }
                                Residual::QuantityUnit { quantity, unit } => {
                                    assert_eq!(&raw[t.evidence[quantity].span.clone()], q);
                                    assert_eq!(&raw[t.evidence[unit].span.clone()], "UK");
                                    found[2] = true;
                                }
                                _ => {}
                            }
                        }
                    }
                    assert_eq!(
                        found,
                        [
                            gap.is_empty(),
                            gap.is_empty(),
                            matches!(gap, " XYZ " | " ไม่ ")
                        ],
                        "{raw:?}"
                    );
                }
            }
        }
    }
    #[test]
    fn compound_question() {
        for raw in ["ผมมีแมว2เล่ม XYZ", "มีหนังสือ2ตัว XYZ", "ผมมีหนังสือ2ตัว XYZ"]
        {
            let t = Engine::default()
                .with_production_semantics()
                .turn(&mut Session::default(), raw);
            assert!(
                matches!(
                    t.plan,
                    Plan::AskMissing(Request::Evidence(Explanation::Incompatible {
                        other: Some(Extra::Unknown(_)),
                        ..
                    }))
                ),
                "{t:?}"
            );
            assert!(t.response.contains("XYZ") && t.chosen.is_none() && t.revision_after == 0);
        }
    }
    #[test]
    fn authority_after_count_gap() {
        let engine = Engine::default().with_production_semantics();
        for raw in ["ผมมีแมว2 ไม่ ตัว XYZ", "ผมมีแมว2เล่ม XYZ", "ผมมีแมว XYZ 2ตัว"]
        {
            let mut session = Session::default();
            assert_eq!(engine.turn(&mut session, "ผมมีแมว5ตัว").revision_after, 1);
            let t = engine.turn(&mut session, raw);
            assert!(
                t.pending.is_none()
                    && t.focus_after.is_none()
                    && t.proof_source.is_none()
                    && t.chosen.is_none()
            );
            assert_eq!(t.revision_after, 1);
            for follow in ["XYZ", "แก้เป็น3ตัว"] {
                assert_eq!(engine.turn(&mut session, follow).revision_after, 1);
            }
            assert_eq!(engine.turn(&mut session, "ผมมีแมวกี่ตัว").plan, Plan::Recall(5));
            assert_eq!(
                engine.turn(&mut Session::default(), "ผมมีแมวกี่ตัว").plan,
                Plan::Unknown
            );
        }
    }
    #[test]
    fn quoted_controls() {
        for prefix in ["ผมมีแมว2ตัว ", "ผมอ่าน "] {
            for c in [
                '\u{61c}', '\u{200e}', '\u{200f}', '\u{2060}', '\u{feff}', '\u{200c}', '\u{200d}',
                '\u{ad}',
            ] {
                let raw = format!("{prefix}Z{c}Z");
                let t = Engine::default()
                    .with_production_semantics()
                    .turn(&mut Session::default(), &raw);
                assert_eq!(t.input, raw);
                assert!(
                    t.response.contains('Z') && !t.response.contains(c),
                    "{:?}",
                    t.response
                );
                assert!(
                    t.partials[0]
                        .unexplained
                        .iter()
                        .any(|g| g.span == (prefix.len()..raw.len()))
                );
                assert_eq!(
                    matches!(t.plan, Plan::AskMissing(Request::Evidence(_))),
                    prefix == "ผมอ่าน ",
                    "{:?}",
                    t.plan
                );
            }
        }
    }
}

#[cfg(test)]
mod coverage_r1 {
    use super::*;

    fn engine(other: &str, reverse: bool) -> Engine {
        let mut rows = [
            "VX noun fish animal".to_string(),
            format!("VX object {other} readable"),
        ];
        if reverse {
            rows.reverse();
        }
        Engine::with_resources(&rows.join("\n"))
            .unwrap()
            .with_production_semantics()
    }

    #[test]
    fn shared_missing() {
        for reverse in [false, true] {
            for tail in ["3 ZZ", "กี่ ZZ ครับ", "3 ไม่ ตัว ZZ", "3 ตัว ZZ"]
            {
                let raw = format!("ผมมีVX{tail}");
                let mut t = engine("fish", reverse).turn(&mut Session::default(), &raw);
                println!(
                    "{raw} {:?} {:?} {:?} {:?}",
                    t.status, t.partials, t.plan, t.work
                );
                assert_eq!(t.input, raw);
                assert_eq!(t.partials.len(), 2);
                let [rich, weak] = &t.partials[..] else {
                    unreachable!()
                };
                let item = rich.anchors.iter().find(|a| a.role == Role::Item).unwrap();
                assert_eq!(t.evidence[item.edge].span, 12..14);
                assert!(weak.unexplained.iter().any(|g|g.span==(12..14)&&matches!(g.kind,GapKind::Unbound(i) if t.evidence[i].concept=="fish" && i!=item.edge)));
                for p in [rich, weak] {
                    assert_eq!(p.missing.contains(&Role::Classifier), tail != "3 ตัว ZZ");
                    assert!(
                        p.unexplained
                            .iter()
                            .any(|g| g.kind == GapKind::Unknown && &raw[g.span.clone()] == "ZZ")
                    );
                    assert!(
                        p.anchors.iter().any(
                            |a| a.role == Role::Quantity && t.evidence[a.edge].span.start == 14
                        )
                    );
                    assert!(p.blocked.contains(&Blocked::FactWrite));
                }
                assert!(weak.missing.contains(&Role::Item) && !rich.missing.contains(&Role::Item));
                assert!(
                    t.chosen.is_none()
                        && t.focus_after.is_none()
                        && t.pending.is_none()
                        && t.proof_source.is_none()
                        && t.revision_after == 0
                );
                assert_eq!(t.status, Status::Partial);
                assert!(!t.same_fragment(rich, weak));
                assert!(t.covers_count(rich, weak) && !t.covers_count(weak, rich));
                t.partials.reverse();
                assert_eq!(t.competing_fragments(), Ok(false));
            }
        }
    }

    #[test]
    fn alternatives_and_limits() {
        for reverse in [false, true] {
            for (other, tail) in [
                ("image", "3 ZZ"),
                ("fish", "3 เล่ม ZZ"),
                ("fish", " ZZ 3 ตัว"),
            ] {
                let raw = format!("ผมมีVX{tail}");
                let mut t = engine(other, reverse).turn(&mut Session::default(), &raw);
                println!("{raw} {other} {:?} {:?} {:?}", t.status, t.plan, t.partials);
                assert_eq!(t.status, Status::Ambiguous);
                assert!(t.chosen.is_none() && t.revision_after == 0);
                t.partials.reverse();
                assert_eq!(t.competing_fragments(), Ok(true));
            }
            for limit in [0, 1] {
                let t = engine("fish", reverse)
                    .with_work_limits(2048, 256, limit)
                    .turn(&mut Session::default(), "ผมมีVX3 ZZ");
                assert_eq!(
                    t.status,
                    if limit == 0 {
                        Status::Incomplete
                    } else {
                        Status::Partial
                    }
                );
                assert!(t.chosen.is_none() && t.revision_after == 0);
            }
        }
    }

    #[test]
    fn scope_and_quantity() {
        for rows in [
            "VX noun fish animal\nVX object fish readable\nTX time past -\nTX time future -",
            "TX time future -\nTX time past -\nVX object fish readable\nVX noun fish animal",
        ] {
            let mut t = Engine::with_resources(rows)
                .unwrap()
                .with_production_semantics()
                .turn(&mut Session::default(), "ผม TX มีVX3 ZZ");
            println!("{:?} {:?}", t.status, t.partials);
            assert_eq!(t.status, Status::Ambiguous);
            assert_eq!(t.partials.len(), 4);
            for _ in 0..4 {
                t.partials.rotate_left(1);
                assert_eq!(t.competing_fragments(), Ok(true));
            }
        }
        // เปลี่ยนหลักฐานหนึ่งช่องในสำเนาเพื่อทวนตัวเปรียบเทียบโดยตรง
        let mut t = engine("fish", false).turn(&mut Session::default(), "ผมมีVX3 ZZ");
        let rich = &t.partials[0];
        let weak = &t.partials[1];
        assert!(t.covers_count(rich, weak));
        let mut changed = weak.clone();
        let quantity = changed
            .anchors
            .iter_mut()
            .find(|a| a.role == Role::Quantity)
            .unwrap();
        let mut edge = t.evidence[quantity.edge].clone();
        edge.concept = "4".into();
        quantity.edge = t.evidence.len();
        t.evidence.push(edge);
        assert!(!t.covers_count(rich, &changed));
        let mut changed = weak.clone();
        changed.unexplained[0].span.end += 1;
        assert!(!t.covers_count(rich, &changed));
        let mut changed = weak.clone();
        changed.blocked.pop();
        assert!(!t.covers_count(rich, &changed));
        let mut changed = weak.clone();
        changed.missing.retain(|r| *r != Role::Classifier);
        assert!(!t.covers_count(rich, &changed));
    }
}

#[cfg(test)]
pub(super) mod cu1a {
    use super::*;
    use std::cell::RefCell;
    thread_local! {static OBSERVED:RefCell<Option<String>>=const {RefCell::new(None)};}

    pub(crate) fn capture(value: &Sufficiency<'_>) {
        if OBSERVED.with_borrow(|slot| slot.is_some()) {
            OBSERVED.set(Some(format!("{value:?}")));
        }
    }

    fn run(e: &Engine, raw: &str) -> (Turn, String) {
        OBSERVED.set(Some(String::new()));
        let t = e.turn(&mut Session::default(), raw);
        let observed = OBSERVED.take().expect("ไม่มีผลประเมินที่ส่งเข้า prepare");
        println!("{raw} {observed} {:?} {:?}", t.plan, t.work);
        assert_eq!(t.input, raw);
        assert_eq!(observed, format!("{:?}", assess(&t, &Session::default())));
        (t, observed)
    }

    #[test]
    fn content_without_actor() {
        let e = Engine::default().with_production_semantics();
        for raw in ["ฟังเพลง", "ฟังเพลงไหม", "มีปลากี่ตัว", "ชอบชาไหม"]
        {
            let (t, observed) = run(&e, raw);
            assert!(observed.contains("Actor"));
            let paths = t.fragments_for_response();
            let path = &paths[0];
            assert_eq!(
                path.question.map(|i| t.evidence[i].class),
                if raw.contains("กี่") {
                    Some(Class::Query)
                } else if raw.ends_with("ไหม") {
                    Some(Class::Question)
                } else {
                    None
                }
            );
            match path.content {
                SubjectMatter::Relation { head, argument } => {
                    assert_eq!(t.evidence[head].span, 0..9);
                    assert_eq!(t.evidence[argument].span.start, 9);
                    assert_eq!(
                        &raw[t.evidence[argument].span.clone()],
                        if raw.starts_with("ชอบ") {
                            "ชา"
                        } else {
                            "เพลง"
                        }
                    );
                }
                SubjectMatter::Count {
                    item: Some(i),
                    amount: Some(q),
                    unit: Some(u),
                    item_amount: true,
                } => {
                    assert_eq!(t.evidence[i].span, 6..15);
                    assert_eq!(t.evidence[q].span, 15..24);
                    assert_eq!(t.evidence[u].span, 24..33);
                }
                _ => panic!("{path:?}"),
            }
            assert_eq!(path.ask_role, Some(Role::Actor));
            assert_eq!(path.request(&t), t.plan);
            assert_eq!(t.partials[0].missing, [Role::Actor]);
            assert!(
                t.chosen.is_none()
                    && t.pending.is_none()
                    && t.proof_source.is_none()
                    && t.focus_after.is_none()
                    && t.revision_after == 0
            );
        }
    }
    #[test]
    fn resolved_actions() {
        let e = Engine::default().with_production_semantics();
        for raw in [
            "ผมฟังเพลง",
            "ผมมีปลากี่ตัว",
            "ถ้าผมฟังเพลง",
            "ผมชอบชาไหม",
            "ปลาเป็นสัตว์ไหม",
        ] {
            let (t, _) = run(&e, raw);
            let Sufficiency::Selected(c, action) = assess(&t, &Session::default()) else {
                panic!("{raw}")
            };
            assert!(
                c.edges
                    .iter()
                    .all(|&i| t.input.get(t.evidence[i].span.clone()).is_some())
            );
            match action {
                FullUse::ResponseOnly(reply) => {
                    if c.act == Act::Hypothesis {
                        assert!(c.scope.contains(&Operator::Conditional));
                        assert_eq!(reply, Plan::Conditional);
                    } else {
                        assert!(t.reasoning.is_some() && matches!(reply, Plan::Reasoned(_)));
                    }
                    assert_eq!(t.plan, reply);
                    assert_eq!(t.revision_after, 0);
                }
                FullUse::CurrentCount { known, target } => {
                    assert_eq!(known, None);
                    assert_eq!(target.quantity, Quantity::Requested);
                    assert_eq!(c.act, Act::AskCount);
                    assert_eq!(t.plan, Plan::Unknown);
                }
                FullUse::Semantic { reply, proposed } => {
                    assert_eq!(reply, t.plan);
                    assert_eq!(t.revision_after, u64::from(c.act == Act::Assert));
                    assert_eq!(proposed.candidate(), Some(c));
                    if c.act == Act::AskWhether {
                        assert_eq!(reply, Plan::Unknown);
                    }
                }
                _ => panic!("{raw}"),
            }
        }
    }

    #[test]
    fn local_scope() {
        let e = Engine::default().with_production_semantics();
        for (raw, class) in [
            ("ผมไม่ฟังเพลง QZ", Class::Negation),
            ("ถ้าผมฟังเพลง QZ", Class::Condition),
            ("เมื่อวานผมฟังเพลง QZ", Class::Time),
            ("ผมฟังเพลงไหม QZ", Class::Question),
        ] {
            let (t, _) = run(&e, raw);
            let paths = t.fragments_for_response();
            let p = &paths[0];
            let SubjectMatter::Relation { head, argument } = p.content else {
                panic!("{raw}")
            };
            assert_eq!(&raw[t.evidence[head].span.clone()], "ฟัง");
            assert_eq!(&raw[t.evidence[argument].span.clone()], "เพลง");
            assert!(
                p.source
                    .anchors
                    .iter()
                    .any(|a| t.evidence[a.edge].class == class)
            );
            assert!(
                p.source.blocked.contains(&Blocked::Intent)
                    && t.chosen.is_none()
                    && t.revision_after == 0
            );
            assert!(
                unresolved(&t, &p.source.anchors, &p.source.unexplained)
                    .any(|(s, r)| r == Residual::Unknown && &raw[s.clone()] == "QZ")
            );
        }
        for separator in [" QZ ", "\n", "\r\n", ";"] {
            let (t, _) = run(&e, &format!("ผมฟัง{separator}เพลง QZ"));
            assert!(
                t.fragments_for_response()
                    .iter()
                    .all(|p| p.content == SubjectMatter::Open)
            );
            assert!(t.chosen.is_none() && t.revision_after == 0);
        }
        let (t, _) = run(&e, "ผมวิ่ง QZ");
        assert!(matches!(
            t.fragments_for_response()[0].content,
            SubjectMatter::Activity(_)
        ));
        assert!(!t.partials[0].missing.contains(&Role::Object));
        let (t, _) = run(&e, "ผมฟัง");
        assert_eq!(t.partials[0].missing, [Role::Object]);
        assert!(matches!(t.plan, Plan::Prompt(_)));
    }

    #[test]
    fn transferred_competition() {
        for pair in [
            "MN object music audio\nMN object meal food",
            "MN object meal food\nMN object music audio",
        ] {
            let e = Engine::with_resources(&format!("LK transitive listen audio\n{pair}"))
                .unwrap()
                .with_production_semantics();
            let (t, _) = run(&e, "ผมLK MN QZ");
            let paths = t.fragments_for_response();
            assert_eq!(t.status, Status::Ambiguous);
            assert_eq!(paths.len(), 2);
            let mut supported = 0;
            let mut conflict = 0;
            for path in paths {
                let p = path.source;
                if let SubjectMatter::Relation { head, argument } = path.content {
                    assert_eq!(t.evidence[head].span, 6..8);
                    assert_eq!(t.evidence[argument].span, 9..11);
                    assert_eq!(t.evidence[argument].concept, "music");
                    supported += 1;
                }
                for (span, reason) in unresolved(&t, &p.anchors, &p.unexplained) {
                    if let Residual::Incompatible { predicate, object } = reason {
                        assert_eq!(span, &(9..11));
                        assert_eq!(t.evidence[predicate].concept, "listen");
                        assert_eq!(t.evidence[object].concept, "meal");
                        assert_eq!(path.content, SubjectMatter::Open);
                        conflict += 1;
                    }
                }
            }
            assert_eq!((supported, conflict), (1, 1));
            assert!(t.chosen.is_none() && t.pending.is_none() && t.revision_after == 0);
        }
    }

    #[test]
    fn amount_and_authority() {
        let e = Engine::default().with_production_semantics();
        for raw in ["ผมมีปลา3", "ผมมีปลา3 เล่ม QZ", "ผมมีปลา QZ 3ตัว"]
        {
            let (t, _) = run(&e, raw);
            let paths = t.fragments_for_response();
            let p = &paths[0];
            let SubjectMatter::Count {
                item_amount,
                item: Some(i),
                amount: Some(q),
                unit: None,
            } = p.content
            else {
                panic!("{p:?}")
            };
            assert_eq!(t.evidence[i].span, 12..21);
            assert_eq!(t.evidence[q].concept, "3");
            assert_eq!(item_amount, !raw.contains(" QZ 3"));
            let reasons = unresolved(&t, &p.source.anchors, &p.source.unexplained)
                .map(|(_, r)| r)
                .collect::<Vec<_>>();
            println!("{reasons:?}");
            match &t.plan {
                Plan::NeedClassifier => {
                    assert!(p.source.missing.contains(&Role::Classifier) && reasons.is_empty())
                }
                Plan::AskMissing(Request::Evidence(Explanation::Incompatible { .. })) => assert!(
                    matches!(reasons.as_slice(),[Residual::Incompatible{predicate,..},Residual::Unknown] if *predicate==i)
                ),
                Plan::AskMissing(Request::Explain(_)) => assert!(
                    matches!(reasons.as_slice(),[Residual::Unknown,Residual::QuantityUnit{quantity,..}] if *quantity==q)
                ),
                _ => panic!("{:?}", t.plan),
            }
            assert!(t.chosen.is_none() && t.revision_after == 0 && t.focus_after.is_none());
        }
        let mut s = Session::default();
        e.turn(&mut s, "ผมมีปลา5ตัว");
        let t = e.analyze(&s, "ผมมีปลากี่ตัว");
        assert!(matches!(
            assess(&t, &s),
            Sufficiency::Selected(_, FullUse::CurrentCount { known: Some(5), .. })
        ));
        assert_eq!(prepare(&t, &s).0, Plan::Recall(5));
        assert!(e.turn_with_output(&mut s, "มีปลากี่ตัว", |_| Err(())).is_err());
        assert_eq!(s.revision(), 1);
        assert!(s.pending().is_none());
        assert_eq!(e.turn(&mut s, "แก้เป็น2ตัว").revision_after, 1);
    }

    #[test]
    fn cutoffs_and_controls() {
        let e = Engine::default().with_production_semantics();
        let raw = "ผมมีหนังสือ3 QZ";
        let (t, _) = run(&e, raw);
        let Work {
            partial: p,
            expansion: x,
            grouping: g,
        } = t.work;
        for (a, b, c) in [(p - 1, x, g), (p, x - 1, g), (p, x, g - 1)] {
            let (t, _) = run(&e.clone().with_work_limits(a, b, c), raw);
            assert!(
                matches!(assess(&t,&Session::default()),Sufficiency::Unselected{status:Status::Incomplete,paths} if paths.is_empty())
            );
            assert_eq!(t.plan, Plan::Retry);
            assert!(t.chosen.is_none() && t.revision_after == 0);
        }
        let (exact, _) = run(&e.clone().with_work_limits(p, x, g), raw);
        assert_eq!(exact.plan, t.plan);
        for raw in ["สวัสดี ผมฟังเพลง", "ปลากี่ตัว", "แก้เป็น2ตัว"]
        {
            let (t, _) = run(&e, raw);
            assert!(t.chosen.is_none() && t.revision_after == 0 && t.proof_source.is_none());
        }
    }
    #[test]
    fn same_content_different_actions() {
        for rows in [
            "LK transitive listen audio\nMN object music audio",
            "MN object music audio\nLK transitive listen audio",
        ] {
            let e = Engine::with_resources(rows)
                .unwrap()
                .with_production_semantics();
            for predicate in ["LK", "ชอบ"] {
                let (full, _) = run(&e, &format!("ผม{predicate} MN"));
                assert_eq!(full.revision_after, 1);
                let c = full.chosen.as_ref().unwrap();
                let full_object = c.anchors.iter().find(|a| a.role == Role::Object).unwrap();
                let (t, _) = run(&e, &format!("ผม{predicate} MN QZ"));
                let paths = t.fragments_for_response();
                let SubjectMatter::Relation { head, argument } = paths[0].content else {
                    panic!("{t:?}")
                };
                assert_eq!(&t.input[t.evidence[head].span.clone()], predicate);
                assert_eq!(full.evidence[full_object.edge], t.evidence[argument]);
                assert!(matches!(
                    t.plan,
                    Plan::AskMissing(Request::Evidence(Explanation::Tail { .. }))
                ));
                assert!(t.chosen.is_none() && t.reasoning.is_none() && t.revision_after == 0);
                let (broken, _) = run(&e, &format!("ผม{predicate} QZ MN"));
                let parts = broken.fragments_for_response();
                assert_eq!(parts[0].content, SubjectMatter::Open);
                let p = parts[0].source;
                assert!(unresolved(&broken, &p.anchors, &p.unexplained).any(
                    |(_, r)| matches!(r,Residual::Unbound(i) if broken.evidence[i].concept=="music")
                ));
                assert!(!matches!(
                    broken.plan,
                    Plan::AskMissing(Request::Evidence(Explanation::Tail { .. }))
                ));
            }
        }
    }
}

// แผนสื่อสารย่อยของ Supply(Actor) ไม่มีสิทธิ์รับคำตอบสั้น
#[derive(Debug, PartialEq)]
pub(super) struct ActorPrompt {
    span: Range<usize>,
    owner: bool,
    additional: Option<Role>,
    question_cue: bool,
    compatible: bool,
    quoted: Vec<Range<usize>>,
}

impl ActorPrompt {
    pub(super) fn render(&self, t: &Turn) -> String {
        let mut words = String::new();
        let mut start = self.span.start;
        for q in &self.quoted {
            words.push_str(&display_raw(&t.input[start..q.start]));
            words.push('«');
            words.push_str(&display_raw(
                &t.input[q.start + '«'.len_utf8()..q.end - '»'.len_utf8()],
            ));
            words.push('»');
            start = q.end;
        }
        words.push_str(&display_raw(&t.input[start..self.span.end]));
        if self.quoted.is_empty() {
            words = format!("«{words}»");
        }
        if !self.compatible {
            return format!(
                "{words} ผมยังตีความโครงสร้างนี้ไม่ได้ครับ ช่วยเรียบเรียงใหม่โดยแยกเงื่อนไข คำปฏิเสธ หรือคำถามให้ชัดเจนครับ"
            );
        }
        let cue = if self.question_cue {
            "ดูเหมือนเป็นคำถาม "
        } else {
            ""
        };
        let target = match self.additional {
            Some(Role::Classifier) => "เจ้าของคือใคร และใช้หน่วยนับอะไร",
            Some(Role::Destination) => "หมายถึงใคร และจุดหมายคือที่ไหน",
            Some(Role::Object) => "หมายถึงใคร และอยากเติมอะไรหลังคำกริยา",
            _ if self.owner => "เจ้าของคือใคร",
            _ => "หมายถึงใคร",
        };
        let instruction = if self.additional.is_some() {
            "ช่วยเติมทั้งสองส่วนแล้วส่งเป็นประโยคเต็มอีกครั้งครับ"
        } else {
            "ช่วยเติมชื่อหรือคำแทนตัวแล้วส่งเป็นประโยคเต็มอีกครั้งครับ"
        };
        format!("{words} {cue}{target}ครับ {instruction}")
    }
}

impl Turn {
    pub(super) fn actor_prompt(&self) -> Option<ActorPrompt> {
        if self.status != Status::Partial
            || self.pending.is_some()
            || !self.candidates.is_empty()
            || !self.issues.is_empty()
            || self.plan != Plan::AskMissing(Request::Supply(Role::Actor))
        {
            return None;
        }
        self.shared_actor_prompt(&self.fragments_for_response())
            .filter(|p| self.sc1_scope || !p.compatible || p.additional.is_some())
    }

    pub(super) fn shared_actor_prompt(&self, paths: &[FragmentUse<'_>]) -> Option<ActorPrompt> {
        let first = paths.first()?;
        let prompt = first.actor_prompt(self)?;
        // Partial ผ่านการตรวจคู่แข่งแล้ว ทวนความต้องการสื่อสารรายทางโดยไม่ค้นคู่ใหม่
        paths[1..]
            .iter()
            .all(|other| other.actor_prompt(self).as_ref() == Some(&prompt))
            .then_some(prompt)
    }
}

// เก็บขอบและความหมายคำลงท้ายเฉพาะระหว่างการวางแผนตอบ
struct Completion {
    edges: Vec<usize>,
    span: Range<usize>,
    end: usize,
    missing_actor: bool,
    ending: Ending,
}
impl Completion {
    fn accepts(&self, t: &Turn, additional: Option<Role>) -> bool {
        interpret::accepts_completion(
            t,
            &self.edges[..self.end],
            self.ending,
            self.missing_actor,
            additional,
        )
    }
}
impl FragmentUse<'_> {
    fn completion(&self, t: &Turn) -> Option<Completion> {
        let p = self.source;
        if !p.unexplained.is_empty() {
            return None;
        }
        let edges: Vec<_> = p.anchors.iter().map(|a| a.edge).collect();
        let span = t.evidence[*edges.first()?].span.start..t.evidence[*edges.last()?].span.end;
        if !t.continuous_prefix(&edges) || !t.input[span.end..].trim().is_empty() {
            return None;
        }
        let (end, ending) = t.fragment_ending(p);
        if p.anchors[..end].iter().any(|a| a.role == Role::Ending) {
            return None;
        }
        Some(Completion {
            missing_actor: p.missing.contains(&Role::Actor),
            edges,
            span,
            end,
            ending: ending.map_or(Ending::default(), |(_, e)| e),
        })
    }
}

impl FragmentUse<'_> {
    fn actor_prompt(&self, t: &Turn) -> Option<ActorPrompt> {
        let p = self.source;
        let additional = match p.missing.as_slice() {
            // กิจกรรมเป็นส่วนเติมเต็มได้เองโดยไม่ต้องระบุสถานที่
            [Role::Actor, Role::Destination]
                if matches!(
                    self.content,
                    SubjectMatter::Motion {
                        activity: Some(_),
                        destination: None,
                        ..
                    }
                ) =>
            {
                None
            }
            [Role::Actor] => None,
            [
                Role::Actor,
                role @ (Role::Classifier | Role::Object | Role::Destination),
            ] => Some(*role),
            _ => return None,
        };
        if !matches!(p.request, Request::Supply(_))
            || !p.unexplained.is_empty()
            || p.anchors.iter().any(|a| a.role == Role::Actor)
        {
            return None;
        }
        let parts = self.completion(t)?;
        let query = match self.content {
            SubjectMatter::Open
                if additional == Some(Role::Destination)
                    && p.domain == Domain::Event
                    && p.anchors.iter().any(|a| {
                        a.role == Role::Predicate && t.evidence[a.edge].class == Class::Motion
                    }) =>
            {
                false
            }
            SubjectMatter::Motion { .. } if additional.is_none() => false,
            SubjectMatter::Open
                if additional == Some(Role::Object)
                    && p.domain == Domain::Event
                    && p.anchors.iter().any(|a| {
                        a.role == Role::Predicate && t.evidence[a.edge].class == Class::Transitive
                    }) =>
            {
                false
            }
            SubjectMatter::Count {
                item: Some(_),
                amount: Some(q),
                unit: None,
                item_amount: true,
            } if additional == Some(Role::Classifier) && self.amount(t) == Some(q) => {
                t.evidence[q].class == Class::Query
            }
            _ if additional.is_some() => return None,
            SubjectMatter::Activity(_) | SubjectMatter::Relation { .. } => false,
            SubjectMatter::Count {
                item: Some(i),
                amount: Some(q),
                unit: Some(u),
                item_amount: true,
            } if count_link(t, Some(i), q, u) == CountLink::Supported => {
                t.evidence[q].class == Class::Query
            }
            SubjectMatter::Count {
                item: Some(_),
                amount: None,
                unit: None,
                ..
            } => false,
            _ => return None,
        };
        Some(ActorPrompt {
            compatible: parts.accepts(t, additional),
            span: parts.span,
            quoted: parts
                .edges
                .iter()
                .map(|&i| &t.evidence[i])
                .filter(|w| {
                    w.class == Class::Quoted
                        && w.surface.starts_with('«')
                        && w.surface.ends_with('»')
                })
                .map(|w| w.span.clone())
                .collect(),
            owner: p.domain == Domain::Possession,
            additional,
            question_cue: query || parts.ending.explicit_question(),
        })
    }
}

#[cfg(test)]
mod cu1b {
    use super::*;
    #[test]
    fn grounded_restatement() {
        let e = Engine::default().with_production_semantics();
        for (raw, question, owner) in [
            ("ฟังเพลง", false, false),
            ("ชอบวิ่ง", false, false),
            ("ฟังเพลงไหม", true, false),
            ("ฟังเพลงคะ", true, false),
            ("ฟังเพลงนะคะ", false, false),
            ("ไม่ฟังเพลง", false, false),
            ("เมื่อวานฟังเพลง", false, false),
            ("ถ้าฟังเพลง", false, false),
            ("ชอบชาไหม", true, false),
            ("มีปลากี่ตัว", true, true),
            ("มีปลา2ตัว", false, true),
        ] {
            let t = e.turn(&mut Session::default(), raw);
            assert_eq!(t.plan, Plan::AskMissing(Request::Supply(Role::Actor)));
            assert!(
                t.response.contains(raw)
                    && t.response.contains("ใคร")
                    && !t.response.contains("และกิจกรรม"),
                "{}",
                t.response
            );
            assert_eq!(t.response.contains("คำถาม"), question, "{raw}");
            assert_eq!(t.response.contains("เจ้าของ"), owner);
            assert!(
                t.pending.is_none()
                    && t.chosen.is_none()
                    && t.focus_after.is_none()
                    && t.proof_source.is_none()
                    && t.revision_after == 0
            );
        }
    }

    #[test]
    fn follow_up() {
        let e = Engine::default().with_production_semantics();
        for (reply, plan) in [
            ("ผม", Plan::Decline),
            ("ผมฟังเพลงไหม", Plan::Unknown),
            ("ผมไม่ฟังเพลง", Plan::Describe),
            ("ผมมีปลา0ตัว", Plan::Recorded(0)),
        ] {
            let mut s = Session::default();
            let a = e.turn(&mut s, "ฟังเพลงไหม");
            assert!(a.actor_prompt().is_some() && s.pending().is_none());
            let b = e.turn(&mut s, reply);
            assert_eq!(b.plan, plan);
            assert_eq!(b.plan, e.turn(&mut Session::default(), reply).plan);
            s.reset();
            assert_eq!(e.turn(&mut s, "ผมมีปลากี่ตัว").plan, Plan::Unknown);
        }
        let mut s = Session::default();
        assert!(e.turn(&mut s, "มีปลากี่ตัว").actor_prompt().unwrap().owner);
        assert_eq!(e.turn(&mut s, "ผมมีปลากี่ตัว").plan, Plan::Unknown);
        let t = e.turn(&mut s, "ผมฟัง");
        assert!(matches!(t.plan, Plan::Prompt(Clarification::Object)) && t.pending.is_some());
        assert_eq!(e.turn(&mut s, "เพลง").revision_after, 1);
    }
    #[test]
    fn transfer() {
        for pair in [
            "LK transitive listen audio\nMN object music audio",
            "MN object music audio\nLK transitive listen audio",
        ] {
            let e = Engine::with_resources(&format!(
                "{pair}\nPX operator prefer -\nTY object tea drink"
            ))
            .unwrap()
            .with_production_semantics();
            for raw in ["LK MNไหม", "PX TYคะ"] {
                let t = e.turn(&mut Session::default(), raw);
                let a = t
                    .actor_prompt()
                    .unwrap_or_else(|| panic!("{raw} {:?} {}", t.partials, t.response));
                assert_eq!(a.span, 0..raw.len());
                assert!(a.question_cue && !a.owner && t.response.contains(raw));
            }
        }
    }
    #[test]
    fn abstention() {
        let e = Engine::default().with_production_semantics();
        for raw in [
            "QZ ฟังเพลง",
            "ฟัง QZ เพลง",
            "ฟังเพลง QZ",
            "ฟังไหมเพลง",
            "มีปลา2เล่ม",
            "มีปลา QZ 2ตัว",
            "มีปลา QZ",
            "ผมไม่ฟังเพลงไหม",
            "ถ้าผมฟังเพลง",
            "ผมฟังเพลงไหม QZ",
        ] {
            let t = e.turn(&mut Session::default(), raw);
            assert!(
                t.actor_prompt().is_none() && !t.response.contains("ดูเหมือนเป็นคำถาม"),
                "{raw}"
            );
        }
        let mut s = Session::default();
        let raw = "ฟังเพลงคะ";
        let t = e.turn(&mut s, raw);
        let b = e
            .clone()
            .with_work_limits(t.work.partial - 1, t.work.expansion, t.work.grouping)
            .turn(&mut s, raw);
        assert_eq!(b.plan, Plan::Retry);
        assert!(b.actor_prompt().is_none());
        assert!(
            e.turn_with_output(&mut s, raw, |line| Err(line.to_owned()))
                .unwrap_err()
                .contains(raw)
        );
        assert!(s.pending().is_none() && s.revision() == 0 && s.discourse.proof.is_none());
    }

    #[test]
    fn necessary_slots() {
        let e = Engine::default().with_production_semantics();
        for (raw, needed, full) in [
            ("ชอบฟัง", "อะไร", "ผมชอบฟังเพลง"),
            ("มีปลากี่", "หน่วย", "ผมมีปลากี่ตัว"),
        ] {
            let t = e.turn(&mut Session::default(), raw);
            assert!(
                t.response.contains(raw)
                    && t.response.contains(needed)
                    && t.response.contains("ใคร"),
                "{}",
                t.response
            );
            assert!(t.pending.is_none());
            assert_eq!(
                e.turn(&mut Session::default(), full).status,
                Status::Understood
            );
        }
    }
}

#[cfg(test)]
mod fi05 {
    use super::*;

    fn engine(other: &str, reverse: bool) -> Engine {
        let mut rows = [
            "VX noun fish animal".to_owned(),
            format!("VX object {other} readable"),
            "NN owner malee -".into(),
        ];
        if reverse {
            rows.reverse();
        }
        Engine::with_resources(&rows.join("\n"))
            .unwrap()
            .with_production_semantics()
    }
    fn blocked(t: &Turn) {
        assert!(
            t.chosen.is_none()
                && t.revision_before == t.revision_after
                && t.focus_after.is_none()
                && t.pending.is_none()
                && t.topic_after.is_none()
                && t.proof_source.is_none()
                && t.reasoning.is_none(),
            "{:?}",
            t.plan
        );
    }
    #[test]
    fn competing_concepts() {
        for reverse in [false, true] {
            let e = engine("image", reverse);
            for raw in ["ผมมีVX3", "ผมมีVX3นะครับ"] {
                let mut t = e.turn(&mut Session::default(), raw);
                blocked(&t);
                assert_eq!(t.status, Status::Ambiguous, "{raw} {:?}", t.partials);
                assert_eq!(t.plan, Plan::Clarify);
                assert!(!t.response.contains("ลักษณนาม"));
                for id in ["fish", "image"] {
                    assert!(t.partials.iter().any(|p| {
                        p.anchors
                            .iter()
                            .map(|a| a.edge)
                            .chain(p.unexplained.iter().filter_map(|g| match g.kind {
                                GapKind::Unbound(i) => Some(i),
                                _ => None,
                            }))
                            .any(|i| {
                                t.evidence[i].concept == id
                                    && &raw[t.evidence[i].span.clone()] == "VX"
                            })
                    }));
                }
                t.partials.reverse();
                assert_eq!(t.competing_fragments(), Ok(true));
            }
        }
    }
    #[test]
    fn covered_item() {
        for reverse in [false, true] {
            let e = engine("fish", reverse);
            let mut t = e.turn(&mut Session::default(), "ผมมีVX3");
            blocked(&t);
            assert_eq!(t.partials.len(), 2);
            assert!(t.covers_count(&t.partials[0], &t.partials[1]));
            assert_eq!(t.plan, Plan::NeedClassifier);
            t.partials.reverse();
            assert_eq!(t.competing_fragments(), Ok(false));
            let one = e
                .clone()
                .with_work_limits(1, 1, 0)
                .turn(&mut Session::default(), "ผมมีปลา3");
            assert_eq!(one.plan, Plan::NeedClassifier);
            blocked(&one);
            let mut s = Session::default();
            assert_eq!(e.turn(&mut s, "ผมมีปลา3").plan, Plan::NeedClassifier);
            blocked(&e.turn(&mut s, "ตัว"));
            assert_eq!(e.turn(&mut s, "ผมมีปลา3ตัว").plan, Plan::Recorded(3));
        }
    }
    #[test]
    fn owner_conflict() {
        for e in [
            Engine::default(),
            Engine::default().with_production_semantics(),
        ] {
            let mut s = Session::default();
            assert_eq!(e.turn(&mut s, "เพื่อนผมชื่อ«มาลี»").plan, Plan::Named);
            for raw in ["มาลีมีแมว2", "มาลีมีแมว2ตัว"] {
                let t = e.turn(&mut s, raw);
                blocked(&t);
                assert_eq!(t.status, Status::Ambiguous, "{raw} {}", t.response);
                assert!(
                    t.issues.contains(&ReferenceIssue::CompetingActors)
                        && t.identity_readings.iter().any(|r| !r.authorized)
                );
                assert!(!t.response.contains("ลักษณนาม"));
            }
            assert_eq!(
                e.turn(&mut Session::default(), "มาลีมีแมว2").plan,
                Plan::NeedClassifier
            );
            s.reset();
            assert_eq!(e.turn(&mut s, "มาลีมีแมว2").plan, Plan::NeedClassifier);
        }
    }
    #[test]
    fn independent_limits() {
        for reverse in [false, true] {
            let e = engine("image", reverse);
            let mut s = Session::default();
            e.turn(&mut s, "เพื่อนผมชื่อ«NN»");
            let raw = "NNมีVX3";
            let t = e.turn(&mut s, raw);
            let Work {
                partial: p,
                expansion: x,
                grouping: g,
            } = t.work;
            assert!(
                p > 0 && x >= 2 && g > 0 && t.memory_steps > 0,
                "{:?} {:?}",
                t.work,
                t.issues
            );
            assert!(t.issues.contains(&ReferenceIssue::CompetingActors));
            for b in [
                e.clone().with_work_limits(p - 1, x, g),
                e.clone().with_work_limits(p, x - 1, g),
                e.clone().with_work_limits(p, x, g - 1),
                e.clone().with_memory_limits(0, 128),
                e.clone().with_budget(0),
            ] {
                let t = b.turn(&mut s, raw);
                blocked(&t);
                assert_eq!(t.status, Status::Incomplete);
                assert_eq!(t.plan, Plan::Retry);
            }
            let exact = e.clone().with_work_limits(p, x, g).turn(&mut s, raw);
            assert_eq!(exact.status, Status::Ambiguous);
            blocked(&exact);
            let before = s.revision();
            assert!(e.turn_with_output(&mut s, raw, |_| Err(())).is_err());
            assert_eq!(before, s.revision());
            assert!(s.pending().is_none());
        }
    }

    #[test]
    fn full_rival_and_boundaries() {
        for rows in [
            "VX noun fish animal\nVX3 noun cat animal",
            "VX3 noun cat animal\nVX noun fish animal",
        ] {
            for e in [
                Engine::with_resources(rows).unwrap(),
                Engine::with_resources(rows)
                    .unwrap()
                    .with_production_semantics(),
            ] {
                let mut s = Session::default();
                let t = e.turn(&mut s, "ผมมีVX3");
                blocked(&t);
                assert_eq!(t.status, Status::Ambiguous);
                assert!(
                    t.candidates
                        .iter()
                        .any(|c| c.decision == Decision::RejectedAmbiguous)
                );
                assert!(t.partials.iter().any(|p| p.missing == [Role::Classifier]));
                assert_eq!(e.turn(&mut s, "ผมมีVX3ตัว").plan, Plan::Recorded(3));
                let t = e.turn(&mut s, "ผมมีVX\r4");
                blocked(&t);
                assert_ne!(t.plan, Plan::NeedClassifier);
                assert_eq!(e.turn(&mut s, "ผมมีปลากี่ตัว").plan, Plan::Recall(3));
            }
        }
    }
    #[test]
    fn lexical_and_memory_limits() {
        let e = engine("fish", false);
        let raw = "NNมีVX3";
        let mut s = Session::default();
        let t = e.turn(&mut s, raw);
        assert_eq!(t.plan, Plan::NeedClassifier);
        assert!(t.memory_steps > 0);
        assert_eq!(t.identity_readings.len(), 1);
        assert!(t.identity_readings[0].authorized);
        for b in [
            e.clone().with_memory_limits(t.memory_steps - 1, 128),
            e.clone()
                .with_lexical_limits(t.scan_steps - 1, t.evidence.len()),
            e.clone()
                .with_lexical_limits(t.scan_steps, t.evidence.len() - 1),
            e.clone().with_budget(t.steps - 1),
        ] {
            let t = b.turn(&mut Session::default(), raw);
            blocked(&t);
            assert_eq!(t.plan, Plan::Retry);
            assert_eq!(t.status, Status::Incomplete);
        }
        let ok = e
            .with_memory_limits(t.memory_steps, 128)
            .with_lexical_limits(t.scan_steps, t.evidence.len())
            .with_budget(t.steps)
            .turn(&mut Session::default(), raw);
        assert_eq!(ok.plan, Plan::NeedClassifier);
        blocked(&ok);
    }
}

#[cfg(test)]
mod f04 {
    use super::*;
    fn engines() -> [Engine; 2] {
        [
            Engine::default(),
            Engine::default().with_production_semantics(),
        ]
    }
    fn blocked(t: &Turn) {
        assert!(
            t.chosen.is_none()
                && t.pending.is_none()
                && t.focus_after.is_none()
                && t.topic_after.is_none()
                && t.proof_source.is_none()
                && t.reasoning.is_none()
                && t.revision_before == t.revision_after
        );
    }
    fn rejected(e: &Engine, raw: &str, full: &str, role: Role) {
        let mut s = Session::default();
        let t = e.turn(&mut s, raw);
        let b = e.turn(&mut s, full);
        assert_eq!(b.status, Status::Unsupported, "{full} {:?}", b.plan);
        blocked(&b);
        blocked(&t);
        assert_eq!(t.status, Status::Partial);
        assert!(t.partials.iter().any(|p| p.missing.contains(&role)));
        assert!(
            t.plan != Plan::NeedClassifier
                && t.plan != Plan::AskMissing(Request::Supply(role))
                && t.response.contains("โครงสร้าง"),
            "{raw} {:?} {}",
            t.plan,
            t.response
        );
    }
    #[test]
    fn incompatible_questions() {
        for e in engines() {
            for (raw, full) in [
                ("ผมมีปลากี่ไหม", "ผมมีปลากี่ตัวไหม"),
                ("ถ้าผมมีปลากี่", "ถ้าผมมีปลากี่ตัว"),
                ("ผมไม่มีปลากี่", "ผมไม่มีปลากี่ตัว"),
                ("ถ้าผมมีปลา2ไหม", "ถ้าผมมีปลา2ตัวไหม"),
                ("ผมมีปลากี่ไหมครับ", "ผมมีปลากี่ตัวไหมครับ"),
            ] {
                rejected(&e, raw, full, Role::Classifier);
            }
        }
    }
    #[test]
    fn viable_questions() {
        for e in engines() {
            for (raw, full, plan) in [
                ("ผมมีปลากี่", "ผมมีปลากี่ตัว", Plan::Unknown),
                ("ผมมีปลากี่?", "ผมมีปลากี่ตัว?", Plan::Unknown),
                ("เมื่อวานผมมีปลากี่", "เมื่อวานผมมีปลากี่ตัว", Plan::Unknown),
                ("ผมมีปลา2ไหม", "ผมมีปลา2ตัวไหม", Plan::Unknown),
                ("ถ้าผมมีปลา2", "ถ้าผมมีปลา2ตัว", Plan::Conditional),
                ("ผมไม่มีปลา2", "ผมไม่มีปลา2ตัว", Plan::Describe),
                ("ผมมีปลา2", "ผมมีปลา2ตัว", Plan::Recorded(2)),
            ] {
                let mut s = Session::default();
                let t = e.turn(&mut s, raw);
                blocked(&t);
                assert_eq!(t.plan, Plan::NeedClassifier, "{raw}");
                assert!(t.response.contains("ลักษณนาม"));
                let b = e.turn(&mut s, full);
                assert_eq!(b.status, Status::Understood, "{full}");
                assert_eq!(b.plan, plan);
                if plan == Plan::Unknown {
                    assert!(b.response.contains("ไม่มีข้อมูล"));
                }
            }
        }
    }
    #[test]
    fn transfer() {
        for rows in [
            "VX noun fish animal\nVX object fish readable",
            "VX object fish readable\nVX noun fish animal",
        ] {
            let e = Engine::with_resources(rows)
                .unwrap()
                .with_production_semantics();
            let mut rival = Session::default();
            let a = e.turn(&mut rival, "ผมมีVXกี่ไหม");
            let b = e.turn(&mut rival, "ผมมีVXกี่ตัวไหม");
            blocked(&a);
            blocked(&b);
            assert_eq!(b.status, Status::Partial);
            assert!(matches!(b.plan, Plan::AskMissing(Request::Explain(_))));
            assert!(a.response.contains("โครงสร้าง") && a.plan != Plan::NeedClassifier);
            let mut s = Session::default();
            let t = e.turn(&mut s, "ผมมีVXกี่นะครับ");
            assert!(t.partials.len() >= 2);
            assert_eq!(t.plan, Plan::NeedClassifier);
            assert_eq!(e.turn(&mut s, "ผมมีVXกี่ตัวนะครับ").plan, Plan::Unknown);
        }
    }
    #[test]
    fn complements() {
        for e in engines() {
            rejected(&e, "ถ้าผมฟังไหม", "ถ้าผมฟังเพลงไหม", Role::Object);
            rejected(&e, "ถ้าผมไปไหม", "ถ้าผมไปสวนไหม", Role::Destination);
            for (raw, full, role) in [
                ("ผมชอบฟัง", "ผมชอบฟังเพลง", Role::Object),
                ("ผมชอบไป", "ผมชอบไปสวน", Role::Destination),
            ] {
                let mut s = Session::default();
                let t = e.turn(&mut s, raw);
                assert_eq!(t.plan, Plan::AskMissing(Request::Supply(role)));
                blocked(&t);
                assert_eq!(e.turn(&mut s, full).status, Status::Understood);
            }
        }
    }
    #[test]
    fn limits_and_identity() {
        for e in engines() {
            let mut s = Session::default();
            e.turn(&mut s, "เพื่อนผมชื่อ«มาลี»");
            let t = e.turn(&mut s, "มาลีมีแมวกี่");
            assert!(
                t.issues.contains(&ReferenceIssue::CompetingActors)
                    && t.plan != Plan::NeedClassifier
            );
            blocked(&t);
            s.reset();
            assert_eq!(e.turn(&mut s, "มาลีมีแมวกี่").plan, Plan::NeedClassifier);
            for raw in ["ผมมีปลา QZ กี่", "ผมมีปลา\rกี่", "ผมมีปลากี่ QZ"]
            {
                let t = e.turn(&mut s, raw);
                assert_ne!(t.plan, Plan::NeedClassifier);
                blocked(&t);
            }
            let raw = "ผมมีปลากี่ไหม";
            let t = e.turn(&mut s, raw);
            let w = t.work;
            let cut = e
                .clone()
                .with_work_limits(w.partial - 1, w.expansion, w.grouping)
                .turn(&mut s, raw);
            assert_eq!(cut.plan, Plan::Retry);
            blocked(&cut);
            let before = s.revision();
            let line = e
                .turn_with_output(&mut s, raw, |line| Err(line.to_owned()))
                .unwrap_err();
            assert!(line.contains("โครงสร้าง") && s.pending().is_none() && before == s.revision());
        }
    }

    #[test]
    fn person_and_scope() {
        for e in engines() {
            let mut s = Session::default();
            let t = e.turn(&mut s, "เขามีปลากี่");
            blocked(&t);
            assert!(
                t.plan != Plan::NeedClassifier
                    && t.response.contains("เจ้าของ")
                    && t.response.contains("ลักษณนาม"),
                "{}",
                t.response
            );
            assert_eq!(e.turn(&mut s, "มาลีมีปลากี่ตัว").plan, Plan::Unknown);
            for (raw, full) in [("ถ้ามีปลากี่", "ถ้าผมมีปลากี่ตัว"), ("ถ้าฟังเพลงไหม", "ถ้าผมฟังเพลงไหม")]
            {
                let t = e.turn(&mut s, raw);
                blocked(&t);
                assert!(
                    t.response.contains("โครงสร้าง") && !t.response.contains("เติมชื่อ"),
                    "{}",
                    t.response
                );
                assert_eq!(e.turn(&mut s, full).status, Status::Unsupported);
            }
            for (raw, full) in [("มีปลากี่", "ผมมีปลากี่ตัว"), ("ฟังเพลงไหม", "ผมฟังเพลงไหม")]
            {
                let t = e.turn(&mut s, raw);
                blocked(&t);
                assert!(t.response.contains("ใคร"));
                assert_eq!(e.turn(&mut s, full).plan, Plan::Unknown);
            }
        }
    }
}

#[cfg(test)]
mod cu1c_p1 {
    use super::*;

    fn partial(e: &Engine, s: &mut Session, raw: &str) -> Turn {
        let t = e.turn(s, raw);
        assert_eq!(t.status, Status::Partial, "{raw}: {}", t.response);
        assert!(t.chosen.is_none() && t.selection.is_none() && t.query.is_none());
        assert!(t.reasoning.is_none() && t.proof_source.is_none() && t.pending.is_none());
        assert!(t.focus_after.is_none() && t.candidates.is_empty());
        assert_eq!(t.revision_before, t.revision_after);
        assert_eq!(t.context_after, t.context_before + 1);
        assert_eq!(t.reason_work.retrieval, 0);
        t
    }

    #[test]
    fn relationship_and_tail() {
        for e in [
            Engine::default(),
            Engine::default().with_production_semantics(),
        ] {
            for q in ["ปลาเป็นสัตว์ไหม", "วาฬเป็นปลามั้ย", "แมวคือไร", "ปลาเป็นสัตว์คะ"]
            {
                let mut s = Session::default();
                let t = partial(&e, &mut s, &format!("{q} QZ"));
                assert!(
                    t.response.contains(q)
                        && t.response.contains("«QZ»")
                        && t.response.contains("เต็ม"),
                    "{}",
                    t.response
                );
                assert!(!t.response.starts_with("ใช่") && !t.response.starts_with("ไม่ใช่"));
                let full = e.turn(&mut s, q);
                assert!(matches!(full.plan, Plan::Reasoned(_)), "{q}");
            }
        }
    }

    #[test]
    fn missing_and_force() {
        let e = Engine::default().with_production_semantics();
        let s = &mut Session::default();
        let t = partial(&e, s, "แมวคือ");
        assert!(
            t.response.contains("«แมว»")
                && t.response.contains("อะไร")
                && t.response.contains("เต็ม"),
            "{}",
            t.response
        );
        assert!(e.turn(s, "อะไร").reasoning.is_none());
        assert_eq!(
            e.turn(s, "แมวคืออะไร").plan,
            Plan::Reasoned(Verdict::Entailed)
        );
        let t = partial(&e, s, "แมวเป็นสัตว์");
        assert!(
            t.response.contains("«แมว»")
                && t.response.contains("«สัตว์»")
                && t.response.contains("ถาม")
                && t.response.contains("เต็ม"),
            "{}",
            t.response
        );
        assert_eq!(
            e.turn(s, "แมวเป็นสัตว์ไหม").plan,
            Plan::Reasoned(Verdict::Entailed)
        );
    }

    #[test]
    fn scope_competition_and_gaps() {
        let e = Engine::default().with_production_semantics();
        for raw in [
            "QZ แมวเป็นสัตว์ไหม",
            "แมวเป็น QZ สัตว์ไหม",
            "แมวเป็นสัตว์ QZ ไหม",
            "แมวเป็นซอร์กไหม",
            "แมวไม่เป็นสัตว์ไหม",
            "ถ้าแมวเป็นสัตว์ไหม",
            "แมวคือไรไหม QZ",
            "แมวเป็นสัตว์ไหม ไม่",
            "แมวเป็นสัตว์ไหม\rQZ",
            "แมวเป็นสัตว์ไหม QZ เพราะ",
        ] {
            let t = e.turn(&mut Session::default(), raw);
            assert!(
                t.chosen.is_none() && t.reasoning.is_none() && t.pending.is_none(),
                "{raw}"
            );
            assert!(
                !t.response.contains("ดูเหมือนคุณถาม") && t.revision_after == 0,
                "{}",
                t.response
            );
        }
        for (e, raw) in [
            (e, "แมวคืออะไร QZ"),
            (
                Engine::with_resources("แมว noun other animal").unwrap(),
                "แมวเป็นสัตว์ไหม QZ",
            ),
        ] {
            let t = e.turn(&mut Session::default(), raw);
            assert_eq!(t.status, Status::Ambiguous);
            assert!(
                t.chosen.is_none() && t.reasoning.is_none() && !t.response.contains("ดูเหมือนคุณถาม")
            );
        }
    }

    #[test]
    fn transfer() {
        for (words, kb) in [
            (
                "นก noun bird animal\nนกยูง noun peacock animal",
                "concept bird living นก\nconcept peacock living นกยูง",
            ),
            (
                "นกยูง noun peacock animal\nนก noun bird animal",
                "concept peacock living นกยูง\nconcept bird living นก",
            ),
        ] {
            let e = Engine::with_knowledge(words, &format!("{kb}\nisa peacock bird"))
                .unwrap()
                .with_production_semantics();
            let s = &mut Session::default();
            let t = partial(&e, s, "นกยูงเป็นนกไหม ZK");
            assert!(
                t.response.contains("นกยูงเป็นนกไหม") && t.response.contains("«ZK»"),
                "{}",
                t.response
            );
            assert_eq!(
                e.turn(s, "นกยูงเป็นนกไหม").plan,
                Plan::Reasoned(Verdict::Entailed)
            );
            assert!(partial(&e, s, "นกยูงคือ").response.contains("«นกยูง»"));
            assert_eq!(
                e.turn(s, "นกยูงคืออะไร").plan,
                Plan::Reasoned(Verdict::Entailed)
            );
        }
    }

    #[test]
    fn verdict_is_not_predicted() {
        for (extra, q, v) in [
            ("", "สัตว์เป็นแมวไหม", Verdict::Unknown),
            ("", "วาฬเป็นปลาไหม", Verdict::Contradicted),
            ("isa whale fish", "วาฬเป็นปลาไหม", Verdict::Conflict),
        ] {
            let e = Engine::with_knowledge("", extra).unwrap();
            let s = &mut Session::default();
            let t = partial(&e, s, &format!("{q} QZ"));
            assert!(t.response.contains("«QZ»") && t.response.contains(q));
            assert_eq!(e.turn(s, q).plan, Plan::Reasoned(v));
        }
    }

    #[test]
    fn actionable_repair() {
        // เฉพาะเมื่อส่วนเกินพิมพ์เกินจริง ผู้ใช้จึงเลือกส่งคำถามเดิมได้
        let e = Engine::default().with_production_semantics();
        let s = &mut Session::default();
        for q in ["ปลาเป็นสัตว์ไหม", "แมวคือไร"] {
            let t = partial(&e, s, &format!("{q} ZT"));
            assert!(
                t.response.contains("ถ้า") && t.response.contains("พิมพ์เกิน"),
                "{}",
                t.response
            );
            let suggested = t
                .response
                .split('«')
                .nth(1)
                .unwrap()
                .split('»')
                .next()
                .unwrap();
            assert_eq!(suggested, q);
            assert_eq!(e.turn(s, suggested).plan, Plan::Reasoned(Verdict::Entailed));
        }
        let raw = "ปลาเป็นสัตว์";
        let t = partial(&e, s, raw);
        assert!(t.response.contains("เติม «ไหม»"));
        assert_eq!(
            e.turn(s, &format!("{raw}ไหม")).plan,
            Plan::Reasoned(Verdict::Entailed)
        );
    }

    #[test]
    fn limits_and_session() {
        let e = Engine::default().with_production_semantics();
        let q = "ปลาเป็นสัตว์ไหม QZ";
        let mut a = Session::default();
        let mut b = Session::default();
        e.turn(&mut a, "ผมมีปลา2ตัว");
        let t = partial(&e, &mut a, q);
        let w = t.work;
        for low in [
            e.clone()
                .with_lexical_limits(t.scan_steps - 1, t.edge_budget),
            e.clone()
                .with_work_limits(w.partial - 1, w.expansion, w.grouping),
        ] {
            let cut = low.turn(&mut b, q);
            assert_eq!(cut.status, Status::Incomplete);
            assert_eq!(cut.plan, Plan::Retry);
            assert!(cut.chosen.is_none() && cut.reasoning.is_none() && cut.revision_after == 0);
        }
        assert!(e.turn_with_output(&mut a, q, |_| Err(())).is_err());
        assert!(a.discourse.proof.is_none() && a.discourse.pending.is_none());
        assert_eq!(e.turn(&mut a, "ผมมีปลากี่ตัว").plan, Plan::Recall(2));
        assert_eq!(e.turn(&mut b, "ผมมีปลากี่ตัว").plan, Plan::Unknown);
    }
}

#[cfg(test)]
mod cu1c_r1 {
    use super::*;

    fn engines() -> [Engine; 2] {
        [
            Engine::default(),
            Engine::default().with_production_semantics(),
        ]
    }
    fn check(t: &Turn) {
        assert_eq!(t.status, Status::Partial, "{}", t.input);
        assert!(t.selection.is_none() && t.chosen.is_none() && t.pending.is_none());
        assert!(t.query.is_none() && t.reasoning.is_none() && t.proof_source.is_none());
        assert_eq!(t.reason_work.retrieval, 0);
        assert_eq!(t.revision_after, t.revision_before);
        assert_eq!(t.context_after, t.context_before + 1);
    }

    #[test]
    fn equivalent_paths() {
        for e in engines() {
            for q in [
                "ปลาเป็นสัตว์ไหมนะครับ",
                "ปลาเป็นสัตว์ไหมนะคะ",
                "ปลาเป็นสัตว์ไหมนะครับ?",
                "แมวคือไรนะครับ",
            ] {
                let s = &mut Session::default();
                let t = e.turn(s, &format!("{q} QZ"));
                check(&t);
                assert!(t.partials.len() > 1);
                assert!(
                    t.response.contains(q) && t.response.contains("«QZ»"),
                    "{}",
                    t.response
                );
                let full = t
                    .response
                    .split('«')
                    .nth(1)
                    .unwrap()
                    .split('»')
                    .next()
                    .unwrap();
                assert_eq!(e.turn(s, full).plan, Plan::Reasoned(Verdict::Entailed));
            }
        }
    }

    #[test]
    fn ending_and_completion() {
        for e in engines() {
            for suffix in ["ครับ", "ค่ะ", "นะ", "นะคะ", "นะครับ", "จ้า", "ค้าบ"]
            {
                for (base, insert) in [("แมวคือ", "อะไร"), ("แมวเป็นสัตว์", "ไหม")]
                {
                    let s = &mut Session::default();
                    let t = e.turn(s, &format!("{base}{suffix}"));
                    check(&t);
                    assert!(
                        t.response.contains("ก่อน")
                            && t.response.contains(insert)
                            && t.response.contains(suffix)
                            && t.response.contains("เต็ม"),
                        "{}",
                        t.response
                    );
                    assert_eq!(
                        e.turn(s, &format!("{base}{insert}{suffix}")).plan,
                        Plan::Reasoned(Verdict::Entailed)
                    );
                }
            }
        }
    }

    #[test]
    fn plan_targets_residual() {
        for e in engines() {
            for q in ["ปลาเป็นสัตว์ไหม", "แมวคือไร"] {
                let s = Session::default();
                let t = e.analyze(&s, &format!("{q} XY"));
                let (plan, _) = prepare(&t, &s);
                assert!(t.response.is_empty());
                assert!(
                    !matches!(plan,Plan::AskMissing(Request::Explain(ref span)) if &t.input[span.clone()]!="XY"),
                    "{plan:?}"
                );
                let published = e.turn(&mut Session::default(), &t.input);
                assert_eq!(plan, published.plan);
                assert!(published.response.contains("«XY»"));
            }
        }
    }

    #[test]
    fn path_evidence_before_validation() {
        for e in engines() {
            for (q, class, kind) in [
                ("ปลาเป็นสัตว์ไหมนะครับ", Class::Noun, ConceptRelation::Taxonomy),
                ("แมวคือไรนะครับ", Class::What, ConceptRelation::Definition),
            ] {
                let s = Session::default();
                let mut t = e.analyze(&s, &format!("{q} XY"));
                let (plan, delta) = prepare(&t, &s);
                let Plan::AskMissing(Request::Knowledge(ref prompt)) = plan else {
                    panic!("{plan:?}")
                };
                let KnowledgeAction::ClarifyTail {
                    argument,
                    relation,
                    question,
                    residual,
                } = &prompt.action
                else {
                    panic!()
                };
                assert_eq!(*relation, kind);
                assert_eq!(t.evidence[*argument].class, class);
                assert_eq!(&t.input[question.clone()], q);
                assert_eq!(&t.input[residual.clone()], "XY");
                assert!(prompt.ending.softened && prompt.ending.polite);
                for p in &t.partials {
                    assert_eq!(p.anchors[0].edge, prompt.subject);
                    assert_eq!(p.anchors[1].edge, prompt.predicate);
                    assert_eq!(p.unexplained[0].kind, GapKind::Unbound(*argument));
                    assert_eq!(&p.unexplained[1].span, residual);
                }
                t.partials.reverse();
                assert_eq!(prepare(&t, &s).0, plan);
                // ไม่อนุญาตให้แผนร่วมข้ามทางที่สูญเสียหลักฐาน แม้สถานะยังเป็น Partial
                let mut paths = t.fragments_for_response();
                paths[1].content = SubjectMatter::Open;
                assert!(t.shared_knowledge_request(&paths).is_none());
                t.plan = plan;
                let result = e.finish(&mut Session::default(), t, delta);
                assert_eq!(result.plan, Plan::Retry);
                assert!(!result.response.contains("«XY»"));
            }
        }
    }

    #[test]
    fn confirmation_and_boundaries() {
        for e in engines() {
            let s = &mut Session::default();
            let t = e.turn(s, "แมวเป็นสัตว์นะคะ");
            let Plan::AskMissing(Request::Knowledge(p)) = t.plan else {
                panic!()
            };
            assert_eq!(p.ending.confirmation, Confirmation::Possible);
            assert!(matches!(p.action, KnowledgeAction::CheckForce { .. }));
            assert_eq!(
                e.turn(s, "แมวเป็นสัตว์คะ").plan,
                Plan::Reasoned(Verdict::Entailed)
            );
            for raw in [
                "แมวคือคะ",
                "แมวคือไหม",
                "แมวคือ?",
                "แมวคือครับไหม",
                "แมวเป็นสัตว์ไหม QZ\n",
                "แมวเป็นสัตว์ไหม\u{2028}QZ",
                "แมวเป็นสัตว์ไหม QZ, ZY",
                "แมวเป็นสัตว์ไหม QZ หรือไม่",
            ] {
                let t = e.turn(s, raw);
                assert!(
                    !matches!(t.plan, Plan::AskMissing(Request::Knowledge(_))),
                    "{raw}"
                );
            }
        }
    }

    #[test]
    fn link_fidelity() {
        for e in engines() {
            for link in ["คือ", "เป็น"] {
                let raw = format!("แมว{link}สัตว์");
                let s = &mut Session::default();
                let t = e.turn(s, &raw);
                check(&t);
                assert!(
                    t.response.contains(&format!("«แมว» {link} «สัตว์»"))
                        && t.response.contains("ถ้า"),
                    "{}",
                    t.response
                );
                assert_eq!(
                    e.turn(s, &format!("{raw}ไหม")).plan,
                    Plan::Reasoned(Verdict::Entailed)
                );
            }
        }
    }

    #[test]
    fn transfer_and_order() {
        let rows = [
            "AA noun bird animal",
            "BB noun animal animal",
            "YY copula is -",
            "ZX particle soft_polite -",
            "Z particle soft -",
            "X particle polite -",
        ];
        for data in [
            rows.join("\n"),
            rows.into_iter().rev().collect::<Vec<_>>().join("\n"),
        ] {
            let engine =
                Engine::with_knowledge(&data, "concept bird living AA\nisa bird animal").unwrap();
            for e in [engine.clone(), engine.with_production_semantics()] {
                let s = &mut Session::default();
                let t = e.turn(s, "AAYYBBไหมZX QV");
                check(&t);
                assert!(
                    t.partials.len() > 1 && t.response.contains("«QV»"),
                    "{}",
                    t.response
                );
                let u = e.turn(s, "AAYYBBZX");
                assert!(u.response.contains("«AA» YY «BB»") && u.response.contains("ก่อน"));
                assert_eq!(
                    e.turn(s, "AAYYBBไหมZX").plan,
                    Plan::Reasoned(Verdict::Entailed)
                );
            }
        }
    }

    #[test]
    fn competition_scope_and_limits() {
        for e in engines() {
            for raw in ["แมวคืออะไร QZ", "แมวเป็นหนังสือไหม QZ", "แมวเป็นหนังสือ"]
            {
                let t = e.turn(&mut Session::default(), raw);
                assert_eq!(t.status, Status::Ambiguous);
                assert!(t.chosen.is_none() && t.reasoning.is_none());
            }
            for raw in [
                "แมวคือไหม",
                "แมวคือคะ",
                "แมวคือ?",
                "ปลาเป็นสัตว์ครับไหม",
                "ปลาเป็นสัตว์ไหมQZ",
                "ปลาเป็นสัตว์ไหม QZ.",
                "ปลาเป็นสัตว์ไหม\rQZ",
                "ปลาเป็นสัตว์ไหม QZ\n",
                "แมวคือ\n",
                "ปลาเป็น QZ สัตว์ไหม",
                "แมวมันเป็นสัตว์ไหม QZ",
                "แมวไม่เป็นสัตว์ไหม QZ",
            ] {
                let t = e.turn(&mut Session::default(), raw);
                assert!(
                    !t.response.contains("พิมพ์เกิน")
                        && !t.response.contains("เติม «ไหม»")
                        && !t.response.contains("เติม «อะไร»"),
                    "{raw}"
                );
            }
            let q = "ปลาเป็นสัตว์ไหมนะครับ QZ";
            let t = e.turn(&mut Session::default(), q);
            let Work {
                partial: p,
                expansion: x,
                grouping: g,
            } = t.work;
            for (a, b, c) in [(p - 1, x, g), (p, x - 1, g), (p, x, g - 1)] {
                let u = e
                    .clone()
                    .with_work_limits(a, b, c)
                    .turn(&mut Session::default(), q);
                assert_eq!(u.plan, Plan::Retry);
                assert!(u.chosen.is_none() && u.reasoning.is_none() && u.revision_after == 0);
            }
            let mut s = Session::default();
            e.turn(&mut s, "ผมมีปลา2ตัว");
            assert!(e.turn_with_output(&mut s, q, |_| Err(())).is_err());
            assert!(s.discourse.pending.is_none() && s.discourse.proof.is_none());
            assert_eq!(e.turn(&mut s, "ผมมีปลากี่ตัว").plan, Plan::Recall(2));
            s.reset();
            assert_eq!(e.turn(&mut s, "ผมมีปลากี่ตัว").plan, Plan::Unknown);
        }
    }
}

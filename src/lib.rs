mod knowledge;
pub use knowledge::{Concept, SemanticType};
mod reasoning;
pub use reasoning::*;
mod anchors;
pub use anchors::*;
mod interpret;
mod memory;
pub use memory::*;
mod lexicon;
use lexicon::Lexicon;
pub use lexicon::{Class, Evidence};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Entity {
    Speaker,
    Person(String),
    Related(String, u64),
}
impl Entity {
    fn named(id: &str) -> Self {
        if id == "speaker" {
            Self::Speaker
        } else {
            Self::Person(id.into())
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Roles {
    pub owner: Entity,
    pub item: String,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Classifier(pub String);
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Quantity {
    Exact(u32),
    Requested,
    Unspecified,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Possession {
    pub roles: Roles,
    pub quantity: Quantity,
    pub classifier: Classifier,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Attribute {
    Name,
    Capabilities,
}
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Argument {
    Object(String),
    Destination(String),
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Frame {
    Reason(Inquiry),
    Inquiry {
        actor: Entity,
        activities_only: bool,
    },
    Identity {
        actor: Entity,
        label: Option<String>,
        former: bool,
    },
    Event {
        actor: Entity,
        activity: String,
        argument: Option<Argument>,
    },
    Interest {
        actor: Entity,
        item: String,
    },
    Possession(Possession),
    Contact,
    Assistant(Attribute),
    State {
        experiencer: Entity,
        condition: String,
    },
}
impl Frame {
    pub fn possession(&self) -> Option<&Possession> {
        match self {
            Self::Possession(f) => Some(f),
            _ => None,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reference {
    DirectSpeech,
    Explicit,
    ThirdPerson,
    Focus,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Time {
    Past,
    Present,
    Future,
    Today,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Degree {
    High,
    Low,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operator {
    Negate,
    Desire,
    Prefer,
    Intend,
    Possible,
    Prospective,
    Temporal(Time),
    Intensity(Degree),
    Conditional,
    NegatePossession,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Greet,
    Acknowledge,
    Thank,
    AskInfo,
    Assert,
    Correct,
    AskCount,
    AskWhether,
    Hypothesis,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Selected,
    RejectedAmbiguous,
    RejectedIncomplete,
    RejectedUngrounded,
}
/// น้ำหนักการถามจากคำลงท้าย ก่อนพิจารณาเครื่องหมายและโครงสร้างประโยค
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Confirmation {
    #[default]
    None,
    Possible,
    Question,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Ending {
    pub polite: bool,
    pub softened: bool,
    pub confirmation: Confirmation,
    pub question_mark: bool,
    pub polar: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlotBoundary {
    Delimited,
    Lexical,
    Unverified,
}

/// edge ชี้กลับไปยังช่วงไบต์ของค่าจริงใน Turn.evidence
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotEvidence {
    pub edge: usize,
    pub boundary: SlotBoundary,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub slot: Option<SlotEvidence>,
    pub anchors: Vec<Anchor>,
    pub ending: Ending,
    pub rules: Vec<&'static str>,
    pub decision: Decision,
    pub focus_turn: Option<u64>,
    pub fact_turn: Option<u64>,
    pub frame: Frame,
    pub reference: Reference,
    pub scope: Vec<Operator>,
    pub act: Act,
    pub edges: Vec<usize>,
    pub alternatives: Vec<Vec<usize>>,
}
impl Candidate {
    fn scope_without_present(&self) -> &[Operator] {
        self.scope
            .strip_prefix(&[Operator::Temporal(Time::Present)])
            .unwrap_or(&self.scope)
    }
    fn uses_current_count(&self) -> bool {
        matches!(self.frame, Frame::Possession(_))
            && matches!(
                self.scope_without_present(),
                [] | [Operator::NegatePossession]
            )
    }
}
#[derive(Debug, PartialEq, Eq)]
pub enum Status {
    Understood,
    Partial,
    Ambiguous,
    Unsupported,
    Incomplete,
}
#[derive(Debug, PartialEq, Eq)]
pub enum Plan {
    Reasoned(Verdict),
    Named,
    Retrieved,
    Historical,
    NameUncertain,
    NameDenied,
    Greet,
    Acknowledge,
    Welcome,
    Inform(Attribute),
    Reflect(String),
    Describe,
    Existence,
    Dispute,
    Recorded(u32),
    Recall(u32),
    Matches(bool),
    Unknown,
    Conditional,
    NeedClassifier,
    AskMissing(Request),
    Clarify,
    Decline,
    Retry,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    UserReported,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Conflict {
    Exists,
    Denied(u32),
}
impl Conflict {
    fn contradicts(self, count: u32) -> bool {
        match self {
            Self::Exists => count == 0,
            Self::Denied(n) => count == n,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CountStatus {
    Usable,
    Disputed { turn: u64, reason: Conflict },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fact {
    pub status: CountStatus,
    pub turn: u64,
    pub count: u32,
    pub classifier: Classifier,
    pub source: Source,
}
impl Fact {
    /// count เก็บค่าที่เคยรายงาน ใช้เมธอดนี้เมื่อต้องการจำนวนที่ยังตอบได้
    pub fn usable_count(&self) -> Option<u32> {
        (self.status == CountStatus::Usable).then_some(self.count)
    }
}
#[derive(Default)]
pub struct Session {
    identity: Arc<()>,
    revision: u64,
    facts: BTreeMap<Key, Entry>,
    discourse: Discourse,
    people: BTreeSet<Entity>,
}
#[derive(Default)]
struct Discourse {
    // การกล่าวถึงที่ยังไม่มีค่าจำนวน ใช้บอกข้อจำกัดเท่านั้น
    unquantified: BTreeMap<Roles, (Classifier, u64)>,
    topic: Option<Topic>,
    focus: Option<Roles>,
    turn: u64,
}
impl Session {
    pub fn reset(&mut self) {
        *self = Self::default()
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    /// คืนรายงานจำนวนล่าสุดแม้ถูกโต้แย้ง ตรวจ Fact::usable_count ก่อนใช้ตอบ
    pub fn fact(&self, owner: &str, item: &str) -> Option<&Fact> {
        self.count(&Roles {
            owner: Entity::named(owner),
            item: item.into(),
        })
    }
    fn usable_fact(&self, roles: &Roles) -> Option<&Fact> {
        self.count(roles).filter(|f| f.usable_count().is_some())
    }
    fn contradicts(&self, roles: &Roles, reason: Conflict) -> bool {
        self.usable_fact(roles)
            .is_some_and(|f| reason.contradicts(f.count))
    }
    fn validate(&mut self, p: ProposedDelta) -> Option<ValidatedDelta<'_>> {
        if !Arc::ptr_eq(&self.identity, &p.identity)
            || p.base != self.revision
            || p.context != self.discourse.turn
            || self.discourse.turn == u64::MAX
        {
            return None;
        }
        match (&p.change, p.source) {
            (Change::Mention(c) | Change::Semantic(c) | Change::DenyName(c), Some(source)) => {
                if !source.matches(self, c) {
                    return None;
                }
            }
            (Change::Mention(_) | Change::Semantic(_) | Change::DenyName(_), None)
            | (_, Some(_)) => return None,
            (_, None) => {}
        }
        if let Change::Mention(c) = &p.change
            && !(c.act == Act::Assert
                && c.scope_without_present().is_empty()
                && c.frame.possession().is_some_and(|f| {
                    f.quantity == Quantity::Unspecified && self.count(&f.roles).is_none()
                }))
        {
            return None;
        }
        if let Change::Dispute { roles, reason } = &p.change
            && (self.revision == u64::MAX || !self.contradicts(roles, *reason))
        {
            return None;
        }
        if let Change::Report { roles, fact, act } = &p.change {
            if self.revision == u64::MAX || !matches!(act, Act::Assert | Act::Correct) {
                return None;
            }
            if *act == Act::Correct
                && (self.discourse.focus.as_ref() != Some(roles)
                    || !self
                        .usable_fact(roles)
                        .is_some_and(|old| old.classifier == fact.classifier))
            {
                return None;
            }
        }
        if let Change::DenyName(c) = &p.change
            && (self.revision == u64::MAX || !self.can_deny(c))
        {
            return None;
        }
        if let Change::Semantic(c) = &p.change
            && (c.semantic_key().is_none()
                || !matches!(c.act, Act::AskInfo | Act::AskWhether)
                    && (!c.writes() || self.revision == u64::MAX))
        {
            return None;
        }
        Some(ValidatedDelta {
            session: self,
            change: p.change,
        })
    }
}
enum Change {
    Mention(Box<Candidate>),
    Keep,
    Semantic(Box<Candidate>),
    DenyName(Box<Candidate>),
    Clear,
    Focus(Roles),
    Dispute { roles: Roles, reason: Conflict },
    Report { roles: Roles, act: Act, fact: Fact },
}
struct ProposedDelta {
    source: Option<interpret::SelectedPath>,
    identity: Arc<()>,
    base: u64,
    context: u64,
    change: Change,
}
struct ValidatedDelta<'a> {
    session: &'a mut Session,
    change: Change,
}
impl ValidatedDelta<'_> {
    fn commit(self) {
        let s = self.session;
        s.discourse.turn += 1;
        if !matches!(self.change, Change::Keep | Change::Semantic(_)) {
            s.discourse.topic = None;
        }
        s.discourse.focus = match self.change {
            Change::Clear | Change::Keep => None,
            Change::Mention(c) => {
                let f = c.frame.possession().unwrap();
                s.discourse
                    .unquantified
                    .insert(f.roles.clone(), (f.classifier.clone(), s.discourse.turn));
                None
            }
            Change::DenyName(c) => {
                s.deny_name(c.semantic_key().expect("ตรวจชื่อก่อนยอมรับแล้ว"));
                None
            }
            Change::Semantic(c) => {
                s.commit_semantic(*c);
                None
            }
            Change::Focus(key) => {
                s.discourse.topic = Some(Topic {
                    key: Key::Count(key.clone()),
                    turn: s.discourse.turn,
                    question: true,
                    competitor: None,
                });
                Some(key)
            }
            Change::Dispute { roles, reason } => {
                let mut fact = s.count(&roles).expect("ตรวจรายงานแล้วก่อน commit").clone();
                fact.status = CountStatus::Disputed {
                    turn: s.discourse.turn,
                    reason,
                };
                s.store(Key::Count(roles), Value::Count(fact));
                None
            }
            Change::Report { roles, fact, .. } => {
                s.discourse.unquantified.remove(&roles);
                if roles.owner != Entity::Speaker {
                    s.people.insert(roles.owner.clone());
                }
                if !s
                    .usable_fact(&roles)
                    .is_some_and(|old| old.count == fact.count && old.classifier == fact.classifier)
                {
                    s.store(Key::Count(roles.clone()), Value::Count(fact));
                }
                s.discourse.topic = Some(Topic {
                    key: Key::Count(roles.clone()),
                    turn: s.discourse.turn,
                    question: false,
                    competitor: None,
                });
                Some(roles)
            }
        };
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReferenceIssue {
    CompetingActors,
    MissingFocus,
    NoAntecedent,
    TopicChanged,
    MissingFact,
    WrongClassifier,
}
#[derive(Debug, Clone, Copy, Default)]
pub struct Work {
    pub partial: usize,
    pub expansion: usize,
    pub grouping: usize,
}
#[derive(Debug)]
pub struct Turn {
    pub reasoning: Option<Reasoning>,
    pub reason_work: ReasonWork,
    pub reason_limits: ReasonWork,
    pub topic_before: Option<Topic>,
    pub topic_after: Option<Topic>,
    pub memory_steps: usize,
    pub memory_budget: usize,
    pub capacity: usize,
    pub reports: Vec<(Key, Report)>,
    pub unmatched: Vec<std::ops::Range<usize>>,
    pub partials: Vec<PartialReading>,
    pub work: Work,
    pub limits: Work,
    pub context_before: u64,
    pub context_after: u64,
    pub focus_before: Option<Roles>,
    pub focus_after: Option<Roles>,
    pub issues: Vec<ReferenceIssue>,
    pub input: String,
    pub evidence: Vec<Evidence>,
    pub candidates: Vec<Candidate>,
    pub chosen: Option<Candidate>,
    pub status: Status,
    pub plan: Plan,
    pub response: String,
    pub rules: Vec<&'static str>,
    pub scan_steps: usize,
    pub scan_budget: usize,
    pub edge_budget: usize,
    pub steps: usize,
    pub budget: usize,
    pub count_before: Option<CountStatus>,
    pub count_after: Option<CountStatus>,
    pub revision_before: u64,
    pub revision_after: u64,
}
const ASSISTANT_NAME: &str = "Thai-Rule-Based-RV";
const CAPABILITIES: &str = "ผมช่วยจำชื่อและความชอบ ทวนรายงานสภาวะ กิจกรรมและแผนบางรูปแบบ ทวนหรือแก้จำนวนสิ่งของในบทสนทนานี้ ตอบเรื่องประเภทและคุณสมบัติในคลัง และรวมจำนวนที่คุณรายงานได้ครับ";

pub struct Engine {
    knowledge: knowledge::Knowledge,
    reason_limits: ReasonWork,
    memory_budget: usize,
    capacity: usize,
    lex: Lexicon,
    limits: Work,
    scan_budget: usize,
    edge_budget: usize,
    budget: usize,
}
impl Default for Engine {
    fn default() -> Self {
        Self::with_resources("").expect("คลังคำภาษาไทยต้องผ่านการตรวจสอบ")
    }
}
impl Engine {
    pub fn with_resources(extra: &str) -> Result<Self, String> {
        Self::with_knowledge(extra, "")
    }
    pub fn with_knowledge(extra: &str, knowledge: &str) -> Result<Self, String> {
        let lex = Lexicon::load(extra)?;
        Ok(Self {
            knowledge: knowledge::Knowledge::load(&lex, knowledge)?,
            lex,
            reason_limits: ReasonWork {
                retrieval: 4096,
                traversal: 8192,
                rules: 4096,
                evidence: 1024,
                conclusions: 1024,
                trace: 2048,
            },
            memory_budget: 1024,
            capacity: 256,
            limits: Work {
                partial: 2048,
                expansion: 256,
                grouping: 2048,
            },
            scan_budget: 4096,
            edge_budget: 512,
            budget: 1024,
        })
    }
    pub fn with_lexical_limits(mut self, scan_steps: usize, edges: usize) -> Self {
        self.scan_budget = scan_steps;
        self.edge_budget = edges;
        self
    }
    pub fn with_work_limits(mut self, partial: usize, expansion: usize, grouping: usize) -> Self {
        self.limits = Work {
            partial,
            expansion,
            grouping,
        };
        self
    }
    pub fn with_budget(mut self, budget: usize) -> Self {
        self.budget = budget;
        self
    }
}

impl Turn {
    fn new(
        s: &Session,
        input: String,
        limits: Work,
        memory_budget: usize,
        capacity: usize,
    ) -> Self {
        Self {
            reasoning: None,
            reason_work: ReasonWork::default(),
            reason_limits: ReasonWork::default(),
            topic_before: s.discourse.topic.clone(),
            topic_after: None,
            memory_steps: 0,
            memory_budget,
            capacity,
            reports: vec![],
            unmatched: vec![],
            partials: vec![],
            work: Work::default(),
            limits,
            context_before: s.discourse.turn,
            context_after: s.discourse.turn,
            focus_before: s.discourse.focus.clone(),
            focus_after: None,
            issues: vec![],
            input,
            evidence: vec![],
            candidates: vec![],
            chosen: None,
            status: Status::Unsupported,
            plan: Plan::Decline,
            response: String::new(),
            rules: vec![],
            scan_steps: 0,
            scan_budget: 0,
            edge_budget: 0,
            steps: 0,
            budget: 0,
            count_before: None,
            count_after: None,
            revision_before: s.revision,
            revision_after: s.revision,
        }
    }
}

impl Engine {
    fn analyze(&self, s: &Session, input: &str) -> Turn {
        let mut t = Turn {
            reason_limits: self.reason_limits,
            scan_budget: self.scan_budget,
            edge_budget: self.edge_budget,
            budget: self.budget,
            ..Turn::new(
                s,
                input.into(),
                self.limits,
                self.memory_budget,
                self.capacity,
            )
        };
        if input.len() > 1024 {
            t.status = Status::Incomplete;
            t.rules.push("limit.input_bytes");
        } else if let Err(limit) = self.lex.scan(input, &mut t) {
            t.status = Status::Incomplete;
            t.rules.push(limit);
        } else {
            t.collect_unmatched();
            interpret::resolve(&mut t, s, &self.knowledge);
            if let Err(limit) = t.consult(s).and_then(|_| self.reason(&mut t, s)) {
                t.status = Status::Incomplete;
                t.rules.retain(|r| *r != "resolve.unique");
                t.rules.push(limit);
                t.chosen = None;
                t.reports.clear();
                for c in &mut t.candidates {
                    c.decision = Decision::RejectedIncomplete
                }
            }
        }
        t
    }

    pub fn turn(&self, s: &mut Session, input: &str) -> Turn {
        let mut t = self.analyze(s, input);
        if let Some(c) = &t.chosen
            && c.slot.is_some()
        {
            t.rules.push(if c.slot_write_eligible() {
                "slot.write_eligible"
            } else {
                "slot.read_only"
            });
        }
        let (plan, delta) = prepare(&t, s);
        t.plan = plan;
        self.finish(s, t, delta)
    }
    fn finish(&self, s: &mut Session, mut t: Turn, delta: ProposedDelta) -> Turn {
        let target = t.chosen.as_ref().and_then(|c| c.frame.possession());
        let status = |s: &Session| target.and_then(|f| s.count(&f.roles)).map(|f| f.status);
        t.count_before = status(s);
        if let Some(validated) = s.validate(delta) {
            t.response = self.realize(&t);
            validated.commit();
            if t.chosen.as_ref().is_some_and(Candidate::writes) {
                t.rules.push("memory.semantic_report");
            }
            t.rules.push(match t.plan {
                Plan::Reasoned(_) => "reason.read_only",
                Plan::NameDenied => "identity.denied",
                Plan::NameUncertain => "identity.uncertain",
                Plan::Named => "identity.named",
                Plan::Retrieved | Plan::Historical => "memory.retrieved",
                Plan::Recorded(_) if t.chosen.as_ref().is_some_and(|c| c.act == Act::Correct) => {
                    "memory.correction"
                }
                Plan::Recorded(_) => "memory.user_report",
                Plan::Dispute => "memory.disputed",
                Plan::Recall(_) | Plan::Matches(_) | Plan::Unknown => "memory.question_only",
                Plan::Conditional => "memory.hypothesis",
                Plan::Describe | Plan::Existence => "memory.no_count_update",
                Plan::Reflect(_) => "state.reflect",
                Plan::Greet | Plan::Acknowledge | Plan::Welcome | Plan::Inform(_) => {
                    "memory.conversation_only"
                }
                Plan::Retry => "memory.incomplete",
                Plan::NeedClassifier | Plan::AskMissing(_) => "memory.partial",
                Plan::Clarify if t.status == Status::Ambiguous => "memory.ambiguous",
                Plan::Clarify => "memory.unresolved",
                Plan::Decline => "memory.unsupported",
            });
        } else {
            t.plan = Plan::Retry;
            t.rules.push("memory.rejected");
            t.response = self.realize(&t);
        }
        t.topic_after = s.discourse.topic.clone();
        t.count_after = status(s);
        t.context_after = s.discourse.turn;
        t.focus_after = s.discourse.focus.clone();
        t.revision_after = s.revision;
        t
    }
    fn describe(&self, c: &Candidate, t: &Turn) -> String {
        use Operator::*;
        let (actor, mut content) = match &c.frame {
            Frame::State {
                experiencer,
                condition,
            } => (
                experiencer,
                self.lex.label(Class::State, condition).to_string(),
            ),
            Frame::Possession(f) => {
                let item = self.lex.label(Class::Noun, &f.roles.item);
                let phrase = match f.quantity {
                    Quantity::Exact(n) if !c.scope.contains(&NegatePossession) => format!(
                        "มี{item} {n} {}",
                        self.lex.label(Class::Classifier, &f.classifier.0)
                    ),
                    _ => format!("มี{item}"),
                };
                (&f.roles.owner, phrase)
            }
            Frame::Interest { actor, item } => {
                let label = self.content_label(&Content::Item(item.clone()));
                (
                    actor,
                    if c.scope.last() == Some(&Desire) {
                        format!("ได้{label}")
                    } else {
                        label
                    },
                )
            }
            Frame::Event {
                actor,
                activity,
                argument,
            } => (
                actor,
                self.content_label(&Content::Event(activity.clone(), argument.clone())),
            ),
            _ => return "รับทราบครับ".into(),
        };
        let name = self.entity_label(actor);
        let mut when = "";
        for op in c.scope.iter().rev() {
            let prefix = match op {
                Temporal(_) => {
                    when = c
                        .anchors
                        .iter()
                        .find(|a| a.role == Role::Time)
                        .map_or("", |a| t.evidence[a.edge].surface.as_str());
                    continue;
                }
                Intensity(level) => {
                    content.push_str(match level {
                        Degree::High => "มาก",
                        Degree::Low => "นิดหน่อย",
                    });
                    continue;
                }
                Negate | NegatePossession => "ไม่",
                Desire => "อยาก",
                Prefer => "ชอบ",
                Intend => "ตั้งใจ",
                Possible => "อาจ",
                Prospective => "จะ",
                Conditional => "ถ้า",
            };
            content.insert_str(0, prefix);
        }
        if matches!(c.frame, Frame::Possession(_)) && c.scope.last() == Some(&Negate) {
            return "ยังสรุปจำนวนจริงจากการปฏิเสธจำนวนนี้ไม่ได้ครับ".into();
        }
        if matches!(c.frame, Frame::Possession(_)) && !when.is_empty() {
            return format!("คุณกล่าวถึงช่วง «{when}» จึงยังไม่เปลี่ยนจำนวนที่บันทึกไว้ครับ");
        }
        if c.scope.contains(&Prefer) || c.scope.contains(&Desire) {
            return format!("เข้าใจว่า{when}{name}{content}ครับ อยากเล่าเหตุผลเพิ่มเติมไหมครับ");
        }
        if matches!(c.scope.as_slice(), [Intend, ..] | [Temporal(_), Intend, ..]) {
            return format!("รับทราบแผนของ{name}ครับ {when}{name}{content}");
        }
        format!("เข้าใจว่า{when}{name}{content}ครับ")
    }
    fn realize(&self, t: &Turn) -> String {
        let report = |count: Option<u32>| {
            let frame = t
                .chosen
                .as_ref()
                .and_then(|c| c.frame.possession())
                .expect("ต้องระบุเป้าหมายได้ก่อนตอบจำนวน");
            let owner = self.entity_label(&frame.roles.owner);
            let item = self.lex.label(Class::Noun, &frame.roles.item);
            let unit = self.lex.label(Class::Classifier, &frame.classifier.0);
            match count {
                Some(0) => format!("{owner}ไม่มี{item} (0 {unit})"),
                Some(n) => format!("{owner}มี{item} {n} {unit}"),
                None => format!("{owner}มี{item}"),
            }
        };
        match t.plan {
            Plan::Reasoned(_) => t.reasoning.as_ref().unwrap().render(),
            Plan::NameUncertain => "ชื่อปัจจุบันยังไม่ชัดเจน กรุณาบอกชื่ออีกครั้งครับ".into(),
            Plan::NameDenied => "รับทราบว่าชื่อนี้ไม่ถูกต้องครับ".into(),
            Plan::Named | Plan::Retrieved | Plan::Historical => self.render_memory(t),
            Plan::Existence => format!("เข้าใจว่า{} แต่ยังไม่ได้ระบุจำนวนครับ", report(None)),
            Plan::Describe => self.describe(t.chosen.as_ref().expect("ต้องมีกรอบความหมาย"), t),
            Plan::Greet => "สวัสดีครับ".into(),
            Plan::Welcome => "ยินดีครับ".into(),
            Plan::Acknowledge => "รับทราบครับ".into(),
            Plan::Inform(Attribute::Name) => format!("ผมชื่อ {ASSISTANT_NAME} ครับ"),
            Plan::Inform(Attribute::Capabilities) => CAPABILITIES.into(),
            Plan::Reflect(ref id) => format!(
                "คุณรู้สึก{} อยากเล่าเพิ่มเติมไหมครับ",
                self.lex.label(Class::State, id)
            ),
            Plan::Recorded(n) => format!("บันทึกแล้วว่า{}", report(Some(n))),
            Plan::Recall(n) => format!("ตามที่คุณบอก {}", report(Some(n))),
            Plan::Matches(true) => "ใช่ ตามข้อมูลที่คุณบอก".into(),
            Plan::Matches(false) => "ไม่ตรงกับข้อมูลที่คุณบอก".into(),
            Plan::Dispute => {
                "ข้อมูลใหม่ขัดกับจำนวนเดิม จำนวนปัจจุบันยังไม่ชัดเจน กรุณาระบุเจ้าของ สิ่งของ และจำนวนอีกครั้งครับ"
                    .into()
            }
            Plan::Unknown
                if matches!(t.count_before, Some(CountStatus::Disputed { .. }))
                    && t.chosen.as_ref().is_some_and(Candidate::uses_current_count) =>
            {
                "จำนวนปัจจุบันยังไม่ชัดเจน กรุณาระบุเจ้าของ สิ่งของ และจำนวนอีกครั้งครับ".into()
            }
            Plan::Unknown
                if t.chosen.as_ref().is_some_and(|c| {
                    !matches!(c.frame, Frame::Possession(_)) || !c.scope.is_empty()
                }) =>
            {
                "ยังไม่มีข้อมูลพอที่จะตอบเรื่องนี้ครับ".into()
            }
            Plan::Unknown => "ยังไม่มีข้อมูลจำนวนนี้".into(),
            Plan::Conditional => "เข้าใจว่าเป็นเรื่องสมมติ จึงยังไม่บันทึก".into(),
            Plan::AskMissing(ref request) => match request {
                Request::BoundLabel => "ยังไม่แน่ใจว่าชื่อจบตรงไหน กรุณาบอกอีกครั้งโดยใส่ชื่อใน « » ครับ".into(),
                Request::Supply(Role::Actor) if t.partials[0].domain == Domain::Event => {
                    "ใครเป็นคนทำกิจกรรมนี้ครับ".into()
                }
                Request::Supply(Role::Argument) if t.partials[0].domain == Domain::Identity => {
                    "ต้องการให้เรียกชื่ออะไรครับ".into()
                }
                Request::Supply(Role::Argument) if t.partials[0].domain == Domain::Knowledge => {
                    "ต้องการถามว่าเป็นอะไรครับ".into()
                }
                Request::Supply(Role::Argument) => "กำลังพูดถึงสิ่งหรือกิจกรรมอะไรครับ".into(),
                Request::Supply(Role::Object) => "หมายถึงทำกิจกรรมนี้กับอะไรครับ".into(),
                Request::Supply(Role::Destination) => "จุดหมายคือที่ไหนครับ".into(),
                Request::Supply(Role::Actor) => "ใครเป็นเจ้าของครับ".into(),
                Request::Supply(Role::Experiencer) => "กำลังพูดถึงความรู้สึกของใครครับ".into(),
                Request::Supply(Role::Item) => "หมายถึงสิ่งของอะไรครับ".into(),
                Request::Supply(Role::Condition) => "รู้สึกอย่างไรครับ".into(),
                Request::Explain(span) => {
                    let topic = t.partials[0]
                        .anchors
                        .iter()
                        .find(|a| matches!(a.role, Role::Item | Role::Condition));
                    let gap = t.input[span.clone()]
                        .chars()
                        .map(|c| {
                            if c.is_control() || c == '\u{200b}' {
                                '�'
                            } else {
                                c
                            }
                        })
                        .collect::<String>();
                    if let Some(a) = topic {
                        format!(
                            "ผมจับคำว่า «{}» ได้ แต่ยังไม่แน่ใจว่า «{gap}» เกี่ยวข้องอย่างไรครับ",
                            t.evidence[a.edge].surface
                        )
                    } else {
                        format!("คำว่า «{gap}» ในข้อความนี้หมายถึงอะไรครับ")
                    }
                }
                _ => "ช่วยระบุรายละเอียดเพิ่มเติมได้ไหมครับ".into(),
            },
            Plan::Clarify if t.issues.contains(&ReferenceIssue::CompetingActors) => {
                "หมายถึงใครครับ ช่วยระบุบุคคลอีกครั้ง".into()
            }
            Plan::Clarify if !t.partials.is_empty() => {
                "ส่วนที่เข้าใจยังตีความได้หลายแบบ ช่วยระบุว่าใครเกี่ยวข้องกับเรื่องใดครับ".into()
            }
            Plan::NeedClassifier => "กรุณาระบุลักษณนามด้วย".into(),
            Plan::Clarify
                if t.candidates.iter().any(|c| c.act == Act::AskWhether)
                    && t.candidates
                        .iter()
                        .any(|c| matches!(c.act, Act::Assert | Act::Correct)) =>
            {
                if t.candidates
                    .iter()
                    .all(|c| matches!(c.frame, Frame::Possession(_)))
                {
                    "ต้องการถามยืนยันหรือบอกข้อมูลครับ ยังไม่ได้บันทึก กรุณาระบุเจ้าของและสิ่งของอีกครั้ง".into()
                } else {
                    "ต้องการถามยืนยันหรือเล่าให้ฟังครับ".into()
                }
            }
            Plan::Clarify
                if t.candidates
                    .iter()
                    .any(|c| !matches!(c.frame, Frame::Possession(_))) =>
            {
                "ข้อความนี้ตีความได้หลายแบบ ช่วยอธิบายเพิ่มเติมได้ไหมครับ".into()
            }
            Plan::Clarify if t.issues.contains(&ReferenceIssue::MissingFact) => {
                "ยังไม่มีจำนวนเดิมให้แก้ กรุณาบอกเจ้าของ สิ่งของ และจำนวนอีกครั้ง".into()
            }
            Plan::Clarify
                if t.issues.iter().any(|i| {
                    matches!(
                        i,
                        ReferenceIssue::NoAntecedent | ReferenceIssue::TopicChanged
                    )
                }) =>
            {
                "หมายถึงใคร กรุณาระบุชื่อเจ้าของอีกครั้ง".into()
            }
            Plan::Clarify => "หมายถึงสิ่งของใดของใคร กรุณาระบุอีกครั้ง".into(),
            Plan::Decline => "ยังไม่เข้าใจข้อความนี้".into(),
            Plan::Retry if t.status == Status::Incomplete => "ยังวิเคราะห์ไม่ครบ จึงไม่ได้บันทึกข้อมูล".into(),
            Plan::Retry => "บันทึกไม่สำเร็จ กรุณาลองใหม่".into(),
        }
    }
}
fn prepare(t: &Turn, s: &Session) -> (Plan, ProposedDelta) {
    let proposal = |change| ProposedDelta {
        source: match &change {
            Change::Mention(_) | Change::Semantic(_) | Change::DenyName(_) => {
                interpret::SelectedPath::capture(t)
            }
            _ => None,
        },
        identity: s.identity.clone(),
        base: s.revision,
        context: s.discourse.turn,
        change,
    };
    let Some(c) = &t.chosen else {
        let plan = match t.status {
            Status::Incomplete => Plan::Retry,
            Status::Partial => match &t.partials[0].request {
                Request::Supply(Role::Classifier) => Plan::NeedClassifier,
                request => Plan::AskMissing(request.clone()),
            },
            Status::Ambiguous => Plan::Clarify,
            _ if !t.issues.is_empty() => Plan::Clarify,
            _ => Plan::Decline,
        };
        return (plan, proposal(Change::Clear));
    };
    if let Some(r) = &t.reasoning {
        return (Plan::Reasoned(r.verdict), proposal(Change::Clear));
    }
    if c.act == Act::Hypothesis {
        return (Plan::Conditional, proposal(Change::Clear));
    }
    let Frame::Possession(f) = &c.frame else {
        let plan = match (&c.frame, c.act) {
            (Frame::Contact, Act::Greet) => Plan::Greet,
            (Frame::Contact, Act::Acknowledge) => Plan::Acknowledge,
            (Frame::Contact, Act::Thank) => Plan::Welcome,
            (Frame::Assistant(attribute), Act::AskInfo) => Plan::Inform(*attribute),
            (
                Frame::State {
                    experiencer: Entity::Speaker,
                    condition,
                },
                Act::Assert,
            ) if c.scope.is_empty() => Plan::Reflect(condition.clone()),
            (_, Act::AskWhether) => Plan::Unknown,
            (_, Act::Assert) => Plan::Describe,
            _ => Plan::Decline,
        };
        if matches!(c.frame, Frame::Contact) {
            return (plan, proposal(Change::Keep));
        }
        let (plan, change) = memory::semantic_plan(t, c, plan);
        return (plan, proposal(change));
    };
    // เฉพาะคำยืนยันในขอบเขตปัจจุบันจึงโต้แย้งรายงานเดิมได้
    let scope = c.scope_without_present();
    let constraint = match (c.act, scope, &f.quantity) {
        (Act::Assert, [], Quantity::Unspecified) => Some(Conflict::Exists),
        (Act::Assert, [Operator::Negate], Quantity::Exact(n)) => Some(Conflict::Denied(*n)),
        _ => None,
    };
    if let Some(reason) = constraint
        && s.contradicts(&f.roles, reason)
    {
        return (
            Plan::Dispute,
            proposal(Change::Dispute {
                roles: f.roles.clone(),
                reason,
            }),
        );
    }
    let question = matches!(c.act, Act::AskCount | Act::AskWhether);
    if !c.uses_current_count() {
        return (
            if question {
                Plan::Unknown
            } else {
                Plan::Describe
            },
            proposal(Change::Clear),
        );
    }
    let known = s.usable_fact(&f.roles).map(|f| f.count);
    // เป้าหมายใหม่ที่ยังไม่เคยรายงานตั้งหัวข้อได้ แต่ห้ามเปิดทางแก้จำนวนที่ถูกโต้แย้ง
    if question && known.is_none() && s.count(&f.roles).is_some() {
        return (Plan::Unknown, proposal(Change::Clear));
    }
    let (plan, change) = match (&c.act, &f.quantity) {
        (Act::Assert | Act::Correct, Quantity::Exact(n)) => (
            Plan::Recorded(*n),
            Change::Report {
                roles: f.roles.clone(),
                act: c.act,
                fact: Fact {
                    status: CountStatus::Usable,
                    count: *n,
                    classifier: f.classifier.clone(),
                    source: Source::UserReported,
                    turn: s.discourse.turn.saturating_add(1),
                },
            },
        ),
        (Act::Assert, Quantity::Unspecified) => (
            Plan::Existence,
            if s.count(&f.roles).is_none() {
                Change::Mention(Box::new(c.clone()))
            } else {
                Change::Clear
            },
        ),
        (Act::AskWhether, Quantity::Unspecified) => (
            known.map_or(Plan::Unknown, |n| Plan::Matches(n > 0)),
            Change::Clear,
        ),
        (Act::AskCount, _) => (
            known.map_or(Plan::Unknown, Plan::Recall),
            Change::Focus(f.roles.clone()),
        ),
        (Act::AskWhether, Quantity::Exact(n)) => (
            known.map_or(Plan::Unknown, |k| Plan::Matches(k == *n)),
            Change::Focus(f.roles.clone()),
        ),
        _ => (Plan::Decline, Change::Clear),
    };
    (plan, proposal(change))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mention_requires_intact_selected_path_and_current_context() {
        let e = Engine::default();
        let mut s = Session::default();
        let propose = |s: &Session| prepare(&e.analyze(s, "ผมมีแมว"), s).1;
        let mut p = propose(&s);
        let Change::Mention(c) = &mut p.change else {
            panic!("ต้องได้ข้อเสนอที่ยังไม่มีจำนวน")
        };
        let Frame::Possession(f) = &mut c.frame else {
            panic!("ต้องมีกรอบการครอบครอง")
        };
        f.roles.item = "dog".into();
        assert!(s.validate(p).is_none());
        let old = propose(&s);
        e.turn(&mut s, "แมวคืออะไร");
        assert!(s.validate(old).is_none());
        assert!(s.discourse.unquantified.is_empty());
        assert_eq!(s.revision(), 0);
    }

    #[test]
    fn dispute_requires_a_matching_live_report_and_session() {
        let e = Engine::default();
        let mut s = Session::default();
        let mut other = Session::default();
        let seed = "ผมมีแมว2ตัว";
        let deny = "ผมไม่มีแมว2ตัว";
        let proposal = |s: &Session, input: &str| prepare(&e.analyze(s, input), s).1;
        e.turn(&mut s, seed);
        e.turn(&mut other, seed);
        let pending = proposal(&s, deny);
        assert!(matches!(pending.change, Change::Dispute { .. }));
        assert!(other.validate(pending).is_none());
        let old = proposal(&s, deny);
        s.reset();
        e.turn(&mut s, seed);
        assert!(s.validate(old).is_none());
        let stale = proposal(&s, deny);
        e.turn(&mut s, "ผมมีแมวกี่ตัว");
        assert!(s.validate(stale).is_none());
        let mut wrong = proposal(&s, deny);
        if let Change::Dispute { reason, .. } = &mut wrong.change {
            *reason = Conflict::Denied(9);
        }
        assert!(s.validate(wrong).is_none());
        let edit = proposal(&s, "แก้เป็น3ตัว");
        let stale_dispute = proposal(&s, deny);
        e.turn(&mut s, deny);
        assert!(s.validate(edit).is_none());
        assert!(s.validate(stale_dispute).is_none());
        assert_eq!(s.revision(), 2);
    }

    #[test]
    fn reject_proposal_after_question_even_when_focus_returns() {
        let mut s = Session::default();
        let e = Engine::default();
        e.turn(&mut s, "ผมมีแมว2ตัว");
        e.turn(&mut s, "แก้เป็น3ตัว");
        let edit = e.analyze(&s, "แก้เป็น4ตัว");
        assert_eq!(edit.chosen.as_ref().unwrap().act, Act::Correct);
        assert!(s.validate(prepare(&edit, &s).1).is_some());
        let old = prepare(&edit, &s).1;
        let revision = s.revision();
        e.turn(&mut s, "มาลีมีหมากี่ตัว");
        e.turn(&mut s, "ผมมีแมวกี่ตัว");
        assert_eq!(s.revision(), revision);
        assert!(s.validate(old).is_none());
        assert_eq!(s.fact("speaker", "cat").unwrap().count, 3);
    }

    #[test]
    fn reject_foreign_stale_and_pre_reset_proposals() {
        let mut s = Session::default();
        let mut other = Session::default();
        let engine = Engine::default();
        engine.turn(&mut s, "ฉันมีหมา2ตัว");
        let proposal = |s: &Session| prepare(&engine.analyze(s, "ฉันมีหมา2ตัว"), s).1;
        engine.turn(&mut other, "ฉันมีแมว1ตัว");
        assert!(other.validate(proposal(&s)).is_none());
        let stale = proposal(&s);
        engine.turn(&mut s, "แก้เป็น3ตัว");
        assert!(s.validate(stale).is_none());
        assert_eq!(s.fact("speaker", "dog").unwrap().count, 3);
        s.reset();
        let before_reset = proposal(&s);
        s.reset();
        assert!(s.validate(before_reset).is_none());
    }
}

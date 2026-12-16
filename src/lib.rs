mod grounding;
pub use grounding::*;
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
pub use lexicon::{Class, Evidence, Transformation};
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
    Activity(String),
    Object(String),
    Destination(String),
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Frame {
    Target(Roles),
    Explanation(Option<u32>),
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
    Continuation,
    Answer,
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
    Can,
    Skill,
    Well,
    Obligation,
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
    Specify,
    Withdraw,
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
    pub rough: bool,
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
    Withdrawn,
    Prompt(Clarification),
    Explain,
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
    pending: Option<Pending>,
    proof: Option<PublishedProof>,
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
    // ใช้เงื่อนไขเดียวกันตอนวางแผนและตรวจซ้ำจากทางอ่านที่ยืนยันแล้ว
    fn count_conflict(&self, c: &Candidate) -> Option<Conflict> {
        let f = c.frame.possession()?;
        let reason = match (c.act, c.scope_without_present(), &f.quantity) {
            (Act::Assert, [], Quantity::Unspecified) => Conflict::Exists,
            (Act::Assert, [Operator::Negate], Quantity::Exact(n)) => Conflict::Denied(*n),
            _ => return None,
        };
        let old = self.usable_fact(&f.roles)?;
        (c.fact_turn == Some(old.turn)
            && f.classifier == old.classifier
            && reason.contradicts(old.count))
        .then_some(reason)
    }
    fn validate(&mut self, p: ProposedDelta) -> Option<ValidatedDelta<'_>> {
        if !Arc::ptr_eq(&self.identity, &p.identity)
            || p.base != self.revision
            || p.context != self.discourse.turn
            || self.discourse.turn == u64::MAX
        {
            return None;
        }
        if let Some(source) = p.source {
            if !source.matches(self, &p.change) {
                return None;
            }
        } else if p.change.candidate().is_some() {
            return None;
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
        if let Change::Dispute {
            candidate,
            roles,
            reason,
        } = &p.change
            && (self.revision == u64::MAX
                || candidate.frame.possession()?.roles != *roles
                || self.count_conflict(candidate) != Some(*reason))
        {
            return None;
        }
        if let Change::Report {
            candidate,
            roles,
            fact,
            act,
        } = &p.change
        {
            if candidate.act != *act
                || !candidate.uses_current_count()
                || fact.turn != self.discourse.turn + 1
                || fact.status != CountStatus::Usable
                || !candidate.frame.possession().is_some_and(|f| {
                    f.roles == *roles
                        && f.classifier == fact.classifier
                        && f.quantity == Quantity::Exact(fact.count)
                })
            {
                return None;
            }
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
    Dispute {
        candidate: Box<Candidate>,
        roles: Roles,
        reason: Conflict,
    },
    Report {
        candidate: Box<Candidate>,
        roles: Roles,
        act: Act,
        fact: Fact,
    },
}
impl Change {
    // ให้การแนบและการเรียกตรวจ SelectedPath ครอบคลุมการเปลี่ยนแปลงชุดเดียวกัน
    fn candidate(&self) -> Option<&Candidate> {
        match self {
            Self::Dispute { candidate, .. }
            | Self::Report { candidate, .. }
            | Self::Mention(candidate)
            | Self::Semantic(candidate)
            | Self::DenyName(candidate) => Some(candidate),
            Self::Keep | Self::Clear | Self::Focus(_) => None,
        }
    }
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
            Change::Dispute { roles, reason, .. } => {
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
    CompetingIntent,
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
    referential_input: Option<Arc<interpret::ReferentialInput>>,
    lex: Arc<Lexicon>,
    pub proof_source: Option<(u64, u64)>,
    pub clauses: Vec<[ClauseEvidence; 2]>,
    pub pending: Option<Pending>,
    pub pending_before: Option<Pending>,
    pub referent_intents: Vec<ReferentReading>,
    identity_context: grounding::IdentityContext,
    pub identity_readings: Vec<IdentityReading>,
    offers: Vec<(Clarification, Vec<usize>)>,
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
    pub variations: usize,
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

#[derive(Clone)]
pub struct Engine {
    knowledge: Arc<knowledge::Knowledge>,
    reason_limits: ReasonWork,
    memory_budget: usize,
    capacity: usize,
    lex: Arc<Lexicon>,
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
            knowledge: Arc::new(knowledge::Knowledge::load(&lex, knowledge)?),
            lex: Arc::new(lex),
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
        lex: Arc<Lexicon>,
        limits: Work,
        memory_budget: usize,
        capacity: usize,
    ) -> Self {
        Self {
            lex,
            referential_input: None,
            proof_source: None,
            pending: None,
            pending_before: s.discourse.pending.clone(),
            referent_intents: vec![],
            identity_context: grounding::IdentityContext::default(),
            identity_readings: vec![],
            offers: vec![],
            clauses: vec![],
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
            variations: 0,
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
            referential_input: s
                .pending()
                .filter(|p| p.asks_person() && input.len() <= 1024)
                .map(|p| Arc::new(interpret::ReferentialInput::new(self, input, p))),
            reason_limits: self.reason_limits,
            scan_budget: self.scan_budget,
            edge_budget: self.edge_budget,
            budget: self.budget,
            ..Turn::new(
                s,
                input.into(),
                self.lex.clone(),
                self.limits,
                self.memory_budget,
                self.capacity,
            )
        };
        if input.len() > 1024 {
            t.status = Status::Incomplete;
            t.rules.push("limit.input_bytes");
        } else if let Err(limit) = self
            .lex
            .scan(input, &mut t)
            .and_then(|_| t.referent_edge(s))
        {
            t.status = Status::Incomplete;
            t.rules.push(limit);
        } else {
            t.collect_unmatched();
            interpret::resolve(&mut t, s, &self.knowledge);
            if let Err(limit) = t
                .consult(s)
                .and_then(|_| self.reason(&mut t, s))
                .and_then(|_| {
                    if t.status != Status::Incomplete {
                        t.pending_question(s)
                    } else {
                        Ok(())
                    }
                })
            {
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
        self.turn_with_output(s, input, |_| Ok::<_, std::convert::Infallible>(()))
            .unwrap()
    }
    /// เปิดคำถามค้างหลังผู้เรียกรับข้อความสำเร็จเท่านั้น
    pub fn turn_with_output<E>(
        &self,
        s: &mut Session,
        input: &str,
        send: impl FnOnce(&str) -> Result<(), E>,
    ) -> Result<Turn, E> {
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
        let t = self.finish(s, t, delta);
        s.discourse.pending = None;
        if t.status == Status::Incomplete
            || matches!(t.plan, Plan::Reasoned(_))
            || s.discourse
                .proof
                .as_ref()
                .is_some_and(|p| s.discourse.turn.saturating_sub(p.turn) >= 3)
        {
            s.discourse.proof = None
        }
        send(&t.response)?;
        if let Plan::Reasoned(_) = t.plan
            && let Some(r) = &t.reasoning
            && r.trace.len() <= 256
            && r.findings.len() + r.limitations.len() <= 128
        {
            s.discourse.proof = Some(PublishedProof {
                turn: s.discourse.turn,
                revision: s.revision,
                reasoning: r.clone(),
            });
        }
        s.discourse.pending = t.pending.clone();
        Ok(t)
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
                Plan::Withdrawn => "intent.withdraw",
                Plan::Prompt(_) => "context.prompt",
                Plan::Explain => "reason.previous",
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
            t.pending = None;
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
                    if c.anchors
                        .iter()
                        .any(|a| a.role == Role::Time && t.evidence[a.edge].class == Class::Motion)
                    {
                        content.push_str("มา");
                        continue;
                    }
                    when = c
                        .anchors
                        .iter()
                        .find(|a| a.role == Role::Time)
                        .map(|a| t.evidence[a.edge].surface.as_str())
                        .or_else(|| {
                            t.pending_before
                                .as_ref()
                                .filter(|p| {
                                    c.reference == Reference::Answer
                                        && p.kind == Clarification::Experiencer
                                })?
                                .words
                                .iter()
                                .find(|w| w.class == Class::Time)
                                .map(|w| w.surface.as_str())
                        })
                        .unwrap_or("");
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
                Can | Skill | Well => {
                    content.push_str(match op {
                        Can => "ได้",
                        Skill => "เป็น",
                        _ => "ดี",
                    });
                    continue;
                }
                Obligation => "ต้อง",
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
            return format!("เข้าใจว่า{when}{name}{content}ครับ");
        }
        if matches!(c.scope.as_slice(), [Intend, ..] | [Temporal(_), Intend, ..]) {
            return format!("รับทราบแผนของ{name}ครับ {when}{name}{content}");
        }
        format!("เข้าใจว่า{when}{name}{content}ครับ")
    }
    fn realize(&self, t: &Turn) -> String {
        if let Some(p) = &t.pending {
            return p.question.clone();
        }
        if t.chosen
            .as_ref()
            .is_some_and(|c| c.reference == Reference::Answer)
        {
            if t.plan == Plan::Acknowledge {
                return "ยกเลิกข้อเสนอแล้วครับ".into();
            }
            if let Some(Frame::Identity {
                actor: Entity::Speaker,
                label: Some(name),
                ..
            }) = t.chosen.as_ref().map(|c| &c.frame)
                && t.plan == Plan::Named
            {
                return format!("ยินดีที่ได้รู้จักครับ คุณ{name}");
            }
        }
        if t.status == Status::Partial
            && t.plan != Plan::Retry
            && let [pair] = t.clauses.as_slice()
            && pair[0].domain != Domain::Assistant
        {
            let part = |c: &ClauseEvidence| &t.input[c.span.clone()];
            return format!(
                "เข้าใจสองส่วน คือ «{}» และ «{}» ยังไม่ได้บันทึก กรุณาบอกทีละเรื่องครับ",
                part(&pair[0]),
                part(&pair[1])
            );
        }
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
            Plan::Withdrawn => "รับทราบครับ ผมจะไม่ตอบคำถามนั้น".into(),
            Plan::Prompt(_) => unreachable!("ตรวจคำถามค้างแล้ว"),
            Plan::Explain => match (&t.reasoning, t.proof_source) {
                (Some(r), Some((turn, _))) => r.explain(turn),
                _ => "หมายถึงข้อสรุปไหนครับ ช่วยระบุคำถามเดิมอีกครั้งได้ไหมครับ".into(),
            },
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
            Plan::Unknown if t.rules.contains(&"context.outside_scope") => "บุคคลนี้อยู่นอกกลุ่มที่ถามถึงครับ จึงไม่ได้บันทึก".into(),
            Plan::Unknown if t.rules.contains(&"context.unknown_person") => {
                "ยังระบุไม่ได้ว่าชื่อนี้หมายถึงใครในคำถามก่อนหน้าครับ".into()
            }
            Plan::Unknown => "ยังไม่มีข้อมูลจำนวนนี้".into(),
            Plan::Conditional => "เข้าใจว่าเป็นเรื่องสมมติ จึงยังไม่บันทึก".into(),
            Plan::AskMissing(ref request) => match request {
                Request::AnswerPart(attribute) => format!(
                    "{} {}",
                    match attribute {
                        Attribute::Name => format!("ผมชื่อ {ASSISTANT_NAME} ครับ"),
                        Attribute::Capabilities => CAPABILITIES.into(),
                    },
                    if t.partials[0].unexplained.is_empty() {
                        "ส่วนเรื่องถัดมายังไม่ได้บันทึก กรุณาบอกแยกอีกครั้งครับ"
                    } else {
                        "ส่วนข้อความถัดมายังไม่ชัดเจน ช่วยบอกแยกอีกครั้งได้ไหมครับ"
                    }
                ),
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
                Request::Supply(Role::Experiencer) => {
                    "กำลังพูดถึงความรู้สึกของใครครับ กรุณาบอกทั้งบุคคลและสภาวะอีกครั้ง".into()
                }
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
                    if let Some(Gap {
                        kind: GapKind::UncertainBoundary(i),
                        span: uncertain,
                    }) = t.partials[0].unexplained.first()
                        && uncertain.end == span.start
                    {
                        return format!(
                            "ยังไม่แน่ใจว่า «{}» กับ «{gap}» เป็นคำเดียวกันหรือแยกกันครับ",
                            t.evidence[*i].surface
                        );
                    }
                    if t.partials[0].domain == Domain::Possession
                        && t.partials[0].missing.contains(&Role::Item)
                        && gap.starts_with([';', ',', '，', '；', '!', '.'])
                    {
                        return "ในส่วนแรกหมายถึงมีอะไรครับ".into();
                    }
                    if t.partials[0].domain == Domain::Interest
                        && t.partials[0]
                            .anchors
                            .iter()
                            .any(|a| t.evidence[a.edge].concept == "prefer")
                    {
                        return format!("เห็นคำว่า «ชอบ» แต่ยังไม่ทราบว่า «{gap}» หมายถึงอะไรครับ");
                    }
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
            Plan::Clarify
                if let Some(Frame::Target(roles)) = t.chosen.as_ref().map(|c| &c.frame) =>
            {
                format!(
                    "เข้าใจว่าหมายถึง{}ของ{} ยังไม่ได้แก้จำนวน กรุณาบอกเจ้าของ สิ่งของ และจำนวนใหม่พร้อมลักษณนามในประโยคเดียวครับ",
                    self.lex.label(Class::Noun, &roles.item),
                    self.entity_label(&roles.owner)
                )
            }
            Plan::Clarify if t.rules.contains(&"context.same_name") => {
                "มีหลายคนชื่อนี้ครับ ยังระบุไม่ได้ว่าหมายถึงคนไหน จึงไม่ได้บันทึก".into()
            }
            Plan::Clarify if t.issues.contains(&ReferenceIssue::CompetingIntent) => {
                "ยังไม่แน่ใจว่ากำลังระบุบุคคลหรือมีเจตนาอื่น จึงไม่ได้บันทึกครับ กรุณาเริ่มรายงานเรื่องเดิมใหม่ ถ้าระบบถามว่าใคร ให้ตอบชื่อใน « » ในรอบถัดไป".into()
            }
            Plan::Clarify
                if t.pending_before.as_ref().is_some_and(Pending::asks_person)
                    && t.candidates
                        .iter()
                        .any(|c| c.reference == Reference::Answer) =>
            {
                "ยังแยกชื่อกับส่วนอื่นของข้อความไม่ได้ จึงไม่ได้บันทึกครับ กรุณาบอกเรื่องเดิมอีกครั้งโดยระบุบุคคลให้ชัดเจน"
                    .into()
            }
            Plan::Clarify if t.rules.contains(&"context.no_people") => {
                "หมายถึงใครครับ ยังไม่มีชื่อให้เลือก กรุณาแนะนำบุคคลก่อน แล้วบอกความชอบอีกครั้งครับ".into()
            }
            Plan::Clarify if t.issues.contains(&ReferenceIssue::CompetingActors) => {
                "หมายถึงใครครับ ช่วยระบุบุคคลอีกครั้ง".into()
            }
            Plan::Clarify if t.partials.iter().any(|p| p.domain == Domain::Assistant) => {
                "ยังไม่แน่ใจว่าต้องการให้ตอบส่วนไหน กรุณาถามใหม่ให้ครบครับ".into()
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
            Plan::Clarify => "กรุณาบอกเจ้าของ สิ่งของ และจำนวนใหม่พร้อมลักษณนามในประโยคเดียวครับ".into(),
            Plan::Decline => "ยังไม่เข้าใจข้อความนี้".into(),
            Plan::Retry if t.status == Status::Incomplete => "ยังวิเคราะห์ไม่ครบ จึงไม่ได้บันทึกข้อมูล".into(),
            Plan::Retry => "บันทึกไม่สำเร็จ กรุณาลองใหม่".into(),
        }
    }
}
fn prepare(t: &Turn, s: &Session) -> (Plan, ProposedDelta) {
    let proposal = |change: Change| ProposedDelta {
        source: change
            .candidate()
            .and_then(|_| interpret::SelectedPath::capture(t)),
        identity: s.identity.clone(),
        base: s.revision,
        context: s.discourse.turn,
        change,
    };
    let Some(c) = &t.chosen else {
        if let Some(p) = &t.pending {
            let plan = if p.kind == Clarification::CountTarget {
                Plan::Clarify
            } else {
                Plan::Prompt(p.kind.clone())
            };
            return (plan, proposal(Change::Clear));
        }
        let plan = match t.status {
            Status::Incomplete => Plan::Retry,
            Status::Partial => match &t.partials[0].request {
                Request::Review(ClauseRelation::Withdrawal) => Plan::Withdrawn,
                Request::Review(_) => Plan::Clarify,
                Request::Supply(Role::Classifier) => Plan::NeedClassifier,
                request => Plan::AskMissing(request.clone()),
            },
            Status::Ambiguous => Plan::Clarify,
            _ if t.rules.contains(&"context.unknown_person")
                || t.rules.contains(&"context.outside_scope") =>
            {
                Plan::Unknown
            }
            _ if !t.issues.is_empty() => Plan::Clarify,
            _ => Plan::Decline,
        };
        return (plan, proposal(Change::Clear));
    };
    if matches!(c.frame, Frame::Target(_)) {
        return (Plan::Clarify, proposal(Change::Clear));
    }
    if matches!(c.frame, Frame::Explanation(_)) {
        return (Plan::Explain, proposal(Change::Clear));
    }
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
    if let Some(reason) = s.count_conflict(c) {
        return (
            Plan::Dispute,
            proposal(Change::Dispute {
                candidate: Box::new(c.clone()),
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
                candidate: Box::new(c.clone()),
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

    fn equal_counts(e: &Engine) -> Session {
        let mut s = Session::default();
        for raw in ["ผมมีแมวสองตัว", "มาลีมีแมวสองตัว", "ผมมีหมาสองตัว", "มาลีมีหมาสองตัว"]
        {
            assert_eq!(e.turn(&mut s, raw).plan, Plan::Recorded(2));
        }
        s
    }

    fn reject_dispute(e: &Engine, s: &mut Session, mut t: Turn, p: ProposedDelta) {
        let snapshot = |s: &Session| {
            s.memory()
                .map(|(k, v)| (k.clone(), v.current.clone(), v.previous.clone()))
                .collect::<Vec<_>>()
        };
        let before = snapshot(s);
        let topic = s.discourse.topic.clone();
        let focus = s.discourse.focus.clone();
        let revisions = (s.revision, s.discourse.turn);
        assert!(matches!(p.change, Change::Dispute { .. }));
        t.plan = Plan::Dispute;
        let result = e.finish(s, t, p);
        assert_eq!(result.plan, Plan::Retry);
        assert!(result.rules.contains(&"memory.rejected"));
        assert!(result.pending.is_none() && !result.response.contains("บันทึกแล้ว"));
        assert_eq!(result.count_before, result.count_after);
        assert_eq!((s.revision, s.discourse.turn), revisions);
        assert_eq!(s.discourse.focus, focus);
        assert_eq!(s.discourse.topic, topic);
        assert_eq!(snapshot(s), before);
    }

    #[test]
    fn dispute_cannot_suspend_another_owners_equal_report() {
        let e = Engine::default();
        let mut s = Session::default();
        e.turn(&mut s, "ผมมีแมวสองตัว");
        e.turn(&mut s, "มาลีมีแมวสองตัว");
        let t = e.analyze(&s, "ผมไม่มีแมวสองตัว");
        let mut p = prepare(&t, &s).1;
        let Change::Dispute { roles, .. } = &mut p.change else {
            panic!()
        };
        roles.owner = Entity::Person("malee".into());
        reject_dispute(&e, &mut s, t, p);
    }

    #[test]
    fn dispute_existing_zero_needs_no_new_mention_slot() {
        let e = Engine::default().with_memory_limits(1024, 1);
        let mut s = Session::default();
        e.turn(&mut s, "ผมไม่มีแมว");
        e.turn(&mut s, "ผมมีหมา");
        assert_eq!(s.discourse.unquantified.len(), 1);
        let t = e.turn(&mut s, "ผมมีแมว");
        assert_eq!(t.plan, Plan::Dispute);
        assert_eq!(
            t.count_after,
            Some(CountStatus::Disputed {
                turn: 3,
                reason: Conflict::Exists
            })
        );
    }

    #[test]
    fn dispute_rejects_equal_count_redirects() {
        let e = Engine::default();
        let mut accepted = vec![];
        for (owner, item) in [("malee", "cat"), ("speaker", "dog"), ("malee", "dog")] {
            let mut s = equal_counts(&e);
            let t = e.analyze(&s, "ผมไม่มีแมวสองตัว");
            let (plan, mut p) = prepare(&t, &s);
            assert_eq!(plan, Plan::Dispute);
            let Change::Dispute { roles, reason, .. } = &mut p.change else {
                panic!()
            };
            assert_eq!(roles.owner, Entity::Speaker);
            assert_eq!(roles.item, "cat");
            assert_eq!(*reason, Conflict::Denied(2));
            roles.owner = Entity::named(owner);
            roles.item = item.into();
            assert!(reason.contradicts(s.usable_fact(roles).unwrap().count));
            if s.validate(p).is_some() {
                accepted.push((owner, item));
            }
            assert_eq!((s.revision, s.discourse.turn), (4, 4));
        }
        assert!(accepted.is_empty(), "ยอมรับเป้าหมายผิด {accepted:?}");
    }

    #[test]
    fn dispute_reason_must_follow_the_utterance_even_for_zero() {
        let e = Engine::default();
        for (raw, replacement) in [
            ("ผมมีแมว", Conflict::Denied(0)),
            ("ผมไม่มีแมว0ตัว", Conflict::Exists),
        ] {
            let mut s = Session::default();
            e.turn(&mut s, "ผมไม่มีแมว");
            let t = e.analyze(&s, raw);
            let mut p = prepare(&t, &s).1;
            let Change::Dispute { roles, reason, .. } = &mut p.change else {
                panic!()
            };
            assert_ne!(*reason, replacement);
            *reason = replacement;
            assert!(reason.contradicts(s.usable_fact(roles).unwrap().count));
            reject_dispute(&e, &mut s, t, p);
        }
    }

    #[test]
    fn dispute_requires_intact_source_and_selected_meaning() {
        let e = Engine::default();
        for defect in 0..8 {
            let mut s = equal_counts(&e);
            let mut t = e.analyze(&s, "ผมไม่มีแมวสองตัว");
            let c = t.chosen.as_ref().unwrap();
            let number = c
                .edges
                .iter()
                .copied()
                .find(|&i| t.evidence[i].class == Class::Number)
                .unwrap();
            match defect {
                0 => t.evidence[number].span.end -= 3,
                1 => t.evidence[number].concept = "3".into(),
                2 => t.evidence[c.edges[1]].class = Class::Condition,
                3 => t.evidence[c.edges[0]].concept = "malee".into(),
                4 => t.evidence[*c.edges.last().unwrap()].concept = "book".into(),
                5 => t
                    .input
                    .replace_range(t.evidence[number].span.clone(), "สาม"),
                _ => {}
            }
            let mut p = prepare(&t, &s).1;
            match defect {
                6 => p.source = None,
                7 => p.source = prepare(&e.analyze(&s, "มาลีไม่มีแมวสองตัว"), &s).1.source,
                _ => {}
            }
            reject_dispute(&e, &mut s, t, p);
        }
    }

    #[test]
    fn dispute_candidate_must_match_roles_and_scope() {
        let e = Engine::default();
        for defect in 0..9 {
            let mut s = equal_counts(&e);
            let t = e.analyze(&s, "ผมไม่มีแมวสองตัว");
            let mut p = prepare(&t, &s).1;
            let Change::Dispute {
                candidate: c,
                roles,
                ..
            } = &mut p.change
            else {
                panic!()
            };
            let Frame::Possession(f) = &mut c.frame else {
                panic!()
            };
            match defect {
                0 => c.act = Act::AskWhether,
                1 => c.scope.clear(),
                2 => c.scope.insert(0, Operator::Temporal(Time::Past)),
                3 => f.quantity = Quantity::Exact(3),
                4 => f.classifier = Classifier("book".into()),
                5 => c.fact_turn = Some(2),
                6 => c.reference = Reference::ThirdPerson,
                7 => c.edges.swap(0, 3),
                _ => {
                    roles.owner = Entity::Person("malee".into());
                    f.roles = roles.clone();
                    c.fact_turn = Some(2);
                    assert_eq!(s.count_conflict(c), Some(Conflict::Denied(2)));
                }
            }
            reject_dispute(&e, &mut s, t, p);
        }
    }

    #[test]
    fn dispute_rejects_coordinated_owner_concept_and_target_changes() {
        let e = Engine::default();
        let mut failures = vec![];
        for raw in ["ผมไม่มีแมวสองตัว", "ผมมีแมวสามตัว", "ผมไม่ได้ชื่อ«นที»"]
        {
            let mut s = equal_counts(&e);
            e.turn(&mut s, "ผมชื่อ«นที»");
            e.turn(&mut s, "มาลีชื่อ«นที»");
            let mut t = e.analyze(&s, raw);
            // จำลองการแทนรหัส Owner และเป้าหมายพร้อมกัน โดย RAW ยังเป็นคำของผู้พูด
            let first = t.chosen.as_ref().unwrap().edges[0];
            assert_eq!(t.evidence[first].surface, "ผม");
            t.evidence[first].concept = "malee".into();
            let mut p = prepare(&t, &s).1;
            let other = Entity::Person("malee".into());
            match &mut p.change {
                Change::Dispute {
                    candidate, roles, ..
                }
                | Change::Report {
                    candidate, roles, ..
                } => {
                    roles.owner = other;
                    let Frame::Possession(f) = &mut candidate.frame else {
                        panic!()
                    };
                    f.roles = roles.clone();
                    candidate.fact_turn = Some(2);
                }
                Change::DenyName(c) => {
                    let Frame::Identity { actor, .. } = &mut c.frame else {
                        panic!()
                    };
                    *actor = other;
                    c.fact_turn = Some(6);
                }
                _ => panic!(),
            }
            if s.validate(p).is_some() {
                failures.push(raw);
            }
        }
        assert!(failures.is_empty(), "ยอมรับรหัสไม่ตรงกับ RAW {failures:?}");
    }

    #[test]
    fn dispute_replay_with_live_person_question() {
        let e = Engine::default();
        for ask in ["เหนื่อยมาก", "เขาชอบชา"] {
            let mut s = Session::default();
            for raw in ["ผมมีแมวสองตัว", "เพื่อนผมชื่อ«มาลีจริงดิ»", "น้องผมชื่อ«แก้ว»", ask]
            {
                e.turn(&mut s, raw);
            }
            let original = s.pending().unwrap().clone();
            assert!(original.asks_person());
            let raw = "ผมไม่มีแมวสองตัว";
            let p = prepare(&e.analyze(&s, raw), &s).1;
            assert!(matches!(p.change, Change::Dispute { .. }));
            s.discourse.pending = None;
            assert!(s.validate(p).is_none());
            s.discourse.pending = Some(original);
            let t = e.turn(&mut s, raw);
            assert_eq!(t.plan, Plan::Dispute);
            assert_eq!((t.revision_before, t.revision_after), (3, 4));
            assert_eq!((t.context_before, t.context_after), (4, 5));
            assert_eq!(s.pending().unwrap().kind, Clarification::DisputedCount);
            assert_eq!(e.turn(&mut s, "สามตัว").plan, Plan::Recorded(3));
        }
    }

    #[test]
    fn dispute_lifetime_with_identical_reports() {
        let e = Engine::default();
        let mut s = equal_counts(&e);
        let propose = |s: &Session| prepare(&e.analyze(s, "ผมไม่มีแมวสองตัว"), s).1;
        let mut other = equal_counts(&e);
        assert!(other.validate(propose(&s)).is_none());
        let old = propose(&s);
        s.reset();
        for raw in ["ผมมีแมวสองตัว", "มาลีมีแมวสองตัว", "ผมมีหมาสองตัว", "มาลีมีหมาสองตัว"]
        {
            e.turn(&mut s, raw);
        }
        assert!(s.validate(old).is_none());
        let stale = propose(&s);
        e.turn(&mut s, "มาลีมีหมากี่ตัว");
        assert!(s.validate(stale).is_none());
        let mut wrong_revision = propose(&s);
        wrong_revision.base -= 1;
        assert!(s.validate(wrong_revision).is_none());
        let replay = propose(&s);
        assert_eq!(e.turn(&mut s, "ผมไม่มีแมวสองตัว").plan, Plan::Dispute);
        assert!(s.validate(replay).is_none());
        assert_eq!((s.revision, s.discourse.turn), (5, 6));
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

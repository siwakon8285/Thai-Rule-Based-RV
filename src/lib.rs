mod interpret;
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Frame {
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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operator {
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
pub struct Candidate {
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
    Greet,
    Acknowledge,
    Welcome,
    Inform(Attribute),
    Reflect(String),
    Recorded(u32),
    Recall(u32),
    Matches(bool),
    Unknown,
    Conditional,
    NeedClassifier,
    Clarify,
    Decline,
    Retry,
}
#[derive(Debug, PartialEq, Eq)]
pub enum Source {
    UserReported,
}
#[derive(Debug)]
pub struct Fact {
    pub turn: u64,
    pub count: u32,
    pub classifier: Classifier,
    pub source: Source,
}
#[derive(Default)]
pub struct Session {
    identity: Arc<()>,
    revision: u64,
    facts: BTreeMap<Roles, Fact>,
    discourse: Discourse,
    people: BTreeSet<Entity>,
}
#[derive(Default)]
struct Discourse {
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
    pub fn fact(&self, owner: &str, item: &str) -> Option<&Fact> {
        self.facts.get(&Roles {
            owner: Entity::named(owner),
            item: item.into(),
        })
    }
    fn validate(&mut self, p: ProposedDelta) -> Option<ValidatedDelta<'_>> {
        if !Arc::ptr_eq(&self.identity, &p.identity)
            || p.base != self.revision
            || p.context != self.discourse.turn
            || self.discourse.turn == u64::MAX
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
                        .facts
                        .get(roles)
                        .is_some_and(|old| old.classifier == fact.classifier))
            {
                return None;
            }
        }
        Some(ValidatedDelta {
            session: self,
            proposal: p,
        })
    }
}
enum Change {
    Clear,
    Focus(Roles),
    Report { roles: Roles, act: Act, fact: Fact },
}
struct ProposedDelta {
    identity: Arc<()>,
    base: u64,
    context: u64,
    change: Change,
}
struct ValidatedDelta<'a> {
    session: &'a mut Session,
    proposal: ProposedDelta,
}
impl ValidatedDelta<'_> {
    fn commit(self) {
        let s = self.session;
        s.discourse.turn += 1;
        s.discourse.focus = match self.proposal.change {
            Change::Clear => None,
            Change::Focus(key) => Some(key),
            Change::Report { roles, fact, .. } => {
                if roles.owner != Entity::Speaker {
                    s.people.insert(roles.owner.clone());
                }
                s.facts.insert(roles.clone(), fact);
                s.revision += 1;
                Some(roles)
            }
        };
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReferenceIssue {
    MissingFocus,
    NoAntecedent,
    TopicChanged,
    MissingFact,
    WrongClassifier,
}
#[derive(Debug)]
pub struct Turn {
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
    pub revision_before: u64,
    pub revision_after: u64,
}
const ASSISTANT_NAME: &str = "Thai-Rule-Based-RV";
const CAPABILITIES: &str =
    "ผมทักทาย บอกชื่อและความสามารถของผม และช่วยจำ ทวน หรือแก้จำนวนสิ่งของที่คุณบอกในบทสนทนานี้ได้ครับ";

pub struct Engine {
    lex: Lexicon,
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
        Ok(Self {
            lex: Lexicon::load(extra)?,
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
    pub fn with_budget(mut self, budget: usize) -> Self {
        self.budget = budget;
        self
    }
    fn analyze(&self, s: &Session, input: &str) -> Turn {
        let mut t = Turn {
            context_before: s.discourse.turn,
            context_after: s.discourse.turn,
            focus_before: s.discourse.focus.clone(),
            focus_after: None,
            issues: vec![],
            input: input.into(),
            evidence: vec![],
            candidates: vec![],
            chosen: None,
            status: Status::Unsupported,
            plan: Plan::Decline,
            response: String::new(),
            rules: vec![],
            scan_steps: 0,
            scan_budget: self.scan_budget,
            edge_budget: self.edge_budget,
            steps: 0,
            budget: self.budget,
            revision_before: s.revision,
            revision_after: s.revision,
        };
        if input.len() > 1024 {
            t.status = Status::Incomplete;
            t.rules.push("limit.input_bytes");
        } else if let Err(limit) = self.lex.scan(input, &mut t) {
            t.status = Status::Incomplete;
            t.rules.push(limit);
        } else {
            interpret::resolve(&mut t, s);
        }
        t
    }

    pub fn turn(&self, s: &mut Session, input: &str) -> Turn {
        let mut t = self.analyze(s, input);
        let (plan, delta) = prepare(&t, s);
        t.plan = plan;
        t.response = self.realize(&t);
        if let Some(validated) = s.validate(delta) {
            validated.commit();
            t.rules.push(match t.plan {
                Plan::Recorded(_) if t.chosen.as_ref().is_some_and(|c| c.act == Act::Correct) => {
                    "memory.correction"
                }
                Plan::Recorded(_) => "memory.user_report",
                Plan::Recall(_) | Plan::Matches(_) | Plan::Unknown => "memory.question_only",
                Plan::Conditional => "memory.hypothesis",
                Plan::Greet
                | Plan::Acknowledge
                | Plan::Welcome
                | Plan::Inform(_)
                | Plan::Reflect(_) => "memory.conversation_only",
                Plan::Retry => "memory.incomplete",
                Plan::NeedClassifier => "memory.partial",
                Plan::Clarify if t.status == Status::Ambiguous => "memory.ambiguous",
                Plan::Clarify => "memory.unresolved",
                Plan::Decline => "memory.unsupported",
            });
        } else {
            t.plan = Plan::Retry;
            t.rules.push("memory.rejected");
            t.response = self.realize(&t);
        }
        t.context_after = s.discourse.turn;
        t.focus_after = s.discourse.focus.clone();
        t.revision_after = s.revision;
        t
    }
    fn realize(&self, t: &Turn) -> String {
        let report = |n: u32| {
            let frame = t
                .chosen
                .as_ref()
                .and_then(|c| c.frame.possession())
                .expect("ต้องระบุเป้าหมายได้ก่อนตอบจำนวน");
            let owner = match &frame.roles.owner {
                Entity::Speaker => "คุณ",
                Entity::Person(id) => self.lex.label(Class::Owner, id),
            };
            let item = self.lex.label(Class::Noun, &frame.roles.item);
            let unit = self.lex.label(Class::Classifier, &frame.classifier.0);
            if n == 0 {
                format!("{owner}ไม่มี{item} (0 {unit})")
            } else {
                format!("{owner}มี{item} {n} {unit}")
            }
        };
        match t.plan {
            Plan::Greet => "สวัสดีครับ".into(),
            Plan::Welcome => "ยินดีครับ".into(),
            Plan::Acknowledge => "รับทราบครับ".into(),
            Plan::Inform(Attribute::Name) => format!("ผมชื่อ {ASSISTANT_NAME} ครับ"),
            Plan::Inform(Attribute::Capabilities) => CAPABILITIES.into(),
            Plan::Reflect(ref id) => format!(
                "คุณรู้สึก{} อยากเล่าเพิ่มเติมไหมครับ",
                self.lex.label(Class::State, id)
            ),
            Plan::Recorded(n) => format!("บันทึกแล้วว่า{}", report(n)),
            Plan::Recall(n) => format!("ตามที่คุณบอก {}", report(n)),
            Plan::Matches(true) => "ใช่ ตามข้อมูลที่คุณบอก".into(),
            Plan::Matches(false) => "ไม่ตรงกับข้อมูลที่คุณบอก".into(),
            Plan::Unknown => "ยังไม่มีข้อมูลจำนวนนี้".into(),
            Plan::Conditional => "เข้าใจว่าเป็นเรื่องสมมติ จึงยังไม่บันทึก".into(),
            Plan::NeedClassifier => "กรุณาระบุลักษณนามด้วย".into(),
            Plan::Clarify
                if t.candidates
                    .iter()
                    .any(|c| !matches!(c.frame, Frame::Possession(_))) =>
            {
                "ข้อความนี้ตีความได้หลายแบบ ช่วยอธิบายเพิ่มเติมได้ไหมครับ".into()
            }
            Plan::Clarify
                if t.candidates.iter().any(|c| c.act == Act::AskWhether)
                    && t.candidates
                        .iter()
                        .any(|c| matches!(c.act, Act::Assert | Act::Correct)) =>
            {
                "ต้องการถามยืนยันหรือแจ้งจำนวนใหม่ครับ ยังไม่ได้บันทึก กรุณาระบุเจ้าของและสิ่งของอีกครั้ง".into()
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
        identity: s.identity.clone(),
        base: s.revision,
        context: s.discourse.turn,
        change,
    };
    let Some(c) = &t.chosen else {
        let plan = match t.status {
            Status::Incomplete => Plan::Retry,
            Status::Partial => Plan::NeedClassifier,
            Status::Ambiguous => Plan::Clarify,
            _ if !t.issues.is_empty() => Plan::Clarify,
            _ => Plan::Decline,
        };
        return (plan, proposal(Change::Clear));
    };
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
            ) => Plan::Reflect(condition.clone()),
            _ => Plan::Decline,
        };
        return (plan, proposal(Change::Clear));
    };
    let known = s.facts.get(&f.roles).map(|x| x.count);
    let (plan, change) = match (&c.act, &f.quantity) {
        (Act::Assert | Act::Correct, Quantity::Exact(n)) => (
            Plan::Recorded(*n),
            Change::Report {
                roles: f.roles.clone(),
                act: c.act,
                fact: Fact {
                    count: *n,
                    classifier: f.classifier.clone(),
                    source: Source::UserReported,
                    turn: s.discourse.turn.saturating_add(1),
                },
            },
        ),
        (Act::Hypothesis, _) => (Plan::Conditional, Change::Clear),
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

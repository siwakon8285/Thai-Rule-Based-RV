mod grounding;
pub use grounding::*;
mod knowledge;
pub use knowledge::{Concept, SemanticType};
mod reasoning;
pub use reasoning::*;
mod anchors;
pub use anchors::*;
mod interpret;
pub use interpret::ConceptRelation;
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

#[cfg(test)]
mod rp_provenance_tests {
    use super::display_raw;

    #[test]
    fn display_raw_replaces_controls_and_bidi_without_normalizing_thai() {
        assert_eq!(display_raw("ไทยฯ,\u{202e}ABC\u{200b}"), "ไทยฯ,�ABC�");
        assert_eq!(display_raw("ชื่อ«แฝง»"), "ชื่อ�แฝง�");
    }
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
    Understanding,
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
pub struct Location {
    pub place: String,
    pub associate: Entity,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CareContext {
    Individual(Entity),
    Household(Location),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Frame {
    EnvironmentalState {
        location: Location,
        condition: String,
    },
    NaturalEvent {
        location: Option<Location>,
        phenomenon: String,
        predicate: String,
    },
    Caretaking {
        context: CareContext,
        activity: String,
        theme: String,
        quantity: Quantity,
        classifier: Option<Classifier>,
    },
    Target(Roles),
    Explanation(Option<u32>),
    Reason(Inquiry),
    People(Predicate),
    Inquiry {
        actor: Entity,
        activities_only: bool,
    },
    Identity {
        actor: Entity,
        label: Option<String>,
        former: bool,
    },
    // ผลอ่านใน Turn เท่านั้น Content เดิมเก็บส่วนเติมเต็มได้เพียงหนึ่งค่า
    Transfer {
        predicate: String,
        giver: Entity,
        recipient: Entity,
        theme: String,
        quantity: Quantity,
        classifier: Option<Classifier>,
    },
    MotionActivity {
        actor: Entity,
        motion: String,
        activity: String,
        destination: String,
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
    StateInquiry {
        experiencer: Entity,
    },
    State {
        experiencer: Entity,
        condition: String,
    },
}
impl Frame {
    fn setting(&self) -> bool {
        matches!(
            self,
            Self::EnvironmentalState { .. } | Self::NaturalEvent { .. } | Self::Caretaking { .. }
        )
    }
    fn turn_only(&self) -> bool {
        self.setting() || matches!(self, Self::MotionActivity { .. } | Self::Transfer { .. })
    }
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
    Attenuated,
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
    Supporting,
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
    PreviousName,
    NoPreviousName,
    PreviousNameDisputed,
    NameDenied,
    Greet,
    Acknowledge,
    Welcome,
    Inform(Attribute),
    Reflect(String),
    Describe,
    Existence,
    Mentioned,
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
    published_name: Option<grounding::NameOffer>,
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
        if let Change::Focus {
            candidate: c,
            roles,
        } = &p.change
        {
            let f = c.frame.possession()?;
            if &f.roles != roles
                || !c.uses_current_count()
                || !matches!(
                    (c.act, &f.quantity),
                    (Act::AskCount, Quantity::Requested) | (Act::AskWhether, Quantity::Exact(_))
                )
                || self.count(roles).is_some() && self.usable_fact(roles).is_none()
                || self.usable_fact(roles).map(|fact| fact.turn) != c.fact_turn
            {
                return None;
            }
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
#[derive(Debug)]
enum Change {
    Mention(Box<Candidate>),
    Keep,
    Semantic(Box<Candidate>),
    DenyName(Box<Candidate>),
    Clear,
    Focus {
        candidate: Box<Candidate>,
        roles: Roles,
    },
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
            | Self::Focus { candidate, .. }
            | Self::Mention(candidate)
            | Self::Semantic(candidate)
            | Self::DenyName(candidate) => Some(candidate),
            Self::Keep | Self::Clear => None,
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
// ใช้เฉพาะตอนเรียบเรียงคำตอบ ไม่ให้สิทธิ์เขียนหรือเผยแพร่คำถาม
#[derive(Clone, Copy)]
enum ReportEvidence {
    Activity { repeated: bool },
    Count { repeated: bool },
    Other,
}

const GIVER_PREFIX: &str = "ผู้ให้คือ";
const RECIPIENT_PREFIX: &str = "ผู้รับคือ";
const THEME_PREFIX: &str = "สิ่งของคือ";
const PEOPLE_SEPARATOR: &str = " และ ";
const REPORT_PERSON: &str = "คนที่คุณพูดถึงในรอบที่";
const NAMED_PERSON: &str = "คนที่คุณแจ้งชื่อในรอบที่";
const INTRO_TURN: &str = "แนะนำรอบที่";

// กำกับขอบเฉพาะข้อมูลชื่อก่อนประกอบประโยค ไม่ตีความเครื่องหมายในชื่อเป็นโครงสร้าง
fn display_name(name: &str) -> std::borrow::Cow<'_, str> {
    bounded_name(name, false)
}

fn bounded_name(name: &str, ambiguous: bool) -> std::borrow::Cow<'_, str> {
    let structural = [
        GIVER_PREFIX,
        RECIPIENT_PREFIX,
        THEME_PREFIX,
        PEOPLE_SEPARATOR.trim(),
        REPORT_PERSON,
        NAMED_PERSON,
        INTRO_TURN,
    ];
    if !ambiguous
        && !name.chars().any(hidden)
        && !name.contains("[U+")
        && name.trim() == name
        && !name.contains(['«', '»'])
        && !structural.iter().any(|part| name.contains(part))
    {
        return name.into();
    }
    let mut text = String::from("«");
    for ch in name.chars() {
        if hidden(ch) || (ch == '[' && name.contains("[U+")) {
            text.push_str(&format!("[U+{:04X}]", ch as u32));
            continue;
        }
        if matches!(ch, '«' | '»') {
            text.push(ch);
        }
        text.push(ch);
    }
    text.push('»');
    text.into()
}

// เทียบคำเรียกก่อนกำกับขอบ เพื่อคงการตรวจชื่อชนคำอธิบายของระบบ
enum PersonText<'a> {
    Label(&'a str),
    Description(String),
}

impl PersonText<'_> {
    fn raw(&self) -> &str {
        match self {
            Self::Label(name) => name,
            Self::Description(text) => text,
        }
    }
}

// ช่องที่มีป้ายบทหรือข้อความคงที่ทั้งสองข้างไม่รับเวลาหรือภาคแสดงเพิ่ม
#[derive(Clone, Copy)]
enum NameSlot<'a> {
    Fixed,
    // ส่งเฉพาะเวลาและภาคแสดงที่ติดกับชื่อนี้จริง ค่าว่างหมายถึงไม่มีรอยต่อนั้น
    Predicate(&'a str, &'a str),
}

// ทุกกลุ่มแข่งขันกับชื่อทั้งป้าย แต่ตำแหน่งที่แบ่งชื่อบางส่วนได้ต่างกัน
#[derive(Clone, Copy, PartialEq, Eq)]
enum ScopePosition {
    Clause,    // นำอนุประโยคได้ รวมหลังคำเชื่อมรายการ
    Time,      // นำอนุประโยคได้ และอาจต่อกับเวลาเดิมเป็นคำที่ยาวขึ้น
    Predicate, // อยู่ระหว่างประธานกับภาคแสดง
    WholeOnly, // ระดับท้ายภาคแสดงไม่กินขอบชื่อบางส่วน
}

fn scope_position(class: Class) -> Option<ScopePosition> {
    match class {
        Class::Condition | Class::Uncertainty => Some(ScopePosition::Clause),
        Class::Time => Some(ScopePosition::Time),
        Class::Negation | Class::Operator | Class::Modal | Class::Changed | Class::Feel => {
            Some(ScopePosition::Predicate)
        }
        Class::Degree | Class::EventDegree => Some(ScopePosition::WholeOnly),
        _ => None,
    }
}

// รูปเวลาที่ผู้อ่านอาจแยกออกจากชื่อ ใช้เฉพาะขาออก ไม่เพิ่มทางอ่านใน Lexicon
// ขยายคู่ที่เข้ากันได้ตอนคอมไพล์ ไม่สร้างผลคูณหรือจัดสรรข้อความในแต่ละ Turn
macro_rules! temporal_row {
    ($prefix:literal, [$($suffix:literal),+]) => {
        &[ $(concat!($prefix, $suffix)),+ ] as &[&str]
    };
}

macro_rules! temporal_groups {
    ($([$($prefix:literal),+] => $tails:tt;)+) => {
        &[ $($(temporal_row!($prefix, $tails)),+,)+ ]
    };
}

fn response_times() -> impl Iterator<Item = &'static str> {
    const GROUPS: &[&[&str]] = include!("../resources/response_times.in");
    [Time::Past, Time::Today, Time::Present, Time::Future]
        .into_iter()
        .map(memory::query_time)
        .map(str::trim)
        .filter(|word| !word.is_empty())
        .chain(GROUPS.iter().flat_map(|row| row.iter().copied()))
}

impl NameSlot<'_> {
    // ตำแหน่งในรายการกำหนดเพียงส่วนที่ติดกัน ไม่เปลี่ยนความเสี่ยงในตัวป้าย
    fn member(self, index: usize, len: usize) -> Self {
        match self {
            Self::Fixed => Self::Fixed,
            Self::Predicate(when, right) => Self::Predicate(
                if index == 0 { when } else { "" },
                if index + 1 == len { right } else { "" },
            ),
        }
    }

    fn render<'a>(self, lex: &Lexicon, name: &'a str) -> std::borrow::Cow<'a, str> {
        bounded_name(name, self.ambiguous(lex, name))
    }

    fn ambiguous(self, lex: &Lexicon, name: &str) -> bool {
        // ประธานอาจละได้ จึงตรวจการเสียป้ายทั้งคำก่อนพิจารณา
        // การเลื่อนขอบบางส่วน แม้เป็นคนกลางรายการหรืออยู่หลังป้ายบท
        let opens_clause =
            |word: &str| matches!(self, Self::Predicate(..)) && name.starts_with(word);
        if RESPONSE_PREFIXES.contains(&name)
            || response_times().any(|word| word == name || opens_clause(word))
        {
            return true;
        }
        // ใช้งบแสดงผลเดียวกันทั้งการเดิน Trie และตรวจรอยต่อ ไม่ใช้งบค้นตัวตน
        const EDGE_WORK: usize = 65_536;
        let mut budget = EDGE_WORK;
        // ตรวจคำเปิดอนุประโยคก่อนตัดคนกลางรายการออกจากการตรวจขอบกลุ่ม
        let risk = lex.matches_response_prefix(name, &mut budget, |row| {
            scope_position(row.class).is_some_and(|position| {
                row.surface == name
                    || (matches!(position, ScopePosition::Clause | ScopePosition::Time)
                        && opens_clause(&row.surface))
            })
        });
        if risk != Some(false) {
            return true;
        }
        let Self::Predicate(when, right) = self else {
            return false;
        };
        if when.is_empty() && right.is_empty() {
            return false;
        }
        // เช่น เมื่อวาน + นี้ฟ้า มีทางอ่านเป็น เมื่อวานนี้ + ฟ้า
        let extends_time = |word: &str| {
            !when.is_empty()
                && word
                    .strip_prefix(when)
                    .is_some_and(|extra| !extra.is_empty() && name.starts_with(extra))
        };
        let crosses = |word: &str| {
            !right.is_empty()
                && word
                    .char_indices()
                    .skip(1)
                    .take_while(|(i, _)| *i <= name.len())
                    .any(|(i, _)| name.ends_with(&word[..i]) && right.starts_with(&word[i..]))
        };
        let right_edge = |word: &str| !right.is_empty() && (name.ends_with(word) || crosses(word));
        if response_times().any(|word| extends_time(word) || right_edge(word)) {
            return true;
        }
        if RESPONSE_PREFIXES.iter().any(|&part| right_edge(part)) {
            return true;
        }
        // จำกัดการตรวจรูปทรัพยากรแยกจากงบค้นตัวตน ถ้าไม่ครบให้กำกับขอบ
        // กริยาที่ต้องมีส่วนเติมเต็มจะเลื่อนขอบทั้งคำได้เมื่อส่วนต่อเข้ากัน
        let (mut motion, mut destination, mut action, mut object) = (false, false, false, false);
        for row in lex.response_words() {
            let word = row.surface.as_str();
            let Some(rest) = budget.checked_sub(word.len() + 1) else {
                return true;
            };
            budget = rest;
            if !right.is_empty() {
                let ends = || name.ends_with(word);
                match row.class {
                    Class::Motion => motion |= ends(),
                    Class::Activity | Class::Place => destination |= right.starts_with(word),
                    Class::Transitive => action |= ends(),
                    Class::Object => object |= right.starts_with(word),
                    _ => {}
                }
            }
            if let Some(position) = scope_position(row.class) {
                if (position == ScopePosition::Time && extends_time(word))
                    || (position != ScopePosition::WholeOnly && right_edge(word))
                {
                    return true;
                }
                continue;
            }
            match row.class {
                Class::State
                | Class::Activity
                | Class::Motion
                | Class::Transitive
                | Class::Verb
                | Class::Natural
                | Class::Phenomenon
                | Class::Care
                | Class::Object
                | Class::Noun
                    if crosses(word) =>
                {
                    return true;
                }
                _ => {}
            }
        }
        (motion && destination) || (action && object)
    }
}

const NEGATIVE: &str = "ไม่";
const DENIAL: &str = "ไม่ได้";
const ATTENUATED: &str = "ไม่ค่อย";
const SOFTENER: &str = "ค่อย";
const FEEL: &str = "รู้สึก";
const OBLIGATION: &str = "ต้อง";
const DESIRE: &str = "อยาก";
const PREFER: &str = "ชอบ";
const INTEND: &str = "ตั้งใจ";
const POSSIBLE: &str = "อาจ";
const PROSPECTIVE: &str = "จะ";
const CONDITIONAL: &str = "ถ้า";
const RESPONSE_PREFIXES: &[&str] = &[
    NEGATIVE,
    DENIAL,
    ATTENUATED,
    SOFTENER,
    FEEL,
    OBLIGATION,
    DESIRE,
    PREFER,
    INTEND,
    POSSIBLE,
    PROSPECTIVE,
    CONDITIONAL,
];

// ยืมหลักฐานเฉพาะระหว่างตรวจผ่านกับ commit ไม่มีสิทธิ์เลือกหรือเขียนข้อมูล
struct RealizationView<'a> {
    remaining: std::cell::Cell<usize>,
    engine: &'a Engine,
    turn: &'a Turn,
    snapshot: Option<&'a Session>,
}

impl<'a> RealizationView<'a> {
    fn new(engine: &'a Engine, turn: &'a Turn, snapshot: Option<&'a Session>) -> Self {
        Self {
            engine,
            turn,
            snapshot,
            remaining: std::cell::Cell::new(turn.memory_budget.saturating_sub(turn.memory_steps)),
        }
    }

    fn current_label(&self, entry: &'a Entry) -> Option<&'a str> {
        let Value::Report(Report {
            datum: Datum::Label(name),
            status: UseStatus::Usable,
            source: Source::UserReported,
            turn,
            ..
        }) = &entry.current
        else {
            return None;
        };
        (0 < *turn && *turn <= self.snapshot?.discourse.turn).then_some(name)
    }

    fn verified_name(&self, person: &Entity, entry: &'a Entry) -> Option<&'a str> {
        let name = self.current_label(entry)?;
        self.safe_reference(person, name, false).then_some(name)
    }

    // ใช้เฉพาะงบที่เหลือร่วมกันทั้งคำตอบ ไม่แก้ Turn หรือเลือกบุคคลใหม่
    fn spend(&self, n: usize) -> Result<(), &'static str> {
        self.remaining
            .set(self.remaining.get().checked_sub(n).ok_or("limit.memory")?);
        Ok(())
    }

    fn safe_reference(&self, person: &Entity, name: &str, grouped: bool) -> bool {
        let Some(s) = self.snapshot else { return false };
        let unique = self
            .turn
            .identity_context
            .unique_label(person, name)
            .unwrap_or_else(|| {
                self.spend(s.facts.len()).is_ok()
                    && !s.memory().any(|(k, v)| {
                        matches!(k, Key::Semantic(p, Predicate::Identity, Time::Present)
                    if p != person && self.current_label(v) == Some(name))
                    })
            });
        if !unique {
            return false;
        }
        let mut safe = true;
        let complete = self.engine.lex.visit_exact(
            name,
            || self.spend(1),
            |word| match word.class {
                Class::Address | Class::Pronoun | Class::Who => safe = false,
                Class::Relation if grouped => safe = false,
                Class::Owner => {
                    let owner = Entity::named(&word.concept);
                    if &owner != person
                        && (owner == Entity::Speaker
                            || self.spend(1).is_err()
                            || s.excluded_owner_label(&owner, name).is_none())
                    {
                        safe = false;
                    }
                }
                _ => {}
            },
        );
        complete.is_ok() && safe
    }

    fn identity(&self, person: &Entity) -> Option<&'a Entry> {
        self.snapshot?.facts.get(&Key::Semantic(
            person.clone(),
            Predicate::Identity,
            Time::Present,
        ))
    }

    fn short_reference(&self, person: &'a Entity, grouped: bool) -> Option<&'a str> {
        if *person == Entity::Speaker {
            return Some("คุณ");
        }
        let name = match self.identity(person) {
            Some(entry) => self.current_label(entry)?,
            None if matches!(person, Entity::Related(..)) => return None,
            None if self.snapshot.is_none() && !grouped => {
                return Some(self.engine.entity_label(person));
            }
            None => self.engine.entity_label(person),
        };
        self.safe_reference(person, name, grouped).then_some(name)
    }

    fn person_label(&self, person: &'a Entity) -> &'a str {
        self.short_reference(person, false)
            .unwrap_or_else(|| match person {
                Entity::Related(..) => self.engine.entity_label(person),
                _ => "บุคคลนี้",
            })
    }

    fn at_slot(&self, person: &'a Entity, slot: NameSlot<'_>) -> std::borrow::Cow<'a, str> {
        let name = self.person_label(person);
        slot.render(&self.engine.lex, name)
    }

    // ผูกคำเรียกกับหลักฐานของคนเดิมเท่านั้น ตรวจซ้ำหลังประกอบคำขยายด้วย
    fn references(
        &self,
        people: &[(&'a Entity, Option<&Report>)],
        slot: NameSlot<'_>,
    ) -> Option<Vec<String>> {
        // หากชื่อจริงชนกับข้อความขยาย ให้ใช้หลักฐานทุกรายโดยไม่ค้นชื่อซ้ำ
        for expanded in [false, true] {
            let labels = people
                .iter()
                .map(|&(person, report)| {
                    let related_report = report.is_some() && matches!(person, Entity::Related(..));
                    if !expanded && !related_report {
                        if people.len() == 1 {
                            return Some(PersonText::Label(self.person_label(person)));
                        }
                        if let Some(name) = self.short_reference(person, true) {
                            return Some(PersonText::Label(name));
                        }
                    }
                    match person {
                        Entity::Related(_, turn) => Some(PersonText::Description(format!(
                            "{}ของคุณ ({INTRO_TURN} {turn})",
                            self.engine.entity_label(person)
                        ))),
                        Entity::Person(_) => {
                            if let Some(r) = report {
                                return Some(PersonText::Description(format!(
                                    "{REPORT_PERSON} {}",
                                    r.turn
                                )));
                            }
                            let entry = self.identity(person)?;
                            self.current_label(entry)?;
                            let Value::Report(r) = &entry.current else {
                                return None;
                            };
                            Some(PersonText::Description(format!(
                                "{NAMED_PERSON} {}",
                                r.turn
                            )))
                        }
                        Entity::Speaker => Some(PersonText::Label("คุณ")),
                    }
                })
                .collect::<Option<Vec<_>>>()?;
            let mut seen = std::collections::BTreeSet::new();
            if labels.iter().all(|label| seen.insert(label.raw())) {
                return Some(
                    labels
                        .into_iter()
                        .enumerate()
                        .map(|(i, label)| match label {
                            PersonText::Label(name) => slot
                                .member(i, people.len())
                                .render(&self.engine.lex, name)
                                .into_owned(),
                            PersonText::Description(text) => text,
                        })
                        .collect(),
                );
            }
        }
        None
    }

    // อ่านบุคคลจากบทของกรอบที่เลือกแล้ว คงรูปคำเดิมสำหรับช่องอื่น
    fn role_text(
        &self,
        c: &'a Candidate,
        role: Role,
        slot: NameSlot<'_>,
    ) -> std::borrow::Cow<'a, str> {
        let Some(anchor) = c.anchors.iter().find(|a| a.role == role) else {
            return "".into();
        };
        let person = match (&c.frame, role) {
            (
                Frame::EnvironmentalState { location, .. }
                | Frame::NaturalEvent {
                    location: Some(location),
                    ..
                }
                | Frame::Caretaking {
                    context: CareContext::Household(location),
                    ..
                },
                Role::Associate,
            ) => &location.associate,
            (
                Frame::Caretaking {
                    context: CareContext::Individual(who),
                    ..
                },
                Role::Caretaker,
            ) => who,
            _ => return self.turn.evidence[anchor.edge].surface.as_str().into(),
        };
        self.at_slot(person, slot)
    }

    // ใช้เฉพาะคู่ทางเต็มที่ต่างกันตรงขอบชื่อและเวลา แต่มีภาคแสดงชุดเดียวกัน
    fn temporal_clarification(&self) -> Option<String> {
        let t = self.turn;
        if t.status != Status::Ambiguous
            || t.pending_before.is_some()
            || t.clarification_sources.producers != [ClarificationSource::OwnerConflict]
            || t.issues != [ReferenceIssue::CompetingActors]
        {
            return None;
        }
        let [path] = t.predicate_readings.as_slice() else {
            return None;
        };
        let [c] = t.candidates.as_slice() else {
            return None;
        };
        let Frame::StateInquiry { experiencer } = &c.frame else {
            return None;
        };
        let [time, short, tail @ ..] = path.edges.as_slice() else {
            return None;
        };
        let [long, suffix @ ..] = c.edges.as_slice() else {
            return None;
        };
        if path.subject != *short
            || !matches!(path.scope.as_slice(), [Operator::Temporal(_)])
            || !c.scope.is_empty()
            || tail != suffix
            || !matches!(tail, [_, _])
            || c.decision != Decision::RejectedAmbiguous
            || !c.alternatives.is_empty()
        {
            return None;
        }
        let word = |i: usize| t.evidence.get(i);
        let (when, name, full) = (word(*time)?, word(*short)?, word(*long)?);
        if when.class != Class::Time
            || name.class != Class::Owner
            || full.class != Class::Label
            || word(tail[0])?.class != Class::Feel
            || !matches!(word(tail[1])?.class, Class::How | Class::What)
            || when.span.start != full.span.start
            || name.span.end != full.span.end
            || when.span.end > name.span.start
            || full.surface.len() > 128
            || t.input.len() + "«»".len() > 1024
            || t.input.get(full.span.clone())? != full.surface
            || t.input.get(name.span.clone())? != name.surface
            || t.input.get(when.span.clone())? != when.surface
        {
            return None;
        }
        let s = self.snapshot?;
        let [a, b] = t.identity_readings.as_slice() else {
            return None;
        };
        let (small, big) = if a.edge == *short { (a, b) } else { (b, a) };
        if small.edge != *short
            || small.authorized
            || big.edge != *long
            || !big.authorized
            || &big.person != experiencer
            || small.person == big.person
            || self.verified_name(&small.person, self.identity(&small.person)?)? != name.surface
            || self.verified_name(experiencer, self.identity(experiencer)?)? != full.surface
            || s.discourse.turn != t.context_before
        {
            return None;
        }
        let prefix = display_raw(t.input.get(..name.span.start)?);
        let end = display_raw(t.input.get(name.span.end..)?);
        let start = display_raw(t.input.get(..full.span.start)?);
        Some(format!(
            "“{}” เป็นคำบอกเวลาหรือเป็นส่วนหนึ่งของชื่อครับ ลองถามว่า “{prefix}«{}»{end}” หรือ “{start}«{}»{end}”",
            display_raw(&when.surface),
            display_raw(&name.surface),
            display_raw(&full.surface)
        ))
    }
}

impl Session {
    fn same_count(&self, roles: &Roles, fact: &Fact) -> bool {
        self.usable_fact(roles)
            .is_some_and(|old| old.count == fact.count && old.classifier == fact.classifier)
    }
}

impl ValidatedDelta<'_> {
    // ถือสิทธิ์ยืม Session จนถึง commit จึงตรวจค่าซ้ำได้จากสถานะเดียวกัน
    fn report_evidence(&self) -> ReportEvidence {
        match &self.change {
            Change::Report { roles, fact, .. } => ReportEvidence::Count {
                repeated: self.session.same_count(roles, fact),
            },
            Change::Semantic(c)
                if c.act == Act::Assert
                    && let Some(key @ Key::Semantic(_, Predicate::Event(_), _)) =
                        c.semantic_key()
                    && let Some(datum) = c.datum() =>
            {
                ReportEvidence::Activity {
                    repeated: self
                        .session
                        .same_report(&key, &datum, &c.scope, &UseStatus::Usable),
                }
            }
            _ => ReportEvidence::Other,
        }
    }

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
            Change::Focus { roles: key, .. } => {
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
                if !s.same_count(&roles, &fact) {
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
    // ขอบใน lattice ของชื่อเดิมและตัวดำเนินการที่แข่งขัน ไม่มีสิทธิ์ระบุบุคคล
    ActorBoundary {
        actor: usize,
        operator: usize,
        structural: bool,
    },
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
pub struct PredicateReading {
    pub subject: usize,
    pub edges: Vec<usize>,
    pub scope: Vec<Operator>,
}
/// ทางแยกคำที่ยืนยันความหมายของทางคำรวม โดยไม่มีสิทธิ์เขียนแทน
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decomposition {
    pub compound_edges: Vec<usize>,
    pub reading: Candidate,
}

#[derive(Debug)]
pub struct Turn {
    sc1_explanation: Option<Explanation>,
    sc1_scope: bool,
    pub decompositions: Vec<Decomposition>,
    selection: Option<Arc<interpret::Selection>>,
    name_offer: Option<grounding::NameOffer>,
    referential_input: Option<Arc<interpret::ReferentialInput>>,
    lex: Arc<Lexicon>,
    pub proof_source: Option<(u64, u64)>,
    pub clauses: Vec<[ClauseEvidence; 2]>,
    pub pending: Option<Pending>,
    pub pending_before: Option<Pending>,
    pub referent_intents: Vec<ReferentReading>,
    identity_context: grounding::IdentityContext,
    pub identity_readings: Vec<IdentityReading>,
    pub predicate_readings: Vec<PredicateReading>,
    clarification_sources: ClarificationSources,
    offers: Vec<(Clarification, Vec<usize>)>,
    pub reasoning: Option<Reasoning>,
    pub reason_work: ReasonWork,
    pub reason_limits: ReasonWork,
    pub topic_before: Option<Topic>,
    pub topic_after: Option<Topic>,
    pub memory_steps: usize,
    pub memory_budget: usize,
    pub capacity: usize,
    pub query: Option<SemanticQuery>,
    pub contrasts: Vec<(Key, Report)>,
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
    pub mention_turn: Option<u64>,
    pub count_before: Option<CountStatus>,
    pub count_after: Option<CountStatus>,
    pub revision_before: u64,
    pub revision_after: u64,
}
const ASSISTANT_NAME: &str = "Thai-Rule-Based-RV";
const CAPABILITIES: &str = "ผมช่วยจำชื่อและความชอบ ทวนรายงานสภาวะ กิจกรรมและแผนบางรูปแบบ ทวนหรือแก้จำนวนสิ่งของในบทสนทนานี้ ตอบเรื่องประเภทและคุณสมบัติในคลัง และรวมจำนวนที่คุณรายงานได้ครับ";

#[derive(Clone)]
pub struct Engine {
    sc1_scope: bool,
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
// ใช้เฉพาะตอนเรียบเรียงคำถามกลับ หลักฐานจากคนละทางอาจใช้ Issue เดียวกัน
#[derive(Debug, PartialEq, Eq)]
enum ClarificationCause {
    Predicate,
    Referent,
    Mixed,
    Undetermined,
}

// เก็บแหล่งเหตุแยกจาก Issue ซึ่งอาจรวมเหตุจากหลายทางไว้ในค่าเดียว
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ClarificationSource {
    StatePredicate,
    PersonQuestion,
    LabelIntent,
    TransferRecipient,
    SameName,
    OwnerConflict,
    RelatedPeople,
    NameTopic,
    ContextTopic,
    AnswerIntent,
    AnswerActors,
}

#[derive(Default)]
struct ClarificationSources {
    producers: Vec<ClarificationSource>,
    blocked_social: Vec<interpret::BlockedSocial>,
    social_conflict: bool,
    full_referent: Option<usize>,
    pending_contact_possible: bool,
    answer_evidence: Vec<interpret::AnswerEvidence>,
    answer_labels: BTreeSet<(usize, usize)>,
}

// รักษารูปแบบ trace เดิมเมื่อไม่มีหลักฐานหน้าที่สนทนาที่ถูกกันไว้
impl std::fmt::Debug for ClarificationSources {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut out = f.debug_struct("ClarificationSources");
        out.field("producers", &self.producers);
        if self.social_conflict {
            out.field("social_conflict", &true);
            if let Some(edge) = self.full_referent {
                out.field("full_referent", &edge);
            }
        }
        if !self.answer_labels.is_empty() {
            out.field("answer_labels", &self.answer_labels);
        }
        if !self.answer_evidence.is_empty() {
            out.field("answer_evidence", &self.answer_evidence);
        }
        if !self.blocked_social.is_empty() {
            out.field("blocked_social", &self.blocked_social);
        }
        out.finish()
    }
}

impl ClarificationSources {
    fn record(&mut self, source: ClarificationSource) {
        if !self.producers.contains(&source) {
            self.producers.push(source);
        }
    }
}

impl Turn {
    // อ่านหลักฐานหลังจัดกลุ่มเท่านั้น ไม่ใช้การเพิ่ม Issue สำเร็จเป็นพยาน
    // ทาง Answer อาจอยู่ร่วมกับคำถามกำกับชื่อที่คัดค้านไว้ก่อนแล้ว
    fn record_answer_sources(&mut self) {
        if self.status != Status::Ambiguous || self.pending_before.is_none() {
            return;
        }
        let Some(actor) = self.candidates.iter().find_map(|c| match &c.frame {
            Frame::State {
                experiencer: actor, ..
            }
            | Frame::Interest { actor, .. }
                if c.reference == Reference::Answer && c.act == Act::Assert =>
            {
                Some(actor)
            }
            _ => None,
        }) else {
            return;
        };
        let competing = self
            .identity_readings
            .iter()
            .any(|r| !r.authorized || &r.person != actor);
        if !self.referent_intents.is_empty() {
            self.clarification_sources
                .record(ClarificationSource::AnswerIntent);
            if !self.rules.contains(&"context.referent_force") {
                self.rules.push("context.referent_force");
            }
        }
        if competing {
            self.clarification_sources
                .record(ClarificationSource::AnswerActors);
        }
    }

    fn clarification_cause(&self) -> ClarificationCause {
        let predicate = self
            .clarification_sources
            .producers
            .contains(&ClarificationSource::StatePredicate);
        let referent = self
            .clarification_sources
            .producers
            .iter()
            .any(|s| *s != ClarificationSource::StatePredicate);
        // Issue เดียวอาจมาจากทั้งคำเรียกและการอ้างบุคคล คงคำถามกลางของ Mixed
        if self.clarification_sources.social_conflict
            && (referent || self.clarification_sources.full_referent.is_some())
        {
            return ClarificationCause::Mixed;
        }
        match (predicate, referent) {
            (true, true) => ClarificationCause::Mixed,
            (true, false) => ClarificationCause::Predicate,
            (false, true) => ClarificationCause::Referent,
            (false, false) => ClarificationCause::Undetermined,
        }
    }

    // ตรวจเฉพาะขอบที่ผูกในทางนี้ รวมช่องที่ยังอธิบายไม่ได้ตามลำดับไบต์
    // คำถามที่ยังผูกไม่ได้ไม่ใช่หลักฐานว่าผู้ใช้ลืมรายงานค่า
    fn clarification_target(&self, p: &PartialReading) -> Option<(usize, usize, Role, Class)> {
        let [person, head, endings @ ..] = p.anchors.as_slice() else {
            return None;
        };
        let [
            Gap {
                span,
                kind: GapKind::Unbound(i),
            },
        ] = p.unexplained.as_slice()
        else {
            return None;
        };
        if p.request != Request::Explain(span.clone())
            || p.blocked
                != [
                    Blocked::Intent,
                    Blocked::FactWrite,
                    Blocked::CorrectionFocus,
                ]
            || head.role != Role::Predicate
        {
            return None;
        }
        let mut offset = 0;
        let mut read = |edge: usize| {
            let w = self.evidence.get(edge)?;
            if !self.input.get(offset..w.span.start)?.trim().is_empty()
                || self.input.get(w.span.clone())? != w.surface
                || !self.lex.supports_clarification(w)
            {
                return None;
            }
            offset = w.span.end;
            Some(w)
        };
        let who = read(person.edge)?;
        if who.class != Class::Owner || Entity::named(&who.concept) != Entity::Speaker {
            return None;
        }
        let verb = read(head.edge)?;
        let missing = match (p.domain, person.role, verb.class) {
            (Domain::State, Role::Experiencer, Class::Feel) => Role::Condition,
            (Domain::Event, Role::Actor, Class::Motion) => Role::Destination,
            (Domain::Event, Role::Actor, Class::Transitive) => Role::Object,
            _ => return None,
        };
        if p.missing != [missing] {
            return None;
        }
        let gap = self.evidence.get(*i)?;
        if gap.span != *span || !matches!(gap.class, Class::What | Class::How | Class::Which) {
            return None;
        }
        let mut before_gap = true;
        for a in endings {
            if before_gap && self.evidence.get(a.edge)?.span.start >= span.start {
                read(*i)?;
                before_gap = false;
            }
            let w = read(a.edge)?;
            if a.role != Role::Ending
                || w.class != Class::Particle
                || !matches!(
                    w.concept.as_str(),
                    "soft" | "polite" | "soft_polite" | "friendly"
                )
            {
                return None;
            }
        }
        if before_gap {
            read(*i)?;
        }
        self.input.get(offset..)?.trim().is_empty().then_some((
            person.edge,
            head.edge,
            missing,
            gap.class,
        ))
    }

    // ณ จุดนี้ทาง Explain ของ State/Event ที่ไม่มีคู่อนุประโยคมาจาก inspect_path
    // ใน walk(true) เท่านั้น ตรวจทุกทางใหม่แม้ competing_fragments หยุดเมื่อพบคู่แรก
    fn shared_missing_role(&self) -> Option<Role> {
        if self.status != Status::Ambiguous
            || self.plan != Plan::Clarify
            || self.pending.is_some()
            || self.pending_before.is_some()
            || self.chosen.is_some()
            || !self.candidates.is_empty()
            || !self.issues.is_empty()
            || !self.clauses.is_empty()
            || !self.offers.is_empty()
            || !self.identity_readings.is_empty()
            || !self.predicate_readings.is_empty()
            || !self.referent_intents.is_empty()
            || !self.rules.contains(&"resolve.ambiguous")
            || self.partials.len() < 2
            || self.work.expansion != self.partials.len()
            || self.work.partial < self.partials.len() * 2 + 1
            || self.work.grouping == 0
        {
            return None;
        }
        let mut common = None;
        for p in &self.partials {
            let target = self.clarification_target(p)?;
            if common.is_some_and(|prior| prior != target) {
                return None;
            }
            common = Some(target);
        }
        let (person, _, missing, _) = common?;
        // งดเจาะจงหากขอบบุคคลอื่นหรือขอบเขตคำพูดอาจคัดค้าน แม้ไม่เกิด Partial อีกทาง
        if self.evidence.iter().enumerate().any(|(i, w)| {
            if w.class == Class::Owner {
                // รูปผู้พูดที่ซ้อนอยู่ภายในขอบเดียวกันและเริ่มกลางคำไม่ใช่ประธานใหม่
                let bound = &self.evidence[person].span;
                return i != person
                    && !(w.concept == "speaker"
                        && w.span.start > bound.start
                        && w.span.end <= bound.end);
            }
            matches!(
                w.class,
                Class::Pronoun
                    | Class::Quoted
                    | Class::Label
                    | Class::Boundary
                    | Class::Negation
                    | Class::Operator
                    | Class::Condition
                    | Class::Modal
                    | Class::Time
            )
        }) {
            return None;
        }
        Some(missing)
    }
}

impl Engine {
    pub fn with_resources(extra: &str) -> Result<Self, String> {
        Self::with_knowledge(extra, "")
    }
    pub fn with_knowledge(extra: &str, knowledge: &str) -> Result<Self, String> {
        let lex = Lexicon::load(extra)?;
        Ok(Self {
            sc1_scope: false,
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
    /// เปิดใช้ Semantic Migration ที่ Owner อนุมัติสำหรับ Production Runtime
    pub fn with_production_semantics(mut self) -> Self {
        self.sc1_scope = true;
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
            sc1_scope: true,
            sc1_explanation: None,
            lex,
            selection: None,
            decompositions: vec![],
            name_offer: None,
            referential_input: None,
            proof_source: None,
            pending: None,
            pending_before: s.discourse.pending.clone(),
            referent_intents: vec![],
            identity_context: grounding::IdentityContext::default(),
            identity_readings: vec![],
            predicate_readings: vec![],
            clarification_sources: ClarificationSources::default(),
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
            query: None,
            contrasts: vec![],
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
            mention_turn: None,
            count_before: None,
            count_after: None,
            revision_before: s.revision,
            revision_after: s.revision,
        }
    }
}

impl Engine {
    fn analyze(&self, s: &Session, input: &str) -> Turn {
        self.analyze_for_output(s, input).0
    }
    // คำเรียกที่เลือกแล้วใช้ได้เฉพาะทางส่งออกของรอบนี้ ไม่เก็บใน Turn หรือ PublishedProof
    fn analyze_for_output(&self, s: &Session, input: &str) -> (Turn, Option<CategoryLabels>) {
        let mut labels = None;
        #[cfg(test)]
        let _observation = interpret::o1::enter_analysis();
        let mut t = Turn {
            sc1_scope: self.sc1_scope,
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
            t.record_answer_sources();
            if let Err(limit) = t
                .consult(s)
                .and_then(|_| self.reason(&mut t, s, &mut labels))
                .and_then(|_| {
                    if t.status != Status::Incomplete && !t.has_actor_boundary() {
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
                t.mention_turn = None;
                t.reports.clear();
                t.contrasts.clear();
                t.query = None;
                for c in &mut t.candidates {
                    c.decision = Decision::RejectedIncomplete
                }
            }
        }
        t.selection = interpret::Selection::capture(&t, s, self);
        (t, labels)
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
        let (mut t, labels) = self.analyze_for_output(s, input);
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
        let mut t = self.finish_with_labels(s, t, delta, labels);
        s.discourse.published_name = None;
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
        // ด่านสุดท้ายก่อนส่ง ไม่เปลี่ยนข้อความดิบหรือหลักฐานที่ใช้ตรวจสิทธิ์
        t.response = display_response(t.response);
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
        s.discourse.published_name = t.name_offer.take();
        s.discourse.pending = t.pending.clone();
        // ไม่เผยโหมด Integration ภายใน Debug/Turn artifact หลังจบรอบของ Production build
        #[cfg(not(test))]
        {
            t.sc1_scope = false;
        }
        Ok(t)
    }
    #[cfg(test)]
    fn finish(&self, s: &mut Session, t: Turn, delta: ProposedDelta) -> Turn {
        self.finish_with_labels(s, t, delta, None)
    }
    fn finish_with_labels(
        &self,
        s: &mut Session,
        mut t: Turn,
        delta: ProposedDelta,
        labels: Option<CategoryLabels>,
    ) -> Turn {
        let prompt_ok = t.validate_name_prompt(s);
        let focus_request = matches!(delta.change, Change::Focus { .. })
            && Arc::ptr_eq(&s.identity, &delta.identity)
            && delta.base == s.revision
            && delta.context == s.discourse.turn;
        let target = t.chosen.as_ref().and_then(|c| c.frame.possession());
        let status = |s: &Session| target.and_then(|f| s.count(&f.roles)).map(|f| f.status);
        t.count_before = status(s);
        if prompt_ok
            && interpret::Selection::valid_turn_event(&t, s, &delta.change)
            && delta.source.as_ref().is_none_or(|source| {
                source.belongs_to(&t) && delta.change.candidate() == t.chosen.as_ref()
            })
            && let Some(validated) = s.validate(delta)
        {
            t.response = self.realize_with_view(
                &t,
                validated.report_evidence(),
                Some(validated.session),
                labels.as_ref(),
            );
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
                Plan::PreviousName => "identity.previous",
                Plan::NoPreviousName => "identity.previous_missing",
                Plan::PreviousNameDisputed => "identity.previous_disputed",
                Plan::Named => "identity.named",
                Plan::Retrieved | Plan::Historical => "memory.retrieved",
                Plan::Recorded(_) if t.chosen.as_ref().is_some_and(|c| c.act == Act::Correct) => {
                    "memory.correction"
                }
                Plan::Recorded(_) => "memory.user_report",
                Plan::Dispute => "memory.disputed",
                Plan::Mentioned => "memory.mention_only",
                Plan::Recall(_) | Plan::Matches(_) | Plan::Unknown => "memory.question_only",
                Plan::Conditional => "memory.hypothesis",
                Plan::Describe | Plan::Existence => "memory.no_count_update",
                Plan::Reflect(_) => "state.reflect",
                Plan::Greet | Plan::Acknowledge | Plan::Welcome | Plan::Inform(_) => {
                    "memory.conversation_only"
                }
                Plan::Retry => "memory.incomplete",
                Plan::AskMissing(Request::Evidence(_)) if t.status == Status::Ambiguous => {
                    "memory.ambiguous"
                }
                Plan::NeedClassifier | Plan::AskMissing(_) => "memory.partial",
                Plan::Clarify if t.status == Status::Ambiguous => "memory.ambiguous",
                Plan::Clarify => "memory.unresolved",
                Plan::Decline => "memory.unsupported",
            });
        } else {
            // อย่าให้คำแก้รอบถัดไปย้อนกลับไปใช้สิทธิ์ของหัวข้อก่อนคำถามที่ถูกปฏิเสธ
            if focus_request {
                s.discourse.focus = None;
            }
            t.pending = None;
            t.name_offer = None;
            t.plan = Plan::Retry;
            t.rules.push("memory.rejected");
            t.response = self.realize(&t, ReportEvidence::Other);
        }
        t.topic_after = s.discourse.topic.clone();
        t.count_after = status(s);
        t.context_after = s.discourse.turn;
        t.focus_after = s.discourse.focus.clone();
        t.revision_after = s.revision;
        t
    }
    fn describe(&self, c: &Candidate, view: &RealizationView, evidence: ReportEvidence) -> String {
        let t = view.turn;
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
            Frame::MotionActivity {
                actor,
                motion,
                activity,
                destination,
            } => (
                actor,
                format!(
                    "{}{}ที่{}",
                    self.lex.label(Class::Motion, motion),
                    self.lex.label(Class::Activity, activity),
                    self.lex.label(Class::Place, destination)
                ),
            ),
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
                Intensity(Degree::Attenuated) => SOFTENER,
                Intensity(level) => {
                    content.push_str(memory::degree_label(Some(*level)));
                    continue;
                }
                Negate
                    if matches!(c.frame, Frame::MotionActivity { .. })
                        && c.anchors.iter().any(|a| {
                            t.evidence[a.edge].class == Class::Negation
                                && t.evidence[a.edge].concept == "deny"
                        }) =>
                {
                    DENIAL
                }
                Negate | NegatePossession => NEGATIVE,
                Can | Skill | Well => {
                    content.push_str(match op {
                        Can => "ได้",
                        Skill => "เป็น",
                        _ => "ดี",
                    });
                    continue;
                }
                Obligation => OBLIGATION,
                Desire => DESIRE,
                Prefer => PREFER,
                Intend => INTEND,
                Possible => POSSIBLE,
                Prospective => PROSPECTIVE,
                Conditional => CONDITIONAL,
            };
            content.insert_str(0, prefix);
        }
        if matches!(c.frame, Frame::State { .. })
            && (c.scope.contains(&Intensity(Degree::Attenuated))
                || c.anchors
                    .iter()
                    .any(|a| t.evidence[a.edge].class == Class::Feel))
        {
            content.insert_str(0, FEEL);
        }
        if matches!(c.frame, Frame::Possession(_)) && c.scope.last() == Some(&Negate) {
            return "ยังสรุปจำนวนจริงจากการปฏิเสธจำนวนนี้ไม่ได้ครับ".into();
        }
        if matches!(c.frame, Frame::Possession(_)) && !when.is_empty() {
            return format!("คุณกล่าวถึงช่วง «{when}» จึงยังไม่เปลี่ยนจำนวนที่บันทึกไว้ครับ");
        }
        let name = view.at_slot(actor, NameSlot::Predicate(when, &content));
        if matches!(c.frame, Frame::MotionActivity { .. }) {
            return format!(
                "เข้าใจว่า{when}{name}{content}ครับ ยังไม่ได้บันทึก เพราะตอนนี้ผมยังเก็บกิจกรรมกับจุดหมายร่วมกันไม่ได้"
            );
        }
        if let ReportEvidence::Activity { repeated } = evidence {
            let note = if repeated {
                " ซึ่งตรงกับข้อมูลที่มีอยู่"
            } else {
                ""
            };
            return format!("รับข้อมูลกิจกรรมแล้วครับ คุณบอกว่า{when}{name}{content}{note}");
        }
        if c.scope.contains(&Prefer) || c.scope.contains(&Desire) {
            return format!("เข้าใจว่า{when}{name}{content}ครับ");
        }
        if matches!(c.scope.as_slice(), [Intend, ..] | [Temporal(_), Intend, ..]) {
            return format!("รับทราบแผนของ{name}ครับ {when}{name}{content}");
        }
        format!("เข้าใจว่า{when}{name}{content}ครับ")
    }
    fn realize(&self, t: &Turn, evidence: ReportEvidence) -> String {
        self.realize_with_view(t, evidence, None, None)
    }
    fn realize_with_view(
        &self,
        t: &Turn,
        evidence: ReportEvidence,
        snapshot: Option<&Session>,
        labels: Option<&CategoryLabels>,
    ) -> String {
        if let Some(prompt) = t.actor_prompt() {
            return prompt.render(t);
        }
        let view = RealizationView::new(self, t, snapshot);
        const NEUTRAL_CLARIFICATION: &str = "ข้อความนี้ตีความได้หลายแบบ กรุณาอธิบายใหม่เป็นประโยคเต็มครับ";
        const SCOPE_QUESTION: &str =
            "ยังไม่แน่ใจว่าต้องการปฏิเสธส่วนไหน กรุณาบอกใหม่เป็นประโยคเต็มโดยแยกส่วนที่ต้องการปฏิเสธครับ";
        if let Some(p) = &t.pending {
            return p.question.clone();
        }
        if t.plan == Plan::Clarify && t.chosen.is_none() {
            // หลักฐานคำเรียกที่แข่งขันจริงต้องไม่ถูกคำถามเฉพาะบุคคลกลบ
            if t.clarification_sources.social_conflict
                && t.clarification_cause() == ClarificationCause::Mixed
            {
                return NEUTRAL_CLARIFICATION.into();
            }
            if let [
                ReferenceIssue::ActorBoundary {
                    actor, operator, ..
                },
            ] = t.issues.as_slice()
            {
                let name = &t.evidence[*actor];
                let marker = &t.evidence[*operator];
                let short = t.actor_remainder(name, marker);
                return format!(
                    "ชื่อที่หมายถึงคือ {} หรือ {} ครับ กรุณาบอกใหม่เป็นประโยคเต็มโดยครอบเฉพาะชื่อด้วย « »",
                    bounded_name(short, true),
                    bounded_name(&name.surface, true)
                );
            }
            if t.has_actor_boundary() {
                return "ชื่อเต็มที่หมายถึงคืออะไรครับ กรุณาบอกใหม่เป็นประโยคเต็มโดยครอบเฉพาะชื่อด้วย « »".into();
            }
            if let Some(question) = view.temporal_clarification() {
                return question;
            }
            if !t.clarification_sources.social_conflict
                && t.clarification_sources.producers == [ClarificationSource::OwnerConflict]
                && t.issues.contains(&ReferenceIssue::CompetingActors)
            {
                return "ยังไม่ชัดว่าหมายถึงใครครับ กรุณาถามอีกครั้งโดยใช้ชื่อปัจจุบันที่ระบุคนได้ชัดเจน".into();
            }
            let cause = t.clarification_cause();
            if cause == ClarificationCause::Mixed
                || (t.issues.contains(&ReferenceIssue::CompetingIntent)
                    && cause != ClarificationCause::Referent)
            {
                return NEUTRAL_CLARIFICATION.into();
            }
        }
        // เมื่อไม่มีคำถามค้าง การขอข้อมูลต้องให้ผู้ใช้ส่งบริบทมาด้วย
        let restate = |detail: &str| format!("กรุณาบอกใหม่เป็นประโยคเต็ม โดย{detail}ครับ");
        if t.plan == Plan::Clarify && t.candidates.iter().any(|c| c.frame.setting()) {
            // การมีชื่อในทุกทางที่ขอบเดียวกันไม่ได้ทำให้ขอบชื่อนั้นกำกวม
            let mut names = t.candidates.iter().map(|c| {
                c.edges
                    .iter()
                    .copied()
                    .find(|&i| t.evidence[i].class == Class::Label)
            });
            let first = names.next().flatten();
            if !names.any(|name| name != first) {
                return "ยังแยกความหมายของกิจกรรมหรือสภาพที่กล่าวถึงไม่ได้ครับ ช่วยอธิบายเป็นประโยคเต็มอีกครั้งได้ไหมครับ".into();
            }
            return "ข้อความนี้อ่านได้หลายแบบครับ ช่วยบอกประโยคเต็มอีกครั้ง ถ้าเป็นชื่อคนให้ใส่ชื่อใน « » ได้ไหมครับ"
                .into();
        }
        if t.plan != Plan::Retry
            && let Some(c) = t.chosen.as_ref().filter(|c| c.frame.setting())
        {
            let label = |role| view.role_text(c, role, NameSlot::Fixed);
            let place = |content: &str| {
                format!(
                    "{}{}",
                    label(Role::Location),
                    view.role_text(c, Role::Associate, NameSlot::Predicate("", content))
                )
            };
            let when = label(Role::Time);
            let degree = label(Role::Degree);
            let ops: String = c
                .anchors
                .iter()
                .filter(|a| {
                    a.role == Role::Operator && t.evidence[a.edge].class != Class::Condition
                })
                .map(|a| t.evidence[a.edge].surface.as_str())
                .collect();
            let verb = label(Role::Predicate);
            let (subject, message) = match &c.frame {
                Frame::EnvironmentalState { .. } => {
                    let content = format!("{ops}{}{degree}", label(Role::Condition));
                    (
                        format!("{when}ที่{}{content}", place(&content)),
                        "ผมเข้าใจว่าคุณบอกสภาพของสถานที่ ยังสรุปไม่ได้ว่าใครรู้สึกอย่างไร",
                    )
                }
                Frame::NaturalEvent { .. } => {
                    let content = format!("{}{ops}{verb}{degree}", label(Role::Phenomenon));
                    (
                        format!("{when}{}{content}", place(&content)),
                        "ผมรับรู้เหตุการณ์ได้เฉพาะในข้อความนี้ ไม่ได้ตรวจสภาพอากาศจริง",
                    )
                }
                Frame::Caretaking {
                    context, quantity, ..
                } => {
                    let count = match quantity {
                        Quantity::Exact(n) => format!(" {n} {}", label(Role::Classifier)),
                        _ => String::new(),
                    };
                    let content = format!("{ops}{verb}{}{count}", label(Role::Theme));
                    let (who, note) = match context {
                        CareContext::Household(_) => (
                            std::borrow::Cow::Owned(place(&content)),
                            "ยังระบุผู้ดูแลในครัวเรือนไม่ได้ ข้อความนี้ไม่ได้ใช้ปรับข้อมูลกิจกรรมหรือยอดของใคร",
                        ),
                        CareContext::Individual(_) => (
                            view.role_text(
                                c,
                                Role::Caretaker,
                                NameSlot::Predicate(&when, &content),
                            ),
                            "ข้อความนี้ไม่ได้ใช้ปรับข้อมูลกิจกรรมหรือจำนวนที่ครอบครอง",
                        ),
                    };
                    (format!("{when}{who}{content}"), note)
                }
                _ => unreachable!(),
            };
            return match c.act {
                Act::AskWhether => format!(
                    "คุณถามว่า{subject}{} ผมยังไม่มีข้อมูลยืนยันครับ",
                    if c.edges
                        .iter()
                        .any(|&i| t.evidence[i].class == Class::TransferCheck)
                    {
                        "หรือยัง"
                    } else {
                        "หรือไม่"
                    }
                ),
                Act::Hypothesis => format!("เข้าใจว่า «{subject}» เป็นเงื่อนไขครับ ยังสรุปไม่ได้ว่าเกิดขึ้นจริง"),
                _ => format!("คุณกล่าวถึง «{subject}» {message}ครับ"),
            };
        }
        if t.status == Status::Partial
            && t.partials
                .iter()
                .any(|p| p.anchors.iter().any(|a| a.role == Role::Location))
        {
            return "เข้าใจว่ากล่าวถึงสถานที่ แต่ยังผูกส่วนที่เหลือกับสถานที่หรือบุคคลไม่ได้ ช่วยบอกประโยคเต็มอีกครั้งได้ไหมครับ".into();
        }
        if let Some(c) = &t.chosen
            && let Frame::Transfer {
                giver,
                recipient,
                quantity,
                ..
            } = &c.frame
            && t.plan != Plan::Retry
        {
            if c.act == Act::AskWhether
                && c.edges
                    .iter()
                    .any(|&i| t.evidence[i].class == Class::TransferCheck)
            {
                return "ยังยืนยันการส่งมอบไม่ได้ครับ ข้อมูลที่มีไม่เพียงพอที่จะบอกว่าส่งมอบแล้วหรือยัง".into();
            }
            let label = |role| view.role_text(c, role, NameSlot::Fixed);
            let (from, to) = if giver == recipient {
                let name = view.at_slot(giver, NameSlot::Fixed);
                (name.to_string(), name.into_owned())
            } else {
                let Some([from, to]) = view
                    .references(&[(giver, None), (recipient, None)], NameSlot::Fixed)
                    .and_then(|names| <[String; 2]>::try_from(names).ok())
                else {
                    return "ยังระบุผู้ให้และผู้รับให้ชัดเจนในคำตอบไม่ได้ครับ ยังยืนยันการส่งมอบไม่ได้และไม่ได้เปลี่ยนจำนวนครับ".into();
                };
                (from, to)
            };
            let amount = match quantity {
                Quantity::Exact(n) => format!(" {n} {}", label(Role::Classifier)),
                _ => " (ไม่ระบุจำนวน)".into(),
            };
            let context = c
                .anchors
                .iter()
                .filter(|a| matches!(a.role, Role::Time | Role::Operator))
                .map(|a| t.evidence[a.edge].surface.as_str())
                .collect::<String>();
            let act = match c.act {
                Act::AskWhether => "คำถาม",
                Act::Hypothesis => "สมมติฐาน",
                _ => "ข้อความ",
            };
            return format!(
                "{act}นี้กล่าวถึง “{context}{}” โดยมี{GIVER_PREFIX}{} {RECIPIENT_PREFIX}{} {THEME_PREFIX}{}{amount} ยังยืนยันการส่งมอบไม่ได้และไม่ได้เปลี่ยนจำนวนครับ",
                label(Role::Predicate),
                from,
                to,
                label(Role::Theme)
            );
        }
        if t.chosen.is_none()
            && matches!(
                t.plan,
                Plan::Decline | Plan::AskMissing(Request::Explain(_))
            )
            && t.rules.contains(&"event.unresolved_arguments")
        {
            return "ยังไม่ชัดว่าหมายถึงเหตุการณ์ใดครับ กรุณาบอกอีกครั้งเป็นประโยคเต็ม".into();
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
                return format!("ยินดีที่ได้รู้จักครับ คุณ{}", display_name(name));
            }
        }
        if t.status == Status::Partial
            && t.plan != Plan::Retry
            && let Some(pair) = t.clauses.first()
            && pair[0].domain != Domain::Assistant
        {
            let part = |c: &ClauseEvidence| display_raw(&t.input[c.span.clone()]);
            if pair[1].predicate.is_some() && pair[1].actor.is_none() {
                return format!(
                    "ส่วน «{}» หมายถึงใครครับ ยังไม่ได้บันทึกทั้งสองส่วน กรุณาบอกแยกเป็นประโยคเต็มทีละเรื่อง",
                    part(&pair[1])
                );
            }
            if pair[0].predicate.is_some() && pair[1].predicate.is_some() {
                let link = if pair[1].relation == Some(ClauseRelation::Contrast) {
                    "แต่"
                } else {
                    "และ"
                };
                return format!(
                    "เข้าใจว่า «{}» {link} «{}» ยังไม่ได้บันทึกทั้งสองส่วน กรุณาบอกแยกเป็นประโยคเต็มทีละเรื่องครับ",
                    part(&pair[0]),
                    part(&pair[1])
                );
            }
            return format!(
                "เข้าใจสองส่วน คือ «{}» และ «{}» ยังไม่ได้บันทึก กรุณาบอกเป็นประโยคเต็มทีละเรื่องครับ",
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
            let item = self.lex.label(Class::Noun, &frame.roles.item);
            let unit = self.lex.label(Class::Classifier, &frame.classifier.0);
            let content = match count {
                Some(0) => format!("{NEGATIVE}มี{item} (0 {unit})"),
                Some(n) => format!("มี{item} {n} {unit}"),
                None => format!("มี{item}"),
            };
            let owner = view.at_slot(&frame.roles.owner, NameSlot::Predicate("", &content));
            format!("{owner}{content}")
        };
        match t.plan {
            Plan::Withdrawn => "รับทราบครับ ผมจะไม่ตอบคำถามนั้น".into(),
            Plan::Prompt(_) => unreachable!("ตรวจคำถามค้างแล้ว"),
            Plan::Explain => match (&t.reasoning, t.proof_source) {
                (Some(r), Some((turn, _))) => t.grounded_unknown(None).unwrap_or_else(|| r.explain(turn)),
                _ => "หมายถึงข้อสรุปไหนครับ ช่วยระบุคำถามเดิมอีกครั้งได้ไหมครับ".into(),
            },
            Plan::Reasoned(_) => t.grounded_unknown(labels).unwrap_or_else(|| t.reasoning.as_ref().unwrap().render()),
            Plan::NameDenied => "รับทราบว่าชื่อนี้ไม่ถูกต้องครับ".into(),
            Plan::Retrieved => self.render_preferences(&view).unwrap_or_else(|| self.render_memory(&view)),
            Plan::Named | Plan::Historical | Plan::NameUncertain
            | Plan::PreviousName | Plan::NoPreviousName | Plan::PreviousNameDisputed => {
                self.render_memory(&view)
            }
            Plan::Mentioned => format!("คุณเคยบอกว่า{} แต่ยังไม่ระบุจำนวนครับ",report(None)),
            Plan::Existence => format!("เข้าใจว่า{} แต่ยังไม่ได้ระบุจำนวนครับ", report(None)),
            Plan::Describe => self.describe(t.chosen.as_ref().expect("ต้องมีกรอบความหมาย"), &view, evidence),
            Plan::Greet => "สวัสดีครับ".into(),
            Plan::Welcome => "ยินดีครับ".into(),
            Plan::Acknowledge => "รับทราบครับ".into(),
            Plan::Inform(Attribute::Understanding)=>"ผมเข้าใจคำถามนี้ครับ แต่ยังตรวจไม่ได้ว่าเข้าใจข้อความก่อนหน้าครบไหม ช่วยบอกประเด็นที่อยากให้ผมทวนได้ไหมครับ".into(),
            Plan::Inform(Attribute::Name) => format!("ผมชื่อ {ASSISTANT_NAME} ครับ"),
            Plan::Inform(Attribute::Capabilities) => CAPABILITIES.into(),
            Plan::Reflect(ref id) => format!(
                "คุณรู้สึก{} อยากเล่าเพิ่มเติมไหมครับ",
                self.lex.label(Class::State, id)
            ),
            Plan::Recorded(n) => match evidence {
                ReportEvidence::Count { repeated: true } => format!("{} ตรงกับข้อมูลที่มีอยู่ครับ", report(Some(n))),
                ReportEvidence::Count { repeated: false } => format!("บันทึกแล้วว่า{}", report(Some(n))),
                _ => "ยังยืนยันการบันทึกจำนวนไม่ได้ครับ".into(),
            },
            Plan::Recall(n) => format!("ตามที่คุณบอก {}", report(Some(n))),
            Plan::Matches(true) => self.render_preferences(&view).unwrap_or_else(|| "ใช่ ตามข้อมูลที่คุณบอก".into()),
            Plan::Matches(false) => "ไม่ตรงกับข้อมูลที่คุณบอก".into(),
            Plan::Dispute => {
                "ข้อมูลใหม่ขัดกับจำนวนเดิม จำนวนปัจจุบันยังไม่ชัดเจน กรุณาระบุเจ้าของ สิ่งของ และจำนวนอีกครั้งครับ"
                    .into()
            }
            Plan::Unknown if t.chosen.as_ref().is_some_and(|c|
                matches!(c.frame, Frame::Identity {label:None,..} | Frame::People(_) | Frame::Inquiry{..} | Frame::StateInquiry{..})
            ) => self.render_memory(&view),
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
                if t.pending_before.as_ref().is_some_and(Pending::asks_person) {
                    "ยังระบุไม่ได้ว่าชื่อนี้หมายถึงใครในคำถามก่อนหน้าครับ".into()
                } else {
                    "ยังระบุไม่ได้ว่าชื่อนี้หมายถึงใครครับ กรุณาระบุบุคคลในประโยคเต็ม".into()
                }
            }
            Plan::Unknown => "ยังไม่มีข้อมูลจำนวนนี้".into(),
            Plan::Conditional => "เข้าใจว่าเป็นเรื่องสมมติ จึงยังไม่บันทึก".into(),
            Plan::Clarify if t.partials.iter().any(|p| p.request == Request::Scope)
                || matches!(t.candidates.as_slice(), [a,b] if a.frame == b.frame && a.act == b.act
                    && a.scope != b.scope && a.scope.contains(&Operator::Negate) && b.scope.contains(&Operator::Negate))
                => SCOPE_QUESTION.into(),
            Plan::AskMissing(Request::Supply(Role::Actor)) | Plan::Clarify
                if t.pending.is_none() && t.candidates.is_empty() && !t.partials.is_empty()
                    && t.partials.iter().all(|p| p.domain == Domain::Event && p.missing.contains(&Role::Actor)) =>
            {
                "ยังไม่ชัดว่ากำลังพูดถึงใครครับ กรุณาบอกประโยคเต็มอีกครั้งโดยระบุบุคคลและกิจกรรม".into()
            }
            Plan::AskMissing(ref request) => match request {
                Request::Knowledge(prompt) => prompt.render(t),
                Request::Supply(Role::Classifier) => restate("ระบุเจ้าของให้ชัดเจนและใส่ลักษณนามด้วย"),
                Request::Supply(Role::Giver) => "ยังไม่ทราบผู้ให้ครับ กรุณาบอกประโยคเต็มพร้อมระบุที่มา".into(),
                Request::Supply(Role::Recipient) => "ยังไม่ทราบผู้รับครับ กรุณาบอกประโยคเต็มพร้อมระบุผู้รับ".into(),
                Request::Supply(Role::Theme) if !t.partials[0].anchors.iter().any(|a|
                    a.role==Role::Quantity || t.evidence[a.edge].class==Class::PartyMarker
                ) => "ยังไม่ชัดว่าหมายถึงเหตุการณ์ใดครับ กรุณาบอกอีกครั้งเป็นประโยคเต็ม".into(),
                Request::Supply(Role::Theme) => "ยังไม่ทราบว่าสิ่งของคืออะไรครับ กรุณาบอกประโยคเต็มโดยระบุสิ่งของและผู้เกี่ยวข้อง".into(),
                Request::Scope if t.partials.first().is_some_and(|p|matches!(p.request,Request::Supply(_))) =>
                    "ผมยังตีความโครงสร้างนี้ไม่ได้ครับ ช่วยเรียบเรียงเป็นประโยคเต็ม โดยแยกเงื่อนไข คำปฏิเสธ หรือคำถามให้ชัดเจนครับ".into(),
                Request::Scope => SCOPE_QUESTION.into(),
                Request::AnswerPart(attribute) => format!(
                    "{} {}",
                    match attribute {
                        Attribute::Understanding=>unreachable!("คำถามยืนยันไม่ใช่คำถามขอข้อมูล"),
                        Attribute::Name => format!("ผมชื่อ {ASSISTANT_NAME} ครับ"),
                        Attribute::Capabilities => CAPABILITIES.into(),
                    },
                    if t.partials[0].unexplained.is_empty() {
                        "ส่วนเรื่องถัดมายังไม่ได้บันทึก กรุณาบอกแยกอีกครั้งครับ"
                    } else {
                        "ส่วนข้อความถัดมายังไม่ชัดเจน ช่วยบอกแยกอีกครั้งได้ไหมครับ"
                    }
                ),
                Request::BoundLabel => "ยังไม่แน่ใจว่าชื่อจบตรงไหน กรุณาบอกใหม่เป็นประโยคเต็มโดยใส่ชื่อใน « » ครับ".into(),
                Request::Supply(Role::Argument) if t.partials[0].domain == Domain::Identity => {
                    restate("ระบุว่าต้องการให้เรียกชื่ออะไร")
                }
                Request::Supply(Role::Argument) if t.partials[0].domain == Domain::Knowledge => {
                    restate("ระบุว่าต้องการถามว่าอะไรเป็นอะไร")
                }
                Request::Supply(Role::Argument) => restate("ระบุว่ากำลังพูดถึงสิ่งหรือกิจกรรมอะไร"),
                Request::Supply(Role::Object) => restate("ระบุว่าทำกิจกรรมนี้กับอะไร"),
                Request::Supply(Role::Destination) => restate("ระบุว่าจุดหมายคือที่ไหน"),
                Request::Supply(Role::Actor) => restate("ระบุว่าใครเป็นเจ้าของ"),
                Request::Supply(Role::Experiencer) => {
                    "กำลังพูดถึงความรู้สึกของใครครับ กรุณาบอกทั้งบุคคลและสภาวะอีกครั้ง".into()
                }
                Request::Supply(Role::Item) => restate("ระบุว่าหมายถึงสิ่งของอะไร"),
                Request::Supply(Role::Condition) => restate("ระบุว่าใครรู้สึกอย่างไร"),
                Request::Evidence(detail) => render_explanation(t,detail),
                Request::Explain(span) => {
                    let topic = t.partials[0]
                        .anchors
                        .iter()
                        .find(|a| matches!(a.role, Role::Item | Role::Condition));
                    let gap = display_raw(&t.input[span.clone()]);
                    let partial = &t.partials[0];
                    if partial.domain == Domain::Event
                        && partial.anchors.iter().any(|a| t.evidence[a.edge].class == Class::Motion)
                    {
                        let surface = |role| partial.anchors.iter().find(|a| a.role == role)
                            .map(|a| display_raw(&t.evidence[a.edge].surface));
                        match (surface(Role::Argument), surface(Role::Destination)) {
                            (Some(activity), Some(place)) => return format!(
                                "พบกิจกรรม «{activity}» และสถานที่ «{place}» แต่ยังเชื่อมส่วน «{gap}» ไม่ได้ ช่วยบอกแยกเป็นประโยคเต็มทีละเรื่องครับ"
                            ),
                            (Some(activity), None) => return format!(
                                "พบกิจกรรม «{activity}» แต่ยังไม่แน่ใจว่า «{gap}» หมายถึงอะไร ช่วยบอกประโยคเต็มโดยระบุจุดหมายอีกครั้งครับ"
                            ),
                            (None, Some(place)) => return format!(
                                "พบชื่อสถานที่ «{place}» แต่ยังไม่แน่ใจว่า «{gap}» หมายถึงอะไร ช่วยบอกประโยคเต็มโดยระบุกิจกรรมอีกครั้งครับ"
                            ),
                            _ => {}
                        }
                    }
                    let gap = gap.strip_prefix('«').and_then(|g| g.strip_suffix('»')).unwrap_or(&gap);
                    if let Some(Gap {
                        kind: GapKind::UncertainBoundary(i),
                        span: uncertain,
                    }) = t.partials[0].unexplained.first()
                        && uncertain.end == span.start
                    {
                        return format!(
                            "ยังไม่แน่ใจว่า «{}» กับ «{gap}» เป็นคำเดียวกันหรือแยกกันครับ กรุณาบอกใหม่เป็นประโยคเต็ม",
                            display_raw(&t.evidence[*i].surface)
                        );
                    }
                    if t.partials[0].domain == Domain::Possession
                        && t.partials[0].missing.contains(&Role::Item)
                        && gap.starts_with([';', ',', '，', '；', '!', '.'])
                    {
                        return "กรุณาบอกส่วนแรกใหม่เป็นประโยคเต็มว่ามีอะไรครับ".into();
                    }
                    if t.partials[0].domain == Domain::Interest
                        && let Some(operator) = t.partials[0].anchors.iter().map(|a| &t.evidence[a.edge]).find(|e| e.concept == "prefer")
                    {
                        let word = display_raw(&t.input[operator.span.clone()]);
                        return format!("เห็นคำว่า «{word}» แต่ยังไม่ทราบว่า «{gap}» หมายถึงอะไรครับ กรุณาบอกใหม่เป็นประโยคเต็ม");
                    }
                    if let Some(a) = topic {
                        format!(
                            "ผมจับคำว่า «{}» ได้ แต่ยังไม่แน่ใจว่า «{gap}» เกี่ยวข้องอย่างไรครับ กรุณาบอกใหม่เป็นประโยคเต็ม",
                            display_raw(&t.evidence[a.edge].surface)
                        )
                    } else {
                        format!("ผมยังไม่เข้าใจส่วน «{gap}» ในบริบทนี้ครับ กรุณาใช้คำอื่นแล้วบอกใหม่เป็นประโยคเต็ม")
                    }
                }
                _ => restate("เพิ่มรายละเอียดที่เกี่ยวข้อง"),
            },
            Plan::Clarify
                if let Some(Frame::Target(roles)) = t.chosen.as_ref().map(|c| &c.frame) =>
            {
                format!(
                    "เข้าใจว่าหมายถึง{}ของ{} ยังไม่ได้แก้จำนวน กรุณาบอกเจ้าของ สิ่งของ และจำนวนใหม่พร้อมลักษณนามในประโยคเดียวครับ",
                    self.lex.label(Class::Noun, &roles.item),
                    view.at_slot(&roles.owner, NameSlot::Fixed)
                )
            }
            Plan::Clarify if t.rules.contains(&"context.same_name") => {
                if t.rules.contains(&"context.blocked_report") && !t.rules.contains(&"context.blocked_other_act") && t.candidates.is_empty() {
                    "มีหลายคนชื่อนี้ครับ ยังระบุไม่ได้ว่าหมายถึงคนไหน จึงไม่ได้บันทึก".into()
                } else {
                    "มีหลายคนชื่อนี้ครับ จึงยังระบุไม่ได้ว่าหมายถึงใคร แม้จะใส่ชื่อใน « »".into()
                }
            }
            Plan::Clarify if t.rules.contains(&"context.label_force") => {
                "ยังแยกชื่อกับเจตนาอื่นไม่ได้ครับ หากเป็นชื่อ กรุณาใส่ « » รอบชื่อแล้วบอกทั้งประโยคอีกครั้ง".into()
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
            Plan::Clarify if t.issues.contains(&ReferenceIssue::CompetingActors) || t.rules.contains(&"context.unresolved_person") => {
                restate("ระบุว่าหมายถึงใคร")
            }
            Plan::Clarify if t.partials.iter().any(|p| p.domain == Domain::Assistant) => {
                "ยังไม่แน่ใจว่าต้องการให้ตอบส่วนไหน กรุณาถามใหม่ให้ครบครับ".into()
            }
            Plan::Clarify if !t.partials.is_empty() => {
                match t.shared_missing_role() {
                    Some(Role::Condition) => restate("ขยายความส่วนที่เกี่ยวกับความรู้สึก"),
                    Some(Role::Destination) => restate("ขยายความส่วนที่เกี่ยวกับจุดหมาย"),
                    Some(Role::Object) => restate("ขยายความเกี่ยวกับสิ่งที่กล่าวถึงหลังคำกริยา"),
                    _ => "ยังตีความข้อความนี้ได้หลายแบบครับ กรุณาเรียบเรียงใหม่เป็นประโยคเต็มอีกครั้ง".into(),
                }
            }
            Plan::NeedClassifier => restate("ระบุลักษณนามด้วย"),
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
                    restate("บอกว่าต้องการถามยืนยันหรือเล่าให้ฟัง")
                }
            }
            Plan::Clarify
                if t.candidates
                    .iter()
                    .any(|c| !matches!(c.frame, Frame::Possession(_))) =>
            {
                NEUTRAL_CLARIFICATION.into()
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
                restate("ระบุว่าหมายถึงใครและชื่อเจ้าของ")
            }
            Plan::Clarify => "กรุณาบอกเจ้าของ สิ่งของ และจำนวนใหม่พร้อมลักษณนามในประโยคเดียวครับ".into(),
            Plan::Decline => "ยังไม่เข้าใจข้อความนี้".into(),
            Plan::Retry if t.status == Status::Incomplete => "ยังวิเคราะห์ไม่ครบ จึงไม่ได้บันทึกข้อมูล".into(),
            Plan::Retry => "บันทึกไม่สำเร็จ กรุณาลองใหม่".into(),
        }
    }
}
// ใช้เฉพาะช่วง RAW ที่ส่งมาจากการประกอบ ไม่ตัดคำหรือเดาบทบาทอีกครั้ง
fn render_explanation(t: &Turn, detail: &Explanation) -> String {
    use Explanation::*;
    let quote =
        |span: &std::ops::Range<usize>| format!("«{}»", display_raw(&t.input[span.clone()]));
    match detail {
        Competing(span) => format!(
            "คำว่า {} ในประโยคนี้ตีความได้หลายแบบ คุณใช้คำนี้ในความหมายไหนครับ",
            quote(span)
        ),
        Boundary(span) => format!(
            "ผมยังไม่แน่ใจว่าควรแบ่งคำในส่วน {} อย่างไร ช่วยเว้นวรรคให้หน่อยครับ",
            quote(span)
        ),
        Relation { link, word } => format!(
            "ผมรู้จักคำว่า {} กับ {} แต่ยังไม่แน่ใจว่าทั้งสองคำเกี่ยวข้องกันอย่างไร ช่วยขยายความหน่อยครับ",
            quote(link),
            quote(word)
        ),
        Scope { marker, word } => format!(
            "ผมเห็นคำว่า {} กับ {} แต่ยังไม่แน่ใจว่า {} ขยายส่วนไหนของประโยคครับ",
            quote(marker),
            quote(word),
            quote(marker)
        ),
        Unknown { gap, word } => format!(
            "ผมรู้จักคำว่า {} แต่ยังไม่เข้าใจส่วน {} ช่วยอธิบายส่วนนี้หน่อยครับ",
            quote(word),
            quote(gap)
        ),
        Incompatible {
            head,
            object,
            other,
        } => {
            let extra = match other {
                Some(Extra::Scope(s)) => format!(" และยังไม่แน่ใจว่า {} ขยายส่วนไหน", quote(s)),
                Some(Extra::Unbound(s)) => format!(" และยังไม่แน่ใจว่า {} เกี่ยวข้องอย่างไร", quote(s)),
                Some(Extra::Unknown(s)) => format!(" และยังไม่เข้าใจส่วน {}", quote(s)),
                None => String::new(),
            };
            if t.status == Status::Ambiguous {
                return format!(
                    "ผมตีความได้หลายแบบ ในแบบหนึ่ง {} กับ {} ใช้ด้วยกันไม่ได้{} ช่วยบอกประโยคเต็มอีกครั้งได้ไหมครับ",
                    quote(head),
                    quote(object),
                    extra
                );
            }
            format!(
                "ผมยังเชื่อมคำว่า {} กับ {} ไม่ได้{} ช่วยบอกความหมายที่ตั้งใจอีกครั้งครับ",
                quote(head),
                quote(object),
                extra
            )
        }
        CheckSplit { prefix, gap } => format!(
            "ผมยังแบ่งข้อความได้หลายแบบ คุณตั้งใจแยก {} ออกจาก {} หรือเปล่าครับ ช่วยบอกใหม่เป็นประโยคเต็มได้ไหมครับ",
            quote(prefix),
            quote(gap)
        ),
        Tail { prefix, gap } => format!(
            "ในข้อความ {} ส่วนที่ต่อท้ายว่า {} หมายถึงอะไรครับ",
            quote(prefix),
            quote(gap)
        ),
        Actor { head, word } => {
            let extra = word
                .as_ref()
                .map(|s| format!(" กับ {}", quote(s)))
                .unwrap_or_default();
            format!(
                "เห็นคำว่า {}{} แต่ยังไม่ชัดว่ากำลังพูดถึงใคร ช่วยระบุคนและบอกประโยคเต็มอีกครั้งครับ",
                quote(head),
                extra
            )
        }
        Restate => "ผมยังเชื่อมส่วนต่าง ๆ ของประโยคได้ไม่ครบ ช่วยบอกใหม่เป็นประโยคเต็มได้ไหมครับ".into(),
    }
}

// นโยบายแสดง RAW กลางสำหรับคำอธิบายและคำถามกลับ รักษา UTF-8 และเครื่องหมายภาษาไทย
// แสดงตัวเชื่อมที่มีหน้าที่ทางภาษาด้วยรหัส ส่วนตัวกำกับทิศทางและรูปแบบที่ซ่อนอยู่ใช้เครื่องหมายแทน
fn hidden(c: char) -> bool {
    c.is_control()
        || matches!(c,
        '\u{ad}'|'\u{600}'..='\u{605}'|'\u{61c}'|'\u{6dd}'|'\u{70f}'|'\u{890}'..='\u{891}'|'\u{8e2}'|
        '\u{180e}'|'\u{200b}'..='\u{200f}'|'\u{2028}'..='\u{202e}'|'\u{2060}'..='\u{206f}'|
        '\u{feff}'|'\u{fff9}'..='\u{fffb}'|'\u{110bd}'|'\u{110cd}'|'\u{13430}'..='\u{1343f}'|
        '\u{1bca0}'..='\u{1bca3}'|'\u{1d173}'..='\u{1d17a}'|'\u{e0001}'|'\u{e0020}'..='\u{e007f}')
}

// เครื่องหมายที่ผู้สร้างคำตอบใส่ผ่านได้ ส่วน RAW ที่ฝังในคำอ้างต้องป้องกันขอบซ้อน
fn display_text(raw: &str, structural: bool) -> String {
    let mut out = String::with_capacity(raw.len());
    for c in raw.chars() {
        match c {
            '\u{200c}' => out.push_str("[U+200C]"),
            '\u{200d}' => out.push_str("[U+200D]"),
            '«' | '»' if !structural => out.push('�'),
            _ if hidden(c) => out.push('�'),
            _ => out.push(c),
        }
    }
    out
}
fn display_raw(raw: &str) -> String {
    display_text(raw, false)
}
fn display_response(raw: String) -> String {
    if raw.chars().any(hidden) {
        display_text(&raw, true)
    } else {
        raw
    }
}
// ผลประเมินผูกกับ Turn ที่อ่านอยู่ ไม่ใช่สิทธิ์เปลี่ยน Session
#[derive(Debug)]
enum Sufficiency<'a> {
    Unselected {
        status: &'a Status,
        paths: Vec<anchors::FragmentUse<'a>>,
    },
    Selected(&'a Candidate, FullUse<'a>),
}

#[derive(Debug)]
enum FullUse<'a> {
    ResponseOnly(Plan),
    Semantic {
        reply: Plan,
        proposed: Change,
    },
    Dispute(&'a Possession, Conflict),
    CurrentCount {
        target: &'a Possession,
        known: Option<u32>,
    },
}

fn assess<'a>(t: &'a Turn, s: &Session) -> Sufficiency<'a> {
    let Some(c) = &t.chosen else {
        return Sufficiency::Unselected {
            status: &t.status,
            paths: if matches!(t.status, Status::Partial | Status::Ambiguous) {
                t.fragments_for_response()
            } else {
                Vec::new()
            },
        };
    };
    let action = match &c.frame {
        Frame::Target(_) => FullUse::ResponseOnly(Plan::Clarify),
        Frame::Explanation(_) => FullUse::ResponseOnly(Plan::Explain),
        _ if let Some(r) = &t.reasoning => FullUse::ResponseOnly(Plan::Reasoned(r.verdict)),
        _ if c.act == Act::Hypothesis => FullUse::ResponseOnly(Plan::Conditional),
        Frame::Possession(f) => {
            let question = matches!(c.act, Act::AskCount | Act::AskWhether);
            if let Some(reason) = s.count_conflict(c) {
                FullUse::Dispute(f, reason)
            } else if !c.uses_current_count() {
                FullUse::ResponseOnly(if question {
                    Plan::Unknown
                } else {
                    Plan::Describe
                })
            } else {
                let known = s.usable_fact(&f.roles).map(|f| f.count);
                // ยอดที่โต้แย้งไม่ให้สิทธิ์ตั้งเป้าแก้ไข แม้จะเข้าใจคำถาม
                if question && known.is_none() && s.count(&f.roles).is_some() {
                    FullUse::ResponseOnly(Plan::Unknown)
                } else {
                    FullUse::CurrentCount { target: f, known }
                }
            }
        }
        _ => {
            let plan = match (&c.frame, c.act) {
                (Frame::Contact, Act::Greet) => Plan::Greet,
                (Frame::Contact, Act::Acknowledge) => Plan::Acknowledge,
                (Frame::Contact, Act::Thank) => Plan::Welcome,
                (Frame::Assistant(Attribute::Understanding), Act::AskWhether) => {
                    Plan::Inform(Attribute::Understanding)
                }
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

            let (reply, proposed) = if matches!(c.frame, Frame::Contact) {
                (plan, Change::Keep)
            } else {
                memory::semantic_plan(t, c, plan)
            };
            FullUse::Semantic { reply, proposed }
        }
    };
    Sufficiency::Selected(c, action)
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
    let assessment = assess(t, s);
    #[cfg(test)]
    anchors::cu1a::capture(&assessment);
    let (c, f, known) = match assessment {
        Sufficiency::Unselected { status, paths } => {
            if let Some(p) = &t.pending {
                let plan = if p.kind == Clarification::CountTarget {
                    Plan::Clarify
                } else {
                    Plan::Prompt(p.kind.clone())
                };
                return (plan, proposal(Change::Clear));
            }
            let plan = match status {
                Status::Incomplete => Plan::Retry,
                Status::Partial | Status::Ambiguous
                    if t.sc1_scope
                        && t.candidates.is_empty()
                        && t.issues.is_empty()
                        && let Some(request) = t.count_question(&paths) =>
                {
                    Plan::AskMissing(request)
                }
                Status::Partial if let Some(request) = t.shared_knowledge_request(&paths) => {
                    Plan::AskMissing(request)
                }
                Status::Partial => paths[0].request(t),
                Status::Ambiguous if let Some(request) = t.competition_question() => {
                    Plan::AskMissing(request)
                }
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
        }
        Sufficiency::Selected(_, FullUse::ResponseOnly(plan)) => {
            return (plan, proposal(Change::Clear));
        }
        Sufficiency::Selected(_, FullUse::Semantic { reply, proposed }) => {
            return (reply, proposal(proposed));
        }
        Sufficiency::Selected(c, FullUse::Dispute(f, reason)) => {
            return (
                Plan::Dispute,
                proposal(Change::Dispute {
                    candidate: Box::new(c.clone()),
                    roles: f.roles.clone(),
                    reason,
                }),
            );
        }

        Sufficiency::Selected(c, FullUse::CurrentCount { target, known }) => (c, target, known),
    };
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
        (Act::AskWhether, Quantity::Unspecified) if known.is_none() && t.mention_turn.is_some() => {
            (Plan::Mentioned, Change::Clear)
        }
        (Act::AskWhether, Quantity::Unspecified) => (
            known.map_or(Plan::Unknown, |n| Plan::Matches(n > 0)),
            Change::Clear,
        ),
        (Act::AskCount, _) => (
            known.map_or(Plan::Unknown, Plan::Recall),
            Change::Focus {
                candidate: Box::new(c.clone()),
                roles: f.roles.clone(),
            },
        ),
        (Act::AskWhether, Quantity::Exact(n)) => (
            known.map_or_else(
                || {
                    if t.mention_turn.is_some() {
                        Plan::Mentioned
                    } else {
                        Plan::Unknown
                    }
                },
                |k| Plan::Matches(k == *n),
            ),
            Change::Focus {
                candidate: Box::new(c.clone()),
                roles: f.roles.clone(),
            },
        ),
        _ => (Plan::Decline, Change::Clear),
    };
    (plan, proposal(change))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn temporal_position_every_time_form_and_only_adjacent_fragments() {
        let lex = Lexicon::load("วันก่อน time past -\nวันก่อนโน้น time past -").unwrap();
        // กวาดรูปเวลาที่คลังรับจริงและรูปที่สร้างเฉพาะขาออก
        let mut forms: std::collections::BTreeSet<_> = lex
            .response_words()
            .filter(|r| r.class == Class::Time)
            .map(|r| r.surface.as_str())
            .collect();
        for word in response_times() {
            forms.insert(word);
        }
        for word in forms {
            let name = format!("{word}ฟ้า");
            let middle = format!("ดาว{word}ฟ้า");
            for when in ["", "วันก่อน", "ในอดีต ", "วันนี้ "]
            {
                for len in 1..=4 {
                    for i in 0..len {
                        let slot = NameSlot::Predicate(when, "ไม่ร้อน").member(i, len);
                        assert_eq!(slot.render(&lex, &name), format!("«{name}»"));
                        assert_eq!(slot.render(&lex, &middle), middle);
                        let fragment = if i == 0 && when == "วันก่อน" {
                            "«โน้นฟ้า»"
                        } else {
                            "โน้นฟ้า"
                        };
                        assert_eq!(slot.render(&lex, "โน้นฟ้า"), fragment);
                        let suffix = if i + 1 == len {
                            "«ฟ้าอาจ»"
                        } else {
                            "ฟ้าอาจ"
                        };
                        assert_eq!(slot.render(&lex, "ฟ้าอาจ"), suffix);
                    }
                }
            }
        }
    }

    #[test]
    fn boundary_coverage_prefix_budget_and_overlapping_words() {
        let lex = Lexicon::load("มิ negation not -\nมิทราบว่า uncertainty unknown -").unwrap();
        let clause = |row: &Evidence| scope_position(row.class) == Some(ScopePosition::Clause);
        let name = "มิทราบว่าดาว";
        let mut remaining = 100;
        assert_eq!(
            lex.matches_response_prefix(name, &mut remaining, clause),
            Some(true)
        );
        let cost = 100 - remaining;
        for mut budget in 0..cost {
            assert_eq!(lex.matches_response_prefix(name, &mut budget, clause), None);
        }
        assert_eq!(
            lex.matches_response_prefix(name, &mut remaining, clause),
            Some(true)
        );
        assert_eq!(
            lex.matches_response_prefix("มิทราบดาว", &mut remaining, clause),
            Some(false)
        );
        assert_eq!(
            lex.matches_response_prefix("ดาวมิทราบว่าฝน", &mut remaining, clause),
            Some(false)
        );
    }

    #[test]
    fn response_literal_round_trip_inside_place() {
        for name in ["เอ«บี»", "ฟ้า»", "«ฝน", "เอ»«บีไม่"] {
            let text = format!("«ที่บ้าน{}ร้อน»", display_name(name));
            let inner = text
                .strip_prefix("«ที่บ้าน«")
                .unwrap()
                .strip_suffix("»ร้อน»")
                .unwrap();
            let mut chars = inner.chars();
            let mut decoded = String::new();
            while let Some(c) = chars.next() {
                if matches!(c, '«' | '»') {
                    assert_eq!(chars.next(), Some(c));
                }
                decoded.push(c);
            }
            assert_eq!(decoded, name);
        }
    }

    #[test]
    fn ux03_semantic_label_preserves_delimiter_data() {
        // จำลองค่าในชั้นแสดงผลเท่านั้น ไวยากรณ์ปัจจุบันไม่รับ « » ซ้อน
        let e = Engine::default();
        let mut s = Session::default();
        e.turn(&mut s, "เพื่อนผมชื่อ«กานต์»");
        let t = e.analyze(&s, "ใครร้อนบ้าง");
        let view = RealizationView::new(&e, &t, Some(&s));
        let mut entry = Entry {
            current: Value::Report(Report {
                datum: Datum::Label("เอ«บี»".into()),
                status: UseStatus::Usable,
                source: Source::UserReported,
                turn: 1,
                scope: vec![],
            }),
            previous: None,
        };
        assert_eq!(view.current_label(&entry), Some("เอ«บี»"));
        if let Value::Report(r) = &mut entry.current {
            r.status = UseStatus::Disputed(1);
        }
        assert_eq!(view.current_label(&entry), None);
    }

    #[test]
    fn ux02_requires_both_paths_and_current_labels() {
        let e = Engine::default();
        let mut s = Session::default();
        for raw in [
            "มาลีชื่อ«มาลี»",
            "มาลีเปลี่ยนชื่อเป็น«ฟ้า»",
            "เพื่อนผมชื่อ«มาลี»",
            "เพื่อนผมชื่อ«เมื่อวานมาลี»",
        ] {
            e.turn(&mut s, raw);
        }
        let mut t = e.analyze(&s, "เมื่อวานมาลีรู้สึกอย่างไร");
        let question =
            |turn: &Turn| RealizationView::new(&e, turn, Some(&s)).temporal_clarification();
        assert!(question(&t).is_some());
        let r = t.identity_readings.pop().unwrap();
        assert!(question(&t).is_none());
        t.identity_readings.push(r);
        t.predicate_readings[0].scope.clear();
        assert!(question(&t).is_none());
        t.predicate_readings[0]
            .scope
            .push(Operator::Temporal(Time::Past));
        t.clarification_sources.producers.clear();
        assert!(question(&t).is_none());
    }

    fn provenance_turn(e: &Engine, names: &[&str], raw: &str) -> Turn {
        let mut s = Session::default();
        for name in names {
            assert_eq!(
                e.turn(&mut s, &format!("เพื่อนผมชื่อ«{name}»")).plan,
                Plan::Named
            );
        }
        assert_eq!(
            e.turn(&mut s, "เหนื่อยมาก").plan,
            Plan::Prompt(Clarification::Experiencer)
        );
        let t = e.turn(&mut s, raw);
        assert_eq!((&t.status, &t.plan), (&Status::Ambiguous, &Plan::Clarify));
        assert!(t.chosen.is_none() && t.query.is_none() && t.reports.is_empty());
        assert!(t.pending_before.is_some() && t.pending.is_none() && s.pending().is_none());
        assert!(t.focus_after.is_none() && t.topic_after.is_none() && t.proof_source.is_none());
        assert_eq!(t.context_after, t.context_before + 1);
        assert_eq!(t.revision_before, t.revision_after);
        let next = e.turn(&mut s, "«มาลี»");
        assert!(next.pending_before.is_none() && next.chosen.is_none());
        assert_eq!(next.revision_after, t.revision_before);
        t
    }

    #[test]
    fn fc2_integrity_dedup_answer_force() {
        let e = Engine::default();
        for names in [&["แสงไหม"][..], &["แสง", "แสงไหม"], &["แสงไหม", "แสง"]]
        {
            let t = provenance_turn(&e, names, "แสงไหม");
            assert_eq!(t.issues, [ReferenceIssue::CompetingIntent]);
            assert!(!t.referent_intents.is_empty());
            assert!(
                t.candidates
                    .iter()
                    .any(|c| c.reference == Reference::Answer && c.act == Act::Assert)
            );
            assert_eq!(
                t.rules.contains(&"context.person_question"),
                names.len() == 2
            );
            assert_eq!(t.clarification_cause(), ClarificationCause::Referent);
            use ClarificationSource::*;
            assert!(t.clarification_sources.producers.contains(&AnswerIntent));
            assert_eq!(
                t.clarification_sources.producers.contains(&PersonQuestion),
                names.len() == 2
            );
            assert!(t.response.contains("กำลังระบุบุคคล"));
            assert_eq!(
                t.rules
                    .iter()
                    .filter(|r| **r == "context.referent_force")
                    .count(),
                1
            );
        }
    }

    #[test]
    fn fc2_integrity_answer_actors() {
        let t = provenance_turn(&Engine::default(), &["มาลีครับ"], "มาลีครับ");
        assert_eq!(t.issues, [ReferenceIssue::CompetingActors]);
        assert_eq!(t.identity_readings.len(), 2);
        assert_ne!(t.identity_readings[0].person, t.identity_readings[1].person);
        assert_eq!(
            t.response,
            "ยังแยกชื่อกับส่วนอื่นของข้อความไม่ได้ จึงไม่ได้บันทึกครับ กรุณาบอกเรื่องเดิมอีกครั้งโดยระบุบุคคลให้ชัดเจน"
        );
        assert_eq!(t.clarification_cause(), ClarificationCause::Referent);
    }

    #[test]
    fn fc2_integrity_relation_vs_missing_topic() {
        let e = Engine::default();
        let mut s = Session::default();
        let t = e.turn(&mut s, "เขาชื่ออะไร");
        assert_eq!(t.issues, [ReferenceIssue::CompetingActors]);
        assert!(t.topic_before.is_none());
        assert_eq!(t.clarification_cause(), ClarificationCause::Undetermined);
        for raw in ["เพื่อนผมชื่อ«หยก»", "เพื่อนผมชื่อ«แก้ว»"]
        {
            assert_eq!(e.turn(&mut s, raw).plan, Plan::Named);
        }
        let t = e.turn(&mut s, "เพื่อนผมชื่ออะไร");
        assert_eq!(t.issues, [ReferenceIssue::CompetingActors]);
        assert!(t.chosen.is_none() && t.response.contains("หมายถึงใคร"));
        assert_eq!(t.clarification_cause(), ClarificationCause::Referent);
    }

    #[test]
    fn fc2_integrity_producer_orders() {
        let mut rows = [
            "ซซหมารวม feel feel -",
            "กี่เล่ม what what -",
            "ซซหมารวม motion go -",
            "ซซ verb possess -",
        ];
        for _ in 0..2 {
            let e = Engine::with_resources(&rows.join("\n")).unwrap();
            rows.reverse();
            let raw = "ผมซซหมารวมกี่เล่ม";
            let t = e.turn(&mut Session::default(), raw);
            assert_eq!(t.clarification_cause(), ClarificationCause::Predicate);
            for (input, marker) in [
                (raw, "context.referent_force"),
                ("ผมซซหมารวมกี่เล่ม?", "context.person_question"),
            ] {
                let t = provenance_turn(&e, &[raw], input);
                let pos = |rule| t.rules.iter().position(|r| *r == rule).unwrap();
                assert_eq!(pos(marker) < pos("state.competing_predicate"), input != raw);
                use ClarificationSource::*;
                let sources = if input == raw {
                    [StatePredicate, AnswerIntent]
                } else {
                    [PersonQuestion, StatePredicate]
                };
                assert_eq!(t.clarification_sources.producers, sources);
                assert_eq!(t.clarification_cause(), ClarificationCause::Mixed);
                assert_eq!(
                    t.response,
                    "ข้อความนี้ตีความได้หลายแบบ กรุณาอธิบายใหม่เป็นประโยคเต็มครับ"
                );
            }
        }
    }

    #[test]
    fn s0_owner_conflict_has_referent_provenance() {
        let e = Engine::default();
        let mut s = Session::default();
        for raw in ["มาลีชื่อ«มาลี»", "มาลีเปลี่ยนชื่อเป็น«ฟ้า»", "เพื่อนผมชื่อ«มาลี»"]
        {
            assert_eq!(e.turn(&mut s, raw).plan, Plan::Named);
        }
        let t = e.turn(&mut s, "มาลีมีหมากี่ตัว");
        assert_eq!(t.issues, [ReferenceIssue::CompetingActors]);
        assert_eq!(
            t.clarification_sources.producers,
            [ClarificationSource::OwnerConflict]
        );
        assert_eq!(t.clarification_cause(), ClarificationCause::Referent);
        assert!(t.chosen.is_none() && t.focus_after.is_none());
    }

    #[test]
    fn fc2_integrity_shared_actors() {
        use ClarificationSource::*;
        let t = provenance_turn(&Engine::default(), &["แสง", "แสง", "แสงครับ"], "แสงครับ");
        assert_eq!(t.issues, [ReferenceIssue::CompetingActors]);
        assert_eq!(t.clarification_sources.producers, [SameName, AnswerActors]);
        assert_eq!(t.clarification_cause(), ClarificationCause::Referent);
        assert!(t.response.contains("หลายคน"));
    }

    #[test]
    fn fc2_integrity_mixed_actor_sources() {
        use ClarificationSource::*;
        let e = Engine::with_resources("เพื่อนผม owner speaker -\nชื่อ feel feel -\nชื่อ motion go -")
            .unwrap();
        let mut s = Session::default();
        for raw in ["เพื่อน ผมชื่อ«แสง»", "เพื่อน ผมชื่อ«แก้ว»"]
        {
            assert_eq!(e.turn(&mut s, raw).plan, Plan::Named);
        }
        let t = e.turn(&mut s, "เพื่อนผมชื่ออะไร");
        assert_eq!(
            t.clarification_sources.producers,
            [RelatedPeople, StatePredicate]
        );
        assert_eq!(t.clarification_cause(), ClarificationCause::Mixed);
        assert_eq!(t.issues, [ReferenceIssue::CompetingActors]);
    }

    #[test]
    fn fc2_integrity_topic_and_label() {
        use ClarificationSource::*;
        let e = Engine::default();
        for (raw, source) in [("เขาชื่ออะไร", NameTopic), ("เขาชอบอะไร", ContextTopic)]
        {
            let mut s = Session::default();
            e.turn(&mut s, "เพื่อนผมชื่อ«แสง»");
            e.turn(&mut s, "น้องผมชื่อ«แก้ว»");
            let t = e.turn(&mut s, raw);
            assert!(t.topic_before.as_ref().unwrap().competitor.is_some());
            assert_eq!(t.clarification_sources.producers, [source]);
            assert_eq!(t.clarification_cause(), ClarificationCause::Referent);
            assert!(t.chosen.is_none() && t.response.contains("หมายถึงใคร"));
        }
        let mut s = Session::default();
        e.turn(&mut s, "เพื่อนผมชื่อ«ผมฟ้า»");
        let t = e.turn(&mut s, "ผมฟ้าเหนื่อย");
        assert_eq!(t.clarification_sources.producers, [LabelIntent]);
        assert_eq!(t.clarification_cause(), ClarificationCause::Referent);
        assert!(t.chosen.is_none() && t.response.contains("หากเป็นชื่อ"));
    }

    #[test]
    fn fc2_integrity_transfer_label() {
        let e = Engine::default();
        let mut s = Session::default();
        e.turn(&mut s, "เพื่อนผมชื่อ«นอนพักผ่อน»");
        let t = e.turn(&mut s, "ผมให้แมวนอนพักผ่อน");
        assert!(!t.predicate_readings.is_empty());
        assert_eq!(
            t.clarification_sources.producers,
            [ClarificationSource::TransferRecipient]
        );
        assert!(t.response.contains("หากเป็นชื่อ"));
        assert_eq!(t.clarification_cause(), ClarificationCause::Referent);
    }

    #[test]
    fn fc2_s2_provenance_survives_shared_issue() {
        use ClarificationCause::*;
        let e = Engine::with_resources("อ่าน feel feel -").unwrap();
        let mut s = Session::default();
        let q = "ผมอ่านอะไร?";
        let t = e.turn(&mut s, q);
        assert_eq!(t.clarification_cause(), Predicate);
        e.turn(&mut s, "เพื่อนผมชื่อ«ผมอ่านอะไร»");
        e.turn(&mut s, "เหนื่อยมาก");
        let t = e.turn(&mut s, q);
        assert_eq!(t.clarification_cause(), Mixed);
        assert_eq!(t.plan, Plan::Clarify);
        assert!(t.chosen.is_none() && t.pending.is_none());
        e.turn(&mut s, "เหนื่อยมาก");
        let mut t = e.turn(&mut s, "มาลี?");
        assert_eq!(t.clarification_cause(), Referent);
        // จำลองหลักฐานที่มาหาย แต่ยังมี Issue เดิม ห้ามเดาว่ากำลังตอบชื่อ
        t.rules.retain(|r| *r != "context.person_question");
        assert_eq!(t.clarification_cause(), Referent);
        assert_eq!(
            t.clarification_sources.producers,
            [ClarificationSource::PersonQuestion]
        );
        t.clarification_sources.producers.clear();
        assert!(t.issues.contains(&ReferenceIssue::CompetingIntent));
        assert_eq!(t.clarification_cause(), Undetermined);
        assert_eq!(
            e.realize(&t, ReportEvidence::Other),
            "ข้อความนี้ตีความได้หลายแบบ กรุณาอธิบายใหม่เป็นประโยคเต็มครับ"
        );
    }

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

#[cfg(test)]
mod authority_tests {
    use super::*;

    fn focus_roles(change: &mut Change) -> &mut Roles {
        let Change::Focus { roles, .. } = change else {
            panic!("ต้องเสนอหัวข้อจำนวน")
        };
        roles
    }

    #[test]
    fn redirected_question_must_not_authorize_next_correction() {
        let e = Engine::default();
        let mut s = Session::default();
        e.turn(&mut s, "ผมมีแมวสองตัว");
        e.turn(&mut s, "มาลีมีแมวสี่ตัว");
        let mut t = e.analyze(&s, "ผมมีแมวกี่ตัว");
        let (plan, mut p) = prepare(&t, &s);
        assert_eq!(plan, Plan::Recall(2));
        t.plan = plan;
        focus_roles(&mut p.change).owner = Entity::Person("malee".into());
        let rejected = e.finish(&mut s, t, p);
        let next = e.turn(&mut s, "แก้เป็นสามตัว");
        assert_eq!(
            (
                s.fact("speaker", "cat").unwrap().count,
                s.fact("malee", "cat").unwrap().count
            ),
            (2, 4),
            "แผน {:?} → {:?}",
            rejected.plan,
            next.plan
        );
        assert_eq!(rejected.plan, Plan::Retry);
        assert!(rejected.focus_after.is_none() && rejected.pending.is_none());
        assert_eq!((rejected.context_after, rejected.revision_after), (2, 2));
        assert_eq!((next.context_after, next.revision_after), (3, 2));
        assert_eq!(next.plan, Plan::Clarify);
    }

    #[test]
    fn focus_requires_the_selected_question_and_its_live_fact() {
        let e = Engine::default();
        let mut s = Session::default();
        for raw in ["ผมมีแมวสองตัว", "มาลีมีแมวสองตัว", "ผมมีหมาสองตัว"]
        {
            e.turn(&mut s, raw);
        }
        for raw in ["ผมมีแมวกี่ตัว", "ผมมีแมวสองตัวไหม"]
        {
            for defect in 0..8 {
                let t = e.analyze(&s, raw);
                let mut p = prepare(&t, &s).1;
                if defect >= 3 {
                    let Change::Focus { candidate: c, .. } = &mut p.change else {
                        panic!()
                    };
                    match defect {
                        3 => c.fact_turn = Some(2),
                        4 => c.scope.push(Operator::Temporal(Time::Past)),
                        5 => c.focus_turn = Some(3),
                        6 => c.reference = Reference::ThirdPerson,
                        _ => {
                            c.act = if c.act == Act::AskWhether {
                                Act::AskCount
                            } else {
                                Act::AskWhether
                            }
                        }
                    }
                }
                match defect {
                    0 => focus_roles(&mut p.change).owner = Entity::Person("malee".into()),
                    1 => focus_roles(&mut p.change).item = "dog".into(),
                    2 => p.source = None,

                    _ => {}
                }
                assert!(s.validate(p).is_none(), "{raw} แบบ {defect}");
            }
        }
    }

    #[test]
    fn focus_cannot_be_reused_or_moved_between_snapshots() {
        let e = Engine::default();
        let mut s = Session::default();
        let mut other = Session::default();
        let ask = |s: &Session| e.analyze(s, "ผมมีแมวกี่ตัว");
        let t = ask(&s);
        assert!(other.validate(prepare(&t, &s).1).is_none());
        assert!(other.validate(prepare(&t, &other).1).is_none());
        let stale = prepare(&t, &s).1;
        s.reset();
        assert!(s.validate(stale).is_none());
        let first = ask(&s);
        let replay = prepare(&first, &s).1;
        s.validate(prepare(&first, &s).1).unwrap().commit();
        assert!(s.validate(replay).is_none());
        assert!(s.validate(prepare(&first, &s).1).is_none());
    }

    #[test]
    fn report_and_correction_require_original_fact_turn() {
        let e = Engine::default();
        let mut s = Session::default();
        e.turn(&mut s, "ผมมีแมวสองตัว");
        for raw in ["ผมมีแมวสามตัว", "แก้เป็นสามตัว", "หมาอีกสามตัว"]
        {
            let mut p = prepare(&e.analyze(&s, raw), &s).1;
            let Change::Report { candidate, .. } = &mut p.change else {
                panic!()
            };
            candidate.fact_turn = Some(77);
            assert!(s.validate(p).is_none(), "{raw}");
        }
    }

    #[test]
    fn paired_concept_and_frame_cannot_redirect_values() {
        let e = Engine::default();
        let mut s = Session::default();
        for (raw, old, new) in [
            ("ผมชอบชา", "tea", "coffee"),
            ("ผมมีแมว", "cat", "dog"),
            ("ผมอ่านนิยาย", "novel", "book"),
            ("ผมเหนื่อย", "tired", "happy"),
            ("มาลีชอบชา", "malee", "somchai"),
        ] {
            let mut t = e.analyze(&s, raw);
            let edge = t.evidence.iter_mut().find(|w| w.concept == old).unwrap();
            edge.concept = new.into();
            let c = t.chosen.as_mut().unwrap();
            match &mut c.frame {
                Frame::Interest { actor, .. } if old == "malee" => {
                    *actor = Entity::Person(new.into())
                }
                Frame::Interest { item, .. } => *item = new.into(),
                Frame::Possession(f) => f.roles.item = new.into(),
                Frame::Event { argument, .. } => *argument = Some(Argument::Object(new.into())),
                Frame::State { condition, .. } => *condition = new.into(),
                _ => panic!(),
            }
            t.candidates[0] = c.clone();
            let (plan, p) = prepare(&t, &s);
            t.plan = plan;
            let r = e.finish(&mut s, t, p);
            assert_eq!(r.plan, Plan::Retry, "{raw}");
            assert!(!r.response.contains("บันทึกแล้ว") && r.rules.contains(&"memory.rejected"));
            assert!(s.discourse.unquantified.is_empty() && s.memory().next().is_none());
            assert_eq!((s.revision(), r.context_after), (0, 0));
        }
    }

    #[test]
    fn selected_semantic_and_mention_edges_must_match_scan() {
        let e = Engine::default();
        let mut s = Session::default();
        for raw in ["ผมชอบชาคับ", "ผมมีแมวคับ"] {
            for defect in 0..5 {
                let mut t = e.analyze(&s, raw);
                let c = t.chosen.as_mut().unwrap();
                let edge = *c.edges.last().unwrap();
                match defect {
                    0 => t.evidence[edge].transformation = Transformation::Direct,
                    1 => t.evidence[edge].class = Class::Social,
                    2 => t.evidence[edge].span.start += 1,
                    _ => {}
                }
                let mut p = prepare(&t, &s).1;
                let (Change::Semantic(c) | Change::Mention(c)) = &mut p.change else {
                    panic!()
                };
                match defect {
                    3 => c.scope.push(Operator::Negate),
                    4 => c.act = Act::AskWhether,
                    _ => {}
                }
                assert!(s.validate(p).is_none(), "{raw} แบบ {defect}");
            }
        }
    }

    #[test]
    fn forced_selection_cannot_replace_ambiguous_or_incomplete_search() {
        for (extra, raw) in [
            ("ชา object other drink", "ผมชอบชา"),
            ("แมว noun kitten animal", "ผมมีแมวสองตัว"),
        ] {
            let e = Engine::with_resources(extra).unwrap();
            let mut s = Session::default();
            let full = e.analyze(&s, raw);
            assert_eq!(full.status, Status::Ambiguous);
            assert_eq!(full.candidates.len(), 2);
            for mut t in [e.clone().with_budget(full.steps - 1).analyze(&s, raw), full] {
                assert!(t.chosen.is_none() && !t.candidates.is_empty());
                t.candidates.truncate(1);
                t.candidates[0].decision = Decision::Selected;
                t.chosen = Some(t.candidates[0].clone());
                t.status = Status::Understood;
                let p = prepare(&t, &s).1;
                assert!(s.validate(p).is_none(), "{raw}");
            }
        }
    }

    #[test]
    fn equivalent_paths_survive_selection_and_cannot_be_dropped() {
        let e = Engine::default();
        let mut s = Session::default();
        let mut t = e.analyze(&s, "ผมมีแมวสองตัวนะครับ");
        assert_eq!(t.candidates[0].alternatives.len(), 1);
        assert!(s.validate(prepare(&t, &s).1).is_some());
        t.candidates[0].alternatives.clear();
        t.chosen = Some(t.candidates[0].clone());
        assert!(s.validate(prepare(&t, &s).1).is_none());
    }

    #[test]
    fn published_name_cannot_be_replaced_by_another_offer() {
        let e = Engine::default();
        for other in ["ผมชื่อธาร", "เพื่อนผมชื่อผา"] {
            let mut s = Session::default();
            let replacement = e.analyze(&s, other).pending.unwrap();
            let t = e.turn(&mut s, "ผมชื่อผา");
            assert_eq!(t.pending.unwrap().kind, Clarification::Name);
            s.discourse.pending = Some(replacement);
            let r = e.turn(&mut s, "ใช่ครับ");
            assert_eq!(r.revision_after, 0, "{other} {:?}", r.plan);
            assert!(s.memory().next().is_none() && !r.response.contains("ยินดี"));
        }
    }

    #[test]
    fn name_prompt_uses_the_proposal_not_an_editable_sentence() {
        let e = Engine::default();
        let mut s = Session::default();
        let mut t = e.analyze(&s, "ผมชื่อผา");
        t.pending.as_mut().unwrap().question = "คุณชื่อธารใช่ไหมครับ".into();
        let (plan, p) = prepare(&t, &s);
        t.plan = plan;
        let r = e.finish(&mut s, t, p);
        assert!(!r.response.contains("ธาร"));
        assert!(r.response.contains("ผา") || r.plan == Plan::Retry);
    }

    #[test]
    fn wording_after_delivery_is_not_name_authority() {
        let e = Engine::default();
        for wording in ["ขอยืนยันว่าคุณชื่อผานะครับ", "คุณชื่อธารใช่ไหมครับ"]
        {
            let mut s = Session::default();
            let sent = e.turn(&mut s, "ผมชื่อผา");
            assert!(sent.response.contains("ผา"));
            s.discourse.pending.as_mut().unwrap().question = wording.into();
            let r = e.turn(&mut s, "ใช่ครับ");
            assert_eq!(r.plan, Plan::Named);
            assert!(r.response.contains("ผา") && !r.response.contains("ธาร"));
        }
    }

    #[test]
    fn complete_proposal_from_another_question_cannot_grant_focus() {
        let e = Engine::default();
        let mut s = Session::default();
        for raw in ["ผมมีแมวสองตัว", "มาลีมีแมวสองตัว"]
        {
            e.turn(&mut s, raw);
        }
        let mut t = e.analyze(&s, "ผมมีแมวกี่ตัว");
        t.plan = prepare(&t, &s).0;
        let foreign = prepare(&e.analyze(&s, "มาลีมีแมวกี่ตัว"), &s).1;
        let r = e.finish(&mut s, t, foreign);
        assert_eq!(r.plan, Plan::Retry);
        assert!(r.focus_after.is_none());
    }
    #[test]
    fn altered_name_candidate_cannot_publish_confirmation() {
        let e = Engine::default();
        let mut s = Session::default();
        let mut t = e.analyze(&s, "ผมชื่อผา");
        let (plan, p) = prepare(&t, &s);
        t.plan = plan;
        let Frame::Identity { label, .. } = &mut t.candidates[0].frame else {
            panic!()
        };
        *label = Some("ธาร".into());
        let r = e.finish(&mut s, t, p);
        assert_eq!(r.plan, Plan::Retry);
        assert!(r.pending.is_none() && r.name_offer.is_none());
    }
}

#[cfg(test)]
mod motion_tests {
    use super::*;

    #[test]
    fn header_selected_motion_keeps_actor_and_header_evidence() {
        let e = Engine::default();
        let mut s = Session::default();
        e.turn(&mut s, "เพื่อนผมชื่อ«กานต์»");
        for defect in 0..4 {
            let mut t = e.analyze(&s, "ถ้าพรุ่งนี้กานต์จะไปเที่ยวสวน");
            let (plan, delta) = prepare(&t, &s);
            assert_eq!(plan, Plan::Conditional);
            t.plan = plan;
            let c = t.chosen.as_mut().unwrap();
            let edge = c
                .anchors
                .iter()
                .find(|a| a.role == Role::Actor)
                .unwrap()
                .edge;
            assert_eq!(t.evidence[edge].class, Class::Label);
            match defect {
                0 => t.identity_readings.clear(),
                1 => t.evidence[edge].span.start -= 3,
                2 => c.scope.retain(|o| !matches!(o, Operator::Temporal(_))),
                _ => c.anchors[1].role = Role::Actor,
            }
            t.candidates[0] = c.clone();
            let result = e.finish(&mut s, t, delta);
            assert_eq!(result.plan, Plan::Retry);
            assert_eq!(s.revision(), 1);
            assert!(s.pending().is_none());
        }
    }

    #[test]
    fn selected_motion_must_recompose_before_description() {
        let e = Engine::default();
        for fault in 0..10 {
            let mut s = Session::default();
            let mut t = e.analyze(&s, "ผมจะไปเที่ยวสวน");
            let (plan, delta) = prepare(&t, &s);
            t.plan = plan;
            assert!(matches!(delta.change, Change::Clear));
            let c = t.chosen.as_mut().unwrap();
            assert!(!c.writes() && c.semantic_key().is_none());
            let Frame::MotionActivity {
                actor,
                motion,
                activity,
                destination,
            } = &mut c.frame
            else {
                panic!()
            };
            match fault {
                0 => *actor = Entity::Person("malee".into()),
                1 => *activity = "run".into(),
                2 => *destination = "home".into(),
                3 => c.scope.clear(),
                4 => c.act = Act::AskWhether,
                5 => *motion = "return".into(),
                6 => t.input.push(' '),
                7 => t.evidence[c.edges[3]].span.start += 1,
                8 => {
                    *destination = "home".into();
                    t.evidence[c.edges[4]].concept = "home".into();
                }
                _ => c.anchors[3].role = Role::Destination,
            }
            t.candidates[0] = c.clone();
            let result = e.finish(&mut s, t, delta);
            assert_eq!(result.plan, Plan::Retry, "แบบ {fault}");
            assert_eq!(s.revision(), 0);
            assert!(s.memory().next().is_none());
        }
    }

    #[test]
    fn selection_cannot_move_to_a_new_session_or_turn() {
        let e = Engine::default();
        for fault in 0..4 {
            let mut s = Session::default();
            let mut t = e.analyze(&s, "ผมไปเที่ยวสวน");
            match fault {
                0 => s = Session::default(),
                1 => s.reset(),
                2 => {
                    e.turn(&mut s, "ขอบคุณ");
                }
                _ => {
                    e.turn(&mut s, "ผมมีแมวสองตัว");
                }
            }
            // สร้างข้อเสนอใหม่จาก snapshot ใหม่เพื่อแยกการตรวจ Selection ออกจากเลขรุ่นบน delta
            let (plan, delta) = prepare(&t, &s);
            t.plan = plan;
            let before = s.revision();
            assert_eq!(e.finish(&mut s, t, delta).plan, Plan::Retry);
            assert_eq!(before, s.revision());
        }
    }
}

#[cfg(test)]
mod transfer_tests {
    use super::*;
    #[test]
    fn transfer_revalidates_roles_scope_and_spans() {
        let e = Engine::default();
        for fault in 0..11 {
            let mut s = Session::default();
            e.turn(&mut s, "เพื่อนผมชื่อ«หยก»");
            let mut t = e.analyze(&s, "พรุ่งนี้ผมจะไม่ให้แมวแก่หยกห้าตัว");
            let (plan, delta) = prepare(&t, &s);
            t.plan = plan;
            assert!(matches!(delta.change, Change::Clear));
            let c = t.chosen.as_mut().unwrap();
            assert!(c.semantic_key().is_none() && !c.writes());
            let Frame::Transfer {
                giver,
                recipient,
                theme,
                quantity,
                classifier,
                ..
            } = &mut c.frame
            else {
                panic!()
            };
            match fault {
                0 => *giver = Entity::Person("malee".into()),
                1 => *recipient = Entity::Speaker,
                2 => *theme = "dog".into(),
                3 => *quantity = Quantity::Exact(7),
                4 => c.scope.retain(|o| *o != Operator::Negate),
                5 => c.scope[0] = Operator::Temporal(Time::Past),
                6 => c.scope[1] = Operator::Desire,
                7 => *classifier = None,
                8 => {
                    c.anchors
                        .iter_mut()
                        .find(|a| a.role == Role::Recipient)
                        .unwrap()
                        .role = Role::Giver
                }
                9 => t.evidence[c.edges[1]].span.end += 3,
                _ => t.identity_readings.clear(),
            }
            t.candidates[0] = c.clone();
            assert_eq!(e.finish(&mut s, t, delta).plan, Plan::Retry, "{fault}");
            assert_eq!(s.revision(), 1);
        }
    }
}

#[cfg(test)]
mod scoped_party_tests {
    use super::*;
    #[test]
    fn selected_transfer_requires_intact_outer_scope_and_recipient() {
        let e = Engine::default();
        for fault in 0..8 {
            let mut s = Session::default();
            e.turn(&mut s, "เพื่อนผมชื่อ«อยากกินอาหาร»");
            let mut t = e.analyze(&s, "พรุ่งนี้ผมจะไม่ให้แมว«อยากกินอาหาร»สองตัว");
            let (plan, delta) = prepare(&t, &s);
            t.plan = plan;
            let c = t.chosen.as_mut().unwrap();
            let party = c
                .anchors
                .iter()
                .find(|a| a.role == Role::Recipient)
                .unwrap()
                .edge;
            let Frame::Transfer {
                predicate,
                theme,
                recipient,
                ..
            } = &mut c.frame
            else {
                panic!()
            };
            match fault {
                0 => t.evidence[party].span.end -= 2,
                1 => t.evidence[c.edges[2]].concept = "desire".into(),
                2 => *predicate = "receive".into(),
                3 => c.scope.retain(|op| *op != Operator::Negate),
                4 => c.scope[1] = Operator::Possible,
                5 => *theme = "dog".into(),
                6 => *recipient = Entity::Speaker,
                _ => t.identity_readings[0].edge = c.edges[1],
            }
            t.candidates[0] = c.clone();
            let result = e.finish(&mut s, t, delta);
            assert_eq!(result.plan, Plan::Retry, "{fault}");
            assert_eq!(s.revision(), 1);
            assert!(s.pending().is_none());
        }
    }

    #[test]
    fn setting_replay_rejects_mutated_evidence() {
        let e = Engine::default();
        for (raw, total) in [
            ("วันนี้บ้านผมร้อนมาก", 6),
            ("บ้านมาลีฝนไม่ตก", 4),
            ("บ้านผมเลี้ยงแมวสองตัว", 4),
            ("ผมเลี้ยงแมวสองตัว", 1),
            ("ผมร้อนมาก", 1),
            ("ผมกินอาหาร", 1),
        ] {
            for fault in 0..total {
                let mut s = Session::default();
                let mut t = e.analyze(&s, raw);
                let (plan, delta) = prepare(&t, &s);
                t.plan = plan;
                let c = t.chosen.as_mut().unwrap();
                if c.frame.setting() {
                    assert!(
                        matches!(delta.change, Change::Clear)
                            && !c.writes()
                            && c.semantic_key().is_none()
                    )
                }
                match &mut c.frame {
                    Frame::EnvironmentalState {
                        location,
                        condition,
                    } => match fault {
                        0 => location.place = "park".into(),
                        1 => location.associate = Entity::Person("malee".into()),
                        2 => *condition = "tired".into(),
                        3 => t.evidence[c.edges[1]].span.start += 1,
                        4 => c.anchors[2].role = Role::Experiencer,
                        _ => c.scope.clear(),
                    },
                    Frame::NaturalEvent {
                        location,
                        phenomenon,
                        predicate,
                    } => match fault {
                        0 => *location = None,
                        1 => *phenomenon = "hail".into(),
                        2 => *predicate = "run".into(),
                        _ => c.scope.clear(),
                    },
                    Frame::Caretaking {
                        context,
                        theme,
                        quantity,
                        ..
                    } => match fault {
                        0 => {
                            *context = if matches!(context, CareContext::Household(_)) {
                                CareContext::Individual(Entity::Speaker)
                            } else {
                                CareContext::Individual(Entity::Person("malee".into()))
                            }
                        }
                        1 => *theme = "dog".into(),
                        2 => *quantity = Quantity::Exact(7),
                        _ => c.anchors[1].role = Role::Caretaker,
                    },
                    Frame::State { experiencer, .. } => {
                        *experiencer = Entity::Person("malee".into())
                    }
                    Frame::Event { actor, .. } => *actor = Entity::Person("malee".into()),
                    _ => panic!(),
                }
                t.candidates[0] = c.clone();
                assert_eq!(
                    e.finish(&mut s, t, delta).plan,
                    Plan::Retry,
                    "{raw} {fault}"
                );
                assert!(s.pending().is_none() && s.revision() == 0);
            }
        }
    }
}

#[cfg(test)]
mod fc1_tests {
    use super::*;

    #[test]
    fn fc1_only_validated_activity_can_be_acknowledged() {
        let e = Engine::default();
        for defect in 0..10 {
            let mut s = Session::default();
            let mut t = e.analyze(&s, "ผมเลี้ยงสัตว์");
            let (plan, mut delta) = prepare(&t, &s);
            t.plan = plan;
            match defect {
                0 => delta.base += 1,
                1 => delta.context += 1,
                2 => s.reset(),
                3 => t.input.push('ก'),
                4 => t.chosen.as_mut().unwrap().scope.push(Operator::Possible),
                5 => t.chosen.as_mut().unwrap().act = Act::AskWhether,
                6 => t.evidence[0].span.end -= 1,
                7 => t.chosen = None,
                8 => t.decompositions[0].reading.scope.push(Operator::Negate),
                _ => delta.source = None,
            }
            let r = e.finish(&mut s, t, delta);
            assert_eq!(r.plan, Plan::Retry, "{defect}");
            assert_eq!((r.revision_after, r.context_after), (0, 0));
            assert!(r.pending.is_none() && r.focus_after.is_none() && s.memory().next().is_none());
            assert!(!r.response.contains("รับข้อมูลกิจกรรม"));
        }
    }

    #[test]
    fn fc1_published_answer_requires_original_target_and_session() {
        let e = Engine::default();
        for fault in 0..4 {
            let mut s = Session::default();
            e.turn(&mut s, "ผมอ่าน");
            let mut t = e.analyze(&s, "นิยาย");
            let (plan, delta) = prepare(&t, &s);
            t.plan = plan;
            assert_eq!(t.chosen.as_ref().unwrap().reference, Reference::Answer);
            match fault {
                0 => s.discourse.pending = None,
                1 => s.discourse.pending.as_mut().unwrap().kind = Clarification::Destination,
                2 => {
                    s.reset();
                    e.turn(&mut s, "ผมอ่าน");
                }
                _ => {
                    e.turn(&mut s, "ขอบคุณ");
                }
            }
            let r = e.finish(&mut s, t, delta);
            assert_eq!(r.plan, Plan::Retry, "{fault}");
            assert!(!r.response.contains("รับข้อมูลกิจกรรม") && s.revision() == 0);
        }
    }

    #[test]
    fn fc1_output_failure_retains_fact_without_publishing_prompt() {
        let e = Engine::default();
        let mut s = Session::default();
        for (raw, f) in [
            ("ผมเลี้ยงสัตว์", 1),
            ("ผมเลี้ยงสัตว์", 1),
            ("ผมไม่เลี้ยงสัตว์", 2),
            ("ผมอ่าน", 2),
        ] {
            let result = e.turn_with_output(&mut s, raw, |line| Err(line.to_owned()));
            assert!(!result.unwrap_err().is_empty());
            assert_eq!(s.revision(), f);
            assert!(s.pending().is_none() && s.discourse.proof.is_none());
        }
        assert_eq!(e.turn(&mut s, "นิยาย").revision_after, 2);
        assert_eq!(e.turn(&mut s, "ผมเลี้ยงสัตว์ไหม").plan, Plan::Matches(false));
    }
}

#[cfg(test)]
mod partial_clarification_tests {
    use super::*;

    fn safe(text: &str) {
        assert!(text.contains("ประโยคเต็ม"), "{text}");
        for word in [
            "ใคร",
            "ระบุบุคคล",
            "ผู้กระทำ",
            "ผู้ประสบ",
            "บันทึก",
            "คุณได้",
            "แล้ว",
            "เหนื่อย",
            "วิ่ง",
            "คุณอยาก",
            "ตอบสั้น",
            "ตอบเพียง",
            "คุณรู้สึก",
            "ลืม",
        ] {
            assert!(!text.contains(word), "{text}");
        }
    }

    fn neutral(text: &str) {
        safe(text);
        for word in [
            "จุดหมาย",
            "ความรู้สึก",
            "กรรม",
            "สิ่งที่",
            "กิจกรรม",
            "ความต้องการ",
            "«",
        ] {
            assert!(!text.contains(word), "{text}");
        }
    }

    fn check(e: &Engine, s: &mut Session, raw: &str, role: Role) -> Turn {
        let before = s.revision();
        let t = e.turn(s, raw);
        assert_eq!(t.status, Status::Ambiguous, "{raw}");
        assert_eq!(t.plan, Plan::Clarify);
        assert!(t.candidates.is_empty() && t.chosen.is_none() && t.selection.is_none());
        assert!(interpret::SelectedPath::capture(&t).is_none());
        assert_eq!((t.revision_before, t.revision_after), (before, before));
        assert_eq!(t.context_after, t.context_before + 1);
        assert!(t.query.is_none() && t.reports.is_empty() && t.proof_source.is_none());
        assert!(t.pending.is_none() && s.pending().is_none() && t.focus_after.is_none());
        assert!(t.partials.len() >= 2);
        for p in &t.partials {
            let a = &p.anchors[0];
            let w = &t.evidence[a.edge];
            assert_eq!(a.role, role);
            assert!(!p.missing.contains(&role));
            assert_eq!(w.class, Class::Owner);
            assert_eq!(Entity::named(&w.concept), Entity::Speaker);
            assert_eq!(t.input.get(w.span.clone()), Some(w.surface.as_str()));
        }
        let next = e.turn(s, "นิยาย");
        assert!(next.chosen.is_none() && s.pending().is_none());
        assert_eq!(s.revision(), before);
        safe(&t.response);
        t
    }

    #[test]
    fn red_01_s07_6() {
        let e = Engine::default();
        let mut s = Session::default();
        e.turn(&mut s, "ผมไปสวน");
        let t = check(&e, &mut s, "ผมไปเที่ยวสวนหรือยัง", Role::Actor);
        assert!(
            t.partials
                .iter()
                .all(|p| p.request == Request::Explain(39..60))
        );
        neutral(&t.response);
    }

    #[test]
    fn red_02_s31_6() {
        let e = Engine::default();
        let mut s = Session::default();
        e.turn(&mut s, "ผมเหนื่อยมาก");
        let t = e.turn(&mut s, "ผมรู้สึกอะไร");
        assert_eq!(
            (&t.status, &t.plan),
            (&Status::Understood, &Plan::Retrieved)
        );
        assert_eq!((t.revision_before, t.revision_after), (1, 1));
        assert_eq!((t.context_before, t.context_after), (1, 2));
        assert!(
            t.pending.is_none()
                && s.pending().is_none()
                && t.focus_after.is_none()
                && t.topic_after.is_none()
        );
        assert!(t.proof_source.is_none() && s.discourse.proof.is_none());
        let c = t.chosen.as_ref().unwrap();
        assert_eq!(c.fact_turn, Some(1));
        assert!(c.semantic_key().is_none() && !c.writes());
        assert!(interpret::SelectedPath::capture(&t).is_some());
        assert_eq!(t.query.as_ref().unwrap().role, Role::Condition);
        assert!(t.response.contains("เหนื่อยมาก") && t.response.contains("เคยบอก"));
        assert!(e.turn(&mut s, "นิยาย").chosen.is_none());
        assert_eq!(s.revision(), 1);
    }

    #[test]
    fn red_03_s41_3() {
        let e = Engine::default();
        let mut s = Session::default();
        e.turn(&mut s, "ผมอยากวิ่ง");
        let t = check(&e, &mut s, "ผมอยากทำอะไร", Role::Actor);
        assert!(t.partials.iter().all(|p| {
            p.anchors
                .iter()
                .any(|a| a.role == Role::Operator && t.evidence[a.edge].concept == "desire")
        }));
        neutral(&t.response);
    }

    #[test]
    fn missing_pronoun_actor_keeps_specialized_question() {
        let t = Engine::default().turn(&mut Session::default(), "เขาอ่านอะไร");
        assert_eq!(t.plan, Plan::Clarify);
        assert!(
            t.partials.len() >= 2
                && t.partials.iter().all(|p| p.missing.contains(&Role::Actor)
                    && p.anchors.iter().any(
                        |a| a.role == Role::Actor && t.evidence[a.edge].class == Class::Pronoun
                    ))
        );
        assert!(t.response.contains("ใคร") && t.response.contains("ประโยคเต็ม"));
        assert!(t.chosen.is_none() && t.pending.is_none() && t.revision_after == 0);
    }

    #[test]
    fn specialized_and_published_only() {
        let e = Engine::default();
        let mut s = Session::default();
        let t = e.turn(&mut s, "จะไม่ไปเที่ยวสวน");
        assert!(t.response.contains("ใคร") && t.response.contains("ประโยคเต็ม"));
        assert!(s.pending().is_none());
        e.turn(&mut s, "ผมอ่าน");
        assert!(s.pending().is_some());
        assert!(e.turn(&mut Session::default(), "นิยาย").chosen.is_none());
        assert_eq!(e.turn(&mut s, "นิยาย").revision_after, 1);
        e.turn(&mut s, "ผมอ่าน");
        assert!(s.pending().is_some());
        e.turn(&mut s, "ผมไปอะไร");
        assert!(s.pending().is_none());
        assert!(e.turn(&mut s, "นิยาย").chosen.is_none());
    }

    #[test]
    fn exhausted_search_never_claims_agreement() {
        let raw = "ผมอ่านอะไร";
        let t = Engine::default().turn(&mut Session::default(), raw);
        for e in [
            Engine::default().with_budget(t.steps - 1),
            Engine::default().with_work_limits(t.work.partial - 1, 256, 2048),
            Engine::default().with_work_limits(2048, t.work.expansion - 1, 2048),
            Engine::default().with_work_limits(2048, 256, t.work.grouping - 1),
        ] {
            let r = e.turn(&mut Session::default(), raw);
            assert_eq!((r.status, r.plan), (Status::Incomplete, Plan::Retry));
            assert!(r.pending.is_none() && r.chosen.is_none() && r.revision_after == 0);
        }
    }

    #[test]
    fn shared_targets_transfer_and_order() {
        let e=Engine::with_resources("ข้าพเจ้า owner speaker -\nสำรวจ transitive explore readable\nเหิน motion soar -\nสัมผัสใจ feel feel -").unwrap();
        for raw in ["ดิฉันสัมผัสใจอะไร", "ฉัน รู้สึก อะไรครับ"]
        {
            let mut s = Session::default();
            let t = e.turn(&mut s, raw);
            assert_eq!((&t.status, &t.plan), (&Status::Understood, &Plan::Unknown));
            assert_eq!(t.query.as_ref().unwrap().role, Role::Condition);
            assert!(matches!(
                t.chosen.as_ref().unwrap().frame,
                Frame::StateInquiry {
                    experiencer: Entity::Speaker
                }
            ));
            assert!(
                t.reports.is_empty()
                    && t.pending.is_none()
                    && t.focus_after.is_none()
                    && t.proof_source.is_none()
            );
            assert_eq!((t.revision_after, t.context_after), (0, 1));
            assert_eq!(e.realize(&t, ReportEvidence::Other), t.response);
        }
        for (raw, role, missing, target) in [
            ("ผมไปอะไร", Role::Actor, Role::Destination, "จุดหมาย"),
            ("ฉันเหินอะไร", Role::Actor, Role::Destination, "จุดหมาย"),
            ("ข้าพเจ้าสำรวจอะไร", Role::Actor, Role::Object, "สิ่งที่"),
            ("ผมกินอะไร", Role::Actor, Role::Object, "สิ่งที่"),
            ("ฉันทานอะไรครับ", Role::Actor, Role::Object, "สิ่งที่"),
        ] {
            let mut t = check(&e, &mut Session::default(), raw, role);
            assert!(t.partials.iter().all(|p| p.missing == [missing]));
            assert!(t.response.contains(target), "{raw}: {}", t.response);
            t.partials.reverse();
            assert_eq!(e.realize(&t, ReportEvidence::Other), t.response);
        }
    }

    #[test]
    fn rival_paths_cannot_supply_each_others_roles() {
        // คำเดียวกันมีทางกริยาหลายชนิด แต่ละทางขาดบทบาทต่างกัน
        let e =
            Engine::with_resources("ล่อง motion glide -\nล่อง transitive examine readable").unwrap();
        let mut t = e.turn(&mut Session::default(), "ฉันล่องอะไร");
        assert_eq!(t.plan, Plan::Clarify);
        for role in [Role::Destination, Role::Object] {
            assert!(t.partials.iter().any(|p| p.missing == [role]));
        }
        neutral(&t.response);
        t.partials.reverse();
        neutral(&e.realize(&t, ReportEvidence::Other));
    }

    #[test]
    fn conflict_scope_and_names_stay_neutral() {
        for (extra, raw) in [
            ("ผม owner other -", "ผมไปอะไร"),
            ("ฉัน owner other -", "ฉันรู้สึกอะไร"),
            ("มาลี owner other -", "มาลีอ่านอะไร"),
            ("", "เขารู้สึกอะไร"),
            ("", "ผมไม่อ่านอะไร"),
            ("", "ผมอยากอ่านอะไร"),
            ("", "ผมตั้งใจอ่านอะไร"),
            ("", "ผมอาจอ่านอะไร"),
            ("", "ผมอ่านอะไรแต่ผมไปอะไร"),
        ] {
            let t = Engine::with_resources(extra)
                .unwrap()
                .turn(&mut Session::default(), raw);
            assert_eq!(t.plan, Plan::Clarify, "{raw}");
            assert!(t.chosen.is_none() && t.pending.is_none() && t.revision_after == 0);
            neutral(&t.response);
        }
    }

    // เปลี่ยนหลักฐานในสำเนารอบที่วิเคราะห์จริง ตรวจเฉพาะการสร้างข้อความ
    #[test]
    fn invalid_or_incomplete_support_cannot_narrow_prompt() {
        // Which ยังไม่ใช่คำถามสภาวะ มีทั้งทางคำรวมและทางแยกคำ
        let e = Engine::with_resources("อะใด which which -\nใด which which -").unwrap();
        for raw in ["ผมอ่านอะไร", "ฉันรู้สึกอะใด"] {
            for change in 0..23 {
                let mut t = e.turn(&mut Session::default(), raw);
                assert!(t.shared_missing_role().is_some());
                let p = &mut t.partials[1];
                let owner = p.anchors[0].edge;
                let pred = p.anchors[1].edge;
                match change {
                    0 => t.evidence[owner].span.start += 1,
                    1 => p.anchors[0].edge = usize::MAX,
                    2 => p.missing.push(p.anchors[0].role),
                    3 => t.evidence[owner].concept = "other".into(),
                    4 => p.anchors.swap(0, 1),
                    5 => t.evidence[pred].class = Class::Negation,
                    6 => p.domain = Domain::Interest,
                    7 => t.work.partial = 0,
                    8 => t
                        .candidates
                        .push(e.turn(&mut Session::default(), "ผมวิ่ง").chosen.unwrap()),
                    9 => p.unexplained[0].span.start += 1,
                    10 => p.anchors[0].role = Role::Recipient,
                    11 => p.missing.clear(),
                    12 => t.evidence[pred].transformation = Transformation::Short,
                    13 => t.input.replace_range(0..3, "ก"),
                    14 => t.evidence[pred].concept = "other".into(),
                    15 => t.partials.truncate(1),
                    16 => t.rules.clear(),
                    17 => p.blocked.clear(),
                    18 => t.work.grouping = 0,
                    19 => t.issues.push(ReferenceIssue::MissingFocus),
                    20 => p.anchors[1].edge = owner,
                    21 => t.evidence[owner].surface = "ฉ".into(),
                    _ => p.unexplained[0].kind = GapKind::Unbound(usize::MAX),
                }
                neutral(&e.realize(&t, ReportEvidence::Other));
            }
        }
    }
}

#[cfg(test)]
mod revision {
    use super::*;
    fn engine() -> Engine {
        Engine::default().with_production_semantics()
    }
    #[test]
    fn scope_advice() {
        let e = engine();
        for (raw, full) in [
            ("ถ้าฟังเพลงไหม", "ถ้าผมฟังเพลงไหม"),
            ("ถ้ามีปลากี่ตัว", "ถ้าผมมีปลากี่ตัว"),
            ("ไม่มีปลากี่ตัว", "ผมไม่มีปลากี่ตัว"),
            ("มีปลากี่ตัวไหม", "ผมมีปลากี่ตัวไหม"),
            ("ไม่ไม่ฟังเพลง", "ผมไม่ไม่ฟังเพลง"),
            ("ไม่ไม่ชอบชา", "ผมไม่ไม่ชอบชา"),
        ] {
            let mut s = Session::default();
            let t = e.turn(&mut s, raw);
            let b = e.turn(&mut s, full);
            assert_ne!(b.status, Status::Understood, "{full}");
            assert!(
                t.response.contains("โครงสร้าง")
                    && !t.response.contains("เติมชื่อ")
                    && t.pending.is_none()
                    && s.revision() == 0,
                "{raw} {}",
                t.response
            );
        }
    }
    #[test]
    fn destinations() {
        let e = engine();
        for (raw, full) in [
            ("ไปสวนไหม", "ผมไปสวนไหม"),
            ("อยากไปวิ่ง", "ผมอยากไปวิ่ง"),
            ("ไปเที่ยวสวนไหม", "ผมไปเที่ยวสวนไหม"),
            ("อยากไปสวน", "ผมอยากไปสวน"),
            ("ไปเที่ยวสวน", "ผมไปเที่ยวสวน"),
            ("ชอบไป", "ผมชอบไปสวน"),
        ] {
            let mut s = Session::default();
            let t = e.turn(&mut s, raw);
            assert!(
                t.response.contains(raw) && t.response.contains("ใคร") && t.pending.is_none(),
                "{}",
                t.response
            );
            if raw == "อยากไปวิ่ง" {
                assert!(!t.response.contains("ไหน") && t.response.contains("เติมชื่อ"));
            }
            if raw == "ชอบไป" {
                assert!(t.response.contains("ไหน"));
            }
            assert_eq!(e.turn(&mut s, full).status, Status::Understood);
        }
    }
    #[test]
    fn transferred_motion() {
        for rows in [
            "ZX motion go -\nPY place park -",
            "PY place park -\nZX motion go -",
        ] {
            let e = Engine::with_resources(rows)
                .unwrap()
                .with_production_semantics();
            let mut s = Session::default();
            let t = e.turn(&mut s, "ZX PYนะครับ");
            assert!(
                t.response.contains("ZX PY") && t.response.contains("ใคร"),
                "{}",
                t.response
            );
            assert_eq!(e.turn(&mut s, "ผมZX PYนะครับ").status, Status::Understood);
            let t = e.turn(&mut s, "ถ้าZX PYไหม");
            assert!(t.response.contains("โครงสร้าง") && t.pending.is_none());
        }
    }
    #[test]
    fn quoted_prompt() {
        let t = engine().turn(&mut Session::default(), "ชอบ«ชา»ไหม");
        assert!(
            t.response.contains("«ชา»") && !t.response.contains('�'),
            "{}",
            t.response
        );
    }
    #[test]
    fn boundaries() {
        for e in [engine(), Engine::default()] {
            for gap in [
                "\r", "\u{b}", "\u{c}", "\u{85}", "\u{2028}", "\u{2029}", "\n", "\r\n",
            ] {
                for (left, right) in [("ผมมีแมว", "2ตัว"), ("ผมฟัง", "เพลง"), ("ฟังเพลง", "ไหม")]
                {
                    let raw = format!("{left}{gap}{right}");
                    let t = e.turn(&mut Session::default(), &raw);
                    assert!(
                        t.chosen.is_none()
                            && t.pending.is_none()
                            && t.revision_after == 0
                            && !t.response.contains("เติมชื่อ"),
                        "{raw:?} {:?}",
                        t.plan
                    );
                }
            }
            for gap in [" ", "\t", "\u{a0}"] {
                assert_eq!(
                    e.turn(&mut Session::default(), &format!("\nผมมีแมว{gap}2ตัว\r\n"))
                        .plan,
                    Plan::Recorded(2)
                );
            }
        }
    }
    #[test]
    fn display() {
        let e = engine();
        for ch in ['\u{200e}', '\u{202e}', '\u{2060}', '\u{200d}', '\u{200c}'] {
            let mut s = Session::default();
            let name = format!("ไม่{ch}");
            for raw in [
                format!("เพื่อนผมชื่อ«{name}»"),
                format!("«{name}»ร้อน"),
                format!("ผมชอบ«{name}»"),
            ] {
                let t = e.turn(&mut s, &raw);
                assert!(!t.response.contains(ch), "{:?}", t.response);
                if raw.ends_with("ร้อน") {
                    assert!(
                        t.response.contains("«ไม่") && t.response.contains("»ร้อน"),
                        "{}",
                        t.response
                    );
                }
            }
        }
    }
    #[test]
    fn reasoning_name() {
        let e = engine();
        let mut s = Session::default();
        for raw in ["มาลีมีแมว2ตัว", "มาลีมีหมา3ตัว", "มาลีเปลี่ยนชื่อเป็น«ฟ้า»"]
        {
            e.turn(&mut s, raw);
        }
        for raw in [
            "มาลีมีสัตว์อะไรบ้าง",
            "มาลีมีแมวกับหมาอะไรมากกว่า",
            "มาลีมีสัตว์1ตัว",
            "มาลีมีสัตว์อะไรบ้าง",
        ] {
            let t = e.turn(&mut s, raw);
            assert!(
                t.response.contains("ฟ้า") && !t.response.contains("มาลี"),
                "{}",
                t.response
            );
        }
    }

    #[test]
    fn protected_delivery() {
        let e = engine();
        let mut s = Session::default();
        for raw in [
            "เพื่อนผมชื่อ«ก\u{202e}»",
            "«ก\u{202e}»มีหมาห้าตัว",
            "«ก\u{202e}»ไม่มีหมาห้าตัว",
        ] {
            let t = e.turn(&mut s, raw);
            assert_eq!(t.input, raw);
            assert!(!t.response.chars().any(hidden));
        }
        let pending = s.pending().unwrap();
        assert_eq!(pending.kind, Clarification::DisputedCount);
        assert!(pending.raw.contains('\u{202e}') && pending.question.contains("[U+202E]"));
        assert_eq!(e.turn(&mut s, "สี่ตัว").plan, Plan::Recorded(4));
        assert_eq!(e.turn(&mut s, "«ก\u{202e}»มีหมากี่ตัว").plan, Plan::Recall(4));
        assert_ne!(display_name("ก\u{202e}"), display_name("ก[U+202E]"));
        for raw in [
            "ผมชอบ«ชา\u{202e}»",
            "ผมชอบอะไร",
            "ผมชอบ«ชา\u{202e}»แต่ผมชอบกาแฟ",
        ] {
            let t = e.turn(&mut s, raw);
            assert!(!t.response.chars().any(hidden) && t.response.contains("ชา"));
        }
        let mut s = Session::default();
        for raw in [
            "มาลีชื่อ«มาลี»",
            "มาลีเปลี่ยนชื่อเป็น«ฟ้า»",
            "เพื่อนผมชื่อ«มาลี»",
            "เพื่อนผมชื่อ«เมื่อวานมาลี»",
            "เมื่อวาน«มาลี»ร้อนมาก",
            "«เมื่อวานมาลี»เหนื่อยมาก",
        ] {
            e.turn(&mut s, raw);
        }
        let t = e.turn(&mut s, "\rเมื่อวานมาลีรู้สึกอย่างไร\r");
        assert!(
            t.response.contains("เวลา") && !t.response.contains('\r'),
            "{}",
            t.response
        );
    }
    #[test]
    fn published_identity() {
        let e = engine();
        let mut s = Session::default();
        for raw in ["มาลีมีแมว2ตัว", "มาลีเปลี่ยนชื่อเป็น«ฟ้า»", "เพื่อนผมชื่อ«มาลี»"]
        {
            e.turn(&mut s, raw);
        }
        let t = e.turn(&mut s, "ฟ้ามีสัตว์อะไรบ้าง");
        let proof = e.turn(&mut s, "คุณรู้ได้ยังไง");
        assert!(
            proof.proof_source.is_some()
                && proof.response.contains("ฟ้า")
                && !proof.response.contains("มาลี")
        );
        assert_eq!(
            format!("{:?}", proof.reasoning),
            format!("{:?}", t.reasoning)
        );
        assert_eq!(e.turn(&mut s, "มาลีมีสัตว์อะไรบ้าง").status, Status::Ambiguous);
        s.reset();
        for raw in ["มาลีมีแมว2ตัว", "มาลีเปลี่ยนชื่อเป็น«ฟ้า»", "เพื่อนผมชื่อ«ฟ้า»"]
        {
            e.turn(&mut s, raw);
        }
        let t = e.turn(&mut s, "มาลีมีสัตว์อะไรบ้าง");
        assert!(
            t.response.contains("2 ตัว")
                && !t.response.contains("ฟ้า")
                && !t.response.contains("มาลี")
        );
        let mut other = Session::default();
        e.turn(&mut other, "มาลีมีแมว2ตัว");
        assert!(
            e.turn_with_output(&mut other, "มาลีมีสัตว์อะไรบ้าง", |_| Err(()))
                .is_err()
        );
        assert!(e.turn(&mut other, "คุณรู้ได้ยังไง").proof_source.is_none());
    }
}

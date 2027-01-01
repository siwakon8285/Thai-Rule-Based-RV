use super::*;

/// หนึ่งค่าใช้งานต่อกุญแจ เก็บค่าเดิมได้อีกหนึ่งรุ่นเพื่อสอบกลับ
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Key {
    Count(Roles),
    Semantic(Entity, Predicate, Time),
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Count(Fact),
    Report(Report),
}
#[derive(Debug)]
pub struct Entry {
    pub current: Value,
    pub previous: Option<Value>,
}
impl Session {
    pub fn memory(&self) -> impl Iterator<Item = (&Key, &Entry)> {
        self.facts.iter()
    }
    // ใช้เฉพาะเมื่อยังไม่มีรายงานจำนวนใดมาแทน รวมถึงจำนวนที่ถูกโต้แย้ง
    pub(super) fn mention(&self, roles: &Roles) -> Option<&(Classifier, u64)> {
        if self.facts.contains_key(&Key::Count(roles.clone())) {
            return None;
        }
        self.discourse
            .unquantified
            .get(roles)
            .filter(|(_, turn)| *turn > 0 && *turn <= self.discourse.turn)
    }
    pub(super) fn count(&self, roles: &Roles) -> Option<&Fact> {
        match &self.facts.get(&Key::Count(roles.clone()))?.current {
            Value::Count(f) if self.valid_count(f) => Some(f),
            _ => None,
        }
    }
    fn valid_count(&self, f: &Fact) -> bool {
        f.source == Source::UserReported
            && f.turn > 0
            && f.turn <= self.discourse.turn
            && match f.status {
                CountStatus::Usable => true,
                CountStatus::Disputed { turn, reason } => {
                    turn > f.turn && turn <= self.discourse.turn && reason.contradicts(f.count)
                }
            }
    }
    pub(super) fn store(&mut self, key: Key, value: Value) {
        let previous = self.facts.remove(&key).map(|entry| entry.current);
        self.facts.insert(
            key,
            Entry {
                current: value,
                previous,
            },
        );
        self.revision += 1;
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Predicate {
    Identity,
    State(String),
    Desire(Content),
    Plan(Content),
    Event(Content),
    Preference(Option<Content>),
}
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Content {
    Item(String),
    Event(String, Option<Argument>),
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Datum {
    Polarity(bool),
    Label(String),
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UseStatus {
    Usable,
    Historical,
    Disputed(u64),
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub status: UseStatus,
    pub datum: Datum,
    pub scope: Vec<Operator>,
    pub turn: u64,
    pub source: Source,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Topic {
    pub key: Key,
    pub turn: u64,
    pub question: bool,
    pub competitor: Option<Entity>,
}

// คำถามระบุช่องที่จะคืนค่า แยกจากกุญแจสำหรับบันทึก จึงไม่ต้องสร้างบุคคลสมมติ
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueryPredicate {
    Bound(Predicate),
    StateCondition,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemanticQuery {
    pub role: Role,
    pub entity: Option<Entity>,
    pub predicate: QueryPredicate,
    pub time: Time,
    pub previous: bool,
    pub positive: Option<bool>,
    pub degree: Option<Degree>,
    pub list: bool,
    pub activities_only: bool,
}
fn intensity(scope: &[Operator]) -> Option<Degree> {
    scope.iter().find_map(|op| match op {
        Operator::Intensity(d) => Some(*d),
        _ => None,
    })
}
impl Predicate {
    pub(super) fn person_role(&self) -> Role {
        if matches!(self, Self::State(_)) {
            Role::Experiencer
        } else {
            Role::Actor
        }
    }
}
// None จาก matches_report หมายถึงอยู่นอกขอบเขตการค้น
enum ScopeFit {
    Match,
    Contradiction,
    Insufficient,
}
impl SemanticQuery {
    fn from_candidate(c: &Candidate, t: &Turn, key: Option<&Key>) -> Option<Self> {
        let time = match c.scope.first() {
            Some(Operator::Temporal(time)) => *time,
            _ => Time::Present,
        };
        if let Frame::StateInquiry { experiencer } = &c.frame {
            return (c.act == Act::AskInfo).then(|| Self {
                role: Role::Condition,
                entity: Some(experiencer.clone()),
                predicate: QueryPredicate::StateCondition,
                time,
                previous: false,
                positive: None,
                degree: None,
                list: false,
                activities_only: false,
            });
        }
        let (entity, predicate, role) = match &c.frame {
            Frame::Identity {
                actor, label: None, ..
            } => (
                Some(actor.clone()),
                Predicate::Identity,
                if c.act == Act::AskWhether {
                    Role::Confirmation
                } else {
                    Role::Argument
                },
            ),
            Frame::Inquiry { actor, .. } => (
                Some(actor.clone()),
                Predicate::Preference(None),
                Role::Argument,
            ),
            Frame::People(p) => (None, p.clone(), p.person_role()),
            _ if c.act == Act::AskWhether => {
                let Key::Semantic(
                    person,
                    predicate @ (Predicate::State(_) | Predicate::Preference(Some(_))),
                    _,
                ) = key?
                else {
                    return None;
                };
                (Some(person.clone()), predicate.clone(), Role::Confirmation)
            }
            _ => return None,
        };
        Some(Self {
            entity,
            role,
            time,
            previous: c.requests_previous_name(),
            positive: (predicate != Predicate::Identity)
                .then(|| !c.scope.contains(&Operator::Negate)),
            predicate: QueryPredicate::Bound(predicate),
            degree: intensity(&c.scope),
            list: c.edges.iter().any(|&i| t.evidence[i].class == Class::List),
            activities_only: matches!(
                c.frame,
                Frame::Inquiry {
                    activities_only: true,
                    ..
                }
            ),
        })
    }

    // คืนขั้วที่ตรงหรือขัดกันเฉพาะรายงานในขอบเขตเดียวกัน
    fn matches_report(&self, key: &Key, r: &Report) -> Option<ScopeFit> {
        let Key::Semantic(person, predicate, time) = key else {
            return None;
        };
        if r.source != Source::UserReported
            || *time != self.time
            || self.entity.as_ref().is_some_and(|e| e != person)
        {
            return None;
        }
        let QueryPredicate::Bound(bound) = &self.predicate else {
            // คำถามกลางทวนขั้วจริงของแต่ละรายงาน ไม่ใช้ขั้วของคำถามเป็นตัวกรอง
            return (self.entity.as_ref() == Some(person)
                && matches!(predicate, Predicate::State(_))
                && r.status == UseStatus::Historical
                && matches!(r.datum, Datum::Polarity(_)))
            .then_some(ScopeFit::Match);
        };
        match (bound, predicate, &r.status) {
            (Predicate::State(want), Predicate::State(actual), UseStatus::Historical)
                if want == actual => {}
            (
                Predicate::Preference(want),
                Predicate::Preference(Some(actual)),
                UseStatus::Usable,
            ) if want.as_ref().is_none_or(|x| x == actual)
                && (!self.activities_only || matches!(actual, Content::Event(..))) => {}
            _ => return None,
        }
        compare_scope(r, self.positive?, self.degree)
    }
}

// เปรียบเทียบขั้วได้เมื่อหลักฐานรองรับระดับที่ถามเท่านั้น
fn compare_scope(r: &Report, want: bool, degree: Option<Degree>) -> Option<ScopeFit> {
    let Datum::Polarity(positive) = r.datum else {
        return None;
    };
    if degree != intensity(&r.scope) && (degree.is_some() || !positive) {
        return Some(ScopeFit::Insufficient);
    }
    Some(if positive == want {
        ScopeFit::Match
    } else {
        ScopeFit::Contradiction
    })
}

impl Candidate {
    // รุ่นของรายงานที่ถามเป็นคนละมิติกับเวลาและสถานะ Historical
    fn requests_previous_name(&self) -> bool {
        self.act == Act::AskInfo && matches!(self.frame, Frame::Identity { former: true, .. })
    }

    pub(super) fn semantic_key(&self) -> Option<Key> {
        use Operator::*;
        let (time, ops) = match self.scope.as_slice() {
            [Temporal(time), rest @ ..] => (*time, rest),
            other => (Time::Present, other),
        };
        let (actor, content) = match &self.frame {
            Frame::Interest { actor, item } => (actor, Some(Content::Item(item.clone()))),
            Frame::Event {
                actor,
                activity,
                argument,
            } => (
                actor,
                Some(Content::Event(activity.clone(), argument.clone())),
            ),
            Frame::State {
                experiencer,
                condition,
            } if time != Time::Future
                && matches!(ops, [] | [Negate] | [Intensity(_)] | [Negate, Intensity(_)]) =>
            {
                return Some(Key::Semantic(
                    experiencer.clone(),
                    Predicate::State(condition.clone()),
                    time,
                ));
            }
            Frame::Inquiry { actor, .. } => (actor, None),
            Frame::Identity { actor, .. } if self.scope.is_empty() || self.scope == [Negate] => {
                return Some(Key::Semantic(
                    actor.clone(),
                    Predicate::Identity,
                    Time::Present,
                ));
            }
            _ => return None,
        };
        let predicate = match ops {
            [Prefer]
            | [Negate, Prefer]
            | [Intensity(_), Prefer]
            | [Negate, Intensity(_), Prefer] => Predicate::Preference(content),
            [Desire] | [Negate, Desire] => Predicate::Desire(content?),
            [Intend] | [Intend, Prospective] | [Prospective] => Predicate::Plan(content?),
            [] | [Negate] if time != Time::Future => Predicate::Event(content?),
            _ => return None,
        };
        Some(Key::Semantic(actor.clone(), predicate, time))
    }
    pub(super) fn datum(&self) -> Option<Datum> {
        match &self.frame {
            Frame::State { .. } | Frame::Interest { .. } | Frame::Event { .. } => {
                Some(Datum::Polarity(!self.scope.contains(&Operator::Negate)))
            }
            Frame::Identity {
                label: Some(label), ..
            } => Some(Datum::Label(label.clone())),
            _ => None,
        }
    }
    fn denies_name(&self) -> bool {
        matches!(self.frame, Frame::Identity { .. }) && self.scope == [Operator::Negate]
    }
    pub(super) fn slot_grounded(&self) -> bool {
        if self.reference == Reference::Answer {
            return self.focus_turn.is_some()
                && self.rules.contains(&"context.answer")
                && self.slot.is_none()
                && match self.frame {
                    Frame::Identity { .. } => {
                        self.anchors.iter().any(|a| a.role == Role::Confirmation)
                    }
                    Frame::Interest { .. } => self.anchors.iter().any(|a| {
                        matches!(
                            a.role,
                            Role::Confirmation | Role::Referent | Role::Item | Role::Object
                        )
                    }),
                    _ => true,
                };
        }
        match &self.slot {
            Some(slot) => {
                slot.boundary != SlotBoundary::Unverified
                    && self
                        .anchors
                        .iter()
                        .any(|a| a.edge == slot.edge && a.role == Role::Argument)
            }
            None => match self.frame {
                Frame::Identity { label: Some(_), .. } => false,
                // กรรมจากคลังต้องมีบทบาทตรงชนิด หากหลักฐานช่องเปิดหาย ห้ามเปลี่ยนเป็นกรรมจากคลัง
                Frame::Interest { .. } => self
                    .anchors
                    .iter()
                    .any(|a| matches!(a.role, Role::Item | Role::Object)),
                _ => true,
            },
        }
    }
    /// สิทธิ์เสนอการเปลี่ยนค่าจากช่องเปิด ก่อนตรวจข้อมูลเดิมและเลขรุ่น
    pub fn slot_write_eligible(&self) -> bool {
        self.slot.is_some() && self.eligible_report()
    }
    fn eligible_report(&self) -> bool {
        self.decision == Decision::Selected
            && self.act == Act::Assert
            && !self.ending.explicit_question()
            && self.ending.confirmation == Confirmation::None
            && self.slot_grounded()
            && self.semantic_key().is_some()
            && self.datum().is_some()
    }
    pub(super) fn writes(&self) -> bool {
        self.eligible_report() && !self.denies_name()
    }
}
impl Engine {
    pub fn with_memory_limits(mut self, steps: usize, entries: usize) -> Self {
        self.memory_budget = steps;
        self.capacity = entries;
        self
    }
}
impl Turn {
    pub(super) fn memory_step(&mut self) -> Result<(), &'static str> {
        if self.memory_steps >= self.memory_budget {
            return Err("limit.memory");
        }
        self.memory_steps += 1;
        Ok(())
    }
    pub(super) fn consult(&mut self, s: &Session) -> Result<(), &'static str> {
        let Some(c) = self.chosen.clone() else {
            return Ok(());
        };
        let key = c.semantic_key();
        let query = SemanticQuery::from_candidate(&c, self, key.as_ref());
        if let Some(q) = query
            .as_ref()
            .filter(|q| q.predicate != QueryPredicate::Bound(Predicate::Identity))
        {
            self.memory_step()?;
            let mut insufficient = false;
            let mut consider = |t: &mut Turn, key: &Key, entry: &Entry| {
                let Value::Report(r) = &entry.current else {
                    return;
                };
                match q.matches_report(key, r) {
                    Some(ScopeFit::Match) => t.reports.push((key.clone(), r.clone())),
                    Some(ScopeFit::Contradiction) => t.contrasts.push((key.clone(), r.clone())),
                    Some(ScopeFit::Insufficient) => insufficient = true,
                    None => {}
                }
            };
            if q.role == Role::Confirmation {
                let key = key.as_ref().expect("คำถามยืนยันสร้างจากกุญแจที่ระบุครบ");
                if let Some(entry) = s.facts.get(key) {
                    consider(self, key, entry);
                }
            } else {
                for (key, entry) in s.memory() {
                    self.memory_step()?;
                    consider(self, key, entry);
                }
            }
            if insufficient && self.reports.is_empty() && self.contrasts.is_empty() {
                self.rules.push("memory.scope_insufficient");
            }
            self.link_report_turn();
            // ทวนรายงานสภาวะที่ขัดกันได้ตามสัญญา Historical หลังผูกเฉพาะหลักฐานสนับสนุนแล้ว
            if q.role == Role::Confirmation
                && matches!(q.predicate, QueryPredicate::Bound(Predicate::State(_)))
            {
                self.reports.extend_from_slice(&self.contrasts);
            }
            self.query = query;
            return Ok(());
        }
        let Some(key) = key else {
            if let Some(f) = c.frame.possession()
                && c.act == Act::AskWhether
                && (f.quantity == Quantity::Unspecified
                    || c.scope_without_present() == [Operator::NegatePossession])
                && c.uses_current_count()
                && c.fact_turn.is_none()
            {
                self.memory_step()?;
                if let Some((unit, turn)) = s.mention(&f.roles)
                    && *unit == f.classifier
                {
                    self.mention_turn = Some(*turn);
                }
            }
            if let Some(f) = c.frame.possession()
                && c.act == Act::Assert
                && c.scope_without_present().is_empty()
                && f.quantity == Quantity::Unspecified
                && s.count(&f.roles).is_none()
                && !s.discourse.unquantified.contains_key(&f.roles)
                && s.discourse.unquantified.len() >= self.capacity
            {
                return Err("limit.mentions");
            }
            if let Some(f) = c.frame.possession()
                && matches!(c.act, Act::Assert | Act::Correct)
                && c.uses_current_count()
                && matches!(f.quantity, Quantity::Exact(_))
                && s.count(&f.roles).is_none()
                && s.facts.len() >= self.capacity
            {
                return Err("limit.capacity");
            }
            return Ok(());
        };
        self.memory_step()?;
        if c.writes() && !s.facts.contains_key(&key) && s.facts.len() >= self.capacity {
            return Err("limit.capacity");
        }
        if let Some(entry) = s.facts.get(&key) {
            let previous = query.as_ref().is_some_and(|q| q.previous);
            let value = if previous {
                entry.previous.as_ref()
            } else {
                Some(&entry.current)
            };
            if let Some(Value::Report(r)) = value {
                // การปฏิเสธสร้างรุ่นใหม่ของรายงานเดิม เก็บหลักฐานแยกจากรุ่นที่ถาม
                if previous
                    && let Value::Report(now) = &entry.current
                    && matches!(now.status, UseStatus::Disputed(_))
                    && now.turn == r.turn
                    && now.datum == r.datum
                {
                    self.contrasts.push((key.clone(), now.clone()));
                }
                self.reports.push((key, r.clone()));
            }
        }
        self.query = query;
        self.link_report_turn();
        Ok(())
    }
    fn link_report_turn(&mut self) {
        let turn = match self.reports.as_slice() {
            [(_, r)] if !matches!(r.status, UseStatus::Disputed(_)) => Some(r.turn),
            _ => None,
        };
        self.chosen.as_mut().unwrap().fact_turn = turn;
        self.candidates[0].fact_turn = turn;
    }
}
impl Session {
    pub(super) fn same_report(
        &self,
        key: &Key,
        datum: &Datum,
        scope: &[Operator],
        status: &UseStatus,
    ) -> bool {
        self.facts.get(key).is_some_and(|entry| {
            matches!(&entry.current, Value::Report(old)
                if &old.datum == datum && old.scope == scope && &old.status == status)
        })
    }

    pub(super) fn commit_semantic(&mut self, c: Candidate) {
        let key = c.semantic_key().unwrap();
        if c.writes() {
            let report = Report {
                status: if matches!(c.frame, Frame::State { .. }) {
                    UseStatus::Historical
                } else {
                    UseStatus::Usable
                },
                datum: c.datum().unwrap(),
                scope: c.scope.clone(),
                turn: self.discourse.turn,
                source: Source::UserReported,
            };
            let unchanged = self.same_report(&key, &report.datum, &report.scope, &report.status);
            if !unchanged {
                self.store(key.clone(), Value::Report(report));
            }
        }
        let competitor = match (&key, &self.discourse.topic) {
            (Key::Semantic(Entity::Related(..), Predicate::Identity, _), _)
                if c.reference == Reference::Answer =>
            {
                self.discourse
                    .pending
                    .as_ref()
                    .and_then(|p| p.competitor.clone())
            }
            (
                Key::Semantic(actor @ Entity::Related(..), Predicate::Identity, _),
                Some(Topic {
                    key: Key::Semantic(old @ Entity::Related(..), _, _),
                    ..
                }),
            ) if actor != old && c.act == Act::Assert => Some(old.clone()),
            (
                Key::Semantic(actor, Predicate::Preference(_) | Predicate::State(_), _),
                Some(Topic {
                    key: Key::Semantic(old, Predicate::Preference(_) | Predicate::State(_), _),
                    ..
                }),
            ) if actor != old => Some(old.clone()),
            _ => None,
        };
        self.discourse.topic = Some(Topic {
            competitor,
            key,
            turn: self.discourse.turn,
            question: c.act != Act::Assert,
        });
    }
}
// ใช้ก่อนเลือกและก่อนวางแผนร่วมกัน คำถามที่ไม่มีคำตอบก็อาจตั้งหัวข้อได้
pub(super) enum SemanticEffect {
    Clear,
    UnboundPerson,
    UnboundLabel,
    Context,
}

impl Candidate {
    pub(super) fn semantic_effect(&self) -> SemanticEffect {
        if self.semantic_key().is_none() {
            SemanticEffect::Clear
        } else if matches!(
            self.frame,
            Frame::Identity {
                actor: Entity::Related(_, 0),
                ..
            }
        ) {
            // คำถามที่มีชื่อเพื่อนยังไม่ได้แนะนำบุคคล ห้ามส่งต่อเป็นเป้าหมาย
            SemanticEffect::UnboundPerson
        } else if self.act == Act::Assert && !self.slot_grounded() {
            SemanticEffect::UnboundLabel
        } else {
            SemanticEffect::Context
        }
    }
}

pub(super) fn semantic_plan(t: &Turn, c: &Candidate, default: Plan) -> (Plan, Change) {
    let retrieved = || {
        if t.reports.is_empty() {
            Plan::Unknown
        } else {
            Plan::Retrieved
        }
    };
    if matches!(c.frame, Frame::People(_) | Frame::StateInquiry { .. }) {
        return (retrieved(), Change::Clear);
    }
    match c.semantic_effect() {
        SemanticEffect::Clear => return (default, Change::Clear),
        SemanticEffect::UnboundPerson => return (Plan::Unknown, Change::Clear),
        SemanticEffect::UnboundLabel => {
            return (Plan::AskMissing(Request::BoundLabel), Change::Clear);
        }
        SemanticEffect::Context => {}
    }
    if c.denies_name() {
        if c.slot_write_eligible()
            && let Some((_, r)) = t.reports.first()
            && r.status == UseStatus::Usable
            && Some(r.datum.clone()) == c.datum()
        {
            return (Plan::NameUncertain, Change::DenyName(Box::new(c.clone())));
        }
        return (
            if c.act == Act::Assert {
                Plan::NameDenied
            } else {
                Plan::Unknown
            },
            Change::Clear,
        );
    }
    // เก็บรุ่นที่ถามไว้ในแผนแม้ไม่พบรายงานหรือใช้ค่านั้นยืนยันไม่ได้
    if c.requests_previous_name() {
        let plan = match t.reports.first().map(|(_, r)| &r.status) {
            None => Plan::NoPreviousName,
            Some(UseStatus::Usable) => Plan::PreviousName,
            Some(UseStatus::Disputed(_)) => return (Plan::PreviousNameDisputed, Change::Clear),
            Some(UseStatus::Historical) => unreachable!("Identity ไม่เก็บรายงานสภาวะ"),
        };
        return (plan, Change::Semantic(Box::new(c.clone())));
    }
    if matches!(c.frame, Frame::Identity { .. })
        && c.act != Act::Assert
        && t.reports
            .iter()
            .any(|(_, r)| matches!(r.status, UseStatus::Disputed(_)))
    {
        return (Plan::NameUncertain, Change::Clear);
    }
    let plan = match (&c.frame, c.act) {
        (Frame::Identity { .. }, Act::Assert) => Plan::Named,
        (Frame::Identity { label: None, .. }, Act::AskWhether) | (_, Act::AskInfo) => retrieved(),
        (Frame::State { .. }, Act::AskWhether) if !t.reports.is_empty() => Plan::Historical,
        (_, Act::AskWhether)
            if t.query.as_ref().is_some_and(|q| {
                matches!(q.predicate, QueryPredicate::Bound(Predicate::Preference(_)))
            }) =>
        {
            if !t.reports.is_empty() {
                Plan::Matches(true)
            } else if !t.contrasts.is_empty() {
                Plan::Matches(false)
            } else {
                Plan::Unknown
            }
        }
        (_, Act::AskWhether) => t.reports.first().map_or(Plan::Unknown, |(_, r)| {
            if c.scope.contains(&Operator::Intend) != r.scope.contains(&Operator::Intend) {
                return Plan::Unknown;
            }
            Plan::Matches(Some(r.datum.clone()) == c.datum())
        }),
        _ => default,
    };
    (plan, Change::Semantic(Box::new(c.clone())))
}
fn polarity_label(negative: bool, degree: Option<Degree>) -> &'static str {
    match (negative, degree) {
        (true, Some(Degree::Attenuated)) => ATTENUATED,
        (true, _) => NEGATIVE,
        _ => "",
    }
}
pub(super) fn degree_label(degree: Option<Degree>) -> &'static str {
    match degree {
        Some(Degree::High) => "มาก",
        Some(Degree::Low) => "นิดหน่อย",
        None | Some(Degree::Attenuated) => "",
    }
}
pub(super) fn query_time(time: Time) -> &'static str {
    match time {
        Time::Past => "ในอดีต ",
        Time::Today => "วันนี้ ",
        Time::Present => "",
        Time::Future => "ในอนาคต ",
    }
}
#[derive(Debug, PartialEq, Eq)]
enum PreferenceGoal {
    Recall,
    Confirm,
}

// เก็บเป้าและรายงานไว้ด้วยกันจนถึงขั้นลงคำ ไม่คัดลอกระดับจากคำถาม
struct PreferencePlan<'a> {
    goal: PreferenceGoal,
    clauses: Vec<(&'a Content, &'a Report)>,
}

fn plain_preference(scope: &[Operator]) -> bool {
    matches!(
        scope,
        [Operator::Prefer]
            | [
                Operator::Intensity(Degree::High | Degree::Low),
                Operator::Prefer
            ]
    )
}

impl Turn {
    fn preference_plan(&self) -> Option<PreferencePlan<'_>> {
        let c = self.chosen.as_ref()?;
        let q = self.query.as_ref()?;
        if c.reference != Reference::Explicit
            || !plain_preference(&c.scope)
            || q.entity != Some(Entity::Speaker)
            || q.time != Time::Present
            || q.previous
            || q.activities_only
            || q.positive != Some(true)
            || q.degree != intensity(&c.scope)
        {
            return None;
        }
        let goal = match (&self.plan, &c.frame, c.act, q.role, &q.predicate) {
            (
                Plan::Retrieved,
                Frame::Inquiry {
                    actor: Entity::Speaker,
                    activities_only: false,
                },
                Act::AskInfo,
                Role::Argument,
                QueryPredicate::Bound(Predicate::Preference(None)),
            ) => PreferenceGoal::Recall,
            (
                Plan::Matches(true),
                Frame::Interest {
                    actor: Entity::Speaker,
                    item,
                },
                Act::AskWhether,
                Role::Confirmation,
                QueryPredicate::Bound(Predicate::Preference(Some(Content::Item(target)))),
            ) if item == target && self.reports.len() == 1 => PreferenceGoal::Confirm,
            _ => return None,
        };
        // ตรวจผลที่ consult เลือกครบทั้งชุด ไม่กรองทิ้งรายข้อ ไม่อ่าน Session ซ้ำ
        let mut qualified = false;
        let mut clauses = Vec::with_capacity(self.reports.len());
        for (key, r) in &self.reports {
            let Key::Semantic(_, Predicate::Preference(Some(content @ Content::Item(id))), _) = key
            else {
                return None;
            };
            if id.starts_with('«')
                || !plain_preference(&r.scope)
                || !matches!(q.matches_report(key, r), Some(ScopeFit::Match))
            {
                return None;
            }
            qualified |= intensity(&r.scope).is_some();
            clauses.push((content, r));
        }
        qualified.then_some(PreferencePlan { goal, clauses })
    }
}

impl Engine {
    pub(super) fn render_preferences(&self, view: &RealizationView) -> Option<String> {
        let plan = view.turn.preference_plan()?;
        let prefix = match plan.goal {
            PreferenceGoal::Recall => "ตามที่คุณบอก",
            PreferenceGoal::Confirm => "ใช่ ตามที่คุณบอก",
        };
        let mut labels = std::collections::BTreeSet::new();
        let mut body = String::new();
        for (item, report) in plan.clauses {
            let label = self.content_label(item);
            if !body.is_empty() {
                body.push_str(" และ");
            }
            body.push_str(PREFER);
            body.push_str(&label);
            body.push_str(degree_label(intensity(&report.scope)));
            // ชื่อแสดงซ้ำกันจะแยกเจ้าของระดับไม่ได้
            if !labels.insert(label) {
                return None;
            }
        }
        let who = view.at_slot(&Entity::Speaker, NameSlot::Predicate("", &body));
        Some(format!("{prefix} {who}{body}ครับ"))
    }
}

impl Engine {
    pub(super) fn render_memory(&self, view: &RealizationView) -> String {
        let t = view.turn;
        let c = t.chosen.as_ref().unwrap();
        if t.plan == Plan::Unknown && matches!(c.frame, Frame::People(_) | Frame::Inquiry { .. }) {
            return if t.contrasts.is_empty() {
                "ยังไม่มีข้อมูลเพียงพอสำหรับคำถามนี้ครับ".into()
            } else {
                "มีรายงานในทางตรงข้าม แต่ยังไม่มีข้อมูลตรงตามที่ถามครับ".into()
            };
        }
        match &c.frame {
            Frame::StateInquiry { experiencer } => {
                let when = query_time(t.query.as_ref().unwrap().time);

                if t.reports.is_empty() {
                    let content = "รู้สึกอย่างไร";
                    let who = view.at_slot(experiencer, NameSlot::Predicate(when, content));
                    return format!("ยังไม่มีข้อมูลว่า{when}{who}{content}ครับ");
                }
                let states = t
                    .reports
                    .iter()
                    .map(|(key, r)| {
                        let Key::Semantic(_, Predicate::State(condition), _) = key else {
                            unreachable!()
                        };
                        let degree = intensity(&r.scope);
                        format!(
                            "{}{}{}",
                            polarity_label(r.datum == Datum::Polarity(false), degree),
                            self.lex.label(Class::State, condition),
                            degree_label(degree)
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(" และ");
                let who = view.at_slot(experiencer, NameSlot::Predicate(when, &states));
                format!("คุณเคยบอกว่า{when}{who}{states} แต่ยังยืนยันความรู้สึกตอนนี้ไม่ได้ครับ")
            }
            Frame::People(predicate) => {
                let q = t.query.as_ref().unwrap();
                let subjects = t
                    .reports
                    .iter()
                    .map(|(key, report)| {
                        let Key::Semantic(person, _, _) = key else {
                            unreachable!()
                        };
                        (person, Some(report))
                    })
                    .collect::<Vec<_>>();
                let when = query_time(q.time);
                let polarity = polarity_label(q.positive == Some(false), q.degree);
                let degree = degree_label(q.degree);
                let content = match predicate {
                    Predicate::State(condition) => {
                        let state = self.lex.label(Class::State, condition);
                        let feel = if q.degree == Some(Degree::Attenuated) {
                            FEEL
                        } else {
                            ""
                        };
                        format!("{feel}{polarity}{state}{degree}")
                    }
                    Predicate::Preference(Some(item)) => {
                        format!("{polarity}{PREFER}{}{degree}", self.content_label(item))
                    }
                    _ => unreachable!(),
                };
                let Some(names) = view.references(&subjects, NameSlot::Predicate(when, &content))
                else {
                    return "มีรายงานเกี่ยวกับหลายคน แต่ยังระบุแต่ละคนให้ชัดเจนในคำตอบไม่ได้ครับ".into();
                };
                let people = names.join(PEOPLE_SEPARATOR);
                if matches!(predicate, Predicate::State(_)) {
                    format!("คุณเคยบอกว่า{when}{people}{content} แต่ยังยืนยันสภาวะตอนนี้ไม่ได้ครับ")
                } else {
                    format!("ตามที่คุณบอก {when}{people}{content}ครับ")
                }
            }
            Frame::State {
                condition,
                experiencer,
            } => {
                let r = &t.reports[0].1;

                let polarity =
                    polarity_label(r.datum == Datum::Polarity(false), intensity(&r.scope));
                let degree = degree_label(intensity(&r.scope));
                let state = self.lex.label(Class::State, condition);
                let feel = if intensity(&r.scope) == Some(Degree::Attenuated)
                    || c.anchors
                        .iter()
                        .any(|a| t.evidence[a.edge].class == Class::Feel)
                {
                    FEEL
                } else {
                    ""
                };
                let when = match r.scope.first() {
                    Some(Operator::Temporal(time)) => query_time(*time),
                    _ => "",
                };
                let content = format!("{feel}{polarity}{state}{degree}");
                let who = view.at_slot(experiencer, NameSlot::Predicate(when, &content));
                format!("คุณเคยบอกว่า{when}{who}{content} แต่ยังยืนยันสภาวะตอนนี้ไม่ได้ครับ")
            }
            Frame::Identity { actor, label, .. } => {
                let who = self.entity_label(actor);
                let reported_name = || match &t.reports[0].1.datum {
                    Datum::Label(name) => display_name(name),
                    _ => unreachable!("รายงานชื่อมีค่าเป็นป้ายชื่อ"),
                };
                match t.plan {
                    Plan::Named => format!(
                        "บันทึกแล้วว่า{who}ชื่อ {} ครับ",
                        display_name(label.as_ref().unwrap())
                    ),
                    Plan::NameUncertain => format!("ชื่อปัจจุบันของ{who}ยังไม่ชัดเจน กรุณาบอกชื่ออีกครั้งครับ"),
                    Plan::Unknown if c.act == Act::AskWhether => {
                        format!("ยังไม่มีข้อมูลชื่อของ{who}ในบทสนทนานี้ครับ")
                    }
                    Plan::Unknown => format!("ยังไม่มีข้อมูลชื่อปัจจุบันของ{who}ครับ"),
                    Plan::NoPreviousName => format!("ยังไม่มีรายงานก่อนหน้าเกี่ยวกับชื่อของ{who}ครับ"),
                    Plan::PreviousNameDisputed => format!(
                        "คุณเคยบอกว่า{who}ชื่อ {} แต่ภายหลังคุณปฏิเสธชื่อนี้ จึงยังยืนยันชื่อเดิมของ{who}ไม่ได้ครับ",
                        reported_name()
                    ),
                    Plan::PreviousName if !t.contrasts.is_empty() => format!(
                        "ในรายงานก่อนหน้า คุณเคยบอกว่า{who}ชื่อ {} ครับ ต่อมาคุณปฏิเสธชื่อนี้ จึงยังยืนยันชื่อเดิมไม่ได้ครับ",
                        reported_name()
                    ),
                    Plan::PreviousName => {
                        format!("ในรายงานก่อนหน้า คุณเคยบอกว่า{who}ชื่อ {} ครับ", reported_name())
                    }
                    Plan::Retrieved if c.act == Act::AskWhether => {
                        format!("จำได้ครับ ตามที่คุณบอก {who}ชื่อ {} ครับ", reported_name())
                    }
                    Plan::Retrieved => format!("ตามที่คุณบอก {who}ชื่อ {} ครับ", reported_name()),
                    _ => unreachable!("ต้องมีแผนทวนรายงานชื่อ"),
                }
            }
            Frame::Inquiry { actor, .. } => {
                let items = t
                    .reports
                    .iter()
                    .map(|(k, _)| match k {
                        Key::Semantic(_, Predicate::Preference(Some(content)), _) => {
                            self.content_label(content)
                        }
                        _ => unreachable!(),
                    })
                    .collect::<Vec<_>>()
                    .join(" และ ");
                let polarity =
                    polarity_label(c.scope.contains(&Operator::Negate), intensity(&c.scope));
                let when = query_time(t.query.as_ref().unwrap().time);
                let content = format!("{polarity}{PREFER}{items}");
                let who = view.at_slot(actor, NameSlot::Predicate(when, &content));
                format!("ตามที่คุณบอก {when}{who}{content}ครับ")
            }
            _ => unreachable!(),
        }
    }
}

impl Engine {
    pub(super) fn entity_label<'a>(&'a self, entity: &'a Entity) -> &'a str {
        match entity {
            Entity::Speaker => "คุณ",
            Entity::Person(id) => self.lex.label(Class::Owner, id),
            Entity::Related(id, _) => self.lex.label(Class::Relation, id),
        }
    }
    pub(super) fn content_label(&self, content: &Content) -> String {
        match content {
            Content::Item(item) => {
                if let Some(inner) = item.strip_prefix('«').and_then(|s| s.strip_suffix('»')) {
                    return format!("«{}»", display_raw(inner));
                }
                let label = self.lex.label(Class::Noun, item);
                if label == item {
                    self.lex.label(Class::Object, item).into()
                } else {
                    label.into()
                }
            }
            Content::Event(activity, argument) => {
                let (kind, object) = match argument {
                    Some(Argument::Activity(id)) => {
                        (Class::Motion, self.lex.label(Class::Activity, id))
                    }
                    Some(Argument::Destination(id)) => {
                        (Class::Motion, self.lex.label(Class::Place, id))
                    }
                    Some(Argument::Object(id)) => {
                        (Class::Transitive, self.lex.label(Class::Object, id))
                    }
                    None => (Class::Activity, ""),
                };
                format!("{}{object}", self.lex.label(kind, activity))
            }
        }
    }
}

impl Session {
    pub(super) fn can_deny(&self, c: &Candidate) -> bool {
        if !c.denies_name() || !c.slot_write_eligible() {
            return false;
        }
        let Some(key) = c.semantic_key() else {
            return false;
        };
        let Some(Entry {
            current: Value::Report(report),
            ..
        }) = self.facts.get(&key)
        else {
            return false;
        };
        report.status == UseStatus::Usable && Some(report.datum.clone()) == c.datum()
    }
    pub(super) fn deny_name(&mut self, key: Key) {
        let Value::Report(mut r) = self.facts[&key].current.clone() else {
            unreachable!()
        };
        r.status = UseStatus::Disputed(self.discourse.turn);
        self.store(key, Value::Report(r));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn slot_proposals_require_boundary_and_intent_at_validation() {
        let e = Engine::default();
        let mut s = Session::default();
        e.turn(&mut s, "ผมชื่อ«ธาริน»");
        for input in ["ผมชื่อ«วรินทร์»", "ผมไม่ได้ชื่อ«ธาริน»", "ผมชอบ«ซอร์ก»"]
        {
            for defect in 0..3 {
                let mut proposal = prepare(&e.analyze(&s, input), &s).1;
                let (Change::Semantic(c) | Change::DenyName(c)) = &mut proposal.change else {
                    panic!("ต้องได้ข้อเสนอจากช่องเปิด")
                };
                assert!(c.slot_write_eligible());
                match defect {
                    0 => c.ending.confirmation = Confirmation::Possible,
                    1 => c.slot.as_mut().unwrap().boundary = SlotBoundary::Unverified,
                    _ => c.slot = None,
                }
                assert!(!c.slot_write_eligible());
                assert!(s.validate(proposal).is_none());
            }
        }
        assert_eq!(s.revision(), 1);
    }

    #[test]
    fn semantic_proposals_require_the_original_snapshot() {
        let e = Engine::default();
        let mut s = Session::default();
        let mut other = Session::default();
        let propose = |s: &Session| prepare(&e.analyze(s, "ผมชื่อ«อรุณ»"), s).1;
        assert!(matches!(propose(&s).change, Change::Semantic(_)));
        assert!(other.validate(propose(&s)).is_none());
        let old = propose(&s);
        s.reset();
        assert!(s.validate(old).is_none());
        let old = propose(&s);
        e.turn(&mut s, "ผมชอบอะไร");
        assert!(s.validate(old).is_none());
        let old = propose(&s);
        e.turn(&mut s, "ผมชอบแมว");
        assert!(s.validate(old).is_none());
        let mut wrong = propose(&s);
        if let Change::Semantic(c) = &mut wrong.change {
            c.scope.push(Operator::Possible)
        }
        assert!(s.validate(wrong).is_none());
        assert_eq!(s.revision(), 1);
    }
}

#[cfg(test)]
mod integrity {
    use super::*;

    fn candidate(p: &mut ProposedDelta) -> &mut Candidate {
        match &mut p.change {
            Change::Semantic(c) | Change::DenyName(c) => c,
            _ => panic!("ต้องได้ข้อเสนอเชิงความหมาย"),
        }
    }

    fn state(s: &Session) -> Vec<(Key, Value, Option<Value>)> {
        s.memory()
            .map(|(k, v)| (k.clone(), v.current.clone(), v.previous.clone()))
            .collect()
    }

    fn check_rejection(s: &mut Session, proposal: ProposedDelta) -> bool {
        let before = state(s);
        let revisions = (s.revision(), s.discourse.turn);
        let topic = s.discourse.topic.clone();
        let focus = s.discourse.focus.clone();
        let rejected = s.validate(proposal).is_none();
        assert_eq!(state(s), before);
        assert_eq!((s.revision(), s.discourse.turn), revisions);
        assert_eq!((&s.discourse.topic, &s.discourse.focus), (&topic, &focus));
        rejected
    }

    #[test]
    fn changed_values_with_original_slot_and_anchors() {
        let e = Engine::default();
        let mut accepted = vec![];
        for input in [
            "ผมชื่อ«ธาริน»",
            "ผมเปลี่ยนชื่อเป็น«วารี»",
            "ผมไม่ได้ชื่อ«วารี»",
            "เพื่อนผมชื่อ«กานต์»",
            "ผมชอบ«ลมหนาว»",
            "ฉันชื่อมาลี",
            "มาลีชอบสุนัข",
        ] {
            let mut s = Session::default();
            e.turn(&mut s, "ผมมีแมวสองตัว");
            if input.contains("เปลี่ยน") {
                e.turn(&mut s, "ผมชื่อ«นภา»");
            } else if input.contains("ไม่ได้") {
                e.turn(&mut s, "ผมชื่อ«วารี»");
            }
            let t = e.analyze(&s, input);
            assert!(s.validate(prepare(&t, &s).1).is_some(), "{input}");
            let mut p = prepare(&t, &s).1;
            let c = candidate(&mut p);
            match &mut c.frame {
                Frame::Identity {
                    label: Some(name), ..
                } => *name = "ฟ้า".into(),
                Frame::Interest { item, .. } => *item = "«สายฝน»".into(),
                _ => panic!("กรอบผิดชนิด"),
            }
            if !check_rejection(&mut s, p) {
                accepted.push(input)
            }
        }
        assert!(accepted.is_empty(), "ยอมรับค่าที่เปลี่ยน {accepted:?}");
    }

    #[test]
    fn changed_target_role_boundary_act_and_scope() {
        let e = Engine::default();
        let mut s = Session::default();
        e.turn(&mut s, "ผมมีแมวสองตัว");
        let mut accepted = vec![];
        for case in [
            "เจ้าของ",
            "ความสัมพันธ์",
            "รอบแนะนำ",
            "ขอบเขต",
            "สลับบทบาท",
            "สลับหลักฐาน",
            "เจตนา",
            "ขั้ว",
            "ตัวดำเนินการ",
        ] {
            let input = match case {
                "ความสัมพันธ์" | "รอบแนะนำ" => {
                    "เพื่อนผมชื่อ«กานต์»"
                }
                "ขั้ว" | "ตัวดำเนินการ" => "ผมชอบ«กาแฟ»",
                _ => "ผมชื่อ«ลลิตา»",
            };
            let mut p = prepare(&e.analyze(&s, input), &s).1;
            let c = candidate(&mut p);
            match case {
                "เจ้าของ" | "ความสัมพันธ์" | "รอบแนะนำ" =>
                {
                    let Frame::Identity { actor, .. } = &mut c.frame else {
                        unreachable!()
                    };
                    *actor = match case {
                        "เจ้าของ" => Entity::Person("malee".into()),
                        "ความสัมพันธ์" => {
                            Entity::Related("elder".into(), 2)
                        }
                        _ => Entity::Related("friend".into(), 90),
                    }
                }
                "ขอบเขต" => c.slot.as_mut().unwrap().boundary = SlotBoundary::Lexical,
                "สลับบทบาท" => {
                    let slot = c.slot.as_mut().unwrap();
                    let other = c
                        .anchors
                        .iter()
                        .find(|a| a.role == Role::Actor)
                        .unwrap()
                        .edge;
                    for a in &mut c.anchors {
                        if a.edge == slot.edge {
                            a.role = Role::Actor
                        } else if a.edge == other {
                            a.role = Role::Argument
                        }
                    }
                    slot.edge = other;
                }
                "สลับหลักฐาน" => {
                    let mut other = prepare(&e.analyze(&s, "ผมชื่อว่า«วายุ»"), &s).1;
                    let donor = candidate(&mut other);
                    c.slot = donor.slot.clone();
                    c.anchors = donor.anchors.clone();
                    c.edges = donor.edges.clone();
                }
                "เจตนา" => c.act = Act::AskWhether,
                "ขั้ว" => c.scope.insert(0, Operator::Negate),
                _ => c.scope = vec![Operator::Desire],
            }
            if !check_rejection(&mut s, p) {
                accepted.push(case)
            }
        }
        assert!(accepted.is_empty(), "ยอมรับข้อเสนอที่เปลี่ยน {accepted:?}");
    }

    #[test]
    fn invalid_raw_slot_or_mismatched_source_is_rejected() {
        let e = Engine::default();
        let mut s = Session::default();
        e.turn(&mut s, "ผมมีแมวสองตัว");
        let raw = "  ผมชื่อ «นที» นะครับ";
        for fault in [
            "กลางอักขระ",
            "รูปคำ",
            "ค่าในเครื่องหมาย",
            "ข้อความเกิน",
            "หลักฐานหาย",
            "สลับทางอ่าน",
        ] {
            let mut t = e.analyze(&s, raw);
            let chosen = t.chosen.as_ref().unwrap();
            assert_eq!(chosen.alternatives.len(), 1);
            let edge = chosen.slot.as_ref().unwrap().edge;
            match fault {
                "กลางอักขระ" => t.evidence[edge].span.start += 1,
                "รูปคำ" => t.evidence[edge].surface = "«วลี»".into(),
                "ค่าในเครื่องหมาย" => {
                    t.evidence[edge].concept = "วลี".into()
                }
                "ข้อความเกิน" => t.input.push_str("ไหม"),
                _ => {}
            }
            let mut p = prepare(&t, &s).1;
            if fault == "หลักฐานหาย" {
                p.source = None;
            }
            if fault == "สลับทางอ่าน" {
                let other = e.analyze(&s, "  ผมชื่อ «วลี» นะครับ");
                assert_eq!(chosen.edges, other.chosen.as_ref().unwrap().edges);
                p.source = prepare(&other, &s).1.source;
            }
            assert!(check_rejection(&mut s, p), "{fault}");
        }
    }

    #[test]
    fn denial_cannot_move_between_two_live_equal_names() {
        let e = Engine::default();
        let mut s = Session::default();
        e.turn(&mut s, "ผมชื่อ«นที»");
        e.turn(&mut s, "มาลีชื่อ«นที»");
        let mut p = prepare(&e.analyze(&s, "ผมไม่ได้ชื่อ«นที»"), &s).1;
        let c = candidate(&mut p);
        let Frame::Identity { actor, .. } = &mut c.frame else {
            unreachable!()
        };
        *actor = Entity::Person("malee".into());
        assert!(s.can_deny(c));
        assert!(check_rejection(&mut s, p));
        assert_eq!((s.revision(), s.discourse.turn), (2, 2));
        for input in ["ผมชื่ออะไร", "มาลีชื่ออะไร"] {
            assert!(e.turn(&mut s, input).response.contains("นที"));
        }
    }

    #[test]
    fn rejected_proposal_never_realizes_success() {
        let e = Engine::default();
        let mut s = Session::default();
        e.turn(&mut s, "ผมชื่อ«นที»");
        e.turn(&mut s, "ผมมีแมวสองตัว");
        let before = state(&s);
        let mut t = e.analyze(&s, "ผมเปลี่ยนชื่อเป็น«ดารา»");
        let (plan, mut p) = prepare(&t, &s);
        assert_eq!(plan, Plan::Named);
        t.plan = plan;
        let Frame::Identity { label, .. } = &mut candidate(&mut p).frame else {
            unreachable!()
        };
        *label = Some("ดวงใจ".into());
        let result = e.finish(&mut s, t, p);
        assert_eq!(result.plan, Plan::Retry);
        assert!(result.rules.contains(&"memory.rejected"));
        assert!(!result.rules.contains(&"memory.semantic_report"));
        assert!(!result.response.contains("บันทึกแล้ว"));
        assert!(result.response.contains("บันทึกไม่สำเร็จ"));
        assert_eq!((result.revision_before, result.revision_after), (2, 2));
        assert_eq!((result.context_before, result.context_after), (2, 2));
        assert_eq!(result.focus_before, result.focus_after);
        assert_eq!(result.topic_before, result.topic_after);
        assert_eq!(before, state(&s));
        assert!(e.turn(&mut s, "ผมชื่ออะไร").response.contains("นที"));
        assert_eq!(
            e.turn(&mut s, "คุณชื่ออะไร").plan,
            Plan::Inform(Attribute::Name)
        );
    }

    #[test]
    fn valid_values_reach_the_single_store() {
        let e = Engine::with_resources("ดาริน owner darian -").unwrap();
        let mut s = Session::default();
        for (i, input) in [
            " ผมชื่อ«ฟ้า เหนือ» ",
            "ผมเปลี่ยนชื่อเป็นดาริน",
            "ผมไม่ได้ชื่อดาริน",
            "เพื่อนผมชื่อ«ชล»",
            "เขาชอบ«ชา เขียว»",
            "มาลีชอบสุนัข",
        ]
        .iter()
        .enumerate()
        {
            let t = e.turn(&mut s, input);
            assert_eq!(t.status, Status::Understood, "{input}");
            assert_eq!(
                (t.revision_after, t.context_after),
                (i as u64 + 1, i as u64 + 1),
                "{input}"
            );
            assert_ne!(t.plan, Plan::Retry);
        }
        let key = Key::Semantic(Entity::Speaker, Predicate::Identity, Time::Present);
        let entry = &s.facts[&key];
        let Value::Report(report) = &entry.current else {
            panic!()
        };
        assert_eq!(report.datum, Datum::Label("ดาริน".into()));
        assert_eq!(report.status, UseStatus::Disputed(3));
        assert!(s.facts.contains_key(&Key::Semantic(
            Entity::Related("friend".into(), 4),
            Predicate::Preference(Some(Content::Item("«ชา เขียว»".into()))),
            Time::Present
        )));
        assert!(s.facts.contains_key(&Key::Semantic(
            Entity::Person("malee".into()),
            Predicate::Preference(Some(Content::Item("dog".into()))),
            Time::Present
        )));
    }
}

#[cfg(test)]
mod cu1c_p2b {
    use super::*;
    const LIST: &str = "ผมชอบอะไรบ้าง";
    fn ask(e: &Engine, s: &mut Session, raw: &str) -> Turn {
        let mut sent = String::new();
        let t = e
            .turn_with_output(s, raw, |x| {
                sent.push_str(x);
                Ok::<_, ()>(())
            })
            .unwrap();
        assert_eq!(sent, t.response);
        t
    }
    #[test]
    fn recall_and_confirm() {
        let e = Engine::default();
        for d in ["มาก", "นิดหน่อย", ""] {
            let mut s = Session::default();
            e.turn(&mut s, &format!("ผมชอบชา{d}"));
            for raw in [LIST, "ผมชอบชาไหม", &format!("ผมชอบชา{d}ไหม")]
            {
                let t = ask(&e, &mut s, raw);
                assert_eq!(t.reports.len(), 1);
                assert_eq!(degree_label(intensity(&t.reports[0].1.scope)), d);
                assert_eq!(
                    t.plan,
                    if raw == LIST {
                        Plan::Retrieved
                    } else {
                        Plan::Matches(true)
                    }
                );
                if d.is_empty() && raw != LIST {
                    assert_eq!(t.response, "ใช่ ตามข้อมูลที่คุณบอก");
                    continue;
                }
                assert!(
                    t.response.contains(&format!("คุณชอบชา{d}ครับ")),
                    "{}",
                    t.response
                );
                assert_eq!(t.response.starts_with("ใช่"), raw != LIST);
            }
        }
    }
    #[test]
    fn independent_clauses() {
        let e = Engine::default();
        for d in ["มาก", "นิดหน่อย", ""] {
            for rev in [false, true] {
                let mut s = Session::default();
                let tea = format!("ผมชอบชา{d}");
                let mut rows = [tea.as_str(), "ผมชอบกาแฟนิดหน่อย", "ผมชอบแมว"];
                if rev {
                    rows.reverse();
                }
                for x in rows {
                    e.turn(&mut s, x);
                }
                e.turn(&mut s, "มาลีชอบกาแฟมาก");
                e.turn(&mut s, "ผมไม่ชอบหมา");
                let t = ask(&e, &mut s, LIST);
                assert_eq!(t.reports.len(), 3);
                let mut parts = t
                    .response
                    .trim_start_matches("ตามที่คุณบอก คุณ")
                    .trim_end_matches("ครับ")
                    .split(" และ")
                    .collect::<Vec<_>>();
                parts.sort();
                let mut want = vec![format!("ชอบชา{d}"), "ชอบกาแฟนิดหน่อย".into(), "ชอบแมว".into()];
                want.sort();
                assert_eq!(parts, want);
                let t = ask(&e, &mut s, "ผมชอบกาแฟไหม");
                assert_eq!(t.reports.len(), 1);
                assert!(t.response.contains("ชอบกาแฟนิดหน่อย") && !t.response.contains("ชา"));
            }
        }
    }
    #[test]
    fn resource_order() {
        let rows = ["โกโก้ object cocoa drink", "โซดา object soda drink"];
        for w in [rows.join("\n"), [rows[1], rows[0]].join("\n")] {
            let e = Engine::with_resources(&w)
                .unwrap()
                .with_production_semantics();
            let mut s = Session::default();
            e.turn(&mut s, "ผมชอบโกโก้มาก");
            e.turn(&mut s, "ผมชอบโซดานิดหน่อย");
            let t = ask(&e, &mut s, LIST);
            assert_eq!(t.reports.len(), 2);
            assert!(
                t.response.contains("ชอบโกโก้มาก") && t.response.contains("ชอบโซดานิดหน่อย"),
                "{}",
                t.response
            );
            assert!(
                ask(&e, &mut s, "ผมชอบโซดาไหม")
                    .response
                    .contains("ชอบโซดานิดหน่อย")
            );
        }
    }
    #[test]
    fn bounded_lists() {
        let w = (0..256)
            .map(|i| format!("ZZ{i:03} object item{i:03} drink"))
            .collect::<Vec<_>>()
            .join("\n");
        let e = Engine::with_resources(&w)
            .unwrap()
            .with_production_semantics();
        let mut s = Session::default();
        for i in 0..256 {
            let n = i + 1;
            e.turn(&mut s, &format!("ผมชอบZZ{i:03}มาก"));
            if ![1, 64, 255, 256].contains(&n) {
                continue;
            }
            assert_eq!(s.memory().count(), n);
            let t = ask(&e.clone().with_memory_limits(n + 1, 256), &mut s, LIST);
            assert_eq!((t.memory_steps, t.reports.len()), (n + 1, n));
            for j in 0..n {
                assert_eq!(t.response.matches(&format!("ชอบZZ{j:03}มาก")).count(), 1);
            }
            let short = ask(&e.clone().with_memory_limits(n, 256), &mut s, LIST);
            assert_eq!(short.status, Status::Incomplete);
            assert!(short.reports.is_empty() && !short.response.contains("ZZ"));
        }
    }
    #[test]
    fn evidence_identity_and_rejection() {
        let e = Engine::default();
        let mut s = Session::default();
        e.turn(&mut s, "ผมชอบชามาก");
        e.turn(&mut s, "ผมชอบชานิดหน่อย");
        e.turn(&mut s, "ผมชอบกาแฟ");
        let t = ask(&e, &mut s, LIST);
        let p = t.preference_plan().unwrap();
        assert_eq!(p.goal, PreferenceGoal::Recall);
        assert_eq!(p.clauses.len(), 2);
        for ((target, r), (k, original)) in p.clauses.iter().zip(&t.reports) {
            let Key::Semantic(Entity::Speaker, Predicate::Preference(Some(content)), Time::Present) =
                k
            else {
                panic!()
            };
            assert!(std::ptr::eq(*target, content) && std::ptr::eq(*r, original));
            assert_eq!(r.source, Source::UserReported);
            assert_eq!(r.status, UseStatus::Usable);
            assert_ne!(intensity(&r.scope), Some(Degree::High));
        }
        for status in [UseStatus::Historical, UseStatus::Disputed(1)] {
            let mut x = ask(&e, &mut s, LIST);
            x.reports[1].1.status = status;
            assert!(x.preference_plan().is_none());
        }
        let mut x = ask(&e, &mut s, "ผมชอบชาไหม");
        assert_eq!(x.preference_plan().unwrap().goal, PreferenceGoal::Confirm);
        x.reports = ask(&e, &mut s, "ผมชอบกาแฟไหม").reports;
        x.reports[0]
            .1
            .scope
            .insert(0, Operator::Intensity(Degree::High));
        assert!(x.preference_plan().is_none());
        let mut t = e.analyze(&s, LIST);
        let (plan, d) = prepare(&t, &s);
        t.plan = plan;
        assert_eq!(
            e.finish(&mut s, t, d).response,
            ask(&e, &mut s, LIST).response
        );
        let (mut t, l) = e.analyze_for_output(&s, LIST);
        let (plan, d) = prepare(&t, &s);
        t.plan = plan;
        let rejected = e.finish_with_labels(&mut Session::default(), t, d, l);
        assert_eq!(rejected.plan, Plan::Retry);
        assert!(!rejected.response.contains("ชอบ"));
    }
    #[test]
    fn session_and_output() {
        let e = Engine::default();
        let mut s = Session::default();
        e.turn(&mut s, "ผมชอบชามาก");
        assert!(
            e.turn_with_output(&mut s, LIST, |x| {
                assert!(x.contains("ชอบชามาก"));
                Err(())
            })
            .is_err()
        );
        assert_eq!(ask(&e, &mut Session::default(), LIST).plan, Plan::Unknown);
        assert!(ask(&e, &mut s, LIST).response.contains("ชอบชามาก"));
        assert_eq!(
            ask(&e.clone().with_memory_limits(1, 256), &mut s, "ผมชอบชาไหม").plan,
            Plan::Matches(true)
        );
        assert_eq!(
            ask(&e.clone().with_memory_limits(0, 256), &mut s, "ผมชอบชาไหม").status,
            Status::Incomplete
        );
        s.reset();
        assert_eq!(ask(&e, &mut s, LIST).plan, Plan::Unknown);
    }
    #[test]
    fn whole_result_controls() {
        let e = Engine::default();
        for extra in ["ผมชอบอ่านหนังสือ", "ผมชอบ«ลม»", "ตอนนี้ผมชอบกาแฟ"]
        {
            let mut s = Session::default();
            e.turn(&mut s, "ผมชอบชามาก");
            e.turn(&mut s, extra);
            let t = ask(&e, &mut s, LIST);
            assert_eq!(t.reports.len(), 2, "{extra}");
            assert!(
                t.preference_plan().is_none()
                    && t.response.contains(" และ ")
                    && !t.response.contains("มาก"),
                "{extra} {}",
                t.response
            );
            assert!(ask(&e, &mut s, "ผมชอบชาไหม").preference_plan().is_some());
        }
        let mut s = Session::default();
        e.turn(&mut s, "ผมชอบชามาก");
        for q in [
            "ตอนนี้ผมชอบอะไรบ้าง",
            "ผมชอบชานิดหน่อยไหม",
            "ผมไม่ชอบชาไหม",
            "ผมชอบกาแฟไหม",
            "มาลีชอบชาไหม",
        ] {
            let t = ask(&e, &mut s, q);
            assert!(t.preference_plan().is_none(), "{q}");
        }
        e.turn(&mut s, "ผมไม่ชอบชา");
        assert_eq!(ask(&e, &mut s, "ผมชอบชาไหม").plan, Plan::Matches(false));
        assert_eq!(ask(&e, &mut s, "ผมไม่ชอบชาไหม").response, "ใช่ ตามข้อมูลที่คุณบอก");
    }
}

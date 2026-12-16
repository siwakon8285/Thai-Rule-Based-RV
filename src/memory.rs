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

impl Candidate {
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
            [Prefer] | [Negate, Prefer] | [Intensity(_), Prefer] => Predicate::Preference(content),
            [Desire] | [Negate, Desire] => Predicate::Desire(content?),
            [Intend] | [Intend, Prospective] | [Prospective] => Predicate::Plan(content?),
            [] | [Negate] if time != Time::Future => Predicate::Event(content?),
            _ => return None,
        };
        Some(Key::Semantic(actor.clone(), predicate, time))
    }
    fn datum(&self) -> Option<Datum> {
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
        let Some(key) = c.semantic_key() else {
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
        if let Key::Semantic(actor, Predicate::Preference(None), time) = &key {
            let activities_only = matches!(
                c.frame,
                Frame::Inquiry {
                    activities_only: true,
                    ..
                }
            );
            for (k, entry) in s.memory() {
                self.memory_step()?;
                if let Key::Semantic(person, Predicate::Preference(Some(content)), when) = k
                    && (!activities_only || matches!(content, Content::Event(..)))
                    && person == actor
                    && when == time
                    && let Value::Report(report) = &entry.current
                    && report.datum == Datum::Polarity(!c.scope.contains(&Operator::Negate))
                {
                    self.reports.push((k.clone(), report.clone()));
                }
            }
        } else if let Some(entry) = s.facts.get(&key) {
            let value = if matches!(c.frame, Frame::Identity { former: true, .. }) {
                entry.previous.as_ref()
            } else {
                Some(&entry.current)
            };
            if let Some(Value::Report(r)) = value {
                self.reports.push((key, r.clone()));
            }
        }
        let turn = match self.reports.as_slice() {
            [(_, r)] if !matches!(r.status, UseStatus::Disputed(_)) => Some(r.turn),
            _ => None,
        };
        self.chosen.as_mut().unwrap().fact_turn = turn;
        self.candidates[0].fact_turn = turn;
        Ok(())
    }
}
impl Session {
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
            let unchanged = self.facts.get(&key).is_some_and(|entry| {
                let Value::Report(old) = &entry.current else {
                    return false;
                };
                old.datum == report.datum
                    && old.scope == report.scope
                    && old.status == report.status
            });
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
                Key::Semantic(actor, Predicate::Preference(_), _),
                Some(Topic {
                    key: Key::Semantic(old, Predicate::Preference(_), _),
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
pub(super) fn semantic_plan(t: &Turn, c: &Candidate, default: Plan) -> (Plan, Change) {
    if c.semantic_key().is_none() {
        return (default, Change::Clear);
    }
    // คำถามที่มีชื่อเพื่อนยังไม่ได้แนะนำบุคคล ห้ามส่งต่อเป็นเป้าหมาย
    if matches!(
        c.frame,
        Frame::Identity {
            actor: Entity::Related(_, 0),
            ..
        }
    ) {
        return (Plan::Unknown, Change::Clear);
    }
    if c.act == Act::Assert && !c.slot_grounded() {
        return (Plan::AskMissing(Request::BoundLabel), Change::Clear);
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
    if c.act != Act::Assert
        && t.reports
            .iter()
            .any(|(_, r)| matches!(r.status, UseStatus::Disputed(_)))
    {
        return (Plan::NameUncertain, Change::Clear);
    }
    let plan = match (&c.frame, c.act) {
        (Frame::Identity { .. }, Act::Assert) => Plan::Named,
        (_, Act::AskInfo) => {
            if t.reports.is_empty() {
                Plan::Unknown
            } else {
                Plan::Retrieved
            }
        }
        (Frame::State { .. }, Act::AskWhether) if !t.reports.is_empty() => Plan::Historical,
        (_, Act::AskWhether) => t.reports.first().map_or(Plan::Unknown, |(_, r)| {
            if c.scope
                .iter()
                .any(|op| matches!(op, Operator::Intensity(_)))
                && r.scope != c.scope
            {
                return Plan::Unknown;
            }
            if c.scope.contains(&Operator::Intend) != r.scope.contains(&Operator::Intend) {
                return Plan::Unknown;
            }
            Plan::Matches(Some(r.datum.clone()) == c.datum())
        }),
        _ => default,
    };
    (plan, Change::Semantic(Box::new(c.clone())))
}
impl Engine {
    pub(super) fn render_memory(&self, t: &Turn) -> String {
        let c = t.chosen.as_ref().unwrap();
        match &c.frame {
            Frame::State {
                condition,
                experiencer,
            } => {
                let r = &t.reports[0].1;
                let who = self.entity_label(experiencer);
                let polarity = if r.datum == Datum::Polarity(false) {
                    "ไม่"
                } else {
                    ""
                };
                let degree = match r.scope.last() {
                    Some(Operator::Intensity(Degree::High)) => "มาก",
                    Some(Operator::Intensity(Degree::Low)) => "นิดหน่อย",
                    _ => "",
                };
                let state = self.lex.label(Class::State, condition);
                let when = match r.scope.first() {
                    Some(Operator::Temporal(Time::Past)) => "ในอดีต ",
                    Some(Operator::Temporal(Time::Today)) => "วันนี้ ",
                    _ => "",
                };
                format!("คุณเคยบอกว่า{when}{who}{polarity}{state}{degree} แต่ยังยืนยันสภาวะตอนนี้ไม่ได้ครับ")
            }
            Frame::Identity {
                actor,
                label,
                former,
            } => {
                let who = self.entity_label(actor);
                if c.act == Act::Assert {
                    return format!("บันทึกแล้วว่า{who}ชื่อ {} ครับ", label.as_ref().unwrap());
                }
                let Datum::Label(name) = &t.reports[0].1.datum else {
                    unreachable!()
                };
                let when = if *former {
                    "ก่อนแก้ครั้งล่าสุด "
                } else {
                    ""
                };
                format!("ตามที่คุณบอก {when}{who}ชื่อ {name} ครับ")
            }
            Frame::Inquiry { actor, .. } => {
                let who = self.entity_label(actor);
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
                let polarity = if c.scope.contains(&Operator::Negate) {
                    "ไม่"
                } else {
                    ""
                };
                format!("ตามที่คุณบอก {who}{polarity}ชอบ{items}ครับ")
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

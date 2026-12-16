use super::*;
use Class::{Condition, Correction, Negation, Noun, Number, Owner, Pronoun, Query, Question, Verb};

struct Search<'a> {
    knowledge: Option<&'a knowledge::Knowledge>,
    turn: &'a mut Turn,
    snapshot: &'a Session,
}

pub(super) fn resolve(turn: &mut Turn, snapshot: &Session, k: &knowledge::Knowledge) {
    let mut search = Search {
        turn,
        snapshot,
        knowledge: Some(k),
    };
    search.turn.referent_intents.clear();
    search.turn.identity_readings.clear();
    let complete = search.walk(false).and_then(|_| {
        search.turn.check_types(k)?;
        if search.turn.candidates.is_empty()
            && search.turn.issues.is_empty()
            && search.turn.partials.is_empty()
            && !search.turn.rules.contains(&"classifier.incompatible")
        {
            search.walk(true)?;
        }
        search.turn.group_equivalent()?;
        // ทางอ่านนอกสิทธิ์คัดค้านได้เมื่อมีข้อเสนอระบุตัวบุคคลเท่านั้น
        let t = &mut search.turn;
        if let Some(actor) = t.candidates.iter().find_map(|c| match &c.frame {
            Frame::State {
                experiencer: actor, ..
            }
            | Frame::Interest { actor, .. }
                if c.reference == Reference::Answer && c.act == Act::Assert =>
            {
                Some(actor)
            }
            _ => None,
        }) {
            if !t.referent_intents.is_empty()
                && !t.issues.contains(&ReferenceIssue::CompetingIntent)
            {
                t.issues.push(ReferenceIssue::CompetingIntent);
                t.rules.push("context.referent_force");
            }
            if t.identity_readings
                .iter()
                .any(|r| !r.authorized || &r.person != actor)
                && !t.issues.contains(&ReferenceIssue::CompetingActors)
            {
                t.issues.push(ReferenceIssue::CompetingActors);
            }
        }
        search.turn.competing_fragments()
    });
    let t = search.turn;
    if let Err(limit) = complete {
        t.status = Status::Incomplete;
        t.rules.push(limit);
    } else if complete == Ok(true)
        || !t.clauses.is_empty() && !t.candidates.is_empty()
        || t.candidates.len() > 1
        || (!t.candidates.is_empty() && (!t.issues.is_empty() || !t.partials.is_empty()))
        || t.issues.iter().any(|issue| {
            matches!(
                issue,
                ReferenceIssue::TopicChanged | ReferenceIssue::CompetingActors
            ) || (*issue == ReferenceIssue::NoAntecedent && !snapshot.people.is_empty())
        })
    {
        t.status = Status::Ambiguous;
        t.rules.push("resolve.ambiguous");
        for c in &mut t.candidates {
            c.decision = Decision::RejectedAmbiguous;
        }
    } else if t
        .candidates
        .first()
        .is_some_and(|c| c.act == Act::Assert && !c.slot_grounded())
    {
        match t.ungrounded_label() {
            Ok(()) => {
                t.status = Status::Partial;
                t.rules.push("slot.unverified");
            }
            Err(limit) => {
                t.status = Status::Incomplete;
                t.rules.push(limit);
            }
        }
    } else if let Some(c) = t.candidates.first_mut() {
        c.select(snapshot);
        t.chosen = Some(c.clone());
        t.status = Status::Understood;
        t.rules.push("resolve.unique");
    } else if !t.partials.is_empty() && t.issues.is_empty() {
        t.status = Status::Partial;
        t.rules.push("resolve.partial");
    } else {
        t.rules.push("resolve.no_grounded_frame");
    }
}

impl Candidate {
    fn select(&mut self, snapshot: &Session) {
        // ให้รหัสบุคคลใหม่หลังเลือกเจตนาและยืนยันช่วงชื่อแล้วเท่านั้น
        if self.act == Act::Assert
            && let Frame::Identity {
                actor: Entity::Related(_, id),
                label: Some(_),
                ..
            } = &mut self.frame
        {
            *id = snapshot.discourse.turn.saturating_add(1);
        }
        self.decision = Decision::Selected;
    }
}

// ตรึง RAW ก่อนวิเคราะห์และใช้คลังกับงบเดิมเมื่อตรวจทุกทางอ่านซ้ำ
pub(super) struct ReferentialInput {
    pending: Pending,
    engine: Engine,
    raw: String,
}
impl ReferentialInput {
    pub(super) fn new(engine: &Engine, raw: &str, pending: &Pending) -> Self {
        Self {
            pending: pending.clone(),
            engine: engine.clone(),
            raw: raw.into(),
        }
    }
}
impl std::fmt::Debug for ReferentialInput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReferentialInput")
            .field("bytes", &self.raw.len())
            .finish()
    }
}

struct ReferentialEvidence {
    input: Arc<ReferentialInput>,
    edges: Vec<Evidence>,
    intents: Vec<ReferentReading>,
    identities: Vec<IdentityReading>,
}

pub(super) struct SelectedPath {
    referential: Option<ReferentialEvidence>,
    lex: Arc<Lexicon>,
    raw: String,
    indices: Vec<usize>,
    words: Vec<Evidence>,
    scan_budget: usize,
    edge_budget: usize,
    limits: Work,
    memory_budget: usize,
    capacity: usize,
}
impl SelectedPath {
    pub(super) fn capture(t: &Turn) -> Option<Self> {
        let [selected] = t.candidates.as_slice() else {
            return None;
        };
        if t.status != Status::Understood
            || selected.decision != Decision::Selected
            || t.chosen.as_ref() != Some(selected)
        {
            return None;
        }
        Some(Self {
            referential: t
                .referential_input
                .clone()
                .map(|input| ReferentialEvidence {
                    input,
                    edges: t.evidence.clone(),
                    intents: t.referent_intents.clone(),
                    identities: t.identity_readings.clone(),
                }),
            lex: t.lex.clone(),
            raw: t.input.clone(),
            indices: selected.edges.clone(),
            scan_budget: t.scan_budget,
            edge_budget: t.edge_budget,
            words: selected
                .edges
                .iter()
                .map(|&i| t.evidence.get(i).cloned())
                .collect::<Option<_>>()?,
            limits: t.limits,
            memory_budget: t.memory_budget,
            capacity: t.capacity,
        })
    }

    fn covers_input(&self) -> bool {
        let mut offset = 0;
        for word in &self.words {
            if !self
                .raw
                .get(offset..word.span.start)
                .is_some_and(|gap| gap.trim().is_empty())
                || self.raw.get(word.span.clone()) != Some(word.surface.as_str())
                || word.surface.is_empty()
            {
                return false;
            }
            if word.class == Class::Label && word.surface != word.concept {
                return false;
            }
            if word.class == Class::Quoted
                && word
                    .surface
                    .strip_prefix('«')
                    .and_then(|v| v.strip_suffix('»'))
                    != Some(word.concept.as_str())
            {
                return false;
            }
            offset = word.span.end;
        }
        self.raw[offset..].trim().is_empty()
    }

    pub(super) fn matches(self, snapshot: &Session, change: &Change) -> bool {
        let Some(c) = change.candidate() else {
            return false;
        };
        if self.indices != c.edges || self.words.len() != self.indices.len() || !self.covers_input()
        {
            return false;
        }
        // ห้ามลดการตรวจเหลือทางเดียวเมื่อคำถามหายหรือเปลี่ยนขอบเขต
        if self.referential.is_some() || snapshot.pending().is_some_and(Pending::asks_person) {
            let Some(evidence) = self.referential else {
                return false;
            };
            let source = evidence.input;
            if source.raw != self.raw
                || !Arc::ptr_eq(&source.engine.lex, &self.lex)
                || snapshot.pending() != Some(&source.pending)
                || !source.pending.live(snapshot)
            {
                return false;
            }
            // วิเคราะห์ใหม่จากต้นฉบับโดยไม่เผยแพร่หรือเปลี่ยน session
            let replay = source.engine.analyze(snapshot, &source.raw);
            return replay.status == Status::Understood
                && replay.evidence == evidence.edges
                && replay.referent_intents == evidence.intents
                && replay.identity_readings == evidence.identities
                && replay.chosen.as_ref() == Some(c)
                && self
                    .indices
                    .iter()
                    .map(|&i| replay.evidence.get(i))
                    .eq(self.words.iter().map(Some));
        }
        // ใช้กฎเดิมกับทางอ่านเดียว ไม่เดิน lattice หรือเลือกความหมายใหม่
        let mut turn = Turn::new(
            snapshot,
            self.raw.clone(),
            self.lex.clone(),
            self.limits,
            self.memory_budget,
            self.capacity,
        );
        // การเปลี่ยนจำนวนหรือโต้แย้งชื่อต้องตรงกับขอบจาก RAW แม้มีการเปลี่ยน
        // รหัสในหลักฐานและเป้าหมายในข้อเสนอไปพร้อมกัน
        if matches!(
            change,
            Change::Dispute { .. } | Change::Report { .. } | Change::DenyName(_)
        ) {
            turn.scan_budget = self.scan_budget;
            turn.edge_budget = self.edge_budget;
            if self.lex.scan(&self.raw, &mut turn).is_err()
                || !self
                    .indices
                    .iter()
                    .zip(&self.words)
                    .all(|(&i, word)| turn.evidence.get(i) == Some(word))
            {
                return false;
            }
        }
        turn.evidence = self.words;
        let path: Vec<_> = (0..turn.evidence.len()).collect();
        let mut search = Search {
            knowledge: None,
            turn: &mut turn,
            snapshot,
        };
        if search.compose(&path).is_err() {
            return false;
        }
        let [expected] = turn.candidates.as_mut_slice() else {
            return false;
        };
        expected.select(snapshot);
        // ขอบในทางอ่านย่อมีเลขต่อเนื่อง คืนเลขเดิมก่อนตรวจบทบาท
        for anchor in &mut expected.anchors {
            anchor.edge = self.indices[anchor.edge];
        }
        if let Some(slot) = &mut expected.slot {
            slot.edge = self.indices[slot.edge];
        }
        if let Some(f) = expected.frame.possession()
            && f.quantity == Quantity::Unspecified
            && snapshot.count(&f.roles).is_none()
            && snapshot.discourse.unquantified.len() >= self.capacity
            && !snapshot.discourse.unquantified.contains_key(&f.roles)
        {
            return false;
        }
        if let Some(f) = expected.frame.possession()
            && matches!(f.quantity, Quantity::Exact(_))
            && snapshot.facts.len() >= self.capacity
            && snapshot.count(&f.roles).is_none()
        {
            return false;
        }
        if expected.writes()
            && snapshot.facts.len() >= self.capacity
            && !expected
                .semantic_key()
                .is_some_and(|key| snapshot.facts.contains_key(&key))
        {
            return false;
        }
        expected.frame == c.frame
            && expected.act == c.act
            && expected.scope == c.scope
            && expected.ending == c.ending
            && expected.reference == c.reference
            && expected.focus_turn == c.focus_turn
            && expected.decision == c.decision
            && expected.slot == c.slot
            && expected.anchors == c.anchors
            && expected.rules == c.rules
    }
}

enum Mention<'a> {
    Named(&'a str, &'a str),
    ThirdPerson(&'a str),
    Focus,
}
struct Target {
    roles: Roles,
    reference: Reference,
    focus_turn: Option<u64>,
    fact_turn: Option<u64>,
}

// ใช้หัวข้อล่าสุดเพื่อระบุเป้าหมายก่อนตรวจหน่วย ห้ามค้นเจ้าของย้อนหลังจากหน่วยที่ตรงกัน
fn resolve_target(
    s: &Session,
    mention: Mention<'_>,
    unit: &Classifier,
) -> Result<Target, ReferenceIssue> {
    use ReferenceIssue::*;
    let focus = s.discourse.focus.as_ref();
    let (roles, reference) = match mention {
        Mention::Named(id, item) => (
            Roles {
                owner: Entity::named(id),
                item: item.into(),
            },
            Reference::Explicit,
        ),
        Mention::ThirdPerson(item) => {
            let key = focus.ok_or(NoAntecedent)?;
            if key.owner == Entity::Speaker || key.item != item {
                return Err(TopicChanged);
            }
            (key.clone(), Reference::ThirdPerson)
        }
        Mention::Focus => (focus.ok_or(MissingFocus)?.clone(), Reference::Focus),
    };
    let fact = s.usable_fact(&roles);
    if reference == Reference::Focus && fact.ok_or(MissingFact)?.classifier != *unit {
        return Err(WrongClassifier);
    }
    Ok(Target {
        roles,
        reference,
        focus_turn: (reference != Reference::Explicit).then_some(s.discourse.turn),
        fact_turn: fact.map(|f| f.turn),
    })
}

// รหัสของ Owner ใช้ระบุบุคคลเมื่อเป็นประธานเท่านั้น ชื่อใช้รูปคำเดิม
fn label_value(word: &Evidence) -> Option<String> {
    match word.class {
        Owner if word.concept != "speaker" => Some(word.surface.clone()),
        Class::Label | Class::Quoted => Some(word.concept.clone()),
        _ => None,
    }
}

impl Ending {
    // อ่านคำลงท้ายจากขวา เก็บคุณสมบัติของทั้งคำรวมและคำแยกไว้ก่อนเลือกเจตนา
    pub(super) fn read<'a>(
        kinds: &[Class],
        token: impl Fn(usize) -> &'a Evidence,
    ) -> (usize, Self) {
        let mut end = kinds.len();
        let mut evidence = Self::default();
        if kinds.last() == Some(&Question) && token(end - 1).concept == "mark" {
            evidence.question_mark = true;
            end -= 1;
        }
        if kinds[..end].last() == Some(&Class::Particle) {
            end -= 1;
            let id = token(end).concept.as_str();
            let split = matches!(id, "polite" | "ask")
                && kinds[..end].last() == Some(&Class::Particle)
                && token(end - 1).concept == "soft";
            if split {
                end -= 1;
            }
            evidence.rough = id == "rough";
            evidence.polite = matches!(id, "polite" | "ask" | "soft_polite" | "soft_ask");
            evidence.softened = split || matches!(id, "soft" | "soft_polite" | "soft_ask");
            if matches!(id, "ask" | "soft_ask") {
                evidence.confirmation = if evidence.softened {
                    Confirmation::Possible
                } else {
                    Confirmation::Question
                };
            }
        }
        if kinds[..end].last() == Some(&Question) {
            end -= 1;
            if token(end).concept == "mark" {
                evidence.question_mark = true;
            } else {
                evidence.polar = true;
            }
        }
        (end, evidence)
    }

    pub(super) fn asks_or_confirms(self) -> bool {
        self.explicit_question() || self.confirmation != Confirmation::None
    }

    pub(super) fn explicit_question(self) -> bool {
        self.question_mark || self.polar || self.confirmation == Confirmation::Question
    }
}

// คงลำดับตัวดำเนินการจากนอกเข้าใน ใช้ข้อจำกัดเดียวกันก่อนตรวจบทบาทเฉพาะกรอบ
struct Clause<'a> {
    actor: &'a Evidence,
    scope: Vec<Operator>,
    core: &'a [&'a Evidence],
}
impl<'a> Clause<'a> {
    fn read(words: &'a [&'a Evidence]) -> Option<Self> {
        Self::read_with_actor(words, None)
    }
    fn read_with_actor(mut words: &'a [&'a Evidence], bound: Option<&'a Evidence>) -> Option<Self> {
        use Operator::*;
        let mut scope = Vec::new();
        if words.first()?.class == Condition {
            scope.push(Conditional);
            words = &words[1..];
        }
        let mut time = None;
        if words.first()?.class == Class::Time {
            time = Some(words[0]);
            words = &words[1..];
        }
        let actor = if let Some(actor) = bound {
            actor
        } else {
            let actor = *words.first()?;
            if !matches!(actor.class, Owner | Pronoun) {
                return None;
            }
            words = &words[1..];
            actor
        };
        if time.is_none() && words.first()?.class == Class::Time {
            time = Some(words[0]);
            words = &words[1..];
        }
        if time.is_none() && words.last()?.class == Class::Time {
            time = words.last().copied();
            words = &words[..words.len() - 1];
        }
        if let Some(t) = time {
            scope.push(Temporal(match t.concept.as_str() {
                "past" => Time::Past,
                "present" => Time::Present,
                "today" => Time::Today,
                "future" => Time::Future,
                _ => return None,
            }));
        }
        let mut feel = false;
        while let Some(w) = words
            .first()
            .filter(|w| matches!(w.class, Class::Operator | Negation | Class::Feel))
        {
            if w.class == Class::Feel {
                if feel {
                    return None;
                }
                feel = true;
                words = &words[1..];
                continue;
            }
            let op = match w.concept.as_str() {
                "not" => Negate,
                "deny"
                    if words.get(1).is_some_and(|next| {
                        next.class == Class::Name || next.concept == "prefer"
                    }) =>
                {
                    Negate
                }
                "desire" => Desire,
                "prefer" => Prefer,
                "obligation" => Obligation,
                "intend" => Intend,
                "possible" => Possible,
                "prospective" => Prospective,
                "possible_future" => {
                    if scope.contains(&Possible) {
                        return None;
                    }
                    scope.push(Possible);
                    Prospective
                }
                _ => return None,
            };
            if scope.last() == Some(&op) || (op != Negate && scope.contains(&op)) {
                return None;
            }
            scope.push(op);
            words = &words[1..];
        }
        if feel && words.first()?.class != Class::State {
            return None;
        }
        if words.last()?.class == Class::Degree {
            scope.push(Intensity(if words.last()?.concept == "high" {
                Degree::High
            } else {
                Degree::Low
            }));
            words = &words[..words.len() - 1];
        }
        Some(Self {
            actor,
            scope,
            core: words,
        })
    }
}

// ใช้กฎขอบเขตชุดเดียวกับประโยคเต็ม โดยยืมหลักฐานคนละรอบ ไม่สร้างข้อความใหม่
pub(super) fn completed_state(
    experiencer: Entity,
    actor: &Evidence,
    words: &[Evidence],
) -> Option<(Frame, Vec<Operator>)> {
    let refs: Vec<_> = words.iter().collect();
    let clause = Clause::read_with_actor(&refs, Some(actor))?;
    let [condition] = clause.core else {
        return None;
    };
    if condition.class != Class::State {
        return None;
    }
    Some((
        Frame::State {
            experiencer,
            condition: condition.concept.clone(),
        },
        clause.scope,
    ))
}
impl Search<'_> {
    // เดินลึกด้วยกองเส้นทางบน heap จำนวนไบต์และงบค้นจำกัดงานโดยไม่ตัดที่เก้าคำ
    fn walk(&mut self, partial: bool) -> Result<(), &'static str> {
        let mut stack = vec![(0, Vec::new())];
        while let Some((offset, path)) = stack.pop() {
            let t = &mut self.turn;
            if partial {
                if t.work.partial >= t.limits.partial {
                    return Err("limit.partial");
                }
                t.work.partial += 1;
            } else {
                if t.steps >= t.budget {
                    return Err("limit.search");
                }
                t.steps += 1;
            }
            let start = t.input.len() - t.input[offset..].trim_start().len();
            if start == t.input.len() {
                if partial {
                    t.inspect_path(&path)?;
                } else {
                    self.compose(&path)?;
                }
                continue;
            }
            let first = t.evidence.partition_point(|e| e.span.start < start);
            let last = t.evidence.partition_point(|e| e.span.start <= start);
            if partial && first == last {
                let next = t
                    .evidence
                    .get(first)
                    .map_or(t.input.len(), |e| e.span.start);
                stack.push((next, path));
                continue;
            }
            for i in (first..last).rev() {
                let mut next = path.clone();
                next.push(i);
                stack.push((t.evidence[i].span.end, next));
            }
        }
        Ok(())
    }
    fn compose(&mut self, path: &[usize]) -> Result<(), &'static str> {
        let t = &mut self.turn;
        let s = self.snapshot;
        let kinds: Vec<_> = path.iter().map(|&i| t.evidence[i].class).collect();
        let (end, ending) = Ending::read(&kinds, |i| &t.evidence[path[i]]);
        let kinds = &kinds[..end];
        if t.answer(s, path, kinds, ending)? {
            return Ok(());
        }
        t.offer(path, kinds, ending)?;
        if !ending.asks_or_confirms() {
            t.clause_pair(&path[..end])?;
            if let [Noun, Class::Additional, Number, Class::Classifier] = kinds {
                t.memory_step()?;
                if let Some(Topic {
                    key: Key::Count(previous),
                    turn,
                    question: false,
                    competitor: None,
                }) = &s.discourse.topic
                    && *turn == s.discourse.turn
                    && s.usable_fact(previous).is_some()
                {
                    t.memory_step()?;
                    let item = &t.evidence[path[0]];
                    let unit = &t.evidence[path[3]].concept;
                    let roles = Roles {
                        owner: previous.owner.clone(),
                        item: item.concept.clone(),
                    };
                    if item.compatibility.as_ref() == Some(unit)
                        && roles.item != previous.item
                        && s.count(&roles).is_none()
                        && !s.discourse.unquantified.contains_key(&roles)
                    {
                        let target = Target {
                            roles,
                            reference: Reference::Continuation,
                            focus_turn: Some(*turn),
                            fact_turn: None,
                        };
                        return t.add_possession(
                            Ok(target),
                            Quantity::Exact(t.evidence[path[2]].concept.parse().unwrap()),
                            Classifier(unit.clone()),
                            vec![],
                            ending,
                            path,
                        );
                    }
                }
            }
        }
        if !ending.polar {
            let context = match kinds {
                [Class::Total, Query, Class::Classifier] => {
                    t.memory_step()?;
                    if let Some(Topic {
                        key: Key::Count(roles),
                        turn,
                        question: false,
                        ..
                    }) = &s.discourse.topic
                        && *turn == s.discourse.turn
                        && let Some(k) = self.knowledge
                    {
                        t.inventory_topic(
                            k,
                            roles,
                            Classifier(t.evidence[path[2]].concept.clone()),
                        )?
                    } else {
                        None
                    }
                }
                [Class::Boundary, Class::Possessive, Owner]
                    if t.evidence[path[0]].concept == "next" && ending.softened =>
                {
                    t.memory_step()?;
                    if let Some(p) = &s.discourse.proof
                        && p.turn == s.discourse.turn
                        && let Inquiry::Inventory { category, unit, .. } = &p.reasoning.query
                    {
                        Some(Inquiry::Inventory {
                            owner: Entity::named(&t.evidence[path[2]].concept),
                            category: category.clone(),
                            unit: unit.clone(),
                        })
                    } else {
                        None
                    }
                }
                _ => None,
            };
            if let Some(q) = context {
                return t.finish_candidate(Candidate {
                    slot: None,
                    anchors: vec![],
                    ending,
                    frame: Frame::Reason(q),
                    act: Act::AskInfo,
                    rules: vec!["context.inventory"],
                    scope: vec![],
                    reference: Reference::Continuation,
                    focus_turn: Some(s.discourse.turn),
                    fact_turn: None,
                    edges: path.into(),
                    alternatives: vec![],
                    decision: Decision::RejectedIncomplete,
                });
            }
        }
        let edges = &t.evidence;

        let token = |i: usize| &edges[path[i]];

        if let Some((frame, act, rule)) =
            inquiry(kinds, token, ending).or_else(|| conversation(kinds, token, ending))
        {
            return t.finish_candidate(Candidate {
                slot: None,
                anchors: vec![],
                ending,
                frame,
                act,
                rules: vec![rule],
                scope: vec![],
                reference: if matches!(kinds.first(), Some(Owner | Noun)) {
                    Reference::Explicit
                } else {
                    Reference::DirectSpeech
                },
                focus_turn: None,
                fact_turn: None,
                edges: path.into(),
                alternatives: vec![],
                decision: Decision::RejectedIncomplete,
            });
        }
        if matches!(
            kinds,
            [
                Class::Relation,
                Owner,
                Class::Name,
                Class::Label | Class::Quoted | Owner | Class::What
            ] | [
                Class::Relation,
                Class::Possessive,
                Owner,
                Class::Name,
                Class::Label | Class::Quoted | Owner | Class::What
            ]
        ) && token(end - 3).concept == "speaker"
        {
            let relation = token(0).concept.clone();
            let value = token(end - 1);
            let label = if value.class == Class::What {
                if ending.polar {
                    return Ok(());
                }
                None
            } else {
                let Some(name) = label_value(value) else {
                    return Ok(());
                };
                Some(name)
            };
            let mut id = 0;
            if label.is_none() {
                for (key, _) in s.memory() {
                    t.memory_step()?;
                    if let Key::Semantic(Entity::Related(kind, turn), Predicate::Identity, _) = key
                        && *kind == relation
                    {
                        if id != 0 {
                            t.issues.push(ReferenceIssue::CompetingActors);
                            return Ok(());
                        }
                        id = *turn;
                    }
                }
            }
            return t.statement(
                Frame::Identity {
                    actor: Entity::Related(relation, id),
                    label,
                    former: false,
                },
                vec![],
                ending,
                path,
                "relation.introduction",
            );
        }
        if !ending.explicit_question() && kinds == [Correction, Number, Class::Classifier] {
            let classifier = Classifier(token(2).concept.clone());
            let quantity = Quantity::Exact(token(1).concept.parse().unwrap());
            t.memory_step()?;
            let target = resolve_target(s, Mention::Focus, &classifier);
            return t.add_possession(target, quantity, classifier, vec![], ending, path);
        }
        if !ending.explicit_question() && matches!(kinds, [Owner, Verb, Noun, Number]) {
            return t.inspect_path(path);
        }
        let owned: Vec<_> = path[..end].iter().map(|&i| edges[i].clone()).collect();
        let mut words: Vec<_> = owned.iter().collect();
        // การละประธานให้สิทธิ์อ่านเมื่อถามหัวข้อเดิมเท่านั้น
        let implicit = matches!(kinds.first(), Some(Class::Operator | Negation))
            && kinds.contains(&Class::What);
        let placeholder = Evidence {
            transformation: Transformation::Direct,
            span: 0..0,
            class: Pronoun,
            concept: "third".into(),
            surface: String::new(),
            compatibility: None,
        };
        if implicit {
            words.insert(0, &placeholder);
        }

        let Some(Clause {
            actor,
            mut scope,
            core,
        }) = Clause::read(&words)
        else {
            return Ok(());
        };
        let conditional = scope.contains(&Operator::Conditional);
        if conditional && ending.explicit_question() {
            return Ok(());
        }
        let core = if let [motion, activity, aspect] = core
            && motion.class == Class::Motion
            && activity.class == Class::Activity
            && aspect.class == Class::Motion
            && aspect.concept == "come"
            && scope.is_empty()
        {
            scope.push(Operator::Temporal(Time::Past));
            &core[..2]
        } else {
            core
        };
        let core = if matches!(
            scope.as_slice(),
            [Operator::Negate, Operator::Prefer]
                | [
                    Operator::Temporal(Time::Present),
                    Operator::Negate,
                    Operator::Prefer
                ]
        ) && core.last().is_some_and(|w| w.class == Class::Changed)
        {
            &core[..core.len() - 1]
        } else {
            core
        };
        let classes: Vec<_> = core.iter().map(|w| w.class).collect();
        let degree = matches!(scope.last(), Some(Operator::Intensity(_)));
        // ระดับท้ายกิจกรรมขยายความชอบ ไม่อ้างว่ากิจกรรมนั้นเกิดขึ้นแล้ว
        if degree && let Some(index) = scope.iter().position(|op| *op == Operator::Prefer) {
            let level = scope.pop().unwrap();
            scope.insert(index, level);
        }
        if !ending.polar
            && matches!(
                classes.as_slice(),
                [Class::What]
                    | [Class::What, Class::List]
                    | [Class::Action, Class::What]
                    | [Class::Action, Class::What, Class::List]
            )
            && matches!(
                scope.as_slice(),
                [Operator::Prefer] | [Operator::Negate, Operator::Prefer]
            )
        {
            let (person, reference, focus_turn) = if actor.class == Pronoun {
                t.memory_step()?;
                let Some(Topic {
                    key: Key::Semantic(person, predicate, _),
                    turn,
                    competitor,
                    ..
                }) = &s.discourse.topic
                else {
                    t.issues.push(ReferenceIssue::NoAntecedent);
                    return Ok(());
                };
                if competitor.is_some()
                    || (!implicit && *person == Entity::Speaker)
                    || !(matches!(predicate, Predicate::Preference(_))
                        || (!implicit
                            && matches!(person, Entity::Related(_, 1..))
                            && matches!(predicate, Predicate::Identity)))
                {
                    t.issues.push(ReferenceIssue::CompetingActors);
                    return Ok(());
                }
                (
                    person.clone(),
                    if implicit {
                        Reference::Focus
                    } else {
                        Reference::ThirdPerson
                    },
                    Some(*turn),
                )
            } else {
                (Entity::named(&actor.concept), Reference::Explicit, None)
            };
            return t.finish_candidate(Candidate {
                slot: None,
                anchors: vec![],
                frame: Frame::Inquiry {
                    actor: person,
                    activities_only: classes.first() == Some(&Class::Action),
                },
                scope,
                ending,
                act: Act::AskInfo,
                reference,
                focus_turn,
                fact_turn: None,
                rules: vec!["interest.query"],
                edges: path.into(),
                alternatives: vec![],
                decision: Decision::RejectedIncomplete,
            });
        }
        if actor.class == Pronoun
            && scope.is_empty()
            && !ending.polar
            && classes == [Class::Name, Class::What]
        {
            t.memory_step()?;
            let Some(Topic {
                key: Key::Semantic(person, _, _),
                competitor: None,
                turn,
                ..
            }) = &s.discourse.topic
            else {
                t.issues.push(ReferenceIssue::CompetingActors);
                return Ok(());
            };
            if matches!(person, Entity::Speaker | Entity::Related(_, 0)) {
                t.issues.push(ReferenceIssue::NoAntecedent);
                return Ok(());
            }
            return t.context_statement(
                Frame::Identity {
                    actor: person.clone(),
                    label: None,
                    former: false,
                },
                scope,
                ending,
                path,
                "identity.reference",
                Some(*turn),
            );
        }
        if actor.class == Owner
            && (scope.is_empty()
                || scope == [Operator::Conditional]
                || scope == [Operator::Negate] && classes.first() == Some(&Class::Name))
        {
            let former = classes.first() == Some(&Class::Former);
            let label = match classes.as_slice() {
                [
                    Class::Name | Class::Rename,
                    Class::Label | Class::Quoted | Owner,
                ]
                | [
                    Class::Name,
                    Class::Link,
                    Class::Label | Class::Quoted | Owner,
                ] => {
                    let Some(name) = label_value(core.last().unwrap()) else {
                        return Ok(());
                    };
                    Some(name)
                }
                [Class::Name | Class::Former, Class::What]
                | [Class::Name, Class::Link, Class::What]
                    if scope.is_empty() && !ending.polar =>
                {
                    None
                }
                _ => return self.compose_content(actor, core, scope, ending, path),
            };
            return t.statement(
                Frame::Identity {
                    actor: Entity::named(&actor.concept),
                    label,
                    former,
                },
                scope,
                ending,
                path,
                "identity.label",
            );
        }
        self.compose_content(actor, core, scope, ending, path)
    }
    fn compose_content(
        &mut self,
        actor: &Evidence,
        core: &[&Evidence],
        mut scope: Vec<Operator>,
        ending: Ending,
        path: &[usize],
    ) -> Result<(), &'static str> {
        let s = self.snapshot;
        let t = &mut self.turn;
        let core = if let [base @ .., suffix] = core
            && base.first().is_some_and(|w| {
                matches!(w.class, Class::Activity | Class::Motion | Class::Transitive)
            })
            && scope.is_empty()
            && (suffix.class == Class::Modal
                || suffix.class == Class::State && suffix.concept == "good")
        {
            scope.push(match suffix.concept.as_str() {
                "skill" => Operator::Skill,
                "can" => Operator::Can,
                _ => Operator::Well,
            });
            base
        } else {
            core
        };
        let classes: Vec<_> = core.iter().map(|w| w.class).collect();
        let conditional = scope.contains(&Operator::Conditional);
        let degree = scope.iter().any(|o| matches!(o, Operator::Intensity(_)));
        let mut person = Entity::named(&actor.concept);
        let mut context = None;
        if actor.class == Pronoun && scope.contains(&Operator::Prefer) && !classes.contains(&Verb) {
            t.memory_step()?;
            let Some(Topic {
                key:
                    Key::Semantic(
                        entity @ Entity::Related(_, 1..),
                        Predicate::Identity | Predicate::Preference(_),
                        _,
                    ),
                competitor: None,
                turn,
                ..
            }) = &s.discourse.topic
            else {
                t.issues.push(ReferenceIssue::CompetingActors);
                return Ok(());
            };
            person = entity.clone();
            context = Some(*turn);
        }
        let event_allowed = (actor.class == Owner || context.is_some())
            && (!degree || scope.contains(&Operator::Prefer));
        match classes.as_slice() {
            [Class::Activity]
            | [Class::Motion, Class::Place | Class::Activity]
            | [Class::Transitive, Class::Object]
                if event_allowed =>
            {
                let argument = match core[0].class {
                    Class::Motion if core[1].class == Class::Activity => {
                        Some(Argument::Activity(core[1].concept.clone()))
                    }
                    Class::Motion => Some(Argument::Destination(core[1].concept.clone())),
                    Class::Transitive if core[0].compatibility == core[1].compatibility => {
                        Some(Argument::Object(core[1].concept.clone()))
                    }
                    Class::Transitive => {
                        t.rules.push("argument.incompatible");
                        return Ok(());
                    }
                    _ => None,
                };
                let frame = Frame::Event {
                    actor: person,
                    activity: core[0].concept.clone(),
                    argument,
                };
                t.context_statement(frame, scope, ending, path, "event.activity", context)
            }
            [Noun | Class::Object | Class::Quoted]
                if event_allowed
                    && matches!(scope.last(), Some(Operator::Prefer | Operator::Desire)) =>
            {
                let frame = Frame::Interest {
                    actor: person,
                    item: if core[0].class == Class::Quoted {
                        core[0].surface.clone()
                    } else {
                        core[0].concept.clone()
                    },
                };
                t.context_statement(frame, scope, ending, path, "interest.item", context)
            }
            [Class::State] if actor.class == Owner => {
                let frame = Frame::State {
                    experiencer: Entity::named(&actor.concept),
                    condition: core.last().unwrap().concept.clone(),
                };
                t.statement(frame, scope, ending, path, "state.experiencer")
            }
            [Verb, Noun] | [Verb, Noun, Number | Query, Class::Classifier] if !degree => {
                let noun = core[1];
                let classifier = Classifier(noun.compatibility.clone().unwrap());
                let quantity = if core.len() == 2 {
                    if scope.last() == Some(&Operator::Negate) {
                        *scope.last_mut().unwrap() = Operator::NegatePossession;
                        Quantity::Exact(0)
                    } else {
                        Quantity::Unspecified
                    }
                } else {
                    if classifier.0 != core[3].concept {
                        t.rules.push("classifier.incompatible");
                        return Ok(());
                    }
                    if core[2].class == Number {
                        Quantity::Exact(core[2].concept.parse().unwrap())
                    } else if conditional || ending.polar || scope.contains(&Operator::Negate) {
                        return Ok(());
                    } else {
                        Quantity::Requested
                    }
                };
                let mention = if actor.class == Pronoun {
                    Mention::ThirdPerson(&noun.concept)
                } else {
                    Mention::Named(&actor.concept, &noun.concept)
                };
                t.memory_step()?;
                let target = resolve_target(s, mention, &classifier);
                t.add_possession(target, quantity, classifier, scope, ending, path)
            }
            _ => Ok(()),
        }
    }
}

// ใช้เส้นทางที่ครอบคลุมข้อความครบแล้วเท่านั้น ห้ามข้ามผู้กระทำ คำปฏิเสธ หรือเงื่อนไข
pub(super) fn conversation<'a>(
    kinds: &[Class],
    token: impl Fn(usize) -> &'a Evidence,
    ending: Ending,
) -> Option<(Frame, Act, &'static str)> {
    use Class::{Ability, Action, Address, Copula, Link, List, Modal, Name, Social, What, Who};
    match kinds {
        [Social] if !ending.explicit_question() => {
            let act = match token(0).concept.as_str() {
                "greet" => Act::Greet,
                "thanks" => Act::Thank,
                "ack" => Act::Acknowledge,
                _ => return None,
            };
            return Some((Frame::Contact, act, "contact.social"));
        }
        _ => {}
    }
    if ending.polar {
        return None;
    }
    let body = kinds.strip_prefix(&[Address]).unwrap_or(kinds);
    let attribute = match body {
        [Name, What] | [Name, Link, What] => Attribute::Name,
        [Copula, Who] if kinds.first() == Some(&Address) => Attribute::Name,
        [Action, What, Modal]
        | [Action, What, Modal, List]
        | [Verb, Ability, What]
        | [Verb, Ability, What, List] => Attribute::Capabilities,
        _ => return None,
    };
    Some((
        Frame::Assistant(attribute),
        Act::AskInfo,
        "assistant.attribute",
    ))
}

impl Act {
    fn rule(self) -> &'static str {
        match self {
            Act::Specify => "context.specify",
            Act::Withdraw => "intent.withdraw",
            Act::Hypothesis => "scope.conditional",
            Act::AskCount => "ask.quantity",
            Act::AskWhether => "ask.polar",
            Act::Assert => "report.direct",
            Act::Correct => "report.correct",
            Act::Greet => "social.greet",
            Act::Thank => "social.thank",
            Act::Acknowledge => "social.acknowledge",
            Act::AskInfo => "ask.info",
        }
    }
}

impl Work {
    pub(super) fn compare(&mut self, limits: Work) -> Result<(), &'static str> {
        if self.grouping >= limits.grouping {
            return Err("limit.group");
        }
        self.grouping += 1;
        Ok(())
    }
}
impl Turn {
    pub(super) fn charge_candidate(&mut self, count: usize) -> Result<(), &'static str> {
        if self.work.expansion + count > self.limits.expansion {
            return Err("limit.expansion");
        }
        self.work.expansion += count;
        Ok(())
    }
    fn statement(
        &mut self,
        frame: Frame,
        scope: Vec<Operator>,
        ending: Ending,
        path: &[usize],
        rule: &'static str,
    ) -> Result<(), &'static str> {
        self.context_statement(frame, scope, ending, path, rule, None)
    }
    fn context_statement(
        &mut self,
        frame: Frame,
        scope: Vec<Operator>,
        ending: Ending,
        path: &[usize],
        rule: &'static str,
        context: Option<u64>,
    ) -> Result<(), &'static str> {
        let act = if matches!(frame, Frame::Identity { label: None, .. }) {
            Act::AskInfo
        } else if scope.contains(&Operator::Conditional) {
            Act::Hypothesis
        } else {
            Act::Assert
        };
        self.finish_candidate(Candidate {
            slot: None,
            anchors: vec![],
            frame,
            scope,
            act,
            ending,
            rules: vec![rule],
            reference: if context.is_some() {
                Reference::ThirdPerson
            } else {
                Reference::Explicit
            },
            focus_turn: context,
            fact_turn: None,
            edges: path.into(),
            alternatives: vec![],
            decision: Decision::RejectedIncomplete,
        })
    }
    // กรอบและขอบเขตชัดแล้วจึงแตกทางอ่านที่ยังเป็นได้ทั้งบอกและถาม
    pub(super) fn finish_candidate(&mut self, mut c: Candidate) -> Result<(), &'static str> {
        let count = if matches!(c.act, Act::Assert | Act::Correct)
            && !c.ending.explicit_question()
            && c.ending.confirmation == Confirmation::Possible
        {
            2
        } else {
            1
        };
        self.charge_candidate(count)?;
        c.anchors = c
            .edges
            .iter()
            .map(|&edge| Anchor {
                edge,
                role: anchors::role(
                    self.evidence[edge].class,
                    matches!(c.frame, Frame::State { .. }),
                ),
            })
            .collect();
        if c.reference == Reference::Answer && matches!(c.frame, Frame::State { .. }) {
            for a in &mut c.anchors {
                if matches!(self.evidence[a.edge].class, Class::Quoted | Class::Label) {
                    a.role = Role::Experiencer
                }
            }
        }
        if c.scope == [Operator::Well]
            && let Some(a) = c.anchors.iter_mut().find(|a| a.role == Role::Condition)
        {
            a.role = Role::Operator
        }
        if let Frame::Event {
            argument: Some(Argument::Activity(_)),
            ..
        } = c.frame
        {
            for a in &mut c.anchors {
                let word = &self.evidence[a.edge];
                if word.class == Class::Activity {
                    a.role = Role::Argument
                }
                if word.class == Class::Motion
                    && word.concept == "come"
                    && c.scope == [Operator::Temporal(Time::Past)]
                    && c.edges.iter().rev().find(|&&i| {
                        !matches!(self.evidence[i].class, Class::Particle | Class::Question)
                    }) == Some(&a.edge)
                {
                    a.role = Role::Time
                }
            }
        }
        if c.reference == Reference::Answer && matches!(c.frame, Frame::Interest { .. }) {
            for a in &mut c.anchors {
                if matches!(
                    self.evidence[a.edge].class,
                    Class::Label | Class::Quoted | Class::Owner
                ) {
                    a.role = Role::Referent
                }
            }
        }
        // ใช้บทบาทที่ประกอบครบแล้ว จึงแยก Owner ในช่องชื่อออกจากเจ้าของข้อมูล
        if c.reference != Reference::Answer
            && matches!(
                c.frame,
                Frame::Identity { label: Some(_), .. } | Frame::Interest { .. }
            )
            && let Some(anchor) = c.anchors.iter_mut().rev().find(|a| {
                a.role != Role::Ending
                    && a.role != Role::Degree
                    && a.role != Role::Time
                    && self.evidence[a.edge].class != Class::Changed
            })
        {
            let boundary = match self.evidence[anchor.edge].class {
                Class::Quoted => Some(SlotBoundary::Delimited),
                Class::Label => Some(SlotBoundary::Unverified),
                Owner => Some(SlotBoundary::Lexical),
                _ => None,
            };
            if let Some(boundary) = boundary {
                anchor.role = Role::Argument;
                c.slot = Some(SlotEvidence {
                    edge: anchor.edge,
                    boundary,
                });
            }
        }
        if matches!(c.act, Act::Assert | Act::Correct) {
            if c.ending.explicit_question() {
                c.act = Act::AskWhether;
            } else if c.ending.confirmation == Confirmation::Possible {
                let mut question = c.clone();
                question.act = Act::AskWhether;
                question.rules.push(question.act.rule());
                self.candidates.push(question);
            }
        }
        if c.act == Act::Correct {
            c.rules.push("focus.replace");
        }
        c.rules.push(c.act.rule());
        self.candidates.push(c);
        Ok(())
    }

    // รวมเฉพาะเมื่อกรอบ เจตนา ขอบเขต และที่มาของตัวอ้างตรงกัน เก็บเส้นทางคำเดิมทุกชุด
    fn group_equivalent(&mut self) -> Result<(), &'static str> {
        let mut groups: Vec<Candidate> = vec![];
        'outer: for c in &self.candidates {
            for x in &mut groups {
                self.work.compare(self.limits)?;
                if x.slot == c.slot
                    && x.frame == c.frame
                    && x.act == c.act
                    && x.ending == c.ending
                    && x.scope == c.scope
                    && x.reference == c.reference
                    && x.focus_turn == c.focus_turn
                    && x.fact_turn == c.fact_turn
                    && x.rules == c.rules
                {
                    x.alternatives.push(c.edges.clone());
                    continue 'outer;
                }
            }
            groups.push(c.clone());
        }
        if groups.len() < self.candidates.len() {
            self.rules.push("resolve.equivalent");
        }
        self.candidates = groups;
        Ok(())
    }

    fn add_possession(
        &mut self,
        target: Result<Target, ReferenceIssue>,
        quantity: Quantity,
        classifier: Classifier,
        scope: Vec<Operator>,
        ending: Ending,
        path: &[usize],
    ) -> Result<(), &'static str> {
        let target = match target {
            Ok(target) => target,
            Err(issue) => {
                self.issues.push(issue);
                return Ok(());
            }
        };
        let mut rules = vec![match target.reference {
            Reference::Continuation => "context.continuation",
            Reference::Answer => "context.answer",
            Reference::DirectSpeech => "context.direct",
            Reference::Explicit => "context.explicit",
            Reference::ThirdPerson => "context.third_person",
            Reference::Focus => "context.focus",
        }];
        let act = if scope.contains(&Operator::Conditional) {
            Act::Hypothesis
        } else if quantity == Quantity::Requested {
            Act::AskCount
        } else if target.reference == Reference::Focus {
            Act::Correct
        } else {
            Act::Assert
        };
        if act != Act::Correct {
            rules.push(if scope.contains(&Operator::NegatePossession) {
                "possess.absence"
            } else {
                "possess.quantity"
            });
        }
        self.finish_candidate(Candidate {
            slot: None,
            anchors: vec![],
            ending,
            frame: Frame::Possession(Possession {
                roles: target.roles,
                quantity,
                classifier,
            }),
            reference: target.reference,
            focus_turn: target.focus_turn,
            fact_turn: target.fact_turn,
            scope,
            act,
            edges: path.into(),
            alternatives: vec![],
            rules,
            // ยอมรับได้ต่อเมื่อค้นหาครบและเหลือคำอธิบายเดียว
            decision: Decision::RejectedIncomplete,
        })
    }
}

fn inquiry<'a>(
    kinds: &[Class],
    token: impl Fn(usize) -> &'a Evidence,
    ending: Ending,
) -> Option<(Frame, Act, &'static str)> {
    use Class::{
        Classifier, Compare, Copula, Greater, How, List, Pair, Property, Total, What, Which,
    };
    let id = |i| Concept(token(i).concept.clone());
    let owner = || Entity::named(&token(0).concept);
    let q = match kinds {
        [
            Class::Why,
            Class::ReasonLink,
            Class::Answer,
            Class::Demonstrative,
        ]
        | [Class::Why, Class::Answer, Class::Demonstrative]
        | [Class::Know, Class::Modal, How]
        | [Class::Use, Class::Data, What, Class::Answer]
        | [Class::Why, Class::ReasonLink, Copula, Number]
        | [Class::Why, Copula, Number]
            if !ending.polar =>
        {
            let total = if kinds.last() == Some(&Number) {
                Some(token(kinds.len() - 1).concept.parse().ok()?)
            } else {
                None
            };
            return Some((Frame::Explanation(total), Act::AskInfo, "reason.explain"));
        }
        [Noun, Copula, Noun] if ending.explicit_question() => {
            return Some((
                Frame::Reason(Inquiry::IsA(id(0), id(2))),
                Act::AskWhether,
                "knowledge.is_a",
            ));
        }
        _ if ending.polar => return None,
        [Noun, Copula, What] => Inquiry::Define(id(0)),
        [Noun, Verb, Property, What] | [Noun, Verb, Property, What, List] => {
            Inquiry::Properties(id(0))
        }
        [Noun, Pair, Noun, Compare, How] => Inquiry::Compare {
            left: id(0),
            right: id(2),
            common: token(3).concept == "common",
        },
        [Owner, Verb, Noun, What, List] | [Owner, Verb, Noun, Total, Query, Classifier] => {
            Inquiry::Inventory {
                owner: owner(),
                category: id(2),
                unit: (kinds[3] == Total).then(|| super::Classifier(token(5).concept.clone())),
            }
        }
        [Owner, Verb, Noun, Pair, Noun, Which | What, Greater] => Inquiry::More {
            owner: owner(),
            left: id(2),
            right: id(4),
        },
        _ => return None,
    };
    Some((Frame::Reason(q), Act::AskInfo, "knowledge.inquiry"))
}

// เก็บขอบเขตแยกฝั่ง ไม่ส่งส่วนใดส่วนหนึ่งไปเขียนเดี่ยว
impl Turn {
    fn clause_pair(&mut self, path: &[usize]) -> Result<(), &'static str> {
        use Class::*;
        let mut split = path
            .iter()
            .enumerate()
            .filter(|(_, i)| matches!(self.evidence[**i].class, Boundary | Pair));
        let Some((mid, &edge)) = split.next() else {
            return Ok(());
        };
        if mid == 0
            || mid + 1 == path.len()
            || split.next().is_some()
            || !matches!(
                self.evidence[edge].concept.as_str(),
                "join" | "contrast" | "pair"
            )
        {
            return Ok(());
        }
        if self.clauses.len() >= 16 {
            return Err("limit.clauses");
        }
        self.charge_candidate(2)?;
        if let Some(left) = self.clause_evidence(&path[..mid], None)
            && let Some(right) = self.clause_evidence(&path[mid + 1..], Some(&left))
        {
            self.clauses.push([left, right]);
        }
        Ok(())
    }
    pub(super) fn clause_evidence(
        &self,
        ids: &[usize],
        prior: Option<&ClauseEvidence>,
    ) -> Option<ClauseEvidence> {
        use Class::*;
        let words: Vec<_> = ids.iter().map(|&i| &self.evidence[i]).collect();
        let classes: Vec<_> = words.iter().map(|w| w.class).collect();
        let mut actor = None;
        let mut scope = vec![];
        let body = match classes.as_slice() {
            [Noun, Number, Classifier] if prior?.domain == Domain::Possession => words.as_slice(),
            [Uncertainty, Query, Classifier] if prior?.domain == Domain::Possession => {
                let noun = prior?
                    .edges
                    .iter()
                    .map(|&i| &self.evidence[i])
                    .find(|w| w.class == Noun)?;
                if noun.compatibility.as_ref() != Some(&words[2].concept) {
                    return None;
                }
                words.as_slice()
            }
            [Class::Time, Class::Operator, Activity]
                if prior.is_some()
                    && words[0].concept == "future"
                    && words[1].concept == "obligation" =>
            {
                scope = vec![
                    super::Operator::Temporal(super::Time::Future),
                    super::Operator::Obligation,
                ];
                &words[2..]
            }
            _ => {
                let c = Clause::read(&words)?;
                if c.actor.class != Owner || c.scope.contains(&super::Operator::Conditional) {
                    return None;
                }
                actor = Some(Entity::named(&c.actor.concept));
                scope = c.scope;
                c.core
            }
        };
        let domain = match body.iter().map(|w| w.class).collect::<Vec<_>>().as_slice() {
            [Verb, Noun] | [Uncertainty, Query, Classifier] => Domain::Possession,
            [Verb, Noun, Number, Classifier] | [Noun, Number, Classifier]
                if body[body.len() - 3].compatibility.as_ref() == Some(&body.last()?.concept) =>
            {
                Domain::Possession
            }
            [Activity] | [Motion, Activity | Place] => Domain::Event,
            [Transitive, Object] if body[0].compatibility == body[1].compatibility => Domain::Event,
            [State] => Domain::State,
            [Object | Noun | Quoted] if scope.last() == Some(&super::Operator::Prefer) => {
                Domain::Interest
            }
            [Reply, Activity | Object | Noun] if body[0].concept == "cancel" => Domain::Event,
            _ => return None,
        };
        Some(ClauseEvidence {
            act: Some(Act::Assert),
            relation: None,
            span: words[0].span.start..words.last()?.span.end,
            actor,
            scope,
            domain,
            edges: ids.to_vec(),
            unknown_count: classes.first() == Some(&Uncertainty),
        })
    }
}

use super::*;
use Class::{Condition, Correction, Negation, Noun, Number, Owner, Pronoun, Query, Question, Verb};

enum ContextUse {
    ImplicitQuestion,
    ThirdPersonQuestion,
    PreferenceReport,
}

// บันทึกการแตกทางแม้ทางแรกเดินไม่ถึงท้าย เพราะการเดินแบบย่อยอาจข้ามช่วงไม่รู้จักได้
#[derive(PartialEq)]
enum CountGate {
    Single,
    Branched,
    NeedsPartial,
}

// ใช้เฉพาะหลักฐานที่เพิ่มจากการผูกบุคคลครั้งนี้ ไม่ยืม Issue จากทางอื่น
struct BindingStart {
    readings: usize,
    issues: usize,
}

impl BindingStart {
    fn new(t: &Turn) -> Self {
        Self {
            readings: t.identity_readings.len(),
            issues: t.issues.len(),
        }
    }

    fn contested(&self, t: &Turn, edge: usize) -> bool {
        t.issues[self.issues..].contains(&ReferenceIssue::CompetingActors)
            && t.identity_readings[self.readings..]
                .iter()
                .any(|r| r.edge == edge)
    }
}

struct Search<'a> {
    // ทางจำนวนที่ยังขาดหน่วยต้องร่วมตรวจทางย่อยก่อนตัดสิน แม้พบทางเต็มอื่น
    count_gate: CountGate,
    // ดัชนี Reading ใน Turn และทางเต็มที่ถูกระงับ ไม่มีสิทธิ์เป็น Candidate
    blocked_inquiries: Vec<(usize, PredicateReading)>,
    // เก็บขอบบุคคลและคู่ประเภท–หน่วยไว้ตรวจเมื่อมี Contact เท่านั้น
    blocked_units: Vec<(usize, Concept, Classifier)>,
    knowledge: Option<&'a knowledge::Knowledge>,
    turn: &'a mut Turn,
    snapshot: &'a Session,
}

// ส่งค่าจริงผ่านตามเดิม ประเมินเงื่อนไขครั้งเดียวและคง short circuit
macro_rules! gate {
    ($name:literal, $condition:expr) => {{
        #[cfg(test)]
        {
            let pass = $condition;
            o1::record(|| o1::Event::Gate($name, pass));
            pass
        }
        #[cfg(not(test))]
        {
            $condition
        }
    }};
}

pub(super) fn resolve(turn: &mut Turn, snapshot: &Session, k: &knowledge::Knowledge) {
    let mut search = Search {
        count_gate: CountGate::Single,
        blocked_inquiries: Vec::new(),
        blocked_units: Vec::new(),
        turn,
        snapshot,
        knowledge: Some(k),
    };
    search.turn.referent_intents.clear();
    search.turn.identity_readings.clear();
    let complete = search.walk(false).and_then(|_| {
        search.turn.check_types(k)?;
        search.guard_blocked_inquiries()?;
        // ไม่มี Contact ก็ไม่ต้องค้นชนิดเพิ่มให้ทางที่หมดสิทธิ์แล้ว
        if !search.blocked_units.is_empty()
            && search
                .turn
                .candidates
                .iter()
                .any(Candidate::addressed_contact)
        {
            let t = &mut search.turn;
            for (edge, category, unit) in search.blocked_units.drain(..) {
                if t.reason_work
                    .inventory_unit(t.reason_limits, k, &category, &unit)?
                    != Some(false)
                {
                    t.clarification_sources.full_referent = Some(edge);
                }
            }
        }
        // ทางเรียกผู้ช่วยที่เพิ่งประกอบได้ต้องไม่ปิดการค้น Partial เดิม
        // เมื่อยังไม่มีทางเต็มอื่น ตรวจคู่แข่งก่อนรวมทางและเลือกตามกฎเดิม
        let addressed_only = !search.turn.candidates.is_empty()
            && search
                .turn
                .candidates
                .iter()
                .all(Candidate::addressed_contact);
        if search.count_gate == CountGate::NeedsPartial
            || addressed_only
            || gate!("candidates", search.turn.candidates.is_empty())
                && gate!("issues", search.turn.issues.is_empty())
                && gate!("partials", search.turn.partials.is_empty())
                && gate!(
                    "classifier.incompatible",
                    !search.turn.rules.contains(&"classifier.incompatible")
                )
                && gate!(
                    "context.unknown_person",
                    !search.turn.rules.contains(&"context.unknown_person")
                )
        {
            search.walk(true)?;
        }
        // ตรวจแต่ละขอบเจ้าของครั้งเดียวหลังเก็บทุกทาง ห้ามผลค้นชื่อปิดการเดินทางถัดไป
        let owners: BTreeSet<_> = search
            .turn
            .partials
            .iter()
            .filter_map(|p| search.turn.incomplete_count_owner(p))
            .collect();
        for edge in owners {
            search.turn.owner_available(snapshot, edge, true)?;
        }
        search.turn.group_equivalent()?;
        search.turn.guard_social_intent()?;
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
        let fragments = t.competing_fragments()?;
        if !fragments && t.issues.is_empty() && t.partials.is_empty() && t.clauses.is_empty() {
            t.guard_actor_boundary(snapshot)?;
        }
        Ok(fragments)
    });
    #[cfg(test)]
    o1::record(|| o1::Event::End(complete.map(|_| ())));
    let t = search.turn;
    if let Err(limit) = complete {
        t.status = Status::Incomplete;
        t.rules.push(limit);
    } else if complete == Ok(true)
        || t.rules.contains(&"context.label_force")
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
    fn addressed_contact(&self) -> bool {
        self.frame == Frame::Contact
            && self
                .anchors
                .first()
                .is_some_and(|a| a.role == Role::Address)
    }

    fn select(&mut self, snapshot: &Session) {
        // ให้รหัสบุคคลใหม่หลังเลือกเจตนาและยืนยันช่วงชื่อแล้วเท่านั้น
        if self.act == Act::Assert
            && let Frame::Identity {
                actor: Entity::Related(_, id),
                label: Some(_),
                ..
            } = &mut self.frame
            && *id == 0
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
}

// ทวนทางข้ามกรอบและคำถามชื่อจาก session ด้วย Engine และคลังเดิม
struct GroupReplay {
    engine: Engine,
    edges: Vec<Evidence>,
    support: Vec<Decomposition>,
}
impl std::fmt::Debug for GroupReplay {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GroupReplay")
            .field("paths", &self.support.len())
            .finish()
    }
}
impl GroupReplay {
    fn intact(&self, t: &Turn) -> bool {
        self.edges == t.evidence && self.support == t.decompositions
    }
}

// เก็บผลจากการค้นที่เสร็จจริงก่อนส่งต่อให้ผู้วางแผน แม้เตรียมข้อเสนอใหม่ก็เปลี่ยนรอบไม่ได้
#[derive(Debug)]
pub(super) struct Selection {
    group: Option<Box<GroupReplay>>,
    // ตรึงผลค้นบุคคลก่อนส่งต่อให้ prepare ทั้งทางตรงและคำตอบ Pending
    identities: Vec<IdentityReading>,
    turn_event: bool,
    lex: Arc<Lexicon>,
    identity: Arc<()>,
    revision: u64,
    context: u64,
    raw: String,
    indices: Vec<usize>,
    alternatives: Vec<Vec<usize>>,
}
impl Selection {
    // ตรวจทางที่เลือกก่อนสื่อสาร แม้ Change::Clear จะไม่มี Candidate สำหรับเขียน
    pub(super) fn valid_turn_event(t: &Turn, s: &Session, change: &Change) -> bool {
        if let Some(group) = t.selection.as_ref().and_then(|x| x.group.as_ref()) {
            let Some(c) = t.chosen.as_ref() else {
                return false;
            };
            if !group.intact(t) {
                return false;
            }
            return if c.semantic_key().is_some() && c.act != Act::Hypothesis {
                matches!(change, Change::Semantic(_))
            } else {
                matches!(change, Change::Clear)
                    && SelectedPath::capture(t)
                        .is_some_and(|path| path.matches_candidate(s, c, false))
            };
        }
        let selected = t.selection.as_ref().is_some_and(|x| x.turn_event);
        let Some(c) = t.chosen.as_ref().filter(|c| c.frame.turn_only()) else {
            return !selected;
        };
        selected
            && matches!(change, Change::Clear)
            && c.fact_turn.is_none()
            && SelectedPath::capture(t).is_some_and(|path| path.matches_candidate(s, c, false))
    }

    pub(super) fn capture(t: &Turn, s: &Session, engine: &Engine) -> Option<Arc<Self>> {
        let c = t.chosen.as_ref()?;
        (t.status == Status::Understood).then(|| {
            Arc::new(Self {
                // ทางเดี่ยวไม่ผ่าน check_types และไม่เห็นคู่แข่งของชื่อใน Local Guard
                group: (!t.decompositions.is_empty()
                    || (matches!(
                        c.frame,
                        Frame::StateInquiry { .. } | Frame::Reason(Inquiry::Inventory { .. })
                    ) && c.anchors.iter().any(|a| {
                        matches!(a.role, Role::Actor | Role::Experiencer)
                            && matches!(t.evidence[a.edge].class, Class::Label | Class::Quoted)
                    })))
                .then(|| {
                    Box::new(GroupReplay {
                        engine: engine.clone(),
                        edges: t.evidence.clone(),
                        support: t.decompositions.clone(),
                    })
                }),
                turn_event: c.frame.turn_only(),
                identities: t.identity_readings.clone(),
                lex: t.lex.clone(),
                identity: s.identity.clone(),
                revision: s.revision,
                context: s.discourse.turn,
                raw: t.input.clone(),
                indices: c.edges.clone(),
                alternatives: c.alternatives.clone(),
            })
        })
    }
}
pub(super) struct SelectedPath {
    referential: Option<ReferentialEvidence>,
    selection: Arc<Selection>,
    words: Vec<Evidence>,
    scan_budget: usize,
    edge_budget: usize,
    limits: Work,
    memory_budget: usize,
    capacity: usize,
}
impl SelectedPath {
    pub(super) fn belongs_to(&self, t: &Turn) -> bool {
        t.selection
            .as_ref()
            .is_some_and(|selection| Arc::ptr_eq(selection, &self.selection))
            && self.selection.raw == t.input
    }

    pub(super) fn capture(t: &Turn) -> Option<Self> {
        let [selected] = t.candidates.as_slice() else {
            return None;
        };
        let selection = t.selection.clone()?;
        if !Arc::ptr_eq(&selection.lex, &t.lex)
            || selection
                .group
                .as_ref()
                .map_or(!t.decompositions.is_empty(), |g| !g.intact(t))
            || selection.identities != t.identity_readings
            || selection.raw != t.input
            || selection.indices != selected.edges
            || selection.alternatives != selected.alternatives
            || t.status != Status::Understood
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
                }),
            selection,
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
                .selection
                .raw
                .get(offset..word.span.start)
                .is_some_and(|gap| gap.trim().is_empty())
                || self.selection.raw.get(word.span.clone()) != Some(word.surface.as_str())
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
        self.selection.raw[offset..].trim().is_empty()
    }

    pub(super) fn matches(self, snapshot: &Session, change: &Change) -> bool {
        let Some(c) = change.candidate() else {
            return false;
        };
        if self.selection.group.is_some() && !matches!(change, Change::Semantic(_)) {
            return false;
        }
        self.matches_candidate(snapshot, c, matches!(change, Change::Report { .. }))
    }

    fn matches_candidate(self, snapshot: &Session, c: &Candidate, count_report: bool) -> bool {
        if !Arc::ptr_eq(&self.selection.identity, &snapshot.identity)
            || self.selection.revision != snapshot.revision
            || self.selection.context != snapshot.discourse.turn
            || self.selection.alternatives != c.alternatives
            || self.selection.indices != c.edges
            || self.words.len() != self.selection.indices.len()
            || !self.covers_input()
            || !self.words.windows(2).all(|w| {
                anchors::grammatical_gap(&self.selection.raw, w[0].span.end..w[1].span.start)
            })
        {
            return false;
        }
        // ถ้ามีทั้งคำถามบุคคลและหลักฐานข้ามกรอบ ให้ตรวจด้วยการค้นซ้ำครั้งเดียว
        let group = self.selection.group.as_deref();
        let person = self.referential.as_ref();
        if group.is_some()
            || person.is_some()
            || snapshot.pending().is_some_and(Pending::asks_person)
        {
            if let Some(evidence) = person {
                let source = &evidence.input;
                if source.raw != self.selection.raw
                    || !Arc::ptr_eq(&source.engine.lex, &self.selection.lex)
                    || snapshot.pending() != Some(&source.pending)
                    || !source.pending.live(snapshot)
                {
                    return false;
                }
            } else if snapshot.pending().is_some_and(Pending::asks_person) {
                return false;
            }
            let Some(engine) = group
                .map(|g| &g.engine)
                .or_else(|| person.map(|p| &p.input.engine))
            else {
                return false;
            };
            if !Arc::ptr_eq(&engine.lex, &self.selection.lex) {
                return false;
            }
            let replay = engine.analyze(snapshot, &self.selection.raw);
            return replay.status == Status::Understood
                && group.is_none_or(|g| g.intact(&replay))
                && person.is_none_or(|p| {
                    replay.evidence == p.edges && replay.referent_intents == p.intents
                })
                && replay.identity_readings == self.selection.identities
                && replay.chosen.as_ref() == Some(c)
                && c.edges
                    .iter()
                    .map(|&i| replay.evidence.get(i))
                    .eq(self.words.iter().map(Some));
        }
        // ใช้กฎเดิมกับทางอ่านเดียว ไม่เดิน lattice หรือเลือกความหมายใหม่
        let mut turn = Turn::new(
            snapshot,
            self.selection.raw.clone(),
            self.selection.lex.clone(),
            self.limits,
            self.memory_budget,
            self.capacity,
        );
        // ทุกทางที่พก Candidate ต้องมีขอบจาก RAW และคลังเดียวกันก่อนประกอบซ้ำ
        turn.scan_budget = self.scan_budget;
        turn.edge_budget = self.edge_budget;
        if self
            .selection
            .lex
            .scan(&self.selection.raw, &mut turn)
            .and_then(|_| turn.referent_edge(snapshot))
            .is_err()
            || !self
                .selection
                .indices
                .iter()
                .zip(&self.words)
                .all(|(&i, word)| turn.evidence.get(i) == Some(word))
        {
            return false;
        }
        turn.evidence = self.words;
        let path: Vec<_> = (0..turn.evidence.len()).collect();
        let mut search = Search {
            count_gate: CountGate::Single,
            blocked_inquiries: Vec::new(),
            blocked_units: Vec::new(),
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
            anchor.edge = self.selection.indices[anchor.edge];
        }
        if let Some(slot) = &mut expected.slot {
            slot.edge = self.selection.indices[slot.edge];
        }
        if let Some(f) = expected.frame.possession()
            && f.quantity == Quantity::Unspecified
            && snapshot.count(&f.roles).is_none()
            && snapshot.discourse.unquantified.len() >= self.capacity
            && !snapshot.discourse.unquantified.contains_key(&f.roles)
        {
            return false;
        }
        if count_report
            && let Some(f) = expected.frame.possession()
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
        (expected.frame.possession().is_none() || expected.fact_turn == c.fact_turn)
            && expected.frame == c.frame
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
    Named(Entity, &'a str),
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
        Mention::Named(owner, item) => (
            Roles {
                owner,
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
            evidence.polite = matches!(
                id,
                "friendly" | "polite" | "ask" | "soft_polite" | "soft_ask"
            );
            evidence.softened = split || matches!(id, "soft" | "soft_polite" | "soft_ask");
            if matches!(id, "ask" | "soft_ask") {
                evidence.confirmation = if evidence.softened {
                    Confirmation::Possible
                } else {
                    Confirmation::Question
                };
            }
        }
        if kinds[..end].last() == Some(&Class::TransferCheck)
            && kinds[..end]
                .iter()
                .any(|k| matches!(k, Class::Transfer | Class::Natural | Class::Care))
        {
            end -= 1;
            evidence.polar = true;
        } else if kinds[..end].last() == Some(&Question) {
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

// แต่ละส่วนข้ามได้หรือใช้ได้ครั้งเดียวตามลำดับเดียวกันทั้งใน lattice และทางอ่านเต็ม
pub(super) const CLAUSE_HEADER: [Class; 2] = [Condition, Class::Time];

impl Turn {
    pub(super) fn actor_starts(&mut self, first: usize) -> Result<BTreeSet<usize>, &'static str> {
        let mut starts = BTreeSet::from([first]);
        for slot in CLAUSE_HEADER {
            // ใช้ตำแหน่งก่อนขั้นนี้เท่านั้น คงทุกขอบเดิมไว้ให้ Clause ตรวจ Scope ภายหลัง
            let mut next = Vec::new();
            for i in 0..self.evidence.len() {
                let w = &self.evidence[i];
                if w.class == slot && starts.contains(&w.span.start) {
                    let end = w.span.end;
                    self.scan_step()?;
                    next.push(self.input.len() - self.input[end..].trim_start().len());
                }
            }
            starts.extend(next);
        }
        Ok(starts)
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
    fn header(
        mut words: &'a [&'a Evidence],
    ) -> Option<(Vec<Operator>, Option<&'a Evidence>, &'a [&'a Evidence])> {
        use Operator::*;
        let mut scope = Vec::new();
        let mut time = None;
        for slot in CLAUSE_HEADER {
            if words.first()?.class == slot {
                match slot {
                    Condition => scope.push(Conditional),
                    Class::Time => time = Some(words[0]),
                    _ => unreachable!("ชนิดส่วนหัวอนุประโยค"),
                }
                words = &words[1..];
            }
        }
        Some((scope, time, words))
    }
    fn read_with_actor(words: &'a [&'a Evidence], bound: Option<&'a Evidence>) -> Option<Self> {
        let (scope, time, mut words) = Self::header(words)?;
        let actor = if let Some(actor) = bound {
            actor
        } else {
            let actor = *words.first()?;
            if !matches!(actor.class, Owner | Pronoun | Class::Label | Class::Quoted) {
                return None;
            }
            words = &words[1..];
            actor
        };
        Self::predicate(actor, scope, time, words)
    }
    // ใช้ตำแหน่งเวลาเดียวกันกับรายงาน โดยไม่เติมค่าสภาวะให้คำถาม
    fn timed_body(
        scope: &mut Vec<Operator>,
        mut time: Option<&'a Evidence>,
        mut words: &'a [&'a Evidence],
    ) -> Option<&'a [&'a Evidence]> {
        if time.is_none() && words.first()?.class == Class::Time {
            time = Some(words[0]);
            words = &words[1..];
        }
        if time.is_none() && words.last()?.class == Class::Time {
            time = words.last().copied();
            words = &words[..words.len() - 1];
        }
        if let Some(t) = time {
            scope.push(Operator::Temporal(match t.concept.as_str() {
                "past" => Time::Past,
                "present" => Time::Present,
                "today" => Time::Today,
                "future" => Time::Future,
                _ => return None,
            }));
        }
        Some(words)
    }

    fn state_inquiry(words: &'a [&'a Evidence], ending: Ending) -> Option<(usize, Vec<Operator>)> {
        if ending.polar {
            return None;
        }
        let (mut scope, time, body) = Self::header(words)?;
        let (actor, rest) = body.split_first()?;
        if !matches!(actor.class, Owner | Class::Label | Class::Quoted) || !scope.is_empty() {
            return None;
        }
        let [feel, requested] = Self::timed_body(&mut scope, time, rest)? else {
            return None;
        };
        if feel.class != Class::Feel
            || !matches!(requested.class, Class::What | Class::How)
            || scope.contains(&Operator::Temporal(Time::Future))
        {
            return None;
        }
        Some((words.len() - body.len(), scope))
    }

    fn predicate(
        actor: &'a Evidence,
        scope: Vec<Operator>,
        time: Option<&'a Evidence>,
        words: &'a [&'a Evidence],
    ) -> Option<Self> {
        let (scope, core) =
            Self::unbound_predicate(actor.class == Class::Phenomenon, scope, time, words)?;
        Some(Self { actor, scope, core })
    }

    // ประกอบขอบเขตภาคแสดงโดยยังไม่ต้องมีตัวตนของผู้กระทำ
    fn unbound_predicate(
        phenomenon: bool,
        mut scope: Vec<Operator>,
        time: Option<&'a Evidence>,
        words: &'a [&'a Evidence],
    ) -> Option<(Vec<Operator>, &'a [&'a Evidence])> {
        use Operator::*;
        let mut words = Self::timed_body(&mut scope, time, words)?;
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
            // ไม่ค่อย จำกัดขอบเขตเฉพาะสภาวะและความชอบ ไม่ลดเป็นการปฏิเสธทั้งหมด
            if w.class == Negation && w.concept == "attenuated" {
                let next = words.get(1)?;
                if !matches!(scope.as_slice(), [] | [Temporal(_)])
                    || !(next.class == Class::State
                        || next.class == Class::Operator && next.concept == "prefer")
                {
                    return None;
                }
                scope.extend([Negate, Intensity(Degree::Attenuated)]);
                words = &words[1..];
                continue;
            }
            let op = match w.concept.as_str() {
                "not" => Negate,
                "deny"
                    if words.get(1).is_some_and(|next| {
                        matches!(next.class, Class::Name | Class::State | Class::Feel)
                            || next.concept == "prefer"
                            || matches!(next.class, Class::Transfer | Class::Natural | Class::Care)
                            || motion_activity(&words[1..]).is_some()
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
        if words.last()?.class == Class::Degree
            || phenomenon && words.last()?.class == Class::EventDegree
        {
            if scope.contains(&Intensity(Degree::Attenuated)) {
                return None;
            }
            let degree = Intensity(if words.last()?.concept == "high" {
                Degree::High
            } else {
                Degree::Low
            });
            // ระดับท้ายความชอบครอบ Prefer ทั้งในรายงาน คำถาม และอนุประโยค
            let at = scope
                .iter()
                .position(|op| *op == Prefer)
                .unwrap_or(scope.len());
            scope.insert(at, degree);
            words = &words[..words.len() - 1];
        }
        // เมื่อคำลดระดับขยายความชอบ ต้องมีกรรมที่ผูกได้หรือช่องถามกรรม
        if scope.contains(&Intensity(Degree::Attenuated))
            && scope.contains(&Prefer)
            && (scope.last() != Some(&Prefer)
                || !(preference_slot(words) || content(words).ok()?.is_some()))
        {
            return None;
        }
        Some((scope, words))
    }
}

// ทวนเฉพาะโครงสร้างต้นประโยคบนขอบเดิม ไม่ค้นซ้ำและไม่สร้างสิทธิ์
pub(super) fn complete_prefix(t: &Turn, path: &[usize]) -> bool {
    if !t.continuous_prefix(path) {
        return false;
    }
    let words: Vec<_> = path.iter().map(|&i| &t.evidence[i]).collect();
    let Some(clause) = Clause::read(&words) else {
        return false;
    };
    clause.actor.class == Owner
        && match scoped_content(clause.core, &clause.scope) {
            Ok(Some(ScopedContent::Simple(Content::Item(_)))) => matches!(
                clause.scope.last(),
                Some(Operator::Prefer | Operator::Desire)
            ),
            Ok(Some(ScopedContent::Simple(Content::Event(_, Some(Argument::Object(_)))))) => true,
            _ => false,
        }
}

// SC1-QA-01 ทดลองเฉพาะความสัมพันธ์ในทางนี้ ไม่สร้าง Candidate หรือให้สิทธิ์จากส่วนที่อ่านได้
pub(super) fn supports_argument(t: &Turn, path: &[usize]) -> bool {
    // ขอบที่ติดกันใน path ยังอาจมี RAW ที่ walk ข้ามไป
    if path.len() < 2 || !t.continuous_path(path) {
        return false;
    }
    // ผู้เรียกตรวจชนิดของคู่ตรงแล้ว เหลือพิสูจน์ขอบเขตเมื่อมีขอบคั่น
    if path.len() == 2 {
        return true;
    }
    let words: Vec<_> = path.iter().map(|&edge| &t.evidence[edge]).collect();
    let Some((scope, core)) = Clause::unbound_predicate(false, vec![], None, &words) else {
        return false;
    };
    match words[0].class {
        Class::Transitive => matches!(
            content(core),
            Ok(Some(Content::Event(_, Some(Argument::Object(_)))))
        ),
        Class::Operator => {
            matches!(scope.last(), Some(Operator::Prefer | Operator::Desire))
                && matches!(
                    scoped_content(core, &scope),
                    Ok(Some(ScopedContent::Simple(Content::Item(_))))
                )
        }
        _ => false,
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
// ผูกเจ้าของกับนามที่ระบุรุ่นก่อนอ่านส่วนถามค่า หรือส่วนถามว่าจำได้หรือไม่
fn identity_question(words: &[&Evidence], ending: Ending) -> Option<Frame> {
    use Class::*;
    let recall = words.first()?.class == Recall;
    let words = if recall {
        let [_, body @ .., modal] = words else {
            return None;
        };
        if !ending.polar || modal.class != Modal || modal.concept != "can" {
            return None;
        }
        body
    } else {
        let [body @ .., what] = words else {
            return None;
        };
        if ending.polar || what.class != What {
            return None;
        }
        body
    };
    let (head, mut rest) = words.split_first()?;
    let former = head.class == Former;
    if !(former || head.class == Name) || recall && former {
        return None;
    }
    if rest.first()?.class == Possessive {
        rest = &rest[1..];
    }
    let [owner, tail @ ..] = rest else {
        return None;
    };
    if owner.class != Owner {
        return None;
    }
    match tail {
        [] => {}
        [link] if !recall && (link.class == Copula || former && link.class == Name) => {}
        _ => return None,
    }
    Some(Frame::Identity {
        actor: Entity::named(&owner.concept),
        former,
        label: None,
    })
}

// ตรวจช่องคำถามกับขอบเขตเดียวกันทั้งทางที่ผูกบุคคลได้และทางที่คัดค้าน
fn identity_label(
    actor: &Evidence,
    core: &[&Evidence],
    classes: &[Class],
    scope: &[Operator],
    ending: Ending,
) -> Option<Option<String>> {
    if matches!(actor.class, Owner | Class::Quoted)
        && (scope.is_empty()
            || scope == [Operator::Conditional]
            || scope == [Operator::Negate] && classes.first() == Some(&Class::Name))
    {
        let label = match classes {
            [
                Class::Name | Class::Rename,
                Class::Label | Class::Quoted | Owner,
            ]
            | [
                Class::Name,
                Class::Link,
                Class::Label | Class::Quoted | Owner,
            ] => {
                let name = label_value(core.last().unwrap())?;
                Some(name)
            }
            [Class::Name | Class::Former, Class::What]
            | [Class::Name, Class::Link, Class::What]
                if scope.is_empty() && !ending.polar =>
            {
                None
            }
            _ => return None,
        };
        return Some(label);
    }
    None
}

fn preference_inquiry(core: &[&Evidence], scope: &[Operator], ending: Ending) -> bool {
    !ending.polar
        && preference_slot(core)
        && !scope.contains(&Operator::Temporal(Time::Future))
        && matches!(
            match scope {
                [Operator::Temporal(_), ops @ ..] => ops,
                ops => ops,
            },
            [Operator::Prefer]
                | [Operator::Negate, Operator::Prefer]
                | [
                    Operator::Negate,
                    Operator::Intensity(Degree::Attenuated),
                    Operator::Prefer
                ]
        )
}

fn preference_slot(core: &[&Evidence]) -> bool {
    use Class::*;
    let core = match core {
        [.., last] if last.class == List => &core[..core.len() - 1],
        _ => core,
    };
    matches!(core, [what] if what.class == What)
        || matches!(core, [action,what] if action.class == Action && what.class == What)
}

// ขอบครบทั้งสามตำแหน่งในอนุประโยคเดียว ไม่ตัดส่วนเติมเต็มเพื่อสร้าง Content ที่สั้นกว่า
fn motion_activity<'a>(
    core: &[&'a Evidence],
) -> Option<(&'a Evidence, &'a Evidence, &'a Evidence)> {
    let [motion, activity, destination] = core else {
        return None;
    };
    (motion.class == Class::Motion
        && activity.class == Class::Activity
        && destination.class == Class::Place)
        .then_some((*motion, *activity, *destination))
}

fn predicate_aspect<'a>(core: &'a [&'a Evidence], scope: &mut Vec<Operator>) -> &'a [&'a Evidence] {
    let core = if let [base @ .., aspect, changed] = core
        && motion_activity(base).is_some()
        && aspect.class == Class::Motion
        && aspect.concept == "come"
        && changed.class == Class::Changed
        && scope.is_empty()
    {
        scope.push(Operator::Temporal(Time::Past));
        base
    } else if let [motion, activity, aspect] = core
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
    if matches!(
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
    }
}
fn predicate_suffix<'a>(core: &'a [&'a Evidence], scope: &mut Vec<Operator>) -> &'a [&'a Evidence] {
    if let [base @ .., suffix] = core
        && base
            .first()
            .is_some_and(|w| matches!(w.class, Class::Activity | Class::Motion | Class::Transitive))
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
    }
}

// ใช้ผลประกอบก่อนผูก Entity ได้ทั้งประโยคหลักและการตรวจทางอ่านย่อย
enum ScopedContent<'a> {
    Simple(Content),
    Motion(&'a Evidence, &'a Evidence, &'a Evidence),
}
fn scoped_content<'a>(
    core: &[&'a Evidence],
    scope: &[Operator],
) -> Result<Option<ScopedContent<'a>>, &'static str> {
    if !content_scope(scope) {
        return Ok(None);
    }
    if let Some((motion, activity, place)) = motion_activity(core) {
        use Operator::*;
        let ops = scope.strip_prefix(&[Conditional]).unwrap_or(scope);
        let ops = match ops {
            [Temporal(_), rest @ ..] => rest,
            other => other,
        };
        if !matches!(
            ops,
            [] | [Negate | Desire | Intend | Prospective | Possible]
                | [Prospective | Desire | Possible, Negate]
                | [Negate, Desire | Intend]
                | [Intend | Possible, Prospective]
                | [Intend | Possible, Prospective, Negate]
        ) {
            return Ok(None);
        }

        return Ok(Some(ScopedContent::Motion(motion, activity, place)));
    }
    Ok(content(core)?.map(ScopedContent::Simple))
}

// ใช้ข้อจำกัดของกรรมชุดเดียวกันทั้งตอนรายงานและตอนค้นความชอบ
fn content(core: &[&Evidence]) -> Result<Option<Content>, &'static str> {
    use Class::*;
    let (first, argument) = match core {
        [word] => {
            return Ok(match Slot::Content.bind(word) {
                Binding::Item(item) => Some(Content::Item(item.into())),
                Binding::Activity(activity) => Some(Content::Event(activity.into(), None)),
                _ => None,
            });
        }
        [word, arg] if word.class == Motion && arg.class == Activity => {
            (word, Some(Argument::Activity(arg.concept.clone())))
        }
        [word, arg] if word.class == Motion && arg.class == Place => {
            (word, Some(Argument::Destination(arg.concept.clone())))
        }
        [word, arg] => match Slot::ObjectOf(word).bind(arg) {
            Binding::Object(item) => (word, Some(Argument::Object(item.into()))),
            Binding::Incompatible => return Err("argument.incompatible"),
            _ => return Ok(None),
        },
        _ => return Ok(None),
    };
    Ok(Some(Content::Event(first.concept.clone(), argument)))
}

// ช่องผู้กระทำเปิดได้เฉพาะคำถาม ใช้ Clause เดิมอ่านเวลา ระดับ และลำดับปฏิเสธ
fn people_question(words: &[&Evidence], ending: Ending) -> Option<(Predicate, Vec<Operator>)> {
    use Operator::*;
    if ending.polar {
        return None;
    }
    let mut body = words.to_vec();
    if body.last()?.class == Class::List {
        body.pop();
    }
    let at = usize::from(body.first()?.class == Class::Time);
    if body.get(at)?.class != Class::Who {
        return None;
    }
    let who = body.remove(at);
    let Clause { scope, core, .. } = Clause::read_with_actor(&body, Some(who))?;
    let ops = match scope.as_slice() {
        [Temporal(Time::Future), ..] => return None,
        [Temporal(_), ops @ ..] => ops,
        ops => ops,
    };
    let predicate = scoped_predicate(ops, core)?;
    Some((predicate, scope))
}

fn scoped_predicate(ops: &[Operator], core: &[&Evidence]) -> Option<Predicate> {
    use Operator::*;
    let predicate = match (ops, core) {
        ([] | [Negate] | [Intensity(_)] | [Negate, Intensity(_)], [word])
            if word.class == Class::State =>
        {
            Predicate::State(word.concept.clone())
        }
        (
            [Prefer] | [Negate, Prefer] | [Intensity(_), Prefer] | [Negate, Intensity(_), Prefer],
            _,
        ) => Predicate::Preference(Some(content(core).ok()??)),
        _ => return None,
    };
    Some(predicate)
}

impl Search<'_> {
    // เดินลึกด้วยกองเส้นทางบน heap จำนวนไบต์และงบค้นจำกัดงานโดยไม่ตัดที่เก้าคำ
    fn walk(&mut self, partial: bool) -> Result<(), &'static str> {
        #[cfg(test)]
        o1::record(|| o1::Event::Walk(partial));
        let mut stack = vec![(0, Vec::new())];
        let mut predicate_paths = Vec::new();
        let mut state_rivals = Vec::new();
        let check_state = !partial && self.turn.evidence.iter().any(|e| e.class == Class::Feel);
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
            #[cfg(test)]
            o1::record(|| o1::Event::Visit {
                partial,
                offset,
                start,
                depth: path.len(),
                last_edge: path.last().copied(),
            });
            if start == t.input.len() {
                if !t.clarification_sources.answer_labels.is_empty()
                    && path.iter().any(|&i| {
                        let w: &Evidence = &t.evidence[i];
                        w.class == Class::Label
                            && t.clarification_sources
                                .answer_labels
                                .contains(&(w.span.start, w.span.end))
                    })
                {
                    if !partial && t.continuous_path(&path) {
                        let kinds: Vec<_> = path.iter().map(|&i| t.evidence[i].class).collect();
                        let (end, ending) = Ending::read(&kinds, |i| &t.evidence[path[i]]);
                        t.collect_answer_evidence(self.snapshot, &path, &kinds[..end], ending)?;
                    }
                    continue;
                }
                #[cfg(test)]
                o1::record(|| o1::Event::Enter(partial, o1::counts(t)));
                if partial {
                    let result = t.inspect_path(&path);
                    #[cfg(test)]
                    o1::record(|| o1::Event::Leave(result, o1::counts(t)));
                    result?;
                } else {
                    // เดินถึงท้าย RAW ไม่ได้แปลว่าผูกทุกคำเป็นกรอบเดียวได้
                    // คำเชื่อมอาจรองรับกรอบแยกกัน จึงยังตรวจหลักฐานของแต่ละส่วน
                    if !t.continuous_path(&path) {
                        let kinds: Vec<_> = path.iter().map(|&i| t.evidence[i].class).collect();
                        let (end, ending) = Ending::read(&kinds, |i| &t.evidence[path[i]]);
                        let result = if ending.asks_or_confirms() {
                            Ok(())
                        } else {
                            t.clause_pair(&path, end)
                        };
                        #[cfg(test)]
                        o1::record(|| o1::Event::Leave(result, o1::counts(t)));
                        result?;
                        continue;
                    }
                    let result = self.compose(&path);
                    let semantic_rejection = result == Err("classifier.incompatible");
                    #[cfg(test)]
                    o1::record(|| o1::Event::Leave(result, o1::counts(self.turn)));
                    if let Err(rule) = result
                        && !semantic_rejection
                    {
                        return Err(rule);
                    }
                    // เก็บเฉพาะทางเต็มที่เดินถึงแล้ว ไม่สร้างผลคูณขอบใหม่
                    let edges = &self.turn.evidence;
                    if check_state
                        && path
                            .iter()
                            .any(|&i| matches!(edges[i].class, Class::Motion | Class::Transitive))
                        && path
                            .iter()
                            .any(|&i| matches!(edges[i].class, Class::What | Class::How))
                    {
                        state_rivals.push(path.clone());
                    }
                    if path.windows(3).any(|p| {
                        edges[p[0]].class == Class::Transfer
                            && edges[p[1]].class == Noun
                            && !matches!(
                                edges[p[2]].class,
                                Owner | Class::Label | Class::Quoted | Class::PartyMarker
                            )
                    }) {
                        predicate_paths.push(path);
                    }
                }
                continue;
            }
            let first = t.evidence.partition_point(|e| e.span.start < start);
            let last = t.evidence.partition_point(|e| e.span.start <= start);
            if !partial && last - first > 1 && self.count_gate == CountGate::Single {
                self.count_gate = CountGate::Branched;
            }
            if partial && first == last {
                let next = t
                    .evidence
                    .get(first)
                    .map_or(t.input.len(), |e| e.span.start);
                #[cfg(test)]
                o1::record(|| o1::Event::Gap(start, next));
                stack.push((next, path));
                continue;
            }
            #[cfg(test)]
            o1::record(|| {
                if first == last {
                    o1::Event::Dead(start)
                } else {
                    o1::Event::Edges {
                        partial,
                        start,
                        first,
                        end: last,
                    }
                }
            });
            for i in (first..last).rev() {
                let mut next = path.clone();
                next.push(i);
                stack.push((t.evidence[i].span.end, next));
            }
        }
        #[cfg(test)]
        o1::record(|| o1::Event::Drained(partial));
        if check_state {
            self.guard_state_inquiry(&state_rivals)?;
        }
        if !predicate_paths.is_empty() {
            self.turn.check_party_predicates(&predicate_paths)?;
        }
        Ok(())
    }
    // ตรวจเฉพาะทางเต็มที่เดินถึงจริง โดยไม่เลือกกรอบอื่นแทนคำถามที่งด
    // ห้ามตัดคำถามจนเหลือทางรายงานซึ่งอาจได้สิทธิ์เขียนเพียงทางเดียว
    fn guard_state_inquiry(&mut self, paths: &[Vec<usize>]) -> Result<(), &'static str> {
        let t = &mut self.turn;
        let inquiry = |c: &Candidate| matches!(c.frame, Frame::StateInquiry { .. });
        if !t.candidates.iter().any(inquiry) {
            return Ok(());
        }
        let mut rivals = Vec::new();
        for path in paths {
            t.work.compare(t.limits)?;
            let kinds: Vec<_> = path.iter().map(|&i| t.evidence[i].class).collect();
            let (end, ending) = Ending::read(&kinds, |i| &t.evidence[path[i]]);
            if ending.polar {
                continue;
            }
            let words: Vec<_> = path[..end].iter().map(|&i| &t.evidence[i]).collect();
            let Some(Clause {
                actor,
                scope,
                core: [head, slot],
            }) = Clause::read(&words)
            else {
                continue;
            };
            if !matches!(actor.class, Owner | Class::Label | Class::Quoted)
                || !matches!(head.class, Class::Transitive | Class::Motion)
                || !matches!(slot.class, Class::What | Class::How)
            {
                continue;
            }
            let ops = match scope.as_slice() {
                [Operator::Temporal(_), ops @ ..] => ops,
                ops => ops,
            };
            use Operator::*;
            if !matches!(
                ops,
                [] | [Negate | Desire | Intend | Prospective | Possible | Obligation | Prefer]
                    | [Negate, Desire | Intend | Prefer | Prospective]
                    | [Intend, Prospective]
                    | [Intend | Prospective | Desire | Possible, Negate]
                    | [Possible, Prospective]
            ) {
                continue;
            }
            // actor มาจากคำบนทางเต็มนี้เท่านั้น ไม่ค้นชื่อใหม่จากข้อความ
            let subject = path[words
                .iter()
                .position(|w| w.span == actor.span)
                .expect("ขอบประธานจาก Clause")];
            let available = if actor.class == Owner {
                t.owner_available(self.snapshot, subject, false)?
            } else {
                t.query_person(self.snapshot, subject)?.is_some()
            };
            if available {
                rivals.push(PredicateReading {
                    subject,
                    edges: path.clone(),
                    scope,
                });
            }
        }
        let competing = !rivals.is_empty();
        if competing {
            t.predicate_readings.extend(rivals);
            t.clarification_sources
                .record(ClarificationSource::StatePredicate);
            t.rules.push("state.competing_predicate");
        }
        if t.candidates.iter().any(|c| !inquiry(c)) {
            // ถ้าช่วงที่ถามเป็นทั้งค่าที่รายงานและคำถามอื่นที่ประกอบครบแล้ว
            // คงคู่ขัดแย้งเดิมไว้ ห้ามให้ทางใดได้สิทธิ์จากการงดคำถามสภาวะ
            let mut stable_conflict = false;
            let mut blocked = Vec::new();
            for (index, q) in t.candidates.iter().enumerate().filter(|(_, c)| inquiry(c)) {
                let Some(slot) = q.anchors.iter().find(|a| a.role == Role::Condition) else {
                    continue;
                };
                let mut bound = false;
                let mut requested = false;
                for c in t.candidates.iter().filter(|c| !inquiry(c)) {
                    t.work.compare(t.limits)?;
                    stable_conflict |= !matches!(
                        c.frame,
                        Frame::Reason(Inquiry::Inventory { unit: Some(_), .. })
                    );
                    bound |= c.act == Act::Assert
                        && c.anchors.iter().any(|a| {
                            a.role == Role::Condition
                                && t.evidence[a.edge].span == t.evidence[slot.edge].span
                        });
                    requested |= c.act == Act::AskInfo
                        && !matches!(c.frame, Frame::Reason(_))
                        && c.edges.contains(&slot.edge);
                }
                if bound && requested {
                    blocked.push(index);
                }
            }
            for i in blocked.into_iter().rev() {
                t.candidates.remove(i);
            }
            // Inventory ที่ระบุหน่วยอาจหายหลัง check_types จึงใช้เป็นพยาน
            // ความกำกวมไม่ได้ เก็บคำถามเพื่อไม่ให้กรอบอื่นได้สิทธิ์จากการงด
            if competing && !stable_conflict && !t.issues.contains(&ReferenceIssue::CompetingIntent)
            {
                t.issues.push(ReferenceIssue::CompetingIntent);
            }
            return Ok(());
        }
        if competing {
            t.candidates.retain(|c| !inquiry(c));
        }
        Ok(())
    }

    // ตรวจหลังเห็นทางเต็มทั้งหมดและตัดหน่วยผิดแล้ว ไม่ใช้รายงานตัดสินบุคคล
    fn guard_blocked_inquiries(&mut self) -> Result<(), &'static str> {
        let t = &mut self.turn;
        let time = |scope: &[Operator]| match scope.first() {
            Some(Operator::Temporal(time)) => *time,
            _ => Time::Present,
        };
        for (index, path) in self.blocked_inquiries.drain(..) {
            let person = &t.identity_readings[index].person;
            for c in &t.candidates {
                t.work.compare(t.limits)?;
                if matches!(&c.frame, Frame::StateInquiry {experiencer}
                    if experiencer == person && time(&c.scope) == time(&path.scope))
                {
                    continue;
                }
                t.clarification_sources.full_referent = Some(path.subject);
                t.predicate_readings.push(path);
                t.clarification_sources
                    .record(ClarificationSource::OwnerConflict);
                if !t.issues.contains(&ReferenceIssue::CompetingActors) {
                    t.issues.push(ReferenceIssue::CompetingActors);
                }
                break;
            }
        }
        Ok(())
    }
    fn compose(&mut self, path: &[usize]) -> Result<(), &'static str> {
        let first = self.turn.candidates.len();
        let offer = self.turn.offers.len();
        self.compose_path(path)?;
        let t = &mut self.turn;
        // ทางเดียวอาจแยกบอกกับถาม แต่ยังมีบทบาทบุคคลชุดเดียวกัน
        // ตรวจหลังผูก Argument เพื่อไม่ใช้ชื่อที่กำลังรายงานเป็นประธาน
        let binding = if let Some(c) = t.candidates.get(first) {
            if c.reference == Reference::Answer && !matches!(c.frame, Frame::Target(_)) {
                // คำตอบบุคคลผ่าน resolve_identity ตามสิทธิ์ของ Pending แล้ว
                return Ok(());
            }
            c.anchors
                .iter()
                .find(|a| {
                    matches!(a.role, Role::Actor | Role::Experiencer)
                        && t.evidence[a.edge].class == Owner
                })
                .map(|a| {
                    (
                        a.edge,
                        matches!(
                            c.frame,
                            Frame::Possession(_) | Frame::Target(_) | Frame::Reason(_)
                        ),
                    )
                })
        } else {
            // กรณีขาดกรรมหรือปลายทางยังไม่มี Candidate แต่มีข้อเสนอที่อาจให้สิทธิ์รอบหน้า
            t.offers.get(offer).and_then(|(kind, edges)| {
                let edge = *edges.first()?;
                (t.evidence[edge].class == Owner)
                    .then_some((edge, *kind == Clarification::DisputedCount))
            })
        };
        if let Some((edge, count_owner)) = binding {
            let binding = BindingStart::new(t);
            let before = binding.readings;
            let available = t.owner_available(self.snapshot, edge, count_owner);
            // เก็บขอบจากกรอบเต็มของทางนี้ก่อนถอน Candidate ไม่รวมข้อเสนอที่ยังขาดส่วนประกอบ
            if available == Ok(false)
                && let Some(c) = t.candidates.get(first)
                && binding.contested(t, edge)
            {
                if let Frame::Reason(Inquiry::Inventory {
                    category,
                    unit: Some(unit),
                    ..
                }) = &c.frame
                {
                    self.blocked_units
                        .push((edge, category.clone(), unit.clone()));
                } else {
                    t.clarification_sources.full_referent = Some(edge);
                }
            }
            // เก็บเฉพาะคำถามที่ประกอบครบและค้นสำเร็จแต่ชื่อปัจจุบันชี้คนละคน
            if available == Ok(false)
                && matches!(&t.identity_readings[before..], [r] if !r.authorized)
                && let Some(c) = t.candidates.get(first)
                && matches!(c.frame, Frame::StateInquiry { .. })
            {
                self.blocked_inquiries.push((
                    before,
                    PredicateReading {
                        subject: edge,
                        edges: c.edges.clone(),
                        scope: c.scope.clone(),
                    },
                ));
            }
            if available != Ok(true) {
                if t.rules.contains(&"context.same_name") && first < t.candidates.len() {
                    t.rules.push(
                        if t.candidates[first..].iter().all(|c| c.act == Act::Assert) {
                            "context.blocked_report"
                        } else {
                            "context.blocked_other_act"
                        },
                    );
                }
                t.candidates.truncate(first);
                t.offers.truncate(offer);
                available?;
            }
        }
        Ok(())
    }
    fn compose_path(&mut self, path: &[usize]) -> Result<(), &'static str> {
        let t = &mut self.turn;
        let s = self.snapshot;
        let kinds: Vec<_> = path.iter().map(|&i| t.evidence[i].class).collect();
        let (end, ending) = Ending::read(&kinds, |i| &t.evidence[path[i]]);
        let kinds = &kinds[..end];
        if t.answer(s, path, kinds, ending)? {
            return Ok(());
        }
        // คำตอบเดิมมีลำดับก่อนเสมอ ส่วนทางที่มีคำเรียกอ่านองค์ประกอบบนเส้นเดิม
        t.collect_answer_evidence(s, path, kinds, ending)?;
        t.offer(path, kinds, ending)?;
        if !ending.asks_or_confirms() {
            t.clause_pair(path, end)?;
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
        let inventory = if !ending.polar
            && matches!(
                kinds,
                [
                    Owner | Class::Label | Class::Quoted,
                    Verb,
                    Noun,
                    Class::What,
                    Class::List
                ] | [
                    Owner | Class::Label | Class::Quoted,
                    Verb,
                    Noun,
                    Class::Total,
                    Query,
                    Class::Classifier
                ]
            ) {
            let binding = BindingStart::new(t);
            let category = Concept(t.evidence[path[2]].concept.clone());
            let unit =
                (kinds[3] == Class::Total).then(|| Classifier(t.evidence[path[5]].concept.clone()));
            let Some(owner) = t.query_person(s, path[0])? else {
                if binding.contested(t, path[0]) {
                    if let Some(unit) = unit {
                        self.blocked_units.push((path[0], category, unit));
                    } else {
                        t.clarification_sources.full_referent = Some(path[0]);
                    }
                }
                return Ok(());
            };
            Some((
                Frame::Reason(Inquiry::Inventory {
                    owner,
                    category,
                    unit,
                }),
                Act::AskInfo,
                "knowledge.inquiry",
            ))
        } else {
            None
        };
        let explicit = inventory.is_some() || matches!(kinds.first(), Some(Owner | Noun));
        let edges = &t.evidence;
        let token = |i: usize| &edges[path[i]];

        let addressed = kinds.first() == Some(&Class::Address) && token(0).concept == "assistant";
        let offset = usize::from(addressed);
        let contact = ContactProducer::read(&kinds[offset..], || token(offset), ending);
        let contact = match contact {
            Some(producer) if addressed && !producer.admitted() => {
                t.charge_candidate(1)?;
                t.clarification_sources.blocked_social.push(BlockedSocial {
                    edges: path.into(),
                    act: producer.act(s.discourse.turn),
                    ending,
                    producer,
                });
                return Ok(());
            }
            Some(producer) => Some((
                Frame::Contact,
                producer.act(s.discourse.turn),
                if addressed {
                    "contact.addressed"
                } else {
                    producer.rule()
                },
            )),
            None => None,
        };
        if let Some((frame, act, rule)) = inventory
            .or_else(|| inquiry(kinds, token, ending))
            .or(contact)
            .or_else(|| conversation(kinds, token, ending))
        {
            return t.finish_candidate(Candidate {
                slot: None,
                anchors: vec![],
                ending,
                frame,
                act,
                rules: vec![rule],
                scope: vec![],
                reference: if explicit {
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
                            // คำถามครบแล้ว ขอบความสัมพันธ์เป็นหลักฐานแม้ไม่มีขอบชื่อ
                            t.clarification_sources.full_referent = path.first().copied();
                            t.clarification_sources
                                .record(ClarificationSource::RelatedPeople);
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
            // ถึงท้ายโดยไม่เคยแยกทางจึงตรวจได้ทันที มิฉะนั้นให้เดินทางย่อยครบก่อนเลือก
            if self.count_gate == CountGate::Single {
                return t.inspect_path(path);
            }
            self.count_gate = CountGate::NeedsPartial;
            return Ok(());
        }
        let owned: Vec<_> = path[..end].iter().map(|&i| edges[i].clone()).collect();
        let mut words: Vec<_> = owned.iter().collect();
        if kinds.contains(&Class::Feel)
            && let Some((index, scope)) = Clause::state_inquiry(&words, ending)
        {
            let binding = BindingStart::new(t);
            let Some(experiencer) = t.query_person(s, path[index])? else {
                if binding.contested(t, path[index]) {
                    t.clarification_sources.full_referent = Some(path[index]);
                }
                return Ok(());
            };
            return t.statement(
                Frame::StateInquiry { experiencer },
                scope,
                ending,
                path,
                "state.inquiry",
            );
        }
        if matches!(
            kinds.first(),
            Some(Class::Recall | Class::Name | Class::Former)
        ) && let Some(frame) = identity_question(&words, ending)
        {
            return t.statement(frame, vec![], ending, path, "identity.query");
        }
        if kinds.contains(&Class::Who)
            && let Some((predicate, scope)) = people_question(&words, ending)
        {
            return t.statement(
                Frame::People(predicate),
                scope,
                ending,
                path,
                "memory.people",
            );
        }
        if kinds
            .iter()
            .any(|k| matches!(k, Class::Phenomenon | Class::Care))
            || kinds.contains(&Class::Place) && kinds.contains(&Class::State)
        {
            t.setting(s, &words, ending, path)?;
        }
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
        if !compatible_ending(&scope, ending) {
            return Ok(());
        }
        if core.first().is_some_and(|v| v.class == Class::Transfer) {
            return t.transfer(s, Clause { actor, scope, core }, ending, path);
        }
        let core = predicate_aspect(core, &mut scope);
        let classes: Vec<_> = core.iter().map(|w| w.class).collect();
        // ผูกชื่อหลังตรวจบทบาท ไม่ใช้ข้อความในป้ายเป็นรหัสบุคคล
        let named = if matches!(actor.class, Class::Label | Class::Quoted) {
            let possession = matches!(
                classes.as_slice(),
                [Verb, Noun] | [Verb, Noun, Number | Query, Class::Classifier]
            );
            // เมื่อมี Owner ตรงทั้งช่วง ทางนั้นตรวจชื่อคู่แข่งเองและรักษารหัสจำนวนตาม R3
            if possession
                && actor.class == Class::Label
                && t.evidence
                    .iter()
                    .any(|w| w.class == Owner && w.span == actor.span)
            {
                return Ok(());
            }
            if !(possession
                || motion_activity(core).is_some()
                || actor.class == Class::Quoted
                    && matches!(
                        classes.first(),
                        Some(Class::Name | Class::Rename | Class::Former)
                    )
                || classes == [Class::State]
                || scope.contains(&Operator::Prefer)
                    && (preference_slot(core) || matches!(content(core), Ok(Some(_)))))
            {
                return Ok(());
            }
            let Some(&edge) = path.iter().find(|&&i| t.evidence[i].span == actor.span) else {
                return Ok(());
            };
            let binding = BindingStart::new(t);
            let Some(person) = t.resolve_identity(s, None, edge)? else {
                if binding.contested(t, edge)
                    && (classes == [Class::State]
                        || preference_inquiry(core, &scope, ending)
                        || identity_label(actor, core, &classes, &scope, ending).is_some()
                        || accepts_completion(t, &path[..end], ending, false, None))
                {
                    t.clarification_sources.full_referent = Some(edge);
                }
                return Ok(());
            };
            Some(person)
        } else {
            None
        };
        if preference_inquiry(core, &scope, ending) {
            let (person, reference, focus_turn) = if actor.class == Pronoun {
                let Some((person, turn)) = t.context_person(
                    s,
                    if implicit {
                        ContextUse::ImplicitQuestion
                    } else {
                        ContextUse::ThirdPersonQuestion
                    },
                    // เมื่อละประธาน ใช้ขอบเริ่มคำถามจริง ไม่ใช้ placeholder
                    || path.first().copied(),
                )?
                else {
                    return Ok(());
                };
                (
                    person,
                    if implicit {
                        Reference::Focus
                    } else {
                        Reference::ThirdPerson
                    },
                    Some(turn),
                )
            } else {
                (
                    named.unwrap_or_else(|| Entity::named(&actor.concept)),
                    Reference::Explicit,
                    None,
                )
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
                if let Some(Topic {
                    key,
                    competitor: Some(_),
                    ..
                }) = &s.discourse.topic
                {
                    t.clarification_sources
                        .record(ClarificationSource::NameTopic);
                    if let Key::Semantic(person, _, _) = key
                        && name_topic_allowed(person)
                    {
                        t.clarification_sources.full_referent = path.first().copied();
                    }
                }
                t.issues.push(ReferenceIssue::CompetingActors);
                return Ok(());
            };
            if !name_topic_allowed(person) {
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
        if let Some(label) = identity_label(actor, core, &classes, &scope, ending) {
            let former = classes.first() == Some(&Class::Former);
            return t.statement(
                Frame::Identity {
                    actor: named.unwrap_or_else(|| Entity::named(&actor.concept)),
                    label,
                    former,
                },
                scope,
                ending,
                path,
                "identity.label",
            );
        }
        self.compose_content(actor, core, scope, ending, path, named)
    }
    fn compose_content(
        &mut self,
        actor: &Evidence,
        core: &[&Evidence],
        mut scope: Vec<Operator>,
        ending: Ending,
        path: &[usize],
        named: Option<Entity>,
    ) -> Result<(), &'static str> {
        let s = self.snapshot;
        let t = &mut self.turn;
        let core = predicate_suffix(core, &mut scope);
        let classes: Vec<_> = core.iter().map(|w| w.class).collect();
        let state = classes == [Class::State];
        // ตรวจกรอบเดียวกันทั้งกรณีผูกได้และกรณีถูกกันเพราะหัวข้อแข่งขัน
        let complete_content = || {
            scoped_content(core, &scope).map(|reading| {
                reading.filter(|r| {
                    !matches!(r, ScopedContent::Simple(Content::Item(_)))
                        || matches!(scope.last(), Some(Operator::Prefer | Operator::Desire))
                })
            })
        };
        let (person, context) = if actor.class != Pronoun {
            (
                Some(named.unwrap_or_else(|| Entity::named(&actor.concept))),
                None,
            )
        } else if classes.first() == Some(&Verb) {
            // จำนวนตรวจเจ้าของจาก Focus แยกจากหัวข้อความหมาย
            (None, None)
        } else {
            let preference =
                scope.contains(&Operator::Prefer) && matches!(content(core), Ok(Some(_)));
            let usage = if ending.explicit_question() && (state || preference) {
                ContextUse::ThirdPersonQuestion
            } else if preference {
                ContextUse::PreferenceReport
            } else {
                return Ok(());
            };
            let Some((entity, turn)) = t.context_person(s, usage, || {
                // การผ่าน content อย่างเดียวยังไม่ยืนยันขอบเขตของตัวดำเนินการ
                (state || matches!(complete_content(), Ok(Some(_)))).then(|| path[0])
            })?
            else {
                return Ok(());
            };
            (Some(entity), Some(turn))
        };
        if state && let Some(experiencer) = person {
            return t.context_statement(
                Frame::State {
                    experiencer,
                    condition: core[0].concept.clone(),
                },
                scope,
                ending,
                path,
                "state.experiencer",
                context,
            );
        }
        if let Some(person) = &person {
            match complete_content() {
                Ok(Some(ScopedContent::Motion(motion, activity, place))) => {
                    return t.context_statement(
                        Frame::MotionActivity {
                            actor: person.clone(),
                            motion: motion.concept.clone(),
                            activity: activity.concept.clone(),
                            destination: place.concept.clone(),
                        },
                        scope,
                        ending,
                        path,
                        "event.motion_activity",
                        context,
                    );
                }
                Ok(Some(ScopedContent::Simple(Content::Event(activity, argument)))) => {
                    let frame = Frame::Event {
                        actor: person.clone(),
                        activity,
                        argument,
                    };
                    return t.context_statement(
                        frame,
                        scope,
                        ending,
                        path,
                        "event.activity",
                        context,
                    );
                }
                Ok(Some(ScopedContent::Simple(Content::Item(item)))) => {
                    let frame = Frame::Interest {
                        actor: person.clone(),
                        item,
                    };
                    return t.context_statement(
                        frame,
                        scope,
                        ending,
                        path,
                        "interest.item",
                        context,
                    );
                }
                Err(rule) => {
                    t.rules.push(rule);
                    return Ok(());
                }
                _ => {}
            }
        }
        let (quantity, classifier) = match possession_terms(core, &mut scope, ending) {
            Ok(Some(terms)) => terms,
            Ok(None) => return Ok(()),
            Err(rule) => {
                t.rules.push(rule);
                return Err(rule);
            }
        };
        let noun = core[1];
        let mention = match person {
            None => Mention::ThirdPerson(&noun.concept),
            Some(owner) => Mention::Named(owner, &noun.concept),
        };
        t.memory_step()?;
        let target = resolve_target(s, mention, &classifier);
        t.add_possession(target, quantity, classifier, scope, ending, path)
    }
}

// ตรวจกรอบบนหลักฐานจริงทางเดียว ไม่สร้างขอบแทนคน หน่วย หรือส่วนเติมเต็ม
pub(super) fn accepts_completion(
    t: &Turn,
    edges: &[usize],
    ending: Ending,
    missing_actor: bool,
    missing: Option<Role>,
) -> bool {
    let words: Vec<_> = edges.iter().map(|&i| &t.evidence[i]).collect();
    let parsed = if missing_actor {
        Clause::header(&words)
            .and_then(|(ops, time, body)| Clause::unbound_predicate(false, ops, time, body))
    } else {
        Clause::read(&words).map(|c| (c.scope, c.core))
    };
    let Some((mut scope, core)) = parsed else {
        return false;
    };
    if !compatible_ending(&scope, ending) {
        return false;
    }
    let core = predicate_aspect(core, &mut scope);
    let core = predicate_suffix(core, &mut scope);
    match missing {
        Some(Role::Classifier) => {
            matches!(core,[v,n,q] if v.class==Verb && n.class==Noun && amount_allowed(q.class,&scope,ending))
                && matches!(
                    possession_terms(&core[..2], &mut scope, ending),
                    Ok(Some(_))
                )
        }
        Some(Role::Object | Role::Destination) => {
            matches!(core,[w] if matches!((missing,w.class),(Some(Role::Object),Class::Transitive)|(Some(Role::Destination),Class::Motion)))
                && content_scope(&scope)
        }
        None if core.first().is_some_and(|w| w.class == Verb) => {
            matches!(possession_terms(core, &mut scope, ending), Ok(Some(_)))
        }
        None => match scoped_content(core, &scope) {
            Ok(Some(ScopedContent::Simple(Content::Item(_)))) => {
                matches!(scope.last(), Some(Operator::Prefer | Operator::Desire))
            }
            Ok(Some(_)) => true,
            _ => false,
        },
        _ => false,
    }
}
fn compatible_ending(scope: &[Operator], ending: Ending) -> bool {
    !(scope.contains(&Operator::Conditional) && ending.explicit_question())
}
fn amount_allowed(class: Class, scope: &[Operator], ending: Ending) -> bool {
    class == Number
        || (class == Query
            && !scope.contains(&Operator::Conditional)
            && !ending.polar
            && !scope.contains(&Operator::Negate))
}
fn name_topic_allowed(person: &Entity) -> bool {
    !matches!(person, Entity::Speaker | Entity::Related(_, 0))
}

fn content_scope(scope: &[Operator]) -> bool {
    !scope.iter().any(|op| matches!(op, Operator::Intensity(_)))
        || scope.contains(&Operator::Prefer)
}

// ตรวจชนิดและจำนวนร่วมกันทั้งทางที่ผูกเจ้าของแล้วและทางคัดค้าน
fn possession_terms(
    core: &[&Evidence],
    scope: &mut [Operator],
    ending: Ending,
) -> Result<Option<(Quantity, Classifier)>, &'static str> {
    if !matches!(core.len(), 2 | 4)
        || core[0].class != Verb
        || core[1].class != Noun
        || scope.iter().any(|o| matches!(o, Operator::Intensity(_)))
    {
        return Ok(None);
    }
    let classifier = Classifier(core[1].compatibility.clone().unwrap());
    let quantity = if core.len() == 2 {
        if let Some(last @ Operator::Negate) = scope.last_mut() {
            *last = Operator::NegatePossession;
            Quantity::Exact(0)
        } else {
            Quantity::Unspecified
        }
    } else {
        if !matches!(core[2].class, Number | Query) || core[3].class != Class::Classifier {
            return Ok(None);
        }
        if !quantity_classifier_compatible(core[1], core[3]) {
            return Err("classifier.incompatible");
        }
        if core[2].class == Number {
            Quantity::Exact(core[2].concept.parse().unwrap())
        } else if !amount_allowed(core[2].class, scope, ending) {
            return Ok(None);
        } else {
            Quantity::Requested
        }
    };
    Ok(Some((quantity, classifier)))
}

// กลไกกลางของความสัมพันธ์ Item–Quantity–Classifier ใช้ร่วมกันทุกทางอ่าน
// แยกการรู้คำออกจากการตรวจชนิดหน่วย เพื่อไม่ให้ Partial ใช้เกณฑ์คนละชุดกับ Full
pub(super) fn quantity_classifier_compatible(item: &Evidence, classifier: &Evidence) -> bool {
    item.class == Class::Noun
        && classifier.class == Class::Classifier
        && item.compatibility.as_ref() == Some(&classifier.concept)
}

impl Turn {
    pub(super) fn actor_remainder(&self, name: &Evidence, marker: &Evidence) -> &str {
        let span = if name.span.start == marker.span.start {
            marker.span.end..name.span.end
        } else {
            name.span.start..marker.span.start
        };
        self.input[span].trim()
    }

    pub(super) fn has_actor_boundary(&self) -> bool {
        self.issues
            .iter()
            .any(|i| matches!(i, ReferenceIssue::ActorBoundary { .. }))
    }

    // เปิดขอบจากชื่อที่มีหลักฐานเท่านั้น ไม่ขยายชื่อไปกินคำกำกับของทางเดิม
    fn guard_actor_boundary(&mut self, s: &Session) -> Result<(), &'static str> {
        let [c] = self.candidates.as_slice() else {
            return Ok(());
        };
        if c.reference != Reference::Explicit || c.act == Act::Hypothesis {
            return Ok(());
        }
        match &c.frame {
            Frame::Possession(f)
                if s.count_conflict(c).is_some()
                    || c.uses_current_count()
                        && (c.act != Act::AskWhether
                            || matches!(f.quantity, Quantity::Exact(_))) => {}
            // จำนวนที่ไม่ให้สิทธิ์และการตั้งชื่อมีวงจรเฉพาะ ไม่ใช้งบแยกภาคแสดงซ้ำ
            Frame::Possession(_) | Frame::Identity { .. } => return Ok(()),
            _ if matches!(c.semantic_effect(), memory::SemanticEffect::Context) => {}
            _ => return Ok(()),
        }
        for path in std::iter::once(&c.edges).chain(&c.alternatives) {
            let Some(pos) = path
                .iter()
                .position(|&i| !CLAUSE_HEADER.contains(&self.evidence[i].class))
            else {
                continue;
            };
            let actor = path[pos];
            let name = &self.evidence[actor];
            if !matches!(name.class, Class::Label | Owner) {
                continue;
            }
            for (operator, w) in self.evidence.iter().enumerate() {
                let left = w.span.start == name.span.start
                    && w.span.end < name.span.end
                    && CLAUSE_HEADER.contains(&w.class);
                let right = w.span.start > name.span.start
                    && w.span.end == name.span.end
                    && matches!(w.class, Class::Time | Negation | Class::Operator);
                if !left && !right {
                    continue;
                }
                if self.work.expansion >= self.limits.expansion {
                    return Err("limit.expansion");
                }
                self.work.expansion += 1;
                let residual = self.actor_remainder(name, w);
                if residual.is_empty()
                    || residual.contains(['«', '»'])
                    || !residual.chars().any(char::is_alphabetic)
                {
                    continue;
                }
                let Some(structural) = unbound_competition(&self.evidence, c, path, pos, w, left)
                else {
                    continue;
                };
                self.rules.push(if structural {
                    "scope.actor_suspension"
                } else {
                    "scope.actor_competition"
                });
                self.issues.push(ReferenceIssue::ActorBoundary {
                    actor,
                    operator,
                    structural,
                });
            }
        }
        Ok(())
    }
}

// คงขอบทุกคำหลังชื่อ รวมคำลงท้าย แยกทางที่ประกอบครบจากทางที่ระงับสิทธิ์ได้อย่างเดียว
fn unbound_competition(
    edges: &[Evidence],
    c: &Candidate,
    path: &[usize],
    pos: usize,
    op: &Evidence,
    left: bool,
) -> Option<bool> {
    let kinds: Vec<_> = path.iter().map(|&i| edges[i].class).collect();
    let (end, ending) = Ending::read(&kinds, |i| &edges[path[i]]);
    if pos >= end {
        return None;
    }
    let mut header: Vec<_> = path[..pos].iter().map(|&i| &edges[i]).collect();
    let mut body: Vec<_> = path[pos + 1..end].iter().map(|&i| &edges[i]).collect();
    if left {
        header.push(op)
    } else {
        body.insert(0, op)
    }
    // header ต้องมีคำตามหลังให้ตรวจได้ ใช้ขอบเดิมเฉพาะเป็นจุดสิ้นสุดส่วนหัว
    header.push(&edges[path[pos]]);
    let (scope, time, rest) = Clause::header(&header)?;
    if rest.len() != 1 {
        return None;
    }
    let structural =
        op.class == Negation && op.concept == "deny" && matches!(c.frame, Frame::Possession(_));
    // deny ยังไม่ประกอบกับการครอบครอง ตรวจแกนที่เหลือเพื่อห้ามเขียนเท่านั้น
    let words = if structural { &body[1..] } else { &body[..] };
    let (mut scope, core) = Clause::unbound_predicate(false, scope, time, words)?;
    if scope.contains(&Operator::Conditional) && ending.explicit_question() {
        return None;
    }
    let core = predicate_aspect(core, &mut scope);
    if matches!(c.frame, Frame::Inquiry { .. }) {
        return preference_inquiry(core, &scope, ending).then_some(false);
    }
    let core = predicate_suffix(core, &mut scope);
    let supported = match &c.frame {
        Frame::Possession(_) => possession_terms(core, &mut scope, ending).ok()?.is_some(),
        Frame::State { .. } => core.len() == 1 && core[0].class == Class::State,
        Frame::Interest { .. } => {
            matches!(scope.last(), Some(Operator::Prefer | Operator::Desire))
                && matches!(
                    scoped_content(core, &scope),
                    Ok(Some(ScopedContent::Simple(Content::Item(_))))
                )
        }
        Frame::Event { .. } => matches!(
            scoped_content(core, &scope),
            Ok(Some(ScopedContent::Simple(Content::Event(..))))
        ),
        _ => false,
    };
    supported.then_some(structural)
}

// จำแนกหน้าที่จากหัวคำและ Ending ของทางเดียวกันก่อนพิจารณาสิทธิ์ของคำเรียก
#[derive(Clone, Copy, Debug)]
enum SocialFunction {
    Greet,
    Thank,
    Acknowledge,
    Opening,
}

impl SocialFunction {
    fn read(head: &Evidence, ending: Ending) -> Option<Self> {
        if ending.explicit_question() {
            return None;
        }
        match head.concept.as_str() {
            "greet" => Some(Self::Greet),
            "thanks" => Some(Self::Thank),
            "ack" => Some(Self::Acknowledge),
            "opening" if ending.polite => Some(Self::Opening),
            _ => None,
        }
    }

    fn act(self, turn: u64) -> Act {
        match self {
            Self::Greet => Act::Greet,
            Self::Thank => Act::Thank,
            Self::Opening if turn == 0 => Act::Greet,
            Self::Opening | Self::Acknowledge => Act::Acknowledge,
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum ContactProducer {
    Social(SocialFunction),
    Opening,
}
pub(super) fn pilot_head(e: &Evidence) -> bool {
    e.class == Class::Social
        && SocialFunction::read(e, Ending::default())
            .is_some_and(|f| ContactProducer::Social(f).admitted())
}
impl ContactProducer {
    fn read<'a>(
        body: &[Class],
        head: impl FnOnce() -> &'a Evidence,
        ending: Ending,
    ) -> Option<Self> {
        match body {
            [Class::Social] => SocialFunction::read(head(), ending).map(Self::Social),
            [Class::Link, Class::How] if !ending.explicit_question() => Some(Self::Opening),
            _ => None,
        }
    }
    fn act(self, turn: u64) -> Act {
        match self {
            Self::Social(f) => f.act(turn),
            Self::Opening => Act::Greet,
        }
    }
    fn admitted(self) -> bool {
        matches!(
            self,
            Self::Social(SocialFunction::Greet | SocialFunction::Thank)
        )
    }
    fn rule(self) -> &'static str {
        match self {
            Self::Social(_) => "contact.social",
            Self::Opening => "contact.opening",
        }
    }
}

// เกณฑ์เดียวกับการรวม Candidate เดิม การเทียบข้ามคำเรียกเปลี่ยนเฉพาะที่มาของ Social
#[derive(PartialEq)]
struct Meaning<'a> {
    slot: Option<&'a SlotEvidence>,
    frame: &'a Frame,
    act: Act,
    ending: Ending,
    scope: &'a [Operator],
    reference: Reference,
    focus_turn: Option<u64>,
    fact_turn: Option<u64>,
    rules: &'a [&'static str],
}
impl Candidate {
    fn meaning(&self) -> Meaning<'_> {
        Meaning {
            slot: self.slot.as_ref(),
            frame: &self.frame,
            act: self.act,
            ending: self.ending,
            scope: &self.scope,
            reference: self.reference,
            focus_turn: self.focus_turn,
            fact_turn: self.fact_turn,
            rules: &self.rules,
        }
    }
}

#[derive(Debug)]
pub(super) struct BlockedSocial {
    edges: Vec<usize>,
    act: Act,
    ending: Ending,
    producer: ContactProducer,
}

// อ้าง Pending ของ Turn.pending_before จาก snapshot เดียวกัน ไม่คัดลอกสิทธิ์ของ Session
#[derive(Debug)]
pub(super) struct AnswerEvidence {
    anchors: Vec<Anchor>,
    ending: Ending,
    reading: grounding::AnswerReading,
    trace: grounding::AnswerTrace,
}
impl Turn {
    fn collect_answer_evidence(
        &mut self,
        s: &Session,
        path: &[usize],
        body: &[Class],
        ending: Ending,
    ) -> Result<(), &'static str> {
        use grounding::AnswerReading;
        let [Class::Address, body @ ..] = body else {
            return Ok(());
        };
        let Some(p) = s.pending() else { return Ok(()) };
        if body.is_empty() || self.evidence[path[0]].concept != "assistant" {
            return Ok(());
        }
        if body[0] == Class::Social || !self.clarification_sources.pending_contact_possible {
            return Ok(());
        }
        // ตรวจสิทธิ์ของคำถามและช่วงหลักฐานเดิมก่อนอ่านความหมายเพิ่มเติม
        self.memory_step()?;
        for _ in &p.words {
            self.memory_step()?;
        }
        let mut trace = grounding::AnswerTrace::default();
        let reading = self.read_answer_rival(s, &path[1..], body, ending, &mut trace)?;
        if matches!(reading, AnswerReading::Unsupported) && !trace.objects() {
            return Ok(());
        }
        self.charge_candidate(1)?;
        let kind = &p.kind;
        let anchors = path
            .iter()
            .map(|&edge| {
                let class = self.evidence[edge].class;
                let role = match (kind, class) {
                    (Clarification::Person, Class::Owner | Class::Label | Class::Quoted) => {
                        Role::Referent
                    }
                    (Clarification::Experiencer, Class::Owner | Class::Label | Class::Quoted) => {
                        Role::Experiencer
                    }
                    _ => anchors::role(class, false),
                };
                Anchor { edge, role }
            })
            .collect();
        self.clarification_sources
            .answer_evidence
            .push(AnswerEvidence {
                anchors,
                ending,
                reading,
                trace,
            });
        Ok(())
    }

    fn guard_social_intent(&mut self) -> Result<(), &'static str> {
        let sources = &self.clarification_sources;
        if sources.blocked_social.is_empty()
            && sources.answer_evidence.is_empty()
            && sources.full_referent.is_none()
        {
            return Ok(());
        }
        let mut conflict = false;
        let mut referent_competition = false;
        for c in self.candidates.iter().filter(|c| c.addressed_contact()) {
            // ทางทั้งสองครอบคลุม RAW เต็มและผ่าน Recognition แล้ว การคัดค้านเดิม
            // มาจากคำตอบ การผูกเจ้าของ หรือคำถามระบุบุคคล จึงไม่เพิ่ม ReferenceIssue อีก
            if sources.full_referent.is_some() {
                self.work.compare(self.limits)?;
                referent_competition = true;
            }
            let mut admitted = c.meaning();
            let bare_rules = ["contact.social", c.act.rule()];
            if c.rules == ["contact.addressed", c.act.rule()] {
                admitted.rules = &bare_rules;
            }
            for r in &sources.blocked_social {
                debug_assert_eq!(self.evidence[r.edges[0]].class, Class::Address);
                self.work.compare(self.limits)?;
                conflict |= admitted
                    != Meaning {
                        slot: None,
                        frame: &Frame::Contact,
                        act: r.act,
                        ending: r.ending,
                        scope: &[],
                        reference: Reference::DirectSpeech,
                        focus_turn: None,
                        fact_turn: None,
                        rules: &[r.producer.rule(), r.act.rule()],
                    };
            }
            for r in &sources.answer_evidence {
                debug_assert_eq!(r.anchors[0].role, Role::Address);
                self.work.compare(self.limits)?;
                conflict |= match &r.reading {
                    grounding::AnswerReading::Resolved(a) => {
                        admitted
                            != Meaning {
                                slot: None,
                                frame: &a.frame,
                                act: a.act,
                                ending: r.ending,
                                scope: &a.scope,
                                reference: Reference::Answer,
                                focus_turn: Some(a.focus),
                                fact_turn: None,
                                rules: &["context.answer", a.act.rule()],
                            }
                    }
                    // ทางที่ไม่มีบุคคลให้ผูกเก็บเหตุไว้ ใช้คัดค้านเฉพาะเมื่อฐานเดิมมี Issue จริง
                    _ => r.trace.objects(),
                };
            }
        }
        self.clarification_sources.social_conflict = conflict || referent_competition;
        if conflict {
            if !self.issues.contains(&ReferenceIssue::CompetingIntent) {
                self.issues.push(ReferenceIssue::CompetingIntent);
            }
            self.rules.push("contact.competing_intent");
        }
        Ok(())
    }
}

// ใช้เส้นทางที่ครอบคลุมข้อความครบแล้วเท่านั้น ห้ามข้ามผู้กระทำ คำปฏิเสธ หรือเงื่อนไข
pub(super) fn conversation<'a>(
    kinds: &[Class],
    token: impl Fn(usize) -> &'a Evidence,
    ending: Ending,
) -> Option<(Frame, Act, &'static str)> {
    use Class::{Ability, Action, Address, Copula, Link, List, Modal, Name, What, Who};
    if matches!(
        kinds,
        [
            Address,
            Class::Understand,
            Class::Relative,
            Owner,
            Class::Speech
        ]
    ) && token(3).concept == "speaker"
        && ending.polar
    {
        return Some((
            Frame::Assistant(Attribute::Understanding),
            Act::AskWhether,
            "assistant.understanding",
        ));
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
    fn context_person(
        &mut self,
        s: &Session,
        usage: ContextUse,
        rejected_edge: impl FnOnce() -> Option<usize>,
    ) -> Result<Option<(Entity, u64)>, &'static str> {
        self.memory_step()?;
        if let Some(Topic {
            key: Key::Semantic(person, predicate, _),
            turn,
            competitor,
            question,
        }) = &s.discourse.topic
        {
            let allowed = match usage {
                ContextUse::ImplicitQuestion => matches!(predicate, Predicate::Preference(_)),
                ContextUse::PreferenceReport => {
                    !question
                        && matches!(person, Entity::Related(_, 1..))
                        && matches!(predicate, Predicate::Identity | Predicate::Preference(_))
                }
                ContextUse::ThirdPersonQuestion => {
                    matches!(person, Entity::Related(_, 1..) | Entity::Person(_))
                        && matches!(
                            predicate,
                            Predicate::Identity | Predicate::Preference(_) | Predicate::State(_)
                        )
                }
            };
            if allowed {
                if competitor.is_none() {
                    return Ok(Some((person.clone(), *turn)));
                }
                if let Some(edge) = rejected_edge() {
                    self.clarification_sources.full_referent = Some(edge);
                }
            }
        }
        if s.discourse
            .topic
            .as_ref()
            .is_some_and(|t| t.competitor.is_some())
        {
            self.clarification_sources
                .record(ClarificationSource::ContextTopic);
        }
        self.rules.push("context.unresolved_person");
        self.issues.push(
            if matches!(usage, ContextUse::PreferenceReport) || s.discourse.topic.is_some() {
                ReferenceIssue::CompetingActors
            } else {
                ReferenceIssue::NoAntecedent
            },
        );
        Ok(None)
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
        let act = if ending.polar && matches!(frame, Frame::Identity { label: None, .. }) {
            Act::AskWhether
        } else if matches!(
            frame,
            Frame::Identity { label: None, .. } | Frame::People(_) | Frame::StateInquiry { .. }
        ) {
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
                    matches!(c.frame, Frame::State { .. } | Frame::StateInquiry { .. }),
                ),
            })
            .collect();
        if matches!(c.frame, Frame::StateInquiry { .. }) {
            for a in &mut c.anchors {
                if matches!(self.evidence[a.edge].class, Class::What | Class::How) {
                    a.role = Role::Condition;
                }
            }
        }
        if c.frame.setting() {
            let located = c
                .edges
                .iter()
                .any(|&i| self.evidence[i].class == Class::Place);
            for a in &mut c.anchors {
                a.role = match self.evidence[a.edge].class {
                    Class::Place => Role::Location,
                    Owner | Class::Label | Class::Quoted if located => Role::Associate,
                    Owner | Class::Label | Class::Quoted => Role::Caretaker,
                    Class::Phenomenon => Role::Phenomenon,
                    Class::Natural | Class::Care => Role::Predicate,
                    Class::EventDegree => Role::Degree,
                    Class::TransferCheck => Role::Ending,
                    Noun => Role::Theme,
                    _ => a.role,
                }
            }
        }
        if matches!(c.frame, Frame::Transfer { .. }) {
            c.anchors = self.transfer_anchors(&c.edges);
        }
        if c.reference == Reference::Explicit
            && matches!(
                c.frame,
                Frame::State { .. }
                    | Frame::StateInquiry { .. }
                    | Frame::Reason(Inquiry::Inventory { .. })
                    | Frame::Identity { .. }
                    | Frame::Possession(_)
                    | Frame::Interest { .. }
                    | Frame::Inquiry { .. }
                    | Frame::Event { .. }
                    | Frame::MotionActivity { .. }
            )
            && let Some(a) = c
                .anchors
                .iter_mut()
                .find(|a| !CLAUSE_HEADER.contains(&self.evidence[a.edge].class))
            && matches!(self.evidence[a.edge].class, Class::Label | Class::Quoted)
        {
            a.role = if matches!(c.frame, Frame::State { .. } | Frame::StateInquiry { .. }) {
                Role::Experiencer
            } else {
                Role::Actor
            };
        }
        if let Frame::People(predicate) = &c.frame {
            for anchor in &mut c.anchors {
                if self.evidence[anchor.edge].class == Class::Who {
                    anchor.role = predicate.person_role();
                }
            }
        }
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
        if matches!(
            c.frame,
            Frame::Event {
                argument: Some(Argument::Activity(_)),
                ..
            } | Frame::MotionActivity { .. }
                | Frame::People(Predicate::Preference(Some(Content::Event(
                    _,
                    Some(Argument::Activity(_))
                ))))
        ) {
            // แยก มา ที่เป็น Motion หลักออกจากหลักฐานเวลา มา หรือ มาแล้ว ท้ายกิจกรรม
            let mut after_complement = false;
            for a in &mut c.anchors {
                let word = &self.evidence[a.edge];
                if word.class == Class::Activity {
                    a.role = Role::Argument;
                }
                if matches!(word.class, Class::Activity | Class::Place) {
                    after_complement = true;
                } else if after_complement
                    && c.scope == [Operator::Temporal(Time::Past)]
                    && (word.class == Class::Changed
                        || word.class == Class::Motion && word.concept == "come")
                {
                    a.role = Role::Time;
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

    // เทียบทางต้นฉบับโดยตรงก่อนรวมทางโครงสร้างเดียวกัน ห้ามใช้ความสัมพันธ์ทอดต่อ
    fn decomposition_matches(edges: &[Evidence], event: &Candidate, care: &Candidate) -> bool {
        let (
            Frame::Event {
                actor,
                activity,
                argument: None,
            },
            Frame::Caretaking {
                context: CareContext::Individual(person),
                activity: verb,
                theme,
                quantity: Quantity::Unspecified,
                classifier: None,
            },
        ) = (&event.frame, &care.frame)
        else {
            return false;
        };
        if actor != person
            || event.slot != care.slot
            || event.act != care.act
            || event.ending != care.ending
            || event.scope != care.scope
            || event.reference != Reference::Explicit
            || event.reference != care.reference
            || event.focus_turn != care.focus_turn
            || event.fact_turn != care.fact_turn
            || event.anchors.len() + 1 != care.anchors.len()
        {
            return false;
        }
        let mut split = care.anchors.iter();
        let (mut subject, mut predicate) = (false, false);
        for a in &event.anchors {
            let Some(b) = split.next() else { return false };
            match (a.role, b.role) {
                (Role::Actor, Role::Caretaker) if a.edge == b.edge => subject = true,
                (Role::Predicate, Role::Predicate) if !predicate => {
                    let Some(noun) = split.next().filter(|n| n.role == Role::Theme) else {
                        return false;
                    };
                    let (whole, v, n) = (&edges[a.edge], &edges[b.edge], &edges[noun.edge]);
                    if whole.concept != *activity
                        || whole.care_relation() != Some((verb.as_str(), theme.as_str()))
                        || v.class != Class::Care
                        || v.concept != *verb
                        || n.class != Noun
                        || n.concept != *theme
                        || whole.span.start != v.span.start
                        || v.span.end != n.span.start
                        || whole.span.end != n.span.end
                    {
                        return false;
                    }
                    predicate = true;
                }
                _ if a == b => (),
                _ => return false,
            }
        }
        subject && predicate && split.next().is_none()
    }

    // รวมเฉพาะเมื่อกรอบ เจตนา ขอบเขต และที่มาของตัวอ้างตรงกัน เก็บเส้นทางคำเดิมทุกชุด
    fn group_equivalent(&mut self) -> Result<(), &'static str> {
        let mut groups: Vec<Candidate> = vec![];
        let mut support = Vec::new();
        let mut sources = None;
        'outer: for c in &self.candidates {
            if matches!(
                c.frame,
                Frame::Caretaking {
                    context: CareContext::Individual(_),
                    ..
                }
            ) {
                let events = sources.get_or_insert_with(|| {
                    self.candidates
                        .iter()
                        .filter(|x| matches!(x.frame, Frame::Event { argument: None, .. }))
                        .collect::<Vec<_>>()
                });
                let mut matched = None;
                for &source in events.iter() {
                    self.work.compare(self.limits)?;
                    if Self::decomposition_matches(&self.evidence, source, c)
                        && matched.replace(source).is_some()
                    {
                        // หลายคำรวมอ้างทางเดียวกัน ห้ามใช้ทางนี้เป็นสะพานรวมคำเหล่านั้น
                        matched = None;
                        break;
                    }
                }
                if let Some(source) = matched {
                    let mut reading = c.clone();
                    reading.decision = Decision::Supporting;
                    support.push(Decomposition {
                        compound_edges: source.edges.clone(),
                        reading,
                    });
                    continue 'outer;
                }
            }
            for x in &mut groups {
                self.work.compare(self.limits)?;
                if x.meaning() == c.meaning() {
                    x.alternatives.push(c.edges.clone());
                    continue 'outer;
                }
            }
            groups.push(c.clone());
        }
        if !support.is_empty() {
            self.rules.push("resolve.decomposition");
            self.decompositions = support;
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

// จำแนกโครงที่มีหลักฐานจริงเท่านั้น การสร้าง Inquiry ยังเป็นสิทธิ์ของทางเต็ม
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConceptRelation {
    Definition,
    Taxonomy,
    Unmarked,
}

pub(super) fn concept_relation(kinds: &[Class], ending: Ending) -> Option<ConceptRelation> {
    use Class::{Copula, TopicMarker, What};
    match kinds {
        [Noun, Copula, What] | [Noun, TopicMarker, Copula, What] if !ending.polar => {
            Some(ConceptRelation::Definition)
        }
        [Noun, Copula, Noun] | [Noun, TopicMarker, Copula, Noun] => {
            Some(if ending.explicit_question() {
                ConceptRelation::Taxonomy
            } else {
                ConceptRelation::Unmarked
            })
        }
        _ => None,
    }
}

fn inquiry<'a>(
    kinds: &[Class],
    token: impl Fn(usize) -> &'a Evidence,
    ending: Ending,
) -> Option<(Frame, Act, &'static str)> {
    use Class::{Compare, Copula, Greater, How, List, Pair, Property, What, Which};
    let id = |i| Concept(token(i).concept.clone());
    let owner = || Entity::named(&token(0).concept);
    match concept_relation(kinds, ending) {
        Some(ConceptRelation::Taxonomy) => {
            return Some((
                Frame::Reason(Inquiry::IsA(id(0), id(kinds.len() - 1))),
                Act::AskWhether,
                "knowledge.is_a",
            ));
        }
        Some(ConceptRelation::Definition) => {
            return Some((
                Frame::Reason(Inquiry::Define(id(0))),
                Act::AskInfo,
                "knowledge.inquiry",
            ));
        }
        Some(ConceptRelation::Unmarked) => return None,
        None => {}
    }
    let q = match kinds {
        [
            Class::Why,
            Class::ReasonLink,
            Class::Answer,
            Class::Demonstrative,
        ]
        | [Class::Why, Class::Answer, Class::Demonstrative]
        | [Class::Address, Class::Know, Class::Modal, How]
        | [Class::Know, Class::Modal, How]
        | [Class::Use, Class::Data, What, Class::Answer]
        | [Class::Why, Class::ReasonLink, Copula, Number]
        | [Class::Why, Copula, Number]
            if !ending.polar =>
        {
            if kinds.first() == Some(&Class::Address) && token(2).concept != "can" {
                return None;
            }
            let total = if kinds.last() == Some(&Number) {
                Some(token(kinds.len() - 1).concept.parse().ok()?)
            } else {
                None
            };
            return Some((Frame::Explanation(total), Act::AskInfo, "reason.explain"));
        }
        [Noun, Pair, Noun, Compare] if ending.explicit_question() => {
            return Some((
                Frame::Reason(Inquiry::Compare {
                    left: id(0),
                    right: id(2),
                    common: token(3).concept == "common",
                }),
                Act::AskWhether,
                "knowledge.compare",
            ));
        }
        _ if ending.polar => return None,
        [Noun, Pair, Noun, Compare, How] => Inquiry::Compare {
            left: id(0),
            right: id(2),
            common: token(3).concept == "common",
        },
        [Noun, Class::Feature, How] | [Noun, Class::TopicMarker, Class::Feature, How] => {
            Inquiry::Property(id(0), token(kinds.len() - 2).concept.clone())
        }
        [Noun, Verb, Property, What] | [Noun, Verb, Property, What, List] => {
            Inquiry::Properties(id(0))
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
    fn clause_pair(&mut self, full: &[usize], end: usize) -> Result<(), &'static str> {
        use Class::*;
        let path = &full[..end];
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
            || !self.continuous_path(&full[..mid])
            || !self.continuous_path(&full[mid + 1..])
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
            && let Some(mut right) = self.clause_evidence(&path[mid + 1..], Some(&left))
        {
            let relation = if self.evidence[edge].concept == "contrast" {
                ClauseRelation::Contrast
            } else {
                ClauseRelation::Coordination
            };
            right.connector = Some(edge);
            right.relation = Some(relation.clone());
            right.edges.extend_from_slice(&full[end..]);
            if left.predicate.is_some() && right.predicate.is_some() {
                if self.work.partial >= self.limits.partial {
                    return Err("limit.partial");
                }
                self.work.partial += 1;
                self.charge_candidate(1)?;
                let mut anchors = vec![];
                for part in [&left, &right] {
                    anchors.extend(part.edges.iter().map(|&i| Anchor {
                        edge: i,
                        role: anchors::role(self.evidence[i].class, part.domain == Domain::State),
                    }));
                }
                self.partials.push(PartialReading {
                    domain: left.domain,
                    anchors,
                    missing: if right.actor.is_none() {
                        vec![Role::Experiencer]
                    } else {
                        vec![]
                    },
                    unexplained: vec![],
                    blocked: vec![
                        Blocked::Intent,
                        Blocked::FactWrite,
                        Blocked::CorrectionFocus,
                    ],
                    request: Request::Review(relation),
                });
            }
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
                if !quantity_classifier_compatible(noun, words[2]) {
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
            // ยืมเฉพาะตำแหน่งประธานในการอ่านโครงสร้าง ไม่โอนตัวบุคคลหรือขั้ว
            [Class::Time, ..]
                if prior.is_some_and(|p| p.domain == Domain::State)
                    && !classes.contains(&Owner) =>
            {
                let position = prior?
                    .edges
                    .iter()
                    .map(|&i| &self.evidence[i])
                    .find(|w| w.class == Owner)?;
                let c = Clause::read_with_actor(&words, Some(position))?;
                if !matches!(c.core,[w] if w.class==State) {
                    return None;
                }
                scope = c.scope;
                c.core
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
            [Transitive, Object]
                if matches!(Slot::ObjectOf(body[0]).bind(body[1]), Binding::Object(_)) =>
            {
                Domain::Event
            }
            [State] => Domain::State,
            [_] if scope.last() == Some(&super::Operator::Prefer)
                && matches!(Slot::Content.bind(body[0]), Binding::Item(_)) =>
            {
                Domain::Interest
            }
            [Reply, Activity | Object | Noun] if body[0].concept == "cancel" => Domain::Event,
            _ => return None,
        };
        let ops = match scope.as_slice() {
            [super::Operator::Temporal(_), rest @ ..] => rest,
            rest => rest,
        };
        let predicate = if matches!(domain, Domain::State | Domain::Interest)
            || (domain == Domain::Event && ops.last() == Some(&super::Operator::Prefer))
        {
            Some(scoped_predicate(ops, body)?)
        } else {
            None
        };
        Some(ClauseEvidence {
            connector: None,
            predicate,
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

impl Turn {
    // ทางภาคแสดงต้องแทนขอบผู้รับได้พอดี โดยคงประธาน กริยา สิ่งของ และส่วนท้ายชุดเดิม
    fn check_party_predicates(&mut self, paths: &[Vec<usize>]) -> Result<(), &'static str> {
        for candidate in &self.candidates {
            let Some(at) = candidate
                .anchors
                .iter()
                .position(|a| a.role == Role::Recipient)
            else {
                continue;
            };
            let edges = &candidate.edges;
            if at < 2
                || self.evidence[edges[at - 1]].class != Noun
                || self.evidence[edges[at - 2]].class != Class::Transfer
                || self.evidence[edges[at]].class == Class::Quoted
            {
                continue;
            }
            let name = &self.evidence[edges[at]].span;
            for path in paths {
                self.work.compare(self.limits)?;
                let Some(middle) = path
                    .strip_prefix(&edges[..at])
                    .and_then(|p| p.strip_suffix(&edges[at + 1..]))
                else {
                    continue;
                };
                let (Some(&first), Some(&last)) = (middle.first(), middle.last()) else {
                    continue;
                };
                if self.evidence[first].span.start != name.start
                    || self.evidence[last].span.end != name.end
                {
                    continue;
                }
                let words: Vec<_> = middle.iter().map(|&i| &self.evidence[i]).collect();
                let subject = edges[at - 1];
                let Some(Clause {
                    mut scope, core, ..
                }) = Clause::read_with_actor(&words, Some(&self.evidence[subject]))
                else {
                    continue;
                };
                // ประธานย่อยมีขอบแล้ว ไม่เปิดเงื่อนไขใหม่กลางช่องชื่อ
                if scope.contains(&Operator::Conditional) {
                    continue;
                }
                let core = predicate_aspect(core, &mut scope);
                let core = predicate_suffix(core, &mut scope);
                let serial = core.len() > 1
                    && core.iter().all(|w| w.class == Class::Activity)
                    && !scope.iter().any(|o| matches!(o, Operator::Intensity(_)));
                if serial
                    || care_arguments(core, &scope).is_some()
                    || matches!(
                        scoped_content(core, &scope),
                        Ok(Some(
                            ScopedContent::Motion(..) | ScopedContent::Simple(Content::Event(..))
                        ))
                    )
                {
                    self.predicate_readings.push(PredicateReading {
                        subject,
                        edges: middle.to_vec(),
                        scope,
                    });
                    self.clarification_sources
                        .record(ClarificationSource::TransferRecipient);
                    if !self.rules.contains(&"context.label_force") {
                        self.rules.push("context.label_force");
                        self.issues.push(ReferenceIssue::CompetingIntent);
                    }
                }
            }
        }
        Ok(())
    }

    fn transfer_anchors(&self, path: &[usize]) -> Vec<Anchor> {
        let incoming = path.iter().any(|&i| {
            self.evidence[i].class == Class::Transfer
                && self.evidence[i].compatibility.as_deref() == Some("transfer_in")
        });
        let mut after = false;
        path.iter()
            .map(|&edge| {
                let role = match self.evidence[edge].class {
                    Class::TransferCheck => Role::Ending,
                    Class::Transfer => {
                        after = true;
                        Role::Predicate
                    }
                    Class::Owner | Class::Quoted | Class::Label => {
                        if incoming == after {
                            Role::Giver
                        } else {
                            Role::Recipient
                        }
                    }
                    Class::Noun => Role::Theme,
                    Class::Motion | Class::PartyMarker => Role::Argument,
                    class => anchors::role(class, false),
                };
                Anchor { edge, role }
            })
            .collect()
    }

    fn missing_transfer(&mut self, path: &[usize], role: Role) -> Result<(), &'static str> {
        self.charge_candidate(1)?;
        self.partials.push(PartialReading {
            domain: Domain::Event,
            anchors: self.transfer_anchors(path),
            missing: vec![role],
            unexplained: vec![],
            blocked: vec![
                Blocked::Intent,
                Blocked::FactWrite,
                Blocked::CorrectionFocus,
            ],
            request: Request::Supply(role),
        });
        Ok(())
    }

    fn bind_participant(
        &mut self,
        s: &Session,
        edge: usize,
        role: Role,
    ) -> Result<Option<Entity>, &'static str> {
        if self.evidence[edge].class == Owner {
            Ok(self
                .owner_available(s, edge, false)?
                .then(|| Entity::named(&self.evidence[edge].concept)))
        } else {
            self.resolve_identity_for_role(s, None, edge, role)
        }
    }
    fn transfer(
        &mut self,
        s: &Session,
        clause: Clause<'_>,
        ending: Ending,
        path: &[usize],
    ) -> Result<(), &'static str> {
        use Operator::*;
        let Clause { actor, scope, core } = clause;
        let ops = scope.strip_prefix(&[Conditional]).unwrap_or(&scope);
        let ops = match ops {
            [Temporal(_), rest @ ..] => rest,
            _ => ops,
        };
        if !matches!(
            ops,
            [] | [Prospective | Negate | Desire | Intend | Possible]
                | [Prospective | Desire | Possible, Negate]
                | [Intend | Possible, Prospective]
        ) {
            return Ok(());
        }
        let verb = core[0];
        let incoming = verb.compatibility.as_deref() == Some("transfer_in");
        let mut rest = &core[1..];
        let theme = if let [n, tail @ ..] = rest
            && n.class == Noun
        {
            rest = tail;
            Some(*n)
        } else {
            None
        };
        if theme.is_some()
            && (rest.is_empty()
                || matches!(rest,[n,u] if n.class==Number && u.class==Class::Classifier))
        {
            return self.missing_transfer(
                path,
                if incoming {
                    Role::Giver
                } else {
                    Role::Recipient
                },
            );
        }

        if let [marker, tail @ ..] = rest
            && marker.class == Class::PartyMarker
        {
            if marker.compatibility.as_deref()
                != Some(if incoming {
                    "transfer_from"
                } else {
                    "transfer_to"
                })
            {
                return Ok(());
            }
            rest = tail;
        } else if incoming {
            return Ok(());
        }
        let [party, tail @ ..] = rest else {
            return Ok(());
        };
        rest = match tail {
            [m, tail @ ..] if !incoming && m.class == Class::Motion && m.concept == "go" => tail,
            _ => tail,
        };
        let (quantity, classifier) = match rest {
            [] => (Quantity::Unspecified, None),
            [n, u] if n.class == Number && u.class == Class::Classifier => {
                if theme.is_some_and(|w| w.compatibility.as_ref() != Some(&u.concept)) {
                    self.rules.push("classifier.incompatible");
                    return Ok(());
                }
                (
                    Quantity::Exact(n.concept.parse().unwrap()),
                    Some(Classifier(u.concept.clone())),
                )
            }
            _ => return Ok(()),
        };
        if ![actor, *party]
            .iter()
            .all(|w| matches!(w.class, Owner | Class::Label | Class::Quoted))
        {
            return Ok(());
        }
        // ตรวจทั้งสองช่องแม้ช่องแรกยังคลุมเครือ ไม่จับคู่ทุกบุคคลข้ามชุด
        let mut bind = |w: &Evidence, role: Role| -> Result<_, &'static str> {
            let edge = *path
                .iter()
                .find(|&&i| self.evidence[i].span == w.span)
                .unwrap();
            let start = BindingStart::new(self);
            let person = self.bind_participant(s, edge, role)?;
            let rejected = (person.is_none() && start.contested(self, edge)).then_some(edge);
            Ok((person, rejected))
        };
        let (subject, actor_conflict) = bind(actor, Role::Actor)?;
        let (other, party_conflict) = bind(
            party,
            if incoming {
                Role::Giver
            } else {
                Role::Recipient
            },
        )?;
        if theme.is_some()
            && (subject.is_some() || actor_conflict.is_some())
            && (other.is_some() || party_conflict.is_some())
            && let Some(edge) = actor_conflict.or(party_conflict)
        {
            self.clarification_sources.full_referent = Some(edge);
        }
        let (Some(subject), Some(other)) = (subject, other) else {
            return Ok(());
        };
        let Some(noun) = theme else {
            return self.missing_transfer(path, Role::Theme);
        };
        let (giver, recipient) = if incoming {
            (other, subject)
        } else {
            (subject, other)
        };
        self.statement(
            Frame::Transfer {
                predicate: verb.concept.clone(),
                giver,
                recipient,
                theme: noun.concept.clone(),
                quantity,
                classifier,
            },
            scope,
            ending,
            path,
            "event.transfer",
        )
    }
}

impl Turn {
    // อ่านส่วนอ้างสถานที่จากทางเต็มเท่านั้น ใช้ขอบปรากฏการณ์เป็นหัวโดยไม่สร้าง Entity แทนฝน
    fn setting(
        &mut self,
        s: &Session,
        words: &[&Evidence],
        ending: Ending,
        path: &[usize],
    ) -> Result<(), &'static str> {
        use Operator::*;
        let Some((scope, time, body)) = Clause::header(words) else {
            return Ok(());
        };
        let (place, person, tail) = match body {
            [p, w, rest @ ..] if p.class == Class::Place => (Some(*p), Some(*w), rest),
            [w, rest @ ..] if w.class != Class::Phenomenon => (None, Some(*w), rest),
            _ => (None, None, body),
        };
        if person.is_some_and(|w| !matches!(w.class, Owner | Class::Label | Class::Quoted)) {
            return Ok(());
        }
        let (head, rest) = match tail {
            [w, rest @ ..]
                if w.class == Class::Phenomenon && (person.is_none() || place.is_some()) =>
            {
                (*w, rest)
            }
            _ => match person {
                Some(w) => (w, tail),
                None => return Ok(()),
            },
        };
        if rest.iter().any(|w| w.class == Class::Feel) {
            return Ok(());
        }
        let Some(Clause {
            mut scope, core, ..
        }) = Clause::predicate(head, scope, time, rest)
        else {
            return Ok(());
        };
        let core = predicate_suffix(predicate_aspect(core, &mut scope), &mut scope);
        if scope.iter().any(|o| {
            !matches!(
                o,
                Temporal(_) | Negate | Conditional | Possible | Prospective | Intensity(_)
            )
        }) || scope.contains(&Conditional) && ending.explicit_question()
        {
            return Ok(());
        }
        // ตรวจชนิดและช่องที่เหลือก่อนค้นชื่อ เพื่อไม่ให้ทางที่ประกอบไม่ได้คัดค้านทางอื่น
        let mut bind = |role| -> Result<Option<Entity>, &'static str> {
            let Some(w) = person else { return Ok(None) };
            let edge = path
                .iter()
                .copied()
                .find(|&i| self.evidence[i].span == w.span)
                .unwrap();
            let start = BindingStart::new(self);
            let person = self.bind_participant(s, edge, role)?;
            if person.is_none() && start.contested(self, edge) {
                self.clarification_sources.full_referent = Some(edge);
            }
            Ok(person)
        };
        let location = |p: &Evidence, associate| Location {
            place: p.concept.clone(),
            associate,
        };
        let (frame, rule) = match core {
            [v] if head.class == Class::Phenomenon
                && v.class == Class::Natural
                && head.compatibility == v.compatibility =>
            {
                if place.is_none()
                    && ending.explicit_question()
                    && (scope.contains(&Temporal(Time::Future)) || scope.contains(&Prospective))
                {
                    return Ok(());
                }
                let location = if let Some(p) = place {
                    let Some(w) = bind(Role::Associate)? else {
                        return Ok(());
                    };
                    Some(location(p, w))
                } else {
                    None
                };
                (
                    Frame::NaturalEvent {
                        location,
                        phenomenon: head.concept.clone(),
                        predicate: v.concept.clone(),
                    },
                    "event.natural",
                )
            }
            [v] if head.class != Class::Phenomenon
                && v.class == Class::State
                && v.compatibility.as_deref() == Some("ambient") =>
            {
                let Some(p) = place else { return Ok(()) };
                let Some(w) = bind(Role::Associate)? else {
                    return Ok(());
                };
                (
                    Frame::EnvironmentalState {
                        location: location(p, w),
                        condition: v.concept.clone(),
                    },
                    "state.environment",
                )
            }
            [v, item, ..] if head.class != Class::Phenomenon && v.class == Class::Care => {
                let Some((quantity, classifier)) = care_arguments(core, &scope) else {
                    return Ok(());
                };
                let context = if let Some(p) = place {
                    if p.compatibility.as_deref() != Some("household") {
                        return Ok(());
                    }
                    let Some(w) = bind(Role::Associate)? else {
                        return Ok(());
                    };
                    CareContext::Household(location(p, w))
                } else {
                    let Some(w) = bind(Role::Caretaker)? else {
                        return Ok(());
                    };
                    CareContext::Individual(w)
                };
                (
                    Frame::Caretaking {
                        context,
                        activity: v.concept.clone(),
                        theme: item.concept.clone(),
                        quantity,
                        classifier,
                    },
                    "activity.care",
                )
            }
            _ => return Ok(()),
        };
        self.statement(frame, scope, ending, path, rule)
    }
}

// ตรวจชนิดกรรมและหน่วยเหมือนกันทั้งกรอบหลักและภาคแสดงที่แข่งขันกับชื่อ
fn care_arguments(
    core: &[&Evidence],
    scope: &[Operator],
) -> Option<(Quantity, Option<Classifier>)> {
    let [v, item, tail @ ..] = core else {
        return None;
    };
    if v.class != Class::Care
        || item.class != Noun
        || v.compatibility.as_deref()?.strip_prefix("care_")? != item.compatibility.as_deref()?
        || scope.iter().any(|o| matches!(o, Operator::Intensity(_)))
    {
        return None;
    }
    match tail {
        [] => Some((Quantity::Unspecified, None)),
        [n, u]
            if n.class == Number
                && u.class == Class::Classifier
                && quantity_classifier_compatible(item, u) =>
        {
            Some((
                Quantity::Exact(n.concept.parse().ok()?),
                Some(Classifier(u.concept.clone())),
            ))
        }
        _ => None,
    }
}

#[cfg(test)]
mod decomposition_tests {
    use super::*;

    #[test]
    fn grouping_is_independent_of_candidate_order() {
        let e = Engine::default();
        let s = Session::default();
        for reverse in [false, true] {
            let mut t = e
                .clone()
                .with_work_limits(2048, 256, 0)
                .analyze(&s, "ผมเลี้ยงสัตว์");
            assert_eq!(t.candidates.len(), 2);
            assert_eq!(t.status, Status::Incomplete);
            if reverse {
                t.candidates.reverse()
            }
            t.limits.grouping = 1;
            t.group_equivalent().unwrap();
            assert_eq!(t.work.grouping, 1);
            assert_eq!(t.candidates.len(), 1);
            assert_eq!(t.decompositions.len(), 1);
            assert!(matches!(t.candidates[0].frame, Frame::Event { .. }));
            assert_eq!(t.candidates[0].edges, t.decompositions[0].compound_edges);
            assert!(!t.decompositions[0].reading.writes());
        }
    }

    #[test]
    fn incompatible_readings_stay_separate_before_selection() {
        let e = Engine::default().with_work_limits(2048, 256, 0);
        for fault in 0..13 {
            let mut t = e.analyze(&Session::default(), "มาลีเลี้ยงสัตว์");
            let c = t
                .candidates
                .iter_mut()
                .find(|c| matches!(c.frame, Frame::Caretaking { .. }))
                .unwrap();
            let Frame::Caretaking {
                context,
                activity,
                theme,
                quantity,
                classifier,
            } = &mut c.frame
            else {
                panic!()
            };
            match fault {
                0 => *context = CareContext::Individual(Entity::Speaker),
                1 => *context = CareContext::Individual(Entity::Related("friend".into(), 1)),
                2 => *activity = "foster".into(),
                3 => *theme = "cat".into(),
                4 => *quantity = Quantity::Exact(0),
                5 => *classifier = Some(Classifier("animal".into())),
                6 => c.scope.push(Operator::Negate),
                7 => c.scope.push(Operator::Temporal(Time::Past)),
                8 => c.scope.push(Operator::Intensity(Degree::High)),
                9 => c.scope.push(Operator::Prospective),
                10 => c.act = Act::AskWhether,
                11 => c.anchors[0].role = Role::Associate,
                _ => t.evidence[c.edges[2]].span.start += 1,
            }
            t.limits.grouping = 8;
            t.group_equivalent().unwrap();
            assert_eq!(t.candidates.len(), 2, "{fault}");
            assert!(t.decompositions.is_empty());
        }
    }

    #[test]
    fn relation_replay_rejects_changed_source_or_support() {
        let e = Engine::default();
        for fault in 0..13 {
            let mut s = Session::default();
            let mut t = e.analyze(&s, "ผมไม่เลี้ยงสัตว์");
            let (plan, delta) = prepare(&t, &s);
            t.plan = plan;
            let c = t.chosen.as_mut().unwrap();
            let r = &mut t.decompositions[0].reading;
            let Frame::Caretaking {
                context,
                activity,
                theme,
                quantity,
                ..
            } = &mut r.frame
            else {
                panic!()
            };
            match fault {
                0 => t.evidence[c.edges[2]].compatibility = Some("care:raise:cat".into()),
                1 => *context = CareContext::Individual(Entity::Person("malee".into())),
                2 => *theme = "cat".into(),
                3 => *quantity = Quantity::Exact(3),
                4 => *activity = "foster".into(),
                5 => r.scope.clear(),
                6 => r.act = Act::AskWhether,
                7 => t.evidence[r.edges[3]].span.end -= 1,
                8 => r.anchors[0].role = Role::Actor,
                9 => r.decision = Decision::Selected,
                10 => t.decompositions.clear(),
                11 => t.decompositions[0]
                    .compound_edges
                    .pop()
                    .map(|_| ())
                    .unwrap(),
                _ => {
                    let Frame::Event { actor, .. } = &mut c.frame else {
                        panic!()
                    };
                    *actor = Entity::Person("malee".into());
                    t.candidates[0] = c.clone();
                }
            }
            assert_eq!(e.finish(&mut s, t, delta).plan, Plan::Retry, "{fault}");
            assert_eq!(s.revision(), 0);
            assert!(s.memory().next().is_none());
        }
    }

    #[test]
    fn commit_replays_relation_and_requires_original_authority() {
        let e = Engine::default();
        for fault in 0..8 {
            let mut s = Session::default();
            let t = e.analyze(&s, "ผมเลี้ยงสัตว์");
            let mut p = prepare(&t, &s).1;
            drop(t);
            let path = p.source.as_mut().unwrap();
            let selection = Arc::get_mut(&mut path.selection).unwrap();
            let group = selection.group.as_mut().unwrap();
            let Change::Semantic(c) = &mut p.change else {
                panic!()
            };
            match fault {
                0 => group.support[0].reading.scope.push(Operator::Negate),
                1 => group.edges[c.edges[1]].compatibility = None,
                2 => path.words[1].span.start += 1,
                3 => c.act = Act::AskWhether,
                4 => **c = group.support[0].reading.clone(),
                5 => group.engine.limits.grouping = 0,
                6 => s.reset(),
                _ => {
                    e.turn(&mut s, "ขอบคุณ");
                }
            }
            assert!(s.validate(p).is_none(), "{fault}");
            assert_eq!(s.revision(), 0);
        }
    }
}

#[cfg(test)]
mod ssc_composition_tests {
    use super::*;

    fn evidence(class: Class, concept: &str, compatibility: Option<&str>) -> Evidence {
        Evidence {
            transformation: Transformation::Direct,
            span: 0..concept.len(),
            surface: concept.into(),
            class,
            concept: concept.into(),
            compatibility: compatibility.map(str::to_owned),
        }
    }

    #[test]
    fn quantity_classifier_uses_item_type_compatibility() {
        let item = evidence(Class::Noun, "หนังสือ", Some("เล่ม"));
        let good = evidence(Class::Classifier, "เล่ม", None);
        let bad = evidence(Class::Classifier, "ตัว", None);
        assert!(quantity_classifier_compatible(&item, &good));
        assert!(!quantity_classifier_compatible(&item, &bad));
    }
}

#[cfg(test)]
mod state_inquiry_tests {
    use super::*;
    #[test]
    fn fc2_snapshot_and_alternatives() {
        let e = Engine::with_resources("ใด how how -\nใด what what -").unwrap();
        let mut s = Session::default();
        e.turn(&mut s, "ผมเหนื่อย");
        let people = s.people.clone();
        let mut t = e.analyze(&s, "ผมรู้สึกใด");
        let c = t.chosen.clone().unwrap();
        assert_eq!(c.alternatives.len(), 1);
        let capture = || SelectedPath::capture(&t).unwrap();
        assert!(capture().matches_candidate(&s, &c, false));
        assert!(!capture().matches_candidate(&Session::default(), &c, false));
        let mut changed = c.clone();
        changed.frame = Frame::StateInquiry {
            experiencer: Entity::Person("malee".into()),
        };
        assert!(!capture().matches_candidate(&s, &changed, false));
        let path = capture();
        t.candidates[0].alternatives.clear();
        t.chosen.as_mut().unwrap().alternatives.clear();
        assert!(SelectedPath::capture(&t).is_none());
        e.turn(&mut s, "ผมรู้สึกใด");
        assert_eq!(s.people, people);
        assert!(!path.matches_candidate(&s, &c, false));
    }

    #[test]
    fn s1_snapshot_and_read_only_path() {
        let e = Engine::default();
        let mut s = Session::default();
        e.turn(&mut s, "เพื่อนผมชื่อ«กานต์»");
        e.turn(&mut s, "กานต์ร้อนมาก");
        e.turn(&mut s, "กานต์มีหมาห้าตัว");
        for raw in ["กานต์รู้สึกอย่างไร", "กานต์มีสัตว์รวมกี่ตัว", "«กานต์»มีสัตว์อะไรบ้าง"]
        {
            let mut t = e.analyze(&s, raw);
            let (_, delta) = prepare(&t, &s);
            assert!(matches!(delta.change, Change::Clear));
            let c = t.chosen.clone().unwrap();
            let role = if matches!(c.frame, Frame::StateInquiry { .. }) {
                Role::Experiencer
            } else {
                Role::Actor
            };
            assert!(
                c.anchors
                    .iter()
                    .any(|a| a.edge == c.edges[0] && a.role == role)
            );
            let capture = || SelectedPath::capture(&t).unwrap();
            assert!(capture().matches_candidate(&s, &c, false), "{raw} {c:?}");
            assert!(!capture().matches_candidate(&Session::default(), &c, false));
            let mut path = capture();
            path.words[0].span.end -= 1;
            assert!(!path.matches_candidate(&s, &c, false));
            let mut changed = c.clone();
            match &mut changed.frame {
                Frame::StateInquiry { experiencer: who }
                | Frame::Reason(Inquiry::Inventory { owner: who, .. }) => *who = Entity::Speaker,
                _ => unreachable!(),
            }
            assert!(!capture().matches_candidate(&s, &changed, false));
            t.identity_readings[0].person = Entity::Speaker;
            assert!(SelectedPath::capture(&t).is_none());
        }
    }

    #[test]
    fn qa01_replay_and_provenance() {
        let e = Engine::default();
        let mut s = Session::default();
        for x in [
            "มาลีชื่อ«มาลี»",
            "มาลีเปลี่ยนชื่อเป็น«ฟ้า»",
            "เพื่อนผมชื่อ«เมื่อวานมาลี»",
            "«เมื่อวานมาลี»เหนื่อยมาก",
        ] {
            e.turn(&mut s, x);
        }
        // ไม่มีผู้ใช้ชื่อเดิม ทาง Owner ที่ไม่มี Reading ไม่คัดค้านชื่อเต็ม
        let raw = "เมื่อวานมาลีรู้สึกอย่างไร";
        let t = e.analyze(&s, raw);
        let c = t.chosen.as_ref().unwrap();
        assert!(t.clarification_sources.producers.is_empty());
        assert!(
            SelectedPath::capture(&t)
                .unwrap()
                .matches_candidate(&s, c, false)
        );
        let path = SelectedPath::capture(&t).unwrap();
        assert!(path.selection.group.is_some());
        e.turn(&mut s, "เพื่อนผมชื่อ«มาลี»");
        assert!(!path.matches_candidate(&s, c, false));
        let blocked = e.analyze(&s, raw);
        assert_eq!(
            blocked.clarification_sources.producers,
            [ClarificationSource::OwnerConflict]
        );
        assert_eq!(blocked.clarification_cause(), ClarificationCause::Referent);
        assert!(SelectedPath::capture(&blocked).is_none());
        // เวลาอนาคตอยู่นอกกรอบคำถามนี้ จึงไม่คัดค้านชื่อเต็ม
        e.turn(&mut s, "เพื่อนผมชื่อ«พรุ่งนี้มาลี»");
        let t = e.analyze(&s, "พรุ่งนี้มาลีรู้สึกอย่างไร");
        assert!(matches!(
            t.chosen.unwrap().frame,
            Frame::StateInquiry {
                experiencer: Entity::Related(_, 6)
            }
        ));
        assert!(t.predicate_readings.is_empty());
    }
}

#[cfg(test)]
pub(super) mod o1;

#[cfg(test)]
mod boundary_tests {
    use super::*;
    #[test]
    fn coverage_does_not_authorize_a_disconnected_replay() {
        let e = Engine::default().with_production_semantics();
        let s = Session::default();
        let t = e.analyze(&s, "ผมอ่าน หนังสือ");
        let c = t.chosen.clone().unwrap();
        let mut path = SelectedPath::capture(&t).unwrap();
        drop(t);
        // เปลี่ยนเพียงช่องว่างหนึ่งไบต์ให้เป็น LF โดยคงหลักฐานและตำแหน่งเดิม
        let raw = &mut Arc::get_mut(&mut path.selection).unwrap().raw;
        let start = raw.find(' ').unwrap();
        raw.replace_range(start..start + 1, "\n");
        assert!(path.covers_input());
        assert!(!path.matches_candidate(&s, &c, false));
    }
}

#[cfg(test)]
mod cu1c_p3;

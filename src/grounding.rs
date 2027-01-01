use super::*;

const MAX_PEOPLE: usize = 32;

// ทางอ่านที่มีหลักฐานครบแต่ใช้เติมบุคคลไม่ได้ ไม่ให้อำนาจเขียนผ่าน Candidate
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReferentIntent {
    Affirm,
    Deny,
    Withdraw,
    Question,
    Conditional,
    Correction,
    SpecifyRole,
    Uncertain,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReferentReading {
    pub intent: ReferentIntent,
    pub edges: Vec<usize>,
    pub ending: Ending,
    pub ending_edges: Vec<usize>,
    // ขอบตัวดำเนินการที่กำกับส่วนที่เหลือของชื่อเปล่าในทางอ่านนี้
    pub marker: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Clarification {
    Experiencer,
    CountTarget,
    Name,
    Person,
    Object,
    Destination,
    PreferenceAct,
    PreferenceItem,
    DisputedCount,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pending {
    identity: Arc<()>,
    pub kind: Clarification,
    count_target: Option<Roles>,
    pub raw: String,
    pub words: Vec<Evidence>,
    pub competitor: Option<Entity>,
    pub choices: Vec<(Entity, String)>,
    pub revision: u64,
    pub created: u64,
    pub question: String,
}

impl Evidence {
    // ใช้กฎเดียวกันทั้งคำอิสระและตัวดำเนินการที่มีส่วนของชื่ออยู่ในขอบเขต
    fn referent_force(&self, initial: bool, terminal: bool) -> Option<ReferentIntent> {
        use Class::*;
        use ReferentIntent as Intent;
        match (self.class, self.concept.as_str()) {
            (Particle | Question, _) if terminal => {
                let tail = Ending::read(&[self.class], |_| self).1;
                tail.asks_or_confirms().then_some(Intent::Question)
            }
            (Caution, "possible") if terminal => Some(Intent::Uncertain),
            (Uncertainty, "unknown") if initial => Some(Intent::Uncertain),
            (How | Which | Who | What | Query, _) if terminal => Some(Intent::Question),
            (Why, _) if initial => Some(Intent::Question),
            (Condition, _) if initial => Some(Intent::Conditional),
            (Correction, _) if initial => Some(Intent::Correction),
            (Negation, _) | (Reply, "no") if initial || terminal => Some(Intent::Deny),
            (Reply, "cancel") if initial || terminal => Some(Intent::Withdraw),
            (Reply, "yes") if initial && terminal => Some(Intent::Affirm),
            _ => None,
        }
    }
}

impl Session {
    pub fn pending(&self) -> Option<&Pending> {
        self.discourse.pending.as_ref()
    }
}
// อ่านจาก session ครั้งเดียวต่อรอบ ไม่ใช้ชุดที่กรองสิทธิ์มาสร้างขอบชื่อ
#[derive(Default, Debug)]
pub(super) struct IdentityContext {
    loaded: bool,
    names: Vec<(Entity, String)>,
    reported: BTreeSet<Entity>,
}

impl Clarification {
    fn permits_person(&self, person: &Entity) -> bool {
        match person {
            Entity::Related(_, id) => *id > 0 && matches!(self, Self::Person | Self::Experiencer),
            Entity::Person(_) | Entity::Speaker => *self == Self::Experiencer,
        }
    }
}

impl Session {
    // ใช้เกณฑ์ตัดชื่อเดิมและชื่อที่โต้แย้งร่วมกันทั้งก่อนเลือกและก่อนแสดงผล
    pub(super) fn excluded_owner_label(
        &self,
        person: &Entity,
        label: &str,
    ) -> Option<&'static str> {
        let entry = self.facts.get(&Key::Semantic(
            person.clone(),
            Predicate::Identity,
            Time::Present,
        ))?;
        let Value::Report(Report {
            datum: Datum::Label(current),
            status,
            ..
        }) = &entry.current
        else {
            return None;
        };
        if current == label && matches!(status, UseStatus::Disputed(_)) {
            return Some("context.disputed_name");
        }
        if current != label
            && matches!(&entry.previous,Some(Value::Report(Report{datum:Datum::Label(old),..})) if old==label)
        {
            return Some("context.previous_name");
        }
        None
    }
}

impl IdentityContext {
    // ผู้เรียกตรวจรายงานชื่อปัจจุบันแล้ว ที่นี่ตรวจเฉพาะชื่อซ้ำในชุดที่ค้นครบ
    pub(super) fn unique_label(&self, person: &Entity, label: &str) -> Option<bool> {
        self.loaded
            .then(|| !self.names.iter().any(|(p, n)| p != person && n == label))
    }

    fn choices(&self, kind: &Clarification) -> Vec<(Entity, String)> {
        self.names
            .iter()
            .filter(|(who, _)| kind.permits_person(who))
            .cloned()
            .collect()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdentityReading {
    pub edge: usize,
    pub person: Entity,
    pub authorized: bool,
}

// ผูกสิทธิ์กับหลักฐานของชื่อที่ส่งจริง ไม่ใช้ประโยคที่เก็บไว้แสดงผลเป็นรหัสยืนยัน
#[derive(Debug)]
pub(super) struct NameOffer {
    raw: String,
    words: Vec<Evidence>,
    competitor: Option<Entity>,
}
impl NameOffer {
    fn matches(&self, p: &Pending) -> bool {
        p.kind == Clarification::Name
            && self.raw == p.raw
            && self.words == p.words
            && self.competitor == p.competitor
    }
    fn question(words: &[Evidence]) -> String {
        let who = if words[0].class == Class::Relation {
            format!("{}ของคุณ", words[0].surface)
        } else {
            "คุณ".into()
        };
        format!("{who}ชื่อ{}ใช่ไหมครับ", words.last().unwrap().surface)
    }
}
impl Pending {
    fn name_frame(&self) -> Frame {
        let first = &self.words[0];
        Frame::Identity {
            actor: if first.class == Class::Relation {
                Entity::Related(first.concept.clone(), 0)
            } else {
                Entity::named(&first.concept)
            },
            label: Some(self.words.last().unwrap().surface.clone()),
            former: false,
        }
    }

    pub(super) fn asks_person(&self) -> bool {
        matches!(
            self.kind,
            Clarification::Person | Clarification::Experiencer
        )
    }

    pub(super) fn live(&self, s: &Session) -> bool {
        (match &s.discourse.published_name {
            Some(offer) => offer.matches(self),
            None => self.kind != Clarification::Name,
        }) && Arc::ptr_eq(&self.identity, &s.identity)
            && self.revision == s.revision
            && self.created == s.discourse.turn
            && self.words.iter().all(|w| {
                self.raw.get(w.span.clone()) == Some(&w.surface)
                    && (w.class != Class::Label || w.concept == w.surface)
            })
    }
}
impl Turn {
    // ใช้เฉพาะทางอ่านที่เดินถึงท้ายข้อความ เก็บเส้นทางคู่แข่งไว้จน resolve เสร็จ
    pub(super) fn offer(
        &mut self,
        path: &[usize],
        kinds: &[Class],
        ending: Ending,
    ) -> Result<(), &'static str> {
        use Clarification as Q;
        use Class::*;
        if ending.explicit_question() {
            return Ok(());
        }
        let token = |i: usize| &self.evidence[path[i]];
        let kind = match kinds {
            [State, Degree]
            | [Class::Time, State, Degree]
            | [Negation, State, Degree]
            | [Class::Time, Negation, State, Degree]
                if !path[..kinds.len()].iter().any(|&i| {
                    let w = &self.evidence[i];
                    w.class == Class::Time && w.concept == "future"
                        || w.class == Negation && w.concept != "not"
                }) =>
            {
                Q::Experiencer
            }
            [Correction, Number, Class::Classifier] => Q::CountTarget,
            [Owner, Name | Rename, Label] | [Owner, Name, Link, Label]
                if token(0).concept == "speaker" =>
            {
                Q::Name
            }
            [Relation, Owner, Name, Label] | [Relation, Possessive, Owner, Name, Label]
                if token(kinds.len() - 3).concept == "speaker" =>
            {
                Q::Name
            }
            [Pronoun, Class::Operator, Object | Noun] if token(1).concept == "prefer" => Q::Person,
            [Owner, Class::Operator] if token(1).concept == "prefer" => Q::PreferenceItem,
            [Owner, Transitive] => Q::Object,
            [Owner, Motion] => Q::Destination,
            [Owner, Class::Operator, Object | Noun]
                if token(1).concept == "prefer"
                    && ending.confirmation == Confirmation::Possible =>
            {
                Q::PreferenceAct
            }
            [
                Owner | Label | Quoted,
                Negation,
                Verb,
                Noun,
                Number,
                Class::Classifier,
            ]
            | [Owner | Label | Quoted, Verb, Noun] => Q::DisputedCount,
            _ => return Ok(()),
        };
        if kind != Q::PreferenceAct && ending.confirmation != Confirmation::None {
            return Ok(());
        }
        if self.offers.len() >= 16 {
            return Err("limit.offers");
        }
        self.offers.push((kind, path[..kinds.len()].to_vec()));
        Ok(())
    }
    pub(super) fn referent_edge(&mut self, s: &Session) -> Result<(), &'static str> {
        let pending = s.pending().filter(|p| p.asks_person() && p.live(s));
        let first = self.input.len() - self.input.trim_start().len();
        // เพิ่มเฉพาะตำแหน่งประธานที่ Clause อ่านได้ หรือคำตอบหลัง Refer
        let motion_place = self.evidence.iter().any(|w| w.class == Class::Place)
            && self.evidence.iter().any(|w| w.class == Class::Activity);
        let mut predicate_start = 0;
        // ใช้รอบตรวจขอบเดิม เก็บทุกตำแหน่งหลังคำเรียกที่เริ่ม RAW
        let mut addresses = BTreeSet::new();
        let mut refer_starts = BTreeSet::new();
        for i in 0..self.evidence.len() {
            let e = &self.evidence[i];
            if e.span.start == first && s.pending().is_some() {
                if e.class == Class::Address && e.concept == "assistant" {
                    addresses
                        .insert(self.input.len() - self.input[e.span.end..].trim_start().len());
                    self.scan_step()?;
                } else if pending.is_some() && e.class == Class::Refer {
                    refer_starts
                        .insert(self.input.len() - self.input[e.span.end..].trim_start().len());
                    self.scan_step()?;
                }
            }
            let e = &self.evidence[i];
            if matches!(
                e.class,
                Class::State
                    | Class::Feel
                    | Class::Verb
                    | Class::Care
                    | Class::Natural
                    | Class::Phenomenon
            ) || motion_place && e.class == Class::Motion
                || e.class == Class::Operator && e.concept == "prefer"
            {
                predicate_start = e.span.start;
            }
        }
        // Social บนขอบใดก็ได้เพียงเปิดทางให้ตรวจ ไม่ใช้ขอบข้ามทางสร้างความหมาย
        let mut after_refer = BTreeSet::new();
        let mut existing_labels = BTreeSet::new();
        if !addresses.is_empty() {
            for i in 0..self.evidence.len() {
                self.scan_step()?;
                let e = &self.evidence[i];
                if e.class == Class::Label {
                    existing_labels.insert((e.span.start, e.span.end));
                }
                if !addresses.contains(&e.span.start) {
                    continue;
                }
                if interpret::pilot_head(e) {
                    self.clarification_sources.pending_contact_possible = true;
                }
                if pending.is_some() && e.class == Class::Refer {
                    after_refer
                        .insert(self.input.len() - self.input[e.span.end..].trim_start().len());
                }
            }
        }
        let transfer = self
            .evidence
            .iter()
            .any(|w| w.class == Class::Transfer && !self.input[w.span.end..].trim().is_empty());
        // ที่นี่ต้องสร้างขอบเพิ่มเฉพาะชื่อเปล่า ส่วน Owner ในตำแหน่งอื่น
        // จะขอชุดชื่อเดียวกันเมื่อทราบบทบาท แม้ไม่มีขอบ Label ที่ต้องเพิ่ม
        if !transfer
            && pending.is_none()
            && (predicate_start <= first
                || self.evidence.iter().any(|e| {
                    e.span.start == first
                        && (matches!(e.class, Class::Who | Class::Pronoun)
                            || e.class == Class::Owner && e.concept == "speaker")
                        && e.span.end <= predicate_start
                        && self.input[e.span.end..predicate_start].trim().is_empty()
                }))
        {
            return Ok(());
        }
        let mut starts = self.actor_starts(first)?;
        if predicate_start > first {
            let mut related = Vec::new();
            for i in 0..self.evidence.len() {
                let w = &self.evidence[i];
                if w.class == Class::Place
                    && starts.contains(&w.span.start)
                    && w.span.end < predicate_start
                {
                    let end = w.span.end;
                    self.scan_step()?;
                    related.push(self.input.len() - self.input[end..].trim_start().len());
                }
            }
            starts.extend(related);
        }
        if transfer {
            // ตำแหน่งฝ่ายที่สองหลังคำกริยา สิ่งของ หรือคำชี้ฝ่าย ให้ทางเต็มตรวจลำดับอีกครั้ง
            for i in 0..self.evidence.len() {
                let w = &self.evidence[i];
                if matches!(w.class, Class::Transfer | Class::Noun | Class::PartyMarker) {
                    let end = w.span.end;
                    self.scan_step()?;
                    starts.insert(self.input.len() - self.input[end..].trim_start().len());
                }
            }
        }
        // Refer เดิมรับชื่อโดยตรง ส่วนตำแหน่งหลังคำเรียกใช้คัดค้านเท่านั้น
        starts.extend(refer_starts);
        let context = self.identity_context(s)?;
        if pending.is_some_and(|p| context.choices(&p.kind) != p.choices) {
            return Err("context.changed_choices");
        }
        let mut rivals = addresses;
        if !self.clarification_sources.pending_contact_possible || context.names.is_empty() {
            rivals.clear();
        } else {
            rivals.extend(after_refer);
        }
        let mut spans = BTreeSet::new();
        for &start in starts.union(&rivals) {
            for (_, label) in &context.names {
                self.memory_step()?;
                if (transfer || pending.is_some() || start + label.len() <= predicate_start)
                    && !label.is_empty()
                    && label.trim() == label
                    && self.input[start..].starts_with(label)
                    && label
                        .chars()
                        .all(|c| c == ' ' || c.is_ascii_alphabetic() || matches!(c, 'ก'..='๎'))
                {
                    let span = (start, start + label.len());
                    if !starts.contains(&start) {
                        // ขอบเดิมที่ open_slots สร้างไว้ต้องคงสิทธิ์เดิมทุกทาง
                        if existing_labels.contains(&span) {
                            continue;
                        }
                        self.clarification_sources.answer_labels.insert(span);
                    }
                    spans.insert(span);
                }
            }
        }
        self.identity_context = context;
        for (start, end) in spans {
            // เก็บขอบชื่อที่มีรายงานไว้คู่กับคำซ้อน ให้ทางอ่านเต็มตัดสินบทบาท
            self.scan_step()?;
            if self.evidence.len() >= self.edge_budget {
                return Err("limit.edges");
            }
            let raw = &self.input[start..end];
            self.evidence.push(Evidence {
                class: Class::Label,
                span: start..end,
                surface: raw.into(),
                concept: raw.into(),
                compatibility: None,
                transformation: Transformation::Direct,
            });
        }
        self.evidence.sort_by_key(|e| e.span.start);
        Ok(())
    }
    fn identity_context(&mut self, s: &Session) -> Result<IdentityContext, &'static str> {
        let mut context = IdentityContext {
            loaded: true,
            ..IdentityContext::default()
        };
        for (key, entry) in s.memory() {
            self.memory_step()?;
            match (key, &entry.current) {
                (Key::Semantic(person, predicate, time), Value::Report(report))
                    if report.source == Source::UserReported
                        && report.turn > 0
                        && report.turn <= s.discourse.turn
                        && report.status == UseStatus::Usable
                        && *time == Time::Present =>
                {
                    if let (Predicate::Identity, Datum::Label(name)) = (predicate, &report.datum) {
                        if context.names.len() >= MAX_PEOPLE {
                            return Err("limit.people");
                        }
                        context.names.push((person.clone(), name.clone()));
                    }
                    if matches!(person, Entity::Person(_)) {
                        context.reported.insert(person.clone());
                    }
                }
                (Key::Count(roles), Value::Count(fact))
                    if matches!(roles.owner, Entity::Person(_))
                        && fact.source == Source::UserReported
                        && fact.turn > 0
                        && fact.turn <= s.discourse.turn
                        && fact.status == CountStatus::Usable =>
                {
                    context.reported.insert(roles.owner.clone());
                }
                _ => {}
            }
        }
        Ok(context)
    }

    // Search ส่งทางอ่านที่ครอบคลุม RAW แล้วเท่านั้น ใช้ Ending เดียวกับการประกอบ Candidate
    fn referent_intent(
        &self,
        p: &Pending,
        path: &[usize],
        body: &[Class],
        ending: Ending,
    ) -> Option<ReferentIntent> {
        use Class::*;
        use ReferentIntent as Intent;
        let core = body.strip_prefix(&[Refer]).unwrap_or(body);
        let first = || &self.evidence[path[body.len() - core.len()]];
        let question = ending.asks_or_confirms();
        match core {
            [] if question && body.is_empty() => Some(Intent::Question),
            [Owner | Label | Quoted | Pronoun | Relation | Address | Reply] if question => {
                Some(Intent::Question)
            }
            // ผู้พูดโดยตรงใน Experiencer มี Candidate ของตนเองอยู่แล้ว
            [Owner]
                if first().concept == "speaker"
                    && (p.kind == Clarification::Person || core.len() != body.len()) =>
            {
                Some(Intent::SpecifyRole)
            }
            [Pronoun | Address | Relation]
            | [Relation, Owner | Pronoun]
            | [Relation, Possessive, Owner | Pronoun] => Some(Intent::SpecifyRole),
            [_] => first().referent_force(true, true),
            [Condition | Negation | Correction | Uncertainty, ..] => {
                first().referent_force(true, false)
            }
            [Owner | Label | Quoted | Pronoun | Relation | Address, _] => {
                self.evidence[path[body.len() - 1]].referent_force(false, true)
            }
            _ => None,
        }
    }

    // ตรวจเฉพาะขอบชื่อจากทางอ่านที่เดินถึงท้ายข้อความแล้ว
    fn check_referent_force(
        &mut self,
        path: &[usize],
        body_len: usize,
        ending: Ending,
        trace: &mut AnswerTrace,
    ) -> Result<(), &'static str> {
        let word = &self.evidence[path[body_len - 1]];
        if word.class == Class::Quoted {
            return Ok(());
        }
        let span = word.span.clone();
        // เก็บดัชนีคำท้ายทั้งภายในและภายนอกป้าย ใช้ Ending ตรวจทุกทางก่อนต่อขอบย้อนกลับ
        let outside = path[body_len..].to_vec();
        let mut tails = BTreeMap::from([(span.end, vec![(outside.clone(), ending)])]);
        for i in (0..self.evidence.len()).rev() {
            self.scan_step()?;
            let e = &self.evidence[i];
            if e.span.start < span.start || e.span.end > span.end {
                continue;
            }
            if e.span.start == span.start {
                if e.span.end < span.end
                    && let Some(intent) = e.referent_force(true, false)
                {
                    trace.intents.push(ReferentReading {
                        intent,
                        edges: path.to_vec(),
                        ending,
                        ending_edges: outside.clone(),
                        marker: Some(i),
                    });
                }
                continue;
            }
            let Some(suffixes) = tails.get(&e.span.end).cloned() else {
                continue;
            };
            for (mut edges, mut tail) in suffixes {
                self.scan_step()?;
                let e = &self.evidence[i];
                if matches!(e.class, Class::Particle | Class::Question) {
                    edges.insert(0, i);
                    let kinds: Vec<_> = edges
                        .iter()
                        .map(|&edge| self.evidence[edge].class)
                        .collect();
                    let (rest, parsed) = Ending::read(&kinds, |j| &self.evidence[edges[j]]);
                    if rest != 0 {
                        continue;
                    }
                    tail = parsed;
                    if e.class == Class::Particle {
                        let start = self.input[..e.span.start].trim_end().len();
                        tails.entry(start).or_default().push((edges.clone(), tail));
                    }
                }
                if let Some(intent) = e.referent_force(false, true) {
                    trace.intents.push(ReferentReading {
                        intent,
                        edges: path.to_vec(),
                        ending: tail,
                        ending_edges: edges,
                        marker: Some(i),
                    });
                }
            }
        }
        Ok(())
    }
    // Owner ผ่าน owner_available ใน compose อีกครั้งก่อนรับ Candidate
    // ป้ายที่ทับ Owner เต็มช่วงต้องไม่สร้างทางเลี่ยงการตรวจเจ้าของเดิม
    pub(super) fn query_person(
        &mut self,
        s: &Session,
        edge: usize,
    ) -> Result<Option<Entity>, &'static str> {
        let word = &self.evidence[edge];
        match word.class {
            Class::Owner => Ok(Some(Entity::named(&word.concept))),
            Class::Label
                if self
                    .evidence
                    .iter()
                    .any(|w| w.class == Class::Owner && w.span == word.span) =>
            {
                Ok(None)
            }
            Class::Label | Class::Quoted => self.resolve_identity(s, None, edge),
            _ => Ok(None),
        }
    }
    // ตรวจหลักฐานของ Owner ที่รับบทบุคคลในกรอบหรือคำถามค้าง
    // รหัสของทางอ่านต้องไม่ถูกเปลี่ยนเป็นคนอื่นเพราะตัวเลือกที่เหลือมีเพียงคนเดียว
    pub(super) fn owner_available(
        &mut self,
        s: &Session,
        edge: usize,
        count_owner: bool,
    ) -> Result<bool, &'static str> {
        let mut trace = AnswerTrace::default();
        let result = self.read_owner(s, edge, count_owner, &mut trace);
        trace.publish(self);
        result
    }

    fn read_owner(
        &mut self,
        s: &Session,
        edge: usize,
        count_owner: bool,
        trace: &mut AnswerTrace,
    ) -> Result<bool, &'static str> {
        let owner = &self.evidence[edge];
        if owner.concept == "speaker" {
            return Ok(true);
        }
        let person = Entity::named(&owner.concept);
        let before = trace.identities.len();
        let resolved = self.read_identity(s, None, edge, Role::Actor, trace)?;
        let readings = &mut trace.identities[before..];
        for reading in readings.iter_mut() {
            reading.authorized = reading.person == person;
        }
        // R3 คงเจ้าของจากคลังเฉพาะเมื่อค้นครบแล้วไม่มีตัวตนมาคัดค้าน
        if count_owner {
            if readings.is_empty() {
                return Ok(true);
            }
            // ชื่อปัจจุบันชี้คนละคนกับเจ้าของในกรอบ ห้ามโอนสิทธิ์ให้ฝ่ายใด
            if matches!(readings, [reading] if !reading.authorized) {
                trace.sources.push(ClarificationSource::OwnerConflict);
                trace.issues.push(ReferenceIssue::CompetingActors);
            }
        }
        Ok(resolved == Some(person))
    }
    // ขอบป้ายบอกเพียงข้อความที่จะค้น ตัวตนต้องตรงกับบทบาทและข้อเสนอเดิม
    pub(super) fn resolve_identity(
        &mut self,
        s: &Session,
        kind: Option<&Clarification>,
        edge: usize,
    ) -> Result<Option<Entity>, &'static str> {
        self.resolve_identity_for_role(s, kind, edge, Role::Actor)
    }
    pub(super) fn resolve_identity_for_role(
        &mut self,
        s: &Session,
        kind: Option<&Clarification>,
        edge: usize,
        role: Role,
    ) -> Result<Option<Entity>, &'static str> {
        let mut trace = AnswerTrace::default();
        let result = self.read_identity(s, kind, edge, role, &mut trace);
        trace.publish(self);
        result
    }

    fn read_identity(
        &mut self,
        s: &Session,
        kind: Option<&Clarification>,
        edge: usize,
        role: Role,
        trace: &mut AnswerTrace,
    ) -> Result<Option<Entity>, &'static str> {
        if !self.identity_context.loaded {
            self.identity_context = self.identity_context(s)?;
        }
        let word = &self.evidence[edge];
        // รูปสรรพนามตรงทั้งช่วงอ่านตามบทบาท การใช้เป็นชื่อให้กำกับขอบ
        if kind.is_none()
            && word.class == Class::Label
            && self.evidence.iter().any(|other| {
                other.span == word.span
                    && (matches!(other.class, Class::Pronoun | Class::Who)
                        || other.class == Class::Owner && other.concept == "speaker")
            })
        {
            return Ok(None);
        }
        // ป้ายเปล่าที่ทับบทบาทหรือเจตนาให้ขอขอบชื่อชัดเจนก่อน
        if kind.is_none()
            && word.class == Class::Label
            && self.evidence.iter().any(|other| {
                other.span.start == word.span.start
                    && other.span.end <= word.span.end
                    // ตรวจการปฏิเสธในชื่อผู้รับด้วยภาคแสดงเต็มก่อนเลือก
                    && !(role == Role::Recipient && other.class == Class::Negation)
                    && (other
                        .referent_force(true, other.span.end == word.span.end)
                        .is_some()
                        || matches!(
                            other.class,
                            Class::Address | Class::Pronoun | Class::Who | Class::Reply
                        )
                        || other.class == Class::Owner && other.concept == "speaker")
            })
        {
            trace.sources.push(ClarificationSource::LabelIntent);
            trace.rules.push("context.label_force");
            trace.issues.push(ReferenceIssue::CompetingIntent);
            // เก็บข้อคัดค้านไว้ แต่ให้ทางผู้รับตรวจภาคแสดงที่กินขอบเดียวกันด้วย
            if role != Role::Recipient {
                return Ok(None);
            }
        }
        let speaker = word.class == Class::Owner && word.concept == "speaker";
        let label = if word.class == Class::Owner {
            word.surface.clone()
        } else {
            word.concept.clone()
        };
        let lex = self.lex.clone();
        let owners = lex.exact_owners(&label, self)?;
        let mut people = BTreeSet::new();
        if speaker {
            if owners.contains(&"speaker") {
                people.insert(Entity::Speaker);
            }
        } else {
            for id in owners {
                if id == "speaker" {
                    continue;
                }
                let person = Entity::named(id);
                self.memory_step()?;
                if let Some(reason) = s.excluded_owner_label(&person, &label) {
                    trace.rules.push(reason);
                    continue;
                }
                // เขา อ้างบุคคลในบทสนทนา รหัสในคลังลำพังไม่ยืนยันว่าบุคคลนั้นอยู่ในเรื่อง
                if kind != Some(&Clarification::Person)
                    || self.identity_context.reported.contains(&person)
                {
                    people.insert(person);
                }
            }
            for i in 0..self.identity_context.names.len() {
                self.memory_step()?;
                let (person, name) = &self.identity_context.names[i];
                if *name == label {
                    people.insert(person.clone());
                }
            }
        }
        if people.len() > MAX_PEOPLE {
            return Err("limit.people");
        }
        for person in &people {
            trace.identities.push(IdentityReading {
                edge,
                person: person.clone(),
                authorized: kind.is_none_or(|k| k.permits_person(person)),
            });
        }
        if people.len() > 1 {
            trace.issues.push(ReferenceIssue::CompetingActors);
            trace.sources.push(ClarificationSource::SameName);
            trace.rules.push("context.same_name");
            return Ok(None);
        }
        if let Some(person) = people.pop_first() {
            if kind.is_none_or(|k| k.permits_person(&person)) {
                return Ok(Some(person));
            }
            trace.rules.push("context.outside_scope");
        } else {
            trace.rules.push("context.unknown_person");
        }
        Ok(None)
    }
    pub(super) fn validate_name_prompt(&mut self, s: &Session) -> bool {
        let prompt = self.plan == Plan::Prompt(Clarification::Name);
        let Some(offer) = &self.name_offer else {
            return !prompt
                && !self
                    .pending
                    .as_ref()
                    .is_some_and(|p| p.kind == Clarification::Name);
        };
        let (Some(p), [c]) = (&mut self.pending, self.candidates.as_slice()) else {
            return false;
        };
        if !prompt
            || !offer.matches(p)
            || p.raw != self.input
            || !Arc::ptr_eq(&p.identity, &s.identity)
            || p.revision != s.revision
            || p.created != s.discourse.turn.saturating_add(1)
            || self.status != Status::Partial
            || self.chosen.is_some()
            || c.act != Act::Assert
            || c.decision != Decision::RejectedUngrounded
            || c.slot_grounded()
            || !c.scope.is_empty()
            || c.frame != p.name_frame()
            || !c
                .edges
                .iter()
                .take(p.words.len())
                .map(|&i| self.evidence.get(i))
                .eq(p.words.iter().map(Some))
        {
            return false;
        }
        p.question = display_response(NameOffer::question(&p.words));
        true
    }
    pub(super) fn pending_question(&mut self, s: &Session) -> Result<(), &'static str> {
        use Clarification::*;
        // การแก้จำนวนต้องอ้างขอบของกรอบที่เลือกจริงเท่านั้น
        // ทางชื่อซ้ำที่ไม่ได้สร้างกรอบไม่ให้สิทธิ์ และไม่ขวางคำถามของทางที่เลือก
        let mut offers = self.offers.iter().filter(|(kind, path)| {
            *kind != DisputedCount
                || self
                    .chosen
                    .as_ref()
                    .is_some_and(|c| c.frame.possession().is_some() && c.edges.starts_with(path))
        });
        let Some((kind, path)) = offers.next() else {
            return Ok(());
        };
        if offers.any(|(k, p)| k != kind || p != path) {
            return Ok(());
        };
        let kind = kind.clone();
        let words: Vec<_> = path.iter().map(|&i| self.evidence[i].clone()).collect();
        let last = words.last().unwrap();
        let mut choices = vec![];
        let missing_experiencer = self.status == Status::Partial
            && self.partials.iter().all(|p| {
                p.domain == Domain::State
                    && p.missing == [Role::Experiencer]
                    && p.unexplained.is_empty()
            });
        let missing_target = self.chosen.is_none()
            && self.candidates.is_empty()
            && matches!(
                self.issues.as_slice(),
                [ReferenceIssue::MissingFocus | ReferenceIssue::WrongClassifier]
            );
        let question = match kind {
            Experiencer if missing_experiencer => {
                choices = self.identity_context(s)?.choices(&kind);
                let description = words.iter().map(|w| w.surface.as_str()).collect::<String>();
                format!("ใครที่{description}ครับ")
            }
            CountTarget if missing_target => {
                "หมายถึงสิ่งของใดของใครครับ หากต้องการแก้จำนวน กรุณาบอกเจ้าของ สิ่งของ และจำนวนใหม่พร้อมลักษณนามในประโยคเดียว".into()
            }
            Name if self.status == Status::Partial
                && self.rules.contains(&"slot.unverified")
                && !self.evidence.iter().any(|w| {
                    w.span.start >= last.span.start
                        && w.span.start < last.span.end
                        && matches!(
                            w.class,
                            Class::QuestionObject | Class::Answer | Class::Caution
                                | Class::Reply
                                | Class::Question
                                | Class::Negation
                                | Class::Number
                                | Class::Query
                                | Class::Time
                                | Class::What
                                | Class::Who
                        )
                }) =>
            {
                self.name_offer = Some(NameOffer {
                    raw: self.input.clone(),
                    words: words.clone(),
                    competitor: match &s.discourse.topic {
                        Some(Topic {
                            key: Key::Semantic(person @ Entity::Related(..), _, _),
                            ..
                        }) => Some(person.clone()),
                        _ => None,
                    },
                });
                NameOffer::question(&words)
            }
            Person
                if self.chosen.is_none()
                    && self.candidates.is_empty()
                    && self.issues.contains(&ReferenceIssue::CompetingActors) =>
            {
                choices = self.identity_context(s)?.choices(&kind);
                if choices.is_empty() {
                    self.rules.push("context.no_people");
                    return Ok(());
                }
                format!("หมายถึงใครที่ชอบ{}ครับ", last.surface)
            }
            PreferenceItem
                if self.status == Status::Partial
                    && self.partials.len() == 1
                    && self.partials[0].unexplained.is_empty() =>
            {
                format!(
                    "{}ชอบอะไรครับ",
                    if words[0].concept == "speaker" {
                        "คุณ"
                    } else {
                        &words[0].surface
                    }
                )
            }
            Object | Destination
                if self.status == Status::Partial
                    && self.partials.len() == 1
                    && self.partials[0].unexplained.is_empty() =>
            {
                let what = if kind == Object {
                    "อะไร"
                } else {
                    "ที่ไหน"
                };
                format!(
                    "{}{}{}ครับ",
                    if words[0].concept == "speaker" {
                        "คุณ"
                    } else {
                        &words[0].surface
                    },
                    last.surface,
                    what
                )
            }
            PreferenceAct
                if self.status == Status::Ambiguous
                    && self.candidates.len() == 2
                    && self.candidates[0].frame == self.candidates[1].frame
                    && self.candidates[0].act != self.candidates[1].act =>
            {
                format!(
                    "กำลังบอกว่า{}ชอบ{} ใช่ไหมครับ",
                    if words[0].concept == "speaker" {
                        "คุณ"
                    } else {
                        &words[0].surface
                    },
                    last.surface
                )
            }
            DisputedCount if self.chosen.is_some() && prepare(self, s).0 == Plan::Dispute => {
                let noun = words.iter().find(|w| w.class == Class::Noun).unwrap();
                format!(
                    "จำนวน{}ของ{}ยังไม่ชัดเจน กรุณาระบุจำนวนพร้อมลักษณนามอีกครั้งครับ",
                    noun.surface,
                    if words[0].class == Class::Owner && words[0].concept == "speaker" {
                        display_name("คุณ")
                    } else if words[0].class==Class::Quoted {
                        bounded_name(&words[0].concept,true)
                    } else {
                        display_name(&words[0].surface)
                    }
                )
            }
            _ => return Ok(()),
        };
        self.pending = Some(Pending {
            count_target: self
                .chosen
                .as_ref()
                .filter(|_| kind == DisputedCount)
                .and_then(|c| c.frame.possession())
                .map(|f| f.roles.clone()),
            identity: s.identity.clone(),
            raw: self.input.clone(),
            words,
            competitor: self
                .name_offer
                .as_ref()
                .and_then(|offer| offer.competitor.clone()),
            choices,
            created: s.discourse.turn.saturating_add(1),
            revision: s.revision.saturating_add(u64::from(kind == DisputedCount)),
            kind,
            question: display_response(question),
        });
        Ok(())
    }
}

// ผลอ่านทางเดียว ก่อนตัดสินว่าจะเผยแพร่ใน Turn หรือเก็บเป็นหลักฐานคัดค้าน
#[derive(Debug, Default)]
pub(super) struct AnswerTrace {
    intents: Vec<ReferentReading>,
    identities: Vec<IdentityReading>,
    issues: Vec<ReferenceIssue>,
    sources: Vec<ClarificationSource>,
    rules: Vec<&'static str>,
}
impl AnswerTrace {
    fn publish(self, t: &mut Turn) {
        t.referent_intents.extend(self.intents);
        t.identity_readings.extend(self.identities);
        t.issues.extend(self.issues);
        for source in self.sources {
            t.clarification_sources.record(source);
        }
        t.rules.extend(self.rules);
    }
    pub(super) fn objects(&self) -> bool {
        !self.issues.is_empty()
    }
}

#[derive(Debug)]
pub(super) struct AnswerMeaning {
    pub frame: Frame,
    pub act: Act,
    pub scope: Vec<Operator>,
    pub focus: u64,
}
#[derive(Debug)]
pub(super) enum AnswerReading {
    Unsupported,
    Unresolved,
    Resolved(AnswerMeaning),
}

impl Turn {
    // ขอบคำตอบอยู่ในรอบปัจจุบันเท่านั้น กรอบเดิมอ่านจากหลักฐานของคำถามที่เผยแพร่
    pub(super) fn answer(
        &mut self,
        s: &Session,
        path: &[usize],
        body: &[Class],
        ending: Ending,
    ) -> Result<bool, &'static str> {
        let mut trace = AnswerTrace::default();
        let result = self.read_answer(s, path, body, ending, &mut trace);
        // เก็บดัชนีจากการอ่านคำตอบเต็มที่ระบุตัวได้หรือมีคู่แข่งชื่อจริง
        // ทางคัดค้านหลัง Address ไม่ผ่านจุดเผยแพร่นี้
        if s.pending().is_some_and(Pending::asks_person)
            && (matches!(result, Ok(AnswerReading::Resolved(_)))
                || trace.sources.contains(&ClarificationSource::SameName))
            && let Some(reading) = trace.identities.first()
        {
            self.clarification_sources.full_referent = Some(reading.edge);
        } else if trace.sources.contains(&ClarificationSource::PersonQuestion)
            && let Some(question) = trace.intents.first()
        {
            // ใช้ขอบชื่อของคำถามจากทางเดียวกัน ไม่อนุมานจากชนิดคำลงท้าย
            self.clarification_sources.full_referent = question.edges.get(body.len() - 1).copied();
        }
        trace.publish(self);
        let answer = match result? {
            AnswerReading::Unsupported => return Ok(false),
            AnswerReading::Unresolved => return Ok(true),
            AnswerReading::Resolved(answer) => answer,
        };
        self.finish_candidate(Candidate {
            slot: None,
            anchors: vec![],
            ending,
            rules: vec!["context.answer"],
            decision: Decision::RejectedIncomplete,
            focus_turn: Some(answer.focus),
            fact_turn: None,
            frame: answer.frame,
            reference: Reference::Answer,
            scope: answer.scope,
            act: answer.act,
            edges: path.into(),
            alternatives: vec![],
        })?;
        Ok(true)
    }

    pub(super) fn read_answer(
        &mut self,
        s: &Session,
        path: &[usize],
        body: &[Class],
        ending: Ending,
        trace: &mut AnswerTrace,
    ) -> Result<AnswerReading, &'static str> {
        use Clarification::*;
        let Some(p) = &s.discourse.pending else {
            return Ok(AnswerReading::Unsupported);
        };
        if !p.live(s) {
            return Ok(AnswerReading::Unsupported);
        }
        if p.asks_person()
            && let Some(intent) = self.referent_intent(p, path, body, ending)
        {
            trace.intents.push(ReferentReading {
                intent,
                edges: path.to_vec(),
                ending,
                ending_edges: path[body.len()..].to_vec(),
                marker: None,
            });
        }
        if body.is_empty() {
            return Ok(AnswerReading::Unsupported);
        }
        if ending.asks_or_confirms() {
            // คำถามกำกับชื่อขอให้เริ่มรายงานใหม่ได้แม้ไม่มี Candidate ที่เขียนได้
            if p.asks_person()
                && matches!(
                    body,
                    [Class::Owner | Class::Label | Class::Quoted]
                        | [Class::Refer, Class::Label | Class::Quoted]
                )
            {
                trace.sources.push(ClarificationSource::PersonQuestion);
                trace.rules.push("context.person_question");
                trace.issues.push(ReferenceIssue::CompetingIntent);
            }
            return Ok(AnswerReading::Unsupported);
        }
        let w = &p.words;
        let first = &w[0];
        let last = w.last().unwrap();
        let actor = Entity::named(&first.concept);
        let reply = self.evidence[path[0]].clone();
        let yes = body == [Class::Reply] && reply.concept == "yes";
        let mut scope = vec![];
        let frame = match p.kind {
            CountTarget
                if matches!(
                    body,
                    [Class::Refer, Class::Noun, Class::Possessive, Class::Owner]
                        | [Class::Noun, Class::Possessive, Class::Owner]
                ) =>
            {
                let end = body.len();
                Frame::Target(Roles {
                    owner: Entity::named(&self.evidence[path[end - 1]].concept),
                    item: self.evidence[path[end - 3]].concept.clone(),
                })
            }
            _ if body == [Class::Reply] && matches!(reply.concept.as_str(), "no" | "cancel") => {
                Frame::Contact
            }
            Name if yes => p.name_frame(),
            PreferenceItem if matches!(body, [Class::Object | Class::Noun]) => Frame::Interest {
                actor,
                item: reply.concept.clone(),
            },
            PreferenceItem if body == [Class::Activity] => Frame::Event {
                actor,
                activity: reply.concept.clone(),
                argument: None,
            },
            PreferenceAct if yes => Frame::Interest {
                actor,
                item: last.concept.clone(),
            },
            Person | Experiencer
                if matches!(
                    body,
                    [Class::Label | Class::Quoted | Class::Owner]
                        | [Class::Refer, Class::Label | Class::Quoted | Class::Owner]
                ) && !(self.evidence[path[body.len() - 1]].class == Class::Owner
                    && self.evidence[path[body.len() - 1]].concept == "speaker"
                    && (p.kind == Person || body.len() > 1)) =>
            {
                let word = self.evidence[path[body.len() - 1]].clone();
                self.check_referent_force(path, body.len(), ending, trace)?;
                let Some(actor) = self.read_identity(
                    s,
                    Some(&p.kind),
                    path[body.len() - 1],
                    Role::Referent,
                    trace,
                )?
                else {
                    return Ok(AnswerReading::Unresolved);
                };
                if p.kind == Experiencer {
                    let Some((frame, ops)) = interpret::completed_state(actor, &word, w) else {
                        return Ok(AnswerReading::Unsupported);
                    };
                    scope = ops;
                    frame
                } else {
                    Frame::Interest {
                        actor,
                        item: last.concept.clone(),
                    }
                }
            }
            Object if body == [Class::Object] && reply.compatibility == last.compatibility => {
                Frame::Event {
                    actor,
                    activity: last.concept.clone(),
                    argument: Some(Argument::Object(reply.concept.clone())),
                }
            }
            Destination if body == [Class::Place] => Frame::Event {
                actor,
                activity: last.concept.clone(),
                argument: Some(Argument::Destination(reply.concept.clone())),
            },
            DisputedCount if body == [Class::Number, Class::Classifier] => {
                let noun = w.iter().find(|v| v.class == Class::Noun).unwrap();
                self.memory_step()?;
                let unit = &self.evidence[path[1]].concept;
                // ใช้กุญแจที่ผูกตอนถามเท่านั้น ชื่อใน RAW ไม่ใช่รหัสบุคคล
                let Some(roles) = &p.count_target else {
                    return Ok(AnswerReading::Unsupported);
                };
                if noun.compatibility.as_ref() != Some(unit)
                    || roles.item != noun.concept
                    || !s.count(roles).is_some_and(|f| {
                        f.classifier.0 == *unit
                            && matches!(f.status, CountStatus::Disputed{turn,..} if turn==p.created)
                    })
                {
                    return Ok(AnswerReading::Unsupported);
                }
                Frame::Possession(Possession {
                    roles: roles.clone(),
                    quantity: Quantity::Exact(reply.concept.parse().unwrap()),
                    classifier: Classifier(unit.clone()),
                })
            }
            _ => return Ok(AnswerReading::Unsupported),
        };
        let act = if matches!(frame, Frame::Target(_)) {
            Act::Specify
        } else if frame == Frame::Contact {
            Act::Acknowledge
        } else {
            Act::Assert
        };
        if act == Act::Assert && matches!(p.kind, PreferenceAct | Person | PreferenceItem) {
            scope = vec![Operator::Prefer];
        }
        Ok(AnswerReading::Resolved(AnswerMeaning {
            frame,
            act,
            scope,
            focus: p.created,
        }))
    }

    // Target ผ่านการตรวจเจ้าของใน compose หลังสร้าง Candidate ฝั่ง Bare เท่านั้น
    pub(super) fn read_answer_rival(
        &mut self,
        s: &Session,
        path: &[usize],
        body: &[Class],
        ending: Ending,
        trace: &mut AnswerTrace,
    ) -> Result<AnswerReading, &'static str> {
        let result = self.read_answer(s, path, body, ending, trace)?;
        if matches!(&result, AnswerReading::Resolved(a) if matches!(a.frame, Frame::Target(_)))
            && !self.read_owner(s, path[body.len() - 1], true, trace)?
        {
            return Ok(AnswerReading::Unresolved);
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cross_frame_selected_owner_requires_live_evidence() {
        let e = Engine::default();
        let mut s = Session::default();
        e.turn(&mut s, "เพื่อนผมชื่อ«หยก»");
        for raw in ["หยกมีหมาสองตัว", "«หยก»มีหมาสองตัว", "«หยก»ชื่อ«รุ้ง»"]
        {
            let proposal = || prepare(&e.analyze(&s, raw), &s).1;
            assert!(Session::default().validate(proposal()).is_none());
            assert!(s.validate(proposal()).is_some());
            for defect in 0..4 {
                let mut t = e.analyze(&s, raw);
                let edge = t.identity_readings[0].edge;
                match defect {
                    0 => t.identity_readings.clear(),
                    1 => t.identity_readings[0].person = Entity::Speaker,
                    2 => t.evidence[edge].span.start += 1,
                    _ => t.chosen.as_mut().unwrap().anchors[0].role = Role::Argument,
                }
                assert!(s.validate(prepare(&t, &s).1).is_none(), "{raw} {defect}");
            }
        }
        let p = prepare(&e.analyze(&s, "หยกมีหมาสองตัว"), &s).1;
        e.turn(&mut s, "สวัสดี");
        assert_eq!(s.revision(), 1);
        assert!(s.validate(p).is_none());
    }

    #[test]
    fn authority_validation_rebuilds_competing_names_from_snapshot() {
        let e = Engine::default();
        let mut s = Session::default();
        e.turn(&mut s, "มาลีชื่อ«ต้น»");
        e.turn(&mut s, "เพื่อนผมชื่อ«มาลี»");
        let key = Key::Semantic(
            Entity::Related("friend".into(), 2),
            Predicate::Identity,
            Time::Present,
        );
        for raw in ["มาลีชื่อ«เมฆ»", "มาลีไม่ได้ชื่อ«ต้น»", "จำชื่อมาลีได้ไหม", "มาลีอ่านนิยาย"]
        {
            // จำลองการค้นที่พลาดชื่อคู่แข่งโดยคง session และเลขรุ่นเดิม
            let entry = s.facts.remove(&key).unwrap();
            let p = prepare(&e.analyze(&s, raw), &s).1;
            assert!(matches!(
                p.change,
                Change::Semantic(_) | Change::DenyName(_)
            ));
            s.facts.insert(key.clone(), entry);
            assert!(s.validate(p).is_none(), "{raw}");
        }
        assert_eq!(s.revision(), 2);
    }

    #[test]
    fn authority_selected_owner_requires_intact_readings() {
        let e = Engine::default();
        let mut s = Session::default();
        for raw in ["มาลีชื่อ«เมฆ»", "ชื่อของมาลีคืออะไร"]
        {
            for defect in 0..4 {
                let mut t = e.analyze(&s, raw);
                assert_eq!(t.identity_readings.len(), 1);
                match defect {
                    0 => t.identity_readings.clear(),
                    1 => t.identity_readings[0].authorized = false,
                    2 => t.identity_readings[0].person = Entity::Speaker,
                    _ => t.identity_readings[0].edge += 1,
                }
                assert!(s.validate(prepare(&t, &s).1).is_none(), "{raw} {defect}");
            }
        }
    }

    #[test]
    fn grounded_source_rechecks_selected_path_and_refer_answer() {
        let e = Engine::default();
        for (setup, raw) in [("เพื่อนผมชื่อ«หยก»", "หยกชอบชา"), ("เหนื่อยมาก", "หมายถึงมาลีครับ")]
        {
            let mut s = Session::default();
            let mut other = Session::default();
            e.turn(&mut s, setup);
            e.turn(&mut other, setup);
            let propose = |s: &Session| prepare(&e.analyze(s, raw), s).1;
            assert!(s.validate(propose(&s)).is_some());
            assert!(other.validate(propose(&s)).is_none());
            let mut proposal = propose(&s);
            let Change::Semantic(c) = &mut proposal.change else {
                panic!()
            };
            match &mut c.frame {
                Frame::Interest { actor, .. }
                | Frame::State {
                    experiencer: actor, ..
                } => *actor = Entity::Speaker,
                _ => panic!(),
            }
            assert!(s.validate(proposal).is_none());
            let mut t = e.analyze(&s, raw);
            let edge = t.identity_readings[0].edge;
            t.evidence[edge].span.start += 1;
            assert!(s.validate(prepare(&t, &s).1).is_none());
            let old = propose(&s);
            e.turn(&mut s, "ขอบคุณ");
            assert!(s.validate(old).is_none());
            let old = propose(&other);
            other.reset();
            e.turn(&mut other, setup);
            assert!(other.validate(old).is_none());
        }
    }
    #[test]
    fn cross_turn_validation() {
        let e = Engine::default();
        let mut s = Session::default();
        let mut other = Session::default();
        let ask = "ผมชื่อผา";
        let propose = |s: &Session| prepare(&e.analyze(s, "ใช่"), s).1;
        e.turn(&mut s, ask);
        e.turn(&mut other, ask);
        assert!(other.validate(propose(&s)).is_none());
        for defect in 0..3 {
            let mut p = propose(&s);
            let Change::Semantic(c) = &mut p.change else {
                panic!()
            };
            let Frame::Identity { actor, label, .. } = &mut c.frame else {
                panic!()
            };
            match defect {
                0 => *label = Some("ธาร".into()),
                1 => *actor = Entity::Person("malee".into()),
                _ => c.scope.push(Operator::Negate),
            }
            assert!(s.validate(p).is_none());
        }
        let old = propose(&s);
        e.turn(&mut s, "สวัสดี");
        e.turn(&mut s, ask);
        assert!(s.validate(old).is_none());
        let old = propose(&s);
        s.reset();
        e.turn(&mut s, ask);
        assert!(s.validate(old).is_none());
        let replay = propose(&s);
        e.turn(&mut s, "ใช่");
        assert!(s.validate(replay).is_none());
        assert_eq!(s.revision(), 1);
    }

    #[test]
    fn disputed_answer_must_match_both_turns() {
        let e = Engine::default();
        let mut s = Session::default();
        e.turn(&mut s, "ผมมีแมวสองตัว");
        e.turn(&mut s, "ผมไม่มีแมวสองตัว");
        let t = e.analyze(&s, "สามตัว");
        for defect in 0..3 {
            let mut p = prepare(&t, &s).1;
            let Change::Report {
                candidate,
                roles,
                fact,
                ..
            } = &mut p.change
            else {
                panic!()
            };
            let Frame::Possession(f) = &mut candidate.frame else {
                panic!()
            };
            match defect {
                0 => {
                    fact.count = 7;
                    f.quantity = Quantity::Exact(7)
                }
                1 => {
                    roles.item = "dog".into();
                    f.roles = roles.clone()
                }
                _ => candidate.scope.push(Operator::Temporal(Time::Past)),
            }
            assert!(s.validate(p).is_none());
        }
        assert_eq!(s.revision(), 2);
        assert_eq!(s.fact("speaker", "cat").unwrap().usable_count(), None);
    }

    #[test]
    fn state_proposals_require_both_original_turns() {
        let e = Engine::default();
        let mut s = Session::default();
        let mut other = Session::default();
        let ask = "วันนี้เหนื่อยมากเลยอะ";
        let propose = |s: &Session| prepare(&e.analyze(s, "ผมครับ"), s).1;
        e.turn(&mut s, ask);
        e.turn(&mut other, ask);
        assert!(other.validate(propose(&s)).is_none());
        for defect in 0..5 {
            let mut p = propose(&s);
            let Change::Semantic(c) = &mut p.change else {
                panic!()
            };
            let Frame::State {
                experiencer,
                condition,
            } = &mut c.frame
            else {
                panic!()
            };
            match defect {
                0 => *experiencer = Entity::Person("malee".into()),
                1 => *condition = "happy".into(),
                2 => c.scope[0] = Operator::Temporal(Time::Past),
                3 => c.scope[1] = Operator::Intensity(Degree::Low),
                _ => c.scope.insert(1, Operator::Negate),
            }
            assert!(s.validate(p).is_none());
        }
        let stale = propose(&s);
        e.turn(&mut s, "ขอบคุณ");
        e.turn(&mut s, ask);
        assert!(s.validate(stale).is_none());
        let old = propose(&s);
        s.reset();
        e.turn(&mut s, ask);
        assert!(s.validate(old).is_none());
        let replay = propose(&s);
        e.turn(&mut s, "ผมครับ");
        assert!(s.validate(replay).is_none());
        assert_eq!(s.revision(), 1);
    }

    #[test]
    fn opaque_value_cannot_be_replaced_or_resegmented() {
        let e = Engine::default();
        let mut s = Session::default();
        for defect in 0..3 {
            let mut t = e.analyze(&s, "ผมชื่อ«ไม่ใช่ ค้าบบบบบบบบบ»ครับ");
            let edge = t.chosen.as_ref().unwrap().slot.as_ref().unwrap().edge;
            match defect {
                0 => t.evidence[edge].concept = "ชื่ออื่น".into(),
                1 => t.evidence[edge].span.end -= 1,
                _ => {}
            }
            let mut p = prepare(&t, &s).1;
            if defect == 2 {
                let Change::Semantic(c) = &mut p.change else {
                    panic!()
                };
                let Frame::Identity { label, .. } = &mut c.frame else {
                    panic!()
                };
                *label = Some("ค้าบ".into());
            }
            let result = e.finish(&mut s, t, p);
            assert_eq!(result.plan, Plan::Retry);
            assert!(!result.response.contains("บันทึกแล้ว"));
            assert_eq!(s.revision(), 0);
        }
    }

    #[test]
    fn identity_validation_rechecks_competitors() {
        let e = Engine::default();
        let mut s = Session::default();
        e.turn(&mut s, "ผมชื่อ«ริน»");
        e.turn(&mut s, "เพื่อนผมชื่อ«ริน»");
        e.turn(&mut s, "ง่วงมาก");
        // จำลองข้อเสนอจากการค้นที่ตกหล่นผู้พูด โดยไม่เปลี่ยนเลขรุ่น
        let key = Key::Semantic(Entity::Speaker, Predicate::Identity, Time::Present);
        let entry = s.facts.remove(&key).unwrap();
        s.discourse
            .pending
            .as_mut()
            .unwrap()
            .choices
            .retain(|(person, _)| *person != Entity::Speaker);
        let proposal = prepare(&e.analyze(&s, "«ริน»"), &s).1;
        assert!(matches!(proposal.change, Change::Semantic(_)));
        s.facts.insert(key, entry);
        assert!(s.validate(proposal).is_none());
        assert_eq!(s.revision(), 2);
    }

    #[test]
    fn identity_validation_rejects_redirected_person() {
        let e = Engine::default();
        for raw in ["เหนื่อยมาก", "เขาชอบชา"] {
            let mut s = Session::default();
            e.turn(&mut s, "เพื่อนผมชื่อ«ริน»");
            e.turn(&mut s, "พี่ผมชื่อ«ภพ»");
            e.turn(&mut s, raw);
            let mut proposal = prepare(&e.analyze(&s, "«ริน»"), &s).1;
            let Change::Semantic(c) = &mut proposal.change else {
                panic!()
            };
            let (Frame::State {
                experiencer: actor, ..
            }
            | Frame::Interest { actor, .. }) = &mut c.frame
            else {
                panic!()
            };
            *actor = Entity::Speaker;
            assert!(s.validate(proposal).is_none());
        }
    }

    #[test]
    fn boundary_validation_rejects_each_pruned_reading() {
        let e = Engine::default();
        for ask in ["เหนื่อยมาก", "เขาชอบชา"] {
            let mut s = Session::default();
            e.turn(&mut s, "เพื่อนผมชื่อ«หยก»");
            e.turn(&mut s, "น้องผมชื่อ«หยกครับ»");
            e.turn(&mut s, ask);
            for keep in ["หยก", "หยกครับ"] {
                // จำลองการส่งต่อทางอ่านเดียว ทั้งที่คำตอบเดิมมีสองขอบชื่อ
                let mut t = e.analyze(&s, "หยกครับ");
                t.evidence
                    .retain(|w| w.class != Class::Label || w.surface == keep);
                t.candidates.clear();
                t.chosen = None;
                t.issues.clear();
                interpret::resolve(&mut t, &s, &e.knowledge);
                let p = prepare(&t, &s).1;
                assert!(matches!(p.change, Change::Semantic(_)));
                assert!(s.validate(p).is_none(), "{ask} {keep}");
            }
        }
    }

    #[test]
    fn boundary_validation_rechecks_raw_and_edges() {
        let e = Engine::default();
        let mut s = Session::default();
        e.turn(&mut s, "ผมชื่อ«หยก»");
        e.turn(&mut s, "วันนี้ไม่เหนื่อยมาก");
        for defect in 0..6 {
            let mut t = e.analyze(&s, "หยกค้าบบ");
            let edges = t.chosen.as_ref().unwrap().edges.clone();
            match defect {
                0 => t.input.push(' '),
                1 => t.evidence[edges[0]].span.end += 3,
                2 => t.evidence[edges[1]].transformation = Transformation::Direct,
                3 => t.evidence[edges[1]].span.start -= 3,
                4 => t.evidence[edges[1]].concept = "ack".into(),
                _ => {
                    t.evidence.pop();
                }
            }
            let p = prepare(&t, &s).1;
            assert!(s.validate(p).is_none(), "{defect}");
        }
    }

    #[test]
    fn intent_validation_replays_competing_paths() {
        let e = Engine::default();
        for (ask, name, raw, class) in [
            ("เหนื่อยมาก", "ใช่ครับ", "ใช่ครับ", Class::Reply),
            ("เขาชอบชา", "ใช่ครับ", "ใช่ครับ", Class::Reply),
            ("เขาชอบชา", "ผม", "ผมครับ", Class::Owner),
            ("เขาชอบชา", "ผม", "หมายถึงผม", Class::Owner),
        ] {
            let mut s = Session::default();
            e.turn(&mut s, &format!("เพื่อนผมชื่อ«{name}»"));
            e.turn(&mut s, "น้องผมชื่อ«แก้ว»");
            e.turn(&mut s, ask);
            for prune in [true, false] {
                let mut t = e.analyze(&s, raw);
                if prune {
                    t.evidence.retain(|w| w.class != class);
                    t.candidates.clear();
                    t.chosen = None;
                    t.issues.clear();
                    interpret::resolve(&mut t, &s, &e.knowledge);
                } else {
                    // บังคับเลือกทั้งที่ขอบคู่แข่งยังอยู่ครบ
                    assert_eq!(t.candidates.len(), 1);
                    t.candidates[0].decision = Decision::Selected;
                    t.chosen = Some(t.candidates[0].clone());
                    t.status = Status::Understood;
                }
                let p = prepare(&t, &s).1;
                assert!(matches!(p.change, Change::Semantic(_)));
                assert!(s.validate(p).is_none(), "{raw} {prune}");
                assert_eq!(s.revision(), 2);
                assert_eq!(s.pending().unwrap().created, 3);
            }
        }
    }

    #[test]
    fn intent_validation_checks_scope_and_evidence() {
        let e = Engine::default();
        for ask in ["เหนื่อยมาก", "เขาชอบชา"] {
            let mut s = Session::default();
            e.turn(&mut s, "เพื่อนผมชื่อ«ผม»");
            e.turn(&mut s, "น้องผมชื่อ«แก้ว»");
            e.turn(&mut s, ask);
            for defect in 0..10 {
                let mut t = e.analyze(&s, "«ผม»ค้าบบ");
                let edges = t.chosen.as_ref().unwrap().edges.clone();
                match defect {
                    0 => t.input.push(' '),
                    1 => t.evidence[edges[0]].span.end -= 1,
                    2 => t.evidence[edges[1]].transformation = Transformation::Direct,
                    3 => t.evidence[edges[0]].concept = "แก้ว".into(),
                    _ => {}
                }
                let mut p = prepare(&t, &s).1;
                let Change::Semantic(c) = &mut p.change else {
                    panic!()
                };
                let original = s.discourse.pending.clone();
                match defect {
                    4 => c.act = Act::Acknowledge,
                    5 => c.reference = Reference::Explicit,
                    6 => s.discourse.pending.as_mut().unwrap().kind = Clarification::Name,
                    7 => p.base -= 1,
                    8 => p.context -= 1,
                    9 => s.discourse.pending.as_mut().unwrap().created -= 1,
                    _ => {}
                }
                assert!(s.validate(p).is_none(), "{ask} {defect}");
                s.discourse.pending = original;
            }
        }
    }

    #[test]
    fn intent_replay_cannot_drop_pending_scope() {
        let e = Engine::default();
        let mut s = Session::default();
        e.turn(&mut s, "เหนื่อยมาก");
        // แม้เป็นประโยคใหม่ก็ห้ามเปลี่ยนขอบเขตระหว่างวิเคราะห์กับตรวจซ้ำ
        let t = e.analyze(&s, "ผมชอบชา");
        let p = prepare(&t, &s).1;
        assert!(matches!(p.change, Change::Semantic(_)));
        s.discourse.pending = None;
        assert!(s.validate(p).is_none());
    }

    #[test]
    fn completeness_replay_outside_scope() {
        let e = Engine::default();
        let mut s = Session::default();
        for raw in ["มาลีชื่อ«มาลี»", "เพื่อนผมชื่อ«มาลี»", "น้องผมชื่อ«แก้ว»", "เขาชอบชา"]
        {
            e.turn(&mut s, raw);
        }
        let key = Key::Semantic(
            Entity::Person("malee".into()),
            Predicate::Identity,
            Time::Present,
        );
        for raw in ["หมายถึงมาลี", "«มาลี»"] {
            let entry = s.facts.remove(&key).unwrap();
            let p = prepare(&e.analyze(&s, raw), &s).1;
            assert!(matches!(p.change, Change::Semantic(_)));
            s.facts.insert(key.clone(), entry);
            assert!(s.validate(p).is_none());
            assert_eq!(s.revision(), 3);
        }
    }

    #[test]
    fn completeness_replay_force() {
        let e = Engine::default();
        for ask in ["เขาชอบชา", "เหนื่อยมาก"] {
            let mut s = Session::default();
            for raw in ["เพื่อนผมชื่อ«ฟ้าจิงดิ»", "น้องผมชื่อ«แก้ว»", ask]
            {
                e.turn(&mut s, raw);
            }
            for prune in [true, false] {
                let mut t = e.analyze(&s, "ฟ้าจิงดิครับ");
                if prune {
                    t.evidence.retain(|w| w.class != Class::Caution);
                    t.candidates.clear();
                    t.chosen = None;
                    t.issues.clear();
                    interpret::resolve(&mut t, &s, &e.knowledge);
                } else {
                    let [c] = t.candidates.as_mut_slice() else {
                        panic!()
                    };
                    c.decision = Decision::Selected;
                    t.chosen = Some(c.clone());
                    t.referent_intents.clear();
                    t.issues.clear();
                    t.status = Status::Understood;
                }
                let p = prepare(&t, &s).1;
                assert!(matches!(p.change, Change::Semantic(_)));
                assert!(s.validate(p).is_none(), "{ask} {prune}");
            }
        }
    }

    #[test]
    fn completeness_replay_identity_evidence_and_lifetime() {
        let e = Engine::default();
        let setup = || {
            let mut s = Session::default();
            for raw in ["เพื่อนผมชื่อ«ธารา»", "น้องผมชื่อ«แก้ว»", "เขาชอบชา"]
            {
                e.turn(&mut s, raw);
            }
            s
        };
        let mut s = setup();
        let raw = "«ธารา»ค้าบบ";
        let proposal = |s: &Session| prepare(&e.analyze(s, raw), s).1;
        assert!(setup().validate(proposal(&s)).is_none());
        for defect in 0..9 {
            let mut t = e.analyze(&s, raw);
            let last = *t.chosen.as_ref().unwrap().edges.last().unwrap();
            match defect {
                0 => t.identity_readings.clear(),
                1 => t.identity_readings[0].authorized = false,
                2 => t.identity_readings[0].person = Entity::Speaker,
                3 => t.evidence[last].concept = "ask".into(),
                4 => t.evidence[last].span.start -= 3,
                _ => {}
            }
            let mut p = prepare(&t, &s).1;
            let Change::Semantic(c) = &mut p.change else {
                panic!()
            };
            let original = s.discourse.pending.clone();
            match defect {
                5 => c.act = Act::AskWhether,
                6 => c.reference = Reference::Explicit,
                7 => s.discourse.pending = None,
                8 => s.discourse.pending.as_mut().unwrap().choices.clear(),
                _ => {}
            }
            assert!(s.validate(p).is_none(), "{defect}");
            s.discourse.pending = original;
        }
        let before_reset = proposal(&s);
        s.reset();
        for input in ["เพื่อนผมชื่อ«ธารา»", "น้องผมชื่อ«แก้ว»", "เขาชอบชา"]
        {
            e.turn(&mut s, input);
        }
        assert!(s.validate(before_reset).is_none());
        let stale = proposal(&s);
        e.turn(&mut s, "ขอบคุณ");
        assert!(s.validate(stale).is_none());
        let mut s = setup();
        let replay = proposal(&s);
        assert_eq!(e.turn(&mut s, raw).revision_after, 3);
        assert!(s.validate(replay).is_none());
    }
}

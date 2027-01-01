use super::*;
use knowledge::Knowledge;
use std::collections::VecDeque;
type Checked<T> = Result<T, &'static str>;
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Inquiry {
    Define(Concept),
    IsA(Concept, Concept),
    Properties(Concept),
    Property(Concept, String),
    Compare {
        left: Concept,
        right: Concept,
        common: bool,
    },
    Inventory {
        owner: Entity,
        category: Concept,
        unit: Option<Classifier>,
    },
    More {
        owner: Entity,
        left: Concept,
        right: Concept,
    },
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Entailed,
    Contradicted,
    Unknown,
    Conflict,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Proof {
    TypeUnit(Concept, SemanticType, Classifier),
    IsA(Concept, Concept),
    Disjoint(Concept, Concept),
    Property {
        subject: Concept,
        origin: Concept,
        key: String,
        value: String,
    },
    Report {
        roles: Roles,
        turn: u64,
        source: Source,
        unit: Classifier,
        count: Option<u32>,
        status: Option<CountStatus>,
    },
    SameConcept(Concept),
    Classified(Concept, Concept, Verdict),
    Compared {
        key: String,
        left: Option<String>,
        right: Option<String>,
    },
    // หลักฐานจำนวนอ้าง Report ด้วย Concept ภายในคำถามของเจ้าของคนเดียวกัน
    CountBound {
        parent: Concept,
        children: Vec<Concept>,
        maximum: u32,
        minimum: u64,
    },
    PresenceConflict {
        parent: Concept,
        child: Concept,
    },
    Add(u32, u32, u32),
    Difference(u32, u32, u32),
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ReasonWork {
    pub retrieval: usize,
    pub traversal: usize,
    pub rules: usize,
    pub evidence: usize,
    pub conclusions: usize,
    pub trace: usize,
}
#[derive(Debug, Clone)]
pub struct Reasoning {
    pub query: Inquiry,
    pub verdict: Verdict,
    pub trace: Vec<Proof>,
    pub findings: Vec<String>,
    pub limitations: Vec<String>,
    pub total: Option<u32>,
}
fn charge(n: &mut usize, max: usize, why: &'static str) -> Checked<()> {
    if *n >= max {
        return Err(why);
    }
    *n += 1;
    Ok(())
}
impl Engine {
    pub fn with_reasoning_limits(mut self, limits: ReasonWork) -> Self {
        self.reason_limits = limits;
        self
    }
    pub(super) fn reason(
        &self,
        t: &mut Turn,
        s: &Session,
        labels: &mut Option<CategoryLabels>,
    ) -> Checked<()> {
        if let Some(Frame::Explanation(total)) = t.chosen.as_ref().map(|c| &c.frame) {
            let total = *total;
            t.memory_step()?;
            if let Some(p) = &s.discourse.proof
                && match total {
                    Some(n) => p.reasoning.total == Some(n),
                    None => p.turn == s.discourse.turn,
                }
            {
                for _ in &p.reasoning.trace {
                    charge(
                        &mut t.reason_work.trace,
                        t.reason_limits.trace,
                        "limit.trace",
                    )?
                }
                t.proof_source = Some((p.turn, p.revision));
                t.reasoning = Some(p.reasoning.clone());
            }
            return Ok(());
        }
        let Some(Frame::Reason(query)) = t.chosen.as_ref().map(|c| &c.frame) else {
            return Ok(());
        };
        let query = query.clone();
        // ตรึงคำเรียกจาก snapshot ของคำถามก่อนสร้างข้อความสำหรับเผยแพร่และอธิบายย้อนหลัง
        let owner_label = match &query {
            Inquiry::Inventory { owner, .. } | Inquiry::More { owner, .. } => {
                let view = RealizationView::new(self, t, Some(s));
                view.at_slot(owner, NameSlot::Predicate("", "มี"))
                    .into_owned()
            }
            _ => String::new(),
        };
        let mut r = Reasoner {
            owner_label,
            engine: self,
            t,
            out: Reasoning {
                query: query.clone(),
                verdict: Verdict::Unknown,
                trace: vec![],
                findings: vec![],
                limitations: vec![],
                total: None,
            },
            seen: BTreeSet::new(),
            exclusions: BTreeSet::new(),
        };
        r.run(s, query, labels)?;
        r.t.reasoning = Some(r.out);
        Ok(())
    }
}
impl ReasonWork {
    // อ่านความสัมพันธ์เดิมโดยคิดงบเดียวกันทั้งกรอบที่ยังอยู่และทางที่ถูกถอน
    pub(super) fn inventory_unit(
        &mut self,
        limits: Self,
        k: &Knowledge,
        category: &Concept,
        unit: &Classifier,
    ) -> Checked<Option<bool>> {
        charge(&mut self.rules, limits.rules, "limit.rules")?;
        charge(&mut self.retrieval, limits.retrieval, "limit.knowledge")?;
        if let Some(node) = k.nodes.get(category) {
            charge(&mut self.retrieval, limits.retrieval, "limit.knowledge")?;
            return Ok(k.units.get(&node.kind).map(|expected| expected == unit));
        }
        Ok(None)
    }
}
impl Turn {
    fn lookup(&mut self) -> Checked<()> {
        charge(
            &mut self.reason_work.retrieval,
            self.reason_limits.retrieval,
            "limit.knowledge",
        )
    }
    // ตรวจชนิดของเป้าหมายก่อนรวมความหมาย ไม่ตัดทางอ่านที่ไม่มีข้อมูลชนิด
    pub(super) fn check_types(&mut self, k: &Knowledge) -> Checked<()> {
        for c in &mut self.candidates {
            if let Frame::Reason(Inquiry::Inventory {
                category,
                unit: Some(unit),
                ..
            }) = &c.frame
            {
                match self
                    .reason_work
                    .inventory_unit(self.reason_limits, k, category, unit)?
                {
                    Some(false) => {
                        self.rules.push("knowledge.incompatible_unit");
                        c.rules.push("knowledge.incompatible_unit");
                    }
                    Some(true) => c.rules.push("knowledge.type_unit"),
                    None => {}
                }
            }
        }
        self.candidates
            .retain(|c| !c.rules.contains(&"knowledge.incompatible_unit"));
        Ok(())
    }
}
struct Reasoner<'a> {
    owner_label: String,
    engine: &'a Engine,
    t: &'a mut Turn,
    out: Reasoning,
    seen: BTreeSet<Concept>,
    exclusions: BTreeSet<(Concept, Concept)>,
}
type Family = BTreeSet<Concept>;
type Values = BTreeMap<String, BTreeSet<String>>;
impl Reasoner<'_> {
    fn label(&self, id: &Concept) -> String {
        self.engine.knowledge.nodes.get(id).map_or_else(
            || self.engine.lex.label(Class::Noun, &id.0).into(),
            |n| n.label.clone(),
        )
    }
    fn unit(&self, u: &Classifier) -> String {
        self.engine.lex.label(Class::Classifier, &u.0).into()
    }
    fn rule(&mut self) -> Checked<()> {
        charge(
            &mut self.t.reason_work.rules,
            self.t.reason_limits.rules,
            "limit.rules",
        )
    }
    fn proof(&mut self, p: Proof) -> Checked<()> {
        let w = &mut self.t.reason_work;
        let l = self.t.reason_limits;
        if matches!(
            p,
            Proof::CountBound { .. }
                | Proof::PresenceConflict { .. }
                | Proof::SameConcept(..)
                | Proof::Classified(..)
                | Proof::Compared { .. }
                | Proof::Add(..)
                | Proof::Difference(..)
        ) {
            charge(&mut w.conclusions, l.conclusions, "limit.conclusions")?;
        } else {
            charge(&mut w.evidence, l.evidence, "limit.reason_evidence")?;
        }
        charge(&mut w.trace, l.trace, "limit.trace")?;
        self.out.trace.push(p);
        Ok(())
    }
    fn note(&mut self, known: bool, msg: String) -> Checked<()> {
        charge(
            &mut self.t.reason_work.conclusions,
            self.t.reason_limits.conclusions,
            "limit.conclusions",
        )?;
        if known {
            self.out.findings.push(display_response(msg))
        } else {
            self.out.limitations.push(display_response(msg))
        }
        Ok(())
    }
    fn family(&mut self, id: &Concept) -> Checked<Family> {
        let mut family = Family::from([id.clone()]);
        let mut queue = VecDeque::from([id.clone()]);
        while let Some(x) = queue.pop_front() {
            self.t.lookup()?;
            if let Some(node) = self.engine.knowledge.nodes.get(&x) {
                let fresh = self.seen.insert(x.clone());
                for p in &node.parents {
                    charge(
                        &mut self.t.reason_work.traversal,
                        self.t.reason_limits.traversal,
                        "limit.graph",
                    )?;
                    if fresh {
                        self.proof(Proof::IsA(x.clone(), p.clone()))?
                    }
                    if family.insert(p.clone()) {
                        queue.push_back(p.clone())
                    }
                }
            }
        }
        Ok(family)
    }
    fn separate(&mut self, a: &Family, b: &Family) -> Checked<bool> {
        let mut found = false;
        for x in a {
            self.t.lookup()?;
            if let Some(n) = self.engine.knowledge.nodes.get(x) {
                for y in &n.excludes {
                    charge(
                        &mut self.t.reason_work.traversal,
                        self.t.reason_limits.traversal,
                        "limit.graph",
                    )?;
                    if b.contains(y) {
                        let pair = if x < y {
                            (x.clone(), y.clone())
                        } else {
                            (y.clone(), x.clone())
                        };
                        if self.exclusions.insert(pair.clone()) {
                            self.proof(Proof::Disjoint(pair.0, pair.1))?
                        }
                        found = true;
                    }
                }
            }
        }
        Ok(found)
    }
    fn classify(
        &mut self,
        id: &Concept,
        a: &Family,
        target: &Concept,
        b: &Family,
    ) -> Checked<Verdict> {
        self.rule()?;
        let positive = a.contains(target);
        let negative = self.separate(a, b)?;
        let left_conflict = self.separate(a, a)?;
        let right_conflict = self.separate(b, b)?;
        let inconsistent = left_conflict || right_conflict;
        let verdict = match (positive, negative) {
            _ if inconsistent => Verdict::Conflict,
            (true, true) => Verdict::Conflict,
            (true, false) => Verdict::Entailed,
            (false, true) => Verdict::Contradicted,
            _ => Verdict::Unknown,
        };
        self.proof(Proof::Classified(id.clone(), target.clone(), verdict))?;
        Ok(verdict)
    }
    fn values(&mut self, id: &Concept, requested: Option<&str>) -> Checked<Values> {
        let mut result = Values::new();
        let family = self.family(id)?;
        if self.separate(&family, &family)? {
            self.out.verdict = Verdict::Conflict;
            return Ok(result);
        }
        for origin in family {
            self.t.lookup()?;
            if let Some(n) = self.engine.knowledge.nodes.get(&origin) {
                for (key, value) in &n.values {
                    self.rule()?;
                    self.t.lookup()?;
                    if requested.is_some_and(|want| want != key) {
                        continue;
                    }
                    if origin == *id || self.engine.knowledge.attributes[key].inherit {
                        self.proof(Proof::Property {
                            subject: id.clone(),
                            origin: origin.clone(),
                            key: key.clone(),
                            value: value.clone(),
                        })?;
                        result.entry(key.clone()).or_default().insert(value.clone());
                    }
                }
            }
        }
        Ok(result)
    }
    fn properties(
        &mut self,
        left: Concept,
        other: Option<(Concept, bool)>,
        requested: Option<&str>,
    ) -> Checked<()> {
        let a = self.values(&left, requested)?;
        let b = if let Some((right, _)) = &other {
            self.values(right, requested)?
        } else {
            Values::new()
        };
        let x = self.label(&left);
        for (key, policy) in &self.engine.knowledge.attributes {
            self.t.lookup()?;
            self.rule()?;
            if requested.is_some_and(|want| want != key) {
                continue;
            }
            let name = &policy.label;
            let (l, r) = (a.get(key), b.get(key));
            if [l, r].into_iter().flatten().any(|v| v.len() > 1) {
                self.out.verdict = Verdict::Conflict;
                self.note(false, format!("{name}มีค่าขัดกัน"))?;
                continue;
            }
            let (l, r) = (l.and_then(|v| v.first()), r.and_then(|v| v.first()));
            if let Some((right, common)) = &other {
                self.proof(Proof::Compared {
                    key: key.clone(),
                    left: l.cloned(),
                    right: r.cloned(),
                })?;
                let y = self.label(right);
                match (l, r) {
                    (Some(i), Some(j)) if (i == j) == *common => self.note(
                        true,
                        if *common {
                            format!("ทั้ง{x}และ{y}มี{name}เหมือนกัน คือ{i}")
                        } else {
                            format!("{name}ต่างกัน ของ{x}คือ «{i}» ส่วนของ{y}คือ «{j}»")
                        },
                    )?,
                    (Some(i), None) => self.note(false, format!("{name}ทราบเฉพาะ{x} ({i})"))?,
                    (None, Some(j)) => self.note(false, format!("{name}ทราบเฉพาะ{y} ({j})"))?,
                    (None, None) => self.note(false, format!("ยังไม่ทราบ{name}ของทั้งคู่"))?,
                    _ => {}
                }
            } else if let Some(v) = l {
                self.note(true, format!("{name}ของ{x} คือ{v}"))?
            } else if requested.is_some() && self.out.verdict != Verdict::Conflict {
                self.note(false, format!("ยังไม่มีข้อมูล{name}ของ{x}"))?
            }
        }
        Ok(())
    }
    fn run(
        &mut self,
        s: &Session,
        query: Inquiry,
        labels: &mut Option<CategoryLabels>,
    ) -> Checked<()> {
        self.rule()?;
        match query {
            Inquiry::Define(id) => {
                let family = self.family(&id)?;
                self.t.lookup()?;
                if self.separate(&family, &family)? {
                    self.out.verdict = Verdict::Conflict
                } else if let Some(n) = self.engine.knowledge.nodes.get(&id) {
                    if n.parents.is_empty() {
                        self.t.lookup()?;
                        let unit = &self.engine.knowledge.units[&n.kind];
                        self.proof(Proof::TypeUnit(id.clone(), n.kind.clone(), unit.clone()))?;
                        self.note(
                            false,
                            format!(
                                "คลังยังไม่ได้ระบุหมวดแม่ของ{} ทราบว่าใช้ลักษณนาม «{}»",
                                n.label,
                                self.unit(unit)
                            ),
                        )?;
                        if !n.values.is_empty() {
                            self.properties(id.clone(), None, None)?;
                        }
                    }
                    for p in &n.parents {
                        self.rule()?;
                        self.note(true, format!("{}เป็น{}", n.label, self.label(p)))?;
                    }
                }
            }
            Inquiry::IsA(id, target) => {
                let a = self.family(&id)?;
                let b = self.family(&target)?;
                self.out.verdict = self.classify(&id, &a, &target, &b)?;
                let (x, y) = (self.label(&id), self.label(&target));
                match self.out.verdict {
                    Verdict::Unknown => *labels = Some((x, y)),
                    Verdict::Entailed => {
                        let mut reason = String::new();
                        self.t.lookup()?;
                        if let Some(node) = self.engine.knowledge.nodes.get(&id)
                            && !node.parents.contains(&target)
                            && id != target
                        {
                            for p in &node.parents {
                                self.rule()?;
                                if self.family(p)?.contains(&target) {
                                    reason =
                                        format!(" เพราะ{x}เป็น{} ซึ่งจัดอยู่ในกลุ่ม{y}", self.label(p));
                                    break;
                                }
                            }
                        }
                        self.note(true, format!("ใช่ {x}เป็น{y}{reason}"))?
                    }
                    Verdict::Contradicted => {
                        if let Some(Proof::Disjoint(l, r)) = self
                            .out
                            .trace
                            .iter()
                            .find(|p| matches!(p, Proof::Disjoint(..)))
                        {
                            let (l, r) = if a.contains(l) { (l, r) } else { (r, l) };
                            self.note(
                                true,
                                format!(
                                    "ไม่ใช่ {x}อยู่ในกลุ่ม{} ซึ่งแยกจากกลุ่ม{} จึงไม่จัดเป็น{y}",
                                    self.label(l),
                                    self.label(r)
                                ),
                            )?
                        }
                    }
                    _ => {}
                }
            }
            Inquiry::Properties(id) => self.properties(id, None, None)?,
            Inquiry::Property(id, key) => self.properties(id, None, Some(&key))?,
            Inquiry::Compare {
                left,
                right,
                common,
            } if left == right => {
                self.proof(Proof::SameConcept(left.clone()))?;
                self.out.verdict = if common {
                    Verdict::Entailed
                } else {
                    Verdict::Contradicted
                };
                self.note(
                    true,
                    format!("ทั้งสองคำอ้างถึงแนวคิดเดียวกัน คือ{}", self.label(&left)),
                )?;
            }
            Inquiry::Compare {
                left,
                right,
                common,
            } => self.properties(left, Some((right, common)), None)?,
            Inquiry::Inventory {
                owner,
                category,
                unit,
            } => self.inventory(s, owner, category, unit)?,
            Inquiry::More { owner, left, right } => self.more(s, owner, left, right)?,
        }
        if self.out.verdict == Verdict::Unknown && !self.out.findings.is_empty() {
            self.out.verdict = Verdict::Entailed
        }
        Ok(())
    }
}
pub(super) type CategoryLabels = (String, String);

impl Turn {
    // ประกอบเฉพาะสาระที่มีหลักฐานหลังตรวจแผนแล้ว การอธิบายใช้รอบและผลที่ reason ยืมจากหลักฐานเดิม
    pub(super) fn grounded_unknown(&self, labels: Option<&CategoryLabels>) -> Option<String> {
        let r = self.reasoning.as_ref()?;
        if r.verdict != Verdict::Unknown || !r.findings.is_empty() || r.total.is_some() {
            return None;
        }
        let source = match (&self.plan, &self.chosen.as_ref()?.frame, self.proof_source) {
            (Plan::Reasoned(Verdict::Unknown), Frame::Reason(q), None) if q == &r.query => None,
            (Plan::Explain, Frame::Explanation(_), Some((turn, _))) => Some(turn),
            _ => return None,
        };
        // Property เรียก properties ด้วย requested หนึ่ง key และไม่มีคู่เปรียบเทียบ
        // เมื่อไม่ขัดกันและไม่มี finding ข้อจำกัดเดียวจึงมาจากทางขาดค่าที่ถาม
        match (&r.query, r.limitations.as_slice(), source) {
            (Inquiry::Property(..), [detail], None) => Some(format!("{detail}ครับ")),
            (Inquiry::Property(..), [detail], Some(turn)) => {
                Some(format!("ที่ตอบไม่ได้ในรอบที่ {turn} เป็นเพราะ{detail}ครับ"))
            }
            (Inquiry::IsA(..), [], None) => {
                let (x, y) = labels?;
                Some(format!("ยังไม่ทราบจากข้อมูลที่มีว่า{x}จัดเป็น{y}หรือไม่ครับ"))
            }
            (Inquiry::IsA(..), [], Some(turn)) => Some(format!(
                "ตอนตอบรอบที่ {turn} หลักฐานยังไม่พอจะสรุปการจัดหมวดที่ถามครับ"
            )),
            _ => None,
        }
    }
}

impl Reasoning {
    pub(super) fn explain(&self, turn: u64) -> String {
        let steps = self
            .trace
            .iter()
            .filter_map(|p| match p {
                Proof::Add(a, b, c) if *a != 0 => Some(format!("{a} + {b} = {c}")),
                Proof::Difference(a, b, c) => Some(format!("{} − {} = {c}", a.max(b), a.min(b))),
                _ => None,
            })
            .collect::<Vec<_>>();
        let why = if !steps.is_empty() {
            format!("คำนวณจากรายงานในตอนนั้นได้ {} ", steps.join(" แล้ว "))
        } else if matches!(self.trace.as_slice(), [Proof::SameConcept(_)]) {
            "ตรวจรหัสแนวคิดของทั้งสองคำในคลังคำแล้ว ".into()
        } else if self.verdict == Verdict::Unknown {
            "หลักฐานตอนนั้นยังไม่พอ ".into()
        } else if self.trace.iter().any(|p| matches!(p, Proof::Report { .. })) {
            "ใช้รายการที่คุณรายงานไว้ตอนนั้น ".into()
        } else {
            "ใช้ความสัมพันธ์และคุณสมบัติในคลังตอนนั้น ".into()
        };
        format!("ตอนตอบรอบที่ {turn} {why}{}", self.render())
    }
    pub(super) fn render(&self) -> String {
        let mut answer = match self.verdict {
            Verdict::Conflict => "พบหลักฐานขัดกัน จึงยังสรุปไม่ได้".into(),
            Verdict::Unknown => "ยังไม่ทราบจากข้อมูลที่มี".into(),
            _ => self.findings.join(" และ "),
        };
        if !self.limitations.is_empty() {
            answer.push_str(" — ");
            answer.push_str(&self.limitations.join(" และ "))
        }
        format!("{answer}ครับ")
    }
}

// หลักฐานชั่วคราวต่อคำถาม เฉพาะรายงานที่ใช้ได้และการยืนยันว่ามีโดยไม่ระบุจำนวน
struct Amount {
    id: Concept,
    family: Family,
    kind: Option<SemanticType>,
    unit: Classifier,
    count: Option<u32>,
    in_group: bool,
}
impl Amount {
    fn compatible(&self, other: &Self) -> bool {
        self.unit == other.unit && !matches!((&self.kind,&other.kind),(Some(a),Some(b)) if a!=b)
    }
}

impl Reasoner<'_> {
    fn kind(&mut self, id: &Concept) -> Checked<Option<SemanticType>> {
        self.t.lookup()?;
        Ok(self.engine.knowledge.nodes.get(id).map(|n| n.kind.clone()))
    }

    // อ่านจากกุญแจปัจจุบันของเจ้าของเท่านั้น คืน None เมื่อมีข้อโต้แย้ง
    fn amount(
        &mut self,
        s: &Session,
        roles: &Roles,
        direct: bool,
    ) -> Checked<Option<(Option<u32>, Classifier)>> {
        self.t.memory_step()?;
        let (turn, unit, count, status) = if let Some(f) = s.count(roles) {
            (
                f.turn,
                f.classifier.clone(),
                f.usable_count(),
                Some(f.status),
            )
        } else if let Some((unit, turn)) = s.mention(roles) {
            (*turn, unit.clone(), None, None)
        } else {
            return Ok(None);
        };
        self.proof(Proof::Report {
            roles: roles.clone(),
            turn,
            unit: unit.clone(),
            source: Source::UserReported,
            count,
            status,
        })?;
        if direct && count.is_none() {
            let label = self.label(&Concept(roles.item.clone()));
            self.note(
                false,
                if status.is_some() {
                    format!("จำนวน{label}ถูกโต้แย้ง")
                } else {
                    format!("{label}ยังไม่ระบุจำนวน")
                },
            )?;
        }
        if matches!(status, Some(CountStatus::Disputed { .. })) {
            return Ok(None);
        }
        Ok(Some((count, unit)))
    }

    // รายการและยอดใช้หมวดเดียว ส่วนการเทียบใช้สองเป้าหมาย
    // พิจารณาทั้งกลุ่มย่อยและรายงานแม่ที่ให้ขอบเขต แม้ไม่ได้ถามยอดแม่
    fn quantities(
        &mut self,
        s: &Session,
        owner: &Entity,
        targets: &[Concept],
    ) -> Checked<Vec<Amount>> {
        let inventory = targets.len() == 1;
        let ancestors = if inventory {
            self.family(&targets[0])?
        } else {
            Family::new()
        };
        let mut keys = BTreeSet::new();
        for key in s.facts.keys() {
            self.t.memory_step()?;
            if let Key::Count(roles) = key
                && &roles.owner == owner
            {
                keys.insert(roles);
            }
        }
        for roles in s.discourse.unquantified.keys() {
            self.t.memory_step()?;
            if &roles.owner == owner {
                keys.insert(roles);
            }
        }
        let mut rows = vec![];
        let mut pending = vec![];
        let mut parents = Family::new();
        let mut kinds = vec![];
        for target in targets {
            kinds.push(self.kind(target)?);
        }
        for &roles in &keys {
            let id = Concept(roles.item.clone());
            let family = self.family(&id)?;
            if !targets.iter().any(|t| family.contains(t)) {
                pending.push((roles, id, family));
                continue;
            }
            self.rule()?;
            let kind = self.kind(&id)?;
            if !targets.iter().zip(&kinds).any(|(target, expected)| {
                family.contains(target) && !matches!((expected,&kind),(Some(a),Some(b)) if a!=b)
            }) {
                if inventory {
                    self.note(
                        false,
                        format!("{}ใช้หน่วยหรือชนิดต่างจากหมวดที่ถาม", self.label(&id)),
                    )?;
                }
                continue;
            }
            let direct = inventory || targets.contains(&id);
            let conflict = if inventory {
                self.classify(&id, &family, &targets[0], &ancestors)? == Verdict::Conflict
            } else {
                self.separate(&family, &family)?
            };
            if conflict {
                if direct {
                    self.out.verdict = Verdict::Conflict;
                    self.note(false, format!("ประเภทของ{}ขัดกัน", self.label(&id)))?;
                }
                continue;
            }
            if let Some((count, unit)) = self.amount(s, roles, direct)? {
                parents.extend(family.iter().cloned());
                rows.push(Amount {
                    id,
                    family,
                    kind,
                    unit,
                    count,
                    in_group: true,
                });
            }
        }
        // แม่อีกสายอาจไม่ได้อยู่ในหมวดที่ถาม รอจนเห็นลูกครบก่อนเลือกหลักฐาน
        for (roles, id, family) in pending {
            if parents.contains(&id) {
                let kind = self.kind(&id)?;
                if let Some((count, unit)) = self.amount(s, roles, false)? {
                    rows.push(Amount {
                        id,
                        family,
                        kind,
                        unit,
                        count,
                        in_group: false,
                    });
                }
            } else if inventory && !ancestors.contains(&id) {
                let verdict = self.classify(&id, &family, &targets[0], &ancestors)?;
                if matches!(verdict, Verdict::Unknown | Verdict::Conflict) {
                    self.note(
                        false,
                        format!("ยังไม่มีหลักฐานว่า{}อยู่ในหมวดที่ถาม", self.label(&id)),
                    )?;
                }
            }
        }
        if !inventory {
            for id in targets.iter().collect::<BTreeSet<_>>() {
                if !keys.contains(&Roles {
                    owner: owner.clone(),
                    item: id.0.clone(),
                }) {
                    self.note(false, format!("ยังไม่มีรายงานจำนวน{}", self.label(id)))?;
                }
            }
        }
        self.consistency(owner, &rows)?;
        Ok(rows)
    }

    fn reported(&self, row: &Amount) -> String {
        let label = self.label(&row.id);
        match row.count {
            Some(0) => format!("ไม่มี{label} (0 {})", self.unit(&row.unit)),
            Some(n) => format!("มี{label} {n} {}", self.unit(&row.unit)),
            None => format!("มี{label}โดยไม่ระบุจำนวน"),
        }
    }

    fn violation(
        &mut self,
        owner: &Entity,
        parent: &Amount,
        children: &[&Amount],
        minimum: Option<u64>,
    ) -> Checked<()> {
        let who = if *owner == Entity::Speaker {
            ""
        } else {
            self.owner_label.as_str()
        };
        let group = self.label(&parent.id);
        let details = children
            .iter()
            .map(|c| self.reported(c))
            .collect::<Vec<_>>()
            .join(" และ");
        let reason = match minimum {
            Some(n) => {
                format!(
                    "กลุ่มย่อยที่แยกกันมีรวมอย่างน้อย {n} {} ซึ่งเกินจำนวน{group}",
                    self.unit(&parent.unit)
                )
            }
            None if children.iter().all(|c| c.count.is_some()) => {
                format!("จำนวนในแต่ละกลุ่มย่อยเกินจำนวน{group}")
            }
            None => format!("การมีสมาชิกในกลุ่มย่อยขัดกับการไม่มี{group}"),
        };
        self.out.verdict = Verdict::Conflict;
        self.note(
            false,
            format!(
                "คุณเคยรายงานว่า{who}{} และ{details} แต่{reason}",
                self.reported(parent)
            ),
        )
    }

    fn consistency(&mut self, owner: &Entity, rows: &[Amount]) -> Checked<()> {
        for parent in rows {
            let Some(maximum) = parent.count else {
                continue;
            };
            let mut violations = vec![];
            let mut children = vec![];
            for child in rows {
                self.rule()?;
                if !child.in_group
                    || child.id == parent.id
                    || !child.compatible(parent)
                    || !child.family.contains(&parent.id)
                {
                    continue;
                }
                match child.count {
                    None if maximum == 0 => {
                        self.proof(Proof::PresenceConflict {
                            parent: parent.id.clone(),
                            child: child.id.clone(),
                        })?;
                        violations.push(child);
                    }
                    Some(n) if n > maximum => {
                        self.proof(Proof::CountBound {
                            parent: parent.id.clone(),
                            children: vec![child.id.clone()],
                            maximum,
                            minimum: u64::from(n),
                        })?;
                        violations.push(child);
                    }
                    Some(n) if n > 0 => children.push((child, n)),
                    _ => {}
                }
            }
            if !violations.is_empty() {
                self.violation(owner, parent, &violations, None)?;
            }
            if children.len() > 1 {
                self.aggregate_bound(owner, parent, maximum, &mut children)?
            }
        }
        Ok(())
    }

    // ทดลองกลุ่มใหญ่ก่อน ย้อนทางเมื่อกลุ่มที่เลือกขวางพยานอื่น
    // ผลรวมของลูกที่ยังไม่ลองใช้ตัดกิ่งได้เท่านั้น ห้ามนำมาเป็นหลักฐานขั้นต่ำ
    fn aggregate_bound(
        &mut self,
        owner: &Entity,
        parent: &Amount,
        maximum: u32,
        children: &mut [(&Amount, u32)],
    ) -> Checked<()> {
        children.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        let mut remaining = vec![0u64; children.len() + 1];
        for (i, (_, count)) in children.iter().enumerate().rev() {
            self.rule()?;
            remaining[i] = remaining[i + 1]
                .checked_add(u64::from(*count))
                .ok_or("limit.minimum")?;
        }
        // ดัชนีอ้างถึงลูกของแม่นี้เท่านั้น เก็บผลทั้งคู่ที่แยกได้และที่ยังพิสูจน์ไม่ได้
        let mut pairs = BTreeMap::new();
        let mut selected: Vec<usize> = vec![];
        let mut minimum = 0u64;
        let mut next = 0;
        loop {
            self.rule()?;
            if minimum
                .checked_add(remaining[next])
                .ok_or("limit.minimum")?
                <= u64::from(maximum)
            {
                let Some(last) = selected.pop() else { break };
                minimum -= u64::from(children[last].1);
                next = last + 1;
                continue;
            }
            let index = next;
            next += 1;
            let (child, count) = children[index];
            let mut disjoint = true;
            for &prior in &selected {
                self.rule()?;
                let separated = match pairs.entry((prior, index)) {
                    std::collections::btree_map::Entry::Occupied(pair) => *pair.get(),
                    std::collections::btree_map::Entry::Vacant(pair) => {
                        *pair.insert(self.separate(&child.family, &children[prior].0.family)?)
                    }
                };
                if !separated {
                    disjoint = false;
                    break;
                }
            }
            if !disjoint {
                continue;
            }
            self.rule()?;
            minimum = minimum
                .checked_add(u64::from(count))
                .ok_or("limit.minimum")?;
            selected.push(index);
            if minimum > u64::from(maximum) {
                let witness: Vec<_> = selected.iter().map(|&i| children[i].0).collect();
                self.proof(Proof::CountBound {
                    parent: parent.id.clone(),
                    children: witness.iter().map(|a| a.id.clone()).collect(),
                    maximum,
                    minimum,
                })?;
                return self.violation(owner, parent, &witness, Some(minimum));
            }
        }
        Ok(())
    }

    fn more(&mut self, s: &Session, owner: Entity, left: Concept, right: Concept) -> Checked<()> {
        let targets = [left, right];
        let rows = self.quantities(s, &owner, &targets)?;
        if self.out.verdict == Verdict::Conflict {
            return Ok(());
        }
        let exact = |id: &Concept| {
            rows.iter()
                .find(|a| a.id == *id)
                .and_then(|a| Some((a, a.count?)))
        };
        if let (Some((a, i)), Some((b, j))) = (exact(&targets[0]), exact(&targets[1])) {
            self.rule()?;
            if !a.compatible(b) {
                return self.note(false, "หน่วยหรือชนิดต่างกัน จึงเปรียบเทียบไม่ได้".into());
            }
            let delta = i.abs_diff(j);
            self.proof(Proof::Difference(i, j, delta))?;
            let result = if i == j {
                "ทั้งสองมีจำนวนเท่ากัน".into()
            } else {
                format!(
                    "{}มากกว่า {delta} {}",
                    self.label(if i > j { &a.id } else { &b.id }),
                    self.unit(&a.unit)
                )
            };
            self.note(
                true,
                format!(
                    "ตามที่คุณรายงาน {}{} และ{} จึงสรุปได้ว่า{result}",
                    self.owner_label.as_str(),
                    self.reported(a),
                    self.reported(b)
                ),
            )?;
        }
        Ok(())
    }

    fn inventory(
        &mut self,
        s: &Session,
        owner: Entity,
        category: Concept,
        unit: Option<Classifier>,
    ) -> Checked<()> {
        let kind = self.kind(&category)?;
        if let (Some(u), Some(k)) = (&unit, &kind) {
            self.proof(Proof::TypeUnit(category.clone(), k.clone(), u.clone()))?;
        }
        let rows = self.quantities(s, &owner, std::slice::from_ref(&category))?;
        if self.out.verdict == Verdict::Conflict {
            return Ok(());
        }
        let mut groups: Vec<&Amount> = vec![];
        let mut overlap = false;
        let mut lines = vec![];
        let mut absent = vec![];
        let mut numbers = vec![];
        for row in rows.iter().filter(|a| a.in_group) {
            let Some(n) = row.count else { continue };
            let name = self.label(&row.id);
            if let Some(wanted) = &unit {
                if wanted != &row.unit {
                    self.note(false, format!("{name}ใช้หน่วยต่างกัน"))?;
                    continue;
                }
                for prior in &groups {
                    self.rule()?;
                    if !self.separate(&row.family, &prior.family)? {
                        overlap = true
                    }
                }
                groups.push(row);
                numbers.push(n)
            }
            if n == 0 {
                absent.push(self.reported(row));
            } else {
                lines.push(format!("{name} {n} {}", self.unit(&row.unit)));
            }
        }
        if !lines.is_empty() || !absent.is_empty() {
            if !lines.is_empty() {
                absent.insert(0, format!("มี{}", lines.join(" และ ")))
            }
            let category = self.label(&category);
            let who = self.owner_label.as_str();
            let mut answer = format!(
                "จากรายการ{category}ที่คุณรายงานและระบุจำนวนได้ {who}{}",
                absent.join(" และ")
            );
            if let Some(u) = unit {
                if overlap {
                    return self.note(false, format!("{answer} แต่รายการอาจซ้อนทับกัน จึงไม่บวกยอดรวม"));
                }
                let mut sum = 0u32;
                for n in numbers {
                    self.rule()?;
                    let Some(next) = sum.checked_add(n) else {
                        return self.note(false, "ผลรวมเกินขอบเขตจำนวนที่รองรับ".into());
                    };
                    self.proof(Proof::Add(sum, n, next))?;
                    sum = next;
                }
                self.out.total = Some(sum);
                answer.push_str(&format!(" รวม {sum} {}", self.unit(&u)));
            }
            self.note(true, answer)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct PublishedProof {
    pub turn: u64,
    pub revision: u64,
    pub reasoning: Reasoning,
}
impl Turn {
    // เลือกหมวดรากที่มีเส้นทางจากสิ่งที่กล่าวถึงและชนิดเดียวกันเพียงหมวดเดียว
    pub(super) fn inventory_topic(
        &mut self,
        k: &Knowledge,
        roles: &Roles,
        unit: Classifier,
    ) -> Checked<Option<Inquiry>> {
        let id = Concept(roles.item.clone());
        self.lookup()?;
        let Some(start) = k.nodes.get(&id) else {
            return Ok(None);
        };
        let mut queue = vec![id];
        let mut seen = Family::new();
        let mut roots = Family::new();
        while let Some(x) = queue.pop() {
            if !seen.insert(x.clone()) {
                continue;
            }
            self.lookup()?;
            let n = &k.nodes[&x];
            if n.kind != start.kind {
                continue;
            }
            if n.parents.is_empty() {
                roots.insert(x);
            }
            for parent in &n.parents {
                charge(
                    &mut self.reason_work.traversal,
                    self.reason_limits.traversal,
                    "limit.graph",
                )?;
                queue.push(parent.clone())
            }
        }
        if roots.len() != 1 {
            return Ok(None);
        }
        Ok(Some(Inquiry::Inventory {
            owner: roles.owner.clone(),
            category: roots.pop_first().unwrap(),
            unit: Some(unit),
        }))
    }
}

#[cfg(test)]
mod cu1c_p2a {
    use super::*;

    const WHY: &str = "คุณรู้ได้ยังไง";
    const ISA: &str = "หนังสือเป็นสัตว์ไหม";
    const PROPERTY: &str = "ปลาร้องอย่างไร";

    fn unknown(e: &Engine, s: &mut Session, raw: &str) -> Turn {
        let mut sent = String::new();
        let t = e
            .turn_with_output(s, raw, |line| {
                sent.push_str(line);
                Ok::<_, ()>(())
            })
            .unwrap();
        assert_eq!(sent, t.response);
        assert_eq!(t.input, raw);
        assert_eq!(t.status, Status::Understood);
        assert_eq!(t.plan, Plan::Reasoned(Verdict::Unknown));
        assert_eq!(t.revision_before, t.revision_after);
        assert_eq!(t.context_before + 1, t.context_after);
        assert!(s.pending().is_none() && t.focus_after.is_none());
        let r = t.reasoning.as_ref().unwrap();
        assert_eq!(r.verdict, Verdict::Unknown);
        assert!(r.total.is_none() && r.findings.is_empty());
        assert_eq!(
            t.chosen.as_ref().unwrap().frame,
            Frame::Reason(r.query.clone())
        );
        t
    }

    fn category(t: &Turn, x: &str, y: &str) {
        let r = t.reasoning.as_ref().unwrap();
        let Inquiry::IsA(a, b) = &r.query else {
            panic!()
        };
        assert!(
            r.trace
                .contains(&Proof::Classified(a.clone(), b.clone(), Verdict::Unknown))
        );
        assert!(r.limitations.is_empty());
        let line = &t.response;
        assert!(
            line.starts_with("ยังไม่ทราบ") && line.contains("หรือไม่"),
            "{line}"
        );
        assert!(line.contains(&format!("{x}จัดเป็น{y}")), "{line}");
        assert!(!line.contains("ไม่ใช่") && !line.contains("ไม่เป็น"));
    }

    fn missing(t: &Turn, key: &str, subject: &str, label: &str) {
        let r = t.reasoning.as_ref().unwrap();
        assert!(matches!(&r.query, Inquiry::Property(_, k) if k == key));
        assert_eq!(r.limitations.len(), 1);
        let detail = &r.limitations[0];
        assert!(detail.contains(label) && detail.contains(subject));
        assert_eq!(t.response.matches(detail).count(), 1);
        assert_eq!(t.response.matches("ยัง").count(), 1, "{}", t.response);
        assert!(!t.response.contains("ไม่มีเสียง") && !t.response.contains("หรือไม่"));
    }

    #[test]
    fn direction_and_open_world() {
        for (q, x, y) in [
            (ISA, "หนังสือ", "สัตว์"),
            ("สัตว์เป็นหนังสือไหม", "สัตว์", "หนังสือ"),
            ("สัตว์เป็นแมวไหม", "สัตว์", "แมว"),
        ] {
            category(
                &unknown(&Engine::default(), &mut Session::default(), q),
                x,
                y,
            );
        }
    }

    #[test]
    fn specific_limitation() {
        for (raw, x) in [(PROPERTY, "ปลา"), ("วาฬร้องอย่างไร", "วาฬ")]
        {
            missing(
                &unknown(&Engine::default(), &mut Session::default(), raw),
                "voice",
                x,
                "เสียงร้องโดยทั่วไป",
            );
        }
    }

    #[test]
    fn transfer_and_order() {
        let words = "นก noun bird animal\nวิหค noun bird animal\nเปล่ง attribute tone -";
        let kb = "concept bird living นก\nattribute tone local ระดับเสียง";
        let reverse = |s: &str| s.lines().rev().collect::<Vec<_>>().join("\n");
        for (w, k) in [(words.into(), kb.into()), (reverse(words), reverse(kb))] {
            let e = Engine::with_knowledge(&w, &k)
                .unwrap()
                .with_production_semantics();
            let s = &mut Session::default();
            let t = unknown(&e, s, "วิหคเป็นปลาไหม");
            assert_eq!(
                t.reasoning.as_ref().unwrap().query,
                Inquiry::IsA("bird".into(), "fish".into())
            );
            category(&t, "นก", "ปลา");
            let p = unknown(&e, s, "วิหคเปล่งอย่างไร");
            missing(&p, "tone", "นก", "ระดับเสียง");
            let follow = e.turn(s, WHY);
            assert_eq!(
                follow.proof_source,
                Some((p.context_after, p.revision_after))
            );
            assert!(follow.response.contains("ระดับเสียงของนก"));
        }
    }

    #[test]
    fn category_explanation() {
        historical(ISA);
    }
    #[test]
    fn property_explanation() {
        historical(PROPERTY);
    }
    fn historical(q: &str) {
        let e = Engine::default();
        let s = &mut Session::default();
        e.turn(s, "ผมมีแมวสองตัว");
        let t = unknown(&e, s, q);
        let r = t.reasoning.unwrap();
        let other = Engine::with_knowledge("", "isa book animal\nproperty fish voice จิ๊บ").unwrap();
        let follow = other.turn(s, WHY);
        assert_eq!(follow.plan, Plan::Explain);
        assert_eq!(
            follow.proof_source,
            Some((t.context_after, t.revision_after))
        );
        let old = follow.reasoning.unwrap();
        assert_eq!(old.query, r.query);
        assert_eq!(old.trace, r.trace);
        assert_eq!(old.verdict, Verdict::Unknown);
        assert_eq!(old.limitations, r.limitations);
        let line = follow.response;
        assert!(line.contains("รอบที่ 2") && !line.contains("จิ๊บ"));
        assert!(!line.contains("ยังไม่ทราบจากข้อมูลที่มี"), "{line}");
        if q == ISA {
            assert!(line.contains("หลักฐาน") && line.contains("จัดหมวด"));
        } else {
            assert!(line.contains(&r.limitations[0]));
            assert_eq!(line.matches("ยัง").count(), 1);
        }
    }

    #[test]
    fn no_publication_or_cross_session() {
        let e = Engine::default();
        let s = &mut Session::default();
        for raw in [ISA, PROPERTY] {
            unknown(&e, s, raw);
            assert!(e.turn_with_output(s, raw, |_| Err(())).is_err());
            assert!(e.turn(s, WHY).proof_source.is_none());
            unknown(&e, s, raw);
            assert!(e.turn(&mut Session::default(), WHY).proof_source.is_none());
            s.reset();
            assert!(e.turn(s, WHY).proof_source.is_none());
        }
    }

    #[test]
    fn verdict_controls() {
        for (extra, q, v, prefix) in [
            ("", "แมวเป็นสัตว์ไหม", Verdict::Entailed, "ใช่"),
            ("", "วาฬเป็นปลาไหม", Verdict::Contradicted, "ไม่ใช่"),
            (
                "isa whale fish",
                "วาฬเป็นปลาไหม",
                Verdict::Conflict,
                "พบหลักฐานขัดกัน",
            ),
            (
                "property fish voice จิ๊บ",
                PROPERTY,
                Verdict::Entailed,
                "เสียงร้อง",
            ),
            (
                "isa whale fish",
                "วาฬร้องอย่างไร",
                Verdict::Conflict,
                "พบหลักฐานขัดกัน",
            ),
        ] {
            let t = Engine::with_knowledge("", extra)
                .unwrap()
                .turn(&mut Session::default(), q);
            assert_eq!(t.plan, Plan::Reasoned(v));
            assert!(t.response.starts_with(prefix));
        }
    }

    #[test]
    fn admission_and_budget() {
        let e = Engine::default();
        let s = &mut Session::default();
        let p = e.turn(s, "ปลาเป็นสัตว์ไหม QZ");
        assert_eq!(p.status, Status::Partial);
        assert!(p.reasoning.is_none());
        let a = Engine::with_resources("แมว noun unknown animal")
            .unwrap()
            .turn(s, "แมวเป็นสัตว์ไหม");
        assert_eq!(a.status, Status::Ambiguous);
        assert!(a.reasoning.is_none());
        for raw in [ISA, PROPERTY] {
            let mut w = unknown(&e, s, raw).reason_work;
            if raw == ISA {
                w.trace -= 1;
            } else {
                w.conclusions -= 1;
            }
            let t = Engine::default().with_reasoning_limits(w).turn(s, raw);
            assert_eq!(t.status, Status::Incomplete);
            assert_eq!(t.plan, Plan::Retry);
            assert!(t.reasoning.is_none() && !t.response.contains("ยังไม่ทราบ"));
            assert!(e.turn(s, WHY).proof_source.is_none());
        }
    }

    #[test]
    fn rejected_plan_never_discloses_content() {
        let e = Engine::default();
        for raw in [ISA, PROPERTY] {
            let s = Session::default();
            let (mut t, labels) = e.analyze_for_output(&s, raw);
            assert_eq!(labels.is_some(), raw == ISA);
            let (plan, delta) = prepare(&t, &s);
            assert_eq!(plan, Plan::Reasoned(Verdict::Unknown));
            t.plan = plan;
            let rejected = e.finish_with_labels(&mut Session::default(), t, delta, labels);
            assert_eq!(rejected.plan, Plan::Retry);
            assert!(rejected.rules.contains(&"memory.rejected"));
            assert!(!rejected.response.contains("หนังสือ") && !rejected.response.contains("เสียงร้อง"));
        }
    }
}

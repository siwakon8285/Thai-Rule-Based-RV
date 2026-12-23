use super::Turn;
use Class::*;
use std::{collections::BTreeMap, ops::Range};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Manner,
    Modifier,
    QuestionObject,
    Refer,
    Uncertainty,
    Why,
    ReasonLink,
    Answer,
    Demonstrative,
    Know,
    Use,
    Data,
    Additional,
    Reply,
    Caution,
    Property,
    Feature,
    TopicMarker,
    Pair,
    Compare,
    How,
    Total,
    Which,
    Greater,
    Relation,
    Possessive,
    Owner,
    Pronoun,
    Verb,
    Negation,
    Condition,
    Correction,
    Query,
    Question,
    Particle,
    Social,
    Understand,
    Relative,
    Speech,
    Address,
    Name,
    Rename,
    Former,
    Recall,
    Label,
    Quoted,
    Boundary,
    Changed,
    Link,
    Copula,
    Who,
    What,
    Ability,
    Action,
    Modal,
    List,
    Feel,
    State,
    Activity,
    Motion,
    Transitive,
    Phenomenon,
    Natural,
    EventDegree,
    Care,
    Transfer,
    PartyMarker,
    TransferCheck,
    Object,
    Place,
    Time,
    Degree,
    Operator,
    Noun,
    Classifier,
    Number,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Transformation {
    #[default]
    Direct,
    Short,
    Colloquial,
    Typo,
    Elongated(usize),
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Evidence {
    pub transformation: Transformation,
    pub span: Range<usize>,
    pub surface: String,
    pub class: Class,
    pub concept: String,
    pub compatibility: Option<String>,
}

#[derive(Default)]
struct Node {
    children: BTreeMap<char, usize>,
    entries: Vec<usize>,
}
pub struct Lexicon {
    rows: Vec<Evidence>,
    nodes: Vec<Node>,
}

impl std::fmt::Debug for Lexicon {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Lexicon")
            .field("entries", &self.rows.len())
            .finish()
    }
}

fn identifier(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

impl Evidence {
    pub(super) fn care_relation(&self) -> Option<(&str, &str)> {
        if self.class != Activity {
            return None;
        }
        let (predicate, theme) = self
            .compatibility
            .as_deref()?
            .strip_prefix("care:")?
            .split_once(':')?;
        (identifier(predicate) && identifier(theme)).then_some((predicate, theme))
    }
}

impl Lexicon {
    // เทียบหลักฐานคำถามกลับกับรายการเดิมที่ปลายขอบเดียว ไม่สร้าง lattice ซ้ำ
    pub(super) fn supports_clarification(&self, word: &Evidence) -> bool {
        let mut pos = 0;
        for ch in word.surface.chars() {
            let Some(&next) = self.nodes[pos].children.get(&ch) else {
                return false;
            };
            pos = next;
        }
        self.nodes[pos].entries.iter().any(|&row| {
            let source = &self.rows[row];
            source.class == word.class
                && source.concept == word.concept
                && source.compatibility == word.compatibility
                && source.transformation == word.transformation
        })
    }

    // เทียบชื่อทั้งป้ายกับปลายทางใน Trie เท่านั้น ไม่สแกนคำย่อยในเครื่องหมาย
    pub(super) fn exact_owners<'a>(
        &'a self,
        label: &str,
        turn: &mut Turn,
    ) -> Result<Vec<&'a str>, &'static str> {
        let mut owners = Vec::new();
        self.visit_exact(
            label,
            || turn.memory_step(),
            |e| {
                if e.class == Owner {
                    owners.push(e.concept.as_str());
                }
            },
        )?;
        Ok(owners)
    }

    // Grounding และการแสดงชื่อเดิน Trie เดียวกัน แต่คิดงบแยกกัน
    pub(super) fn visit_exact<'a>(
        &'a self,
        label: &str,
        mut step: impl FnMut() -> Result<(), &'static str>,
        mut visit: impl FnMut(&'a Evidence),
    ) -> Result<(), &'static str> {
        let mut pos = 0;
        for ch in label.chars() {
            step()?;
            let Some(&next) = self.nodes[pos].children.get(&ch) else {
                return Ok(());
            };
            pos = next;
        }
        for &row in &self.nodes[pos].entries {
            step()?;
            visit(&self.rows[row]);
        }
        Ok(())
    }

    pub fn load(extra: &str) -> Result<Self, String> {
        let mut rows: Vec<Evidence> = vec![];
        for line in include_str!("../resources/thai.txt")
            .lines()
            .chain(extra.lines())
        {
            let fields: Vec<_> = line.split_whitespace().collect();
            if fields.is_empty() {
                continue;
            }
            let error = || format!("รูปแบบรายการคำไม่ถูกต้อง {line:?}");
            let [surface, kind, id, link, ref form @ ..] = fields[..] else {
                return Err(error());
            };
            let class = match (kind, id) {
                ("additional", "another") => Additional,
                ("refer", "identify") => Refer,
                ("manner", "brief") => Manner,
                ("modifier", "habitat") => Modifier,
                ("question_object", "inquiry") => QuestionObject,
                ("reply", "yes" | "no" | "cancel") => Reply,
                ("caution", "possible") => Caution,
                ("property", "attributes") => Property,
                ("attribute", _) => Feature,
                ("topic", "resumptive") => TopicMarker,
                ("pair", "pair") => Pair,
                ("compare", "common" | "difference") => Compare,
                ("how", "how") => How,
                ("total", "sum") => Total,
                ("which", "which") => Which,
                ("greater", "more") => Greater,
                ("owner", _) => Owner,
                ("relation", _) => Relation,
                ("possessive", "of") => Possessive,
                ("pronoun", "third") => Pronoun,
                ("verb", "possess") => Verb,
                ("negation", "not" | "deny" | "attenuated") => Negation,
                ("condition", "if") => Condition,
                ("correction", "replace") => Correction,
                ("query", "how_many") => Query,
                ("question", "polar" | "mark") => Question,
                (
                    "particle",
                    "friendly" | "rough" | "polite" | "ask" | "soft" | "soft_polite" | "soft_ask",
                ) => Particle,
                ("social", "greet" | "thanks" | "ack" | "opening") => Social,
                ("understand", "understand") => Understand,
                ("relative", "relative") => Relative,
                ("speech", "speak") => Speech,
                ("address", "assistant") => Address,
                ("name", "name") => Name,
                ("rename", "rename") => Rename,
                ("former", "former") => Former,
                ("recall", "remember") => Recall,
                ("uncertainty", "unknown") => Uncertainty,
                ("why", "reason") => Why,
                ("link_reason", "cause") => ReasonLink,
                ("answer", "respond") => Answer,
                ("demonstrative", "prior") => Demonstrative,
                ("know", "know") => Know,
                ("use", "use") => Use,
                ("data", "evidence") => Data,
                ("boundary", "join" | "next" | "contrast" | "alternative" | "cause") => Boundary,
                ("aspect", "changed") => Changed,
                ("link", "called") => Link,
                ("copula", "is") => Copula,
                ("who", "who") => Who,
                ("what", "what") => What,
                ("ability", "capabilities") => Ability,
                ("action", "perform" | "assist") => Action,
                ("modal", "can" | "skill") => Modal,
                ("range", "list") => List,
                ("feel", "feel") => Feel,
                ("state", _) => State,
                ("activity", _) => Activity,
                ("motion", _) => Motion,
                ("transitive", _) => Transitive,
                ("object", _) => Object,
                ("place", _) => Place,
                ("time", "past" | "present" | "future" | "today") => Time,
                ("degree", "high" | "low") => Degree,
                (
                    "operator",
                    "obligation" | "possible" | "possible_future" | "prospective" | "intend"
                    | "desire" | "prefer",
                ) => Operator,
                ("noun", _) => Noun,
                ("classifier", _) => Classifier,
                ("number", n)
                    if n.bytes().all(|b| b.is_ascii_digit()) && n.parse::<u32>().is_ok() =>
                {
                    Number
                }
                _ => return Err(error()),
            };
            let valid_link = match (class, link) {
                (Activity, _) | (State, "ambient") | (Place, "household") => true,
                (Noun | Transitive | Object, _) => identifier(link),
                _ => link == "-",
            };
            if !identifier(id)
                || !valid_link
                || surface.starts_with(is_digit)
                || rows.iter().any(|r| {
                    r.class == class
                        && ((r.surface == surface && r.concept == id)
                            || (matches!(class, Noun | Transitive | Object)
                                && r.concept == id
                                && r.compatibility.as_deref() != Some(link)))
                })
            {
                return Err(error());
            }
            let transformation = match (form, class) {
                ([], _) => Transformation::Direct,
                (["short"], Social | What) => Transformation::Short,
                (["colloquial"], Social | Particle | Question) => Transformation::Colloquial,
                (["typo"], Social) => Transformation::Typo,
                (["stretch"], Social | Particle) if id == "polite" || id == "ack" => {
                    Transformation::Elongated(0)
                }
                _ => return Err(error()),
            };
            rows.push(Evidence {
                transformation,
                span: 0..0,
                surface: surface.into(),
                class,
                concept: id.into(),
                compatibility: (link != "-").then(|| link.into()),
            });
        }
        for r in &rows {
            if let Some(c) = &r.compatibility
                && r.class == Noun
                && !rows
                    .iter()
                    .any(|x| x.class == Classifier && x.concept == *c)
            {
                return Err(format!("ไม่พบลักษณนาม {c}"));
            }
        }
        // แยกกลุ่มความเข้ากันได้ก่อนสร้าง lattice เพื่อไม่ให้คำชี้ฝ่ายเป็นกรรมทั่วไป
        for row in &mut rows {
            row.class = match (row.class, row.compatibility.as_deref()) {
                (Object, Some(k)) if k.starts_with("weather_") => Phenomenon,
                (Transitive, Some(k)) if k.starts_with("weather_") => Natural,
                (Object, Some("event_degree")) if row.concept == "high" => EventDegree,
                (Transitive, Some(k)) if k.starts_with("care_") => Care,
                (Transitive, Some("transfer_out" | "transfer_in")) => Transfer,
                (Object, Some("transfer_check")) => TransferCheck,
                (Object, Some("transfer_to" | "transfer_from")) => PartyMarker,
                _ => row.class,
            };
        }
        // ตรวจหลังจำแนกชนิดทุกแถวแล้ว เพื่อให้คำประกาศอยู่ก่อนหรือหลังคำอ้างอิงได้
        let mut declarations = BTreeMap::new();
        for row in rows
            .iter()
            .filter(|r| r.class == Activity && r.compatibility.is_some())
        {
            let invalid = || format!("ความสัมพันธ์กิจกรรมไม่ถูกต้อง {}", row.concept);
            let (predicate, theme) = row.care_relation().ok_or_else(invalid)?;
            let group = rows
                .iter()
                .find(|r| r.class == Care && r.concept == predicate)
                .and_then(|r| r.compatibility.as_deref()?.strip_prefix("care_"))
                .ok_or_else(invalid)?;
            if !rows.iter().any(|r| {
                r.class == Noun && r.concept == theme && r.compatibility.as_deref() == Some(group)
            }) || declarations
                .insert(&row.concept, (predicate, theme))
                .is_some_and(|old| old != (predicate, theme))
            {
                return Err(invalid());
            }
        }
        let mut nodes = vec![Node::default()];
        for (row, entry) in rows.iter().enumerate() {
            let mut pos = 0;
            for ch in entry.surface.chars() {
                let next = nodes.len();
                pos = *nodes[pos].children.entry(ch).or_insert(next);
                if pos == next {
                    nodes.push(Node::default());
                }
            }
            nodes[pos].entries.push(row);
        }
        Ok(Self { rows, nodes })
    }
    pub(super) fn feature_keys(&self) -> impl Iterator<Item = &str> {
        self.rows
            .iter()
            .filter(|r| r.class == Feature)
            .map(|r| r.concept.as_str())
    }
    pub(super) fn has_classifier(&self, id: &str) -> bool {
        self.rows
            .iter()
            .any(|e| e.class == Classifier && e.concept == id)
    }
    pub(super) fn noun(&self, id: &str, label: &str) -> Option<&Evidence> {
        self.rows
            .iter()
            .find(|r| r.class == Noun && r.concept == id && r.surface == label)
    }
    // ใช้กับการแสดงผลเท่านั้น ตรวจทุกปลายคำตั้งแต่ต้นป้าย
    // แม้รูปสั้นกับรูปยาวจะอยู่คนละชนิดคำ คืน None ถ้าเดินไม่ครบ
    pub(super) fn matches_response_prefix(
        &self,
        name: &str,
        budget: &mut usize,
        matches: impl Fn(&Evidence) -> bool,
    ) -> Option<bool> {
        let mut node = &self.nodes[0];
        for ch in name.chars() {
            *budget = budget.checked_sub(1)?;
            let Some(&next) = node.children.get(&ch) else {
                break;
            };
            node = &self.nodes[next];
            for &row in &node.entries {
                *budget = budget.checked_sub(1)?;
                if matches(&self.rows[row]) {
                    return Some(true);
                }
            }
        }
        Some(false)
    }

    pub(super) fn response_words(&self) -> impl Iterator<Item = &Evidence> {
        self.rows.iter()
    }

    pub fn label<'a>(&'a self, class: Class, id: &'a str) -> &'a str {
        self.rows
            .iter()
            .find(|r| r.class == class && r.concept == id)
            .map_or(id, |r| r.surface.as_str())
    }
    pub fn scan(&self, input: &str, t: &mut Turn) -> Result<(), &'static str> {
        let mut starts = input.char_indices().peekable();
        while let Some((i, c)) = starts.next() {
            t.scan_step()?;
            if c.is_whitespace() {
                continue;
            }
            // ข้อความในเครื่องหมายเป็นป้ายกำกับทึบ ไม่วิเคราะห์ความหมายภายใน
            if c == '«' {
                let from = i + c.len_utf8();
                let mut probe = starts.clone();
                while let Some((at, ch)) = probe.next() {
                    let offset = at - from;
                    t.scan_step()?;
                    if offset > 128 || ch == '«' || ch.is_control() || ch == '\u{200b}' {
                        break;
                    }
                    if ch == '»' {
                        let label = &input[from..from + offset];
                        if !label.trim().is_empty() {
                            let end = from + offset + ch.len_utf8();
                            t.edge_slot()?;
                            t.evidence.push(Evidence {
                                transformation: Transformation::Direct,
                                span: i..end,
                                surface: input[i..end].into(),
                                concept: label.into(),
                                class: Quoted,
                                compatibility: None,
                            });
                            // ย้ายจุดเริ่มสแกนหลังขอบปิด เฉพาะเมื่ออ่านครบและนับงบแล้ว
                            starts = probe;
                        }
                        break;
                    }
                }
            }
            if is_digit(c) {
                let mut end = i + c.len_utf8();
                let mut number = Some(digit_value(c));
                while let Some(&(j, d)) = starts.peek().filter(|(_, d)| is_digit(*d)) {
                    t.scan_step()?;
                    starts.next();
                    end = j + d.len_utf8();
                    number = number.and_then(|n| n.checked_mul(10)?.checked_add(digit_value(d)));
                }
                if let Some(n) = number {
                    t.edge_slot()?;
                    t.evidence.push(Evidence {
                        transformation: Transformation::Direct,
                        span: i..end,
                        surface: input[i..end].into(),
                        class: Number,
                        concept: n.to_string(),
                        compatibility: None,
                    });
                }
                continue;
            }
            // เก็บทุกรูปที่จบระหว่างทาง แม้จะมีคำที่ยาวกว่าต่อจากตำแหน่งเดียวกัน
            let mut node = &self.nodes[0];
            for (offset, ch) in input[i..].char_indices() {
                if offset > 0 {
                    t.scan_step()?;
                }
                if matches!(ch, '«' | '»') {
                    break;
                }
                let Some(&next) = node.children.get(&ch) else {
                    break;
                };
                node = &self.nodes[next];
                for &row in &node.entries {
                    let base = &self.rows[row];
                    let mut end = i + offset + ch.len_utf8();
                    let mut form = base.transformation;
                    loop {
                        t.edge_slot()?;
                        if form != Transformation::Direct {
                            if t.variations >= 64 {
                                return Err("limit.variations");
                            }
                            t.variations += 1;
                        }
                        t.evidence.push(Evidence {
                            span: i..end,
                            surface: input[i..end].into(),
                            transformation: form,
                            ..base.clone()
                        });
                        let Transformation::Elongated(n) = form else {
                            break;
                        };
                        t.scan_step()?;
                        if !input[end..].starts_with(ch) {
                            break;
                        }
                        if n == 6 {
                            return Err("limit.elongation");
                        }
                        end += ch.len_utf8();
                        form = Transformation::Elongated(n + 1);
                    }
                }
                if node.children.is_empty() {
                    break;
                }
            }
        }
        t.open_slots()
    }
}
impl Turn {
    // เพิ่มขอบเฉพาะรอบนี้ คงคำซ้อนทั้งหมดไว้ให้ทางอ่านเต็มตรวจเจตนา
    fn open_slots(&mut self) -> Result<(), &'static str> {
        let starts: std::collections::BTreeSet<_> = self
            .evidence
            .iter()
            .filter(|e| matches!(e.class, Name | Rename | Link))
            .map(|e| self.input.len() - self.input[e.span.end..].trim_start().len())
            .collect();
        let mut labels = vec![];
        for start in starts {
            // ชื่อที่มีขอบ Owner ตรงทั้งช่วงใช้ขอบจริงใน lattice โดยตรง
            let mut lexical_ends = Vec::new();
            let mut end = self.input.trim_end().len();
            for i in 0..self.evidence.len() {
                self.scan_step()?;
                let e = &self.evidence[i];
                if e.span.start < start || e.span.start >= end {
                    continue;
                }
                match e.class {
                    Particle | Question => end = self.input[..e.span.start].trim_end().len(),
                    Owner if e.span.start == start && e.concept != "speaker" => {
                        lexical_ends.push(e.span.end)
                    }
                    Owner | Pronoun | Verb | Condition | Operator | Negation | Link | Name
                    | Former | Rename | Boundary | What | Who | Time | Address | Correction
                    | Query | Copula | Social | Feel | Action | State | Activity | Transitive => {
                        end = start;
                        break;
                    }
                    _ => {}
                }
            }
            if end <= start || lexical_ends.contains(&end) {
                continue;
            }
            let word = &self.input[start..end];
            if word.chars().count() > 32
                || !word
                    .chars()
                    .all(|c| c.is_ascii_alphabetic() || matches!(c,'ก'..='ฺ'|'เ'..='๎'))
                || !word.starts_with(|c: char| {
                    c.is_ascii_alphabetic() || matches!(c,'ก'..='ฮ'|'เ'..='ไ')
                })
            {
                continue;
            }
            if self.evidence.len() + labels.len() >= self.edge_budget {
                return Err("limit.edges");
            }
            labels.push(Evidence {
                transformation: Transformation::Direct,
                span: start..end,
                surface: word.into(),
                class: Label,
                concept: word.into(),
                compatibility: None,
            });
        }
        if !labels.is_empty() {
            self.evidence.extend(labels);
            self.evidence.sort_by_key(|e| e.span.start);
        }
        Ok(())
    }
    pub(super) fn scan_step(&mut self) -> Result<(), &'static str> {
        if self.scan_steps >= self.scan_budget {
            return Err("limit.scan");
        }
        self.scan_steps += 1;
        Ok(())
    }
    fn edge_slot(&self) -> Result<(), &'static str> {
        if self.evidence.len() >= self.edge_budget {
            Err("limit.edges")
        } else {
            Ok(())
        }
    }
}
fn digit_value(c: char) -> u32 {
    c as u32 - if c.is_ascii() { '0' } else { '๐' } as u32
}
fn is_digit(c: char) -> bool {
    c.is_ascii_digit() || ('๐'..='๙').contains(&c)
}

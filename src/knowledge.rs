use super::*;
use std::collections::VecDeque;

/// รหัสอยู่ใน namespace ของ Noun เท่านั้น
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Concept(pub String);
impl From<&str> for Concept {
    fn from(id: &str) -> Self {
        Self(id.into())
    }
}
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SemanticType(pub String);
#[derive(Default)]
pub(super) struct Knowledge {
    pub nodes: BTreeMap<Concept, Node>,
    pub units: BTreeMap<SemanticType, Classifier>,
    pub attributes: BTreeMap<String, AttributePolicy>,
}
pub(super) struct Node {
    pub kind: SemanticType,
    pub label: String,
    pub parents: BTreeSet<Concept>,
    pub excludes: BTreeSet<Concept>,
    pub values: BTreeMap<String, String>,
}
pub(super) struct AttributePolicy {
    pub inherit: bool,
    pub label: String,
}
impl Knowledge {
    pub fn load(lex: &Lexicon, extra: &str) -> Result<Self, String> {
        let mut k = Self::default();
        let mut relations = vec![];
        for line in include_str!("../resources/knowledge.txt")
            .lines()
            .chain(extra.lines())
        {
            let fields: Vec<_> = line.split_whitespace().collect();
            let bad = || format!("รายการความรู้ผิดรูปหรือซ้ำ {line}");
            if fields
                .iter()
                .any(|s| s.len() > 128 || s.chars().any(char::is_control))
            {
                return Err(bad());
            }
            match fields[..] {
                [] => continue,
                ["concept", id, kind, label] => {
                    lex.noun(id, label).ok_or_else(bad)?;
                    let node = Node {
                        kind: SemanticType(kind.into()),
                        label: label.into(),
                        parents: BTreeSet::new(),
                        excludes: BTreeSet::new(),
                        values: BTreeMap::new(),
                    };
                    if k.nodes.insert(id.into(), node).is_some() {
                        return Err(bad());
                    }
                }
                ["unit", kind, unit] => {
                    if !lex.has_classifier(unit)
                        || k.units
                            .insert(SemanticType(kind.into()), Classifier(unit.into()))
                            .is_some()
                    {
                        return Err(bad());
                    }
                }
                ["attribute", id, policy @ ("inherit" | "local"), label] => {
                    if k.attributes
                        .insert(
                            id.into(),
                            AttributePolicy {
                                inherit: policy == "inherit",
                                label: label.into(),
                            },
                        )
                        .is_some()
                    {
                        return Err(bad());
                    }
                }
                ["isa" | "disjoint" | "property", ..] => relations.push(line),
                _ => return Err(bad()),
            }
        }
        for key in lex.feature_keys() {
            if !k.attributes.contains_key(key) {
                return Err(format!("ไม่พบคุณสมบัติ {key} ในคลังความรู้"));
            }
        }
        for (id, node) in &k.nodes {
            let unit = k
                .units
                .get(&node.kind)
                .ok_or_else(|| format!("ไม่พบชนิด {:?}", node.kind))?;
            if lex
                .noun(&id.0, &node.label)
                .and_then(|e| e.compatibility.as_ref())
                != Some(&unit.0)
            {
                return Err(format!("หน่วยไม่ตรงกับชนิดของ {}", node.label));
            }
        }
        for line in relations {
            let fields: Vec<_> = line.split_whitespace().collect();
            let bad = || format!("ความสัมพันธ์ซ้ำ ขัดกัน หรืออ้างอิงผิด {line}");
            match fields[..] {
                [rel @ ("isa" | "disjoint"), a, b] => {
                    let (a, b) = (Concept::from(a), Concept::from(b));
                    if a == b || !k.nodes.contains_key(&b) {
                        return Err(bad());
                    }
                    let node = k.nodes.get_mut(&a).ok_or_else(bad)?;
                    if rel == "isa" {
                        if !node.parents.insert(b) {
                            return Err(bad());
                        }
                    } else {
                        if !node.excludes.insert(b.clone()) {
                            return Err(bad());
                        }
                        k.nodes.get_mut(&b).unwrap().excludes.insert(a);
                    }
                }
                ["property", id, key, v] if k.attributes.contains_key(key) => {
                    let node = k.nodes.get_mut(&Concept::from(id)).ok_or_else(bad)?;
                    if node.values.insert(key.into(), v.into()).is_some() {
                        return Err(bad());
                    }
                }
                _ => return Err(bad()),
            }
        }
        // ตัดยอดที่ไม่มีลูกออกทีละชั้น ตรวจวงจรโดยไม่ใช้ call stack
        let mut children: BTreeMap<_, usize> = k.nodes.keys().map(|id| (id, 0)).collect();
        for n in k.nodes.values() {
            for p in &n.parents {
                *children.get_mut(p).unwrap() += 1;
            }
        }
        let mut leaves: VecDeque<_> = children
            .iter()
            .filter_map(|(&id, &n)| (n == 0).then_some(id))
            .collect();
        let mut visited = 0;
        while let Some(id) = leaves.pop_front() {
            visited += 1;
            for p in &k.nodes[id].parents {
                let n = children.get_mut(p).unwrap();
                *n -= 1;
                if *n == 0 {
                    leaves.push_back(p)
                }
            }
        }
        if visited != k.nodes.len() {
            return Err("พบวงจรใน isa".into());
        }
        Ok(k)
    }
}

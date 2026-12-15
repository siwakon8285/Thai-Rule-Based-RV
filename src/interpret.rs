use super::*;
use Class::{Condition, Correction, Negation, Noun, Number, Owner, Pronoun, Query, Question, Verb};

struct Search<'a> {
    turn: &'a mut Turn,
    snapshot: &'a Session,
    partial: bool,
}

pub(super) fn resolve(turn: &mut Turn, snapshot: &Session) {
    let mut search = Search {
        turn,
        snapshot,
        partial: false,
    };
    let complete = search.walk(0, &mut vec![]).is_ok();
    let t = search.turn;
    if complete {
        t.group_equivalent();
    }
    if !complete {
        t.status = Status::Incomplete;
        t.rules.push("limit.search");
    } else if t.candidates.len() > 1
        || (!t.candidates.is_empty() && (!t.issues.is_empty() || search.partial))
        || t.issues.iter().any(|issue| {
            matches!(issue, ReferenceIssue::TopicChanged)
                || (*issue == ReferenceIssue::NoAntecedent && !snapshot.people.is_empty())
        })
    {
        t.status = Status::Ambiguous;
        t.rules.push("resolve.ambiguous");
        for c in &mut t.candidates {
            c.decision = Decision::RejectedAmbiguous;
        }
    } else if let Some(c) = t.candidates.first_mut() {
        c.decision = Decision::Selected;
        t.chosen = Some(c.clone());
        t.status = Status::Understood;
        t.rules.push("resolve.unique");
    } else if search.partial && t.issues.is_empty() {
        t.status = Status::Partial;
        t.rules.push("quantity.missing_classifier");
    } else {
        t.rules.push("resolve.no_grounded_frame");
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
    let fact = s.facts.get(&roles);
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

impl Ending {
    // อ่านคำลงท้ายจากขวา เก็บคุณสมบัติของทั้งคำรวมและคำแยกไว้ก่อนเลือกเจตนา
    fn read<'a>(kinds: &[Class], token: impl Fn(usize) -> &'a Evidence) -> (usize, Self) {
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

    fn explicit_question(self) -> bool {
        self.question_mark || self.polar || self.confirmation == Confirmation::Question
    }
}

impl Search<'_> {
    fn step(&mut self) -> Result<(), ()> {
        if self.turn.steps >= self.turn.budget {
            return Err(());
        }
        self.turn.steps += 1;
        Ok(())
    }
    // ทุกเส้นทางต้องครอบคลุมข้อความยกเว้นช่องว่าง กฎยาวสุดมีเก้าคำ เก็บทุกทางเลือกไว้ก่อน
    fn walk(&mut self, offset: usize, path: &mut Vec<usize>) -> Result<(), ()> {
        self.step()?;
        let text = &self.turn.input;
        let start = text.len() - text[offset..].trim_start().len();
        if start == text.len() {
            return self.compose(path);
        }
        if path.len() == 9 {
            return Ok(());
        }
        let first = self.turn.evidence.partition_point(|e| e.span.start < start);
        for i in first..self.turn.evidence.len() {
            let edge = &self.turn.evidence[i];
            if edge.span.start != start {
                break;
            }
            path.push(i);
            self.walk(edge.span.end, path)?;
            path.pop();
        }
        Ok(())
    }
    fn compose(&mut self, path: &[usize]) -> Result<(), ()> {
        let t = &mut self.turn;
        let edges = &t.evidence;
        let kinds: Vec<_> = path.iter().map(|&i| edges[i].class).collect();
        let token = |i: usize| &edges[path[i]];
        let s = self.snapshot;
        let (end, ending) = Ending::read(&kinds, token);
        let kinds = &kinds[..end];
        if let Some((frame, act, rule)) = conversation(kinds, token, ending) {
            t.finish_candidate(Candidate {
                ending,
                frame,
                act,
                rules: vec![rule],
                scope: vec![],
                reference: Reference::DirectSpeech,
                focus_turn: None,
                fact_turn: None,
                edges: path.into(),
                alternatives: vec![],
                decision: Decision::RejectedIncomplete,
            });
            return Ok(());
        }
        if !ending.explicit_question() && kinds == [Correction, Number, Class::Classifier] {
            let classifier = Classifier(token(2).concept.clone());
            let quantity = Quantity::Exact(token(1).concept.parse().unwrap());
            let target = resolve_target(s, Mention::Focus, &classifier);
            t.add_possession(target, quantity, classifier, vec![], ending, path);
            return Ok(());
        }
        if !ending.explicit_question() && matches!(kinds, [Owner, Verb, Noun, Number]) {
            self.partial = true;
            return Ok(());
        }
        let conditional = kinds.first() == Some(&Condition);
        let start = usize::from(conditional);
        let body = &kinds[start..];
        if conditional && ending.explicit_question() {
            return Ok(());
        }
        let mut scope = vec![];
        if conditional {
            scope.push(Operator::Conditional)
        }
        let (noun, quantity) = match body {
            [Owner | Pronoun, Negation, Verb, Noun] => {
                scope.push(Operator::NegatePossession);
                (token(start + 3), Quantity::Exact(0))
            }
            [
                Owner | Pronoun,
                Verb,
                Noun,
                Number | Query,
                Class::Classifier,
            ] => {
                let noun = token(start + 2);
                if noun.compatibility.as_ref() != Some(&token(start + 4).concept) {
                    t.rules.push("classifier.incompatible");
                    return Ok(());
                }
                let amount = token(start + 3);
                let q = if amount.class == Number {
                    Quantity::Exact(amount.concept.parse().unwrap())
                } else if conditional || ending.polar {
                    return Ok(());
                } else {
                    Quantity::Requested
                };
                (noun, q)
            }
            _ => return Ok(()),
        };
        let owner = token(start);
        let mention = if owner.class == Pronoun {
            Mention::ThirdPerson(&noun.concept)
        } else {
            Mention::Named(&owner.concept, &noun.concept)
        };
        let classifier = Classifier(noun.compatibility.clone().unwrap());
        let target = resolve_target(s, mention, &classifier);
        t.add_possession(target, quantity, classifier, scope, ending, path);
        Ok(())
    }
}

// ใช้เส้นทางที่ครอบคลุมข้อความครบแล้วเท่านั้น ห้ามข้ามผู้กระทำ คำปฏิเสธ หรือเงื่อนไข
fn conversation<'a>(
    kinds: &[Class],
    token: impl Fn(usize) -> &'a Evidence,
    ending: Ending,
) -> Option<(Frame, Act, &'static str)> {
    use Class::{
        Ability, Action, Address, Copula, Feel, Link, List, Modal, Name, Social, State, What, Who,
    };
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
        [Owner, State] | [Owner, Feel, State]
            if !ending.explicit_question() && token(0).concept == "speaker" =>
        {
            return Some((
                Frame::State {
                    experiencer: Entity::Speaker,
                    condition: token(kinds.len() - 1).concept.clone(),
                },
                Act::Assert,
                "state.speaker",
            ));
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

impl Turn {
    // กรอบและขอบเขตชัดแล้วจึงแตกทางอ่านที่ยังเป็นได้ทั้งบอกและถาม
    fn finish_candidate(&mut self, mut c: Candidate) {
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
    }

    // รวมเฉพาะเมื่อกรอบ เจตนา ขอบเขต และที่มาของตัวอ้างตรงกัน เก็บเส้นทางคำเดิมทุกชุด
    fn group_equivalent(&mut self) {
        let mut merged = false;
        for c in std::mem::take(&mut self.candidates) {
            if let Some(existing) = self.candidates.iter_mut().find(|x| {
                x.frame == c.frame
                    && x.act == c.act
                    && x.ending == c.ending
                    && x.scope == c.scope
                    && x.reference == c.reference
                    && x.focus_turn == c.focus_turn
                    && x.fact_turn == c.fact_turn
                    && x.rules == c.rules
            }) {
                existing.alternatives.push(c.edges);
                merged = true;
            } else {
                self.candidates.push(c);
            }
        }
        if merged {
            self.rules.push("resolve.equivalent");
        }
    }

    fn add_possession(
        &mut self,
        target: Result<Target, ReferenceIssue>,
        quantity: Quantity,
        classifier: Classifier,
        scope: Vec<Operator>,
        ending: Ending,
        path: &[usize],
    ) {
        let target = match target {
            Ok(target) => target,
            Err(issue) => {
                self.issues.push(issue);
                return;
            }
        };
        let mut rules = vec![match target.reference {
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
        });
    }
}

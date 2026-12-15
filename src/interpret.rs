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

impl Search<'_> {
    fn step(&mut self) -> Result<(), ()> {
        if self.turn.steps >= self.turn.budget {
            return Err(());
        }
        self.turn.steps += 1;
        Ok(())
    }
    // ทุกเส้นทางต้องครอบคลุมข้อความยกเว้นช่องว่าง กฎยาวสุดมีหกคำ เก็บทุกทางเลือกไว้ก่อน
    fn walk(&mut self, offset: usize, path: &mut Vec<usize>) -> Result<(), ()> {
        self.step()?;
        let text = &self.turn.input;
        let start = text.len() - text[offset..].trim_start().len();
        if start == text.len() {
            return self.compose(path);
        }
        if path.len() == 6 {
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
        if kinds == [Correction, Number, Class::Classifier] {
            let classifier = Classifier(token(2).concept.clone());
            let quantity = Quantity::Exact(token(1).concept.parse().unwrap());
            let target = resolve_target(s, Mention::Focus, &classifier);
            t.add_candidate(target, quantity, classifier, vec![], Act::Correct, path);
            return Ok(());
        }
        if matches!(kinds.as_slice(), [Owner, Verb, Noun, Number]) {
            self.partial = true;
            return Ok(());
        }
        let conditional = kinds.first() == Some(&Condition);
        let start = usize::from(conditional);
        let body = &kinds[start..];
        let question = body.last() == Some(&Question);
        if conditional && question {
            return Ok(());
        }
        let body = &body[..body.len() - usize::from(question)];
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
                } else if conditional || (question && token(kinds.len() - 1).concept != "mark") {
                    return Ok(());
                } else {
                    Quantity::Requested
                };
                (noun, q)
            }
            _ => return Ok(()),
        };
        let act = if conditional {
            Act::Hypothesis
        } else if quantity == Quantity::Requested {
            Act::AskCount
        } else if question {
            Act::AskWhether
        } else {
            Act::Assert
        };
        let owner = token(start);
        let mention = if owner.class == Pronoun {
            Mention::ThirdPerson(&noun.concept)
        } else {
            Mention::Named(&owner.concept, &noun.concept)
        };
        let classifier = Classifier(noun.compatibility.clone().unwrap());
        let target = resolve_target(s, mention, &classifier);
        t.add_candidate(target, quantity, classifier, scope, act, path);
        Ok(())
    }
}

impl Turn {
    fn add_candidate(
        &mut self,
        target: Result<Target, ReferenceIssue>,
        quantity: Quantity,
        classifier: Classifier,
        scope: Vec<Operator>,
        act: Act,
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
            Reference::Explicit => "context.explicit",
            Reference::ThirdPerson => "context.third_person",
            Reference::Focus => "focus.replace",
        }];
        if act != Act::Correct {
            rules.push(if scope.contains(&Operator::NegatePossession) {
                "possess.absence"
            } else {
                "possess.quantity"
            });
        }
        rules.push(match act {
            Act::Hypothesis => "scope.conditional",
            Act::AskCount => "ask.quantity",
            Act::AskWhether => "ask.polar",
            Act::Assert => "report.direct",
            Act::Correct => "report.correct",
        });
        self.candidates.push(Candidate {
            frame: Possession {
                roles: target.roles,
                quantity,
                classifier,
            },
            reference: target.reference,
            focus_turn: target.focus_turn,
            fact_turn: target.fact_turn,
            scope,
            act,
            edges: path.into(),
            rules,
            // ยอมรับได้ต่อเมื่อค้นหาครบและเหลือคำอธิบายเดียว
            decision: Decision::RejectedIncomplete,
        });
    }
}

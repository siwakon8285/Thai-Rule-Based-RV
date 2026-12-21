use thai_rule_based_rv::*;

fn snapshot(s: &Session) -> Vec<(Key, Value, Option<Value>)> {
    s.memory()
        .map(|(k, v)| (k.clone(), v.current.clone(), v.previous.clone()))
        .collect()
}
fn readonly(e: &Engine, s: &mut Session, raw: &str) -> Turn {
    let before = snapshot(s);
    let t = e.turn(s, raw);
    assert_eq!(snapshot(s), before, "{raw}");
    assert_eq!(t.revision_before, t.revision_after);
    assert_eq!(t.context_before + 1, t.context_after);
    assert!(t.pending.is_none() && t.focus_after.is_none(), "{raw}");
    for w in &t.evidence {
        assert_eq!(raw.get(w.span.clone()), Some(w.surface.as_str()));
    }
    t
}
#[test]
fn contrast_then_limit_clears_every_result() {
    let e = Engine::default();
    let mut s = Session::default();
    for raw in ["ผมไม่เหนื่อย", "มาลีเหนื่อย", "สมชายเหนื่อย"]
    {
        e.turn(&mut s, raw);
    }
    let full = readonly(&e, &mut s, "ใครเหนื่อย");
    assert_eq!(
        (full.reports.len(), full.contrasts.len(), full.memory_steps),
        (2, 1, 4)
    );
    assert_eq!(full.contrasts[0].1.turn, 1);
    for n in [2, 3] {
        let t = readonly(&e.clone().with_memory_limits(n, 256), &mut s, "ใครเหนื่อย");
        assert_eq!(
            (t.status, t.plan, t.memory_steps),
            (Status::Incomplete, Plan::Retry, n)
        );
        assert!(
            t.query.is_none()
                && t.reports.is_empty()
                && t.contrasts.is_empty()
                && t.chosen.is_none()
        );
        assert!(!t.response.contains("มาลี"));
    }
}

#[test]
fn denial_of_degree_is_not_denial_of_predicate() {
    let e = Engine::default();
    for (raw, q) in [
        ("ผมไม่เหนื่อยมาก", "เหนื่อย"),
        ("ผมไม่ได้เหนื่อยมาก", "เหนื่อย"),
        ("ผมไม่ชอบกาแฟมาก", "ชอบกาแฟ"),
        ("ผมไม่ได้ชอบกาแฟมาก", "ชอบกาแฟ"),
    ] {
        let mut s = Session::default();
        let t = e.turn(&mut s, raw);
        assert_eq!(t.revision_after, 1, "{raw} {}", t.response);
        let c = t.chosen.unwrap();
        assert_eq!(c.act, Act::Assert);
        assert!(
            c.scope
                .starts_with(&[Operator::Negate, Operator::Intensity(Degree::High)])
        );
        for (prefix, degree, matches, opposite) in [
            ("", "", 0, 0),
            ("ไม่", "", 0, 0),
            ("", "มาก", 0, 1),
            ("ไม่", "มาก", 1, 0),
        ] {
            let r = readonly(&e, &mut s, &format!("ใคร{prefix}{q}{degree}"));
            assert_eq!(r.status, Status::Understood);
            assert_eq!(
                (r.reports.len(), r.contrasts.len()),
                (matches, opposite),
                "{raw} {}",
                r.input
            );
            if matches > 0 {
                assert!(r.response.contains(&format!("ไม่{q}มาก")));
            }
        }
    }
}

#[test]
fn reduced_degree_cannot_answer_plain_or_high() {
    let e = Engine::default();
    for stem in ["เหนื่อย", "ดี", "ชอบกาแฟ"] {
        let mut s = Session::default();
        let phrase = format!("ไม่ค่อย{stem}");
        let t = e.turn(&mut s, &format!("ผม{phrase}"));
        assert_eq!(
            (t.status, t.revision_after),
            (Status::Understood, 1),
            "{phrase}"
        );
        assert!(t.response.contains(&phrase));
        let c = t.chosen.unwrap();
        for q in [
            format!("ใคร{stem}"),
            format!("ใครไม่{stem}"),
            format!("ใคร{stem}มาก"),
            format!("ใครไม่{stem}มาก"),
        ] {
            let r = readonly(&e, &mut s, &q);
            assert_eq!(r.plan, Plan::Unknown);
            assert!(r.reports.is_empty() && r.contrasts.is_empty());
        }
        let q = readonly(&e, &mut s, &format!("ใคร{phrase}บ้าง"));
        assert_eq!(q.plan, Plan::Retrieved);
        assert_eq!(q.reports[0].1.scope, c.scope);
        assert_eq!(q.reports[0].1.source, Source::UserReported);
        assert!(q.response.contains(&phrase));
    }
}

#[test]
fn feel_survives_realization_and_historical_query() {
    let e = Engine::default();
    for part in ["ไม่ดี", "ไม่ค่อยดี", "ไม่ค่อยเหนื่อย"]
    {
        let mut s = Session::default();
        let t = e.turn(&mut s, &format!("ผมรู้สึก{part}"));
        assert!(t.response.contains(&format!("รู้สึก{part}")), "{}", t.response);
        let c = t.chosen.unwrap();
        assert!(
            c.anchors
                .iter()
                .any(|a| t.evidence[a.edge].class == Class::Feel)
        );
        let r = readonly(&e, &mut s, &format!("ผมรู้สึก{part}ไหม"));
        assert_eq!(r.plan, Plan::Historical);
        assert!(r.response.contains(part) && r.response.contains("ยังยืนยัน"));
    }
}

#[test]
fn phatic_contact_never_writes_a_condition() {
    let e = Engine::default();
    for raw in ["ดีครับ", "ดีคับ", "ดีค้าบบ", "ดีจ้า", "ว่าไง", "ทักครับ"]
    {
        let mut s = Session::default();
        let t = readonly(&e, &mut s, raw);
        assert_eq!(t.plan, Plan::Greet, "{raw}");
        let c = t.chosen.unwrap();
        assert_eq!((c.frame, c.act), (Frame::Contact, Act::Greet));
        e.turn(&mut s, "ผมมีแมวสองตัว");
        readonly(&e, &mut s, raw);
        assert_eq!(e.turn(&mut s, "แก้เป็นสามตัว").revision_after, 1);
    }
    let mut s = Session::default();
    assert!(matches!(e.turn(&mut s, "ผมรู้สึกดี").plan, Plan::Reflect(_)));
    assert_ne!(readonly(&e, &mut s, "ดีครับ").plan, Plan::Greet);
    s.reset();
    assert_eq!(readonly(&e, &mut s, "ดีครับ").plan, Plan::Greet);
}

#[test]
fn understanding_question_is_bounded_to_current_evidence() {
    let e = Engine::default();
    for raw in ["คุณเข้าใจที่ผมพูดไหม", "คุณเข้าใจที่ฉันพูดไหมครับ"]
    {
        let mut s = Session::default();
        e.turn(&mut s, "ซอร์ก");
        let t = readonly(&e, &mut s, raw);
        assert_eq!(t.status, Status::Understood);
        let c = t.chosen.unwrap();
        assert_eq!(c.act, Act::AskWhether);
        assert!(
            t.response.contains("คำถาม")
                && t.response.contains("ก่อนหน้า")
                && !t.response.contains("เข้าใจแล้ว")
        );
    }
}

#[test]
fn contrast_boundaries_preserve_two_local_scopes() {
    let e = Engine::default();
    for (raw, a, b) in [
        (
            "ผมเหนื่อยแต่มาลีไม่เหนื่อย",
            Entity::Speaker,
            Some(Entity::Person("malee".into())),
        ),
        (
            "มาลีเหนื่อยแต่ผมไม่เหนื่อย",
            Entity::Person("malee".into()),
            Some(Entity::Speaker),
        ),
        ("เมื่อวานผมเหนื่อยแต่วันนี้ไม่เหนื่อย", Entity::Speaker, None),
        (
            "ผมชอบกาแฟแต่มาลีไม่ชอบกาแฟ",
            Entity::Speaker,
            Some(Entity::Person("malee".into())),
        ),
    ] {
        let mut s = Session::default();
        e.turn(&mut s, "ผมมีแมวสองตัว");
        let t = readonly(&e, &mut s, raw);
        assert_eq!(t.status, Status::Partial, "{raw}");
        let [left, right] = &t.clauses[0];
        assert_eq!(left.actor, Some(a));
        assert_eq!(right.actor, b);
        assert!(!left.scope.contains(&Operator::Negate) && right.scope.contains(&Operator::Negate));
        assert!(right.relation.is_some());
        assert_eq!(raw[left.span.end..right.span.start].trim(), "แต่");
        assert!(t.response.contains("ยังไม่ได้บันทึก"));
        if b.is_none() {
            assert!(t.response.contains("ใคร"));
            assert_eq!(
                right.scope,
                [Operator::Temporal(Time::Today), Operator::Negate]
            );
        }
    }
}

#[test]
fn contrast_withdrawal_is_not_content_negation() {
    let e = Engine::default();
    let mut s = Session::default();
    for q in ["คุณชื่ออะไร", "คุณทำอะไรได้"] {
        for tail in ["ไม่ต้องตอบ", "ยกเลิกครับ"] {
            let t = readonly(&e, &mut s, &format!("{q} แต่{tail}"));
            assert_eq!(t.plan, Plan::Withdrawn);
            assert_eq!(t.clauses[0][1].act, Some(Act::Withdraw));
            assert!(!t.response.contains("Thai-Rule-Based-RV"));
        }
    }
    for raw in [
        "คุณชื่ออะไรแต่ไม่ต้องตอบไหม",
        "ผมเหนื่อยแต่ไม่ต้องตอบ",
        "คุณชื่ออะไรแต่มาลีไม่เหนื่อย",
    ] {
        assert_ne!(readonly(&e, &mut s, raw).plan, Plan::Withdrawn);
    }
}

#[test]
fn scope_transfers_across_resources_and_query_directions() {
    let e=Engine::with_resources("อรุณ owner dawn -\nสดชื่น state refreshed -\nโกโก้ object cocoa drink\nเหลือเกิน degree high -\nจ้ะ particle polite - colloquial\nหวัด social opening -").unwrap();
    for (core, role) in [("สดชื่น", Role::Experiencer), ("ชอบโกโก้", Role::Actor)]
    {
        let mut s = Session::default();
        for (neg, level, delta) in [
            ("", "", 1),
            ("", "เหลือเกิน", 1),
            ("ไม่", "เหลือเกิน", 1),
            ("ไม่ได้", "เหลือเกิน", 0),
            ("ไม่ค่อย", "", 1),
        ] {
            let t = e.turn(&mut s, &format!("อรุณ{neg}{core}{level}จ้ะ"));
            assert_eq!(t.revision_after, t.revision_before + delta);
            let q = readonly(&e, &mut s, &format!("ใคร{neg}{core}{level}บ้าง"));
            assert_eq!(q.plan, Plan::Retrieved, "{}", q.input);
            assert_eq!(q.query.as_ref().unwrap().role, role);
            assert_eq!(q.reports[0].1.scope, t.chosen.unwrap().scope);
            assert!(q.response.contains("อรุณ"));
            if !level.is_empty() {
                assert!(q.response.contains("มาก"));
            }
        }
        assert_eq!(s.memory().count(), 1);
        let prev = s.memory().next().unwrap().1.previous.as_ref().unwrap();
        assert!(
            matches!(prev,Value::Report(r) if r.scope.contains(&Operator::Intensity(Degree::High)))
        );
    }
    let t = readonly(&e, &mut Session::default(), "หวัดจ้ะ");
    assert_eq!(t.plan, Plan::Greet);
    assert!(
        t.evidence
            .iter()
            .any(|w| w.transformation == Transformation::Colloquial)
    );
}

#[test]
fn no_polar_answer_from_unreported_degree() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "ผมชอบกาแฟ");
    for raw in ["ใครชอบกาแฟมาก", "ใครไม่ชอบกาแฟมาก", "ผมชอบกาแฟมากไหม"]
    {
        let q = readonly(&e, &mut s, raw);
        assert_eq!(q.plan, Plan::Unknown);
        assert!(q.contrasts.is_empty());
    }
    e.turn(&mut s, "ผมไม่ชอบกาแฟมาก");
    for raw in ["ผมชอบกาแฟไหม", "ผมไม่ชอบกาแฟไหม", "ผมไม่ชอบอะไร"]
    {
        assert_eq!(readonly(&e, &mut s, raw).plan, Plan::Unknown);
    }
    assert_eq!(
        readonly(&e, &mut s, "ผมชอบกาแฟมากไหม").plan,
        Plan::Matches(false)
    );
    assert_eq!(
        readonly(&e, &mut s, "ผมไม่ชอบกาแฟมากไหม").plan,
        Plan::Matches(true)
    );
    e.turn(&mut s, "ผมไม่ค่อยชอบกาแฟ");
    assert_eq!(
        readonly(&e, &mut s, "ผมไม่ค่อยชอบกาแฟไหม").plan,
        Plan::Matches(true)
    );
    let q = readonly(&e, &mut s, "ผมไม่ค่อยชอบอะไรบ้าง");
    assert!(q.response.contains("ไม่ค่อยชอบกาแฟ"));
}

#[test]
fn overlap_and_budget_never_hide_competing_scope() {
    let e = Engine::with_resources("ไม่ค่อย negation not -").unwrap();
    let mut s = Session::default();
    e.turn(&mut s, "ผมมีแมวสองตัว");
    for raw in ["ผมไม่ค่อยเหนื่อย", "ใครไม่ค่อยเหนื่อย", "ผมไม่ค่อยชอบกาแฟ"]
    {
        let t = readonly(&e, &mut s, raw);
        assert_eq!(t.status, Status::Ambiguous);
        assert_eq!(t.candidates.len(), 2);
        assert_ne!(t.candidates[0].scope, t.candidates[1].scope);
        assert!(t.response.contains("ปฏิเสธ"));
        assert!(t.chosen.is_none());
        for limited in [
            e.clone().with_budget(t.steps - 1),
            e.clone()
                .with_lexical_limits(t.scan_steps - 1, t.edge_budget),
            e.clone().with_work_limits(2048, 1, 2048),
        ] {
            let r = readonly(&limited, &mut s, raw);
            assert_eq!(r.status, Status::Incomplete);
            assert!(r.chosen.is_none() && r.reports.is_empty() && r.contrasts.is_empty());
        }
    }
}

#[test]
fn unresolved_negation_and_degree_require_clarification() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "ผมเหนื่อย");
    for raw in ["ผมไม่ไม่เหนื่อย", "ผมไม่ค่อยเหนื่อยมาก", "ผมไม่ค่อยชอบกาแฟมาก"]
    {
        let t = readonly(&e, &mut s, raw);
        assert!(
            matches!(t.status, Status::Partial | Status::Ambiguous),
            "{raw}"
        );
        assert!(t.chosen.is_none() && t.response.contains("ปฏิเสธ"));
    }
    let unknown = readonly(&e, &mut s, "ผมรู้สึกไม่ค่อยซอร์ก");
    assert!(unknown.chosen.is_none() && !unknown.unmatched.is_empty());
}

#[test]
fn short_opening_after_a_prompt_is_not_a_fresh_greeting() {
    let e = Engine::default();
    for prompt in ["ผมรู้สึก", "วันนี้เหนื่อยมากเลยอะ"]
    {
        let mut s = Session::default();
        assert_eq!(e.turn(&mut s, prompt).status, Status::Partial);
        let t = readonly(&e, &mut s, "ดีครับ");
        assert_eq!(t.plan, Plan::Acknowledge);
        assert_eq!(s.revision(), 0);
    }
    for raw in ["ดีครับ", "ไม่ค่อย"] {
        let mut s = Session::default();
        e.turn(&mut s, &format!("ผมชื่อ«{raw}»"));
        e.turn(&mut s, "วันนี้เหนื่อยมากเลยอะ");
        let t = readonly(&e, &mut s, raw);
        assert!(
            t.chosen.is_none()
                && t.candidates
                    .iter()
                    .any(|c| c.reference == Reference::Answer)
        );
    }
}

#[test]
fn clause_predicates_and_connectors_remain_bound_to_their_edges() {
    let e = Engine::default();
    let mut s = Session::default();
    for (left, right) in [
        ("มาลีไม่ค่อยชอบชา", "ผมชอบกาแฟมาก"),
        ("ผมชอบกาแฟมาก", "มาลีไม่ค่อยชอบชา"),
    ] {
        let raw = format!("{left} แต่ {right}ครับ");
        let t = readonly(&e, &mut s, &raw);
        assert_eq!(t.status, Status::Partial);
        let pair = &t.clauses[0];
        for (part, text) in pair.iter().zip([left, right]) {
            let negative = text.starts_with("มาลี");
            assert_eq!(&raw[part.span.clone()], text);
            assert_eq!(part.scope.contains(&Operator::Negate), negative);
            assert_eq!(part.act, Some(Act::Assert));
            assert_eq!(
                part.predicate,
                Some(Predicate::Preference(Some(Content::Item(
                    if negative { "tea" } else { "coffee" }.into()
                ))))
            );
        }
        assert_eq!(pair[1].relation, Some(ClauseRelation::Contrast));
        assert_eq!(t.evidence[pair[1].connector.unwrap()].concept, "contrast");
        let incomplete = readonly(&e.clone().with_work_limits(0, 2048, 2048), &mut s, &raw);
        assert_eq!(incomplete.status, Status::Incomplete);
        assert_eq!(incomplete.plan, Plan::Retry);
    }
    let competing = Engine::with_resources("เหนื่อย state other -").unwrap();
    let t = readonly(&competing, &mut s, "ผมเหนื่อยแต่มาลีหิว");
    assert_eq!(t.status, Status::Ambiguous);
    assert_eq!(t.clauses.len(), 2);
}

#[test]
fn attenuated_scope_needs_a_compatible_argument_and_keeps_time() {
    let e = Engine::default();
    let mut s = Session::default();
    let t = e.turn(&mut s, "เมื่อวานผมรู้สึกไม่ค่อยดี");
    assert_eq!(t.revision_after, 1);
    let q = readonly(&e, &mut s, "เมื่อวานใครไม่ค่อยดี");
    assert!(q.response.contains("รู้สึกไม่ค่อยดี") && q.response.contains("ยังยืนยัน"));
    assert_eq!(q.query.unwrap().time, Time::Past);
    assert_eq!(readonly(&e, &mut s, "ใครไม่ค่อยดี").plan, Plan::Unknown);
    for raw in [
        "ผมไม่ค่อยชอบเหนื่อย",
        "ผมไม่ค่อยชอบเหนื่อยแต่มาลีไม่เหนื่อย",
        "ผมไม่ค่อยชอบมีแมว",
    ] {
        let t = readonly(&e, &mut s, raw);
        assert!(t.chosen.is_none() && t.clauses.is_empty(), "{raw}");
    }
}

// ตรวจทั้งคำตอบและหลักฐานที่ถูกเลือกก่อนวางแผน
#[test]
fn confirmation_rejects_unrelated_degree_before_binding() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "ผมไม่เหนื่อยมาก");
    let t = readonly(&e, &mut s, "ผมไม่ค่อยเหนื่อยไหม");
    assert_eq!(t.plan, Plan::Unknown);
    assert!(t.reports.is_empty() && t.contrasts.is_empty());
    assert_eq!(t.chosen.unwrap().fact_turn, None);
    let who = readonly(&e, &mut s, "ใครไม่ค่อยเหนื่อย");
    assert_eq!(who.plan, Plan::Unknown);
    s.reset();
    e.turn(&mut s, "ผมไม่ค่อยเหนื่อย");
    let t = readonly(&e, &mut s, "ผมไม่ค่อยเหนื่อยไหม");
    assert_eq!(t.plan, Plan::Historical);
    assert_eq!(t.chosen.unwrap().fact_turn, Some(1));
    assert!(t.response.contains("ไม่ค่อยเหนื่อย") && t.response.contains("ยังยืนยัน"));
}

#[test]
fn unknown_preference_cannot_retain_a_wrong_turn() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "ผมไม่ชอบกาแฟมาก");
    let t = readonly(&e, &mut s, "ผมไม่ค่อยชอบกาแฟไหม");
    assert_eq!(t.plan, Plan::Unknown);
    assert_eq!(t.chosen.unwrap().fact_turn, None);
    assert!(t.reports.is_empty() && t.contrasts.is_empty());
}

// ตรง (+) ขัด (-) ระดับไม่พอ (?) ไม่มีรายงาน (0) ตามตาราง E
fn role_matrix(e: &Engine, actor: &str, core: &str, state: bool) {
    let forms = [
        core.to_owned(),
        format!("ไม่{core}"),
        format!("{core}มาก"),
        format!("ไม่{core}มาก"),
        format!("ไม่ค่อย{core}"),
    ];
    for (i, expected) in ["+-???", "-+???", "+-+-?", "??-+?", "????+", "00000"]
        .iter()
        .enumerate()
    {
        let mut s = Session::default();
        if let Some(report) = forms.get(i) {
            assert_eq!(
                e.turn(&mut s, &format!("{actor}{report}")).revision_after,
                1
            );
        }
        for (form, result) in forms.iter().zip(expected.chars()) {
            let yes = result == '+';
            let no = result == '-';
            for confirm in [true, false] {
                let raw = if confirm {
                    format!("{actor}{form}ไหม")
                } else {
                    format!("ใคร{form}")
                };
                let t = readonly(e, &mut s, &raw);
                let plan = match (confirm, state, result) {
                    (true, true, '+' | '-') => Plan::Historical,
                    (true, false, '+' | '-') => Plan::Matches(yes),
                    (false, _, '+') => Plan::Retrieved,
                    _ => Plan::Unknown,
                };
                assert_eq!(t.plan, plan, "{i} {raw}");
                let c = t.chosen.as_ref().unwrap();
                assert_eq!(
                    c.act,
                    if confirm {
                        Act::AskWhether
                    } else {
                        Act::AskInfo
                    }
                );
                assert_eq!(c.fact_turn, yes.then_some(1), "{i} {raw}");
                assert_eq!(t.candidates[0].fact_turn, c.fact_turn);
                assert_eq!(
                    t.reports.len(),
                    usize::from(yes || (confirm && state && no))
                );
                assert_eq!(t.contrasts.len(), usize::from(no));
                assert_eq!(
                    t.rules.contains(&"memory.scope_insufficient"),
                    result == '?',
                    "{i} {raw}"
                );
                let q = t.query.as_ref().unwrap();
                assert_eq!(
                    q.role,
                    if confirm {
                        Role::Confirmation
                    } else if state {
                        Role::Experiencer
                    } else {
                        Role::Actor
                    }
                );
                assert_eq!(q.entity.is_some(), confirm);
                assert!(!q.previous);
                for (key, r) in t.reports.iter().chain(&t.contrasts) {
                    assert_eq!(r.turn, 1);
                    assert_eq!(r.source, Source::UserReported);
                    assert_eq!(
                        r.status,
                        if state {
                            UseStatus::Historical
                        } else {
                            UseStatus::Usable
                        }
                    );
                    assert!(
                        matches!(key,Key::Semantic(person,p,Time::Present) if matches!(&q.predicate, QueryPredicate::Bound(bound) if p==bound) && q.entity.as_ref().is_none_or(|a|a==person))
                    );
                }
                if state && (yes || (confirm && no)) {
                    assert!(t.response.contains("ยังยืนยัน"));
                }
            }
        }
    }
}

#[test]
fn confirmation_and_people_share_scope_across_actors() {
    let e = Engine::default();
    for actor in ["ผม", "มาลี"] {
        role_matrix(&e, actor, "เหนื่อย", true);
        role_matrix(&e, actor, "ชอบกาแฟ", false);
    }
}

#[test]
fn confirmation_and_people_transfer_without_predicate_exceptions() {
    let e =
        Engine::with_resources("อรุณ owner dawn -\nสดชื่น state refreshed -\nโกโก้ object cocoa drink")
            .unwrap();
    role_matrix(&e, "อรุณ", "สดชื่น", true);
    role_matrix(&e, "อรุณ", "ชอบโกโก้", false);
}

#[test]
fn confirmation_uses_only_current_matching_key_and_complete_search() {
    let e = Engine::default();
    for (core, other) in [
        ("เหนื่อย", "หิว"),
        ("ชอบกาแฟ", "ชอบชา"),
        ("ชอบอ่านหนังสือ", "ชอบชา"),
    ] {
        let mut s = Session::default();
        for (i, raw) in [
            format!("ผมไม่ค่อย{core}"),
            format!("ผมไม่{core}มาก"),
            format!("เมื่อวานผมไม่ค่อย{core}"),
            format!("มาลีไม่ค่อย{core}"),
            format!("ผมไม่ค่อย{other}"),
        ]
        .iter()
        .enumerate()
        {
            assert_eq!(e.turn(&mut s, raw).revision_after, i as u64 + 1, "{raw}");
        }
        assert_eq!(s.memory().filter(|(_, v)| v.previous.is_some()).count(), 1);
        let raw = format!("ผมไม่ค่อย{core}ไหม");
        let t = readonly(&e, &mut s, &raw);
        assert_eq!(t.plan, Plan::Unknown);
        assert!(t.reports.is_empty() && t.contrasts.is_empty());
        let old = readonly(&e, &mut s, &format!("เมื่อวาน{raw}"));
        assert_eq!(old.chosen.unwrap().fact_turn, Some(3));
        assert_eq!(old.query.unwrap().time, Time::Past);
        let who = readonly(&e, &mut s, &format!("ใครไม่ค่อย{core}"));
        assert_eq!(who.chosen.unwrap().fact_turn, Some(4));
        assert_eq!(who.reports.len(), 1);
        for q in [old.input, who.input] {
            let full = readonly(&e, &mut s, &q);
            let limited = readonly(
                &e.clone().with_memory_limits(full.memory_steps - 1, 256),
                &mut s,
                &q,
            );
            assert_eq!(limited.status, Status::Incomplete);
            assert!(
                limited.query.is_none()
                    && limited.chosen.is_none()
                    && limited.reports.is_empty()
                    && limited.contrasts.is_empty()
            );
        }
        let mut foreign = Session::default();
        s.reset();
        for empty in [&mut foreign, &mut s] {
            let t = readonly(&e, empty, &raw);
            assert_eq!(t.plan, Plan::Unknown);
            assert!(!t.rules.contains(&"memory.scope_insufficient"));
        }
    }
}

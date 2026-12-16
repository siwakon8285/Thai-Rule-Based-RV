use thai_rule_based_rv::{
    Act, Degree, Engine, Entity, Frame, Operator::*, Plan, Quantity, Session, Status::*, Time,
};

#[test]
fn existence_is_not_a_count_or_a_question() {
    let e = Engine::default();
    let mut s = Session::default();
    for seed in [None, Some("ผมมีแมว5ตัว")] {
        if let Some(input) = seed {
            e.turn(&mut s, input);
        }
        let r = e.turn(&mut s, "ผมมีแมว");
        assert_eq!(r.status, Understood);
        let c = r.chosen.unwrap();
        assert_eq!(c.act, Act::Assert);
        assert_eq!(
            c.frame.possession().unwrap().quantity,
            Quantity::Unspecified
        );
        assert_eq!(r.plan, Plan::Existence);
        assert_eq!(r.revision_before, r.revision_after);
        assert!(r.focus_after.is_none());
        assert_eq!(e.turn(&mut s, "แก้เป็น2ตัว").plan, Plan::Clarify);
        assert_eq!(s.fact("speaker", "cat").map(|f| f.count), seed.map(|_| 5));
    }
    assert_eq!(e.turn(&mut s, "ผมมีแมวไหม").plan, Plan::Matches(true));
    assert_eq!(e.turn(&mut s, "ผมมีหมาไหม").plan, Plan::Unknown);
    assert_eq!(e.turn(&mut s, "ผมไม่มีแมว").plan, Plan::Recorded(0));
    assert_eq!(e.turn(&mut s, "ผมมีแมวไหม").plan, Plan::Matches(false));
}

#[test]
fn state_and_possession_keep_scope_and_time() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "มาลีมีแมว4ตัว");
    for (input, scope) in [
        (
            "เมื่อวานมาลีไม่เหนื่อยมาก",
            vec![Temporal(Time::Past), Negate, Intensity(Degree::High)],
        ),
        (
            "มาลีเหนื่อยนิดหน่อยตอนนี้",
            vec![Temporal(Time::Present), Intensity(Degree::Low)],
        ),
        ("มาลีเมื่อวานมีแมว3ตัว", vec![Temporal(Time::Past)]),
        (
            "พรุ่งนี้มาลีจะมีแมว8ตัว",
            vec![Temporal(Time::Future), Prospective],
        ),
        ("มาลีอาจมีแมว3ตัว", vec![Possible]),
        ("มาลีไม่มีแมว3ตัว", vec![Negate]),
        ("ถ้ามาลีไม่รู้สึกเหนื่อย", vec![Conditional, Negate]),
    ] {
        let t = e.turn(&mut s, input);
        assert_eq!(t.status, Understood, "{input}");
        let c = t.chosen.unwrap();
        assert_eq!(c.scope, scope, "{input}");
        assert_eq!(
            c.act,
            if input.starts_with("ถ้า") {
                Act::Hypothesis
            } else {
                Act::Assert
            }
        );
        if let Frame::State { experiencer, .. } = c.frame {
            assert_eq!(experiencer, Entity::Person("malee".into()));
        }
        assert!(!t.response.contains("บันทึกแล้ว"));
        assert!(t.focus_after.is_none());
        assert_eq!(
            s.revision(),
            if input == "เมื่อวานมาลีไม่เหนื่อยมาก"
            {
                2
            } else {
                3
            }
        );
    }
    assert_eq!(e.turn(&mut s, "เมื่อวานมาลีมีแมวกี่ตัว").plan, Plan::Unknown);
    assert_eq!(e.turn(&mut s, "มาลีมีแมวกี่ตัว").plan, Plan::Recall(4));
    assert_eq!(e.turn(&mut s, "ตอนนี้มาลีมีแมว2ตัว").plan, Plan::Recorded(2));
}

#[test]
fn scoped_questions_and_endings_cannot_become_reports() {
    let e = Engine::default();
    let mut s = Session::default();
    for input in ["ผมเหนื่อยมากไหม", "มาลีไม่ดีใจเหรอ", "ผมจะมีแมว3ตัวไหม"]
    {
        let r = e.turn(&mut s, input);
        assert_eq!(r.chosen.unwrap().act, Act::AskWhether);
        assert_eq!(r.plan, Plan::Unknown);
    }
    for input in ["ผมไม่เหนื่อยนะคะ", "เมื่อวานผมมีแมว3ตัวนะ คะ"]
    {
        let r = e.turn(&mut s, input);
        assert_eq!(r.status, Ambiguous);
        assert!(r.chosen.is_none());
    }
    assert_eq!(s.revision(), 0);
}

#[test]
fn meaning_and_search_have_separate_limits() {
    let e = Engine::default();
    let input = "ถ้าเมื่อวานมาลีอาจมีแมวสองตัวนะครับ";
    let mut s = Session::default();
    assert_eq!(e.turn(&mut s, input).plan, Plan::Conditional);
    for (expand, group, reason) in [(0, 10, "limit.expansion"), (10, 0, "limit.group")] {
        let t = Engine::default()
            .with_work_limits(100, expand, group)
            .turn(&mut s, "ผมมีแมว3ตัวนะครับ");
        assert_eq!(t.status, Incomplete);
        assert!(t.rules.contains(&reason));
        assert!(t.chosen.is_none() && t.focus_after.is_none());
        assert_eq!(s.revision(), 0);
    }
    let long = "ครับ".repeat(15);
    assert_eq!(e.turn(&mut s, &long).status, Incomplete);
    assert_eq!(e.turn(&mut s, &"แมว".repeat(20)).status, Unsupported);
}

#[test]
fn gaps_preserve_order_and_block_correction() {
    use thai_rule_based_rv::{Blocked, GapKind, Role};
    let e = Engine::default();
    for input in [
        "ซอร์กผมมีแมวสองตัว",
        "ผมซอร์กมีแมวสองตัว",
        "ผมมีแมวซอร์กสองตัว",
        "ผมมีแมวสองตัวซอร์ก",
        "มาลีซอร์กเหนื่อยมาก",
        "ฉันรู้สึกเศร้าซอร์ก",
        "ซอร์กฉันเหนื่อย",
    ] {
        let mut s = Session::default();
        e.turn(&mut s, "ผมมีแมว5ตัว");
        let r = e.turn(&mut s, input);
        assert_eq!(r.status, Partial, "{input}");
        assert!(r.chosen.is_none() && r.focus_after.is_none());
        assert_eq!((r.context_before, r.context_after), (1, 2));
        assert_eq!((r.revision_before, r.revision_after), (1, 1));
        let p = &r.partials[0];
        assert!(
            p.anchors
                .iter()
                .any(|a| a.role == Role::Actor || a.role == Role::Experiencer)
        );
        assert!(
            p.anchors
                .windows(2)
                .all(|w| r.evidence[w[0].edge].span.end <= r.evidence[w[1].edge].span.start)
        );
        assert!(
            p.unexplained
                .iter()
                .any(|g| g.kind == GapKind::Unknown && &input[g.span.clone()] == "ซอร์ก")
        );
        assert!(p.blocked.contains(&Blocked::FactWrite) && p.blocked.contains(&Blocked::Intent));
        assert!(r.response.contains("ซอร์ก") && !r.response.contains("บันทึกแล้ว"));
        assert_eq!(e.turn(&mut s, "แก้เป็น7ตัว").plan, Plan::Clarify);
        assert_eq!(s.fact("speaker", "cat").unwrap().count, 5);
    }
}

#[test]
fn missing_slots_and_unbound_words_are_not_facts() {
    use thai_rule_based_rv::{GapKind, Role};
    let e = Engine::default();
    let mut s = Session::default();
    for (input, role, word) in [
        ("มีแมว2ตัว", Role::Actor, "ใคร"),
        ("ผมมี", Role::Item, "อะไร"),
        ("ฉันรู้สึก", Role::Condition, "อย่างไร"),
        ("ผมมีแมว2", Role::Classifier, "ลักษณนาม"),
        ("เหนื่อยมาก", Role::Experiencer, "ใคร"),
        ("ผมมีซอร์ก2ตัว", Role::Item, "ซอร์ก"),
    ] {
        let t = e.turn(&mut s, input);
        assert_eq!(t.status, Partial, "{input}");
        assert!(t.partials[0].missing.contains(&role), "{input}");
        assert!(t.response.contains(word), "{}", t.response);
    }
    let t = e.turn(&mut s, "ผมมีแมวหนังสือ2ตัว");
    assert_eq!(t.status, Partial);
    let p = &t.partials[0];
    assert!(
        p.unexplained
            .iter()
            .any(|g| matches!(g.kind, GapKind::Unbound(_)) && &t.input[g.span.clone()] == "หนังสือ")
    );
    for input in [
        "แมวสอง",
        "ผมแมว2ตัว",
        "แมวผมสอง",
        "ซอร์ก",
        "แมวมีผม",
        "สองตัวผมแมว",
        "ไม่",
    ] {
        let r = e.turn(&mut s, input);
        assert!(r.chosen.is_none() && !r.response.contains("บันทึกแล้ว"));
    }
    assert_eq!(s.revision(), 0);
}

#[test]
fn partial_ambiguity_and_limits() {
    let e = Engine::with_resources("แมว noun other animal").unwrap();
    let mut s = Session::default();
    let input = "ผมซอร์กมีแมว2ตัว";
    let r = e.turn(&mut s, input);
    assert_eq!(r.status, Ambiguous);
    assert_eq!(r.partials.len(), 2);
    assert!(r.work.partial > 0);
    let t = e
        .with_work_limits(r.work.partial - 1, 100, 100)
        .turn(&mut s, input);
    assert_eq!(t.status, Incomplete);
    assert!(t.rules.contains(&"limit.partial"));
    assert!(t.chosen.is_none() && t.focus_after.is_none());
    assert_eq!(s.revision(), 0);
}

#[test]
fn partial_politeness_does_not_create_a_second_actor_or_claim() {
    let e = Engine::default();
    for (input, anchor) in [("ผมซอร์กมีแมว2ตัวครับ", "แมว"), ("ฉันซอร์กเหนื่อยนะครับ", "เหนื่อย")]
    {
        let r = e.turn(&mut Session::default(), input);
        assert_eq!(r.status, Partial);
        assert!(r.response.contains(anchor) && r.response.contains("ซอร์ก"));
        assert_eq!(r.revision_after, 0);
    }
    let r = e
        .with_work_limits(0, 10, 10)
        .turn(&mut Session::default(), "ผมมีแมว2");
    assert_eq!(r.status, Incomplete);
}

#[test]
fn negation_scopes_over_desire_or_event() {
    use thai_rule_based_rv::Argument;
    let e = Engine::default();
    let mut s = Session::default();
    for (input, ops, phrase) in [
        ("ผมไปสวน", vec![], "ไปสวน"),
        ("ผมไม่ไปสวน", vec![Negate], "ไม่ไปสวน"),
        ("ผมไม่อยากไปสวน", vec![Negate, Desire], "ไม่อยากไปสวน"),
        ("ผมอยากไม่ไปสวน", vec![Desire, Negate], "อยากไม่ไปสวน"),
        (
            "พรุ่งนี้ผมตั้งใจจะไปสวน",
            vec![Temporal(Time::Future), Intend, Prospective],
            "ตั้งใจจะไปสวน",
        ),
        (
            "ผมชอบไปสวนมาก",
            vec![Intensity(Degree::High), Prefer],
            "ชอบไปสวนมาก",
        ),
    ] {
        let r = e.turn(&mut s, input);
        assert_eq!(r.status, Understood, "{input}");
        let c = r.chosen.unwrap();
        assert_eq!(
            c.frame,
            Frame::Event {
                actor: Entity::Speaker,
                activity: "go".into(),
                argument: Some(Argument::Destination("park".into()))
            }
        );
        assert_eq!(c.scope, ops);
        assert!(r.response.contains(phrase), "{}", r.response);
        assert!(r.focus_after.is_none());
        assert_eq!(
            s.revision(),
            match input {
                "ผมไปสวน" => 1,
                "ผมไม่ไปสวน" => 2,
                "ผมไม่อยากไปสวน" | "ผมอยากไม่ไปสวน" =>
                    3,
                "พรุ่งนี้ผมตั้งใจจะไปสวน" => 4,
                _ => 5,
            }
        );
    }
}

#[test]
fn preference_objects_and_questions_have_no_count_side_effects() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "มาลีมีแมว3ตัว");
    for (input, scope) in [
        ("มาลีชอบแมว", vec![Prefer]),
        ("มาลีไม่ชอบแมว", vec![Negate, Prefer]),
        ("มาลีอยากมีแมว5ตัว", vec![Desire]),
        ("มาลีต้องการแมว", vec![Desire]),
    ] {
        let r = e.turn(&mut s, input);
        let c = r.chosen.expect(input);
        assert_eq!(c.scope, scope);
        assert!(r.focus_after.is_none());
        assert_eq!(s.fact("malee", "cat").unwrap().count, 3);
        assert_eq!(
            s.revision(),
            match input {
                "มาลีชอบแมว" => 2,
                "มาลีต้องการแมว" => 4,
                _ => 3,
            }
        );
    }
    assert_eq!(e.turn(&mut s, "มาลีชอบอ่านหนังสือไหม").plan, Plan::Unknown);
    assert_eq!(
        e.turn(&mut s, "ถ้ามาลีไม่อยากอ่านหนังสือ").plan,
        Plan::Conditional
    );
    assert_eq!(e.turn(&mut s, "มาลีจะไปโรงเรียนนะคะ").status, Ambiguous);
    assert_eq!(e.turn(&mut s, "แก้เป็น7ตัว").plan, Plan::Clarify);
    assert_eq!(s.revision(), 4);
}

#[test]
fn author_data_extends_predicates_and_roles() {
    use thai_rule_based_rv::Argument;
    let mut s = Session::default();
    let extra = "เบิกบาน state cheerful -
ร่าเริง state cheerful -
ปั่น activity cycle -
แวะ motion visit -
ตลาด place market -
วาด transitive draw visual
ภาพ object picture visual";
    let e = Engine::with_resources(extra).unwrap();
    for input in [
        "สมชายเบิกบานมาก",
        "เมื่อวานสมชายไม่ร่าเริง",
        "ฉันชอบปั่น",
        "มาลีอยากแวะตลาด",
        "พรุ่งนี้มาลีจะวาดภาพ",
    ] {
        assert_ne!(
            Engine::default()
                .turn(&mut Session::default(), input)
                .status,
            Understood
        );
        let t = e.turn(&mut s, input);
        assert_eq!(t.status, Understood, "{input}");
        assert!(t.chosen.is_some() && t.focus_after.is_none());
    }
    let t = e.turn(&mut s, "สมชายไม่อยากวาดภาพ");
    let c = t.chosen.unwrap();
    assert_eq!(
        c.frame,
        Frame::Event {
            actor: Entity::Person("somchai".into()),
            activity: "draw".into(),
            argument: Some(Argument::Object("picture".into()))
        }
    );
    assert_eq!(c.scope, [Negate, Desire]);
    assert!(t.response.contains("สมชายไม่อยากวาดภาพ"));
    for bad in [
        "ผมวาดข้าว",
        "ผมกินภาพ",
        "สมชายวิ่งตลาด",
        "มาลีแวะภาพ",
        "แวะตลาด",
        "อยากวาดภาพ",
        "ผมอ่านหนังสือพรุ่งนี้เมื่อวาน",
    ] {
        let t = e.turn(&mut s, bad);
        assert!(t.chosen.is_none(), "{bad}");
    }
    assert_eq!(s.revision(), 6);
}

#[test]
fn distinct_operators_are_not_equivalent() {
    for (alias, input) in [
        ("อยาก operator prefer -", "ผมอยากวิ่ง"),
        ("เมื่อวาน time future -", "เมื่อวานฉันวิ่ง"),
        ("มาก degree low -", "ฉันดีใจมาก"),
        ("วิ่ง activity walk -", "ฉันวิ่ง"),
    ] {
        let t = Engine::with_resources(alias)
            .unwrap()
            .turn(&mut Session::default(), input);
        assert_eq!(t.status, Ambiguous);
        assert_eq!(t.candidates.len(), 2);
        assert!(t.chosen.is_none());
    }
}

#[test]
fn partial_asks_about_the_gap_even_with_overlapping_words() {
    let e = Engine::default();
    for input in ["มาลีซอร์กมีหนังสือ2เล่ม", "ผมซอร์กเหนื่อยมากๆ"]
    {
        let t = e.turn(&mut Session::default(), input);
        assert_eq!(t.status, Partial, "{input}");
        assert!(t.response.contains("ซอร์ก"));
        assert!(t.partials.len() > 1 && t.chosen.is_none());
        assert_eq!(t.revision_after, 0);
    }
}

#[test]
fn omitted_actor_and_incomplete_activity_need_targeted_questions() {
    use thai_rule_based_rv::{Domain, Role};
    for (input, missing, hint) in [
        ("อยากไปทะเล", Role::Actor, "ใคร"),
        ("ชอบวิ่ง", Role::Actor, "ใคร"),
        ("ฉันจะไป", Role::Destination, "ที่ไหน"),
        ("สมชายอ่าน", Role::Object, "อะไร"),
    ] {
        let r = Engine::default().turn(&mut Session::default(), input);
        assert_eq!(r.status, Partial, "{input}");
        assert_eq!(r.partials[0].domain, Domain::Event);
        assert!(r.partials[0].missing.contains(&missing));
        assert!(r.response.contains(hint));
        assert!(r.chosen.is_none() && r.focus_after.is_none());
    }
}

#[test]
fn clarification_preserves_whole_unknown_context() {
    use thai_rule_based_rv::GapKind;
    let t = Engine::default().turn(&mut Session::default(), "มาลีมีแมวโดยประมาณสี่ตัว");
    assert_eq!(t.status, Partial);
    assert!(t.response.contains("โดยประมาณ"));
    assert!(
        t.partials[0]
            .unexplained
            .iter()
            .any(|g| matches!(g.kind, GapKind::Unbound(_)))
    );
    let unknown = Engine::default().turn(&mut Session::default(), "ซอร์ก 🪷");
    assert_eq!(unknown.status, Unsupported);
    assert_eq!(unknown.unmatched, vec![0..unknown.input.len()]);
}

#[test]
fn modifier_order_and_time_do_not_invent_facts() {
    let e = Engine::with_resources("เมื่อก่อน time past -").unwrap();
    let mut s = Session::default();
    for input in ["ฉันไม่รู้สึกดีใจ", "ฉันรู้สึกไม่ดีใจ"]
    {
        let t = e.turn(&mut s, input);
        assert_eq!(t.chosen.unwrap().scope, [Negate]);
        assert!(t.response.contains("ไม่ดีใจ"));
    }
    let old = e.turn(&mut s, "เมื่อก่อนมาลีมีแมว3ตัว");
    assert!(old.response.contains("เมื่อก่อน") && !old.response.contains("เมื่อวาน"));
    assert_eq!(s.revision(), 1);
    let t = e.turn(&mut s, "ผมอาจจะไปโรงเรียน");
    assert_eq!(t.candidates.len(), 1);
    let c = t.chosen.unwrap();
    assert_eq!(c.scope, [Possible, Prospective]);
    assert_eq!(c.alternatives.len(), 1);
}

#[test]
fn new_scopes_cannot_reuse_quantity_or_focus() {
    let e = Engine::default();
    for input in [
        "เมื่อวานผมมีแมว3ตัว",
        "ผมอยากมีแมว2ตัว",
        "ผมไม่มีแมว3ตัว",
        "ผมอาจไม่มีแมว",
        "พรุ่งนี้ผมจะไม่มีแมว",
        "ถ้าผมอยากมีแมว",
        "ผมไม่มีแมว3ตัวไหม",
        "ผมซอร์กไม่มีแมว",
        "ผมมีแมว",
    ] {
        let mut s = Session::default();
        e.turn(&mut s, "ผมมีแมว5ตัว");
        let r = e.turn(&mut s, input);
        assert_eq!(r.revision_after, 1, "{input}");
        assert!(r.focus_after.is_none(), "{input}");
        assert_eq!(e.turn(&mut s, "แก้เป็น4ตัว").plan, Plan::Clarify);
        assert_eq!(s.fact("speaker", "cat").unwrap().count, 5);
    }
}

#[test]
fn realization_respects_whole_scope() {
    let e = Engine::default();
    for input in ["ผมไม่ตั้งใจจะไปสวน", "ผมอาจตั้งใจไปสวน", "เมื่อวานผมอยากไปสวน"]
    {
        let r = e.turn(&mut Session::default(), input);
        assert_eq!(r.status, Understood);
        assert!(!r.response.contains("รับทราบแผน"), "{}", r.response);
        assert!(
            r.response.contains(&input.replace("ผม", "คุณ")),
            "{}",
            r.response
        );
    }
    let t = e.turn(&mut Session::default(), "ผมมีแมว\u{1b}[31m2ตัว");
    assert!(!t.response.contains('\u{1b}'));
    assert!(t.input.contains('\u{1b}'));
    assert_eq!(t.revision_after, 0);
}

#[test]
fn clarification_preserves_topic_without_suggesting_a_count_update() {
    let e = Engine::default();
    let mut s = Session::default();
    let t = e.turn(&mut s, "มาลีมีสุนัข");
    assert!(t.response.contains("มาลีมีหมา") && t.response.contains("ไม่ได้ระบุจำนวน"));
    for input in [
        "มาลีมีสุนัขนะคะ",
        "ผมอยากมีแมว3ตัวนะคะ",
        "เมื่อวานผมมีแมว3ตัวนะคะ",
        "มาลีเหนื่อยนะคะ",
        "ฉันชอบวิ่งนะคะ",
    ] {
        let t = e.turn(&mut s, input);
        assert_eq!(t.status, Ambiguous);
        assert!(
            t.response.contains("ถาม") && !t.response.contains("แจ้งจำนวนใหม่"),
            "{input}"
        );
        assert!(t.chosen.is_none() && t.focus_after.is_none());
        assert_eq!(t.revision_after, 0);
    }
}

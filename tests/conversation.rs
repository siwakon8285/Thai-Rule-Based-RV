use thai_rule_based_rv::{Act, Engine, Plan, Session, Source, Status::*};

#[test]
fn ownership_recall_correction_and_negative() {
    let e = Engine::default();
    let mut s = Session::default();
    let q = "ฉันมีแมวกี่ตัว";
    let unknown = e.turn(&mut s, q);
    assert_eq!(unknown.status, Understood);
    assert_eq!(unknown.plan, Plan::Unknown);
    assert_eq!(s.revision(), 0);
    let a = e.turn(&mut s, "ฉันมีแมวสองตัว");
    assert_eq!(a.plan, Plan::Recorded(2));
    assert_eq!(a.chosen.unwrap().act, Act::Assert);
    assert_eq!(
        s.fact("speaker", "cat").unwrap().source,
        Source::UserReported
    );
    assert_eq!(e.turn(&mut s, "มาลีมีแมว3ตัว").plan, Plan::Recorded(3));
    let recall = e.turn(&mut s, q);
    assert_eq!(recall.plan, Plan::Recall(2));
    assert!(recall.response.contains("2 ตัว"));
    assert_eq!(s.revision(), 2);
    assert_eq!(e.turn(&mut s, "แก้เป็น 4 ตัว").plan, Plan::Recorded(4));
    assert_eq!(e.turn(&mut s, "มาลีมีแมวกี่ตัว").plan, Plan::Recall(3));
    assert_eq!(e.turn(&mut s, "มาลีไม่มีแมว").plan, Plan::Recorded(0));
    assert_eq!(e.turn(&mut s, "มาลีมีแมวกี่ตัว").plan, Plan::Recall(0));
    assert_eq!(e.turn(&mut s, q).plan, Plan::Recall(4));
}

#[test]
fn scope_and_negative_controls() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "ผมมีแมว 2 ตัว");
    for (input, status) in [
        ("ถ้าผมมีแมว3ตัว", Understood),
        ("ถ้าผมไม่มีแมว", Understood),
        ("ผมมีแมว3ตัวไหม", Understood),
        ("ผมมีแมว3ตัว?", Understood),
        ("ผมไม่มีแมว3ตัว", Understood),
        ("ผมมีแมว3เล่ม", Unsupported),
        ("ผมมีแมว3", Partial),
        ("ผมมีแมว3ตัวหรือ4ตัว", Partial),
        ("เขามีแมว2ตัว", Unsupported),
        ("แก้เป็น 3 เล่ม", Unsupported),
        ("ผมอาจมีแมว4ตัว", Understood),
        ("ผมมีแมว4294967296ตัว", Unsupported),
        ("", Unsupported),
        ("สวัสดี", Understood),
        ("พรุ่งนี้ฝนตกไหม", Unsupported),
    ] {
        let r = e.turn(&mut s, input);
        assert_eq!(r.status, status, "{input}");
        assert!(!r.response.is_empty());
        assert_eq!(s.revision(), 1, "{input}");
        assert_eq!(s.fact("speaker", "cat").unwrap().count, 2);
    }
}

#[test]
fn references_and_sessions() {
    let e = Engine::default();
    let mut a = Session::default();
    let mut b = Session::default();
    e.turn(&mut a, "มาลีมีหนังสือหนึ่งเล่ม");
    assert_eq!(e.turn(&mut a, "เขามีหนังสือกี่เล่ม").plan, Plan::Recall(1));
    e.turn(&mut a, "สมชายมีหนังสือ2เล่ม");
    let r = e.turn(&mut a, "เขามีหนังสือ3เล่ม");
    assert_eq!(r.status, Understood);
    assert_eq!(
        r.chosen.unwrap().frame.possession().unwrap().roles.owner,
        thai_rule_based_rv::Entity::Person("somchai".into())
    );
    assert_eq!(a.fact("malee", "book").unwrap().count, 1);
    assert_eq!(a.fact("somchai", "book").unwrap().count, 3);
    assert_eq!(a.revision(), 3);
    assert_eq!(e.turn(&mut b, "มาลีมีหนังสือกี่เล่ม").plan, Plan::Unknown);
    a.reset();
    assert_eq!(e.turn(&mut a, "แก้เป็น2เล่ม").status, Unsupported);
    assert!(a.fact("malee", "book").is_none());
}

#[test]
fn transfer_and_competing_readings() {
    let input = " นิดมีรถ ๓ คัน ";
    let mut s = Session::default();
    assert_eq!(Engine::default().turn(&mut s, input).status, Unsupported);
    assert_eq!(s.revision(), 0);
    let e = Engine::with_resources(include_str!("transfer.txt")).unwrap();
    let r = e.turn(&mut s, input);
    assert_eq!(r.input, input);
    assert_eq!(r.plan, Plan::Recorded(3));
    assert!(s.fact("nid", "cart").is_none());
    assert_eq!(r.evidence.iter().filter(|x| x.surface == "รถ").count(), 2);
    for edge in r.evidence {
        assert_eq!(input.get(edge.span), Some(edge.surface.as_str()));
    }
    assert_eq!(e.turn(&mut s, "แก้เป็นสองคัน").plan, Plan::Recorded(2));
    assert_eq!(e.turn(&mut s, "นิดมีรถกี่คัน").plan, Plan::Recall(2));
    assert_eq!(e.turn(&mut s, "นิดไม่มีรถ").status, Ambiguous);
    assert_eq!(s.revision(), 2);
    assert!(Engine::with_resources("รถ noun car missing").is_err());
    assert!(Engine::with_resources("รถ typo car -").is_err());
}

#[test]
fn exhausted_search_never_publishes_or_writes() {
    let e = Engine::with_resources("แมว noun other animal").unwrap();
    let mut s = Session::default();
    let input = "ฉันมีแมว2ตัว";
    let full = e.turn(&mut s, input);
    assert_eq!(full.status, Ambiguous);
    let r = e.with_budget(full.steps - 1).turn(&mut s, input);
    assert_eq!(r.status, Incomplete);
    assert!(r.chosen.is_none() && !r.evidence.is_empty());
    assert_eq!(r.candidates.len(), 1);
    assert_eq!(
        r.candidates[0].decision,
        thai_rule_based_rv::Decision::RejectedIncomplete
    );
    assert!(r.rules.contains(&"memory.incomplete"));
    assert!(r.response.contains("ยังวิเคราะห์ไม่ครบ"));
    assert_eq!(r.plan, Plan::Retry);
    assert_eq!(s.revision(), 0);
}

#[test]
fn scoped_meanings_and_focus_are_visible() {
    use thai_rule_based_rv::Operator::*;
    let mut s = Session::default();
    let e = Engine::default();
    e.turn(&mut s, "ฉันมีหมา2ตัว");
    e.turn(&mut s, "มาลีมีแมว4ตัว");
    let h = e.turn(&mut s, "ถ้าฉันไม่มีหมา");
    assert_eq!(h.plan, Plan::Conditional);
    let c = h.chosen.unwrap();
    assert_eq!(c.act, Act::Hypothesis);
    assert_eq!(c.scope, [Conditional, NegatePossession]);
    for (input, plan) in [
        ("ฉันมีสุนัข2ตัวไหม", Plan::Matches(true)),
        ("ฉันไม่มีหมา?", Plan::Matches(false)),
        ("ฉันมีหมา3ตัว?", Plan::Matches(false)),
        ("ฉันมีสุนัขกี่ตัว?", Plan::Recall(2)),
    ] {
        let r = e.turn(&mut s, input);
        assert_eq!(r.plan, plan);
        assert_eq!(r.revision_before, r.revision_after);
    }
    let r = e.turn(&mut s, "แก้เป็น 5 ตัว");
    assert!(r.response.contains("คุณ") && r.response.contains("หมา"));
    assert_eq!(s.fact("malee", "cat").unwrap().count, 4);
    assert_eq!(s.fact("speaker", "dog").unwrap().count, 5);
}

#[test]
fn exact_unicode_and_limits() {
    let mut s = Session::default();
    let e = Engine::default();
    for (input, status) in [
        ("🪷ฉันมีแมว2ตัว", Partial),
        ("ฉันมีแมว2ตัว\u{200b}", Partial),
        ("ฉันมีปากกา2ด\u{e49}าม💬", Partial),
        ("ถ้า", Unsupported),
        ("?", Unsupported),
        ("  ", Unsupported),
    ] {
        let r = e.turn(&mut s, input);
        assert_eq!(r.status, status);
        assert!(r.chosen.is_none() && r.focus_after.is_none());
        if r.status == Partial {
            assert!(!r.partials[0].unexplained.is_empty());
        }
        for edge in r.evidence {
            assert_eq!(input.get(edge.span), Some(edge.surface.as_str()));
        }
    }
    let r = e.turn(&mut s, &"ก".repeat(342));
    assert_eq!(r.status, Incomplete);
    assert_eq!(s.revision(), 0);
    let r = e.turn(&mut s, "ฉันมีปากกา๔๒ด้าม");
    assert_eq!(r.plan, Plan::Recorded(42));
}

#[test]
fn question_retargets_correction_across_constructions() {
    let e = Engine::with_resources(include_str!("transfer.txt")).unwrap();
    for (a, b, q, edit, owner, item, other, n) in [
        (
            "ผมมีแมวสองตัว",
            "มาลีมีแมวสามตัว",
            "ผมมีแมวกี่ตัว",
            "แก้เป็นสี่ตัว",
            "speaker",
            "cat",
            "malee",
            4,
        ),
        (
            "สมชายมีหนังสือ2เล่ม",
            "มาลีมีหนังสือ3เล่ม",
            "สมชายมีหนังสือ2เล่มไหม",
            "แก้เป็น๙เล่ม",
            "somchai",
            "book",
            "malee",
            9,
        ),
        (
            "นิดมีรถ2คัน",
            "สมชายมีรถ3คัน",
            "นิดมีรถกี่คัน",
            "แก้เป็น8คัน",
            "nid",
            "car",
            "somchai",
            8,
        ),
    ] {
        let mut s = Session::default();
        e.turn(&mut s, a);
        e.turn(&mut s, b);
        let ask = e.turn(&mut s, q);
        assert_eq!((ask.revision_before, ask.revision_after), (2, 2));
        assert_eq!(s.fact(owner, item).unwrap().count, 2);
        assert_eq!(s.fact(other, item).unwrap().count, 3);
        let r = e.turn(&mut s, edit);
        assert_eq!(
            r.chosen.as_ref().unwrap().frame.possession().unwrap().roles,
            ask.chosen.unwrap().frame.possession().unwrap().roles
        );
        assert_eq!(s.fact(owner, item).unwrap().count, n);
        assert_eq!(s.fact(other, item).unwrap().count, 3);
        assert_eq!((r.revision_before, r.revision_after), (2, 3));
    }
}

#[test]
fn no_fallback_after_uncertain_turn() {
    let e = Engine::default();
    for (input, status) in [
        ("เขามีแมวกี่ตัว", Ambiguous),
        ("ถ้ามาลีมีแมว7ตัว", Understood),
        ("ผมมีแมว3", Partial),
        ("สวัสดี", Understood),
        ("พรุ่งนี้ฝนตกไหม", Unsupported),
        ("มาลีมีแมวกี่ตัว", Incomplete),
    ] {
        let mut s = Session::default();
        e.turn(&mut s, "มาลีมีแมว3ตัว");
        e.turn(&mut s, "ผมมีแมว2ตัว");
        let r = if status == Incomplete {
            Engine::default().with_budget(2).turn(&mut s, input)
        } else {
            e.turn(&mut s, input)
        };
        assert_eq!(r.status, status, "{input}");
        assert_eq!((r.revision_before, r.revision_after), (2, 2));
        assert!(r.focus_after.is_none());
        assert_eq!((r.context_before, r.context_after), (2, 3));
        let edit = e.turn(&mut s, "แก้เป็น4ตัว");
        assert_eq!(edit.plan, Plan::Clarify, "{input}");
        assert!(edit.chosen.is_none());
        assert_eq!(s.revision(), 2);
        assert_eq!(s.fact("speaker", "cat").unwrap().count, 2);
        assert_eq!(s.fact("malee", "cat").unwrap().count, 3);
    }
}

#[test]
fn pronouns_require_current_topic() {
    let mut s = Session::default();
    let e = Engine::default();
    e.turn(&mut s, "มาลีมีแมว3ตัว");
    let shifted = e.turn(&mut s, "เขามีหมา4ตัว");
    assert_eq!(shifted.status, Ambiguous);
    assert!(s.fact("malee", "dog").is_none());
    e.turn(&mut s, "ผมมีปากกา1ด้าม");
    let r = e.turn(&mut s, "เขามีแมว5ตัว");
    assert_eq!(r.status, Ambiguous);
    assert_eq!(r.plan, Plan::Clarify);
    assert_eq!(s.revision(), 2);
    e.turn(&mut s, "สมชายมีแมว6ตัว");
    e.turn(&mut s, "มาลีมีแมวกี่ตัว");
    let r = e.turn(&mut s, "เขาไม่มีแมว");
    assert_eq!(r.plan, Plan::Recorded(0));
    assert_eq!(s.fact("somchai", "cat").unwrap().count, 6);
    assert_eq!(s.fact("malee", "cat").unwrap().count, 0);
    assert_eq!(s.revision(), 4);
}

#[test]
fn no_fact_and_fallbacks() {
    let mut s = Session::default();
    let e = Engine::default();
    e.turn(&mut s, "ผมมีแมว2ตัว");
    let q = e.turn(&mut s, "มาลีมีหมากี่ตัว");
    assert_eq!(q.plan, Plan::Unknown);
    let r = e.turn(&mut s, "แก้เป็น3ตัว");
    assert!(r.chosen.is_none());
    assert!(s.fact("malee", "dog").is_none());
    assert_eq!(e.turn(&mut s, "สวัสดี").plan, Plan::Greet);
    let u = e.turn(&mut s, "พรุ่งนี้ฝนตกไหม");
    assert_eq!(u.plan, Plan::Decline);
    assert!(!u.response.contains("เจ้าของ"));
    assert_eq!(e.turn(&mut s, "ผมมีแมว2").plan, Plan::NeedClassifier);
    assert_eq!(s.revision(), 1);
}

#[test]
fn evidence_links_focus_fact_and_decision() {
    use thai_rule_based_rv::{Decision, Reference};
    let mut s = Session::default();
    let e = Engine::default();
    e.turn(&mut s, "มาลีมีแมว3ตัว");
    e.turn(&mut s, "สมชายมีแมว2ตัว");
    let q = e.turn(&mut s, "มาลีมีแมวกี่ตัว");
    assert_eq!((q.context_before, q.context_after), (2, 3));
    assert!(q.rules.contains(&"memory.question_only"));
    assert_eq!(
        q.focus_after.as_ref(),
        Some(&q.chosen.unwrap().frame.possession().unwrap().roles)
    );
    let p = e.turn(&mut s, "เขามีแมวกี่ตัว");
    let c = p.chosen.unwrap();
    assert_eq!(c.reference, Reference::ThirdPerson);
    assert_eq!((c.focus_turn, c.fact_turn), (Some(3), Some(1)));
    assert_eq!(c.decision, Decision::Selected);
    assert!(c.rules.contains(&"context.third_person"));
    let r = e.turn(&mut s, "แก้เป็น7ตัว");
    let c = r.chosen.unwrap();
    assert_eq!((c.focus_turn, c.fact_turn), (Some(4), Some(1)));
    assert!(c.rules.contains(&"focus.replace"));
    assert!(r.rules.contains(&"memory.correction"));
    assert_eq!(s.fact("malee", "cat").unwrap().turn, 5);
    assert_eq!(s.fact("somchai", "cat").unwrap().count, 2);
    let e = Engine::with_resources("แมว noun other animal").unwrap();
    let r = e.turn(&mut s, "มาลีมีแมวกี่ตัว");
    assert_eq!(r.status, Ambiguous);
    assert!(
        r.candidates
            .iter()
            .all(|c| c.decision == Decision::RejectedAmbiguous)
    );
    assert!(r.focus_after.is_none());
    assert!(r.rules.contains(&"memory.ambiguous"));
    assert_eq!(e.turn(&mut s, "แก้เป็น9ตัว").plan, Plan::Clarify);
    assert_eq!(s.fact("malee", "cat").unwrap().count, 7);
    assert_eq!(s.revision(), 3);
}

#[test]
fn classifier_cannot_recover_an_older_owner() {
    use thai_rule_based_rv::ReferenceIssue;
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "มาลีมีหนังสือ2เล่ม");
    e.turn(&mut s, "ผมมีปากกา4ด้าม");
    let r = e.turn(&mut s, "แก้เป็น5เล่ม");
    assert_eq!(r.issues, [ReferenceIssue::WrongClassifier]);
    assert_eq!(r.plan, Plan::Clarify);
    assert!(r.focus_after.is_none());
    assert_eq!(s.fact("malee", "book").unwrap().count, 2);
    assert_eq!(s.fact("speaker", "pen").unwrap().count, 4);
    assert_eq!(s.revision(), 2);
}

#[test]
fn focus_tracks_owner_item_and_question_across_resources() {
    for (e, animal, item) in [
        (Engine::default(), "แมว", "cat"),
        (
            Engine::with_resources("กระทิง noun bison animal").unwrap(),
            "กระทิง",
            "bison",
        ),
    ] {
        for query in ["ผมมี@กี่ตัว", "ผมมี@สองตัวไหม", "เขามี@กี่ตัว"]
        {
            let mut s = Session::default();
            for raw in ["ผมมี@สองตัว", "ผมมีหมาสองตัว", "มาลีมี@สองตัว"]
            {
                assert_eq!(
                    e.turn(&mut s, &raw.replace('@', animal)).plan,
                    Plan::Recorded(2)
                );
            }
            let q = e.turn(&mut s, &query.replace('@', animal));
            assert_eq!(
                q.plan,
                if query.ends_with("ไหม") {
                    Plan::Matches(true)
                } else {
                    Plan::Recall(2)
                }
            );
            assert_eq!(q.revision_after, 3);
            let r = e.turn(&mut s, "แก้เป็นสามตัว");
            assert_eq!((r.plan, r.revision_after), (Plan::Recorded(3), 4));
            let third = query.starts_with("เขา");
            assert_eq!(
                s.fact("speaker", item).unwrap().count,
                if third { 2 } else { 3 }
            );
            assert_eq!(
                s.fact("malee", item).unwrap().count,
                if third { 3 } else { 2 }
            );
            assert_eq!(s.fact("speaker", "dog").unwrap().count, 2);
        }
    }
}

#[test]
fn missing_or_incomplete_question_never_grants_correction() {
    let e = Engine::default().with_memory_limits(1024, 1);
    for raw in ["ผมมีหมาสองตัวไหม", "ผมมีหมากี่ตัว", "สวัสดี", "ผมมีแมวกี่ตัว"]
    {
        let mut s = Session::default();
        e.turn(&mut s, "ผมมีแมวสองตัว");
        if raw.contains("หมา") {
            assert_eq!(e.turn(&mut s, raw).plan, Plan::Unknown);
        } else if raw.contains("แมว") {
            let r = e.clone().with_budget(1).turn(&mut s, raw);
            assert_eq!(r.status, Incomplete);
            assert!(r.chosen.is_none() && r.focus_after.is_none());
        } else {
            assert_eq!(e.turn(&mut s, raw).plan, Plan::Greet);
        }
        assert_eq!(e.turn(&mut s, "แก้เป็นสามตัว").plan, Plan::Clarify);
        assert_eq!(s.revision(), 1);
        assert_eq!(s.fact("speaker", "cat").unwrap().count, 2);
    }
}

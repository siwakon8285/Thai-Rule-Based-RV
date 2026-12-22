use thai_rule_based_rv::*;

#[test]
fn surface_and_force() {
    let e = Engine::default();
    let mut s = Session::default();
    for raw in ["สวสดี ค้าบบ", "หวัดดีคับ", "สวัสดีค้าบบบ"]
    {
        let t = e.turn(&mut s, raw);
        assert_eq!(t.plan, Plan::Greet);
        assert!(t.chosen.unwrap().ending.polite);
        for w in t.evidence {
            assert_eq!(w.surface, raw[w.span]);
        }
    }
    assert_eq!(
        e.turn(&mut s, "คุณชื่อไรคับ").plan,
        Plan::Inform(Attribute::Name)
    );
    let t = e.turn(&mut s, "ผมไม่ชอบชาใช่ปะค้าบบ?");
    let c = t.chosen.unwrap();
    assert_eq!(c.act, Act::AskWhether);
    assert_eq!(c.scope, [Operator::Negate, Operator::Prefer]);
    assert_eq!(s.revision(), 0);
}
#[test]
fn no_crossing_or_subword() {
    for raw in ["ผมมี; แมววิ่ง", "ฉันมี, หมาเดิน", "ผมมีแมวป่า"]
    {
        let t = Engine::default().turn(&mut Session::default(), raw);
        assert_eq!(t.status, Status::Partial);
        assert!(
            t.partials.iter().all(|p| p.missing.contains(&Role::Item)
                && !p.anchors.iter().any(|a| a.role == Role::Item)),
            "{raw}"
        );
    }
}
#[test]
fn published_name() {
    let e = Engine::default();
    let mut s = Session::default();
    for label in ["ผา", "Zelora"] {
        let t = e.turn(&mut s, &format!("ผมชื่อ{label}"));
        assert_eq!(t.status, Status::Partial);
        assert!(t.response.contains(&format!("คุณชื่อ{label}ใช่ไหม")));
        assert_eq!(t.revision_before, t.revision_after);
        let yes = e.turn(&mut s, "ใช่ครับ");
        assert_eq!(yes.plan, Plan::Named);
        assert!(yes.response.contains(label));
        assert_eq!(yes.revision_after, t.revision_after + 1);
        assert!(e.turn(&mut s, "ผมชื่ออะไร").response.contains(label));
    }
}
#[test]
fn resolve_person() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "เพื่อนผมชื่อ«กานต์»");
    e.turn(&mut s, "พี่ผมชื่อ«อรุณ»");
    let t = e.turn(&mut s, "เขาชอบกาแฟ");
    assert!(t.response.contains("ใคร"));
    let a = e.turn(&mut s, "กานต์");
    assert_eq!(a.revision_after, 3);
    assert!(e.turn(&mut s, "เขาชอบอะไร").response.contains("กาแฟ"));
}
#[test]
fn missing_object() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "ฉันอ่าน");
    let t = e.turn(&mut s, "นิยาย");
    assert_eq!(t.revision_after, 1);
    assert_eq!(e.turn(&mut s, "ผมอ่านนิยายไหม").plan, Plan::Matches(true));
}
#[test]
fn continuation() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "ผมมีแมวสองตัว");
    assert_eq!(e.turn(&mut s, "หมาอีกสามตัว").plan, Plan::Recorded(3));
    assert_eq!(e.turn(&mut s, "รวมกี่ตัว").reasoning.unwrap().total, Some(5));
    assert_eq!(
        e.turn(&mut s, "แล้วของมาลีล่ะ").plan,
        Plan::Reasoned(Verdict::Unknown)
    );
}
#[test]
fn composed_events() {
    let e = Engine::default();
    let mut s = Session::default();
    for raw in ["ผมชอบเขียนโปรแกรม", "ผมไปเรียนมา", "ผมอยากไปเที่ยว"]
    {
        assert_eq!(e.turn(&mut s, raw).status, Status::Understood, "{raw}");
    }
    let t = e.turn(&mut s, "วันนี้เหนื่อยมากเลยอะ");
    assert!(t.response.contains("เหนื่อยมาก"));
    assert_eq!(t.revision_after, t.revision_before);
}
#[test]
fn separate_clauses() {
    let t = Engine::default().turn(&mut Session::default(), "ผมมีแมวสองตัวกับหมาสามตัว");
    assert_eq!(t.status, Status::Partial);
    assert!(t.response.contains("แมว") && t.response.contains("หมา"));
    assert_eq!(t.revision_after, 0);
}
#[test]
fn previous_proof() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "ผมมีแมว2ตัว");
    e.turn(&mut s, "ผมมีหมา3ตัว");
    let q = "ผมมีสัตว์รวมกี่ตัว";
    let old = e.turn(&mut s, q).reasoning.unwrap();
    e.turn(&mut s, "ผมมีหมา4ตัว");
    let t = e.turn(&mut s, "ทำไมถึงเป็นห้า");
    assert_eq!(t.revision_after, 3);
    assert_eq!(t.reasoning.unwrap().trace, old.trace);
    assert!(t.response.contains("2 + 3 = 5"));
    assert_eq!(e.turn(&mut s, q).reasoning.unwrap().total, Some(6));
}
#[test]
fn group_parent() {
    let e = Engine::default();
    let mut s = Session::default();
    for raw in ["ผมไม่มีสัตว์", "ผมมีแมว2ตัว", "ผมมีหมา3ตัว", "ผมมีวาฬ2ตัว"]
    {
        e.turn(&mut s, raw);
    }
    let t = e.turn(&mut s, "ผมมีสัตว์รวมกี่ตัว");
    assert_eq!(t.response.matches("คุณเคยรายงาน").count(), 1);
    assert_eq!(
        t.reasoning
            .unwrap()
            .trace
            .iter()
            .filter(|p| matches!(p, Proof::CountBound { .. }))
            .count(),
        3
    );
}
#[test]
fn cancel_expire_replace_and_fail_delivery() {
    let e = Engine::default();
    let mut s = Session::default();
    for raw in ["ไม่ใช่", "ใช่ไหม", "ใช่?", "สวัสดี", "ผมชื่ออะไร", "ไม่ใช่ครับ"]
    {
        assert!(e.turn(&mut s, "ผมชื่อผา").pending.is_some());
        e.turn(&mut s, raw);
        e.turn(&mut s, "ใช่");
        assert_eq!(s.revision(), 0);
    }
    for raw in [
        "ผมชื่อผาใช่ไหม",
        "ผมชื่อผา?",
        "ผมไม่ได้ชื่อผา",
        "ผมชื่อผานะคะ",
        "ผมชื่อผาจิงดิ",
        "ผมชื่อผาใช่มะ",
    ] {
        assert!(e.turn(&mut s, raw).pending.is_none(), "{raw}");
        e.turn(&mut s, "ใช่");
        assert_eq!(s.revision(), 0);
    }
    assert!(e.turn_with_output(&mut s, "ผมชื่อผา", |_| Err(())).is_err());
    e.turn(&mut s, "ใช่");
    assert_eq!(s.revision(), 0);
    e.turn(&mut s, "ผมชื่อผา");
    s.reset();
    e.turn(&mut s, "ใช่");
    assert_eq!(s.revision(), 0);
    e.turn(&mut s, "ผมชื่อผา");
    e.turn(&mut s, "ผมชื่อธาร");
    let a = e.turn(&mut s, "ใช่ค้าบบ");
    assert_eq!(a.plan, Plan::Named);
    assert!(a.response.contains("ธาร"));
    assert_eq!(a.chosen.unwrap().reference, Reference::Answer);
    assert_eq!(e.turn(&mut s, "ใช่").revision_after, 1);
}
#[test]
fn duplicate_or_unknown_people_are_not_resolved() {
    let e = Engine::default();
    let mut s = Session::default();
    for _ in 0..2 {
        e.turn(&mut s, "เพื่อนผมชื่อ«ภพ»");
    }
    for name in ["ภพ", "«ภพ»", "วายุ", "ใช่"] {
        e.turn(&mut s, "เขาชอบชา");
        let a = e.turn(&mut s, name);
        assert!(a.chosen.is_none());
        assert_eq!(s.revision(), 2);
    }
}
#[test]
fn disputed_quantity_and_competing_force() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "ฉันมีหนังสือสองเล่ม");
    let d = e.turn(&mut s, "ผมไม่มีหนังสือสองเล่ม");
    assert_eq!(d.pending.unwrap().kind, Clarification::DisputedCount);
    assert_eq!(e.turn(&mut s, "สามเล่ม").plan, Plan::Recorded(3));
    let q = e.turn(&mut s, "ผมชอบชานะคะ");
    assert_eq!(q.pending.unwrap().kind, Clarification::PreferenceAct);
    assert_eq!(e.turn(&mut s, "ใช่").revision_after, 4);
    assert_eq!(e.turn(&mut s, "แก้เป็น4เล่ม").plan, Plan::Clarify);
}
#[test]
fn transfer_and_transformation_limits() {
    let e = Engine::with_resources(
        "ซ่อม transitive fix machine\nนาฬิกา object watch machine\nหย๋อ question polar - colloquial",
    )
    .unwrap();
    let mut s = Session::default();
    e.turn(&mut s, "มาลีซ่อม");
    assert_eq!(e.turn(&mut s, "นาฬิกา").revision_after, 1);
    let q = e.turn(&mut s, "มาลีซ่อมนาฬิกาหย๋อ");
    assert_eq!(q.plan, Plan::Matches(true));
    assert!(
        q.evidence
            .iter()
            .any(|w| w.transformation == Transformation::Colloquial)
    );
    assert_eq!(
        e.turn(&mut s, "ผมมีแมว2ตัวค้าบบบบบบบบบบ").status,
        Status::Incomplete
    );
    assert_eq!(s.revision(), 1);
    assert_ne!(e.turn(&mut s, "สวสดา").plan, Plan::Greet);
}

#[test]
fn clauses_keep_separate_scopes() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "ผมมีแมว4ตัว");
    for raw in [
        "ผมอยากไปเที่ยว แต่พรุ่งนี้ต้องเรียน",
        "มาลีไม่อยากวิ่งและสมชายอยากนอน",
        "ผมมีแมว แต่ไม่รู้ว่ากี่ตัว",
    ] {
        let t = e.turn(&mut s, raw);
        assert_eq!(t.status, Status::Partial, "{raw}");
        assert_eq!(t.revision_after, 1);
        assert!(t.response.contains("ยังไม่ได้บันทึก"));
        assert!(t.focus_after.is_none());
    }
}
#[test]
fn proof_publication_expiry_and_unknown() {
    let e = Engine::default();
    let mut s = Session::default();
    for why in ["ทำไมถึงตอบแบบนั้น", "รู้ได้ไง", "ใช้ข้อมูลอะไรตอบ"]
    {
        let q = e.turn(&mut s, "แมวเป็นสัตว์ไหม");
        let a = e.turn(&mut s, why);
        assert_eq!(a.reasoning.unwrap().trace, q.reasoning.unwrap().trace);
        assert_eq!(a.revision_after, 0);
    }
    let q = "หนังสือเป็นปลาไหม";
    e.turn(&mut s, q);
    assert_eq!(
        e.turn(&mut s, "รู้ได้ไง").reasoning.unwrap().verdict,
        Verdict::Unknown
    );
    s.reset();
    assert!(e.turn_with_output(&mut s, q, |_| Err(())).is_err());
    assert!(e.turn(&mut s, "รู้ได้ไง").reasoning.is_none());
    e.turn(&mut s, "ผมมีหมา5ตัว");
    e.turn(&mut s, "รวมกี่ตัว");
    for _ in 0..3 {
        e.turn(&mut s, "ขอบคุณ");
    }
    assert!(e.turn(&mut s, "ทำไมถึงเป็นห้า").reasoning.is_none());
}
#[test]
fn natural_introductions_keep_competition() {
    let e = Engine::default();
    let mut s = Session::default();
    for raw in ["เพื่อนผมชื่อกานต์", "น้องผมชื่อภพ"]
    {
        e.turn(&mut s, raw);
        assert_eq!(e.turn(&mut s, "ใช่").plan, Plan::Named);
    }
    let ask = e.turn(&mut s, "เขาชอบชา");
    assert_eq!(ask.revision_after, 2);
    assert_eq!(ask.pending.unwrap().choices.len(), 2);
    let answer = e.turn(&mut s, "กานต์");
    assert!(matches!(
        answer.chosen.unwrap().frame,
        Frame::Interest {
            actor: Entity::Related(_, 2),
            ..
        }
    ));
}
#[test]
fn local_answer_does_not_authorize_a_report() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "ผมมีแมวสองตัว");
    let t = e.turn(&mut s, "คุณชื่ออะไร; ผมมีแมวป่า");
    assert_eq!(t.status, Status::Partial);
    assert!(t.response.contains("Thai-Rule-Based-RV"));
    assert!(t.response.contains("ยังไม่"));
    assert!(t.chosen.is_none() && t.focus_after.is_none());
    assert_eq!(s.revision(), 1);
    assert!(
        !e.turn(&mut s, "ถ้าคุณชื่ออะไร; ซอร์ก")
            .response
            .contains("Thai-Rule-Based-RV")
    );
}
#[test]
fn continuation_needs_live_report_and_distinct_new_item() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "มาลีมีแมว2ตัว");
    e.turn(&mut s, "แมวอีก2ตัว");
    assert_eq!(s.revision(), 1);
    e.turn(&mut s, "มาลีมีแมวกี่ตัว");
    e.turn(&mut s, "หมาอีก2ตัว");
    assert_eq!(s.revision(), 1);
    e.turn(&mut s, "ผมมีแมว2ตัว");
    e.turn(&mut s, "ขอบคุณ");
    e.turn(&mut s, "หมาอีก2ตัว");
    assert_eq!(s.revision(), 2);
}

#[test]
fn preference_argument_and_ability() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "ผมชอบ");
    let a = e.turn(&mut s, "ชา");
    assert_eq!(a.revision_after, 1);
    assert!(e.turn(&mut s, "ผมชอบอะไร").response.contains("ชา"));
    for raw in ["ผมวิ่งได้ไหม", "ผมเขียนโปรแกรมเป็นไหม"]
    {
        let t = e.turn(&mut s, raw);
        assert_eq!(t.plan, Plan::Unknown);
        assert_eq!(t.revision_after, 1);
    }
    assert_eq!(e.turn(&mut s, "ผมวิ่งดี").plan, Plan::Describe);
    assert_eq!(s.revision(), 1);
    assert!(matches!(e.turn(&mut s, "ผมรู้สึกดี").plan, Plan::Reflect(_)));
}
#[test]
fn degree_tone_and_conflicting_variant() {
    let e = Engine::default();
    let mut s = Session::default();
    let t = e.turn(&mut s, "ฉันเหนื่อยมากๆว่ะ");
    let c = t.chosen.unwrap();
    assert!(c.ending.rough);
    assert_eq!(c.scope, [Operator::Intensity(Degree::High)]);
    assert_eq!(t.revision_after, 1);
    assert!(!t.response.contains("หยาบ"));
    let e = Engine::with_resources("ค้าบบ social thanks -").unwrap();
    let t = e.turn(&mut s, "ค้าบบ");
    assert_eq!(t.status, Status::Ambiguous);
    assert_eq!(t.revision_after, 1);
}

#[test]
fn scope_and_budget_checks() {
    let e = Engine::default();
    let mut s = Session::default();
    let t = e.turn(&mut s, "ผมอยากไปเที่ยว แต่พรุ่งนี้ต้องเรียน");
    let [a, b] = &t.clauses[0];
    assert_eq!(a.scope, [Operator::Desire]);
    assert_eq!(
        b.scope,
        [Operator::Temporal(Time::Future), Operator::Obligation]
    );
    assert!(b.actor.is_none());
    let t = e.turn(&mut s, "ผมมีหมาสองตัวและแมวสามเล่ม");
    assert!(t.clauses.is_empty());
    assert_eq!(s.revision(), 0);
    let t = Engine::default()
        .with_work_limits(2048, 1, 2048)
        .turn(&mut s, "ผมมีแมวสองตัวกับหมาสามตัว");
    assert_eq!(t.status, Status::Incomplete);
    assert_eq!(s.revision(), 0);
    e.turn(&mut s, "ผมชื่อธาร");
    let t = Engine::default()
        .with_memory_limits(0, 256)
        .turn(&mut s, "ใช่");
    assert_eq!(t.status, Status::Incomplete);
    assert_eq!(s.revision(), 0);
    assert!(t.pending.is_none());
    assert_eq!(e.turn(&mut s, "ใช่").revision_after, 0);
    let t = e.turn(&mut s, &"คับ".repeat(33));
    assert_eq!(t.status, Status::Incomplete);
    assert_eq!(t.variations, 64);
}
#[test]
fn proof_control_cases() {
    let e = Engine::default();
    let mut s = Session::default();
    let mut other = Session::default();
    e.turn(&mut s, "ผมมีแมวสองตัว");
    e.turn(&mut s, "รวมกี่ตัว");
    assert!(e.turn(&mut other, "รู้ได้ไง").reasoning.is_none());
    assert!(e.turn(&mut s, "ทำไมถึงเป็นสาม").reasoning.is_none());
    assert!(e.turn(&mut s, "รู้ได้ไง").reasoning.is_none());
    s.reset();
    assert!(e.turn(&mut s, "ทำไมถึงเป็นสอง").reasoning.is_none());
    e.turn(&mut s, "ผมไม่มีสัตว์");
    e.turn(&mut s, "ผมมีหมา2ตัว");
    let c = e.turn(&mut s, "รวมกี่ตัว");
    let t = e.turn(&mut s, "รู้ได้ไง");
    assert_eq!(t.proof_source, Some((c.context_after, c.revision_after)));
    assert_eq!(t.reasoning.unwrap().verdict, Verdict::Conflict);
    e.turn(&mut s, "แมวเป็นสัตว์ไหม");
    let t = Engine::default()
        .with_reasoning_limits(ReasonWork::default())
        .turn(&mut s, "รู้ได้ไง");
    assert_eq!(t.status, Status::Incomplete);
    assert!(t.chosen.is_none() && t.reasoning.is_none());
}
#[test]
fn polite_referent_and_query_contrast() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "เพื่อนผมชื่อ«กานต์»");
    e.turn(&mut s, "พี่ผมชื่อ«ภพ»");
    e.turn(&mut s, "เขาชอบชา");
    assert_eq!(e.turn(&mut s, "กานต์ใช่ไหม").revision_after, 2);
    e.turn(&mut s, "เขาชอบชา");
    let t = e.turn(&mut s, "หมายถึงกานต์ครับ");
    assert_eq!(t.revision_after, 3);
    assert!(t.chosen.unwrap().ending.polite);
}

#[test]
fn past_marker_precedes_politeness() {
    let e = Engine::default();
    let mut s = Session::default();
    let t = e.turn(&mut s, "ฉันไปทำงานมาคับ");
    assert!(t.response.contains("ไปทำงานมา"));
    let c = t.chosen.unwrap();
    assert_eq!(c.scope, [Operator::Temporal(Time::Past)]);
    assert!(
        c.anchors
            .iter()
            .any(|a| a.role == Role::Time && t.evidence[a.edge].surface == "มา")
    );
}

#[test]
fn withdrawal_controls_the_question_across_domains() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "ผมมีหมาสองตัว");
    for q in ["คุณชื่ออะไร", "ทำไรได้คับ", "คุณทำอะไรได้", "คุณชื่อไรครับ"]
    {
        for tail in ["ไม่ต้องตอบ", "ยกเลิก", "ไม่ต้องตอบค้าบบ", "ยกเลิกครับ"]
        {
            let raw = format!("{q}； {tail}");
            let t = e.turn(&mut s, &raw);
            assert_eq!(t.status, Status::Partial, "{raw}");
            assert!(
                !matches!(t.plan, Plan::AskMissing(Request::AnswerPart(_))),
                "{raw}"
            );
            assert!(!t.response.contains("Thai-Rule-Based-RV") && !t.response.contains("ช่วยจำชื่อ"));
            assert!(t.response.contains("ยกเลิก") || t.response.contains("ไม่ตอบ"));
            assert!(t.chosen.is_none() && t.pending.is_none() && t.focus_after.is_none());
            assert_eq!(t.revision_after, 1);
        }
    }
}
#[test]
fn unresolved_scope_cannot_license_a_local_answer() {
    let e = Engine::default();
    let mut s = Session::default();
    for right in [
        "ซอร์ก",
        "ถ้ามาลีวิ่ง",
        "ไม่ใช่",
        "แก้เป็นสามตัว",
        "ไม่ต้องตอบไหม",
        "ผมวิ่ง แต่ไม่ต้องตอบ",
        "ผมมีหมา; ยกเลิก",
        "ผมมีแมวซอร์ก ยกเลิก",
        "ผมมีหมา ถ้า",
        "ไม่ต้องตอบซอร์ก",
        "ไม่ยกเลิก",
        "ตอบถ้าผมวิ่ง",
    ] {
        let t = e.turn(&mut s, &format!("คุณชื่ออะไร; {right}"));
        assert!(!t.response.contains("Thai-Rule-Based-RV"), "{right}");
        assert!(t.pending.is_none() && t.chosen.is_none());
        assert_eq!(s.revision(), 0);
    }
}
#[test]
fn independent_reports_with_negation_and_other_objects() {
    let e = Engine::with_resources("ปั่น activity cycle -\nบัว owner bua -").unwrap();
    let mut s = Session::default();
    for tail in [
        "ผมไม่วิ่ง",
        "มาลีไม่เหนื่อย",
        "ผมยกเลิกวิ่ง",
        "บัวไม่ปั่น",
        "ฉันมีหนังสือสองเล่ม",
        "ผมชอบ«ยกเลิก»",
        "ผมชอบ«ไม่ต้องตอบ»",
    ] {
        let t = e.turn(&mut s, &format!("คุณชื่ออะไร; {tail}"));
        assert_eq!(t.status, Status::Partial, "{tail}");
        assert!(t.response.contains("Thai-Rule-Based-RV"), "{tail}");
        assert!(t.chosen.is_none() && t.pending.is_none());
        assert_eq!(s.revision(), 0);
        assert!(!t.clauses.is_empty(), "{tail}");
    }
}
#[test]
fn opaque_labels_are_single_edges() {
    let e = Engine::default();
    let mut s = Session::default();
    for label in [
        "ค้าบบบบบบบบบบบ",
        "กานต์กานต์กานต์",
        "อะไรใช่ไหม?",
        "ไม่ใช่",
        "ไม่ต้องตอบ",
        "ผม มี แมว",
        "ผา; ยกเลิก",
        &"x".repeat(128),
    ] {
        let raw = format!("ผมชื่อ«{label}»ครับ");
        let t = e.turn(&mut s, &raw);
        assert_eq!(t.plan, Plan::Named, "{raw}");
        assert_eq!(t.variations, 0);
        let edge = &t.evidence[t.chosen.as_ref().unwrap().slot.as_ref().unwrap().edge];
        assert_eq!(edge.class, Class::Quoted);
        assert_eq!(edge.concept, label);
        assert_eq!(raw[edge.span.clone()], format!("«{label}»"));
        assert_eq!(
            t.evidence
                .iter()
                .filter(|w| w.span.start < edge.span.end && w.span.end > edge.span.start)
                .count(),
            1
        );
        assert!(e.turn(&mut s, "ผมชื่ออะไร").response.contains(label));
        let q = e.turn(&mut s, &format!("ผมชื่อ«{label}»ใช่ไหมคับ"));
        assert_eq!(q.plan, Plan::Matches(true));
        assert_eq!(q.revision_after, t.revision_after);
    }
}
#[test]
fn quote_barrier_and_budgets() {
    let e = Engine::with_resources("ชื่อ«นก» activity alias -\n«นก»ครับ activity song -").unwrap();
    let mut s = Session::default();
    let t = e.turn(&mut s, "ผมชื่อ«นก»ครับ");
    assert_eq!(t.plan, Plan::Named);
    assert!(!t.evidence.iter().any(|x| x.class == Class::Activity));
    for raw in [
        "ผมชื่อ«นก",
        "ผมชื่อนก»",
        "ผมชื่อ««นก»»",
        "ผมชื่อ«น«ก»",
        "ผมชื่อ« »",
        &format!("ผมชื่อ«{}»", "x".repeat(129)),
    ] {
        let t = e.turn(&mut s, raw);
        assert_eq!(t.revision_before, t.revision_after);
        assert!(t.pending.is_none() && t.chosen.is_none(), "{raw}");
    }
    let raw = "ผมชื่อ«ค้าบบบบบบบบบบบ»";
    let t = e.turn(&mut s, raw);
    assert_eq!(t.plan, Plan::Named);
    let short = Engine::with_resources("ชื่อ«นก» activity alias -\n«นก»ครับ activity song -")
        .unwrap()
        .with_lexical_limits(t.scan_steps - 1, 512)
        .turn(&mut s, raw);
    assert_eq!(short.status, Status::Incomplete);
    assert!(short.rules.contains(&"limit.scan"));
    assert_eq!(e.turn(&mut s, "ค้าบบบบบบบบบบบ").status, Status::Incomplete);
}
#[test]
fn state_answer_binds_only_the_missing_experiencer() {
    let e = Engine::with_resources("เพลีย state drained -\nบัว owner bua -").unwrap();
    for (raw, reply, actor, condition, time, degree) in [
        (
            "วันนี้เหนื่อยมากเลยอะ",
            "ผมครับ",
            Entity::Speaker,
            "tired",
            Time::Today,
            Degree::High,
        ),
        (
            "เมื่อวานเพลียนิดหน่อย",
            "บัวค่ะ",
            Entity::Person("bua".into()),
            "drained",
            Time::Past,
            Degree::Low,
        ),
        (
            "วันนี้ง่วงมาก",
            "มาลี",
            Entity::Person("malee".into()),
            "sleepy",
            Time::Today,
            Degree::High,
        ),
    ] {
        let mut s = Session::default();
        let ask = e.turn(&mut s, raw);
        assert_eq!(ask.status, Status::Partial);
        assert_eq!(s.revision(), 0);
        assert!(ask.pending.is_some(), "{raw}");
        let t = e.turn(&mut s, reply);
        let c = t.chosen.unwrap();
        assert_eq!(
            c.frame,
            Frame::State {
                experiencer: actor,
                condition: condition.into()
            }
        );
        assert_eq!(c.reference, Reference::Answer);
        assert_eq!(c.act, Act::Assert);
        assert_eq!(
            c.scope,
            [Operator::Temporal(time), Operator::Intensity(degree)]
        );
        assert!(c.anchors.iter().any(|a| a.role == Role::Experiencer));
        assert_eq!(t.plan, Plan::Describe);
        assert_eq!(s.revision(), 1);
        assert!(t.focus_after.is_none());
        if time == Time::Today && condition == "tired" {
            assert_eq!(t.response, "เข้าใจว่าวันนี้คุณเหนื่อยมากครับ");
        }
    }
}
#[test]
fn state_answers_expire_or_remain_uncertain() {
    let e = Engine::default();
    let mut s = Session::default();
    for raw in [
        "วันนี้เหนื่อยมากไหม",
        "ถ้าวันนี้เหนื่อยมาก",
        "เหนื่อยมากซอร์ก",
        "วันนี้อาจเหนื่อยมาก",
        "เหนื่อยมากนะคะ",
    ] {
        assert!(e.turn(&mut s, raw).pending.is_none(), "{raw}");
        e.turn(&mut s, "ฉัน");
        assert_eq!(s.revision(), 0);
    }
    for reply in ["เขา", "ผม?", "ผมกับมาลี", "ใช่", "ไม่ใช่", "สวัสดี", "มาลีหรือสมชาย"]
    {
        e.turn(&mut s, "วันนี้เหนื่อยมากเลยอะ");
        e.turn(&mut s, reply);
        e.turn(&mut s, "ผมครับ");
        assert_eq!(s.revision(), 0);
    }
}
#[test]
fn target_answer_does_not_restore_disputed_count() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "ผมมีแมวสองตัว");
    e.turn(&mut s, "ผมไม่มีแมวสองตัว");
    let q = e.turn(&mut s, "แก้เป็นสามตัว");
    assert_eq!(q.plan, Plan::Clarify);
    assert!(q.pending.is_some());
    assert!(q.response.contains("จำนวน"));
    let t = e.turn(&mut s, "หมายถึงแมวของผม");
    assert_eq!(t.status, Status::Understood);
    assert!(t.response.contains("แมว") && t.response.contains("จำนวน"));
    assert!(t.focus_after.is_none() && t.pending.is_none());
    for raw in ["ใช่", "สามตัว", "แก้เป็นสี่ตัว"] {
        e.turn(&mut s, raw);
        assert_eq!(s.revision(), 2);
        assert_eq!(s.fact("speaker", "cat").unwrap().usable_count(), None);
    }
    assert_eq!(e.turn(&mut s, "ฉันมีแมวสี่ตัว").plan, Plan::Recorded(4));
}
#[test]
fn relations_are_authorized_by_scope_and_not_the_separator() {
    let e = Engine::default();
    let mut s = Session::default();
    for (tail, relation) in [
        ("ไม่ต้องตอบ", ClauseRelation::Withdrawal),
        ("ยกเลิกคำถาม", ClauseRelation::Withdrawal),
        ("ถ้าผมวิ่ง", ClauseRelation::Conditional),
        ("ไม่ตอบ", ClauseRelation::Reject),
        ("แก้เป็นสองตัว", ClauseRelation::Correction),
        ("ซอร์ก", ClauseRelation::Unknown),
        ("ฉันมีหมาซอร์ก", ClauseRelation::Unknown),
        ("ผมไม่ชอบชา", ClauseRelation::Independent),
    ] {
        let t = e.turn(&mut s, &format!("คุณชื่ออะไร; {tail}"));
        let [a, b] = &t.clauses[0];
        assert_eq!(a.act, Some(Act::AskInfo));
        assert_eq!(b.relation.as_ref(), Some(&relation), "{tail}");
        assert_eq!(
            t.response.contains("Thai-Rule-Based-RV"),
            relation == ClauseRelation::Independent
        );
        if relation == ClauseRelation::Withdrawal {
            assert_eq!(b.act, Some(Act::Withdraw));
            assert_eq!(t.plan, Plan::Withdrawn);
        }
        if tail == "ไม่ต้องตอบ" {
            assert_eq!(b.scope, [Operator::Negate, Operator::Obligation]);
        }
        if relation == ClauseRelation::Independent {
            assert_eq!(b.scope, [Operator::Negate, Operator::Prefer]);
        }
        assert_eq!(s.revision(), 0);
    }
}
#[test]
fn experiencer_scope_and_competition() {
    let e = Engine::default();
    let mut s = Session::default();
    let raw = "วันนี้ไม่เหนื่อยมาก";
    let ask = e.turn(&mut s, raw);
    assert_eq!(ask.pending.as_ref().unwrap().raw, raw);
    let a = e.turn(&mut s, "มาลีครับ");
    assert_eq!(
        a.chosen.unwrap().scope,
        [
            Operator::Temporal(Time::Today),
            Operator::Negate,
            Operator::Intensity(Degree::High)
        ]
    );
    assert!(a.response.contains("วันนี้มาลีไม่เหนื่อยมาก"));
    e.turn(&mut s, "เพื่อนผมชื่อ«มาลี»");
    e.turn(&mut s, raw);
    let amb = e.turn(&mut s, "มาลี");
    assert_eq!(amb.status, Status::Ambiguous);
    assert!(amb.chosen.is_none());
    assert_eq!(s.revision(), 2);
}

#[test]
fn transferred_tail_roles_and_explicit_addressee() {
    let e = Engine::with_resources(
        "ปลด reply cancel -\nชี้แจง answer respond -\nงีบ activity nap -\nริมธาร modifier habitat -",
    )
    .unwrap();
    for tail in ["คุณไม่ต้องชี้แจงคับ", "ปลด", "ยกเลิกคำถาม", "ไม่ต้องตอบ"]
    {
        let t = e.turn(&mut Session::default(), &format!("คุณทำอะไรได้; {tail}"));
        assert_eq!(t.plan, Plan::Withdrawn, "{tail}");
        assert_eq!(t.revision_after, 0);
    }
    for tail in ["ฉันปลดงีบ", "ผมมีหมาริมธาร", "ยกเลิกวิ่ง"]
    {
        let t = e.turn(&mut Session::default(), &format!("คุณทำอะไรได้; {tail}"));
        assert_eq!(
            t.plan,
            Plan::AskMissing(Request::AnswerPart(Attribute::Capabilities)),
            "{tail}"
        );
        assert_eq!(t.revision_after, 0);
    }
    let t = e.turn(&mut Session::default(), "คุณชื่ออะไร; ตอบสั้นๆ");
    assert_eq!(t.clauses[0][1].relation, Some(ClauseRelation::Extension));
    assert_eq!(t.plan, Plan::Clarify);
    assert!(!t.response.contains("Thai-Rule-Based-RV"));
}
#[test]
fn grounded_state_requires_live_publication_and_budget() {
    let e = Engine::default();
    let mut s = Session::default();
    let mut other = Session::default();
    let ask = "วันนี้เหนื่อยมากเลยอะ";
    e.turn(&mut s, ask);
    assert!(e.turn(&mut other, "ผมครับ").chosen.is_none());
    s.reset();
    assert!(e.turn(&mut s, "ผมครับ").chosen.is_none());
    assert!(e.turn_with_output(&mut s, ask, |_| Err(())).is_err());
    assert!(s.pending().is_none());
    assert!(e.turn(&mut s, "ผมครับ").chosen.is_none());
    e.turn(&mut s, ask);
    let t = Engine::default()
        .with_memory_limits(0, 256)
        .turn(&mut s, "ผมครับ");
    assert_eq!(t.status, Status::Incomplete);
    assert!(s.pending().is_none());
    assert_eq!(s.revision(), 0);
    let t = Engine::default()
        .with_work_limits(2048, 2, 2048)
        .turn(&mut s, "คุณชื่ออะไร; ไม่ต้องตอบ");
    assert_eq!(t.status, Status::Incomplete);
    assert!(t.chosen.is_none() && t.pending.is_none());
    assert_eq!(t.plan, Plan::Retry);
}
#[test]
fn quoted_slot_has_external_force_and_no_internal_variations() {
    let e = Engine::default();
    let mut s = Session::default();
    for raw in [
        "ผมชื่อ«ไม่ใช่ ค้าบบบบบบบบบ»ไหม",
        "ถ้าผมชื่อ«ไม่»",
        "ผมชื่อ«อะไร»นะคะ",
        "ผมไม่ได้ชื่อ«หวัดดี»",
    ] {
        let t = e.turn(&mut s, raw);
        assert_eq!(s.revision(), 0);
        assert!(t.pending.is_none());
        assert_eq!(t.variations, 0);
        assert_eq!(
            t.evidence
                .iter()
                .filter(|w| w.class == Class::Quoted)
                .count(),
            1
        );
    }
    let raw = "ผมชื่อ«ค้าบบบบบบบบบบบ»";
    let a = e.turn(&mut s, raw);
    let b = e.turn(&mut s, &raw.replace("บ", "ก"));
    assert_eq!(a.scan_steps, b.scan_steps);
    assert_eq!(a.evidence.len(), b.evidence.len());
    assert_eq!(a.variations, 0);
    assert_eq!(b.variations, 0);
    let t = Engine::default()
        .with_lexical_limits(4096, 2)
        .turn(&mut s, raw);
    assert_eq!(t.status, Status::Incomplete);
    assert!(t.rules.contains(&"limit.edges"));
    assert_eq!(s.revision(), 2);
}
#[test]
fn state_accepts_one_introduced_referent_but_not_namesakes() {
    let e = Engine::default();
    let mut s = Session::default();
    let ask = "วันนี้หิวมาก";
    e.turn(&mut s, "เพื่อนผมชื่อ«กานต์»");
    e.turn(&mut s, ask);
    let t = e.turn(&mut s, "กานต์ครับ");
    assert_eq!(t.revision_after, 2);
    let c = t.chosen.unwrap();
    assert!(matches!(
        c.frame,
        Frame::State {
            experiencer: Entity::Related(_, 1),
            ..
        }
    ));
    assert!(c.anchors.iter().any(|a| a.role == Role::Experiencer));
    e.turn(&mut s, "น้องผมชื่อ«กานต์»");
    e.turn(&mut s, ask);
    let t = e.turn(&mut s, "กานต์");
    assert_eq!(t.status, Status::Ambiguous);
    assert!(t.chosen.is_none());
    assert_eq!(s.revision(), 3);
}

fn check_identity_collision(e: &Engine, introductions: &[&str], reply: &str) {
    let mut s = Session::default();
    for introduction in introductions {
        assert_eq!(e.turn(&mut s, introduction).plan, Plan::Named);
    }
    let ask = e.turn(&mut s, "เหนื่อยมาก");
    assert_eq!(ask.pending.unwrap().kind, Clarification::Experiencer);
    let snapshot = |s: &Session| {
        s.memory()
            .map(|(k, v)| (k.clone(), v.current.clone(), v.previous.clone()))
            .collect::<Vec<_>>()
    };
    let before = snapshot(&s);
    let t = e.turn(&mut s, reply);
    assert_eq!(t.input, reply);
    assert_eq!(t.status, Status::Ambiguous, "{reply}");
    assert_eq!(t.pending_before.unwrap().raw, "เหนื่อยมาก");
    assert!(t.evidence.iter().any(|w| {
        matches!(w.class, Class::Owner | Class::Label | Class::Quoted)
            && w.surface == reply
            && &t.input[w.span.clone()] == reply
    }));
    assert!(t.candidates.is_empty());
    assert_eq!(t.plan, Plan::Clarify);
    assert!(t.chosen.is_none() && t.focus_after.is_none());
    assert!(!t.response.contains("บันทึกแล้ว"));
    assert_eq!(t.context_before, ask.context_after);
    assert_eq!(t.context_after, t.context_before + 1);
    assert_eq!(t.revision_after, ask.revision_after);
    assert_eq!(snapshot(&s), before);
    assert!(s.pending().is_none());
}

#[test]
fn identity_speaker_and_friend() {
    for name in ["ภพ", "ริน"] {
        for reply in [name.to_owned(), format!("«{name}»")] {
            check_identity_collision(
                &Engine::default(),
                &[&format!("ผมชื่อ«{name}»"), &format!("เพื่อนผมชื่อ«{name}»")],
                &reply,
            );
        }
    }
}

#[test]
fn identity_quoted_collision() {
    let e = Engine::default();
    check_identity_collision(&e, &["ผมชื่อ«ภพ»", "เพื่อนผมชื่อ«ภพ»"], "«ภพ»");
    check_identity_collision(
        &e,
        &["ผมชื่อ«ภพ»", "ผมเปลี่ยนชื่อเป็น«ริน»", "เพื่อนผมชื่อ«ริน»"],
        "«ริน»",
    );
    check_identity_collision(&e, &["ผมชื่อ«ริน ดาว»", "น้องผมชื่อ«ริน ดาว»"], "«ริน ดาว»");
}

#[test]
fn identity_lexical_collision() {
    let e = Engine::with_resources("ริน owner rin -").unwrap();
    for name in ["มาลี", "ริน"] {
        for reply in [name.to_owned(), format!("«{name}»")] {
            check_identity_collision(&e, &[&format!("เพื่อนผมชื่อ«{name}»")], &reply);
        }
    }
}

#[test]
fn identity_multiple_lexical_entities() {
    let e = Engine::with_resources("ริน owner rin -\nริน owner river -").unwrap();
    for reply in ["ริน", "«ริน»"] {
        check_identity_collision(&e, &[], reply);
    }
}

#[test]
fn identity_unique_state_reports() {
    let e = Engine::with_resources("ริน owner rin -").unwrap();
    for (intro, reply, actor) in [
        ("ผมชื่อ«ภพ»", "ภพ", Entity::Speaker),
        ("ผมชื่อ«ภพ»", "«ภพ»", Entity::Speaker),
        (
            "ผมชื่อ«Thai-Rule-Based-RV»",
            "«Thai-Rule-Based-RV»",
            Entity::Speaker,
        ),
        (
            "เพื่อนผมชื่อ«ริน ดาว»",
            "«ริน ดาว»",
            Entity::Related("friend".into(), 1),
        ),
        ("เพื่อนผมชื่อ«ภพ»", "ภพ", Entity::Related("friend".into(), 1)),
        ("", "ริน", Entity::Person("rin".into())),
        ("", "«ริน»", Entity::Person("rin".into())),
        ("", "«มาลี»", Entity::Person("malee".into())),
    ] {
        let mut s = Session::default();
        if !intro.is_empty() {
            e.turn(&mut s, intro);
        }
        e.turn(&mut s, "วันนี้ไม่เหนื่อยมาก");
        let t = e.turn(&mut s, reply);
        assert_eq!(t.status, Status::Understood, "{reply}");
        let c = t.chosen.unwrap();
        assert_eq!(
            c.frame,
            Frame::State {
                experiencer: actor.clone(),
                condition: "tired".into()
            }
        );
        assert_eq!(
            c.scope,
            [
                Operator::Temporal(Time::Today),
                Operator::Negate,
                Operator::Intensity(Degree::High)
            ]
        );
        assert_eq!(t.revision_after, t.revision_before + 1);
        let key = Key::Semantic(actor, Predicate::State("tired".into()), Time::Today);
        let (_, entry) = s.memory().find(|(k, _)| **k == key).unwrap();
        let Value::Report(report) = &entry.current else {
            panic!()
        };
        assert_eq!(report.status, UseStatus::Historical);
        assert_eq!(report.scope, c.scope);
        assert_eq!(report.datum, Datum::Polarity(false));
    }
}

#[test]
fn identity_current_only_and_explicit_role() {
    let e = Engine::default();
    let mut s = Session::default();
    for raw in ["ผมชื่อ«ภพ»", "ผมเปลี่ยนชื่อเป็น«ริน»", "เพื่อนผมชื่อ«ริน»"]
    {
        assert_eq!(e.turn(&mut s, raw).plan, Plan::Named);
    }
    for reply in ["ภพ", "«ภพ»", "«รินทร์»"] {
        e.turn(&mut s, "ง่วงมาก");
        let t = e.turn(&mut s, reply);
        assert!(t.chosen.is_none() && t.revision_after == 3);
    }
    e.turn(&mut s, "ง่วงมาก");
    assert!(matches!(
        e.turn(&mut s, "ผม").chosen.unwrap().frame,
        Frame::State {
            experiencer: Entity::Speaker,
            ..
        }
    ));
    e.turn(&mut s, "ผมไม่ได้ชื่อ«ริน»");
    e.turn(&mut s, "ง่วงมาก");
    assert!(matches!(
        e.turn(&mut s, "«ริน»").chosen.unwrap().frame,
        Frame::State {
            experiencer: Entity::Related(_, 3),
            ..
        }
    ));
}

#[test]
fn identity_person_stays_in_third_person_domain() {
    let e = Engine::default();
    for reply in ["มาลี", "«มาลี»", "สมชาย", "«สมชาย»", "«ริน»", "ผม"]
    {
        let mut s = Session::default();
        for raw in ["ผมชื่อ«ริน»", "เพื่อนผมชื่อ«มาลี»", "พี่ผมชื่อ«ภพ»"]
        {
            e.turn(&mut s, raw);
        }
        let p = e.turn(&mut s, "เขาชอบชา").pending.unwrap();
        assert_eq!(p.kind, Clarification::Person);
        assert_eq!(p.choices.len(), 2);
        let t = e.turn(&mut s, reply);
        if reply.contains("มาลี") {
            assert!(
                matches!(
                    t.chosen.as_ref().map(|c| &c.frame),
                    Some(Frame::Interest {
                        actor: Entity::Related(_, 2),
                        ..
                    })
                ),
                "{reply}"
            );
            assert_eq!(t.revision_after, 4);
        } else {
            assert!(t.chosen.is_none() && t.revision_after == 3);
        }
    }
}

#[test]
fn identity_lifetime_and_limits() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "เพื่อนผมชื่อ«ริน»");
    e.turn(&mut s, "เหนื่อยมาก");
    assert!(e.turn(&mut Session::default(), "«ริน»").chosen.is_none());
    e.turn(&mut s, "ขอบคุณ");
    assert!(e.turn(&mut s, "«ริน»").chosen.is_none());
    e.turn(&mut s, "เหนื่อยมาก");
    s.reset();
    assert!(e.turn(&mut s, "«ริน»").chosen.is_none());
    for _ in 0..33 {
        e.turn(&mut s, "เพื่อนผมชื่อ«ริน»");
    }
    let t = e.turn(&mut s, "เหนื่อยมาก");
    assert_eq!(t.status, Status::Incomplete);
    assert!(t.pending.is_none() && t.rules.contains(&"limit.people"));
    assert_eq!(s.revision(), 33);
}

#[test]
fn identity_reported_alias_and_lexical_id() {
    let e = Engine::default();
    for reply in ["ภพ", "«ภพ»"] {
        check_identity_collision(&e, &["มาลีชื่อ«ภพ»", "เพื่อนผมชื่อ«ภพ»"], reply);
    }
    for (intro, reply) in [
        ("มาลีชื่อ«ภพ»", "ภพ"),
        ("มาลีชื่อ«มาลี»", "มาลี"),
        ("มาลีชื่อ«มาลี»", "«มาลี»"),
    ] {
        let mut s = Session::default();
        e.turn(&mut s, intro);
        e.turn(&mut s, "เหนื่อยมาก");
        let t = e.turn(&mut s, reply);
        assert!(
            matches!(t.chosen.unwrap().frame, Frame::State { experiencer: Entity::Person(id), .. } if id == "malee")
        );
        assert_eq!(t.revision_after, 2);
    }
}

#[test]
fn identity_unknown_delimited_referent() {
    let e = Engine::default();
    for ask in ["เหนื่อยมาก", "เขาชอบชา"] {
        let mut s = Session::default();
        e.turn(&mut s, "เพื่อนผมชื่อ«ริน»");
        e.turn(&mut s, "พี่ผมชื่อ«ริน»");
        for reply in ["ริน", "«ริน»", "«รินทร์»"] {
            assert!(e.turn(&mut s, ask).pending.is_some());
            let t = e.turn(&mut s, reply);
            if reply == "«รินทร์»" {
                assert_eq!(t.plan, Plan::Unknown);
                assert!(!t.response.contains("จำนวน"));
            } else {
                assert_eq!(t.status, Status::Ambiguous);
            }
            assert!(t.chosen.is_none() && t.focus_after.is_none());
            assert_eq!(t.revision_after, 2);
        }
    }
}

#[test]
fn identity_budget_expires_before_second_match() {
    let e = Engine::with_resources("ริน owner river -\nริน owner rin -").unwrap();
    let mut s = Session::default();
    e.turn(&mut s, "เหนื่อยมาก");
    // เดิน Trie สามอักขระแล้วตรวจได้เพียงรหัสแรก
    let t = e.with_memory_limits(4, 256).turn(&mut s, "«ริน»");
    assert_eq!(t.status, Status::Incomplete);
    assert_eq!(t.memory_steps, 4);
    assert!(t.rules.contains(&"limit.memory"));
    assert!(t.chosen.is_none() && s.pending().is_none());
    assert_eq!(s.revision(), 0);
}

fn boundary_session(e: &Engine, person: bool, short: &str, long: &str) -> Session {
    let mut s = Session::default();
    let (one, two, ask) = if person {
        ("เพื่อนผม", "น้องผม", "เขาชอบชา")
    } else {
        ("ผม", "เพื่อนผม", "เหนื่อยมาก")
    };
    for (role, name) in [(one, short), (two, long)] {
        assert_eq!(
            e.turn(&mut s, &format!("{role}ชื่อ«{name}»")).plan,
            Plan::Named
        );
    }
    let p = e.turn(&mut s, ask).pending.unwrap();
    assert_eq!(
        p.kind,
        if person {
            Clarification::Person
        } else {
            Clarification::Experiencer
        }
    );
    s
}

fn assert_boundary_blocked(e: &Engine, s: &mut Session, raw: &str) -> Turn {
    let snapshot = |s: &Session| {
        s.memory()
            .map(|(k, v)| (k.clone(), v.current.clone(), v.previous.clone()))
            .collect::<Vec<_>>()
    };
    let before = snapshot(s);
    let t = e.turn(s, raw);
    assert_eq!(t.status, Status::Ambiguous, "{raw}");
    assert_eq!(t.plan, Plan::Clarify);
    assert!(t.chosen.is_none() && t.focus_after.is_none());
    assert_eq!(t.revision_after, t.revision_before);
    assert_eq!(t.context_after, t.context_before + 1);
    assert_eq!(snapshot(s), before);
    assert!(s.pending().is_none());
    t
}

#[test]
fn boundary_experiencer_competing_endings() {
    let e = Engine::default();
    for (short, long) in [
        ("หยก", "หยกครับ"),
        ("ริน", "รินคับ"),
        ("เมฆ", "เมฆค้าบบ"),
        ("ฟ้า ใส", "ฟ้า ใสค่ะ"),
    ] {
        let mut s = boundary_session(&e, false, short, long);
        let t = assert_boundary_blocked(&e, &mut s, long);
        assert_eq!(t.candidates.len(), 2);
        for c in &t.candidates {
            let name = &t.evidence[c.edges[0]];
            assert_eq!(name.class, Class::Label);
            assert_eq!(
                &t.input[name.span.clone()],
                if c.ending.polite { short } else { long }
            );
            assert_eq!(c.act, Act::Assert);
            assert_eq!(c.reference, Reference::Answer);
            if c.ending.polite {
                let end = &t.evidence[c.edges[1]];
                assert_eq!(end.span, short.len()..long.len());
                if long.ends_with("ค้าบบ") {
                    assert_eq!(end.transformation, Transformation::Elongated(1));
                }
            }
        }
    }
}

#[test]
fn boundary_person_and_transfer() {
    let e = Engine::with_resources("จ้ะ particle polite - colloquial").unwrap();
    for long in ["หยกครับ", "หยกจ้ะ", "หยกค้าบบ"] {
        let mut s = boundary_session(&e, true, "หยก", long);
        let t = assert_boundary_blocked(&e, &mut s, long);
        for id in [1, 2] {
            assert!(t.candidates.iter().any(
                |c| matches!(c.frame,Frame::Interest{actor:Entity::Related(_,i),..} if i==id)
            ));
        }
    }
}

#[test]
fn boundary_quoted_selects_only_the_delimited_span() {
    let e = Engine::default();
    for person in [false, true] {
        for (raw, polite) in [("«หยก»ครับ", true), ("«หยกครับ»", false)]
        {
            let mut s = boundary_session(&e, person, "หยก", "หยกครับ");
            let t = e.turn(&mut s, raw);
            assert_eq!(t.revision_after, 3);
            let c = t.chosen.unwrap();
            assert_eq!(c.ending.polite, polite);
            let w = &t.evidence[c.edges[0]];
            assert_eq!(w.class, Class::Quoted);
            assert_eq!(&raw[w.span.clone()], if polite { "«หยก»" } else { raw });
            let (Frame::State {
                experiencer: actor, ..
            }
            | Frame::Interest { actor, .. }) = c.frame
            else {
                panic!()
            };
            assert_eq!(
                actor,
                match (person, polite) {
                    (false, true) => Entity::Speaker,
                    (true, true) => Entity::Related("friend".into(), 1),
                    (true, false) => Entity::Related("younger".into(), 2),
                    (false, false) => Entity::Related("friend".into(), 2),
                }
            );
        }
    }
}

#[test]
fn boundary_common_words_and_unique_names() {
    let e = Engine::default();
    for (name, raw) in [
        ("ตะวัน", "ตะวัน"),
        ("ภูเขา", "ภูเขา"),
        ("แมว", "แมว"),
        ("วิ่ง", "วิ่ง"),
        ("ง่วง", "ง่วง"),
        ("ดินครับ", "ดินครับ"),
        ("เมฆ", "เมฆครับ"),
        ("ริน ดาว", "ริน ดาวค่ะ"),
    ] {
        for person in [false, true] {
            let mut s = boundary_session(&e, person, name, "วายุ");
            let t = e.turn(&mut s, raw);
            assert_eq!(t.revision_after, 3, "{raw} {person}");
            assert_eq!(t.chosen.unwrap().reference, Reference::Answer);
        }
    }
}

#[test]
fn boundary_lexical_and_reported() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "เพื่อนผมชื่อ«มาลีครับ»");
    e.turn(&mut s, "ง่วงมาก");
    assert_boundary_blocked(&e, &mut s, "มาลีครับ");
}

#[test]
fn boundary_force_is_not_swallowed() {
    let e = Engine::default();
    for long in [
        "หยกไหม",
        "หยกคะ",
        "ไม่ใช่หยก",
        "ถ้าหยก",
        "หยกยกเลิก",
        "หยกไม่ใช่",
        "หยกใช่ไหม",
    ] {
        for person in [false, true] {
            let mut s = boundary_session(&e, person, "หยก", long);
            let t = e.turn(&mut s, long);
            assert!(t.chosen.is_none() && t.revision_after == 2, "{long}");
            assert!(
                t.evidence
                    .iter()
                    .any(|w| w.class == Class::Label && w.surface == long),
                "{long}"
            );
            let mut s = boundary_session(&e, person, "หยก", long);
            assert_eq!(e.turn(&mut s, &format!("«{long}»")).revision_after, 3);
        }
    }
}

#[test]
fn boundary_same_identity_different_force() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "มาลีชื่อ«มาลีไหม»");
    e.turn(&mut s, "เหนื่อยมาก");
    assert_boundary_blocked(&e, &mut s, "มาลีไหม");
}

#[test]
fn boundary_lifetime_and_search_exhaustion() {
    let e = Engine::default();
    for person in [false, true] {
        for reset in [false, true] {
            let mut s = boundary_session(&e, person, "หยก", "หยกครับ");
            if reset {
                s.reset();
            } else {
                e.turn(&mut s, "ขอบคุณ");
            }
            let t = e.turn(&mut s, "หยกครับ");
            assert!(t.chosen.is_none() && t.revision_after == t.revision_before);
        }
        let mut s = boundary_session(&e, person, "หยก", "หยกครับ");
        let t = Engine::default().with_budget(4).turn(&mut s, "หยกครับ");
        assert_eq!(t.status, Status::Incomplete);
        assert!(t.chosen.is_none() && t.revision_after == 2);
    }
}

#[test]
fn boundary_disputed_lexical_label_is_local() {
    let e = Engine::with_resources("ชาย owner somchai -").unwrap();
    for name in ["สมชาย", "«สมชาย»"] {
        let mut s = Session::default();
        e.turn(&mut s, "สมชายชื่อ«สมชาย»");
        assert_eq!(
            e.turn(&mut s, "สมชายไม่ได้ชื่อ«สมชาย»").plan,
            Plan::NameUncertain
        );
        e.turn(&mut s, "เหนื่อยมาก");
        let t = e.turn(&mut s, name);
        assert!(t.chosen.is_none() && t.revision_after == 2);
        e.turn(&mut s, "เหนื่อยมาก");
        assert_eq!(e.turn(&mut s, "ชาย").revision_after, 3);
        e.turn(&mut s, "เพื่อนผมชื่อ«สมชาย»");
        e.turn(&mut s, "ง่วงมาก");
        assert!(matches!(
            e.turn(&mut s, name).chosen.unwrap().frame,
            Frame::State {
                experiencer: Entity::Related(_, 7),
                ..
            }
        ));
        // R3 หลังย้ายสัญญา ชื่อปัจจุบันของเพื่อนคัดค้านเจ้าของจากคลัง
        let before = s0_facts(&s);
        let t = e.turn(&mut s, "สมชายมีแมวสองตัว");
        s0_blocked(&t, &s, 7);
        assert_eq!(s0_facts(&s), before);
        let mut other = Session::default();
        e.turn(&mut other, "เหนื่อยมาก");
        assert_eq!(e.turn(&mut other, name).revision_after, 1);
    }
}

#[test]
fn boundary_inner_lexeme_does_not_determine_force() {
    let e = Engine::default();
    for name in ["ปะการัง", "จิไรยะ", "แสนใช่", "ขอบใจดี"]
    {
        for person in [false, true] {
            let mut s = boundary_session(&e, person, name, "วายุ");
            let t = e.turn(&mut s, name);
            assert_eq!(t.status, Status::Understood, "{name}");
            assert_eq!(t.revision_after, 3);
        }
    }
}

#[test]
fn boundary_only_long_name_cannot_hide_force() {
    let e = Engine::default();
    for name in ["ไม่ใช่หยก", "ถ้าหยก", "หยกไหม", "ยกเลิก", "หยกคะ"]
    {
        let mut s = boundary_session(&e, false, name, "วายุ");
        let t = e.turn(&mut s, name);
        assert!(t.chosen.is_none() && t.revision_after == 2, "{name}");
    }
}

#[test]
fn boundary_unknown_and_external_force() {
    let e = Engine::default();
    for person in [false, true] {
        for reply in [
            "«หยก»ไหม",
            "«หยกครับ»?",
            "«หยก»ไม่ใช่",
            "ถ้า«หยกครับ»",
            "«หยกใส»",
        ] {
            let mut s = boundary_session(&e, person, "หยก", "หยกครับ");
            let t = e.turn(&mut s, reply);
            assert!(t.chosen.is_none() && t.revision_after == 2, "{reply}");
            if reply == "«หยกใส»" {
                assert_eq!(t.plan, Plan::Unknown);
            }
        }
    }
}

#[test]
fn boundary_scope_before_politeness() {
    let e = Engine::default();
    for name in ["หยกไหมครับ", "หยกไม่ใช่ครับ", "หยกยกเลิกคับ"]
    {
        let mut s = boundary_session(&e, false, name, "วายุ");
        let t = e.turn(&mut s, name);
        assert!(t.chosen.is_none() && t.revision_after == 2, "{name}");
    }
}

#[test]
fn boundary_question_does_not_prompt_for_counts() {
    let e = Engine::default();
    let mut s = boundary_session(&e, true, "หยก", "หยกครับ");
    let t = e.turn(&mut s, "«หยก»ไหม");
    assert!(!t.response.contains("จำนวน"));
    assert_eq!(t.revision_after, 2);
}

#[test]
fn boundary_ambiguity_preserves_previous_state() {
    let e = Engine::default();
    let mut s = Session::default();
    for raw in [
        "ผมชื่อ«หยก»",
        "เพื่อนผมชื่อ«หยกครับ»",
        "ผมเหนื่อยมาก",
        "ผมไม่เหนื่อยมาก",
        "เหนื่อยมาก",
    ] {
        e.turn(&mut s, raw);
    }
    assert!(s.memory().any(|(key, entry)| matches!(
        key,
        Key::Semantic(Entity::Speaker, Predicate::State(_), _)
    ) && entry.previous.is_some()));
    let t = assert_boundary_blocked(&e, &mut s, "หยกครับ");
    assert_eq!(t.revision_after, 4);
}

#[test]
fn boundary_equivalent_sources_retain_both_paths() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "มาลีชื่อ«มาลี»");
    e.turn(&mut s, "วันนี้ไม่เหนื่อยมาก");
    let t = e.turn(&mut s, "มาลี");
    let c = t.chosen.unwrap();
    assert_eq!(c.alternatives.len(), 1);
    assert_ne!(
        t.evidence[c.edges[0]].class,
        t.evidence[c.alternatives[0][0]].class
    );
    assert_eq!(
        c.scope,
        [
            Operator::Temporal(Time::Today),
            Operator::Negate,
            Operator::Intensity(Degree::High)
        ]
    );
    assert_eq!(t.revision_after, 2);
    assert!(s.memory().any(|(_,entry)| matches!(&entry.current,Value::Report(r) if r.status==UseStatus::Historical && r.scope==c.scope)));
}

fn intent_session(e: &Engine, person: bool, name: &str) -> Session {
    let mut s = Session::default();
    assert_eq!(
        e.turn(&mut s, &format!("เพื่อนผมชื่อ«{name}»")).plan,
        Plan::Named
    );
    if person {
        assert_eq!(e.turn(&mut s, "น้องผมชื่อ«แก้ว»").plan, Plan::Named);
    }
    let ask = if person {
        "เขาชอบชา"
    } else {
        "เหนื่อยมาก"
    };
    let p = e.turn(&mut s, ask).pending.unwrap();
    assert_eq!(
        p.kind,
        if person {
            Clarification::Person
        } else {
            Clarification::Experiencer
        }
    );
    assert_eq!(p.revision, if person { 2 } else { 1 });
    s
}

fn check_intent(e: &Engine, person: bool, name: &str, raw: &str, class: Class) {
    let mut s = intent_session(e, person, name);
    let t = assert_boundary_blocked(e, &mut s, raw);
    assert!(!t.response.contains("บันทึกแล้ว"));
    assert!(t.evidence.iter().any(|w| w.class == class));
    assert!(
        t.evidence
            .iter()
            .any(|w| w.class == Class::Label && w.surface == name)
    );
    for w in &t.evidence {
        assert_eq!(&raw[w.span.clone()], w.surface);
    }
    assert!(t.candidates.iter().any(|c| c.act == Act::Assert
        && c.reference == Reference::Answer
        && c.decision == Decision::RejectedAmbiguous));
    let quoted = format!("«{name}»ครับ");
    let expired = e.turn(&mut s, &quoted);
    assert!(expired.chosen.is_none() && expired.revision_after == t.revision_before);
    let mut fresh = intent_session(e, person, name);
    let selected = e.turn(&mut fresh, &quoted);
    assert_eq!(selected.revision_after, t.revision_before + 1);
    let c = selected.chosen.unwrap();
    assert_eq!(c.reference, Reference::Answer);
    assert_eq!(c.act, Act::Assert);
    assert!(matches!(
        c.frame,
        Frame::Interest {
            actor: Entity::Related(_, 1),
            ..
        } | Frame::State {
            experiencer: Entity::Related(_, 1),
            ..
        }
    ));
}

#[test]
fn intent_reply_experiencer() {
    check_intent(&Engine::default(), false, "ใช่ครับ", "ใช่ครับ", Class::Reply);
}

#[test]
fn intent_reply_person() {
    check_intent(&Engine::default(), true, "ใช่ครับ", "ใช่ครับ", Class::Reply);
}

#[test]
fn intent_speaker_outside_person_scope() {
    check_intent(&Engine::default(), true, "ผม", "ผมครับ", Class::Owner);
}

#[test]
fn intent_refer_preserves_speaker() {
    for person in [true, false] {
        check_intent(&Engine::default(), person, "ผม", "หมายถึงผม", Class::Owner);
    }
}

#[test]
fn intent_other_roles_and_questions() {
    for person in [true, false] {
        for (name, class) in [
            ("เขา", Class::Pronoun),
            ("คุณ", Class::Address),
            ("พี่", Class::Relation),
            ("เพื่อนของฉัน", Class::Relation),
            ("อย่างไร", Class::How),
            ("ใคร", Class::Who),
            ("ไม่ใช่", Class::Reply),
            ("ยกเลิก", Class::Reply),
            ("หากจันทร์", Class::Condition),
        ] {
            check_intent(
                &Engine::default(),
                person,
                name,
                &format!("{name}ครับ"),
                class,
            );
        }
    }
}

#[test]
fn intent_transfer_and_open_names() {
    let e = Engine::with_resources("แน่นอน reply yes -\nจ๋า particle polite - colloquial").unwrap();
    for person in [true, false] {
        for (name, raw) in [
            ("แน่นอนจ๋า", "แน่นอนจ๋า"),
            ("แน่นอน", "แน่นอน จ๋า"),
            ("ใช่ค้าบบ", "ใช่ค้าบบ"),
            ("ใช่", "หมายถึงใช่ครับ"),
        ] {
            check_intent(&e, person, name, raw, Class::Reply);
        }
    }
}

#[test]
fn intent_positive_controls() {
    let e = Engine::default();
    for raw in ["ใช่ครับ", "ใช่ค้าบบ"] {
        let mut s = Session::default();
        assert_eq!(
            e.turn(&mut s, "ผมชื่อผา").pending.unwrap().kind,
            Clarification::Name
        );
        assert_eq!(e.turn(&mut s, raw).plan, Plan::Named);
    }
    for person in [false, true] {
        for name in [
            "แสนใช่",
            "ผมทอง",
            "เนินเขา",
            "ลมครับหนาว",
            "ใช่ดาว",
            "รุ้งใช่ครับ",
            "ปะการัง",
            "ภูเขา",
        ] {
            let mut s = intent_session(&e, person, name);
            let t = e.turn(&mut s, &format!("หมายถึง{name}"));
            assert_eq!(t.revision_after, t.revision_before + 1, "{name}");
        }
        for name in ["ใช่ครับ", "ผม"] {
            let mut s = intent_session(&e, person, name);
            let t = e.turn(&mut s, &format!("«{name}»"));
            assert_eq!(t.revision_after, t.revision_before + 1);
        }
    }
    let mut s = intent_session(&e, false, "ดาว");
    assert!(matches!(
        e.turn(&mut s, "ผมครับ").chosen.unwrap().frame,
        Frame::State {
            experiencer: Entity::Speaker,
            ..
        }
    ));
    let mut s = intent_session(&e, false, "ดาว");
    e.turn(&mut s, "ผมชื่อ«ผม»");
    e.turn(&mut s, "เหนื่อยมาก");
    let t = e.turn(&mut s, "ผมครับ");
    assert_eq!(t.chosen.unwrap().alternatives.len(), 1);
}

#[test]
fn intent_limits_and_lifetime() {
    let e = Engine::default();
    for person in [false, true] {
        let mut s = intent_session(&e, person, "ใช่ครับ");
        let mut other = intent_session(&e, person, "ดาว");
        let unknown = e.turn(&mut other, "«ใช่ครับ»");
        assert_eq!(unknown.plan, Plan::Unknown);
        assert_eq!(unknown.revision_after, unknown.revision_before);
        let t = Engine::default().with_budget(2).turn(&mut s, "ใช่ครับ");
        assert_eq!(t.status, Status::Incomplete);
        assert!(
            t.chosen.is_none() && t.revision_before == t.revision_after && s.pending().is_none()
        );
        let mut s = intent_session(&e, person, "ผม");
        s.reset();
        assert_eq!(e.turn(&mut s, "«ผม»ครับ").revision_after, 0);
    }
}

#[test]
fn intent_evidence_tracks_scope_and_ending() {
    let e = Engine::default();
    for (name, intent) in [
        ("ใช่ค้าบบ", ReferentIntent::Affirm),
        ("ผม", ReferentIntent::SpecifyRole),
        ("ไม่ใช่", ReferentIntent::Deny),
        ("ยกเลิก", ReferentIntent::Withdraw),
        ("ใคร", ReferentIntent::Question),
        ("มะ", ReferentIntent::Uncertain),
        ("หากจันทร์", ReferentIntent::Conditional),
        ("แสงไหม", ReferentIntent::Question),
    ] {
        let mut s = intent_session(&e, true, name);
        let raw = if name.ends_with("ค้าบบ") {
            name.to_owned()
        } else {
            format!("{name}ครับ")
        };
        let t = assert_boundary_blocked(&e, &mut s, &raw);
        assert!(t.issues.contains(&ReferenceIssue::CompetingIntent));
        assert!(
            t.referent_intents.iter().any(|reading| {
                let path = &reading.edges;
                reading.intent == intent
                    && reading.ending.polite
                    && t.evidence[path[0]].span.start == 0
                    && t.evidence[*path.last().unwrap()].span.end == raw.len()
            }),
            "{raw}"
        );
    }
}

#[test]
fn intent_external_question_keeps_clarification() {
    let e = Engine::default();
    for person in [false, true] {
        let mut s = intent_session(&e, person, "แสงดาว");
        let t = e.turn(&mut s, "«แสงดาว»ไหม");
        assert_eq!(t.plan, Plan::Clarify);
        assert!(t.chosen.is_none() && t.revision_before == t.revision_after);
        assert!(s.pending().is_none() && !t.response.contains("จำนวน"));
    }
}

#[test]
fn intent_incomplete_after_finding_a_candidate() {
    let e = Engine::default();
    for person in [false, true] {
        let mut s = intent_session(&e, person, "ไม่ใช่");
        let t = Engine::default().with_budget(4).turn(&mut s, "ไม่ใช่");
        assert_eq!(t.status, Status::Incomplete);
        assert!(!t.candidates.is_empty());
        assert!(t.chosen.is_none() && t.revision_before == t.revision_after);
        assert!(s.pending().is_none() && t.focus_after.is_none());
    }
}

// นับหนึ่งกรณีต่อคำตอบที่ตรวจใน session แยก รวมคู่ควบคุมที่ต้องเลือกได้
fn complete_session(e: &Engine, person: bool, prior: &[&str], name: &str) -> Session {
    let mut s = Session::default();
    for raw in prior {
        let t = e.turn(&mut s, raw);
        assert_eq!(t.revision_after, t.revision_before + 1, "{raw}");
    }
    assert_eq!(
        e.turn(&mut s, &format!("เพื่อนผมชื่อ«{name}»")).plan,
        Plan::Named
    );
    if person {
        assert_eq!(e.turn(&mut s, "น้องผมชื่อ«แก้ว»").plan, Plan::Named);
    }
    let ask = if person {
        "เขาชอบชา"
    } else {
        "เหนื่อยมาก"
    };
    let p = e.turn(&mut s, ask).pending.unwrap();
    assert_eq!(
        p.kind,
        if person {
            Clarification::Person
        } else {
            Clarification::Experiencer
        }
    );
    if person {
        assert_eq!(p.choices.len(), 2);
        assert!(
            p.choices
                .iter()
                .all(|(who, _)| matches!(who, Entity::Related(..)))
        );
    }
    s
}

fn expect_friend(e: &Engine, s: &mut Session, raw: &str, id: u64) {
    let t = e.turn(s, raw);
    assert_eq!(t.status, Status::Understood, "{raw}");
    assert_eq!(t.plan, Plan::Describe);
    assert_eq!(t.revision_after, t.revision_before + 1);
    let c = t.chosen.unwrap();
    assert_eq!((c.act, c.reference), (Act::Assert, Reference::Answer));
    let (Frame::State {
        experiencer: who, ..
    }
    | Frame::Interest { actor: who, .. }) = c.frame
    else {
        panic!()
    };
    assert_eq!(who, Entity::Related("friend".into(), id));
}

#[test]
fn completeness_caution_at_boundaries() {
    let e = Engine::default();
    for person in [false, true] {
        for (name, raw) in [
            ("มาลีจริงดิ", "มาลีจริงดิ"),
            ("มาลีสินะ", "มาลีสินะ"),
            ("ฟ้าจิงดิ", "ฟ้าจิงดิ"),
            ("ครามมะ", "หมายถึงครามมะครับ"),
            ("รุ้งบ่เด้อค้าบบ", "รุ้งบ่เด้อค้าบบ"),
            ("ลินจริงดิ", "หมายถึงลินจริงดิ คับ"),
        ] {
            let mut s = complete_session(&e, person, &[], name);
            let t = assert_boundary_blocked(&e, &mut s, raw);
            assert!(!t.response.contains("บันทึกแล้ว"));
            assert!(
                t.referent_intents
                    .iter()
                    .any(|r| r.intent == ReferentIntent::Uncertain
                        && r.marker.is_some_and(|i| {
                            let w = &t.evidence[i];
                            w.class == Class::Caution
                                && w.concept == "possible"
                                && raw[w.span.clone()] == w.surface
                        })),
                "{raw}"
            );
        }
    }
}

#[test]
fn completeness_quote_and_internal_position() {
    let e = Engine::default();
    for person in [false, true] {
        for (name, raw) in [
            ("มาลีจริงดิ", "«มาลีจริงดิ»"),
            ("ฟ้าจิงดิ", "หมายถึง«ฟ้าจิงดิ»ค้าบบ"),
            ("ลินสินะธาร", "ลินสินะธาร"),
            ("มะเฟือง", "มะเฟืองครับ"),
            ("รุ้งจริงดิดาว", "หมายถึงรุ้งจริงดิดาว"),
            ("เกล็ดฟ้า", "เกล็ดฟ้าค้าบบ"),
            ("เกล็ดฟ้า", "เกล็ดฟ้าครับ"),
            ("เขา", "«เขา»ครับ"),
            ("คุณ", "«คุณ»ครับ"),
        ] {
            let mut s = complete_session(&e, person, &[], name);
            expect_friend(&e, &mut s, raw, 1);
        }
        for name in ["มาลีหรอ", "เขา", "คุณ"] {
            let mut s = complete_session(&e, person, &[], name);
            assert_boundary_blocked(&e, &mut s, &format!("{name}ครับ"));
        }
    }
}

#[test]
fn completeness_external_scope() {
    let e = Engine::default();
    for person in [false, true] {
        for raw in [
            "«ลิน»จริงดิ",
            "หมายถึง«ลิน»สินะครับ",
            "ลินจิงดิค้าบบ",
            "«ลิน»ไหม",
            "«ลิน»ไม่ใช่",
        ] {
            let mut s = complete_session(&e, person, &[], "ลิน");
            let t = e.turn(&mut s, raw);
            assert!(
                t.chosen.is_none()
                    && t.revision_before == t.revision_after
                    && t.focus_after.is_none(),
                "{raw}"
            );
            assert!(s.pending().is_none());
            if t.evidence.iter().any(|w| w.class == Class::Caution) {
                assert!(
                    t.referent_intents
                        .iter()
                        .any(|r| r.intent == ReferentIntent::Uncertain),
                    "{raw}"
                );
            }
        }
    }
}

#[test]
fn completeness_other_scoped_operators() {
    let e = Engine::default();
    for person in [false, true] {
        for name in ["รุ้งอย่างไร", "ดาวอย่างไหน", "ไม่รู้ว่าลิน"]
        {
            let mut s = complete_session(&e, person, &[], name);
            assert_boundary_blocked(&e, &mut s, name);
        }
    }
}

#[test]
fn completeness_reported_identity_vs_lexicon_only() {
    let e = Engine::default();
    for raw in ["หมายถึงมาลี", "มาลีครับ", "«มาลี»", "หมายถึง«มาลี»ค้าบบ"]
    {
        let mut s = complete_session(&e, true, &[], "มาลี");
        expect_friend(&e, &mut s, raw, 1);
        for person in [true, false] {
            let mut s = complete_session(&e, person, &["มาลีชื่อ«มาลี»", "มาลีชอบกาแฟ"], "มาลี");
            let t = assert_boundary_blocked(&e, &mut s, raw);
            assert!(t.issues.contains(&ReferenceIssue::CompetingActors));
            assert!(t.response.contains("หลายคน"));
        }
    }
}

#[test]
fn completeness_outside_scope_aliases_and_roles() {
    let e = Engine::default();
    for (prior, name, raw) in [
        ("มาลีชอบกาแฟ", "มาลี", "หมายถึงมาลี"),
        ("มาลีมีแมวสองตัว", "มาลี", "«มาลี»"),
        ("มาลีชื่อ«ดาริน»", "ดาริน", "ดารินครับ"),
        ("ผมชื่อ«ดาริน»", "ดาริน", "หมายถึง«ดาริน»"),
        ("ผมชื่อ«ดาริน»", "ดารินครับ", "ดารินครับ"),
        ("มาลีชอบกาแฟ", "มาลีครับ", "หมายถึงมาลีครับ"),
    ] {
        let mut s = complete_session(&e, true, &[prior], name);
        assert_boundary_blocked(&e, &mut s, raw);
    }
}

#[test]
fn completeness_outside_only_dispute_and_unknown() {
    let e = Engine::default();
    for raw in ["มาลีครับ", "หมายถึงมาลี", "«มาลี»", "«ไม่มีชื่อนี้»"]
    {
        let mut s = complete_session(&e, true, &["มาลีชอบกาแฟ"], "ฟ้าคราม");
        let t = e.turn(&mut s, raw);
        assert!(
            t.chosen.is_none() && t.revision_before == t.revision_after && s.pending().is_none()
        );
        if raw == "«ไม่มีชื่อนี้»" {
            assert_eq!(t.plan, Plan::Unknown);
        }
    }
    for person in [true, false] {
        for raw in ["มาลีครับ", "«มาลี»"] {
            let mut s = complete_session(
                &e,
                person,
                &["มาลีชื่อ«มาลี»", "มาลีชอบกาแฟ", "มาลีไม่ได้ชื่อ«มาลี»"],
                "มาลี",
            );
            expect_friend(&e, &mut s, raw, 4);
        }
    }
}

#[test]
fn completeness_resource_transfer() {
    let e = Engine::with_resources(
        "กระมัง caution possible -\nจ้า particle polite - colloquial\nนที owner river_person -",
    )
    .unwrap();
    for person in [false, true] {
        for raw in ["นทีกระมัง", "นทีกระมังจ้า", "หมายถึงนทีกระมังครับ"]
        {
            let mut s = complete_session(&e, person, &[], "นทีกระมัง");
            assert_boundary_blocked(&e, &mut s, raw);
        }
        let mut s = complete_session(&e, person, &[], "นทีกระมัง");
        expect_friend(&e, &mut s, "«นทีกระมัง»จ้า", 1);
        let mut s = complete_session(&e, person, &["นทีชอบกาแฟ"], "นที");
        assert_boundary_blocked(&e, &mut s, "นทีจ้า");
    }
}

#[test]
fn completeness_competing_boundaries_after_refer() {
    let e = Engine::default();
    for person in [false, true] {
        let mut s = complete_session(&e, person, &["มาลีชอบกาแฟ"], "มาลีครับ");
        let t = assert_boundary_blocked(&e, &mut s, "หมายถึงมาลีครับ");
        assert!(
            t.identity_readings
                .iter()
                .any(|r| r.person == Entity::Person("malee".into()))
        );
        let mut s = complete_session(&e, person, &["มาลีชอบกาแฟ"], "มาลีครับ");
        expect_friend(&e, &mut s, "หมายถึง«มาลีครับ»", 2);
    }
}

#[test]
fn completeness_authority_preserves_evidence() {
    let e = Engine::default();
    for person in [false, true] {
        for raw in ["«ราตรี»", "ราตรีคับ"] {
            let mut s = complete_session(
                &e,
                person,
                &["ผมชื่อ«ราตรี»", "ผมเหนื่อยมาก", "ผมไม่เหนื่อยมาก"],
                "ราตรี",
            );
            assert!(s.memory().any(|(_, entry)| entry.previous.is_some()));
            let t = assert_boundary_blocked(&e, &mut s, raw);
            assert_eq!(t.identity_readings.len(), 2);
            for r in &t.identity_readings {
                assert!(matches!(
                    t.evidence[r.edge].class,
                    Class::Quoted | Class::Label
                ));
                match r.person {
                    Entity::Speaker => assert_eq!(r.authorized, !person),
                    Entity::Related(_, 4) => assert!(r.authorized),
                    _ => panic!(),
                }
            }
        }
    }
}

#[test]
fn completeness_incomplete_search() {
    let e = Engine::default();
    for person in [false, true] {
        let setup = || complete_session(&e, person, &["มาลีชอบกาแฟ"], "มาลี");
        let mut s = setup();
        let raw = "มาลีครับ";
        let measured = assert_boundary_blocked(&e, &mut s, raw);
        for limited in [
            Engine::default().with_memory_limits(measured.memory_steps - 1, 256),
            Engine::default().with_budget(measured.steps - 1),
            Engine::default().with_lexical_limits(measured.scan_steps - 1, 512),
            Engine::default().with_lexical_limits(4096, measured.evidence.len() - 1),
        ] {
            let mut s = setup();
            let t = limited.turn(&mut s, raw);
            assert_eq!(t.status, Status::Incomplete);
            assert_eq!(t.plan, Plan::Retry);
            assert!(
                t.chosen.is_none()
                    && t.revision_after == t.revision_before
                    && s.pending().is_none()
            );
        }
    }
}

#[test]
fn completeness_ending_evidence_on_full_label() {
    let e = Engine::default();
    for person in [false, true] {
        for (name, polite, rough) in [
            ("แพรจริงดิครับ", true, false),
            ("แพรจริงดิค้าบบ", true, false),
            ("แพรจริงดินะครับ", true, false),
            ("แพรจริงดิเว้ย", false, true),
        ] {
            let mut s = complete_session(&e, person, &[], name);
            let t = assert_boundary_blocked(&e, &mut s, name);
            assert!(
                t.referent_intents
                    .iter()
                    .any(|r| r.intent == ReferentIntent::Uncertain
                        && r.ending.polite == polite
                        && r.ending.rough == rough
                        && r.ending_edges.last().is_some_and(|&i| {
                            let w = &t.evidence[i];
                            w.class == Class::Particle
                                && w.span.end == name.len()
                                && (!name.ends_with("ค้าบบ")
                                    || matches!(w.transformation, Transformation::Elongated(1)))
                        })),
                "{name}"
            );
        }
    }
}

#[test]
fn completeness_late_competitor_stops_prefix_write() {
    let e = Engine::default();
    for person in [false, true] {
        let setup = || complete_session(&e, person, &["ผมชื่อ«ฟ้าครับ»"], "ฟ้า");
        let raw = "ฟ้าครับ";
        let mut s = setup();
        let full = assert_boundary_blocked(&e, &mut s, raw);
        for limited in [
            Engine::default().with_memory_limits(full.memory_steps - 1, 256),
            Engine::default().with_budget(full.steps - 1),
        ] {
            let mut s = setup();
            let t = limited.turn(&mut s, raw);
            assert!(t.candidates.iter().any(|c| matches!(
                c.frame,
                Frame::Interest {
                    actor: Entity::Related(_, 2),
                    ..
                } | Frame::State {
                    experiencer: Entity::Related(_, 2),
                    ..
                }
            )));
            assert_eq!((t.status, t.plan), (Status::Incomplete, Plan::Retry));
            assert!(t.chosen.is_none() && t.revision_after == t.revision_before);
            assert!(t.focus_after.is_none() && s.pending().is_none());
        }
    }
}

fn s0_facts(s: &Session) -> Vec<(Key, Value, Option<Value>)> {
    s.memory()
        .map(|(k, v)| (k.clone(), v.current.clone(), v.previous.clone()))
        .collect()
}

fn s0_blocked(t: &Turn, s: &Session, introduced: u64) {
    assert_eq!(t.identity_readings.len(), 1, "{}", t.input);
    let r = &t.identity_readings[0];
    assert_eq!(r.person, Entity::Related("friend".into(), introduced));
    assert!(!r.authorized);
    assert_eq!(
        &t.input[t.evidence[r.edge].span.clone()],
        t.evidence[r.edge].surface
    );
    assert!(t.chosen.is_none(), "{} {:?}", t.input, t.chosen);
    assert_eq!(t.plan, Plan::Clarify);
    assert!(t.response.contains("ใคร") && !t.response.contains('5'));
    assert!(t.focus_after.is_none() && t.pending.is_none() && s.pending().is_none());
    assert!(
        t.query.is_none()
            && t.reports.is_empty()
            && t.reasoning.is_none()
            && t.proof_source.is_none()
    );
    assert_eq!(t.revision_before, t.revision_after);
}

fn s0_session(e: &Engine) -> Session {
    let mut s = Session::default();
    for raw in [
        "มาลีชื่อ«มาลี»",
        "มาลีมีหมาห้าตัว",
        "มาลีเปลี่ยนชื่อเป็น«ฟ้า»",
        "เพื่อนผมชื่อ«มาลี»",
    ] {
        assert_eq!(e.turn(&mut s, raw).status, Status::Understood);
    }
    s
}

#[test]
fn s0_rename_reuse_and_next_turn() {
    let e = Engine::default();
    for next in ["แก้เป็นสามตัว", "สามตัว", "มาลีมีหมากี่ตัว", "สวัสดี"]
    {
        let mut s = s0_session(&e);
        let before = s0_facts(&s);
        let t = e.turn(&mut s, "มาลีมีหมากี่ตัว");
        s0_blocked(&t, &s, 4);
        assert_eq!(s0_facts(&s), before);
        let t = e.turn(&mut s, next);
        assert!(t.focus_before.is_none() && t.focus_after.is_none());
        assert_eq!(s0_facts(&s), before);
        let old = e.turn(&mut s, "ฟ้ามีหมากี่ตัว");
        assert_eq!(old.plan, Plan::Recall(5));
        assert_eq!(
            old.chosen.unwrap().frame.possession().unwrap().roles.owner,
            Entity::Person("malee".into())
        );
        let new = e.turn(&mut s, "«มาลี»มีหมากี่ตัว");
        assert_eq!(new.plan, Plan::Unknown);
        assert_eq!(
            new.chosen.unwrap().frame.possession().unwrap().roles.owner,
            Entity::Related("friend".into(), 4)
        );
        assert_eq!(s0_facts(&s), before);
    }
}

#[test]
fn s0_r3_absent_matching_and_multiple() {
    let e = Engine::default();
    for action in ["มาลีไม่ได้ชื่อ«มาลี»", "มาลีเปลี่ยนชื่อเป็น«ฟ้า»"]
    {
        let mut s = Session::default();
        e.turn(&mut s, "มาลีชื่อ«มาลี»");
        let t = e.turn(&mut s, "มาลีมีหมาห้าตัว");
        assert_eq!(t.plan, Plan::Recorded(5));
        assert_eq!(t.identity_readings.len(), 1);
        assert!(t.identity_readings[0].authorized);
        e.turn(&mut s, action);
        let t = e.turn(&mut s, "มาลีมีหมากี่ตัว");
        assert!(t.identity_readings.is_empty());
        assert_eq!(t.plan, Plan::Recall(5));
        let t = e.turn(&mut s, "มาลีมีแมวสองตัว");
        assert!(t.identity_readings.is_empty());
        assert_eq!(t.plan, Plan::Recorded(2));
        for _ in 0..2 {
            assert_eq!(e.turn(&mut s, "เพื่อนผมชื่อ«มาลี»").plan, Plan::Named);
        }
        let before = s0_facts(&s);
        for raw in ["มาลีมีหมากี่ตัว", "«มาลี»มีหมากี่ตัว"]
        {
            let t = e.turn(&mut s, raw);
            assert!(t.identity_readings.len() >= 2 && t.chosen.is_none());
            assert_eq!(t.plan, Plan::Clarify);
            assert!(t.focus_after.is_none() && t.pending.is_none());
            assert_eq!(s0_facts(&s), before);
        }
    }
}

#[test]
fn s0_inventory_frames_and_proof() {
    let e = Engine::default();
    for raw in [
        "มาลีมีหมากี่ตัว",
        "มาลีมีสัตว์รวมกี่ตัว",
        "มาลีมีสัตว์อะไรบ้าง",
        "มาลีมีหมาสามตัว",
        "มาลีไม่มีหมาห้าตัว",
    ] {
        let mut s = s0_session(&e);
        let before = s0_facts(&s);
        let t = e.turn(&mut s, raw);
        s0_blocked(&t, &s, 4);
        assert_eq!(s0_facts(&s), before);
        assert!(e.turn(&mut s, "รู้ได้ไง").proof_source.is_none());
        assert_eq!(s0_facts(&s), before);
    }
}

#[test]
fn s0_delivery_and_existing_focus_lifecycle() {
    let e = Engine::default();
    for raw in ["มาลีมีหมากี่ตัว", "มาลีมีสัตว์รวมกี่ตัว", "มาลีมีสัตว์อะไรบ้าง"]
    {
        for next in ["แก้เป็นสามตัว", "สามตัว", "รู้ได้ไง"]
        {
            let mut s = s0_session(&e);
            assert_eq!(e.turn(&mut s, "ฟ้ามีหมากี่ตัว").plan, Plan::Recall(5));
            let before = s0_facts(&s);
            let msg = e
                .turn_with_output(&mut s, raw, |msg| Err(msg.to_owned()))
                .unwrap_err();
            assert!(msg.contains("ใคร") && !msg.contains('5'));
            assert!(s.pending().is_none());
            assert_eq!(s0_facts(&s), before);
            let t = e.turn(&mut s, next);
            assert!(t.focus_before.is_none() && t.proof_source.is_none());
            assert_eq!(s0_facts(&s), before);
        }
    }
    // D4 การส่งล้มเหลวไม่เปลี่ยนวงจร Focus ของคำถามที่เลือกเจ้าของถูกต้อง
    let mut s = s0_session(&e);
    assert!(
        e.turn_with_output(&mut s, "ฟ้ามีหมากี่ตัว", |_| {
            Err(())
        })
        .is_err()
    );
    assert_eq!(e.turn(&mut s, "แก้เป็นสามตัว").plan, Plan::Recorded(3));
    assert_eq!(e.turn(&mut s, "ฟ้ามีหมากี่ตัว").plan, Plan::Recall(3));
}

#[test]
fn s0_limits_and_session_isolation() {
    let e = Engine::default();
    let mut s = s0_session(&e);
    let before = s0_facts(&s);
    let raw = "มาลีมีหมากี่ตัว";
    for limited in [
        e.clone().with_budget(1),
        e.clone().with_memory_limits(0, 256),
    ] {
        let t = limited.turn(&mut s, raw);
        assert_eq!((t.status, t.plan), (Status::Incomplete, Plan::Retry));
        assert!(t.chosen.is_none() && t.focus_after.is_none() && s.pending().is_none());
        assert_eq!(s0_facts(&s), before);
    }
    assert_eq!(e.turn(&mut Session::default(), raw).plan, Plan::Unknown);
    s0_blocked(&e.turn(&mut s, raw), &s, 4);
    s.reset();
    assert_eq!(e.turn(&mut s, raw).plan, Plan::Unknown);
    assert!(s0_facts(&s).is_empty());
}

#[test]
fn s0_resource_transfer_and_fact_independence() {
    let mut rows = ["อรุณ owner dawn -", "รุ่ง owner dawn -", "ตูบ noun dog animal"];
    for _ in 0..2 {
        let e = Engine::with_resources(&rows.join("\n")).unwrap();
        rows.reverse();
        for label in ["อรุณ", "รุ่ง"] {
            for old in [false, true] {
                for new in [false, true] {
                    let mut s = Session::default();
                    assert_eq!(
                        e.turn(&mut s, &format!("{label}ชื่อ«{label}»")).plan,
                        Plan::Named
                    );
                    if old {
                        assert_eq!(
                            e.turn(&mut s, &format!("{label}มีตูบห้าตัว")).plan,
                            Plan::Recorded(5)
                        );
                        assert_eq!(
                            e.turn(&mut s, &format!("{label}มีแมวสองตัว")).plan,
                            Plan::Recorded(2)
                        );
                    }
                    assert_eq!(
                        e.turn(&mut s, &format!("{label}เปลี่ยนชื่อเป็น«พิม»")).plan,
                        Plan::Named
                    );
                    let intro = e.turn(&mut s, &format!("เพื่อนผมชื่อ«{label}»"));
                    assert_eq!(intro.plan, Plan::Named);
                    if new {
                        assert_eq!(
                            e.turn(&mut s, &format!("«{label}»มีตูบสองตัว")).plan,
                            Plan::Recorded(2)
                        );
                    }
                    let before = s0_facts(&s);
                    for suffix in ["มีตูบกี่ตัว", "มีสัตว์รวมกี่ตัว", "มีสัตว์อะไรบ้าง"]
                    {
                        let t = e.turn(&mut s, &format!("{label}{suffix}"));
                        s0_blocked(&t, &s, if old { 5 } else { 3 });
                        assert_eq!(s0_facts(&s), before);
                    }
                    assert_eq!(
                        e.turn(&mut s, "พิมมีตูบกี่ตัว").plan,
                        if old { Plan::Recall(5) } else { Plan::Unknown }
                    );
                    assert_eq!(
                        e.turn(&mut s, &format!("«{label}»มีตูบกี่ตัว")).plan,
                        if new { Plan::Recall(2) } else { Plan::Unknown }
                    );
                    assert_eq!(s0_facts(&s), before);
                }
            }
        }
    }
}

#[test]
fn s0_preserves_count_history_with_live_focus() {
    let e = Engine::default();
    let mut s = s0_session(&e);
    assert_eq!(e.turn(&mut s, "ฟ้ามีหมากี่ตัว").plan, Plan::Recall(5));
    assert_eq!(e.turn(&mut s, "แก้เป็นสี่ตัว").plan, Plan::Recorded(4));
    let before = s0_facts(&s);
    assert!(before.iter().any(|(k,current,previous)| matches!(k,Key::Count(r) if r.owner==Entity::Person("malee".into()) && r.item=="dog")
        && matches!(current,Value::Count(Fact{count:4,..})) && matches!(previous,Some(Value::Count(Fact{count:5,..})))));
    let t = e.turn(&mut s, "มาลีมีหมากี่ตัว");
    assert!(t.focus_before.is_some());
    s0_blocked(&t, &s, 4);
    assert_eq!(s0_facts(&s), before);
    e.turn(&mut s, "แก้เป็นสามตัว");
    assert_eq!(s0_facts(&s), before);
}

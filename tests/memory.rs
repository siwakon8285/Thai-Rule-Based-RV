use thai_rule_based_rv::*;

#[test]
fn equivalent_count_is_stable_but_dispute_and_reaffirmation_change_knowledge() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "ผมมีหมาสองตัว");
    let t = e.turn(&mut s, "ฉันมีสุนัข2ตัว");
    assert_eq!((t.context_after, t.revision_after), (2, 1));
    assert_eq!(e.turn(&mut s, "ผมไม่มีหมา2ตัว").plan, Plan::Dispute);
    assert_eq!(e.turn(&mut s, "ผมมีหมากี่ตัว").plan, Plan::Unknown);
    assert_eq!(e.turn(&mut s, "ฉันมีหมา2ตัว").revision_after, 3);
    assert_eq!(s.fact("speaker", "dog").unwrap().usable_count(), Some(2));
}

#[test]
fn open_names_are_session_local_and_keep_raw_evidence() {
    let e = Engine::default();
    let mut s = Session::default();
    for name in ["ภูริณ", "Zelora", "ฟ้าใส"] {
        s.reset();
        let plain = format!("  ผมชื่อว่า {name} ครับ  ");
        let unverified = e.turn(&mut s, &plain);
        assert_eq!(unverified.status, Status::Partial);
        assert_eq!(unverified.revision_after, 0);
        assert!(unverified.chosen.is_none() && unverified.topic_after.is_none());
        let raw = format!("  ผมชื่อว่า «{name}» ครับ  ");
        let t = e.turn(&mut s, &raw);
        assert_eq!(t.status, Status::Understood, "{raw}");
        assert_eq!(s.revision(), 1);
        assert!(
            t.chosen
                .unwrap()
                .edges
                .iter()
                .any(|&i| raw[t.evidence[i].span.clone()] == format!("«{name}»")
                    && t.evidence[i].concept == name)
        );
        assert!(e.turn(&mut s, "ฉันชื่ออะไร").response.contains(name));
        assert!(
            e.turn(&mut s, "คุณชื่ออะไร")
                .response
                .contains("Thai-Rule-Based-RV")
        );
        assert_eq!(
            e.turn(&mut Session::default(), "ผมชื่ออะไร").plan,
            Plan::Unknown
        );
        e.turn(&mut s, "ผมเปลี่ยนชื่อเป็น«วายุ»");
        assert_eq!(s.revision(), 2);
        assert!(e.turn(&mut s, "ผมชื่ออะไร").response.contains("วายุ"));
        assert!(e.turn(&mut s, "ผมชื่อเดิมอะไร").response.contains(name));
        s.reset();
        assert_eq!(e.turn(&mut s, "ผมชื่ออะไร").plan, Plan::Unknown);
    }
}
#[test]
fn uncertain_labels_cannot_write() {
    let e = Engine::default();
    let mut s = Session::default();
    for text in [
        "ถ้าผมชื่อแซม",
        "ผมชื่อแซมไหม",
        "ผมชื่อแซมนะคะ",
        "ผมชื่อแซม?",
        "ผมไม่ได้ชื่อแซม",
        "ผมชื่อใคร",
        "ผมชื่อแซมและชอบแมว",
        "ผมชื่อแซม ผมมีแมว",
        "ผมชื่อแซมหรือเปล่า",
        "คุณชื่อแซม",
        "ผมชื่ออะไรนะ",
        "ผมชื่อแซมใช่ไหม",
    ] {
        let t = e.turn(&mut s, text);
        assert_eq!(t.revision_after, 0, "{text}");
        assert!(t.focus_after.is_none());
    }
}

#[test]
fn preferences_coexist_and_negation_targets_one_content() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "ผมมีแมวสองตัว");
    e.turn(&mut s, "ผมชอบอ่านหนังสือ");
    e.turn(&mut s, "ฉันชอบสุนัข");
    assert_eq!(s.revision(), 3);
    assert_eq!(e.turn(&mut s, "แก้เป็น4ตัว").plan, Plan::Clarify);
    assert_eq!(e.turn(&mut s, "ผมมีแมวกี่ตัว").plan, Plan::Recall(2));
    let q = e.turn(&mut s, "ผมชอบอะไรบ้าง");
    assert!(q.response.contains("อ่านหนังสือ") && q.response.contains("หมา"));
    assert_eq!(e.turn(&mut s, "ผมอ่านหนังสือไหม").plan, Plan::Unknown);
    e.turn(&mut s, "ผมไม่ชอบหมา");
    assert_eq!(e.turn(&mut s, "ผมชอบสุนัขไหม").plan, Plan::Matches(false));
    assert_eq!(e.turn(&mut s, "ผมไม่ชอบหมาไหม").plan, Plan::Matches(true));
    let q = e.turn(&mut s, "ผมชอบอะไร");
    assert!(q.response.contains("อ่านหนังสือ") && !q.response.contains("หมา"));
    assert_eq!(s.revision(), 4);
}
#[test]
fn contextual_read_needs_one_supported_actor() {
    let e = Engine::default();
    let mut s = Session::default();
    assert!(e.turn(&mut s, "ชอบอะไร").chosen.is_none());
    let first = e.turn(&mut s, "มาลีชอบแมว");
    e.turn(&mut s, "ขอบคุณ");
    let q = e.turn(&mut s, "ชอบอะไร");
    assert!(q.response.contains("แมว"));
    assert_eq!(q.chosen.unwrap().focus_turn, Some(first.context_after));
    e.turn(&mut s, "สมชายชอบวิ่ง");
    let t = e.turn(&mut s, "เขาชอบอะไร");
    assert_eq!(t.status, Status::Ambiguous);
    assert!(t.chosen.is_none());
    assert!(e.turn(&mut s, "ชอบอะไร").chosen.is_none());
    assert!(e.turn(&mut s, "มาลีชอบอะไร").response.contains("แมว"));
    e.turn(&mut s, "มาลีชอบ");
    assert!(e.turn(&mut s, "ชอบอะไร").chosen.is_none());
    assert_eq!(s.revision(), 2);
}
#[test]
fn transfer_and_bounded_search() {
    let e = Engine::with_resources("ระบาย transitive paint visual\nรูป object art visual").unwrap();
    let mut s = Session::default();
    e.turn(&mut s, "ผมชอบระบายรูป");
    assert!(e.turn(&mut s, "ผมชอบอะไร").response.contains("ระบายรูป"));
    e.turn(&mut s, "ผมชอบแมว");
    let small = e.with_memory_limits(1, 2);
    for input in ["ผมชอบอะไร", "ผมชื่อ«ริว»", "ผมมีหมา3ตัว"]
    {
        let t = small.turn(&mut s, input);
        assert_eq!(t.status, Status::Incomplete, "{input}");
        assert!(t.chosen.is_none());
        assert_eq!(s.revision(), 2);
    }
}

#[test]
fn historical_states_and_scoped_events_are_distinct() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "เมื่อวานผมเหนื่อย");
    assert_eq!(e.turn(&mut s, "ตอนนี้ผมเหนื่อยไหม").plan, Plan::Unknown);
    e.turn(&mut s, "ตอนนี้ผมไม่เหนื่อย");
    let old = e.turn(&mut s, "เมื่อวานผมเหนื่อยไหม");
    assert!(old.response.contains("เคย") && old.response.contains("เหนื่อย"));
    let now = e.turn(&mut s, "ผมเหนื่อยไหม");
    assert!(now.response.contains("ไม่เหนื่อย") && now.response.contains("ยืนยัน"));
    e.turn(&mut s, "ผมอยากไปสวน");
    assert_eq!(e.turn(&mut s, "ผมไปสวนไหม").plan, Plan::Unknown);
    assert_eq!(e.turn(&mut s, "ผมอยากไปสวนไหม").plan, Plan::Matches(true));
    e.turn(&mut s, "พรุ่งนี้ผมตั้งใจจะไปสวน");
    assert_eq!(e.turn(&mut s, "พรุ่งนี้ผมไปสวนไหม").plan, Plan::Unknown);
    assert_eq!(s.revision(), 4);
}
#[test]
fn introduced_people_do_not_merge_by_label() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "ผมชื่อ«อรุณ»");
    e.turn(&mut s, "เพื่อนผมชื่อ«อรุณ»");
    assert_eq!(s.revision(), 2);
    let t = e.turn(&mut s, "เขาชอบกาแฟ");
    assert_eq!(t.chosen.unwrap().focus_turn, Some(2));
    assert_eq!(e.turn(&mut s, "ผมชอบอะไร").plan, Plan::Unknown);
    assert!(e.turn(&mut s, "เพื่อนผมชื่ออะไร").response.contains("อรุณ"));
    assert!(e.turn(&mut s, "เขาชอบอะไร").response.contains("กาแฟ"));
    e.turn(&mut s, "เพื่อนผมชื่อ«อรุณ»");
    assert_eq!(e.turn(&mut s, "เพื่อนผมชื่ออะไร").status, Status::Ambiguous);
    assert_eq!(s.revision(), 4);
}
#[test]
fn partial_roles_stop_at_clause_boundaries() {
    let e = Engine::default();
    let mut s = Session::default();
    for text in [
        "ผมอ่านแต่มาลีมีหนังสือ",
        "ผมอ่านซอร์กหนังสือซอร์ก",
        "ผมชอบซอร์ก",
        "ผมชื่อ",
    ] {
        let t = e.turn(&mut s, text);
        assert_eq!(t.status, Status::Partial, "{text}");
        assert!(t.partials.iter().all(|p| {
            p.anchors
                .iter()
                .all(|a| !matches!(a.role, Role::Object | Role::Item))
        }));
        assert_eq!(s.revision(), 0);
    }
}

#[test]
fn quoted_content_requires_closed_boundaries_and_clear_intent() {
    let e = Engine::default();
    let mut s = Session::default();
    for text in [
        "ผมชอบ«ริเวอร์",
        "ผมชอบ«ริเวอร์»ไหม",
        "ถ้าผมชอบ«ริเวอร์»",
        "ผมชอบ«ริเวอร์»นะคะ",
        "ผมชอบ«ริเวอร์»และวิ่ง",
    ] {
        assert_eq!(e.turn(&mut s, text).revision_after, 0, "{text}");
    }
    e.turn(&mut s, "ผมชอบ«ริเวอร์»");
    e.turn(&mut s, "ผมชอบวิ่ง");
    assert!(e.turn(&mut s, "ผมชอบอะไร").response.contains("ริเวอร์"));
    let q = e.turn(&mut s, "ผมชอบทำอะไร");
    assert!(q.response.contains("วิ่ง") && !q.response.contains("ริเวอร์"));
    assert_eq!(s.revision(), 2);
}

#[test]
fn denied_name_is_not_current_and_cannot_be_revived_by_a_question() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "ผมชื่อ«พายุ»");
    e.turn(&mut s, "ผมไม่ได้ชื่อ«พายุ»");
    assert_eq!(s.revision(), 2);
    for q in ["ผมชื่ออะไร", "ผมชื่อพายุไหม"] {
        let t = e.turn(&mut s, q);
        assert!(t.response.contains("ไม่ชัดเจน") && !t.response.contains("พายุ"));
        assert_eq!(s.revision(), 2);
    }
    e.turn(&mut s, "ผมชื่อ«พายุ»");
    assert_eq!(s.revision(), 3);
    assert!(e.turn(&mut s, "ผมชื่ออะไร").response.contains("พายุ"));
}

#[test]
fn informal_questions_and_changed_preferences_preserve_scope() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "ผมชื่อ«วิภา»");
    for q in [
        "ผมชื่อริวหรอ",
        "ผมชื่อริวใช่ปะ",
        "ผมชื่อริวป่าว",
        "ผมชื่อริวจริงไหม",
        "ผมชื่อริวหรือ",
        "ผมชื่อริวแล้วชอบวิ่ง",
    ] {
        assert_eq!(e.turn(&mut s, q).revision_after, 1, "{q}");
    }
    e.turn(&mut s, "ผมชอบชา");
    let t = e.turn(&mut s, "ผมไม่ชอบชาแล้ว");
    assert_eq!(t.revision_after, 3);
    assert_eq!(
        t.chosen.unwrap().scope,
        [Operator::Negate, Operator::Prefer]
    );
    assert_eq!(e.turn(&mut s, "ผมชอบชาไหม").plan, Plan::Matches(false));
}
#[test]
fn two_introductions_block_pronoun_write() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "เพื่อนผมชื่อ«วารี»");
    e.turn(&mut s, "เพื่อนผมชื่อ«วิภา»");
    let t = e.turn(&mut s, "เขาชอบชา");
    assert_eq!(t.status, Status::Ambiguous);
    assert!(t.chosen.is_none());
    assert_eq!(s.revision(), 2);
}

#[test]
fn topic_can_cross_predicates_without_transferring_correction_rights() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "เพื่อนของผมชื่อ«กานต์»");
    e.turn(&mut s, "เขาชอบชา");
    let q = e.turn(&mut s, "เขาชื่ออะไร");
    assert!(q.response.contains("กานต์"));
    assert_eq!(q.chosen.unwrap().reference, Reference::ThirdPerson);
    e.turn(&mut s, "ผมมีหมา2ตัว");
    let interlude = e.turn(&mut s, "ขอบคุณ");
    assert!(matches!(interlude.topic_after.unwrap().key, Key::Count(_)));
    assert!(interlude.focus_after.is_none());
    assert_eq!(e.turn(&mut s, "แก้เป็น4ตัว").plan, Plan::Clarify);
    assert_eq!(s.revision(), 3);
}

#[test]
fn memory_evidence_and_exact_search_limits() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "ผมชอบชา");
    e.turn(&mut s, "ผมไม่ชอบชา");
    let entry = s.memory().next().unwrap().1;
    let Value::Report(old) = entry.previous.as_ref().unwrap() else {
        panic!()
    };
    assert_eq!(
        (&old.source, old.turn, &old.datum),
        (&Source::UserReported, 1, &Datum::Polarity(true))
    );
    let Value::Report(new) = &entry.current else {
        panic!()
    };
    assert_eq!((new.turn, &new.datum), (2, &Datum::Polarity(false)));
    assert_eq!(new.scope, [Operator::Negate, Operator::Prefer]);
    let input = "ผมไม่ชอบอะไร";
    let query = e.turn(&mut s, input);
    assert_eq!(query.reports.len(), 1);
    assert_eq!(query.chosen.unwrap().fact_turn, Some(2));
    for (steps, status) in [
        (query.memory_steps, Status::Understood),
        (query.memory_steps - 1, Status::Incomplete),
    ] {
        let q = Engine::default()
            .with_memory_limits(steps, 1)
            .turn(&mut s, input);
        assert_eq!(q.chosen.is_some(), status == Status::Understood);
        assert_eq!(q.status, status);
        assert_eq!(s.revision(), 2);
    }
    s.reset();
    assert_eq!(s.memory().count(), 0);
    assert_eq!(e.turn(&mut s, input).plan, Plan::Unknown);
}

#[test]
fn actor_and_operator_survive_an_unknown_predicate() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "ผมมีแมวสองตัว");
    let t = e.turn(&mut s, "ผมอาจซอร์ก");
    assert_eq!(t.status, Status::Partial);
    assert_eq!(
        t.partials[0]
            .anchors
            .iter()
            .map(|a| a.role)
            .collect::<Vec<_>>(),
        [Role::Actor, Role::Operator]
    );
    assert!(t.partials[0].missing.contains(&Role::Predicate));
    assert!(t.response.contains("ซอร์ก") && t.focus_after.is_none());
    assert_eq!(s.revision(), 1);
}

#[test]
fn unverified_label_never_replaces_a_known_name() {
    let e = Engine::default();
    for tail in [
        "ใช่มะ",
        "สินะ",
        "ป่าวน้า",
        "จิงดิ",
        "บ่เด้อ",
        "",
        "ครับ",
        " นะ",
        "ไหมหนอ",
    ] {
        let mut s = Session::default();
        e.turn(&mut s, "ผมชื่อ«ธาริน»");
        e.turn(&mut s, "ผมมีแมวสองตัว");
        let raw = format!("ผมชื่อวรินทร์{tail}");
        let t = e.turn(&mut s, &raw);
        assert!(
            matches!(t.status, Status::Partial | Status::Ambiguous),
            "{raw} {:?}",
            t.status
        );
        assert!(t.chosen.is_none() && t.topic_after.is_none() && t.focus_after.is_none());
        assert_eq!(
            (
                t.revision_before,
                t.revision_after,
                t.context_before,
                t.context_after
            ),
            (2, 2, 2, 3)
        );
        assert_eq!(e.turn(&mut s, "แก้เป็น4ตัว").plan, Plan::Clarify);
        e.turn(&mut s, "ใช่");
        assert_eq!(s.revision(), 2);
        assert!(e.turn(&mut s, "ผมชื่ออะไร").response.contains("ธาริน"));
        assert_eq!(s.fact("speaker", "cat").unwrap().usable_count(), Some(2));
    }
}

#[test]
fn failed_introduction_does_not_license_follow_up_or_restore_an_older_person() {
    let e = Engine::default();
    for prior in [false, true] {
        for label in [
            "ภาคินใช่มะ",
            "พิมพ์สินะ",
            "นลินจิงดิ",
            "«กานต์»นะคะ",
            "«ภาคิน»ไหม",
            "«กานต์»ซอร์ก",
            "ดารา หรือ นลิน",
            "«ภาคิน»«พิมพ์»",
            "«นลิน",
        ] {
            let mut s = Session::default();
            if prior {
                e.turn(&mut s, "เพื่อนผมชื่อมาลี");
                assert_eq!(s.revision(), 1);
            }
            let before = s.revision();
            let raw = format!("เพื่อนผมชื่อ{label}");
            let t = e.turn(&mut s, &raw);
            assert_eq!(t.revision_after, before, "{raw}");
            assert!(t.topic_after.is_none() && t.focus_after.is_none(), "{raw}");
            for input in ["เขาชอบชา", "เขาชื่ออะไร", "เขาชอบอะไร"]
            {
                let next = e.turn(&mut s, input);
                assert!(
                    next.chosen.is_none() && next.topic_after.is_none(),
                    "{raw} {input}"
                );
                assert_eq!(next.revision_after, before);
            }
            assert_eq!(s.memory().count(), before as usize);
            if prior {
                assert!(e.turn(&mut s, "เพื่อนผมชื่ออะไร").response.contains("มาลี"));
            }
        }
    }
}

#[test]
fn quoted_related_label_and_exterior_intent_are_independent() {
    let e = Engine::default();
    let mut s = Session::default();
    let raw = " เพื่อนผมชื่อ «ภาคิน» นะครับ ";
    let t = e.turn(&mut s, raw);
    assert_eq!(t.status, Status::Understood);
    assert_eq!(s.revision(), 1);
    let c = t.chosen.unwrap();
    assert_eq!(c.act, Act::Assert);
    assert_eq!(c.alternatives.len(), 1);
    assert!(c.slot_write_eligible());
    let slot = c.slot.as_ref().unwrap();
    assert_eq!(slot.boundary, SlotBoundary::Delimited);
    assert_eq!(&raw[t.evidence[slot.edge].span.clone()], "«ภาคิน»");
    assert!(c.alternatives[0].contains(&slot.edge));
    assert!(matches!(
        c.frame,
        Frame::Identity {
            actor: Entity::Related(_, 1),
            ..
        }
    ));
    assert_eq!(e.turn(&mut s, "เขาชอบชา").revision_after, 2);
    assert!(e.turn(&mut s, "เขาชื่ออะไร").response.contains("ภาคิน"));
    assert!(e.turn(&mut s, "เขาชอบอะไร").response.contains("ชา"));
    assert_eq!(e.turn(&mut s, "ผมชื่ออะไร").plan, Plan::Unknown);
    assert!(
        e.turn(&mut s, "คุณชื่ออะไร")
            .response
            .contains("Thai-Rule-Based-RV")
    );
}

#[test]
fn label_boundaries_do_not_decide_the_act() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "ผมชื่อ«ธาริน»");
    for raw in ["ผมชื่อวรินทร์หรอ", "ผมชื่อ«วรินทร์»ไหม", "ผมชื่อ«วรินทร์»?"]
    {
        let t = e.turn(&mut s, raw);
        assert_eq!(t.chosen.unwrap().act, Act::AskWhether);
        assert_eq!(t.plan, Plan::Matches(false));
        assert_eq!(s.revision(), 1);
    }
    let ambiguous = e.turn(&mut s, "ผมชื่อ«วรินทร์»นะคะ");
    assert_eq!(ambiguous.status, Status::Ambiguous);
    assert_eq!(ambiguous.candidates.len(), 2);
    assert!(
        ambiguous
            .candidates
            .iter()
            .all(|c| !c.slot_write_eligible())
    );
    for act in [Act::AskWhether, Act::Assert] {
        assert!(
            ambiguous
                .candidates
                .iter()
                .any(|c| c.act == act && c.alternatives.len() == 1)
        );
    }
    assert_eq!(e.turn(&mut s, "ถ้าผมชื่อ«วรินทร์»").plan, Plan::Conditional);
    for raw in [
        "ผมชื่อ«วรินทร์»ใช่มะ",
        "ผมชื่อ«วรินทร์»สินะ",
        "ผมชื่อ«วรินทร์»ซอร์ก",
        "ผมชื่อ«วรินทร์",
        "ผมชื่อ«วรินทร์»«ธาริน»",
        "ผมชื่อ«วรินทร์»หรือ«ธาริน»",
        "ผมเปลี่ยนชื่อเป็นดาราจิงดิ",
        "ผมไม่ได้ชื่อธาริน",
    ] {
        let t = e.turn(&mut s, raw);
        assert!(t.chosen.is_none() && t.topic_after.is_none(), "{raw}");
        assert_eq!(s.revision(), 1);
    }
    assert!(e.turn(&mut s, "ผมชื่ออะไร").response.contains("ธาริน"));
    assert_eq!(e.turn(&mut s, "ผมไม่ได้ชื่อ«ธาริน»").plan, Plan::NameUncertain);
    assert_eq!(s.revision(), 2);
}

#[test]
fn boundary_evidence_transfers_without_new_endings() {
    let extra = "วรินทร์ owner person_a -\nมะลินะ owner person_b -";
    let e = Engine::with_resources(extra).unwrap();
    let mut s = Session::default();
    for (raw, boundary, label) in [
        ("ผมชื่อวรินทร์ครับ", SlotBoundary::Lexical, "วรินทร์"),
        ("ผมชื่อ«กิตติไหม»", SlotBoundary::Delimited, "กิตติไหม"),
        ("ผมชื่อ«สินะ»", SlotBoundary::Delimited, "สินะ"),
        ("ผมชอบ«อะไรนะ»", SlotBoundary::Delimited, "อะไรนะ"),
    ] {
        let t = e.turn(&mut s, raw);
        let c = t.chosen.as_ref().expect(raw);
        assert!(c.slot_write_eligible());
        let slot = c.slot.as_ref().unwrap();
        assert_eq!(slot.boundary, boundary);
        let edge = &t.evidence[slot.edge];
        assert_eq!(raw.get(edge.span.clone()), Some(edge.surface.as_str()));
        assert!(edge.surface.contains(label));
        assert_eq!(t.revision_after, t.revision_before + 1);
    }
    let conflict = e.turn(&mut s, "ผมชื่อมะลินะ");
    assert_eq!(conflict.status, Status::Ambiguous);
    assert!(
        conflict
            .candidates
            .iter()
            .any(|c| c.slot.as_ref().unwrap().boundary == SlotBoundary::Lexical)
    );
    assert!(
        conflict
            .candidates
            .iter()
            .any(|c| c.slot.as_ref().unwrap().boundary == SlotBoundary::Unverified)
    );
    for raw in [
        "ผมชื่อวรินทร์ใช่มะ",
        "ผมชื่อวรินทร์สินะ",
        "ผมชื่อวรินทร์จิงดิ",
        "ผมชื่อวรินทร์บ่เด้อ",
    ] {
        let t = e.turn(&mut s, raw);
        assert_eq!(t.status, Status::Partial, "{raw}");
        let c = &t.candidates[0];
        assert_eq!(c.decision, Decision::RejectedUngrounded);
        assert!(!c.slot_write_eligible());
        let slot = c.slot.as_ref().unwrap();
        assert_eq!(slot.boundary, SlotBoundary::Unverified);
        assert_eq!(t.partials[0].request, Request::BoundLabel);
        assert!(t.response.contains("« »"));
        assert!(t.partials[0].blocked.contains(&Blocked::FactWrite));
        assert_eq!(t.revision_after, 4);
    }
    assert!(e.turn(&mut s, "ผมชื่ออะไร").response.contains("สินะ"));
}

#[test]
fn limits_block_creation_and_context_even_with_slot_evidence() {
    for e in [
        Engine::default().with_lexical_limits(3, 512),
        Engine::default().with_lexical_limits(4096, 2),
        Engine::default().with_budget(1),
        Engine::default().with_work_limits(2048, 0, 2048),
        Engine::default().with_work_limits(2048, 256, 0),
        Engine::default().with_memory_limits(0, 256),
        Engine::default().with_memory_limits(1024, 0),
    ] {
        let mut s = Session::default();
        let t = e.turn(&mut s, "เพื่อนผมชื่อ«ภาคิน»นะครับ");
        assert_eq!(t.status, Status::Incomplete);
        assert!(t.candidates.iter().all(|c| !c.slot_write_eligible()));
        assert!(t.topic_after.is_none() && t.focus_after.is_none() && t.chosen.is_none());
        assert_eq!(t.context_after, 1);
        assert!(Engine::default().turn(&mut s, "เขาชอบชา").chosen.is_none());
        assert_eq!(s.revision(), 0);
    }
    let t = Engine::default()
        .with_work_limits(0, 256, 2048)
        .turn(&mut Session::default(), "ผมชื่อพิมพ์จิงดิ");
    assert_eq!(t.status, Status::Incomplete);
    assert!(t.rules.contains(&"limit.partial"));
}

#[test]
fn quoted_label_stays_bound_when_only_the_suffix_is_unknown() {
    let e = Engine::default();
    for raw in ["ผมชื่อ«วรินทร์»ซอร์ก", "ผมเปลี่ยนชื่อเป็น«สินะ»จิงดิ", "ผมชอบ«ชา»ซอร์ก"]
    {
        let t = e.turn(&mut Session::default(), raw);
        assert_eq!(t.status, Status::Partial, "{raw}");
        let p = &t.partials[0];
        assert!(
            p.anchors
                .iter()
                .any(|a| a.role == Role::Argument && t.evidence[a.edge].class == Class::Quoted)
        );
        let Request::Explain(span) = &p.request else {
            panic!("ต้องถามส่วนที่เกินขอบเขต")
        };
        assert_eq!(&raw[span.clone()], raw.split_once('»').unwrap().1);
        assert!(t.chosen.is_none() && t.topic_after.is_none());
        assert_eq!(t.revision_after, 0);
    }
}

fn memory_snapshot(s: &Session) -> Vec<(Key, Value, Option<Value>)> {
    s.memory()
        .map(|(k, e)| (k.clone(), e.current.clone(), e.previous.clone()))
        .collect()
}

// ตรวจทั้งสองช่องในทุกกุญแจ เพื่อจับการเปลี่ยนค่าแม้เลขรุ่นไม่เดิน
fn read_name(e: &Engine, s: &mut Session, who: &str, actor: Entity, former: bool) -> Turn {
    let before = memory_snapshot(s);
    let revision = s.revision();
    let key = Key::Semantic(actor.clone(), Predicate::Identity, Time::Present);
    let expected = s.memory().find(|(k, _)| **k == key).and_then(|(_, entry)| {
        if former {
            entry.previous.clone()
        } else {
            Some(entry.current.clone())
        }
    });
    let field = if former {
        "ชื่อเดิม"
    } else {
        "ชื่อ"
    };
    let t = e.turn(s, &format!("{who}{field}อะไร"));
    assert_eq!(t.status, Status::Understood);
    let c = t.chosen.as_ref().unwrap();
    assert_eq!(
        c.frame,
        Frame::Identity {
            actor,
            label: None,
            former
        }
    );
    assert_eq!(c.act, Act::AskInfo);
    assert!(c.scope.is_empty());
    assert_eq!(memory_snapshot(s), before);
    assert_eq!(
        (t.revision_before, t.revision_after, s.revision()),
        (revision, revision, revision)
    );
    assert_eq!(t.context_after, t.context_before + 1);
    assert!(t.focus_after.is_none() && t.pending.is_none());
    let (plan, rule) = match (former, expected.as_ref()) {
        (true, None) => (Plan::NoPreviousName, "identity.previous_missing"),
        (false, None) => (Plan::Unknown, "memory.question_only"),
        (previous, Some(Value::Report(r))) => match (previous, &r.status) {
            (true, UseStatus::Disputed(_)) => {
                (Plan::PreviousNameDisputed, "identity.previous_disputed")
            }
            (false, UseStatus::Disputed(_)) => (Plan::NameUncertain, "identity.uncertain"),
            (true, UseStatus::Usable) => (Plan::PreviousName, "identity.previous"),
            (false, UseStatus::Usable) => (Plan::Retrieved, "memory.retrieved"),
            (_, UseStatus::Historical) => panic!("ชื่อไม่ใช่รายงานสภาวะ"),
        },
        _ => panic!("ชื่อไม่ใช่รายงานจำนวน"),
    };
    assert_eq!(t.plan, plan);
    assert!(t.rules.contains(&rule));
    if matches!(plan, Plan::NameUncertain | Plan::PreviousNameDisputed) {
        assert!(t.topic_after.is_none());
    } else {
        let topic = t.topic_after.as_ref().unwrap();
        assert_eq!(topic.key, key);
        assert!(topic.question && topic.turn == t.context_after);
    }
    match expected {
        Some(Value::Report(r)) => {
            assert_eq!(r.source, Source::UserReported);
            assert!(r.scope.is_empty());
            assert_eq!(
                c.fact_turn,
                (r.status == UseStatus::Usable).then_some(r.turn)
            );
            assert_eq!(t.reports, [(key, r)]);
        }
        None => assert!(t.reports.is_empty() && c.fact_turn.is_none()),
        _ => panic!("ชื่อไม่ใช่รายงานจำนวน"),
    }
    t
}

#[test]
fn disputed_previous_name_does_not_cast_doubt_on_current_name() {
    let e = Engine::default();
    let mut s = Session::default();
    for (raw, revision) in [("ผมชื่อ«ต้น»", 1), ("ผมไม่ได้ชื่อ«ต้น»", 2), ("ผมชื่อ«ดิน»", 3)]
    {
        assert_eq!(e.turn(&mut s, raw).revision_after, revision);
    }
    let old = read_name(&e, &mut s, "ผม", Entity::Speaker, true);
    let now = read_name(&e, &mut s, "ผม", Entity::Speaker, false);
    assert_eq!(old.reports[0].1.status, UseStatus::Disputed(2));
    assert_eq!(old.reports[0].1.turn, 1);
    assert_eq!(old.reports[0].1.datum, Datum::Label("ต้น".into()));
    assert_eq!(now.reports[0].1.status, UseStatus::Usable);
    assert_eq!(now.reports[0].1.turn, 3);
    assert!(now.response.contains("คุณชื่อ ดิน") && !now.response.contains("ต้น"));
    assert!(!old.response.contains("ปัจจุบัน"), "{}", old.response);
    assert!(!old.response.contains("ดิน"));
    for word in ["เคยบอก", "ต้น", "ปฏิเสธ", "ยืนยันชื่อเดิม", "ไม่ได้"]
    {
        assert!(old.response.contains(word), "{}", old.response);
    }
    assert_eq!(old.plan, Plan::PreviousNameDisputed);
}

#[test]
fn absent_previous_name_is_not_a_dispute_or_a_current_answer() {
    let e = Engine::default();
    let mut s = Session::default();
    for label in [None, Some("Zelira")] {
        if let Some(name) = label {
            e.turn(&mut s, &format!("ผมชื่อ«{name}»"));
        }
        let now = read_name(&e, &mut s, "ผม", Entity::Speaker, false);
        let old = read_name(&e, &mut s, "ผม", Entity::Speaker, true);
        assert!(old.response.contains("ไม่มีรายงานก่อนหน้า"), "{}", old.response);
        assert!(!old.response.contains("ปฏิเสธ") && !old.response.contains("Zelira"));
        assert_ne!(old.plan, now.plan);
        if let Some(name) = label {
            assert!(now.response.contains(name));
        } else {
            assert_eq!(now.plan, Plan::Unknown);
            assert!(now.response.contains("ชื่อปัจจุบัน"));
        }
    }
}

#[test]
fn name_versions_survive_query_order_and_resource_transfer() {
    let e = Engine::with_resources("ลลิน owner lalin -").unwrap();
    for (who, actor) in [
        ("ผม", Entity::Speaker),
        ("มาลี", Entity::Person("malee".into())),
        ("ลลิน", Entity::Person("lalin".into())),
    ] {
        for (a, b) in [("อิงดาว", "สายลม"), ("Zelira", "Orvian")] {
            for order in [[false, true], [true, false]] {
                let mut s = Session::default();
                for raw in [format!("{who}ชื่อ«{a}»"), format!("{who}ไม่ได้ชื่อ«{a}»")]
                {
                    e.turn(&mut s, &raw);
                }
                assert_eq!(s.revision(), 2);
                for former in order {
                    let t = read_name(&e, &mut s, who, actor.clone(), former);
                    if former {
                        assert_eq!(t.reports[0].1.status, UseStatus::Usable);
                        assert!(t.response.contains(a) && t.response.contains("เคยบอก"));
                        assert!(!t.response.contains("ปัจจุบัน"));
                    } else {
                        assert_eq!(t.plan, Plan::NameUncertain);
                        assert!(t.response.contains("ปัจจุบัน") && !t.response.contains(a));
                        assert_eq!(t.reports[0].1.status, UseStatus::Disputed(2));
                    }
                }
                e.turn(&mut s, &format!("{who}ชื่อ«{b}»"));
                assert_eq!(s.revision(), 3);
                for former in order {
                    let t = read_name(&e, &mut s, who, actor.clone(), former);
                    assert!(t.response.contains(if who == "ผม" { "คุณ" } else { who }));
                    if former {
                        assert_eq!(t.reports[0].1.status, UseStatus::Disputed(2));
                        assert!(t.response.contains(a) && !t.response.contains(b));
                        assert!(t.response.contains("ปฏิเสธ") && t.response.contains("ไม่ได้"));
                    } else {
                        assert_eq!(t.reports[0].1.status, UseStatus::Usable);
                        assert!(t.response.contains(b) && !t.response.contains(a));
                        assert!(!t.response.contains("ปฏิเสธ"));
                    }
                }
            }
        }
    }
}

#[test]
fn names_keep_one_previous_report_per_entity_and_reset() {
    let e = Engine::default();
    let mut s = Session::default();
    for (raw, revision) in [
        ("มาลีชื่อ«หยดน้ำ»", 1),
        ("ผมชื่อ«วารี»", 2),
        ("ผมเปลี่ยนชื่อเป็น«อิงดาว»", 3),
        ("ผมเปลี่ยนชื่อเป็น«สายลม»", 4),
        ("ผมชื่อ«สายลม»", 4),
        ("มาลีไม่ได้ชื่อ«หยดน้ำ»", 5),
        ("มาลีชื่อ«ลมหนาว»", 6),
        ("ผมมีแมวสองตัว", 7),
    ] {
        assert_eq!(e.turn(&mut s, raw).revision_after, revision, "{raw}");
    }
    let old = read_name(&e, &mut s, "ผม", Entity::Speaker, true);
    assert!(old.focus_before.is_some());
    assert_eq!(old.reports[0].1.turn, 3);
    assert!(old.response.contains("อิงดาว") && !old.response.contains("วารี"));
    assert!(!old.response.contains("สายลม") && !old.response.contains("ปฏิเสธ"));
    let correction = e.turn(&mut s, "แก้เป็นสามตัว");
    assert_eq!(correction.revision_after, 7);
    assert_eq!(s.fact("speaker", "cat").unwrap().usable_count(), Some(2));
    let now = read_name(&e, &mut s, "ผม", Entity::Speaker, false);
    assert_eq!(now.reports[0].1.turn, 4);
    assert!(now.response.contains("สายลม") && !now.response.contains("อิงดาว"));
    let other = Entity::Person("malee".into());
    let old = read_name(&e, &mut s, "มาลี", other.clone(), true);
    assert_eq!(old.reports[0].1.status, UseStatus::Disputed(6));
    assert!(old.response.contains("หยดน้ำ") && !old.response.contains("ลมหนาว"));
    let now = read_name(&e, &mut s, "มาลี", other, false);
    assert!(now.response.contains("ลมหนาว") && !now.response.contains("หยดน้ำ"));
    s.reset();
    for former in [false, true] {
        let t = read_name(&e, &mut s, "ผม", Entity::Speaker, former);
        assert!(t.reports.is_empty() && t.revision_after == 0);
        assert!(!t.response.contains("สายลม") && !t.response.contains("อิงดาว"));
    }
}

#[test]
fn historical_state_uses_current_entry_and_preserves_time() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "เมื่อวานผมเหนื่อยมาก");
    e.turn(&mut s, "เมื่อวานผมไม่เหนื่อย");
    e.turn(&mut s, "ผมเหนื่อยมาก");
    let before = memory_snapshot(&s);
    for (raw, time, turn, text) in [
        ("เมื่อวานผมเหนื่อยไหม", Time::Past, 2, "ไม่เหนื่อย"),
        ("ผมเหนื่อยไหม", Time::Present, 3, "เหนื่อยมาก"),
    ] {
        let t = e.turn(&mut s, raw);
        assert_eq!(t.plan, Plan::Historical);
        let [(key, report)] = t.reports.as_slice() else {
            panic!("ต้องได้รายงานเดียว")
        };
        assert_eq!(
            *key,
            Key::Semantic(Entity::Speaker, Predicate::State("tired".into()), time)
        );
        assert_eq!(report.status, UseStatus::Historical);
        assert_eq!(report.turn, turn);
        assert!(t.response.contains(text) && t.response.contains("ยังยืนยัน"));
        assert_eq!(memory_snapshot(&s), before);
        assert_eq!(t.revision_after, 3);
    }
}

#[test]
fn reaffirming_the_same_label_does_not_erase_a_previous_dispute() {
    let e = Engine::default();
    let mut s = Session::default();
    for (raw, revision) in [
        ("ผมชื่อ«พริมา»", 1),
        ("ผมไม่ได้ชื่อ«พริมา»", 2),
        ("ผมไม่ได้ชื่อ«พริมา»", 2),
        ("ผมชื่อ«พริมา»", 3),
        ("ผมชื่อ«พริมา»", 3),
    ] {
        assert_eq!(e.turn(&mut s, raw).revision_after, revision);
    }
    let before = memory_snapshot(&s);
    let short = Engine::default()
        .with_memory_limits(0, 256)
        .turn(&mut s, "ผมชื่อเดิมอะไร");
    assert_eq!(short.status, Status::Incomplete);
    assert_eq!(short.plan, Plan::Retry);
    assert!(short.chosen.is_none() && short.reports.is_empty());
    assert!(!short.response.contains("พริมา"));
    assert_eq!(memory_snapshot(&s), before);
    assert_eq!(short.revision_after, 3);
    let now = read_name(&e, &mut s, "ผม", Entity::Speaker, false);
    let old = read_name(&e, &mut s, "ผม", Entity::Speaker, true);
    assert_eq!(now.reports[0].1.turn, 4);
    assert_eq!(old.reports[0].1.turn, 1);
    assert_eq!(old.reports[0].1.status, UseStatus::Disputed(2));
    assert_eq!(now.reports[0].1.datum, old.reports[0].1.datum);
    assert!(now.response.contains("พริมา") && !now.response.contains("ปฏิเสธ"));
    assert!(old.response.contains("พริมา") && old.response.contains("ปฏิเสธ"));
}

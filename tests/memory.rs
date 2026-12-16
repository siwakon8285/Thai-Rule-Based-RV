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

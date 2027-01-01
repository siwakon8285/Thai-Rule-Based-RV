use thai_rule_based_rv::{Engine, Plan, Request, Role, Session, Status};

#[test]
fn production_role_binding_preserves_unknown_and_incompatible_evidence() {
    let engine = Engine::default().with_production_semantics();
    let mut session = Session::default();
    let turn = engine.turn(&mut session, "ผมดื่มข้าว XYZ");
    assert_eq!(turn.status, Status::Partial);
    assert_eq!(turn.revision_after, 0);
    assert!(turn.chosen.is_none());
    assert!(turn.response.contains("«ข้าว»") && turn.response.contains("«XYZ»"));
    assert!(turn.partials[0].unexplained.len() >= 2);
}

#[test]
fn production_competition_clarifies_without_memory_write() {
    let engine = Engine::with_resources("XYZ object picture visual\nXYZ object rice food")
        .unwrap()
        .with_production_semantics();
    let mut session = Session::default();
    let turn = engine.turn(&mut session, "ผมชอบXYZ");
    assert_eq!(turn.status, Status::Ambiguous);
    assert_eq!(turn.plan, Plan::Clarify);
    assert!(turn.chosen.is_none() && turn.revision_after == 0);
    assert!(turn.response.contains("หลายแบบ"));
}

#[test]
fn production_ending_equivalence_keeps_raw_and_does_not_write() {
    let engine = Engine::default().with_production_semantics();
    for raw in ["ผมชอบ ZJB นะครับ", "ผมชอบ ZJB นะ\u{2028}ครับ"]
    {
        let mut session = Session::default();
        let turn = engine.turn(&mut session, raw);
        assert_eq!(turn.input, raw);
        assert_eq!(turn.status, Status::Partial);
        assert_eq!(turn.revision_after, 0);
        assert!(turn.chosen.is_none());
    }
}

#[test]
fn production_response_evidence_is_from_engine_turn() {
    let engine = Engine::default().with_production_semantics();
    let mut session = Session::default();
    let turn = engine.turn(&mut session, "ผมชอบชาXYZ");
    assert!(matches!(turn.plan, Plan::AskMissing(_)));
    assert!(turn.response.contains("«ชาXYZ»"));
    assert!(turn.evidence.iter().any(|e| e.surface == "ชา"));
    assert_eq!(turn.revision_after, 0);
}

#[test]
fn production_resource_only_transfer_reuses_shared_binding() {
    let engine = Engine::with_resources("PX transitive paint pigment\nVZ object blue pigment")
        .unwrap()
        .with_production_semantics();
    let mut session = Session::default();
    let turn = engine.turn(&mut session, "ผมPX VZ");
    assert_eq!(turn.status, Status::Understood);
    assert_eq!(turn.revision_after, 1);
    assert!(turn.chosen.is_some());
}

#[test]
fn production_memory_reset_and_authority_remain_bounded() {
    let engine = Engine::default().with_production_semantics();
    let mut session = Session::default();
    let report = engine.turn(&mut session, "ผมมีแมวสองตัว");
    assert_eq!(report.revision_after, 1);
    let recall = engine.turn(&mut session, "ผมมีแมวกี่ตัว");
    assert_eq!(recall.revision_after, 1);
    assert!(recall.response.contains("2"));
    session.reset();
    let after_reset = engine.turn(&mut session, "ผมมีแมวกี่ตัว");
    assert_eq!(after_reset.revision_after, 0);
    assert!(after_reset.response.contains("ยังไม่มีข้อมูล"));
}

#[test]
fn production_public_and_additional_replay_migration_inventory() {
    let legacy = Engine::default();
    let production = Engine::default().with_production_semantics();
    let doc = std::fs::read_to_string("DESIGN.md").unwrap();
    let start = doc.find("\nS01 ").unwrap() + 1;
    let mut motion = 0;
    let mut public_turns = 0;
    let mut public_changes = 0;
    let mut public_status_changes = 0;
    let mut public_plan_changes = 0;
    let mut public_write_changes = 0;
    let mut public_response_changes = 0;
    for line in doc[start..].lines().take(48) {
        let (_, turns) = line.split_once(' ').unwrap();
        let mut old = Session::default();
        let mut new = Session::default();
        for raw in turns.split('|') {
            let a = legacy.turn(&mut old, raw);
            let b = production.turn(&mut new, raw);
            assert_eq!(
                a.chosen.is_some(),
                b.chosen.is_some(),
                "chosen authority {raw}"
            );
            assert_eq!(a.pending, b.pending, "pending authority {raw}");
            assert_eq!(a.focus_after, b.focus_after, "focus authority {raw}");
            assert_eq!(a.topic_after, b.topic_after, "topic authority {raw}");
            if raw == "จะไม่ไปเที่ยวสวน" {
                motion += 1;
                assert_eq!(a.status, Status::Partial);
                assert_eq!(a.status, b.status);
                assert_eq!(a.plan, b.plan);
                assert_eq!(b.plan, Plan::AskMissing(Request::Supply(Role::Actor)));
                assert_eq!(a.revision_before, a.revision_after);
                assert_eq!(b.revision_before, b.revision_after);
                assert!(
                    b.chosen.is_none()
                        && b.focus_after.is_none()
                        && b.pending.is_none()
                        && b.proof_source.is_none()
                );
                assert_ne!(a.response, b.response);
                assert!(
                    b.response.contains(raw)
                        && b.response.contains("ใคร")
                        && b.response.contains("ประโยคเต็ม")
                );
            }
            public_turns += 1;
            if format!("{a:?}") != format!("{b:?}") {
                public_changes += 1;
                public_status_changes += usize::from(a.status != b.status);
                public_plan_changes += usize::from(a.plan != b.plan);
                public_write_changes += usize::from(a.revision_after != b.revision_after);
                public_response_changes += usize::from(a.response != b.response);
            }
        }
    }
    assert_eq!(public_turns, 329);
    assert_eq!(motion, 1);
    assert_eq!(public_changes, 3);
    assert_eq!(public_status_changes, 0);
    assert_eq!(public_plan_changes, 1);
    assert_eq!(public_write_changes, 0);
    assert_eq!(public_response_changes, 2);

    let people = ["ผม", "เขา", "มาลี", "เมื่อวานผม", "ถ้าผม"];
    let forms = ["ว่าง", "ไม่", "ชอบ", "ไม่ชอบ", "อยาก"];
    let tails = [
        "ชา",
        "ดื่มชา",
        "ดื่มข้าว",
        "ชามาก",
        "ทำงาน",
        "ดื่มข้าวไม่",
        "ดื่ม XYZ ข้าว",
        "ดื่มข้าว XYZ",
        "ชาXYZ",
        "ว่ายน้ำมาก",
        "ว่ายน้ำ มาก",
        "«ว่ายน้ำ»",
        "ไม่ชา",
        "ชาไม่",
        "ดื่มชาไหม",
        "ดื่มข้าว ชา",
    ];
    let mut additional = Vec::with_capacity(402);
    for person in people {
        for form in forms {
            for tail in tails {
                additional.push(vec![format!("{person}{form}{tail}")]);
            }
        }
    }
    additional.push(vec![
        "เพื่อนผมชื่อ«นภาไม่»".into(),
        "«นภาไม่»ชอบชา".into(),
        "นภาไม่ชอบอะไร".into(),
        "เขาชอบอะไร".into(),
        "«นภาไม่»ชอบอะไร".into(),
    ]);
    additional.push(vec![
        "ผมมีแมวสองตัว".into(),
        "ผมชอบดื่มข้าวไม่".into(),
        "ผมมีแมวกี่ตัว".into(),
        "ถ้าผมมีแมวห้าตัว".into(),
        "ผมมีแมวกี่ตัว".into(),
        "ผมมีแมวสองตัว".into(),
    ]);
    assert_eq!(additional.len(), 402);
    let mut additional_turns = 0;
    let mut additional_changes = 0;
    let mut additional_status_changes = 0;
    let mut additional_plan_changes = 0;
    let mut additional_write_changes = 0;
    let mut additional_response_changes = 0;
    for turns in additional {
        let mut old = Session::default();
        let mut new = Session::default();
        for raw in turns {
            let a = legacy.turn(&mut old, &raw);
            let b = production.turn(&mut new, &raw);
            additional_turns += 1;
            assert_eq!(
                a.chosen.is_some(),
                b.chosen.is_some(),
                "chosen authority {raw}"
            );
            assert_eq!(a.pending, b.pending, "pending authority {raw}");
            assert_eq!(a.focus_after, b.focus_after, "focus authority {raw}");
            assert_eq!(a.topic_after, b.topic_after, "topic authority {raw}");
            if format!("{a:?}") != format!("{b:?}") {
                additional_changes += 1;
                additional_status_changes += usize::from(a.status != b.status);
                additional_plan_changes += usize::from(a.plan != b.plan);
                additional_write_changes += usize::from(a.revision_after != b.revision_after);
                additional_response_changes += usize::from(a.response != b.response);
            }
        }
    }
    assert_eq!(additional_turns, 411);
    assert_eq!(additional_changes, 166);
    assert_eq!(additional_status_changes, 0);
    assert_eq!(additional_plan_changes, 150);
    assert_eq!(additional_write_changes, 0);
    assert_eq!(additional_response_changes, 150);
    eprintln!(
        "Production migration inventory public={public_changes}/{public_turns} additional={additional_changes}/{additional_turns} status={additional_status_changes} plan={additional_plan_changes} writes={additional_write_changes} responses={additional_response_changes}"
    );
}

#[test]
fn partial_preference_quotes_the_current_operator_across_turns() {
    let base = Engine::with_resources("ถูกใจ operator prefer -\nโปรด operator prefer -").unwrap();
    for engine in [base.clone().with_production_semantics(), base] {
        let mut session = Session::default();
        engine.turn(&mut session, "ผมชอบกาแฟ");
        for word in ["ถูกใจ", "โปรด", "ชอบ"] {
            let raw = format!("  ผม{word}ZQ และชา  ");
            let t = engine.turn(&mut session, &raw);
            assert_eq!(t.input, raw);
            assert_eq!(t.status, Status::Partial);
            assert!(t.chosen.is_none() && t.revision_before == t.revision_after);
            assert!(
                t.evidence
                    .iter()
                    .any(|e| e.concept == "prefer" && &raw[e.span.clone()] == word)
            );
            assert!(t.response.contains(&format!("«{word}»")), "{}", t.response);
            assert!(t.response.contains("«ZQ»"));
            assert_eq!(t.response.contains("«ชอบ»"), word == "ชอบ");
        }
        assert!(
            engine
                .turn(&mut session, "ผมชอบอะไร")
                .response
                .contains("กาแฟ")
        );
    }
}

use thai_rule_based_rv::{Act, Engine, Operator::*, Plan, Session, Status::*, Time};

#[test]
fn existence_challenges_zero_and_blocks_all_count_queries() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "ผมไม่มีแมว");
    let change = e.turn(&mut s, "ตอนนี้ผมมีแมว");
    assert_eq!(change.status, Understood);
    let c = change.chosen.unwrap();
    assert_eq!(
        (c.act, c.scope),
        (Act::Assert, vec![Temporal(Time::Present)])
    );
    assert_eq!(c.fact_turn, Some(1));
    assert!(change.focus_after.is_none());
    for (input, act) in [
        ("ผมมีแมวกี่ตัว", Act::AskCount),
        ("ผมไม่มีแมวไหม", Act::AskWhether),
        ("ผมมีแมว0ตัวไหม", Act::AskWhether),
        ("ผมมีแมวไหม", Act::AskWhether),
    ] {
        let t = e.turn(&mut s, input);
        assert_eq!(t.status, Understood);
        assert_eq!(t.chosen.unwrap().act, act);
        assert_eq!(t.plan, Plan::Unknown);
        assert!(t.response.contains("ยังไม่ชัดเจน") && !t.response.contains("0 ตัว"));
        assert!(t.focus_after.is_none());
        assert_eq!(e.turn(&mut s, "แก้เป็น7ตัว").plan, Plan::Clarify);
    }
    assert_eq!((change.revision_before, change.revision_after), (1, 2));
    assert_eq!((change.context_before, change.context_after), (1, 2));
    let old = s.fact("speaker", "cat").unwrap();
    assert_eq!((old.count, old.turn, s.revision()), (0, 1, 2));
}

#[test]
fn denial_preserves_report_until_an_explicit_replacement() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "มาลีมีหนังสือ3เล่ม");
    let d = e.turn(&mut s, "มาลีไม่มีหนังสือสามเล่ม");
    assert_eq!(d.status, Understood);
    let c = d.chosen.unwrap();
    assert_eq!((c.act, c.scope), (Act::Assert, vec![Negate]));
    assert_eq!(e.turn(&mut s, "มาลีมีหนังสือ3เล่มไหม").plan, Plan::Unknown);
    assert_eq!(e.turn(&mut s, "แก้เป็น4เล่ม").plan, Plan::Clarify);
    for input in ["มาลีมีหนังสือ", "มาลีไม่มีหนังสือ3เล่ม", "มาลีไม่มีหนังสือ5เล่ม"]
    {
        e.turn(&mut s, input);
        let q = e.turn(&mut s, "มาลีมีหนังสือกี่เล่ม");
        assert_eq!(q.plan, Plan::Unknown);
        assert!(q.focus_after.is_none());
        assert_eq!(s.revision(), 2);
        assert_eq!(s.fact("malee", "book").unwrap().count, 3);
    }
    let new = e.turn(&mut s, "มาลีมีหนังสือ5เล่ม");
    assert_eq!(new.revision_after, 3);
    assert_eq!(e.turn(&mut s, "มาลีมีหนังสือกี่เล่ม").plan, Plan::Recall(5));
    assert_eq!(e.turn(&mut s, "แก้เป็น6เล่ม").plan, Plan::Recorded(6));
    assert_eq!(e.turn(&mut s, "มาลีมีหนังสือ6เล่มไหม").plan, Plan::Matches(true));
}

#[test]
fn compatible_reports_and_non_assertions_preserve_usable_counts() {
    let e = Engine::default();
    for (input, status) in [
        ("ผมไม่มีหมา4ตัว", Understood),
        ("ผมมีสุนัข", Understood),
        ("ผมไม่มีหมา2ตัวไหม", Understood),
        ("ผมไม่มีหมา2ตัวนะคะ", Ambiguous),
        ("ผมซอร์กไม่มีหมา2ตัว", Partial),
        ("ถ้าผมไม่มีหมา2ตัว", Understood),
        ("ผมอยากไม่มีหมา2ตัว", Understood),
        ("ผมอาจไม่มีหมา2ตัว", Understood),
        ("พรุ่งนี้ผมไม่มีหมา2ตัว", Understood),
        ("เมื่อวานผมไม่มีหมา2ตัว", Understood),
        ("วันนี้ผมไม่มีหมา2ตัว", Understood),
        ("ผมไม่มีหมา2เล่ม", Unsupported),
        ("ผมไม่มีหมา2ตัว", Incomplete),
    ] {
        let mut s = Session::default();
        e.turn(&mut s, "ผมมีหมา2ตัว");
        let t = if status == Incomplete {
            Engine::default().with_budget(1).turn(&mut s, input)
        } else {
            e.turn(&mut s, input)
        };
        assert_eq!(t.status, status, "{input}");
        assert_eq!((t.revision_before, t.revision_after), (1, 1), "{input}");
        assert_eq!(e.turn(&mut s, "ผมมีหมากี่ตัว").plan, Plan::Recall(2));
    }
}

#[test]
fn disputes_follow_resolved_roles_across_resources_and_sessions() {
    let e = Engine::with_resources(include_str!("transfer.txt")).unwrap();
    let mut a = Session::default();
    let mut b = Session::default();
    for s in [&mut a, &mut b] {
        e.turn(s, "สมชายมีมอไซค์8คัน");
        e.turn(s, "นิดมีปากกา2ด้าม");
        e.turn(s, "นิดมีจักรยานยนต์๘คัน");
    }
    let d = e.turn(&mut a, "เขาไม่มีมอเตอร์ไซค์8คันตอนนี้");
    let c = d.chosen.unwrap();
    assert_eq!(c.scope, [Temporal(Time::Present), Negate]);
    assert_eq!((c.focus_turn, c.fact_turn), (Some(3), Some(3)));
    assert_eq!(e.turn(&mut a, "นิดมีมอไซค์กี่คัน").plan, Plan::Unknown);
    assert_eq!(e.turn(&mut a, "สมชายมีมอไซค์กี่คัน").plan, Plan::Recall(8));
    assert_eq!(e.turn(&mut a, "นิดมีปากกากี่ด้าม").plan, Plan::Recall(2));
    assert_eq!(e.turn(&mut b, "นิดมีมอไซค์กี่คัน").plan, Plan::Recall(8));
    assert_eq!((a.revision(), b.revision()), (4, 3));
    a.reset();
    assert!(a.fact("nid", "motorbike").is_none());
    assert_eq!(a.revision(), 0);
}

#[test]
fn dispute_evidence_is_stable_and_only_exact_reports_restore_use() {
    use thai_rule_based_rv::{Conflict, CountStatus::*};
    let e = Engine::default();
    for (seed, conflict, reason) in [
        ("ผมไม่มีแมว", "ผมมีแมว", Conflict::Exists),
        ("ผมมีแมว2ตัว", "ผมไม่มีแมว2ตัว", Conflict::Denied(2)),
    ] {
        let mut s = Session::default();
        e.turn(&mut s, seed);
        let d = e.turn(&mut s, conflict);
        let status = Disputed { turn: 2, reason };
        assert_eq!(
            (d.count_before, d.count_after),
            (Some(Usable), Some(status))
        );
        assert!(d.response.contains("ยังไม่ชัดเจน"));
        assert!(d.rules.contains(&"memory.disputed"));
        assert_eq!(e.turn(&mut s, "ผมมีแมว").count_after, Some(status));
        let f = s.fact("speaker", "cat").unwrap();
        assert_eq!((f.turn, f.status, f.usable_count()), (1, status, None));
        let q = e.turn(&mut s, "ผมมีแมวกี่ตัว");
        assert_eq!(
            (q.count_before, q.count_after),
            (Some(status), Some(status))
        );
        assert_eq!(q.chosen.unwrap().fact_turn, None);
        let r = e.turn(&mut s, "ผมไม่มีแมว");
        assert_eq!(r.count_after, Some(Usable));
        assert_eq!(s.fact("speaker", "cat").unwrap().usable_count(), Some(0));
        assert_eq!(s.revision(), 3);
    }
}

#[test]
fn only_present_assertions_can_challenge_absence() {
    use thai_rule_based_rv::CountStatus::Usable;
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "สมชายไม่มีปากกา");
    for input in [
        "สมชายมีปากกาไหม",
        "สมชายมีปากกานะคะ",
        "สมชายอยากมีปากกา",
        "ถ้าสมชายมีปากกา",
        "เมื่อวานสมชายมีปากกา",
        "พรุ่งนี้สมชายมีปากกา",
        "สมชายมีปากกาซอร์ก",
        "สมชายไม่มีปากกา1ด้าม",
    ] {
        let r = e.turn(&mut s, input);
        assert_eq!(r.revision_after, 1, "{input}");
        let q = e.turn(&mut s, "สมชายมีปากกากี่ด้าม");
        assert_eq!(q.plan, Plan::Recall(0));
        assert_eq!(q.count_after, Some(Usable));
    }
    e.turn(&mut s, "สมชายมีปากกา");
    let past = e.turn(&mut s, "เมื่อวานสมชายมีปากกากี่ด้าม");
    assert_eq!(past.plan, Plan::Unknown);
    assert!(!past.response.contains("ปัจจุบัน"));
    assert_eq!(s.revision(), 2);
}

#[test]
fn dispute_changes_only_selected_history_and_restores_exact_count() {
    use thai_rule_based_rv::{
        Clarification, Conflict, CountStatus, Entity, Key, Reference, Value, Verdict,
    };
    let e = Engine::default();
    for short in [false, true] {
        let mut s = Session::default();
        e.turn(&mut s, "ผมมีแมวสองตัว");
        e.turn(&mut s, "มาลีมีแมวสองตัว");
        let original = s.fact("speaker", "cat").unwrap().clone();
        let malee = s.fact("malee", "cat").unwrap().clone();
        let t = e.turn(&mut s, "ผมไม่มีแมวสองตัว");
        assert_eq!((t.status, t.plan), (Understood, Plan::Dispute));
        assert_eq!((t.revision_before, t.revision_after), (2, 3));
        assert!(t.focus_after.is_none() && t.topic_after.is_none());
        let c = t.chosen.unwrap();
        assert_eq!(
            (c.act, c.scope, c.fact_turn),
            (Act::Assert, vec![Negate], Some(1))
        );
        let p = s.pending().unwrap();
        assert_eq!(
            (&p.kind, p.created, p.revision),
            (&Clarification::DisputedCount, 3, 3)
        );
        let mut suspended = original.clone();
        suspended.status = CountStatus::Disputed {
            turn: 3,
            reason: Conflict::Denied(2),
        };
        assert_eq!(
            (t.count_before, t.count_after),
            (Some(CountStatus::Usable), Some(suspended.status))
        );
        let snapshot = |s: &Session, owner: Entity| {
            let (_, v) = s
                .memory()
                .find(|(k, _)| matches!(k,Key::Count(r) if r.owner==owner && r.item=="cat"))
                .unwrap();
            (v.current.clone(), v.previous.clone())
        };
        let other = Entity::Person("malee".into());
        assert_eq!(
            snapshot(&s, other.clone()),
            (Value::Count(malee.clone()), None)
        );
        assert_eq!(
            snapshot(&s, Entity::Speaker),
            (
                Value::Count(suspended.clone()),
                Some(Value::Count(original))
            )
        );
        assert_eq!(s.fact("speaker", "cat").unwrap().usable_count(), None);
        if !short {
            let sum = e.turn(&mut s, "ผมมีสัตว์รวมกี่ตัว");
            assert_eq!(sum.plan, Plan::Reasoned(Verdict::Unknown));
            assert_eq!(sum.reasoning.unwrap().total, None);
            assert_eq!(e.turn(&mut s, "ผมมีแมวกี่ตัว").plan, Plan::Unknown);
            assert_eq!(e.turn(&mut s, "มาลีมีแมวกี่ตัว").plan, Plan::Recall(2));
        }
        let restored = e.turn(
            &mut s,
            if short {
                "สามตัว"
            } else {
                "ผมมีแมวสามตัว"
            },
        );
        assert_eq!(restored.plan, Plan::Recorded(3));
        assert_eq!(
            restored.chosen.unwrap().reference,
            if short {
                Reference::Answer
            } else {
                Reference::Explicit
            }
        );
        assert_eq!((restored.revision_before, restored.revision_after), (3, 4));
        assert_eq!(restored.count_before, Some(suspended.status));
        assert_eq!(restored.count_after, Some(CountStatus::Usable));
        assert_eq!(restored.focus_after.unwrap().owner, Entity::Speaker);
        assert!(s.pending().is_none());
        let current = s.fact("speaker", "cat").unwrap().clone();
        assert_eq!(current.usable_count(), Some(3));
        let before = (Value::Count(current), Some(Value::Count(suspended)));
        assert_eq!(snapshot(&s, Entity::Speaker), before);
        let compatible = e.turn(&mut s, "ผมไม่มีแมวสองตัว");
        assert_eq!(compatible.plan, Plan::Describe);
        assert_eq!(
            (compatible.revision_before, compatible.revision_after),
            (4, 4)
        );
        assert!(compatible.focus_after.is_none() && s.pending().is_none());
        assert_eq!(snapshot(&s, Entity::Speaker), before);
        assert_eq!(snapshot(&s, other), (Value::Count(malee), None));
    }
}

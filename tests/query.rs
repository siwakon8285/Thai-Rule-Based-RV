use thai_rule_based_rv::*;

fn snapshot(s: &Session) -> Vec<(Key, Value, Option<Value>)> {
    s.memory()
        .map(|(k, v)| (k.clone(), v.current.clone(), v.previous.clone()))
        .collect()
}
fn read(e: &Engine, s: &mut Session, raw: &str, plan: Plan) -> Turn {
    let before = snapshot(s);
    let t = e.turn(s, raw);
    assert_eq!(t.plan, plan, "{raw} {}", t.response);
    assert_eq!(t.status, Status::Understood);
    assert_eq!(snapshot(s), before);
    assert_eq!(t.revision_before, t.revision_after);
    assert_eq!(t.context_before + 1, t.context_after);
    assert!(t.focus_after.is_none() && s.pending().is_none());
    let c = t.chosen.as_ref().unwrap();
    assert!(matches!(c.act, Act::AskInfo | Act::AskWhether));
    for &i in &c.edges {
        let edge = &t.evidence[i];
        assert_eq!(&raw[edge.span.clone()], edge.surface);
    }
    t
}

#[test]
fn identity_question_separates_recall_from_report_version() {
    let e = Engine::default();
    let mut s = Session::default();
    for (q, p) in [
        ("จำชื่อผมได้ไหม", Plan::Unknown),
        ("ชื่อเก่าผมชื่ออะไร", Plan::NoPreviousName),
    ] {
        read(&e, &mut s, q, p);
    }
    s.reset();
    for raw in ["ผมชื่อ«ต้น»", "ผมชื่อ«ดิน»", "มาลีชื่อ«ฟ้า»"]
    {
        assert_eq!(e.turn(&mut s, raw).plan, Plan::Named);
    }
    for (q, name) in [("จำชื่อผมได้ไหม", "ดิน"), ("จำชื่อของมาลีได้ไหมครับ", "ฟ้า")]
    {
        let t = read(&e, &mut s, q, Plan::Retrieved);
        assert_eq!(t.chosen.unwrap().act, Act::AskWhether);
        assert_eq!(t.query.unwrap().role, Role::Confirmation);
        assert!(t.response.contains(name) && t.response.contains("จำ"));
    }
    for q in [
        "ชื่อเก่าผมชื่ออะไร",
        "ชื่อก่อนหน้าผมชื่ออะไร",
        "ชื่อเดิมของผมคืออะไร",
        "ฉันชื่อเก่าอะไร",
    ] {
        let t = read(&e, &mut s, q, Plan::PreviousName);
        assert!(matches!(
            t.chosen.unwrap().frame,
            Frame::Identity { former: true, .. }
        ));
        assert!(t.query.as_ref().unwrap().previous);
        assert_eq!(t.reports[0].1.turn, 1);
        assert!(t.response.contains("ต้น") && !t.response.contains("ดิน"));
    }
    read(&e, &mut s, "ชื่อของมาลีคืออะไร", Plan::Retrieved);
    read(&e, &mut s, "ชื่อก่อนหน้ามาลีชื่ออะไร", Plan::NoPreviousName);
}

#[test]
fn denial_and_history_never_invent_a_distinct_name() {
    let e = Engine::default();
    let mut s = Session::default();
    for raw in ["ผมชื่อ«ภู»", "ผมชื่อ«ฟ้า»", "ผมไม่ได้ชื่อ«ฟ้า»"]
    {
        e.turn(&mut s, raw);
    }
    read(&e, &mut s, "จำชื่อผมได้ไหม", Plan::NameUncertain);
    let old = read(&e, &mut s, "ชื่อเก่าผมชื่ออะไร", Plan::PreviousName);
    assert_eq!(old.reports[0].1.status, UseStatus::Usable);
    assert_eq!(old.contrasts[0].1.status, UseStatus::Disputed(3));
    assert!(
        old.response.contains("เคยบอก")
            && !old.response.contains("ภู")
            && old.response.contains("ยืนยัน")
    );
    e.turn(&mut s, "ผมชื่อ«ดิน»");
    let old = read(
        &e,
        &mut s,
        "ชื่อก่อนหน้าของผมคืออะไร",
        Plan::PreviousNameDisputed,
    );
    assert!(old.response.contains("ปฏิเสธ") && !old.response.contains("ดิน"));
    assert!(
        read(&e, &mut s, "จำชื่อผมได้ไหม", Plan::Retrieved)
            .response
            .contains("ดิน")
    );
}

#[test]
fn state_contrasts_preserve_time_degree_and_polarity() {
    let e = Engine::default();
    let mut s = Session::default();
    for raw in [
        "ผมเหนื่อย",
        "มาลีเหนื่อยมาก",
        "สมชายไม่เหนื่อย",
        "เมื่อวานสมชายเหนื่อย",
        "วันนี้ผมเหนื่อยนิดหน่อย",
    ] {
        let t = e.turn(&mut s, raw);
        assert_eq!(t.revision_after, t.revision_before + 1, "{raw}");
    }
    for (q, n, yes, no) in [
        ("ใครเหนื่อยครับ", 2, "มาลี", "สมชาย"),
        ("ใครเหนื่อยบ้าง", 2, "คุณ", "สมชาย"),
        ("ใครไม่เหนื่อย", 1, "สมชาย", "มาลี"),
        ("ใครเหนื่อยมากบ้าง", 1, "มาลี", "สมชาย"),
        ("เมื่อวานใครเหนื่อย", 1, "สมชาย", "มาลี"),
        ("ใครเหนื่อยนิดหน่อยวันนี้", 1, "นิดหน่อย", "มาลี"),
    ] {
        let t = read(&e, &mut s, q, Plan::Retrieved);
        assert_eq!(t.reports.len(), n);
        assert!(t.reports.iter().all(|(_, r)| {
            r.status == UseStatus::Historical && r.source == Source::UserReported
        }));
        assert!(
            t.response.contains(yes)
                && !t.response.contains(no)
                && t.response.contains("เคยบอก")
                && t.response.contains("ยืนยัน"),
            "{}",
            t.response
        );
    }
    e.turn(&mut s, "ผมไม่เหนื่อย");
    assert_eq!(
        read(&e, &mut s, "ใครเหนื่อย", Plan::Retrieved).reports.len(),
        1
    );
    read(&e, &mut s, "ใครง่วง", Plan::Unknown);
}

#[test]
fn shared_roles_transfer_and_ignore_insertion_order() {
    let e = Engine::with_resources("นภา owner napa -\nสดชื่น state fresh -\nโกโก้ object cocoa drink")
        .unwrap();
    let mut expected = None;
    for reverse in [false, true] {
        let mut s = Session::default();
        let mut rows = [
            "นภาสดชื่น",
            "มาลีสดชื่น",
            "นภาชอบโกโก้",
            "มาลีชอบโกโก้",
            "นภาชอบชา",
            "สมชายไม่ชอบโกโก้",
        ];
        if reverse {
            rows.reverse();
        }
        for raw in rows {
            let t = e.turn(&mut s, raw);
            assert_eq!(t.revision_after, t.revision_before + 1, "{raw}");
        }
        let mut answers = vec![];
        for q in ["ใครสดชื่นบ้าง", "ใครชอบโกโก้บ้าง"]
        {
            let t = read(&e, &mut s, q, Plan::Retrieved);
            assert_eq!(t.reports.len(), 2);
            assert!(
                t.response.contains("นภา")
                    && t.response.contains("มาลี")
                    && !t.response.contains("สมชาย")
            );
            answers.push(t.response);
        }
        if let Some(prev) = expected {
            assert_eq!(answers, prev);
        }
        expected = Some(answers);
        let items = read(&e, &mut s, "นภาชอบอะไร", Plan::Retrieved);
        assert_eq!(items.reports.len(), 2);
        e.turn(&mut s, "นภาไม่ชอบโกโก้");
        assert_eq!(
            read(&e, &mut s, "ใครชอบโกโก้", Plan::Retrieved)
                .reports
                .len(),
            1
        );
        assert_eq!(
            read(&e, &mut s, "ใครไม่ชอบโกโก้", Plan::Retrieved)
                .reports
                .len(),
            2
        );
        let one = read(&e, &mut s, "นภาชอบอะไรบ้าง", Plan::Retrieved);
        assert!(one.response.contains("ชา") && !one.response.contains("โกโก้"));
    }
}

#[test]
fn incomplete_list_never_exposes_a_prefix_or_correction() {
    let e = Engine::default();
    let mut s = Session::default();
    for raw in ["ผมเหนื่อย", "มาลีเหนื่อย", "ผมมีแมวสองตัว"]
    {
        e.turn(&mut s, raw);
    }
    let before = snapshot(&s);
    let raw = "ใครเหนื่อยบ้าง";
    let full = read(&e, &mut s, raw, Plan::Retrieved);
    assert_eq!(full.memory_steps, 4);
    let t = e.clone().with_memory_limits(3, 256).turn(&mut s, raw);
    assert_eq!((t.status, t.plan), (Status::Incomplete, Plan::Retry));
    assert!(t.chosen.is_none() && t.reports.is_empty() && !t.response.contains("มาลี"));
    assert_eq!(e.turn(&mut s, "แก้เป็นสามตัว").plan, Plan::Clarify);
    assert_eq!(snapshot(&s), before);
}

#[test]
fn empty_session_past_and_reset_do_not_imply_a_negative() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "เมื่อวานผมเหนื่อย");
    e.turn(&mut s, "ผมชอบกาแฟ");
    for q in ["ตอนนี้ใครเหนื่อย", "ใครไม่เหนื่อย", "ใครไม่ชอบกาแฟ"]
    {
        let t = read(&e, &mut s, q, Plan::Unknown);
        assert!(t.reports.is_empty() && t.response.contains("ข้อมูล"));
    }
    read(&e, &mut Session::default(), "ใครชอบกาแฟ", Plan::Unknown);
    read(&e, &mut s, "ใครชอบกาแฟ", Plan::Retrieved);
    s.reset();
    read(&e, &mut s, "ใครชอบกาแฟ", Plan::Unknown);
}

#[test]
fn one_projection_per_role_with_constraint_and_source() {
    let e = Engine::default();
    let mut s = Session::default();
    for raw in [
        "เมื่อวานมาลีไม่เหนื่อยมาก",
        "ผมชอบกาแฟ",
        "มาลีไม่ชอบกาแฟ",
        "มาลีชอบชา",
    ] {
        e.turn(&mut s, raw);
    }
    let t = read(&e, &mut s, "เมื่อวานใครไม่เหนื่อยมากบ้าง", Plan::Retrieved);
    let c = t.chosen.unwrap();
    assert_eq!(c.frame, Frame::People(Predicate::State("tired".into())));
    assert_eq!(c.fact_turn, Some(1));
    assert_eq!(
        c.scope,
        [
            Operator::Temporal(Time::Past),
            Operator::Negate,
            Operator::Intensity(Degree::High)
        ]
    );
    assert!(
        c.anchors
            .iter()
            .any(|a| a.role == Role::Experiencer && t.evidence[a.edge].class == Class::Who)
    );
    let q = t.query.unwrap();
    assert_eq!(
        (q.role, q.entity, q.time, q.positive, q.degree, q.list),
        (
            Role::Experiencer,
            None,
            Time::Past,
            Some(false),
            Some(Degree::High),
            true
        )
    );
    read(&e, &mut s, "เมื่อวานใครไม่เหนื่อย", Plan::Unknown);
    let t = read(&e, &mut s, "ใครชอบกาแฟ", Plan::Retrieved);
    let q = t.query.unwrap();
    assert_eq!(q.role, Role::Actor);
    assert_eq!(
        q.predicate,
        QueryPredicate::Bound(Predicate::Preference(Some(Content::Item("coffee".into()))))
    );
    assert_eq!(t.reports[0].1.turn, 2);
    assert_eq!(t.contrasts[0].1.turn, 3);
    let items = read(&e, &mut s, "มาลีชอบอะไรบ้าง", Plan::Retrieved);
    let q = items.query.unwrap();
    assert_eq!(
        (q.role, q.entity, q.predicate),
        (
            Role::Argument,
            Some(Entity::Person("malee".into())),
            QueryPredicate::Bound(Predicate::Preference(None))
        )
    );
    assert_eq!(items.reports[0].1.turn, 4);
    assert_eq!(items.contrasts[0].1.turn, 3);
}

#[test]
fn duplicate_labels_do_not_collapse_people_or_resolve_a_pronoun() {
    let e = Engine::default();
    let mut s = Session::default();
    for raw in [
        "เพื่อนผมชื่อ«ผา»",
        "เขาชอบชา",
        "ผมมีแมวสองตัว",
        "เพื่อนผมชื่อ«ผา»",
        "เขาชอบชา",
    ] {
        e.turn(&mut s, raw);
    }
    let t = read(&e, &mut s, "ใครชอบชาบ้าง", Plan::Retrieved);
    assert_eq!(t.reports.len(), 2);
    assert_ne!(t.reports[0].0, t.reports[1].0);
    assert_eq!(t.response.matches("เพื่อน").count(), 2);
    assert!(t.topic_after.is_none());
    let ambiguous = e.turn(&mut s, "เพื่อนผมชื่ออะไร");
    assert_eq!(ambiguous.status, Status::Ambiguous);
    assert!(ambiguous.chosen.is_none() && ambiguous.reports.is_empty());
    assert_eq!(s.revision(), 5);
}

#[test]
fn competing_concepts_and_unbound_words_cannot_choose_a_report() {
    for (extra, raw) in [
        ("เหนื่อย state other -", "ใครเหนื่อยบ้าง"),
        ("ชา object another drink", "ใครชอบชา"),
    ] {
        let e = Engine::with_resources(extra).unwrap();
        let mut s = Session::default();
        Engine::default().turn(&mut s, "ผมเหนื่อย");
        Engine::default().turn(&mut s, "ผมชอบชา");
        let t = e.turn(&mut s, raw);
        assert_eq!((t.status, t.candidates.len()), (Status::Ambiguous, 2));
        assert!(t.chosen.is_none() && t.query.is_none() && t.reports.is_empty());
        for bad in [
            "ใคร",
            "อะไร",
            "ใครเหนื่อยไหม",
            "ใครชอบ",
            "ใครเหนื่อยซอร์ก",
            "จำชื่อผม",
            "ใครชอบถ้าชา",
        ] {
            let t = e.turn(&mut s, bad);
            assert!(
                t.query.is_none() && t.reports.is_empty() && t.focus_after.is_none(),
                "{bad}"
            );
            assert_eq!(s.revision(), 2);
        }
    }
}

#[test]
fn results_grow_only_for_matching_people_and_periods() {
    let e = Engine::default();
    let mut s = Session::default();
    for (raw, n, opposite) in [
        ("ผมชอบกาแฟ", 1, 0),
        ("มาลีชอบกาแฟ", 2, 0),
        ("สมชายไม่ชอบกาแฟ", 2, 1),
        ("เมื่อวานสมชายชอบกาแฟ", 2, 1),
        ("มาลีชอบกาแฟ", 2, 1),
        ("ผมไม่ชอบกาแฟ", 1, 2),
    ] {
        e.turn(&mut s, raw);
        let t = read(&e, &mut s, "ใครชอบกาแฟบ้าง", Plan::Retrieved);
        assert_eq!((t.reports.len(), t.contrasts.len()), (n, opposite));
    }
    for q in ["เมื่อวานใครชอบกาแฟ", "เมื่อวานสมชายชอบอะไร"]
    {
        let t = read(&e, &mut s, q, Plan::Retrieved);
        assert_eq!(t.reports.len(), 1);
        assert!(t.response.contains("สมชาย") && t.response.contains("อดีต"));
    }
    let missing = read(&e, &mut s, "ใครชอบชา", Plan::Unknown);
    assert!(missing.contrasts.is_empty());
    let opposite = read(&e, &mut s, "ผมชอบอะไร", Plan::Unknown);
    assert_eq!(opposite.contrasts.len(), 1);
    assert_ne!(missing.response, opposite.response);
}

#[test]
fn full_capacity_exact_budget_and_last_key() {
    let e = Engine::default();
    for n in [1, 64, 255, 256] {
        let mut s = Session::default();
        for i in 0..n {
            e.turn(&mut s, &format!("ผมชอบ«x{i}»"));
        }
        assert_eq!(s.memory().count(), n);
        for raw in ["ใครชอบ«x0»", "ผมชอบอะไรบ้าง"] {
            let full = read(
                &e.clone().with_memory_limits(n + 1, 256),
                &mut s,
                raw,
                Plan::Retrieved,
            );
            assert_eq!(full.memory_steps, n + 1);
            assert_eq!(
                full.reports.len(),
                if raw.starts_with("ใคร") { 1 } else { n }
            );
            let t = e.clone().with_memory_limits(n, 256).turn(&mut s, raw);
            assert_eq!(t.status, Status::Incomplete);
            assert!(
                t.reports.is_empty()
                    && t.contrasts.is_empty()
                    && t.query.is_none()
                    && t.chosen.is_none()
            );
            assert_eq!(t.plan, Plan::Retry);
            assert_eq!(t.revision_after, n as u64);
        }
    }
}

#[test]
fn preference_content_preserves_activity_and_its_argument() {
    let e = Engine::default();
    let mut s = Session::default();
    for raw in [
        "ผมชอบอ่านหนังสือ",
        "มาลีชอบอ่านนิยาย",
        "สมชายชอบวิ่ง",
        "ผมชอบไปทะเล",
        "ผมชอบหนังสือ",
    ] {
        let t = e.turn(&mut s, raw);
        assert_eq!(t.revision_after, t.revision_before + 1, "{raw}");
    }
    for (q, turn) in [
        ("ใครชอบอ่านหนังสือ", 1),
        ("ใครชอบอ่านนิยายบ้าง", 2),
        ("ใครชอบวิ่ง", 3),
        ("ใครชอบไปทะเล", 4),
        ("ใครชอบหนังสือ", 5),
    ] {
        let t = read(&e, &mut s, q, Plan::Retrieved);
        assert_eq!(t.reports.len(), 1);
        assert_eq!(t.reports[0].1.turn, turn);
    }
    let activities = read(&e, &mut s, "ผมชอบทำอะไร", Plan::Retrieved);
    assert_eq!(activities.reports.len(), 2);
    let bad = e.turn(&mut s, "ใครชอบอ่านกาแฟ");
    assert!(bad.query.is_none() && bad.reports.is_empty());
    assert_eq!(s.revision(), 5);
}

#[test]
fn query_and_name_compete_without_authorizing_a_write() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "ผมชื่อ«ใครเหนื่อย»");
    e.turn(&mut s, "วันนี้เหนื่อยมากเลยอะ");
    let t = e.turn(&mut s, "ใครเหนื่อย");
    assert_eq!(t.status, Status::Ambiguous);
    assert!(
        t.candidates
            .iter()
            .any(|c| matches!(c.frame, Frame::People(_)))
    );
    assert!(
        t.candidates
            .iter()
            .any(|c| c.reference == Reference::Answer)
    );
    assert!(t.chosen.is_none() && t.reports.is_empty() && t.pending.is_none());
    assert_eq!(s.revision(), 1);
    s.reset();
    e.turn(&mut s, "ผมชื่อผา");
    read(&e, &mut s, "ใครเหนื่อยบ้าง", Plan::Unknown);
    assert_eq!(e.turn(&mut s, "ใช่ครับ").revision_after, 0);
}

#[test]
fn grounding_refer_owner_uses_only_delivered_experiencer() {
    let e = Engine::default();
    for delivered in [true, false] {
        let mut s = Session::default();
        let result = e.turn_with_output(
            &mut s,
            "วันนี้เหนื่อยมากเลยอะ",
            |_| delivered.then_some(()).ok_or(()),
        );
        assert_eq!(result.is_ok(), delivered);
        let t = e.turn(&mut s, "หมายถึงมาลีครับ");
        assert_eq!(t.revision_after, u64::from(delivered));
        if delivered {
            let c = t.chosen.unwrap();
            assert_eq!((c.reference, c.focus_turn), (Reference::Answer, Some(1)));
            assert!(
                matches!(c.frame,Frame::State{experiencer:Entity::Person(ref id),..} if id=="malee")
            );
            assert!(t.identity_readings.iter().any(|r| r.authorized));
            assert_eq!(
                read(&e, &mut s, "วันนี้ใครเหนื่อยมาก", Plan::Retrieved).reports[0]
                    .1
                    .turn,
                2
            );
        } else {
            assert!(t.chosen.is_none());
        }
    }
}

#[test]
fn grounding_session_name_query_and_scope() {
    let e = Engine::default();
    for name in ["กานต์", "หยกครับ"] {
        let mut s = Session::default();
        e.turn(&mut s, &format!("เพื่อนผมชื่อ«{name}»"));
        e.turn(&mut s, "เขาชอบชา");
        e.turn(&mut s, "ผมไม่ชอบชา");
        for actor in [name.to_string(), format!("«{name}»")] {
            let q = read(&e, &mut s, &format!("{actor}ชอบอะไรครับ"), Plan::Retrieved);
            assert_eq!(
                q.query.unwrap().entity,
                Some(Entity::Related("friend".into(), 1))
            );
            assert_eq!(q.reports[0].1.turn, 2);
            assert!(q.response.contains("ชา") && q.contrasts.is_empty());
            assert_eq!(q.chosen.unwrap().anchors[0].role, Role::Actor);
        }
        let t = e.turn(&mut s, &format!("«{name}»ไม่เหนื่อยมาก"));
        assert_eq!(t.revision_after, 4);
        assert_eq!(t.chosen.unwrap().anchors[0].role, Role::Experiencer);
        let q = read(&e, &mut s, "เขาไม่เหนื่อยมากไหม", Plan::Historical);
        assert_eq!(q.chosen.unwrap().fact_turn, Some(6));
        assert_eq!(
            read(&e, &mut s, "เขาไม่เหนื่อยไหม", Plan::Unknown)
                .chosen
                .unwrap()
                .fact_turn,
            None
        );
    }
}

#[test]
fn grounding_lexical_name_cannot_bypass_competition() {
    let e = Engine::default();
    for raw in ["มาลีชอบชา", "«มาลี»ชอบอะไร", "มาลีเหนื่อยไหม"]
    {
        let mut s = Session::default();
        e.turn(&mut s, "เพื่อนผมชื่อ«มาลี»");
        let before = snapshot(&s);
        let t = e.turn(&mut s, raw);
        assert_eq!(t.status, Status::Ambiguous, "{raw}");
        assert!(t.chosen.is_none() && t.focus_after.is_none() && t.query.is_none());
        assert_eq!(snapshot(&s), before);
        assert!(
            t.identity_readings
                .iter()
                .any(|r| matches!(r.person, Entity::Related(_, 1)))
        );
        assert!(
            t.identity_readings
                .iter()
                .any(|r| r.person == Entity::Person("malee".into()))
        );
    }
}

#[test]
fn grounding_context_read_does_not_grant_report() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "มาลีเหนื่อย");
    let q = read(&e, &mut s, "เขาเหนื่อยไหม", Plan::Historical);
    let c = q.chosen.unwrap();
    assert_eq!(
        (c.focus_turn, c.fact_turn, c.reference),
        (Some(1), Some(1), Reference::ThirdPerson)
    );
    assert_eq!(e.turn(&mut s, "เขาชอบกาแฟ").revision_after, 1);
    e.turn(&mut s, "มาลีชอบชา");
    e.turn(&mut s, "สมชายเหนื่อย");
    let t = e.turn(&mut s, "เขาชอบอะไร");
    assert_eq!(t.status, Status::Ambiguous);
    assert!(t.reports.is_empty());
}

#[test]
fn grounding_name_collision_blocks_owner_and_pending() {
    let e = Engine::default();
    for raw in ["มาลีชอบ", "มาลีมีแมวสองตัว", "มาลีมีแมวกี่ตัว", "มาลีมีสัตว์รวมกี่ตัว"]
    {
        let mut s = Session::default();
        e.turn(&mut s, "มาลีมีแมวสามตัว");
        e.turn(&mut s, "เพื่อนผมชื่อ«มาลี»");
        let before = snapshot(&s);
        let t = e.turn(&mut s, raw);
        assert_eq!(t.status, Status::Ambiguous, "{raw}");
        assert!(
            t.chosen.is_none()
                && t.pending.is_none()
                && t.reasoning.is_none()
                && t.focus_after.is_none()
        );
        assert_eq!(snapshot(&s), before);
        assert_eq!(e.turn(&mut s, "แก้เป็นสี่ตัว").revision_after, 2);
    }
}

#[test]
fn grounding_disputed_and_replaced_names_are_local() {
    let e = Engine::default();
    let mut s = Session::default();
    for raw in ["มาลีชื่อ«มาลี»", "มาลีไม่ได้ชื่อ«มาลี»"]
    {
        e.turn(&mut s, raw);
    }
    for raw in ["มาลีชอบชา", "«มาลี»เหนื่อย"] {
        let t = e.turn(&mut s, raw);
        assert!(t.chosen.is_none() && t.revision_after == 2, "{raw}");
    }
    e.turn(&mut s, "ผมชื่อ«หยก»");
    e.turn(&mut s, "ผมชื่อ«กานต์»");
    for raw in ["หยกชอบชา", "«หยก»ชอบชา"] {
        assert!(e.turn(&mut s, raw).chosen.is_none());
    }
    assert_eq!(e.turn(&mut s, "กานต์ชอบชา").revision_after, 5);
    assert_eq!(
        read(&e, &mut s, "ผมชอบชาไหม", Plan::Matches(true))
            .chosen
            .unwrap()
            .fact_turn,
        Some(9)
    );
    for mut other in [Session::default(), {
        s.reset();
        s
    }] {
        assert!(e.turn(&mut other, "กานต์ชอบชา").chosen.is_none());
        assert_eq!(other.revision(), 0);
    }
}

#[test]
fn grounding_small_lattice_keeps_both_scopes_in_either_order() {
    // ทางอ่านสั้น นที + ไม่ + สดชื่น กับทางยาว นทีไม่ + สดชื่น
    let mut rows = [
        "นที owner river -",
        "สดชื่น state fresh -",
        "จ้า particle polite - colloquial",
        "โกโก้ object cocoa drink",
    ];
    for _ in 0..2 {
        let e = Engine::with_resources(&rows.join("\n")).unwrap();
        for reversed in [false, true] {
            let mut s = Session::default();
            let mut setup = ["เพื่อนผมชื่อ«นทีไม่»", "นทีชอบโกโก้"];
            if reversed {
                setup.reverse();
            }
            for raw in setup {
                e.turn(&mut s, raw);
            }
            let id = if reversed { 2 } else { 1 };
            let before = snapshot(&s);
            let t = e.turn(&mut s, "นทีไม่สดชื่นจ้า");
            assert_eq!(t.status, Status::Ambiguous);
            assert!(t.chosen.is_none() && t.focus_after.is_none());
            assert_eq!(snapshot(&s), before);
            assert_eq!(t.candidates.len(), 2);
            for (actor, ops) in [
                (Entity::Person("river".into()), vec![Operator::Negate]),
                (Entity::Related("friend".into(), id), vec![]),
            ] {
                let expected = Frame::State {
                    experiencer: actor,
                    condition: "fresh".into(),
                };
                assert!(t.candidates.iter().any(|c| c.frame == expected
                    && c.scope == ops
                    && c.ending.polite
                    && c.decision == Decision::RejectedAmbiguous));
            }
            let q = read(&e, &mut s, "นทีชอบอะไรจ้า", Plan::Retrieved);
            assert!(q.response.contains("โกโก้"));
            assert_eq!(
                q.query.unwrap().entity,
                Some(Entity::Person("river".into()))
            );
            assert_eq!(e.turn(&mut s, "«นทีไม่»สดชื่นจ้า").revision_after, 3);
            let q = read(&e, &mut s, "«นทีไม่»สดชื่นไหมจ้า", Plan::Historical);
            assert_eq!(
                q.query.unwrap().entity,
                Some(Entity::Related("friend".into(), id))
            );
            assert_eq!(q.reports[0].1.turn, 5);
        }
        rows.reverse();
    }
}

#[test]
fn grounding_role_collisions_require_evidence_in_position() {
    let e = Engine::default();
    for name in ["มี", "มาก", "ครับ", "หยกครับ", "ใช่", "คุณ", "เขา", "ไม่"]
    {
        let mut s = Session::default();
        e.turn(&mut s, &format!("เพื่อนผมชื่อ«{name}»"));
        let q = e.turn(&mut s, &format!("{name}เหนื่อยครับ"));
        if matches!(name, "ใช่" | "คุณ" | "เขา" | "ไม่") {
            assert!(q.chosen.is_none() && q.revision_after == 1, "{name}");
        } else {
            assert_eq!(q.revision_after, 2, "{name}");
            let c = q.chosen.unwrap();
            assert!(c.ending.polite);
            assert_eq!(q.evidence[c.edges[0]].surface, name);
        }
        let t = e.turn(&mut s, &format!("«{name}»ชอบชา"));
        assert!(matches!(
            t.chosen.unwrap().frame,
            Frame::Interest {
                actor: Entity::Related(_, 1),
                ..
            }
        ));
        assert_eq!(
            read(&e, &mut s, "เขาชอบชาไหม", Plan::Matches(true))
                .chosen
                .unwrap()
                .fact_turn,
            Some(3)
        );
    }
}

#[test]
fn grounding_exhaustion_never_uses_a_prefix() {
    let e = Engine::default();
    let setup = || {
        let mut s = Session::default();
        e.turn(&mut s, "เพื่อนผมชื่อ«หยก»");
        e.turn(&mut s, "น้องผมชื่อ«หยกไม่»");
        s
    };
    let raw = "หยกไม่เหนื่อย";
    let full = e.turn(&mut setup(), raw);
    assert_eq!(full.status, Status::Ambiguous);
    assert_eq!(full.candidates.len(), 2);
    for (limited, late) in [
        (e.clone().with_budget(1), false),
        (e.clone().with_budget(full.steps - 1), true),
        (
            e.clone().with_memory_limits(full.memory_steps - 1, 256),
            true,
        ),
        (
            e.clone().with_lexical_limits(full.scan_steps - 1, 512),
            false,
        ),
        (
            e.clone().with_lexical_limits(4096, full.evidence.len() - 1),
            false,
        ),
    ] {
        let mut s = setup();
        let before = snapshot(&s);
        let t = limited.turn(&mut s, raw);
        assert_eq!((t.status, t.plan), (Status::Incomplete, Plan::Retry));
        assert_eq!(!t.candidates.is_empty(), late);
        assert!(t.chosen.is_none() && t.pending.is_none() && t.focus_after.is_none());
        assert_eq!(snapshot(&s), before);
    }
}

#[test]
fn grounding_inventory_evidence_belongs_to_one_owner() {
    let e = Engine::default();
    for parent in [true, false] {
        let mut s = Session::default();
        e.turn(&mut s, "ผมมีแมว2ตัว");
        if parent {
            e.turn(&mut s, "มาลีมีสัตว์10ตัว");
        }
        e.turn(&mut s, "มาลีมีแมว6ตัว");
        if parent {
            e.turn(&mut s, "มาลีมีหมา5ตัว");
            let r = e.turn(&mut s, "มาลีมีสัตว์ทั้งหมดกี่ตัว").reasoning.unwrap();
            assert_eq!(r.verdict, Verdict::Conflict);
            assert!(r.trace.iter().any(|p| matches!(
                p,
                Proof::CountBound {
                    minimum: 11,
                    maximum: 10,
                    ..
                }
            )));
        }
        let dog = e.turn(&mut s, "มาลีมีหมา4ตัว");
        if parent {
            let direct = e.turn(&mut s, "มาลีมีสัตว์กี่ตัว");
            assert_eq!(direct.plan, Plan::Recall(10));
            assert_eq!(direct.chosen.unwrap().fact_turn, Some(2));
            assert!(direct.reasoning.is_none());
        }
        let before = snapshot(&s);
        let t = e.turn(&mut s, "มาลีมีสัตว์ทั้งหมดกี่ตัว");
        let r = t.reasoning.unwrap();
        let owner = Entity::Person("malee".into());
        assert_eq!(
            r.query,
            Inquiry::Inventory {
                owner: owner.clone(),
                category: Concept("animal".into()),
                unit: Some(Classifier("animal".into()))
            }
        );
        let mut turns = vec![];
        for proof in &r.trace {
            if let Proof::Report {
                roles,
                turn,
                source,
                count,
                ..
            } = proof
            {
                assert_eq!(roles.owner, owner);
                assert_eq!(*source, Source::UserReported);
                turns.push((*turn, *count));
            }
        }
        assert!(turns.contains(&(dog.context_after, Some(4))));
        assert_eq!(turns.len(), if parent { 3 } else { 2 });
        if parent {
            assert_eq!((r.verdict, r.total), (Verdict::Unknown, None));
            assert!(r.findings.is_empty() && r.limitations.join("").contains("ซ้อน"));
        } else {
            assert_eq!((r.verdict, r.total), (Verdict::Entailed, Some(10)));
            assert!(!r.findings.is_empty());
        }
        assert_eq!(snapshot(&s), before);
        let proof = e.turn(&mut s, "รู้ได้ไง");
        assert_eq!(
            proof.proof_source,
            Some((t.context_after, t.revision_after))
        );
        assert_eq!(proof.reasoning.unwrap().trace, r.trace);
    }
}

#[test]
fn grounding_topic_question_cannot_authorize_a_report() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "เพื่อนผมชื่อ«หยก»");
    e.turn(&mut s, "หยกชอบชา");
    let q = read(&e, &mut s, "หยกชอบอะไร", Plan::Retrieved);
    assert_eq!(q.chosen.unwrap().fact_turn, Some(2));
    let before = snapshot(&s);
    let t = e.turn(&mut s, "เขาชอบกาแฟ");
    assert_eq!(t.revision_after, 2);
    assert!(t.chosen.is_none() && t.focus_after.is_none());
    assert_eq!(snapshot(&s), before);
    assert_eq!(e.turn(&mut s, "หยกชอบกาแฟ").revision_after, 3);
    e.turn(&mut s, "ผมมีแมวสองตัว");
    let q = e.turn(&mut s, "เขาชอบอะไร");
    assert!(q.chosen.is_none() && q.focus_after.is_none());
    assert_eq!(
        read(&e, &mut s, "หยกชอบอะไร", Plan::Retrieved)
            .reports
            .len(),
        2
    );
}

#[test]
fn grounding_explicit_duplicate_does_not_choose_the_last_introduction() {
    let e = Engine::default();
    for first in ["ผม", "น้องผม", "เพื่อนผม"] {
        let mut s = Session::default();
        e.turn(&mut s, &format!("{first}ชื่อ«หยก»"));
        e.turn(&mut s, "เพื่อนผมชื่อ«หยก»");
        for raw in ["หยกเหนื่อย", "«หยก»ชอบชา", "หยกชอบอะไร", "«หยก»เหนื่อยไหม"]
        {
            let t = e.turn(&mut s, raw);
            assert_eq!((t.status, t.revision_after), (Status::Ambiguous, 2));
            assert!(t.chosen.is_none() && t.reports.is_empty() && t.focus_after.is_none());
            assert_eq!(t.identity_readings.len(), 2);
            assert_ne!(t.identity_readings[0].person, t.identity_readings[1].person);
        }
        assert_eq!(e.turn(&mut s, "ผมเหนื่อย").revision_after, 3);
    }
}

#[test]
fn grounding_previous_label_cannot_reenter_through_owner_edge() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "มาลีชื่อ«มาลี»");
    e.turn(&mut s, "มาลีชื่อ«หยก»");
    for raw in ["มาลีชอบชา", "«มาลี»เหนื่อยไหม"] {
        let t = e.turn(&mut s, raw);
        assert!(t.chosen.is_none() && t.revision_after == 2);
    }
    assert_eq!(e.turn(&mut s, "หยกชอบชา").revision_after, 3);
    let q = read(&e, &mut s, "«หยก»ชอบอะไร", Plan::Retrieved);
    assert_eq!(
        q.query.unwrap().entity,
        Some(Entity::Person("malee".into()))
    );
}

#[test]
fn grounding_unresolved_person_does_not_request_an_owner() {
    for raw in ["เขาเหนื่อยไหม", "เขาชอบอะไร", "เขาชอบชาไหม"]
    {
        let t = Engine::default().turn(&mut Session::default(), raw);
        assert!(t.chosen.is_none() && t.pending.is_none() && t.focus_after.is_none());
        assert!(t.response.contains("ใคร") && !t.response.contains("เจ้าของ"));
    }
}

#[test]
fn grounding_identity_sets_over_bounded_lattices() {
    // จำนวนชื่อสั้นและยาวกำหนดผลล่วงหน้า นทีจากคลังเป็นคนละคนกับเพื่อนทุกรอบ
    // ผู้กระทำหลายคนในขอบเดียวกันคัดค้านการเลือกได้โดยไม่ต้องสร้าง Candidate ต่อคน

    let mut rows = [
        "นที owner river -",
        "สดชื่น state fresh -",
        "จ้า particle polite - colloquial",
    ];
    let mut n = 0;
    for _ in 0..2 {
        let e = Engine::with_resources(&rows.join("\n")).unwrap();
        for reverse in [false, true] {
            for short in [0, 1, 2] {
                for long in [0, 1, 2] {
                    for ending in ["", "จ้า"] {
                        let mut s = Session::default();
                        let mut names = vec!["นที"; short];
                        names.extend(vec!["นทีไม่"; long]);
                        if reverse {
                            names.reverse();
                        }
                        for name in &names {
                            assert_eq!(
                                e.turn(&mut s, &format!("เพื่อนผมชื่อ«{name}»")).plan,
                                Plan::Named
                            );
                        }
                        let t = e.turn(&mut s, &format!("นทีไม่สดชื่น{ending}"));
                        let unique = short == 0 && long == 0;
                        assert_eq!(t.revision_after, (short + long) as u64 + u64::from(unique));
                        assert_eq!(
                            t.status,
                            if unique {
                                Status::Understood
                            } else {
                                Status::Ambiguous
                            }
                        );
                        assert_eq!(t.chosen.is_some(), unique);
                        assert!(t.focus_after.is_none() && t.pending.is_none());
                        let mut got: Vec<_> =
                            t.identity_readings.into_iter().map(|r| r.person).collect();
                        got.sort();
                        got.dedup();
                        let mut expected = vec![Entity::Person("river".into())];
                        for i in 1..=names.len() {
                            expected.push(Entity::Related("friend".into(), i as u64));
                        }
                        assert_eq!(got, expected);
                        assert_eq!(
                            t.candidates.len(),
                            usize::from(short == 0) + usize::from(long == 1)
                        );
                        for c in t.candidates {
                            assert_eq!(c.ending.polite, !ending.is_empty());
                            match c.frame {
                                Frame::State {
                                    experiencer: Entity::Person(id),
                                    ..
                                } => {
                                    assert_eq!(id, "river");
                                    assert_eq!(c.scope, [Operator::Negate]);
                                }
                                Frame::State {
                                    experiencer: Entity::Related(_, turn),
                                    ..
                                } => {
                                    assert_eq!(names[turn as usize - 1], "นทีไม่");
                                    assert!(c.scope.is_empty());
                                }
                                _ => panic!(),
                            }
                        }
                        n += 1;
                    }
                }
            }
        }
        rows.reverse();
    }
    assert_eq!(n, 72);
}

fn blocked_owner(e: &Engine, s: &mut Session, raw: &str, person: &str, friend: u64) -> Turn {
    let before = snapshot(s);
    let t = e.turn(s, raw);
    assert_eq!(
        (&t.status, &t.plan),
        (&Status::Ambiguous, &Plan::Clarify),
        "{raw} {}",
        t.response
    );
    assert!(t.chosen.is_none() && t.candidates.is_empty() && t.query.is_none());
    assert!(t.focus_after.is_none() && s.pending().is_none() && t.pending.is_none());
    assert!(t.reasoning.is_none() && t.proof_source.is_none() && t.mention_turn.is_none());
    assert!(t.reports.is_empty() && t.contrasts.is_empty());
    assert_eq!(t.revision_before, t.revision_after);
    assert_eq!(t.context_before + 1, t.context_after);
    assert_eq!(before, snapshot(s));
    assert!(t.response.contains("หลายคน") && !t.response.contains("บันทึกแล้ว"));
    assert!(t.issues.contains(&ReferenceIssue::CompetingActors));
    for id in [
        Entity::Person(person.into()),
        Entity::Related("friend".into(), friend),
    ] {
        assert!(
            t.identity_readings.iter().any(|r| r.person == id),
            "{raw} {id:?}"
        );
    }
    for r in &t.identity_readings {
        let w = &t.evidence[r.edge];
        assert_eq!(&raw[w.span.clone()], w.surface);
    }
    t
}

#[test]
fn authority_identity_report_never_replaces_a_namesake() {
    let e = Engine::default();
    for (setup, friend, report, query, id) in [
        (
            "สมชายชื่อ«ต้น»",
            "เพื่อนผมชื่อ«สมชาย»",
            "สมชายชื่อ«เมฆ»",
            "สมชายชื่ออะไร",
            "somchai",
        ),
        (
            "มาลีมีแมว3ตัว",
            "เพื่อนผมชื่อ«มาลี»",
            "มาลีชื่อ«พลอย»",
            "มาลีชื่ออะไร",
            "malee",
        ),
    ] {
        let mut s = Session::default();
        e.turn(&mut s, setup);
        e.turn(&mut s, friend);
        assert_eq!(s.revision(), 2);
        blocked_owner(&e, &mut s, report, id, 2);
        blocked_owner(&e, &mut s, query, id, 2);
        assert_eq!(s.revision(), 2);
    }
}

#[test]
fn authority_identity_acts_and_embedded_owners() {
    let e = Engine::default();
    let mut s = Session::default();
    for raw in ["มาลีชื่อ«ลิน»", "มาลีชื่อ«ฟ้า»", "เพื่อนผมชื่อ«มาลี»"]
    {
        e.turn(&mut s, raw);
    }
    for raw in [
        "จำชื่อของมาลีได้ไหม",
        "ชื่อก่อนหน้ามาลีชื่ออะไร",
        "ชื่อมาลีคืออะไร",
        "มาลีชื่ออะไร",
        "มาลีไม่ได้ชื่อ«ฟ้า»",
        "มาลีเปลี่ยนชื่อเป็น«รุ้ง»",
        "มาลีชื่อสมชาย",
    ] {
        blocked_owner(&e, &mut s, raw, "malee", 3);
    }
}

fn inventory_setup(e: &Engine, clash: bool) -> (Session, Turn) {
    let mut s = Session::default();
    e.turn(&mut s, "ผมมีแมว2ตัว");
    e.turn(&mut s, "มาลีมีแมว3ตัว");
    if clash {
        e.turn(&mut s, "เพื่อนผมชื่อ«มาลี»");
    }
    let proof = e.turn(&mut s, "ผมมีสัตว์รวมกี่ตัว");
    assert_eq!(proof.reasoning.as_ref().unwrap().total, Some(2));
    (s, proof)
}

#[test]
fn authority_follow_up_cannot_publish_a_namesakes_proof() {
    let e = Engine::default();
    for raw in ["แล้วของมาลีล่ะ", "มาลีมีสัตว์รวมกี่ตัว"]
    {
        for why in ["ทำไมถึงเป็นสอง", "ทำไมถึงเป็นสาม", "รู้ได้ไง"]
        {
            let (mut s, old) = inventory_setup(&e, true);
            let t = blocked_owner(&e, &mut s, raw, "malee", 3);
            assert_eq!(t.reason_work, ReasonWork::default());
            assert_eq!((t.revision_after, t.context_after), (3, 5));
            let proof = e.turn(&mut s, why);
            if why == "ทำไมถึงเป็นสอง" {
                assert_eq!(proof.proof_source, Some((4, 3)));
                assert_eq!(proof.reasoning.unwrap().trace, old.reasoning.unwrap().trace);
            } else {
                assert!(proof.reasoning.is_none() && proof.proof_source.is_none());
            }
        }
    }
}

#[test]
fn authority_event_and_pending_share_the_actor_check() {
    let e = Engine::default();
    for raw in [
        "มาลีอ่านนิยาย",
        "มาลีอ่าน",
        "มาลีไป",
        "มาลีชอบ",
        "มาลีชอบชา",
        "มาลีเหนื่อย",
        "เมื่อวานมาลีอ่านนิยาย",
    ] {
        let mut s = Session::default();
        e.turn(&mut s, "เพื่อนผมชื่อ«มาลี»");
        blocked_owner(&e, &mut s, raw, "malee", 1);
        assert_eq!(e.turn(&mut s, "นิยาย").revision_after, 1);
    }
}

#[test]
fn authority_target_answer_cannot_specify_a_namesake() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "เพื่อนผมชื่อ«มาลี»");
    assert_eq!(
        e.turn(&mut s, "แก้เป็นสามตัว").pending.unwrap().kind,
        Clarification::CountTarget
    );
    blocked_owner(&e, &mut s, "หมายถึงแมวของมาลี", "malee", 1);
}

#[test]
fn authority_unique_actor_preserves_name_slot_and_turns() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "เพื่อนผมชื่อ«สมชาย»");
    for (raw, expected) in [
        ("มาลีชื่อสมชาย", SlotBoundary::Lexical),
        ("มาลีเปลี่ยนชื่อเป็น«ฟ้า»", SlotBoundary::Delimited),
    ] {
        let t = e.turn(&mut s, raw);
        assert_eq!(t.plan, Plan::Named);
        let c = t.chosen.unwrap();
        assert_eq!(c.slot.unwrap().boundary, expected);
        assert_eq!(c.anchors[0].role, Role::Actor);
        assert_eq!(c.anchors.last().unwrap().role, Role::Argument);
        assert_eq!(t.identity_readings.len(), 1);
        let r = &t.identity_readings[0];
        assert!(r.authorized && r.person == Entity::Person("malee".into()));
        assert_eq!(t.evidence[r.edge].surface, "มาลี");
    }
    for (raw, plan, turn, name) in [
        ("จำชื่อของมาลีได้ไหม", Plan::Retrieved, 3, "ฟ้า"),
        ("ชื่อก่อนหน้ามาลีชื่ออะไร", Plan::PreviousName, 2, "สมชาย"),
    ] {
        let t = read(&e, &mut s, raw, plan);
        assert_eq!(t.chosen.unwrap().fact_turn, Some(turn));
        assert_eq!(
            t.query.unwrap().entity,
            Some(Entity::Person("malee".into()))
        );
        assert!(t.response.contains(name));
    }
    assert_eq!(e.turn(&mut s, "มาลีไม่ได้ชื่อ«ฟ้า»").plan, Plan::NameUncertain);
    let t = read(&e, &mut s, "มาลีชื่ออะไร", Plan::NameUncertain);
    assert_eq!(t.chosen.unwrap().fact_turn, None);
    assert_eq!(t.reports[0].1.status, UseStatus::Disputed(6));
    assert_eq!(
        e.turn(&mut s, "มาลีอ่าน").pending.unwrap().kind,
        Clarification::Object
    );
    assert_eq!(e.turn(&mut s, "นิยาย").revision_after, 5);
    read(&e, &mut s, "มาลีอ่านนิยายไหม", Plan::Matches(true));
}

#[test]
fn authority_unique_inventory_continuation_and_publication() {
    let e = Engine::default();
    for raw in ["แล้วของมาลีล่ะ", "มาลีมีสัตว์รวมกี่ตัว"]
    {
        let (mut s, _) = inventory_setup(&e, false);
        let before = snapshot(&s);
        let t = e.turn(&mut s, raw);
        assert_eq!(t.plan, Plan::Reasoned(Verdict::Entailed));
        let c = t.chosen.unwrap();
        assert_eq!(
            c.focus_turn,
            if raw.starts_with("แล้ว") {
                Some(3)
            } else {
                None
            }
        );
        assert!(c.fact_turn.is_none() && t.mention_turn.is_none() && t.focus_after.is_none());
        let r = t.reasoning.unwrap();
        assert_eq!(r.total, Some(3));
        assert!(
            matches!(r.query,Inquiry::Inventory{owner:Entity::Person(ref id),..} if id=="malee")
        );
        assert!(r.trace.iter().any(|p|matches!(p,Proof::Report{roles,turn:2,count:Some(3),..} if roles.owner==Entity::Person("malee".into()))));
        let proof = e.turn(&mut s, "รู้ได้ไง");
        assert_eq!(proof.proof_source, Some((4, 2)));
        assert_eq!(proof.reasoning.unwrap().trace, r.trace);
        assert_eq!(snapshot(&s), before);
    }
    let (mut s, _) = inventory_setup(&e, false);
    assert!(
        e.turn_with_output(&mut s, "ผมมีสัตว์รวมกี่ตัว", |_| Err(()))
            .is_err()
    );
    assert!(e.turn(&mut s, "แล้วของมาลีล่ะ").reasoning.is_none());
}

#[test]
fn authority_transfer_orders_and_dialogue_acts() {
    let mut resources = ["นที owner river -", "อิง owner ink -"];
    for _ in 0..2 {
        let e = Engine::with_resources(&resources.join("\n")).unwrap();
        for (name, id) in [("นที", "river"), ("อิง", "ink")] {
            for reversed in [false, true] {
                let mut setup = [format!("เพื่อนผมชื่อ«{name}»"), "ผมมีแมว2ตัว".into()];
                if reversed {
                    setup.reverse();
                }
                let friend = if reversed { 2 } else { 1 };
                for suffix in [
                    "ชื่อ«ภู»",
                    "ชื่อ«จันทร์»",
                    "ชื่ออะไร",
                    "เหนื่อยไหม",
                    "ชอบชา",
                    "มีแมวสามตัว",
                    "มีสัตว์รวมกี่ตัว",
                ] {
                    let mut s = Session::default();
                    for x in &setup {
                        e.turn(&mut s, x);
                    }
                    let t = blocked_owner(&e, &mut s, &format!("{name}{suffix}"), id, friend);
                    if suffix.starts_with("ชื่อ") {
                        assert!(
                            t.identity_readings
                                .iter()
                                .any(|r| !r.authorized && matches!(r.person, Entity::Related(..)))
                        );
                    }
                }
                let mut s = Session::default();
                for x in &setup {
                    e.turn(&mut s, x);
                }
                e.turn(&mut s, "ผมมีสัตว์รวมกี่ตัว");
                blocked_owner(&e, &mut s, &format!("แล้วของ{name}ล่ะ"), id, friend);
                s.reset();
                assert_eq!(e.turn(&mut s, &format!("{name}ชื่อ«ภู»")).plan, Plan::Named);
                assert_eq!(
                    read(&e, &mut s, &format!("{name}ชื่ออะไร"), Plan::Retrieved)
                        .query
                        .unwrap()
                        .entity,
                    Some(Entity::Person(id.into()))
                );
            }
        }
        resources.reverse();
    }
}

#[test]
fn authority_role_is_distinct_from_a_reported_label() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "ผมชื่อ«หยก»");
    e.turn(&mut s, "เพื่อนผมชื่อ«หยก»");
    for raw in ["หยกชอบชา", "«หยก»ชอบชา", "«หยก»เหนื่อยไหม"]
    {
        let t = e.turn(&mut s, raw);
        assert_eq!(t.status, Status::Ambiguous);
        assert!(t.chosen.is_none() && t.revision_after == 2);
    }
    let t = read(&e, &mut s, "ผมชื่ออะไร", Plan::Retrieved);
    assert_eq!(t.query.unwrap().entity, Some(Entity::Speaker));
    assert_eq!(
        e.turn(&mut s, "คุณชื่ออะไร").plan,
        Plan::Inform(Attribute::Name)
    );
    assert_eq!(e.turn(&mut s, "ผมเปลี่ยนชื่อเป็น«ริน»").plan, Plan::Named);
    assert_eq!(e.turn(&mut s, "หยกชอบชา").revision_after, 4);
    assert_eq!(
        read(&e, &mut s, "«หยก»ชอบอะไร", Plan::Retrieved)
            .query
            .unwrap()
            .entity,
        Some(Entity::Related("friend".into(), 2))
    );
}

#[test]
fn authority_budget_before_and_after_owner_competition() {
    let e = Engine::default();
    let raw = "แล้วของมาลีล่ะ";
    let full = e.turn(&mut inventory_setup(&e, true).0, raw);
    assert_eq!(full.status, Status::Ambiguous);
    for (limited, late) in [
        (e.clone().with_memory_limits(1, 256), false),
        (
            e.clone().with_memory_limits(full.memory_steps - 1, 256),
            false,
        ),
        (e.clone().with_budget(full.steps - 1), true),
    ] {
        let (mut s, _) = inventory_setup(&e, true);
        let before = snapshot(&s);
        let t = limited.turn(&mut s, raw);
        assert_eq!((t.status, t.plan), (Status::Incomplete, Plan::Retry));
        assert_eq!(t.issues.contains(&ReferenceIssue::CompetingActors), late);
        assert!(
            t.chosen.is_none()
                && t.reasoning.is_none()
                && t.focus_after.is_none()
                && t.pending.is_none()
        );
        assert_eq!(before, snapshot(&s));
        assert!(e.turn(&mut s, "ทำไมถึงเป็นสอง").proof_source.is_none());
    }
}

#[test]
fn authority_unavailable_owner_cannot_relabel_from_history() {
    let e = Engine::default();
    for next in ["มาลีไม่ได้ชื่อ«มาลี»", "มาลีชื่อ«หยก»"]
    {
        let mut s = Session::default();
        e.turn(&mut s, "มาลีชื่อ«มาลี»");
        e.turn(&mut s, next);
        let before = snapshot(&s);
        for raw in ["มาลีชื่อ«เมฆ»", "มาลีชื่ออะไร", "จำชื่อมาลีได้ไหม"]
        {
            let t = e.turn(&mut s, raw);
            assert!(t.chosen.is_none() && t.focus_after.is_none() && t.pending.is_none());
            assert_eq!(t.revision_after, 2);
            assert_eq!(snapshot(&s), before);
            assert!(!t.response.contains("คำถามก่อนหน้า") && !t.response.contains("บันทึกแล้ว"));
        }
    }
}

fn check_owner(t: &Turn, expected: Entity, item: &str) {
    let c = t.chosen.as_ref().unwrap();
    let roles = &c.frame.possession().unwrap().roles;
    assert_eq!(roles.owner, expected);
    assert_eq!(roles.item, item);
    for &i in &c.edges {
        let e = &t.evidence[i];
        assert_eq!(t.input[e.span.clone()], e.surface);
    }
}

#[test]
fn cross_frame_friend_report_and_recall() {
    let e = Engine::default();
    for name in ["กานต์", "«กานต์»"] {
        let mut s = Session::default();
        e.turn(&mut s, "เพื่อนผมชื่อ«กานต์»");
        e.turn(&mut s, "กานต์ชอบชา");
        let t = e.turn(&mut s, &format!("{name}มีหมาห้าตัว"));
        assert_eq!(t.plan, Plan::Recorded(5));
        assert_eq!((t.revision_before, t.revision_after), (2, 3));
        check_owner(&t, Entity::Related("friend".into(), 1), "dog");
        let before = snapshot(&s);
        let q = e.turn(&mut s, &format!("{name}มีหมากี่ตัว"));
        assert_eq!(q.plan, Plan::Recall(5));
        check_owner(&q, Entity::Related("friend".into(), 1), "dog");
        assert_eq!(q.chosen.unwrap().fact_turn, Some(3));
        assert!(q.response.contains('5') && q.response.contains(name));
        assert_eq!(snapshot(&s), before);
        e.turn(&mut s, "ผมมีแมวสองตัว");
        let a = e.turn(&mut s, "แมวของผมและหมาของกานต์รวมกันเป็นกี่ตัว");
        assert!(a.reasoning.is_none() && a.chosen.is_none());
        assert_eq!(a.revision_before, a.revision_after);
    }
}

#[test]
fn cross_frame_quoted_subject() {
    let e = Engine::default();
    let mut s = Session::default();
    assert_eq!(e.turn(&mut s, "«มาลี»ชื่อ«ฟ้า»").plan, Plan::Named);
    assert!(e.turn(&mut s, "มาลีชื่ออะไร").response.contains("ฟ้า"));
    e.turn(&mut s, "เพื่อนผมชื่อ«กานต์»");
    assert_eq!(e.turn(&mut s, "«กานต์»ชื่อ«ฝน»").plan, Plan::Named);
    let t = e.turn(&mut s, "ฝนมีหมาสองตัว");
    check_owner(&t, Entity::Related("friend".into(), 3), "dog");
}

#[test]
fn cross_frame_unknown_quoted_subject() {
    let mut s = Session::default();
    let t = Engine::default().turn(&mut s, "«สายหมอก»ชื่อ«ฟ้า»");
    assert_ne!(t.plan, Plan::AskMissing(Request::BoundLabel));
    assert!(t.chosen.is_none() && t.pending.is_none() && s.revision() == 0);
}

#[test]
fn cross_frame_ambiguous_dialogue() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "สมชายชื่อ«ต้น»");
    e.turn(&mut s, "เพื่อนผมชื่อ«สมชาย»");
    let before = snapshot(&s);
    for raw in [
        "สมชายชื่ออะไร",
        "«สมชาย»ชื่อ«ฟ้า»",
        "สมชายชื่อ«เมฆ»",
        "«สมชาย»มีหมากี่ตัว",
    ] {
        let t = e.turn(&mut s, raw);
        assert_eq!(t.plan, Plan::Clarify, "{raw}");
        assert!(t.response.contains("หลายคน"));
        if raw.contains("อะไร") || raw.contains("กี่") {
            assert!(!t.response.contains("บันทึก"));
        }
        assert!(t.chosen.is_none() && t.pending.is_none() && t.focus_after.is_none());
        assert_eq!(snapshot(&s), before);
    }
}

#[test]
fn cross_frame_count_dispute() {
    let e = Engine::default();
    for name in ["กานต์", "«กานต์»"] {
        let mut s = Session::default();
        e.turn(&mut s, "เพื่อนผมชื่อ«กานต์»");
        e.turn(&mut s, "กานต์มีหมาห้าตัว");
        let d = e.turn(&mut s, &format!("{name}ไม่มีหมาห้าตัว"));
        assert_eq!(d.plan, Plan::Dispute);
        assert!(matches!(
            d.count_after,
            Some(CountStatus::Disputed { turn: 3, .. })
        ));
        assert_eq!(s.pending().unwrap().kind, Clarification::DisputedCount);
        let a = e.turn(&mut s, "สี่ตัว");
        assert_eq!(a.plan, Plan::Recorded(4));
        check_owner(&a, Entity::Related("friend".into(), 1), "dog");
        assert_eq!(e.turn(&mut s, "กานต์มีหมากี่ตัว").plan, Plan::Recall(4));
    }
}

#[test]
fn cross_frame_transfer_orders_and_roles() {
    let mut rows = ["อริน owner arin -", "นาก noun otter animal"];
    for _ in 0..2 {
        let e = Engine::with_resources(&rows.join("\n")).unwrap();
        for first in [false, true] {
            for (alias, n) in [("มีนา", 3), ("วายุ", 7)] {
                let mut s = Session::default();
                let mut intros = [format!("เพื่อนผมชื่อ«{alias}»"), "อรินชื่อ«สายฝน»".to_string()];
                if !first {
                    intros.reverse();
                }
                for raw in intros {
                    assert_eq!(e.turn(&mut s, &raw).plan, Plan::Named);
                }
                let friend = Entity::Related("friend".into(), if first { 1 } else { 2 });
                for (actor, owner, count) in [
                    ("ผม", Entity::Speaker, 1),
                    ("อริน", Entity::Person("arin".into()), 2),
                    (alias, friend.clone(), n),
                ] {
                    let t = e.turn(&mut s, &format!("{actor}มีนาก{count}ตัว"));
                    assert_eq!(t.plan, Plan::Recorded(count), "{actor}");
                    check_owner(&t, owner, "otter");
                }
                for (actor, owner, count) in [
                    ("สายฝน".into(), Entity::Person("arin".into()), 2),
                    (format!("«{alias}»"), friend, n),
                    ("ผม".into(), Entity::Speaker, 1),
                ] {
                    let q = e.turn(&mut s, &format!("{actor}มีนากกี่ตัวครับ"));
                    assert_eq!(q.plan, Plan::Recall(count));
                    check_owner(&q, owner, "otter");
                    assert_eq!(q.revision_after, 5);
                }
            }
        }
        rows.reverse();
    }
}

#[test]
fn cross_frame_mentions_focus_zero_and_previous() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "เพื่อนผมชื่อ«กานต์»");
    assert_eq!(e.turn(&mut s, "กานต์มีหมา").plan, Plan::Existence);
    let q = e.turn(&mut s, "กานต์มีหมาไหม");
    assert_eq!(
        (q.plan, q.mention_turn, q.chosen.unwrap().fact_turn),
        (Plan::Mentioned, Some(2), None)
    );
    assert_eq!(e.turn(&mut s, "กานต์มีหมากี่ตัว").plan, Plan::Unknown);
    assert_eq!(e.turn(&mut s, "กานต์มีหมาห้าตัว").plan, Plan::Recorded(5));
    let q = e.turn(&mut s, "เขามีหมากี่ตัว");
    assert_eq!(q.plan, Plan::Recall(5));
    assert_eq!(q.chosen.unwrap().reference, Reference::ThirdPerson);
    let c = e.turn(&mut s, "แก้เป็นสามตัว");
    assert_eq!(c.plan, Plan::Recorded(3));
    let friend = Entity::Related("friend".into(), 1);
    check_owner(&c, friend.clone(), "dog");
    let z = e.turn(&mut s, "กานต์ไม่มีหมา");
    assert_eq!(z.plan, Plan::Recorded(0));
    let key = Key::Count(Roles {
        owner: friend,
        item: "dog".into(),
    });
    let entry = s.memory().find(|(k, _)| **k == key).unwrap().1;
    assert!(matches!(
        entry.previous,
        Some(Value::Count(Fact {
            turn: 7,
            count: 3,
            ..
        }))
    ));
    assert!(matches!(
        entry.current,
        Value::Count(Fact {
            turn: 8,
            count: 0,
            status: CountStatus::Usable,
            ..
        })
    ));
    assert_eq!(e.turn(&mut s, "กานต์มีหมากี่ตัว").plan, Plan::Recall(0));
    e.turn(&mut s, "ผมมีหมาหนึ่งตัว");
    let t = e.turn(&mut s, "เขามีหมากี่ตัว");
    assert!(t.chosen.is_none() && t.focus_after.is_none());
}

#[test]
fn cross_frame_collision_and_proof_retention() {
    let e = Engine::default();
    for intro in ["ผมชื่อ«วายุ»", "เพื่อนผมชื่อ«วายุ»"]
    {
        let mut s = Session::default();
        e.turn(&mut s, "ผมมีหมาสองตัว");
        e.turn(&mut s, "เพื่อนผมชื่อ«วายุ»");
        e.turn(&mut s, "วายุมีหมาห้าตัว");
        let r = e.turn(&mut s, "รวมกี่ตัว").reasoning.unwrap();
        assert_eq!(r.total, Some(5));
        assert!(r.trace.iter().any(|p| matches!(p,Proof::Report{roles,turn:3,count:Some(5),..} if roles.owner==Entity::Related("friend".into(),2))));
        e.turn(&mut s, intro);
        let before = snapshot(&s);
        for (index, raw) in ["วายุมีหมากี่ตัว", "«วายุ»มีหมาสามตัว", "วายุไม่มีหมาห้าตัว", "«วายุ»มีหมา"]
            .into_iter()
            .enumerate()
        {
            let t = e.turn(&mut s, raw);
            assert_eq!(t.status, Status::Ambiguous);
            assert!(
                t.identity_readings.len() >= 2 && t.chosen.is_none() && t.focus_after.is_none()
            );
            assert!(s.pending().is_none() && t.reasoning.is_none() && t.mention_turn.is_none());
            assert_eq!(snapshot(&s), before);
            assert_eq!(t.revision_before, t.revision_after);
            if index == 0 {
                let proof = e.turn(&mut s, "ทำไมถึงเป็นห้า");
                assert_eq!(proof.proof_source, Some((4, 3)));
                assert_eq!(proof.reasoning.unwrap().trace, r.trace);
            }
        }
        assert!(e.turn(&mut s, "ทำไมถึงเป็นห้า").reasoning.is_none());
        assert_eq!(e.turn(&mut s, "ผมมีหมากี่ตัว").plan, Plan::Recall(2));
    }
}

#[test]
fn cross_frame_history_reset_and_failed_publication() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "เพื่อนผมชื่อ«หยก»");
    e.turn(&mut s, "หยกมีหมาสองตัว");
    assert!(
        e.turn_with_output(&mut s, "หยกไม่มีหมาสองตัว", |_| Err(()))
            .is_err()
    );
    assert!(s.pending().is_none());
    let before = snapshot(&s);
    e.turn(&mut s, "สามตัว");
    assert_eq!(snapshot(&s), before);
    e.turn(&mut s, "หยกมีหมาสามตัว");
    e.turn(&mut s, "«หยก»ชื่อ«ขวัญ»");
    assert_eq!(e.turn(&mut s, "ขวัญมีหมากี่ตัว").plan, Plan::Recall(3));
    assert!(e.turn(&mut s, "«หยก»มีหมาห้าตัว").chosen.is_none());
    e.turn(&mut s, "«ขวัญ»ไม่ได้ชื่อ«ขวัญ»");
    for raw in ["ขวัญมีหมาสองตัว", "«ขวัญ»มีหมากี่ตัว"]
    {
        let t = e.turn(&mut s, raw);
        assert!(t.chosen.is_none() && t.revision_before == t.revision_after);
    }
    s.reset();
    for mut isolated in [s, Session::default()] {
        let t = e.turn(&mut isolated, "หยกมีหมาสามตัว");
        assert!(t.chosen.is_none() && isolated.revision() == 0 && isolated.pending().is_none());
    }
}

#[test]
fn cross_frame_budget_never_confers_authority() {
    let e = Engine::default();
    for count in [1, 2] {
        let setup = || {
            let mut s = Session::default();
            for _ in 0..count {
                e.turn(&mut s, "เพื่อนผมชื่อ«ดาว»");
            }
            s
        };
        let raw = "ดาวมีหมาสองตัว";
        let full = e.turn(&mut setup(), raw);
        assert_eq!(full.identity_readings.len(), count);
        for limited in [
            e.clone().with_memory_limits(0, 256),
            e.clone().with_memory_limits(full.memory_steps - 1, 256),
            e.clone().with_budget(full.steps - 1),
            e.clone().with_lexical_limits(4096, full.evidence.len() - 1),
        ] {
            let mut s = setup();
            let before = snapshot(&s);
            let t = limited.turn(&mut s, raw);
            assert_eq!(t.status, Status::Incomplete);
            assert!(
                t.chosen.is_none()
                    && t.pending.is_none()
                    && t.focus_after.is_none()
                    && t.reasoning.is_none()
            );
            assert_eq!(snapshot(&s), before);
            assert_eq!(t.revision_after, count as u64);
        }
    }
}

#[test]
fn cross_frame_coincident_owner_and_label_keep_one_dispute() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "มาลีชื่อ«มาลี»");
    e.turn(&mut s, "มาลีมีหมาห้าตัว");
    let d = e.turn(&mut s, "มาลีไม่มีหมาห้าตัว");
    assert_eq!(d.plan, Plan::Dispute);
    assert_eq!(
        s.pending().map(|p| &p.kind),
        Some(&Clarification::DisputedCount)
    );
    let a = e.turn(&mut s, "สามตัว");
    assert_eq!(a.plan, Plan::Recorded(3));
    check_owner(&a, Entity::Person("malee".into()), "dog");
}

// คำถามหาสภาวะต้องผ่านทางอ่านเต็มโดยไม่มีสิทธิ์รายงานต่อ
fn state_question(e: &Engine, s: &mut Session, raw: &str, plan: Plan) -> Turn {
    let t = read(e, s, raw, plan);
    let c = t.chosen.as_ref().unwrap();
    assert_eq!(c.act, Act::AskInfo);
    assert!(matches!(c.frame, Frame::StateInquiry { .. }));
    assert!(c.anchors.iter().any(|a| a.role == Role::Experiencer));
    assert!(c.anchors.iter().any(|a| a.role == Role::Condition
        && matches!(t.evidence[a.edge].class, Class::What | Class::How)));
    let q = t.query.as_ref().unwrap();
    assert_eq!(q.predicate, QueryPredicate::StateCondition);
    assert_eq!(
        (q.role, q.positive, q.degree, q.previous),
        (Role::Condition, None, None, false)
    );
    assert!(
        t.topic_after.is_none()
            && t.pending.is_none()
            && t.reasoning.is_none()
            && t.proof_source.is_none()
    );
    assert!(
        t.reports
            .iter()
            .all(|(_, r)| r.status == UseStatus::Historical && r.source == Source::UserReported)
    );
    assert_eq!(
        c.fact_turn,
        match &t.reports[..] {
            [(_, r)] => Some(r.turn),
            _ => None,
        }
    );
    t
}

#[test]
fn fc2_empty_and_forms() {
    for raw in ["ผมรู้สึกอะไร", "ผมรู้สึกอย่างไร", "ฉันรู้สึกยังไง", "ฉัน รู้สึก อะไรครับ"]
    {
        let t = state_question(
            &Engine::default(),
            &mut Session::default(),
            raw,
            Plan::Unknown,
        );
        assert!(t.reports.is_empty());
        assert_eq!(t.query.unwrap().entity, Some(Entity::Speaker));
    }
}
#[test]
fn fc2_current_signed_reports() {
    let e = Engine::default();
    let mut s = Session::default();
    for raw in ["ผมเหนื่อย", "ผมร้อน", "ผมไม่เหนื่อยมาก", "มาลีหิว", "เมื่อวานผมเศร้า"]
    {
        e.turn(&mut s, raw);
    }
    let t = state_question(&e, &mut s, "ผมรู้สึกอะไร", Plan::Retrieved);
    assert_eq!(t.reports.len(), 2);
    assert!(t.reports.iter().any(|(_, r)| r.turn == 3
        && r.datum == Datum::Polarity(false)
        && r.scope == [Operator::Negate, Operator::Intensity(Degree::High)]));
    assert!(t.reports.iter().any(|(_, r)| r.turn == 2));
    let p = state_question(&e, &mut s, "เมื่อวานผมรู้สึกอย่างไร", Plan::Retrieved);
    assert_eq!(p.chosen.unwrap().fact_turn, Some(5));
}
#[test]
fn fc2_isolated() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "มาลีเหนื่อย");
    e.turn(&mut s, "เมื่อวานผมร้อน");
    e.turn(&mut s, "ถ้าผมหิว");
    state_question(&e, &mut s, "ผมรู้สึกอะไร", Plan::Unknown);
    state_question(&e, &mut s, "มาลีรู้สึกอย่างไร", Plan::Retrieved);
    s.reset();
    state_question(&e, &mut s, "มาลีรู้สึกอย่างไร", Plan::Unknown);
}
#[test]
fn fc2_transfer_and_dead_edges() {
    for extra in [
        "สัมผัสใจ feel feel -",
        "สัมผัสใจ feel feel -\nสัมผัส transitive check readable",
        "สัมผัสใจ noun feeling animal\nสัมผัสใจ feel feel -",
        "สัมผัสใจ feel feel -\nสัมผัสใจ noun feeling animal",
    ] {
        let e = Engine::with_resources(extra).unwrap();
        let mut s = Session::default();
        state_question(&e, &mut s, "ฉันสัมผัสใจอะไร", Plan::Unknown);
        e.turn(&mut s, "ผมเหนื่อยมาก");
        state_question(&e, &mut s, "ฉันสัมผัสใจอะไร", Plan::Retrieved);
    }
}
#[test]
fn fc2_competing_roles() {
    for other in [
        "สัมผัสใจ transitive examine readable",
        "สัมผัสใจ motion wander -",
        "สัมผัสใจ transitive examine readable\nสัมผัสใจ motion wander -",
    ] {
        let feel = "สัมผัสใจ feel feel -";
        for extra in [format!("{feel}\n{other}"), format!("{other}\n{feel}")] {
            let e = Engine::with_resources(&extra).unwrap();
            let mut s = Session::default();
            for raw in ["ฉันสัมผัสใจอะไร", "ฉันสัมผัสใจอย่างไร", "เมื่อวานฉันสัมผัสใจอะไร"]
            {
                for seeded in [false, true] {
                    if seeded {
                        e.turn(&mut s, "ฉันเหนื่อยมาก");
                    }
                    let before = snapshot(&s);
                    let t = e.turn(&mut s, raw);
                    assert!(
                        t.chosen.is_none()
                            && t.query.is_none()
                            && t.pending.is_none()
                            && t.reports.is_empty(),
                        "{raw}"
                    );
                    assert_eq!(snapshot(&s), before);
                    assert!(!t.predicate_readings.is_empty());
                    for r in &t.predicate_readings {
                        assert!(r.edges.contains(&r.subject));
                        assert_eq!(t.evidence[r.subject].class, Class::Owner);
                        for &i in &r.edges {
                            let edge = &t.evidence[i];
                            assert_eq!(&raw[edge.span.clone()], edge.surface);
                        }
                    }
                    s.reset();
                }
            }
        }
    }
}
#[test]
fn fc2_negative_controls() {
    let e = Engine::default();
    for raw in [
        "ผมรู้สึก",
        "ผมอ่านอะไร",
        "ผมอยากทำอะไร",
        "ถ้าผมรู้สึกอะไร",
        "ผมไม่รู้สึกอะไร",
        "ผมรู้สึกอะไรไหม",
        "ผมรู้สึกแปลกปริศนาอะไร",
        "เขารู้สึกอะไร",
    ] {
        let t = e.turn(&mut Session::default(), raw);
        assert!(
            t.query.is_none() && t.reports.is_empty() && t.revision_after == 0,
            "{raw}"
        );
    }
    let mut s = Session::default();
    assert!(e.turn(&mut s, "ผมอ่าน").pending.is_some());
    e.turn(&mut s, "นิยาย");
    assert_eq!(e.turn(&mut s, "ผมอ่านนิยายไหม").plan, Plan::Matches(true));
}
#[test]
fn fc2_budget_and_authority() {
    let e = Engine::default();
    let mut s = Session::default();
    for raw in ["ผมเหนื่อย", "ผมร้อน", "ผมมีแมวสองตัว"]
    {
        e.turn(&mut s, raw);
    }
    let raw = "ผมรู้สึกอะไร";
    let t = state_question(&e, &mut s, raw, Plan::Retrieved);
    assert!(t.focus_before.is_some());
    assert_eq!(e.turn(&mut s, "แก้เป็นสามตัว").plan, Plan::Clarify);
    for limited in [
        e.clone().with_budget(t.steps - 1),
        e.clone().with_memory_limits(t.memory_steps - 1, 256),
        e.clone().with_work_limits(2048, 0, 2048),
    ] {
        let before = snapshot(&s);
        let r = limited.turn(&mut s, raw);
        assert_eq!((r.status, r.plan), (Status::Incomplete, Plan::Retry));
        assert!(
            r.reports.is_empty() && r.query.is_none() && r.chosen.is_none() && r.pending.is_none()
        );
        assert_eq!(snapshot(&s), before);
    }
}
#[test]
fn fc2_natural_history() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "ผมไม่เหนื่อยมาก");
    let t = e.turn(&mut s, "ผมรู้สึกอย่างไร");
    assert!(
        t.response.contains("เคยบอก")
            && t.response.contains("ไม่เหนื่อยมาก")
            && t.response.contains("ตอนนี้"),
        "{}",
        t.response
    );
    e.turn(&mut s, "ผมร้อน");
    let r = e.turn(&mut s, "ผมรู้สึกอะไร").response;
    assert!(r.contains("ร้อน") && r.contains("ไม่เหนื่อยมาก") && !r.contains("Condition"));
}

#[test]
fn fc2_full_path_guard() {
    // การแยกคำเดียวกันอาจเกิดภาคแสดงที่มีขอบเขตย่อย หรือเกิดโครงสร้างที่ใช้ไม่ได้
    for (extra, raw, viable) in [
        ("อยากอ่าน feel feel -", "ฉันอยากอ่านอะไร", true),
        ("ไม่ค่อยอ่าน feel feel -", "ฉันไม่ค่อยอ่านอะไร", false),
        ("อ่านสวน feel feel -", "ฉันอ่านสวนอะไร", false),
        ("อยากไป feel feel -", "ฉันอยากไปอะไร", true),
    ] {
        let e = Engine::with_resources(extra).unwrap();
        let t = e.turn(&mut Session::default(), raw);
        if viable {
            assert!(
                t.chosen.is_none() && t.query.is_none() && t.pending.is_none(),
                "{raw}"
            );
            assert!(
                t.predicate_readings
                    .iter()
                    .any(|p| p.scope == [Operator::Desire])
            );
            let r = e
                .with_work_limits(2048, 256, 0)
                .turn(&mut Session::default(), raw);
            assert_eq!((r.status, r.plan), (Status::Incomplete, Plan::Retry));
            assert!(r.chosen.is_none() && r.reports.is_empty() && r.pending.is_none());
        } else {
            assert_eq!(
                (t.status, t.plan),
                (Status::Understood, Plan::Unknown),
                "{raw}"
            );
            assert_eq!(t.query.unwrap().role, Role::Condition);
        }
    }
}

#[test]
fn fc2_keep_competing_assertion_and_question() {
    let e = Engine::with_resources("เหนื่อย what what -").unwrap();
    let t = e.turn(&mut Session::default(), "ผมรู้สึกเหนื่อย");
    assert_eq!((t.status, t.plan), (Status::Ambiguous, Plan::Clarify));
    assert!(
        t.candidates
            .iter()
            .any(|c| matches!(c.frame, Frame::StateInquiry { .. }))
    );
    assert!(
        t.candidates
            .iter()
            .any(|c| matches!(c.frame, Frame::State { .. }))
    );
    assert!(t.chosen.is_none() && t.revision_after == 0 && t.pending.is_none());
}

#[test]
fn fc2_unknown_and_failed_delivery() {
    let e = Engine::default();
    let mut s = Session::default();
    let t = state_question(&e, &mut s, "ฉันรู้สึกอย่างไรคะ", Plan::Unknown);
    assert!(t.response.contains("ยังไม่มีข้อมูล") && !t.response.contains("ไม่รู้สึก"));
    e.turn(&mut s, "ผมไม่ค่อยเหนื่อย");
    let before = snapshot(&s);
    assert!(
        e.turn_with_output(&mut s, "ผมรู้สึกอะไร", |answer| {
            assert!(answer.contains("ไม่ค่อยเหนื่อย"));
            Err(())
        })
        .is_err()
    );
    assert_eq!(snapshot(&s), before);
    assert!(s.pending().is_none());
    assert!(e.turn(&mut s, "คุณรู้ได้ยังไง").proof_source.is_none());
}

#[test]
fn fc2_lexical_alternatives() {
    let e =
        Engine::with_resources("สัมผัสใจ feel feel -\nใด what what -\nใด how how -\nอิ่ม state full -")
            .unwrap();
    let mut s = Session::default();
    e.turn(&mut s, "ฉันอิ่ม");
    let t = state_question(&e, &mut s, "ฉันสัมผัสใจใด", Plan::Retrieved);
    assert_eq!(t.candidates.len(), 1);
    assert_eq!(t.chosen.unwrap().alternatives.len(), 1);
    assert!(t.response.contains("อิ่ม"));
}

#[test]
fn fc2_rival_scope_and_budget() {
    for verb in ["ตั้งใจจะอ่าน", "ชอบอ่าน", "ไม่ชอบอ่าน", "ไม่อ่าน", "อาจไป"]
    {
        let e = Engine::with_resources(&format!("{verb} feel feel -")).unwrap();
        let raw = format!("ฉัน{verb}อะไร");
        let t = e.turn(&mut Session::default(), &raw);
        assert!(
            t.chosen.is_none() && !t.predicate_readings.is_empty(),
            "{raw}"
        );
        assert!(t.pending.is_none() && t.revision_after == 0 && t.query.is_none());
        let r = e
            .with_work_limits(2048, 256, 0)
            .turn(&mut Session::default(), &raw);
        assert_eq!((r.status, r.plan), (Status::Incomplete, Plan::Retry));
    }
}
#[test]
fn fc2_ambiguous_person_and_reset() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "มาลีเหนื่อย");
    e.turn(&mut s, "เพื่อนผมชื่อ«มาลี»");
    let before = snapshot(&s);
    let t = e.turn(&mut s, "มาลีรู้สึกอะไร");
    assert_eq!(t.plan, Plan::Clarify);
    assert!(t.chosen.is_none() && t.reports.is_empty() && t.pending.is_none());
    assert_eq!(snapshot(&s), before);
    s.reset();
    state_question(&e, &mut s, "มาลีรู้สึกอะไร", Plan::Unknown);
}

// ทรัพยากรจำลองให้ทาง Inventory ใช้ขอบสั้นกว่าทั้ง Feel และภาคแสดง
fn mixed_engine(unit: &str, rival: &str, alias: bool, assertion: bool, reverse: bool) -> Engine {
    let mut rows = vec![
        "ซซหมารวม feel feel -".to_owned(),
        format!("กี่{unit} what what -"),
    ];
    if !rival.is_empty() {
        rows.push(format!("ซซหมารวม {rival}"));
    }
    if alias {
        rows.push("ซซ verb possess -".into());
    }
    if assertion {
        rows.push(format!("กี่{unit} state tired -"));
    }
    if reverse {
        rows.reverse();
    }
    Engine::with_resources(&rows.join("\n")).unwrap()
}

fn mixed_contrast(unit: &str, rival: &str, alias: bool, assertion: bool) {
    let raw = format!("ผมซซหมารวมกี่{unit}");
    for reverse in [false, true] {
        let e = mixed_engine(unit, rival, alias, assertion, reverse);
        for seeded in [false, true] {
            let mut s = Session::default();
            if seeded {
                e.turn(&mut s, "ผมร้อน");
            }
            let before = snapshot(&s);
            let t = e.turn(&mut s, &raw);
            assert_eq!((&t.status, &t.plan), (&Status::Ambiguous, &Plan::Clarify));
            assert!(t.chosen.is_none() && t.query.is_none() && t.reports.is_empty());
            assert!(t.pending.is_none() && t.proof_source.is_none() && t.reasoning.is_none());
            assert_eq!(snapshot(&s), before);
            assert_eq!(t.revision_before, t.revision_after);
            assert_eq!(t.context_after, t.context_before + 1);
            assert!(t.topic_after.is_none() && t.focus_after.is_none());
            assert_eq!(
                t.rules.contains(&"knowledge.incompatible_unit"),
                alias && unit == "เล่ม"
            );
            assert_eq!(
                t.candidates
                    .iter()
                    .any(|c| matches!(c.frame, Frame::Reason(_))),
                alias && unit == "ตัว"
            );
            assert_eq!(t.candidates.iter().any(|c| c.act == Act::Assert), assertion);
            assert_eq!(t.predicate_readings.len(), 1);
            let p = &t.predicate_readings[0];
            assert_eq!(p.edges[0], p.subject);
            assert_eq!(p.edges.len(), 3);
            assert!(p.scope.is_empty());
            for &i in &p.edges {
                let edge = &t.evidence[i];
                assert_eq!(&raw[edge.span.clone()], edge.surface);
            }
        }
    }
}

#[test]
fn fc2_mixed_transitive_rejected_unit() {
    mixed_contrast("เล่ม", "transitive read readable", true, false);
}

#[test]
fn fc2_mixed_motion_rejected_unit() {
    mixed_contrast("เล่ม", "motion go -", true, false);
}

#[test]
fn fc2_mixed_surviving_inventory() {
    mixed_contrast("ตัว", "transitive read readable", true, false);
}

#[test]
fn fc2_mixed_assertion() {
    mixed_contrast("เล่ม", "motion go -", true, true);
}

#[test]
fn fc2_mixed_controls() {
    mixed_contrast("เล่ม", "motion go -", false, false);
    let e = mixed_engine("เล่ม", "", true, false, false);
    let mut s = Session::default();
    let raw = "ผมซซหมารวมกี่เล่ม";
    state_question(&e, &mut s, raw, Plan::Unknown);
    e.turn(&mut s, "ผมเหนื่อย");
    state_question(&e, &mut s, raw, Plan::Retrieved);
}

#[test]
fn fc2_mixed_budget() {
    let e = mixed_engine("เล่ม", "motion go -", true, false, false);
    let raw = "ผมซซหมารวมกี่เล่ม";
    let mut s = Session::default();
    e.turn(&mut s, "ผมเหนื่อย");
    let before = snapshot(&s);
    for limited in [e.clone().with_budget(2), e.with_work_limits(2048, 256, 1)] {
        let t = limited.turn(&mut s, raw);
        assert_eq!((t.status, t.plan), (Status::Incomplete, Plan::Retry));
        assert!(t.chosen.is_none() && t.query.is_none() && t.reports.is_empty());
        assert!(t.pending.is_none() && t.proof_source.is_none());
        assert_eq!(t.revision_before, t.revision_after);
        assert_eq!(snapshot(&s), before);
    }
}

#[test]
fn fc2_mixed_split_scope_and_identity() {
    for (prefix, scope) in [
        ("ไม่", Some(vec![Operator::Negate])),
        ("อาจ", Some(vec![Operator::Possible])),
        ("ไม่ค่อย", None),
    ] {
        let e = Engine::with_resources(&format!("{prefix}อ่านหมารวม feel feel -\n{prefix}อ่าน verb possess -\nอ่านหมารวม transitive read readable\nกี่เล่ม what what -")).unwrap();
        let raw = format!("มาลี{prefix}อ่านหมารวมกี่เล่ม");
        let mut s = Session::default();
        let t = e.turn(&mut s, &raw);
        if let Some(ops) = scope {
            assert_eq!((t.status, t.plan), (Status::Ambiguous, Plan::Clarify));
            assert_eq!(t.predicate_readings[0].scope, ops);
            assert!(t.chosen.is_none() && t.query.is_none());
        } else {
            assert_eq!((t.status, t.plan), (Status::Understood, Plan::Unknown));
            assert!(t.predicate_readings.is_empty());
        }
        e.turn(&mut s, "เพื่อนผมชื่อ«มาลี»");
        let before = snapshot(&s);
        let t = e.turn(&mut s, &raw);
        assert!(t.chosen.is_none() && t.query.is_none() && t.predicate_readings.is_empty());
        assert_eq!(snapshot(&s), before);
    }
}

const S2_NEUTRAL: &str = "ข้อความนี้ตีความได้หลายแบบ กรุณาอธิบายใหม่เป็นประโยคเต็มครับ";

fn s2_check(e: &Engine, s: &mut Session, raw: &str, person: bool) {
    let before = snapshot(s);
    let t = e.turn(s, raw);
    assert_eq!((&t.status, &t.plan), (&Status::Ambiguous, &Plan::Clarify));
    assert!(t.chosen.is_none() && t.query.is_none() && t.reports.is_empty());
    assert_eq!(t.predicate_readings.len(), 1);
    assert!(t.rules.contains(&"state.competing_predicate"));
    assert!(
        t.candidates
            .iter()
            .any(|c| matches!(c.frame, Frame::StateInquiry { .. }))
    );
    assert_eq!(t.pending_before.is_some(), person);
    assert!(t.pending.is_none() && s.pending().is_none() && t.proof_source.is_none());
    assert!(t.focus_after.is_none() && t.topic_after.is_none());
    assert_eq!(t.revision_before, t.revision_after);
    assert_eq!(t.context_before + 1, t.context_after);
    assert_eq!(snapshot(s), before);
    let next = e.turn(s, "«มาลี»");
    assert!(next.pending_before.is_none() && next.chosen.is_none());
    assert_eq!(next.revision_after, t.revision_before);
    assert_eq!(snapshot(s), before);
    assert_eq!(t.response, S2_NEUTRAL);
}

#[test]
fn fc2_s2_inventory_valid() {
    s2_inventory("ตัว");
}

#[test]
fn fc2_s2_inventory_rejected() {
    s2_inventory("เล่ม");
}

fn s2_inventory(unit: &str) {
    for rival in ["transitive read readable", "motion go -"] {
        for reverse in [false, true] {
            let e = mixed_engine(unit, rival, true, false, reverse);
            for history in [false, true] {
                let mut s = Session::default();
                if history {
                    e.turn(&mut s, "ผมร้อน");
                }
                s2_check(&e, &mut s, &format!("ผมซซหมารวมกี่{unit}"), false);
            }
        }
    }
}

#[test]
fn fc2_s2_assertion() {
    let e = mixed_engine("เล่ม", "motion go -", true, true, false);
    s2_check(&e, &mut Session::default(), "ผมซซหมารวมกี่เล่ม", false);
}

#[test]
fn fc2_s2_person_and_predicate() {
    // ให้ชื่อใน Session ครอบทางคำถามทั้งทางและมี Pending บุคคลที่ส่งจริง
    let e = mixed_engine("เล่ม", "motion go -", true, false, false);
    let mut s = Session::default();
    assert_eq!(e.turn(&mut s, "เพื่อนผมชื่อ«ผมซซหมารวมกี่เล่ม»").plan, Plan::Named);
    assert_eq!(
        e.turn(&mut s, "เหนื่อยมาก").plan,
        Plan::Prompt(Clarification::Experiencer)
    );
    s2_check(&e, &mut s, "ผมซซหมารวมกี่เล่ม?", true);
}

#[test]
fn fc2_s2_person_only() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "เหนื่อยมาก");
    let t = e.turn(&mut s, "มาลี?");
    assert!(t.pending_before.is_some() && t.pending.is_none() && t.chosen.is_none());
    assert!(t.issues.contains(&ReferenceIssue::CompetingIntent));
    assert_eq!(
        t.response,
        "ยังไม่แน่ใจว่ากำลังระบุบุคคลหรือมีเจตนาอื่น จึงไม่ได้บันทึกครับ กรุณาเริ่มรายงานเรื่องเดิมใหม่ ถ้าระบบถามว่าใคร ให้ตอบชื่อใน « » ในรอบถัดไป"
    );
    e.turn(&mut s, "เพื่อนผมชื่อ«นอนพักผ่อน»");
    let t = e.turn(&mut s, "ผมให้แมวนอนพักผ่อน");
    assert!(!t.predicate_readings.is_empty() && t.rules.contains(&"context.label_force"));
    assert_eq!(
        t.response,
        "ยังแยกชื่อกับเจตนาอื่นไม่ได้ครับ หากเป็นชื่อ กรุณาใส่ « » รอบชื่อแล้วบอกทั้งประโยคอีกครั้ง"
    );
}

#[test]
fn fc2_s2_budget_and_delivery() {
    let e = mixed_engine("เล่ม", "motion go -", true, false, false);
    let raw = "ผมซซหมารวมกี่เล่ม";
    let mut s = Session::default();
    e.turn(&mut s, "ผมร้อน");
    let before = snapshot(&s);
    let t = e.clone().with_work_limits(2048, 256, 1).turn(&mut s, raw);
    assert_eq!((t.status, t.plan), (Status::Incomplete, Plan::Retry));
    assert!(t.chosen.is_none() && t.pending.is_none() && t.query.is_none() && t.reports.is_empty());
    assert_eq!(t.response, "ยังวิเคราะห์ไม่ครบ จึงไม่ได้บันทึกข้อมูล");
    let failure = e
        .turn_with_output(&mut s, raw, |msg| Err(msg.to_owned()))
        .unwrap_err();
    assert!(s.pending().is_none());
    assert!(e.turn(&mut s, "«มาลี»").chosen.is_none());
    assert_eq!(snapshot(&s), before);
    assert_eq!(failure, S2_NEUTRAL);
}

// ชื่อความสัมพันธ์มีเจ้าของสองคนและมีทางภาคแสดงที่ใช้ขอบต่างกัน
#[test]
fn fc2_integrity_mixed_relation() {
    let mut rows = ["เพื่อนผม owner speaker -", "ชื่อ feel feel -", "ชื่อ motion go -"];
    for _ in 0..2 {
        let e = Engine::with_resources(&rows.join("\n")).unwrap();
        rows.reverse();
        let mut s = Session::default();
        for raw in ["เพื่อน ผมชื่อ«แสง»", "เพื่อน ผมชื่อ«แก้ว»"]
        {
            assert_eq!(e.turn(&mut s, raw).plan, Plan::Named);
        }
        let before = snapshot(&s);
        let raw = "เพื่อนผมชื่ออะไร";
        let t = e.turn(&mut s, raw);
        assert_eq!((t.status, t.plan), (Status::Ambiguous, Plan::Clarify));
        assert_eq!(t.issues, [ReferenceIssue::CompetingActors]);
        assert_eq!(t.predicate_readings.len(), 1);
        assert!(t.chosen.is_none() && t.query.is_none() && t.reports.is_empty());
        assert!(t.pending.is_none() && t.proof_source.is_none());
        assert_eq!(t.revision_before, t.revision_after);
        assert_eq!(t.context_after, t.context_before + 1);
        assert_eq!(snapshot(&s), before);
        assert_eq!(t.response, S2_NEUTRAL);
        let failed = e
            .turn_with_output(&mut s, raw, |msg| Err(msg.to_owned()))
            .unwrap_err();
        assert_eq!(failed, S2_NEUTRAL);
        let next = e.turn(&mut s, "«แก้ว»");
        assert!(next.pending_before.is_none() && next.chosen.is_none());
        assert_eq!(snapshot(&s), before);
    }
}

fn s1_seed(e: &Engine, report: &str) -> Session {
    let mut s = Session::default();
    assert_eq!(e.turn(&mut s, "เพื่อนผมชื่อ«กานต์»").plan, Plan::Named);
    assert_eq!(e.turn(&mut s, report).status, Status::Understood);
    s
}
fn friend() -> Entity {
    Entity::Related("friend".into(), 1)
}

#[test]
fn s1_state() {
    let e = Engine::default();
    for name in ["กานต์", "«กานต์»"] {
        let mut s = s1_seed(&e, "กานต์ร้อนมาก");
        let t = read(&e, &mut s, &format!("{name}รู้สึกอย่างไร"), Plan::Retrieved);
        assert_eq!(
            t.chosen.unwrap().frame,
            Frame::StateInquiry {
                experiencer: friend()
            }
        );
        let q = t.query.unwrap();
        assert_eq!(q.entity, Some(friend()));
        assert_eq!((q.time, q.positive, q.degree), (Time::Present, None, None));
        assert!(
            matches!(&t.reports[..],[(Key::Semantic(who,Predicate::State(id),Time::Present),Report{status:UseStatus::Historical,turn:2,datum:Datum::Polarity(true),scope,..})] if *who==friend() && id=="hot" && scope==&[Operator::Intensity(Degree::High)])
        );
        assert!(t.response.contains("ร้อนมาก"));
    }
}
fn s1_category(total: bool) {
    let e = Engine::default();
    for name in ["กานต์", "«กานต์»"] {
        let mut s = s1_seed(&e, "กานต์มีหมาห้าตัว");
        assert_eq!(e.turn(&mut s, "ผมมีแมวสองตัว").plan, Plan::Recorded(2));
        let direct = e.turn(&mut s, "กานต์มีหมากี่ตัว");
        assert_eq!(direct.focus_after.unwrap().owner, friend());
        let tail = if total {
            "รวมกี่ตัว"
        } else {
            "อะไรบ้าง"
        };
        let t = read(
            &e,
            &mut s,
            &format!("{name}มีสัตว์{tail}"),
            Plan::Reasoned(Verdict::Entailed),
        );
        let r = t.reasoning.unwrap();
        assert_eq!(
            r.query,
            Inquiry::Inventory {
                owner: friend(),
                category: Concept("animal".into()),
                unit: total.then(|| Classifier("animal".into()))
            }
        );
        assert!(r.trace.iter().any(|p|matches!(p,Proof::Report{roles,turn:2,count:Some(5),..} if roles.owner==friend() && roles.item=="dog")));
        assert!(t.response.contains("สุนัข 5 ตัว") && !t.response.contains("แมว"));
        assert_eq!(t.response.contains("รวม 5 ตัว"), total);
        assert!(e.turn(&mut s, "รู้ได้ไง").proof_source.is_some());
    }
}
#[test]
fn s1_total() {
    s1_category(true)
}
#[test]
fn s1_list() {
    s1_category(false)
}

const S1_FORMS: [&str; 3] = ["รู้สึกอย่างไร", "มีสัตว์รวมกี่ตัว", "มีสัตว์อะไรบ้าง"];
#[test]
fn s1_competition() {
    for reverse in [false, true] {
        for unit in ["เล่ม", "ตัว"] {
            let e = mixed_engine(unit, "transitive read readable", true, false, reverse);
            for name in ["กานต์", "«กานต์»"] {
                let mut s = s1_seed(&e, "กานต์ร้อนมาก");
                let before = snapshot(&s);
                let t = e.turn(&mut s, &format!("{name}ซซหมารวมกี่{unit}"));
                assert_eq!(t.plan, Plan::Clarify);
                assert_eq!(t.predicate_readings.len(), 1);
                assert_eq!(
                    t.rules.contains(&"knowledge.incompatible_unit"),
                    unit == "เล่ม"
                );
                assert!(t.chosen.is_none() && t.reasoning.is_none() && t.pending.is_none());
                assert_eq!(snapshot(&s), before);
            }
        }
    }
}
#[test]
fn s1_same_name_and_reset() {
    let e = Engine::default();
    for tail in S1_FORMS {
        for name in ["กานต์", "«กานต์»"] {
            let mut s = s1_seed(&e, "กานต์ร้อนมาก");
            e.turn(&mut s, "กานต์มีหมาห้าตัว");
            e.turn(&mut s, "ผมชื่อ«กานต์»");
            let before = snapshot(&s);
            let raw = format!("{name}{tail}");
            let t = e.turn(&mut s, &raw);
            assert_eq!(t.plan, Plan::Clarify);
            for who in [friend(), Entity::Speaker] {
                assert!(t.identity_readings.iter().any(|r| r.person == who));
            }
            assert!(t.chosen.is_none() && t.focus_after.is_none() && s.pending().is_none());
            assert_eq!(snapshot(&s), before);
            s.reset();
            let t = e.turn(&mut s, &raw);
            assert!(
                t.reports.is_empty() && t.reasoning.is_none() && t.identity_readings.is_empty()
            );
        }
    }
}
#[test]
fn s1_authority_and_limits() {
    let e = Engine::default();
    for tail in S1_FORMS {
        let raw = format!("กานต์{tail}");
        for failed in [false, true] {
            let mut s = s1_seed(&e, "กานต์ร้อนมาก");
            e.turn(&mut s, "กานต์มีหมาห้าตัว");
            assert_eq!(e.turn(&mut s, "แก้เป็นสี่ตัว").plan, Plan::Recorded(4));
            assert_eq!(e.turn(&mut s, "กานต์มีหมากี่ตัว").plan, Plan::Recall(4));
            let before = snapshot(&s);
            if failed {
                assert!(e.turn_with_output(&mut s, &raw, |_| Err(())).is_err());
            } else {
                read(
                    &e,
                    &mut s,
                    &raw,
                    if tail == S1_FORMS[0] {
                        Plan::Retrieved
                    } else {
                        Plan::Reasoned(Verdict::Entailed)
                    },
                );
            }
            assert!(s.pending().is_none());
            let t = e.turn(&mut s, "แก้เป็นสามตัว");
            assert!(t.focus_before.is_none() && t.focus_after.is_none());
            assert_eq!(snapshot(&s), before);
            if failed {
                assert!(e.turn(&mut s, "รู้ได้ไง").proof_source.is_none());
            }
        }
        let mut limits = vec![
            e.clone().with_budget(1),
            e.clone().with_memory_limits(0, 256),
            e.clone().with_lexical_limits(1, 512),
        ];
        if tail != S1_FORMS[0] {
            limits.push(e.clone().with_reasoning_limits(Default::default()));
        }
        for limited in limits {
            let mut s = s1_seed(&e, "กานต์มีหมาห้าตัว");
            let before = snapshot(&s);
            let t = limited.turn(&mut s, &raw);
            assert_eq!((t.status, t.plan), (Status::Incomplete, Plan::Retry));
            assert!(t.chosen.is_none() && t.focus_after.is_none() && s.pending().is_none());
            assert_eq!(snapshot(&s), before);
        }
    }
}
#[test]
fn s1_alias_and_reuse() {
    let mut rows = ["ตูบ noun dog animal", "สัมผัส feel feel -"];
    for _ in 0..2 {
        rows.reverse();
        let e = Engine::with_resources(&rows.join("\n")).unwrap();
        let mut s = Session::default();
        for x in [
            "มาลีชื่อ«มาลี»",
            "มาลีมีตูบห้าตัว",
            "มาลีร้อนมาก",
            "มาลีเปลี่ยนชื่อเป็น«วารี»",
            "เพื่อนผมชื่อ«มาลี»",
            "สวัสดี",
        ] {
            assert_eq!(e.turn(&mut s, x).status, Status::Understood);
        }
        let t = read(&e, &mut s, "วารีสัมผัสอย่างไร", Plan::Retrieved);
        assert_eq!(
            t.query.unwrap().entity,
            Some(Entity::Person("malee".into()))
        );
        for tail in &S1_FORMS[1..] {
            let t = read(
                &e,
                &mut s,
                &format!("วารี{tail}"),
                Plan::Reasoned(Verdict::Entailed),
            );
            assert!(t.response.contains("5 ตัว"));
            let blocked = e.turn(&mut s, &format!("มาลี{tail}"));
            assert!(
                blocked.chosen.is_none()
                    && blocked.issues.contains(&ReferenceIssue::CompetingActors)
            );
            let t = read(
                &e,
                &mut s,
                &format!("«มาลี»{tail}"),
                Plan::Reasoned(Verdict::Unknown),
            );
            assert!(matches!(
                t.reasoning.unwrap().query,
                Inquiry::Inventory {
                    owner: Entity::Related(_, 5),
                    ..
                }
            ));
        }
    }
}

fn temporal_collision(e: &Engine) -> Session {
    let mut s = Session::default();
    for raw in [
        "มาลีชื่อ«มาลี»",
        "มาลีเปลี่ยนชื่อเป็น«ฟ้า»",
        "เพื่อนผมชื่อ«มาลี»",
        "เพื่อนผมชื่อ«เมื่อวานมาลี»",
        "เมื่อวาน«มาลี»ร้อนมาก",
        "«เมื่อวานมาลี»เหนื่อยมาก",
    ] {
        assert_eq!(e.turn(&mut s, raw).status, Status::Understood);
    }
    s
}
const QA_RAW: &str = "เมื่อวานมาลีรู้สึกอย่างไร";
fn ambiguous_state(e: &Engine, s: &mut Session, raw: &str) -> Turn {
    let before = snapshot(s);
    let t = e.turn(s, raw);
    assert_eq!(
        t.status,
        Status::Ambiguous,
        "{:?} {} {:?}",
        t.plan,
        t.response,
        t.identity_readings
    );
    assert_eq!(t.plan, Plan::Clarify);
    assert!(
        t.chosen.is_none() && t.query.is_none() && t.reports.is_empty() && t.reasoning.is_none()
    );
    assert!(t.proof_source.is_none() && t.focus_after.is_none() && s.pending().is_none());
    assert_eq!(t.context_after, t.context_before + 1);
    assert_eq!(t.revision_after, t.revision_before);
    assert_eq!(snapshot(s), before);
    t
}
#[test]
fn qa01_temporal_owner_collision() {
    let e = Engine::default();
    let mut s = temporal_collision(&e);
    let t = ambiguous_state(&e, &mut s, QA_RAW);
    assert!(t.issues.contains(&ReferenceIssue::CompetingActors));
    assert!(
        matches!(&t.candidates[..],[c] if c.decision==Decision::RejectedAmbiguous && c.scope.is_empty() && matches!(&c.frame,Frame::StateInquiry{experiencer:Entity::Related(_,4)}))
    );
    let [p] = t.predicate_readings.as_slice() else {
        panic!("ขาดหลักฐานทางเวลา")
    };
    assert_eq!(p.scope, [Operator::Temporal(Time::Past)]);
    assert_eq!(t.evidence[p.subject].span, 24..36);
    assert_eq!(
        p.edges
            .iter()
            .map(|&i| t.evidence[i].surface.as_str())
            .collect::<String>(),
        QA_RAW
    );
    for (id, span, ok) in [(3, 24..36, false), (4, 0..36, true)] {
        assert!(
            t.identity_readings
                .iter()
                .any(|r| r.person == Entity::Related("friend".into(), id)
                    && t.evidence[r.edge].span == span
                    && r.authorized == ok)
        );
    }
}

#[test]
fn qa01_explicit_boundaries_and_equivalent_paths() {
    let e = Engine::with_resources("ใด how how -\nใด what what -").unwrap();
    let mut s = temporal_collision(&e);
    for (raw, id, time, condition, turn) in [
        ("เมื่อวาน«มาลี»รู้สึกอย่างไร", 3, Time::Past, "hot", 5),
        ("«เมื่อวานมาลี»รู้สึกอย่างไร", 4, Time::Present, "tired", 6),
    ] {
        let t = read(&e, &mut s, raw, Plan::Retrieved);
        let q = t.query.unwrap();
        assert_eq!(
            (q.entity, q.time),
            (Some(Entity::Related("friend".into(), id)), time)
        );
        let mut scope = vec![];
        if time == Time::Past {
            scope.push(Operator::Temporal(Time::Past));
        }
        scope.push(Operator::Intensity(Degree::High));
        assert!(
            matches!(&t.reports[..],[(Key::Semantic(_,Predicate::State(k),at),r)] if k==condition && *at==time && r.turn==turn && r.status==UseStatus::Historical && r.scope==scope)
        );
    }
    let mut s = s1_seed(&e, "กานต์ร้อนมาก");
    let t = read(&e, &mut s, "กานต์รู้สึกใด", Plan::Retrieved);
    assert_eq!(t.chosen.unwrap().alternatives.len(), 1);
    assert_eq!(t.query.unwrap().entity, Some(friend()));
    let mut s = Session::default();
    e.turn(&mut s, "เพื่อนผมชื่อ«เมื่อวาน»");
    e.turn(&mut s, "«เมื่อวาน»ไม่ค่อยร้อน");
    let t = read(&e, &mut s, "«เมื่อวาน»รู้สึกอย่างไร", Plan::Retrieved);
    assert_eq!(t.query.unwrap().time, Time::Present);
    assert!(t.response.contains("ไม่ค่อยร้อน"));
}

#[test]
fn qa01_orders_and_fact_independence() {
    let e = Engine::default();
    for name in ["มาลี", "กานต์"] {
        for flip in [false, true] {
            for reverse in [false, true] {
                for mask in 0..4 {
                    let mut s = Session::default();
                    if name == "มาลี" {
                        e.turn(&mut s, "มาลีชื่อ«มาลี»");
                        e.turn(&mut s, "มาลีเปลี่ยนชื่อเป็น«ฟ้า»");
                    }
                    let mut names = [name.to_string(), format!("เมื่อวาน{name}")];
                    if flip {
                        names.reverse();
                    }
                    for n in names {
                        assert_eq!(e.turn(&mut s, &format!("เพื่อนผมชื่อ«{n}»")).plan, Plan::Named);
                    }
                    let mut reports = [
                        (1, format!("เมื่อวาน«{name}»ร้อนมาก")),
                        (2, format!("«เมื่อวาน{name}»เหนื่อยมาก")),
                    ];
                    if reverse {
                        reports.reverse();
                    }
                    for (bit, raw) in reports {
                        if mask & bit != 0 {
                            assert_eq!(e.turn(&mut s, &raw).plan, Plan::Describe);
                        }
                    }
                    let t = ambiguous_state(&e, &mut s, &format!("เมื่อวาน{name}รู้สึกอย่างไร"));
                    if name == "กานต์" {
                        assert_eq!(t.candidates.len(), 2);
                    }
                }
            }
        }
    }
    let mut s = Session::default();
    e.turn(&mut s, "มาลีชื่อ«มาลี»");
    e.turn(&mut s, "เพื่อนผมชื่อ«มาลี»");
    let before = snapshot(&s);
    assert_eq!(e.turn(&mut s, "มาลีเปลี่ยนชื่อเป็น«ฟ้า»").plan, Plan::Clarify);
    assert_eq!(snapshot(&s), before);
    e.turn(&mut s, "เพื่อนผมชื่อ«เมื่อวานมาลี»");
    ambiguous_state(&e, &mut s, QA_RAW);
}

#[test]
fn qa01_limits_and_delivery() {
    let e = Engine::default();
    let t = ambiguous_state(&e, &mut temporal_collision(&e), QA_RAW);
    for (index, limited) in [
        e.clone().with_budget(t.steps - 1),
        e.clone().with_memory_limits(t.memory_steps - 1, 256),
        e.clone().with_lexical_limits(t.scan_steps - 1, 512),
        e.clone().with_work_limits(2048, 256, t.work.grouping - 1),
    ]
    .into_iter()
    .enumerate()
    {
        let mut s = temporal_collision(&e);
        let before = snapshot(&s);
        let q = limited.turn(&mut s, QA_RAW);
        assert_eq!((q.status, q.plan), (Status::Incomplete, Plan::Retry));
        assert!(
            q.chosen.is_none()
                && q.query.is_none()
                && q.reports.is_empty()
                && q.focus_after.is_none()
        );
        if index == 0 {
            assert_eq!(q.steps, t.steps - 1);
        }
        if index == 3 {
            assert_eq!(q.steps, t.steps);
            assert!(!q.candidates.is_empty());
        }
        assert_eq!(snapshot(&s), before);
    }
    // สองขอบท้ายทำให้พบ Candidate แรกก่อนงบเดินทางเต็มหมด
    let aliases = Engine::with_resources("ใด how how -\nใด what what -").unwrap();
    let raw = "เมื่อวานมาลีรู้สึกใด";
    let full = ambiguous_state(&aliases, &mut temporal_collision(&aliases), raw);
    let mut s = temporal_collision(&aliases);
    let before = snapshot(&s);
    let partial = aliases.with_budget(full.steps - 1).turn(&mut s, raw);
    assert_eq!(
        (partial.status, partial.plan),
        (Status::Incomplete, Plan::Retry)
    );
    assert!(
        !partial.candidates.is_empty() && partial.chosen.is_none() && partial.reports.is_empty()
    );
    assert_eq!(snapshot(&s), before);
    for fail in [true, false] {
        let mut s = temporal_collision(&e);
        e.turn(&mut s, "ผมมีหมาห้าตัว");
        assert_eq!(e.turn(&mut s, "แก้เป็นสี่ตัว").plan, Plan::Recorded(4));
        let before = snapshot(&s);
        if fail {
            let msg = e
                .turn_with_output(&mut s, QA_RAW, |v| Err(v.to_owned()))
                .unwrap_err();
            assert_eq!(msg, t.response);
        } else {
            ambiguous_state(&e, &mut s, QA_RAW);
        }
        assert!(s.pending().is_none());
        let next = e.turn(&mut s, "แก้เป็นสามตัว");
        assert!(next.focus_before.is_none() && next.focus_after.is_none());
        assert_eq!(snapshot(&s), before);
        assert!(e.turn(&mut s, "รู้ได้ไง").proof_source.is_none());
        s.reset();
        for mut clean in [s, Session::default()] {
            let q = e.turn(&mut clean, QA_RAW);
            assert!(
                q.reports.is_empty()
                    && !q
                        .identity_readings
                        .iter()
                        .any(|r| matches!(r.person, Entity::Related(..)))
            );
        }
    }
}

#[test]
fn qa01_transfer_and_counts() {
    let e =
        Engine::with_resources("อรุณ owner dawn -\nวันก่อน time past -\nสัมผัส feel feel -").unwrap();
    let mut s = Session::default();
    for raw in [
        "อรุณชื่อ«อรุณ»",
        "อรุณเปลี่ยนชื่อเป็น«วารี»",
        "เพื่อนผมชื่อ«อรุณ»",
        "เพื่อนผมชื่อ«วันก่อนอรุณ»",
        "เพื่อนผมชื่อ«ตอนนี้อรุณ»",
        "«วันก่อนอรุณ»มีหมาห้าตัว",
    ] {
        assert_eq!(e.turn(&mut s, raw).status, Status::Understood, "{raw}");
    }
    for raw in ["วันก่อนอรุณสัมผัสอย่างไร", "ตอนนี้อรุณรู้สึกอย่างไร"]
    {
        let t = ambiguous_state(&e, &mut s, raw);
        assert!(t.issues.contains(&ReferenceIssue::CompetingActors));
    }
    for tail in ["มีหมากี่ตัว", "มีสัตว์รวมกี่ตัว", "มีสัตว์อะไรบ้าง"]
    {
        let t = e.turn(&mut s, &format!("อรุณ{tail}"));
        assert!(t.chosen.is_none() && t.issues.contains(&ReferenceIssue::CompetingActors));
    }
    assert_eq!(e.turn(&mut s, "«วันก่อนอรุณ»มีหมากี่ตัว").plan, Plan::Recall(5));
    for tail in &S1_FORMS[1..] {
        let t = read(
            &e,
            &mut s,
            &format!("วันก่อนอรุณ{tail}"),
            Plan::Reasoned(Verdict::Entailed),
        );
        assert!(matches!(
            t.reasoning.unwrap().query,
            Inquiry::Inventory {
                owner: Entity::Related(_, 4),
                ..
            }
        ));
    }
}

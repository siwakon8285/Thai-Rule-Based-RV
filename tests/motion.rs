use thai_rule_based_rv::*;

fn read(e: &Engine, s: &mut Session, raw: &str) -> Turn {
    let snapshot = |s: &Session| {
        s.memory()
            .map(|(k, v)| (k.clone(), v.current.clone(), v.previous.clone()))
            .collect::<Vec<_>>()
    };
    let before = snapshot(s);
    let t = e.turn(s, raw);
    assert_eq!(snapshot(s), before, "{raw}");
    assert_eq!(t.revision_before, t.revision_after);
    assert_eq!(t.context_after, t.context_before + 1);
    assert!(
        t.pending.is_none()
            && t.focus_after.is_none()
            && t.reports.is_empty()
            && t.reasoning.is_none()
    );
    assert!(!t.rules.contains(&"memory.semantic_report"));
    assert_eq!(t.input, raw);
    t
}

fn roles(t: &Turn, activity: &str, place: &str) {
    assert_eq!(t.status, Status::Understood, "{} {:?}", t.input, t.issues);
    let c = t.chosen.as_ref().unwrap();
    assert_eq!(c.decision, Decision::Selected);
    assert!(c.fact_turn.is_none());
    let mut seen = vec![];
    for a in &c.anchors {
        let w = &t.evidence[a.edge];
        assert_eq!(&t.input[w.span.clone()], w.surface);
        assert!(c.edges.contains(&a.edge));
        if matches!(w.class, Class::Motion | Class::Place | Class::Activity) && a.role != Role::Time
        {
            seen.push((a.role, w.concept.as_str()));
        }
    }
    assert_eq!(
        seen,
        [
            (Role::Predicate, "go"),
            (Role::Argument, activity),
            (Role::Destination, place)
        ]
    );
    assert_eq!(
        c.anchors.iter().filter(|a| a.role == Role::Actor).count(),
        1
    );
}

#[test]
fn destination_and_activity_survive_together() {
    let e = Engine::default();
    let mut s = Session::default();
    for raw in ["ผมจะไปสวน", "ผมจะไปเที่ยว"] {
        let t = e.turn(&mut s, raw);
        assert_eq!(t.revision_before + 1, t.revision_after);
    }
    let t = read(&e, &mut s, "ผมจะไปเที่ยวสวน");
    assert!(t.unmatched.is_empty());
    roles(&t, "travel", "park");
    assert_eq!(t.chosen.unwrap().scope, [Operator::Prospective]);
    assert!(
        t.response.contains("เที่ยว")
            && t.response.contains("สวน")
            && t.response.contains("ยังไม่ได้บันทึก")
    );
    let t = read(&e, &mut s, "ผมจะไปเที่ยวสวนไหม");
    roles(&t, "travel", "park");
    assert_eq!(t.chosen.unwrap().act, Act::AskWhether);
    assert_eq!(t.plan, Plan::Unknown);
}

#[test]
fn modality_time_and_polarity_are_not_reports() {
    use Operator::*;
    for (raw, ops, act) in [
        ("ผมอยากไปเที่ยวสวน", vec![Desire], Act::Assert),
        ("ผมจะไม่ไปเที่ยวสวน", vec![Prospective, Negate], Act::Assert),
        ("ผมไม่ได้ไปเที่ยวสวน", vec![Negate], Act::Assert),
        ("ถ้าผมไปเที่ยวสวน", vec![Conditional], Act::Hypothesis),
        ("เมื่อวานผมไปเที่ยวสวน", vec![Temporal(Time::Past)], Act::Assert),
        ("ผมไปเที่ยวสวนมาแล้ว", vec![Temporal(Time::Past)], Act::Assert),
        ("ผมไปเที่ยวสวน", vec![], Act::Assert),
    ] {
        let t = read(&Engine::default(), &mut Session::default(), raw);
        roles(&t, "travel", "park");
        let c = t.chosen.unwrap();
        assert_eq!((c.scope, c.act), (ops, act));
    }
}

#[test]
fn actors_require_unique_grounding() {
    let e = Engine::default();
    let mut s = Session::default();
    roles(&read(&e, &mut s, "มาลีจะไปเที่ยวสวน"), "travel", "park");
    e.turn(&mut s, "เพื่อนผมชื่อ«กานต์»");
    for raw in ["กานต์จะไปเที่ยวสวน", "«กานต์»จะไปเที่ยวสวน"]
    {
        let t = read(&e, &mut s, raw);
        roles(&t, "travel", "park");
        assert!(!t.identity_readings.is_empty());
    }
    e.turn(&mut s, "เพื่อนผมชื่อ«กานต์»");
    for raw in ["กานต์จะไปเที่ยวสวน", "«กานต์»จะไปเที่ยวสวน"]
    {
        let t = read(&e, &mut s, raw);
        assert!(t.chosen.is_none());
        assert!(!t.issues.is_empty());
    }
    s.reset();
    assert!(read(&e, &mut s, "กานต์จะไปเที่ยวสวน").chosen.is_none());
}

#[test]
fn resources_compose_without_special_cases() {
    let e = Engine::with_resources("วาดรูป activity draw -\nริมธาร place streamside -\n").unwrap();
    for (raw, a, p) in [
        ("ผมจะไปวาดรูปริมธาร", "draw", "streamside"),
        ("ผมจะไปเที่ยวริมธาร", "travel", "streamside"),
        ("ผมจะไปวาดรูปสวน", "draw", "park"),
    ] {
        let t = read(&e, &mut Session::default(), raw);
        roles(&t, a, p);
    }
}

#[test]
fn missing_or_competing_evidence_never_authorizes() {
    let e = Engine::default();
    for raw in [
        "ผมอยากไปเที่ยวสวนแต่ยังไม่ได้ไป",
        "ผมจะไปเที่ยวซซซ",
        "ผมจะไปซซซสวน",
        "ผมไม่ไม่ไปเที่ยวสวน",
        "เขาจะไปเที่ยวสวน",
    ] {
        let t = read(&e, &mut Session::default(), raw);
        assert!(t.chosen.is_none(), "{raw}");
        if raw.contains("แต่") {
            assert!(t.response.contains("แต่ยังไม่ได้ไป") && t.response.contains("แยก"));
        }
    }
}

#[test]
fn mall_competes_with_number_and_unresolved_suffix() {
    let raw = "ผมจะไปเที่ยวห้าง";
    let t = read(&Engine::default(), &mut Session::default(), raw);
    assert!(t.chosen.is_none() && matches!(t.unmatched.as_slice(), [gap] if *gap == (45..48)));
    assert!(t.partials.iter().any(|p| {
        p.anchors
            .iter()
            .any(|a| a.role == Role::Argument && t.evidence[a.edge].concept == "travel")
    }));
    assert!(t.response.contains("ห้าง") && t.response.contains("ประโยคเต็ม"));
    let e = Engine::with_resources("ห้าง place mall -").unwrap();
    let t = read(&e, &mut Session::default(), raw);
    roles(&t, "travel", "mall");
    assert!(
        t.evidence
            .iter()
            .any(|w| w.class == Class::Number && w.span == (36..45))
    );
    assert!(
        t.chosen
            .unwrap()
            .edges
            .iter()
            .all(|&i| t.evidence[i].class != Class::Number)
    );
}

#[test]
fn structure_and_actor_follow_the_selected_evidence() {
    let e = Engine::default();
    let mut s = Session::default();
    for (name, actor) in [
        ("ผม", Entity::Speaker),
        ("มาลี", Entity::Person("malee".into())),
        ("กานต์", Entity::Related("friend".into(), 3)),
    ] {
        if name == "กานต์" {
            e.turn(&mut s, "เพื่อนผมชื่อ«กานต์»");
        }
        let t = read(&e, &mut s, &format!("{name}จะไปเที่ยวสวน"));
        assert_eq!(
            t.chosen.unwrap().frame,
            Frame::MotionActivity {
                actor,
                motion: "go".into(),
                activity: "travel".into(),
                destination: "park".into()
            }
        );
    }
    e.turn(&mut s, "เพื่อนผมชื่อ«มาลี»");
    for raw in ["มาลีจะไปเที่ยวสวน", "เมื่อวานมาลีไปเที่ยวสวน", "«มาลี»ไปเที่ยวสวน"]
    {
        let t = read(&e, &mut s, raw);
        assert!(t.chosen.is_none() && t.issues.contains(&ReferenceIssue::CompetingActors));
    }
}

#[test]
fn competitive_paths_and_limits_block_prefixes() {
    let raw = "ผมจะไปเที่ยวสวน";
    for extra in [
        "เที่ยวสวน place landmark -\nเที่ยวสวน activity outing -",
        "เที่ยวสวน activity outing -\nเที่ยวสวน place landmark -",
    ] {
        let e = Engine::with_resources(extra).unwrap();
        let full = read(&e, &mut Session::default(), raw);
        assert_eq!(full.status, Status::Ambiguous);
        assert_eq!(full.candidates.len(), 3);
        assert!(
            full.candidates
                .iter()
                .any(|c| matches!(c.frame, Frame::MotionActivity { .. }))
        );
        for limited in [
            e.clone().with_budget(full.steps - 1),
            e.clone().with_work_limits(2048, 256, 0),
            e.clone().with_lexical_limits(4096, full.evidence.len() - 1),
        ] {
            let t = read(&limited, &mut Session::default(), raw);
            assert_eq!((t.status, t.plan), (Status::Incomplete, Plan::Retry));
            assert!(t.chosen.is_none());
        }
    }
}

#[test]
fn motion_does_not_retain_correction_or_reuse_reports() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "ผมมีแมวเจ็ดตัว");
    let t = read(&e, &mut s, "ผมจะไปเที่ยวสวน");
    roles(&t, "travel", "park");
    assert_eq!(e.turn(&mut s, "แก้เป็นสามตัว").revision_after, 1);
    assert_eq!(e.turn(&mut s, "ผมมีแมวกี่ตัว").plan, Plan::Recall(7));
    let mut other = Session::default();
    e.turn(&mut other, "เพื่อนผมชื่อ«กานต์»");
    assert!(read(&e, &mut s, "กานต์ไปเที่ยวสวน").chosen.is_none());
    assert_eq!(
        read(&e, &mut other, "กานต์ไปเที่ยวสวน").status,
        Status::Understood
    );
    let t = read(
        &e.clone().with_memory_limits(0, 256),
        &mut other,
        "กานต์ไปเที่ยวสวน",
    );
    assert_eq!(t.status, Status::Incomplete);
}

#[test]
fn name_boundaries_compete_with_operators() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "เพื่อนผมชื่อ«กานต์»");
    let t = read(&e, &mut s, "ถ้ากานต์ไปเที่ยวสวน");
    roles(&t, "travel", "park");
    assert_eq!(t.plan, Plan::Conditional);
    e.turn(&mut s, "เพื่อนผมชื่อ«กานต์จะ»");
    let t = read(&e, &mut s, "กานต์จะไปเที่ยวสวน");
    assert_eq!(t.status, Status::Ambiguous);
    assert!(t.candidates.iter().any(|c| c.scope.is_empty()));
    assert!(
        t.candidates
            .iter()
            .any(|c| c.scope == [Operator::Prospective])
    );
    let t = read(&e, &mut s, "«กานต์จะ»ไปเที่ยวสวน");
    roles(&t, "travel", "park");
    assert!(t.chosen.unwrap().scope.is_empty());
}

#[test]
fn response_respects_operators_and_incomplete_evidence() {
    let e = Engine::default();
    for (raw, signal) in [
        ("ผมจะไม่ไปเที่ยวสวน", "จะไม่"),
        ("ผมไม่ได้ไปเที่ยวสวน", "ไม่ได้ไป"),
        ("ผมอยากไปเที่ยวสวน", "อยาก"),
        ("ผมตั้งใจจะไปเที่ยวสวน", "ตั้งใจจะ"),
        ("ผมอาจจะไปเที่ยวสวน", "อาจจะ"),
        ("เมื่อวานผมไปเที่ยวสวน", "เมื่อวาน"),
        ("ผมไปเที่ยวสวนมาแล้ว", "สวนมา"),
    ] {
        let t = read(&e, &mut Session::default(), raw);
        roles(&t, "travel", "park");
        assert!(
            t.response.contains(signal) && t.response.contains("ยังไม่ได้บันทึก"),
            "{}",
            t.response
        );
    }
    for (raw, known) in [("ผมจะไปเที่ยวซซซ", "เที่ยว"), ("ผมจะไปซซซ สวน", "สวน")]
    {
        let t = read(&e, &mut Session::default(), raw);
        assert_eq!(t.status, Status::Partial);
        assert!(t.response.contains(known) && t.response.contains("ประโยคเต็ม"));
    }
}

#[test]
fn motion_as_main_predicate_is_distinct_from_past_suffix() {
    let e = Engine::default();
    for raw in ["ผมมาเที่ยวสวนมาแล้ว", "เมื่อวานผมมาเที่ยวสวน"]
    {
        let t = read(&e, &mut Session::default(), raw);
        let c = t.chosen.unwrap();
        assert_eq!(c.scope, [Operator::Temporal(Time::Past)]);
        assert_eq!(
            c.anchors
                .iter()
                .filter(|a| a.role == Role::Predicate && t.evidence[a.edge].concept == "come")
                .count(),
            1
        );
        assert!(c.anchors.iter().any(|a| a.role == Role::Time));
        assert!(matches!(c.frame, Frame::MotionActivity{motion,..} if motion=="come"));
        assert_eq!(t.plan, Plan::Describe);
    }
}

#[test]
fn partial_clarification_cannot_grant_motion_authority() {
    let e = Engine::default();
    let mut s = Session::default();
    assert_eq!(
        e.turn(&mut s, "ผมไป").plan,
        Plan::Prompt(Clarification::Destination)
    );
    let t = read(&e, &mut s, "ผมจะไปเที่ยวสวน");
    roles(&t, "travel", "park");
    assert_eq!(t.plan, Plan::Describe);
    assert!(s.pending().is_none());
    assert_eq!(e.turn(&mut s, "สวน").revision_after, 0);
    assert_eq!(
        e.turn(&mut s, "ผมไป").plan,
        Plan::Prompt(Clarification::Destination)
    );
    assert_eq!(e.turn(&mut s, "สวน").revision_after, 1);
}

fn introduced(e: &Engine, name: &str) -> Session {
    let mut s = Session::default();
    assert_eq!(
        e.turn(&mut s, &format!("เพื่อนผมชื่อ«{name}»")).plan,
        Plan::Named
    );
    s
}

fn check_motion(
    t: &Turn,
    c: &Candidate,
    actor: &Entity,
    surface: &str,
    scope: &[Operator],
    activity: &str,
    place: &str,
) {
    assert_eq!(
        c.frame,
        Frame::MotionActivity {
            actor: actor.clone(),
            motion: "go".into(),
            activity: activity.into(),
            destination: place.into()
        }
    );
    assert_eq!(c.scope, scope);
    assert_eq!(
        c.act,
        if scope.contains(&Operator::Conditional) {
            Act::Hypothesis
        } else {
            Act::Assert
        }
    );
    let mut subjects = c.anchors.iter().filter(|a| a.role == Role::Actor);
    let index = subjects.next().unwrap().edge;
    assert!(subjects.next().is_none());
    assert_eq!(t.evidence[index].surface, surface);
    assert!(
        t.identity_readings
            .iter()
            .any(|r| r.edge == index && &r.person == actor && r.authorized)
    );
    for path in std::iter::once(&c.edges).chain(&c.alternatives) {
        let mut end = 0;
        for &edge in path {
            let w = &t.evidence[edge];
            assert!(t.input[end..w.span.start].trim().is_empty());
            assert_eq!(t.input[w.span.clone()], w.surface);
            end = w.span.end;
        }
        assert!(t.input[end..].trim().is_empty());
    }
}

#[test]
fn header_competition_precedes_selection() {
    use Operator::*;
    let e = Engine::default();
    let mut s = introduced(&e, "มาลีจะ");
    let t = read(&e, &mut s, "ถ้าพรุ่งนี้มาลีจะไปเที่ยวสวน");
    assert_eq!(t.status, Status::Ambiguous);
    assert!(t.chosen.is_none() && s.pending().is_none());
    assert_eq!(t.revision_after, 1);
    assert_eq!(t.candidates.len(), 2);
    for (actor, name, scope) in [
        (
            Entity::Person("malee".into()),
            "มาลี",
            vec![Conditional, Temporal(Time::Future), Prospective],
        ),
        (
            Entity::Related("friend".into(), 1),
            "มาลีจะ",
            vec![Conditional, Temporal(Time::Future)],
        ),
    ] {
        let c = t.candidates.iter().find(|c| c.scope == scope).unwrap();
        assert_eq!(c.decision, Decision::RejectedAmbiguous);
        check_motion(&t, c, &actor, name, &scope, "travel", "park");
    }
}

#[test]
fn header_plain_and_delimited_share_one_actor() {
    let e = Engine::default();
    let mut s = introduced(&e, "กานต์");
    for name in ["กานต์", "«กานต์»"] {
        let t = read(&e, &mut s, &format!("ถ้าพรุ่งนี้{name}จะไปเที่ยวสวน"));
        roles(&t, "travel", "park");
        assert_eq!(t.plan, Plan::Conditional);
        check_motion(
            &t,
            t.chosen.as_ref().unwrap(),
            &Entity::Related("friend".into(), 1),
            name,
            &[
                Operator::Conditional,
                Operator::Temporal(Time::Future),
                Operator::Prospective,
            ],
            "travel",
            "park",
        );
    }
}

#[test]
fn header_missing_actor_requests_full_sentence() {
    let e = Engine::default();
    for raw in [
        "จะไม่ไปเที่ยวสวน",
        "เมื่อวานไปเที่ยวสวน",
        "พรุ่งนี้จะไปเที่ยวสวน",
        "อยากไปเที่ยวสวน",
        "ไม่ไปเที่ยวสวน",
        "ไม่ได้ไปเที่ยวสวน",
    ] {
        let mut s = Session::default();
        let t = read(&e, &mut s, raw);
        assert!(t.chosen.is_none() && s.pending().is_none());
        assert!(
            t.partials
                .iter()
                .all(|p| p.domain == Domain::Event && p.missing.contains(&Role::Actor))
        );
        assert!(
            t.response.contains("ประโยคเต็ม") && t.response.contains("ใคร"),
            "{raw} {}",
            t.response
        );
        assert!(!t.response.contains("เป็นคนทำ") && !t.response.contains("เกิดขึ้นแล้ว"));
        assert!(read(&e, &mut s, "มาลี").chosen.is_none());
    }
}

#[test]
fn header_matrix_preserves_scopes_and_actor_boundaries() {
    use Operator::*;
    let mut rows = [
        "นที owner river -",
        "วาดรูป activity draw -",
        "ริมธาร place streamside -",
        "วันหน้า time future -",
    ];
    let mut cases = 0;
    for _ in 0..2 {
        let e = Engine::with_resources(&rows.join("\n")).unwrap();
        for (short, id, alias, modal, op, tail, activity, place, condition, time) in [
            (
                "มาลี",
                "malee",
                "กานต์",
                "จะ",
                Prospective,
                "ไปเที่ยวสวน",
                "travel",
                "park",
                "ถ้า",
                "พรุ่งนี้",
            ),
            (
                "นที",
                "river",
                "หยก",
                "อยาก",
                Desire,
                "ไปวาดรูปริมธาร",
                "draw",
                "streamside",
                "หาก",
                "วันหน้า",
            ),
        ] {
            let long = format!("{short}{modal}");
            let lexical = Entity::Person(id.into());
            let friend = Entity::Related("friend".into(), 1);
            for (prefix, base) in [
                (String::new(), vec![]),
                (condition.to_owned(), vec![Conditional]),
                (time.to_owned(), vec![Temporal(Time::Future)]),
                (
                    format!("{condition}{time}"),
                    vec![Conditional, Temporal(Time::Future)],
                ),
            ] {
                for neg in [false, true] {
                    let suffix = format!("{}{tail}", if neg { "ไม่" } else { "" });
                    let mut short_scope = base.clone();
                    short_scope.push(op);
                    let mut long_scope = base.clone();
                    if neg {
                        short_scope.push(Negate);
                        long_scope.push(Negate);
                    }
                    let mut s = introduced(&e, &long);
                    let t = read(&e, &mut s, &format!("{prefix}{long}{suffix}"));
                    assert_eq!(t.status, Status::Ambiguous, "{}", t.input);
                    assert!(t.chosen.is_none() && t.candidates.len() == 2);
                    for (name, actor, scope) in [
                        (short, &lexical, &short_scope),
                        (long.as_str(), &friend, &long_scope),
                    ] {
                        let c = t.candidates.iter().find(|c| c.scope == *scope).unwrap();
                        check_motion(&t, c, actor, name, scope, activity, place);
                        let quoted = format!("«{name}»");
                        let raw = format!(
                            "{prefix}{quoted}{}{suffix}",
                            if name == short { modal } else { "" }
                        );
                        let q = read(&e, &mut s, &raw);
                        roles(&q, activity, place);
                        check_motion(
                            &q,
                            q.chosen.as_ref().unwrap(),
                            actor,
                            &quoted,
                            scope,
                            activity,
                            place,
                        );
                    }
                    let mut unique = introduced(&e, alias);
                    for (name, actor) in [(short, &lexical), (alias, &friend)] {
                        let t = read(&e, &mut unique, &format!("{prefix}{name}{modal}{suffix}"));
                        roles(&t, activity, place);
                        check_motion(
                            &t,
                            t.chosen.as_ref().unwrap(),
                            actor,
                            name,
                            &short_scope,
                            activity,
                            place,
                        );
                    }
                    e.turn(&mut unique, &format!("เพื่อนผมชื่อ«{alias}»"));
                    for name in [alias.to_owned(), format!("«{alias}»")] {
                        let t = read(&e, &mut unique, &format!("{prefix}{name}{modal}{suffix}"));
                        assert_eq!(t.status, Status::Ambiguous);
                        assert!(t.chosen.is_none() && t.candidates.is_empty());
                        for id in [1, 4] {
                            assert!(
                                t.identity_readings
                                    .iter()
                                    .any(|r| r.person == Entity::Related("friend".into(), id))
                            );
                        }
                    }
                    cases += 7;
                }
            }
        }
        rows.reverse();
    }
    assert_eq!(cases, 224);
}

#[test]
fn header_alternatives_keep_raw_and_reject_invalid_order() {
    use Operator::*;
    let e = Engine::default();
    let mut s = introduced(&e, "กานต์");
    let t = read(&e, &mut s, "  หาก  วันนี้  กานต์อาจจะไปเดินทะเล ");
    roles(&t, "walk", "sea");
    let c = t.chosen.as_ref().unwrap();
    check_motion(
        &t,
        c,
        &Entity::Related("friend".into(), 1),
        "กานต์",
        &[Conditional, Temporal(Time::Today), Possible, Prospective],
        "walk",
        "sea",
    );
    assert_eq!(c.alternatives.len(), 1);
    assert_ne!(c.edges, c.alternatives[0]);
    for prefix in ["ถ้าถ้า", "พรุ่งนี้ถ้า", "วันนี้พรุ่งนี้", "ถ้าพรุ่งนี้วันนี้", "ถ้าถ้าพรุ่งนี้"]
    {
        let t = read(&e, &mut s, &format!("{prefix}กานต์จะไปเที่ยวสวน"));
        assert!(t.chosen.is_none());
        assert!(
            !t.evidence
                .iter()
                .any(|w| w.class == Class::Label && w.surface == "กานต์")
        );
    }
}

#[test]
fn header_budget_exhaustion_never_selects_partial_competition() {
    let e = Engine::default();
    let raw = "ถ้าพรุ่งนี้มาลีจะไปเที่ยวสวน";
    let setup = || introduced(&e, "มาลีจะ");
    let full = read(&e, &mut setup(), raw);
    assert_eq!(full.candidates.len(), 2);
    for (limited, expected) in [
        (e.clone().with_memory_limits(0, 256), 0),
        (e.clone().with_lexical_limits(full.scan_steps - 1, 512), 0),
        (
            e.clone().with_lexical_limits(4096, full.evidence.len() - 1),
            0,
        ),
        (e.clone().with_budget(1), 0),
        (e.clone().with_work_limits(2048, 1, 2048), 1),
        (e.clone().with_work_limits(2048, 256, 0), 2),
    ] {
        let t = read(&limited, &mut setup(), raw);
        assert_eq!(t.status, Status::Incomplete);
        assert_eq!(t.plan, Plan::Retry);
        assert!(t.chosen.is_none());
        assert_eq!(t.candidates.len(), expected);
        assert_eq!(t.revision_after, 1);
    }
}

#[test]
fn header_shared_across_supported_predicates_only() {
    let e = Engine::default();
    let mut s = introduced(&e, "กานต์");
    let actor = Entity::Related("friend".into(), 1);
    for (tail, op) in [
        ("เหนื่อย", None),
        ("ชอบชา", Some(Operator::Prefer)),
        ("มีหมาห้าตัว", None),
    ] {
        let t = read(&e, &mut s, &format!("ถ้าพรุ่งนี้กานต์{tail}"));
        assert_eq!(t.plan, Plan::Conditional);
        let c = t.chosen.unwrap();
        let mut scope = vec![Operator::Conditional, Operator::Temporal(Time::Future)];
        scope.extend(op);
        assert_eq!(c.scope, scope);
        assert_eq!(c.act, Act::Hypothesis);
        match c.frame {
            Frame::State { experiencer, .. } if tail == "เหนื่อย" => {
                assert_eq!(experiencer, actor)
            }
            Frame::Interest { actor: a, .. } if tail == "ชอบชา" => assert_eq!(a, actor),
            Frame::Possession(p) if tail == "มีหมาห้าตัว" => {
                assert_eq!(p.roles.owner, actor)
            }
            _ => panic!("ผิดกรอบ {tail}"),
        }
    }
    let q = read(&e, &mut s, "ถ้าพรุ่งนี้ผมจะไปเที่ยวกานต์");
    assert!(q.chosen.is_none() && q.identity_readings.is_empty());
    let t = e.turn(&mut s, "ผมชื่อ«กานต์»");
    assert!(matches!(
        t.chosen.unwrap().frame,
        Frame::Identity {
            actor: Entity::Speaker,
            ..
        }
    ));
    let t = read(&e, &mut s, "ถ้าพรุ่งนี้«กานต์»จะไปเที่ยวสวน");
    assert_eq!(t.status, Status::Ambiguous);
    assert!(t.chosen.is_none());
    s.reset();
    let t = read(&e, &mut s, "ถ้าพรุ่งนี้กานต์จะไปเที่ยวสวน");
    assert!(t.chosen.is_none() && t.identity_readings.is_empty());
}

#[test]
fn header_time_can_belong_to_the_name_instead() {
    use Operator::*;
    let e = Engine::default();
    for reverse in [false, true] {
        let mut names = ["พรุ่งนี้มาลีจะ", "มาลีจะ"];
        if reverse {
            names.reverse();
        }
        let mut s = introduced(&e, names[0]);
        assert_eq!(
            e.turn(&mut s, &format!("เพื่อนผมชื่อ«{}»", names[1])).plan,
            Plan::Named
        );
        let t = read(&e, &mut s, "ถ้าพรุ่งนี้มาลีจะไปเที่ยวสวน");
        assert_eq!(t.status, Status::Ambiguous);
        assert!(t.chosen.is_none() && t.candidates.len() == 3);
        for (name, actor, scope) in [
            (
                "พรุ่งนี้มาลีจะ",
                Entity::Related("friend".into(), if reverse { 2 } else { 1 }),
                vec![Conditional],
            ),
            (
                "มาลีจะ",
                Entity::Related("friend".into(), if reverse { 1 } else { 2 }),
                vec![Conditional, Temporal(Time::Future)],
            ),
            (
                "มาลี",
                Entity::Person("malee".into()),
                vec![Conditional, Temporal(Time::Future), Prospective],
            ),
        ] {
            let c = t.candidates.iter().find(|c| c.scope == scope).unwrap();
            check_motion(&t, c, &actor, name, &scope, "travel", "park");
        }
    }
}

#[test]
fn transfer_direction_and_anchors() {
    let e = Engine::default();
    for (raw, giver, recipient) in [
        ("ผมให้แมวมาลีไป 5 ตัว", "ผม", "มาลี"),
        ("ผมให้แมวแก่มาลีห้าตัว", "ผม", "มาลี"),
        ("มาลีรับแมวจากผมห้าตัว", "ผม", "มาลี"),
        ("มาลีให้แมวผมห้าตัว", "มาลี", "ผม"),
    ] {
        let t = read(&e, &mut Session::default(), raw);
        assert_eq!(t.status, Status::Understood, "{raw}");
        let c = t.chosen.unwrap();
        assert_eq!(c.act, Act::Assert);
        for (role, value) in [
            ("Giver", giver),
            ("Recipient", recipient),
            ("Theme", "แมว"),
            ("Classifier", "ตัว"),
        ] {
            let w = &t.evidence[c
                .anchors
                .iter()
                .find(|a| format!("{:?}", a.role) == role)
                .unwrap()
                .edge];
            assert_eq!(&raw[w.span.clone()], value);
        }
        assert!(
            c.anchors
                .iter()
                .any(|a| a.role == Role::Quantity && t.evidence[a.edge].concept == "5")
        );
        assert!(t.response.contains('5'));
    }
}

#[test]
fn transfer_missing_theme_never_borrows_count() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "ผมมีแมวเจ็ดตัว");
    let t = read(&e, &mut s, "ผมให้มาลีไป 5 ตัว");
    assert_eq!(t.status, Status::Partial);
    assert!(
        t.chosen.is_none()
            && t.partials
                .iter()
                .any(|p| p.anchors.iter().any(|a| a.role == Role::Quantity))
    );
    assert!(t.response.contains("ประโยคเต็ม") && !t.response.contains("แมว"));
}

#[test]
fn transfer_scope_never_changes_balances() {
    use Operator::*;
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "ผมมีแมวเจ็ดตัว");
    e.turn(&mut s, "มาลีมีแมวสองตัว");
    for (prefix, scope) in [
        ("ผม", vec![]),
        ("ผมจะ", vec![Prospective]),
        ("ผมอยาก", vec![Desire]),
        ("ผมไม่ได้", vec![Negate]),
        ("ผมจะไม่", vec![Prospective, Negate]),
        ("ถ้าผม", vec![Conditional]),
    ] {
        let t = read(&e, &mut s, &format!("{prefix}ให้แมวมาลีไปห้าตัว"));
        assert_eq!(t.status, Status::Understood);
        let c = t.chosen.unwrap();
        assert_eq!(c.scope, scope);
        assert_eq!(
            c.act,
            if scope.contains(&Conditional) {
                Act::Hypothesis
            } else {
                Act::Assert
            }
        );
        assert_eq!(t.revision_after, 2);
    }
    assert_eq!(e.turn(&mut s, "ผมมีแมวกี่ตัว").plan, Plan::Recall(7));
    assert_eq!(e.turn(&mut s, "มาลีมีแมวกี่ตัว").plan, Plan::Recall(2));
}

#[test]
fn transfer_optional_quantity_and_question_scope() {
    let e = Engine::default();
    let mut s = Session::default();
    assert!(read(&e, &mut s, "ผมไปเที่ยวสวนหรือยัง").chosen.is_none());
    for (suffix, q, act) in [
        ("", Quantity::Unspecified, Act::Assert),
        ("ศูนย์ตัว", Quantity::Exact(0), Act::Assert),
        ("ห้าตัวหรือยัง", Quantity::Exact(5), Act::AskWhether),
        ("ห้าตัวไหม", Quantity::Exact(5), Act::AskWhether),
    ] {
        let t = read(&e, &mut s, &format!("ผมให้แมวมาลี{suffix}"));
        let c = t.chosen.unwrap();
        assert_eq!(c.act, act);
        assert!(
            matches!(c.frame,Frame::Transfer{quantity,classifier,..} if quantity==q && classifier.is_none()==(q==Quantity::Unspecified))
        );
        assert!(t.response.contains("ยังยืนยัน") && !t.response.contains("บันทึกแล้ว"));
    }
    let t = read(&e, &mut s, "ผมให้แมว");
    assert!(t.chosen.is_none() && t.response.contains("ผู้รับ") && t.response.contains("ประโยคเต็ม"));
}

#[test]
fn transfer_rejects_commands_and_incompatible_slots() {
    let e = Engine::default();
    for raw in [
        "ผมให้มาลีเลี้ยงแมว",
        "ผมให้มาลีดูแมว",
        "ผมให้แมวกินอาหาร",
        "ผมให้มาลีไปเที่ยวสวน",
        "ผมให้แมวมาลีห้าเล่ม",
        "ผมรับแมวแก่มาลีห้าตัว",
        "ผมให้แมวจากมาลีสองตัว",
    ] {
        let t = read(&e, &mut Session::default(), raw);
        assert!(
            t.chosen.is_none()
                && !t
                    .candidates
                    .iter()
                    .any(|c| matches!(c.frame, Frame::Transfer { .. })),
            "{raw}"
        );
    }
}

#[test]
fn transfer_resources_and_party_order() {
    let mut rows = [
        "นที owner river -",
        "นาก noun otter animal",
        "มอบ transitive present_item transfer_out",
        "รับมอบ transitive accept_item transfer_in",
    ];
    for _ in 0..2 {
        let e = Engine::with_resources(&rows.join("\n")).unwrap();
        for name in ["กานต์", "«กานต์»"] {
            for reverse in [false, true] {
                let mut s = introduced(&e, "กานต์");
                let friend = Entity::Related("friend".into(), 1);
                let person = Entity::Person("river".into());
                let (from, to, expected) = if reverse {
                    ("นที", name, (person, friend))
                } else {
                    (name, "นที", (friend, person))
                };
                for raw in [
                    format!("เมื่อวาน{from}มอบนากแก่{to}สามตัว"),
                    format!("เมื่อวาน{to}รับมอบนากจาก{from}สามตัว"),
                ] {
                    let t = read(&e, &mut s, &raw);
                    assert_eq!(t.status, Status::Understood, "{raw}");
                    let c = t.chosen.unwrap();
                    assert_eq!(c.scope, [Operator::Temporal(Time::Past)]);
                    let Frame::Transfer {
                        giver,
                        recipient,
                        theme,
                        quantity,
                        classifier,
                        ..
                    } = c.frame
                    else {
                        panic!()
                    };
                    assert_eq!((giver, recipient), expected);
                    assert_eq!(
                        (theme, quantity, classifier),
                        (
                            "otter".into(),
                            Quantity::Exact(3),
                            Some(Classifier("animal".into()))
                        )
                    );
                    for i in c.edges {
                        let w = &t.evidence[i];
                        assert_eq!(raw[w.span.clone()], w.surface);
                    }
                }
            }
        }
        rows.reverse();
    }
}

#[test]
fn transfer_both_names_compete_before_selection() {
    let e = Engine::default();
    let mut s = introduced(&e, "มาลีจะ");
    e.turn(&mut s, "เพื่อนผมชื่อ«สมชายไป»");
    let raw = "ถ้าพรุ่งนี้มาลีจะให้แมวสมชายไปห้าตัว";
    let t = read(&e, &mut s, raw);
    assert_eq!(t.status, Status::Ambiguous);
    assert!(t.chosen.is_none());
    assert_eq!(t.candidates.len(), 4);
    for giver in [
        Entity::Person("malee".into()),
        Entity::Related("friend".into(), 1),
    ] {
        for recipient in [
            Entity::Person("somchai".into()),
            Entity::Related("friend".into(), 2),
        ] {
            assert!(t.candidates.iter().any(|c|matches!(&c.frame,Frame::Transfer{giver:g,recipient:r,..} if g==&giver && r==&recipient)&& c.scope.contains(&Operator::Prospective)==matches!(giver,Entity::Person(_))));
        }
    }
    let q = read(&e, &mut s, "ถ้าพรุ่งนี้«มาลีจะ»ให้แมว«สมชายไป»ห้าตัว");
    assert_eq!(
        q.chosen.unwrap().scope,
        [Operator::Conditional, Operator::Temporal(Time::Future)]
    );
    for limited in [
        e.clone().with_lexical_limits(4096, t.evidence.len() - 1),
        e.clone().with_budget(t.steps - 1),
        e.clone().with_memory_limits(0, 256),
        e.clone().with_memory_limits(t.memory_steps - 1, 256),
        e.clone().with_work_limits(2048, 1, 2048),
        e.clone().with_work_limits(2048, 256, 0),
    ] {
        let r = read(&limited, &mut s, raw);
        assert!(r.chosen.is_none() && r.plan == Plan::Retry && r.status == Status::Incomplete);
    }
}

#[test]
fn transfer_duplicate_parties_and_session_isolation() {
    let e = Engine::default();
    let mut s = introduced(&e, "หยก");
    e.turn(&mut s, "เพื่อนผมชื่อ«ฝน»");
    let raw = "หยกให้แมวแก่ฝนสองตัว";
    let t = read(&e, &mut s, raw);
    assert!(matches!(
        t.chosen.unwrap().frame,
        Frame::Transfer {
            giver: Entity::Related(_, 1),
            recipient: Entity::Related(_, 2),
            ..
        }
    ));
    assert!(read(&e, &mut Session::default(), raw).chosen.is_none());
    for name in ["ฝน", "หยก"] {
        e.turn(&mut s, &format!("เพื่อนผมชื่อ«{name}»"));
        for q in [raw, "«หยก»ให้แมวแก่«ฝน»สองตัว"] {
            let t = read(&e, &mut s, q);
            assert_eq!(t.status, Status::Ambiguous);
            assert!(t.chosen.is_none());
            assert_eq!(t.identity_readings.len(), if name == "ฝน" { 3 } else { 4 });
        }
    }
    s.reset();
    assert!(read(&e, &mut s, raw).chosen.is_none());
}

#[test]
fn transfer_preserves_proof_and_dispute_without_authority() {
    let e = Engine::default();
    let mut s = Session::default();
    let raw = "ผมให้แมวมาลีไปห้าตัว";
    e.turn(&mut s, "ผมมีแมวเจ็ดตัว");
    let proof = e.turn(&mut s, "ผมมีสัตว์รวมกี่ตัว").reasoning.unwrap();
    read(&e, &mut s, raw);
    assert_eq!(
        e.turn(&mut s, "ทำไมถึงเป็นเจ็ด").reasoning.unwrap().trace,
        proof.trace
    );
    e.turn(&mut s, "ผมมีแมวหกตัว");
    assert_eq!(e.turn(&mut s, "ผมไม่มีแมวหกตัว").plan, Plan::Dispute);
    assert!(s.pending().is_some());
    assert_eq!(read(&e, &mut s, raw).status, Status::Understood);
    assert!(s.pending().is_none());
    assert_eq!(e.turn(&mut s, "สามตัว").revision_after, 3);
    let q = e.turn(&mut s, "ผมมีแมวกี่ตัว");
    assert!(matches!(q.count_after, Some(CountStatus::Disputed { .. })));
}

#[test]
fn transfer_bare_party_cannot_hide_a_predicate() {
    let e = Engine::default();
    for name in ["กินอาหาร", "ไปเที่ยวสวน"] {
        let mut s = introduced(&e, name);
        let t = read(&e, &mut s, &format!("ผมให้แมว{name}"));
        assert_eq!(t.status, Status::Ambiguous);
        assert!(t.chosen.is_none() && t.response.contains("«"));
        let explicit = read(&e, &mut s, &format!("ผมให้แมว«{name}»"));
        assert!(matches!(
            explicit.chosen.unwrap().frame,
            Frame::Transfer {
                recipient: Entity::Related(_, 1),
                ..
            }
        ));
    }
}

#[test]
fn transfer_temporal_names_in_either_role() {
    let e = Engine::default();
    for (name, raw, giving) in [
        ("พรุ่งนี้มาลี", "ถ้าพรุ่งนี้มาลีให้แมวผมห้าตัว", true),
        ("มาลีพรุ่งนี้", "ผมให้แมวมาลีพรุ่งนี้", false),
    ] {
        let mut s = introduced(&e, name);
        let t = read(&e, &mut s, raw);
        assert_eq!(t.status, Status::Ambiguous);
        assert!(t.chosen.is_none() && t.candidates.len() == 2);
        for c in t.candidates {
            let Frame::Transfer {
                giver, recipient, ..
            } = c.frame
            else {
                panic!()
            };
            let expected = if c.scope.contains(&Operator::Temporal(Time::Future)) {
                Entity::Person("malee".into())
            } else {
                Entity::Related("friend".into(), 1)
            };
            assert_eq!(if giving { giver } else { recipient }, expected);
        }
    }
}

#[test]
fn predicate_competition_requires_complete_activity_path() {
    let e = Engine::default();
    let mut s = introduced(&e, "นอนพักผ่อน");
    for suffix in ["", "ห้าตัว"] {
        let t = read(&e, &mut s, &format!("ผมให้แมวนอนพักผ่อน{suffix}"));
        for w in ["นอน", "พักผ่อน"] {
            assert!(
                t.evidence
                    .iter()
                    .any(|x| x.class == Class::Activity && x.surface == w)
            );
        }
        assert_eq!(t.status, Status::Ambiguous);
        assert!(t.chosen.is_none() && t.issues.contains(&ReferenceIssue::CompetingIntent));
        assert_eq!(t.revision_after, 1);
    }
}

#[test]
fn predicate_fragment_is_not_a_competitor() {
    let e = Engine::default();
    for name in [
        "กินเพลง",
        "อ่านข้าว",
        "นอนดารา",
        "มาลีฟ้า",
        "เดินริมรุ้ง",
        "อ่านฟ้า",
        "ไปเที่ยวรุ้ง",
    ] {
        let t = read(&e, &mut introduced(&e, name), &format!("ผมให้แมว{name}"));
        assert_eq!(t.status, Status::Understood, "{name}");
        assert!(matches!(
            t.chosen.unwrap().frame,
            Frame::Transfer {
                recipient: Entity::Related(_, 1),
                ..
            }
        ));
    }
}

#[test]
fn predicate_completion_answers_first() {
    let t = read(
        &Engine::default(),
        &mut Session::default(),
        "ผมให้แมวมาลีห้าตัวหรือยัง",
    );
    assert_eq!(t.chosen.unwrap().act, Act::AskWhether);
    assert!(t.response.starts_with("ยังยืนยันการส่งมอบไม่ได้") && t.response.contains("ข้อมูล"));
}

#[test]
fn predicate_unknown_event_needs_neutral_request() {
    let e = Engine::default();
    for raw in [
        "ผมให้มาลีเลี้ยงแมว",
        "ผมให้มาลีดูแมว",
        "ผมให้แมวกินอาหาร",
        "ผมให้มาลีไปเที่ยวสวน",
    ] {
        let t = read(&e, &mut Session::default(), raw);
        assert!(t.chosen.is_none() && t.response.contains("ประโยคเต็ม"));
        assert!(
            !["สิ่งของ", "ผู้ให้", "ผู้รับ"]
                .iter()
                .any(|w| t.response.contains(w))
        );
    }
}

#[test]
fn predicate_unmarked_incomplete_event_does_not_presume_theme() {
    let e = Engine::default();
    for raw in ["ผมให้มาลีไป", "ผมให้มาลี"] {
        let t = read(&e, &mut Session::default(), raw);
        assert!(
            t.chosen.is_none() && t.response.contains("ประโยคเต็ม") && !t.response.contains("สิ่งของ")
        );
    }
}

#[test]
fn predicate_resource_matrix_and_explicit_boundaries() {
    let mut rows = [
        "ร้องรำ activity dance -",
        "ทำครัว activity cook -",
        "ชม transitive watch visual",
        "ละคร object drama visual",
        "นที owner river -",
        "นาก noun otter animal",
    ];
    for _ in 0..2 {
        let e = Engine::with_resources(&rows.join("\n")).unwrap();
        for (name, conflict) in [
            ("ร้องรำทำครัว", true),
            ("ทำครัวร้องรำ", true),
            ("ร้องรำ ทำครัว", true),
            ("ชมละคร", true),
            ("ชมเพลง", false),
            ("ชมละครรุ้ง", false),
            ("ไปสวน", true),
            ("นที", false),
        ] {
            let mut s = if name == "นที" {
                Session::default()
            } else {
                introduced(&e, name)
            };
            for (word, explicit) in [
                (name.to_string(), false),
                (format!("«{name}»"), true),
                (format!("แก่{name}"), true),
            ] {
                let raw = format!("ถ้าพรุ่งนี้ผมจะให้นาก{word}สองตัว");
                let t = read(&e, &mut s, &raw);
                if conflict && !explicit {
                    assert_eq!(t.status, Status::Ambiguous, "{raw}");
                    assert!(t.chosen.is_none() && t.work.grouping > 0);
                } else {
                    assert_eq!(t.status, Status::Understood, "{raw}");
                    let c = t.chosen.unwrap();
                    assert_eq!(
                        c.scope,
                        [
                            Operator::Conditional,
                            Operator::Temporal(Time::Future),
                            Operator::Prospective
                        ]
                    );
                    let expected = if name == "นที" {
                        Entity::Person("river".into())
                    } else {
                        Entity::Related("friend".into(), 1)
                    };
                    assert!(
                        matches!(c.frame,Frame::Transfer{recipient,quantity:Quantity::Exact(2),..} if recipient==expected)
                    );
                }
            }
        }
        rows.reverse();
    }
}

#[test]
fn predicate_budget_before_and_after_transfer_discovery() {
    let e = Engine::default();
    let mut s = introduced(&e, "เดินพักผ่อน");
    let raw = "ผมให้แมวเดินพักผ่อน";
    let full = read(&e, &mut s, raw);
    assert_eq!(full.status, Status::Ambiguous);
    for (limited, count) in [
        (e.clone().with_budget(1), 0),
        (e.clone().with_memory_limits(0, 256), 0),
        (
            e.clone().with_lexical_limits(4096, full.evidence.len() - 1),
            0,
        ),
        (e.clone().with_work_limits(2048, 256, 0), 1),
    ] {
        let t = read(&limited, &mut s, raw);
        assert_eq!(t.status, Status::Incomplete);
        assert_eq!(t.candidates.len(), count);
        assert!(t.chosen.is_none() && t.plan == Plan::Retry && t.revision_after == 1);
    }
}

#[test]
fn scoped_party_desire_competes_before_selection() {
    let e = Engine::default();
    let mut s = introduced(&e, "อยากกินอาหาร");
    let t = read(&e, &mut s, "ผมให้แมวอยากกินอาหาร");
    for (class, span) in [
        (Class::Label, 24..60),
        (Class::Operator, 24..36),
        (Class::Transitive, 36..45),
        (Class::Object, 45..60),
    ] {
        assert!(
            t.evidence
                .iter()
                .any(|w| w.class == class && w.span == span)
        );
    }
    assert_eq!(t.status, Status::Ambiguous);
    assert!(t.chosen.is_none() && t.issues.contains(&ReferenceIssue::CompetingIntent));
    assert!(t.candidates.iter().any(|c| matches!(
        c.frame,
        Frame::Transfer {
            recipient: Entity::Related(_, 1),
            ..
        }
    ) && c.scope.is_empty()));
    assert_eq!(s.revision(), 1);
}

#[test]
fn scoped_party_motion_uses_inner_scope() {
    let e = Engine::default();
    for name in [
        "อยากไปเที่ยวสวน",
        "อาจจะไปเที่ยวสวน",
        "จะไม่กินอาหาร",
        "ชอบกินอาหารมาก",
        "กินอาหารได้",
        "เมื่อวานกินอาหาร",
    ] {
        let t = read(&e, &mut introduced(&e, name), &format!("ผมให้แมว{name}"));
        assert_eq!(t.status, Status::Ambiguous, "{name}");
        assert!(t.chosen.is_none());
    }
}

#[test]
fn scoped_party_incomplete_negation_is_not_a_predicate() {
    let e = Engine::default();
    for name in [
        "ไม่กินเพลง",
        "ไม่กินเค้ก",
        "อยากกินเพลง",
        "อยากกินเค้ก",
        "จะรุ้ง",
        "อยาก",
        "กินอาหารมาก",
        "อยากอยากกินอาหาร",
    ] {
        let t = read(&e, &mut introduced(&e, name), &format!("ผมให้แมว{name}"));
        assert_eq!(t.status, Status::Understood, "{name}");
        assert!(matches!(
            t.chosen.unwrap().frame,
            Frame::Transfer {
                recipient: Entity::Related(_, 1),
                ..
            }
        ));
    }
}

#[test]
fn scoped_party_positive_controls() {
    let e = Engine::default();
    let mut s = introduced(&e, "อยากกินอาหาร");
    for raw in ["ผมให้แมวแก่«อยากกินอาหาร»", "ผมให้แมว«อยากกินอาหาร»"]
    {
        let t = read(&e, &mut s, raw);
        assert!(matches!(
            t.chosen.unwrap().frame,
            Frame::Transfer {
                giver: Entity::Speaker,
                recipient: Entity::Related(_, 1),
                ..
            }
        ));
    }
    let t = e.turn(&mut s, "ผมอยากกินอาหาร");
    let c = t.chosen.unwrap();
    assert_eq!(c.scope, [Operator::Desire]);
    assert!(
        matches!(c.frame,Frame::Event{actor:Entity::Speaker,activity,argument:Some(Argument::Object(item))} if activity=="eat" && item=="meal")
    );
}

#[test]
fn scoped_party_matrix_keeps_nested_evidence_separate() {
    use Operator::*;
    let e = Engine::default();
    for (name, ops) in [
        ("กินอาหาร", vec![]),
        ("อยากกินอาหาร", vec![Desire]),
        ("ไม่กินอาหาร", vec![Negate]),
        ("จะไม่กินอาหาร", vec![Prospective, Negate]),
        ("อยากไปเที่ยวสวน", vec![Desire]),
        ("อาจจะไปเที่ยวสวน", vec![Possible, Prospective]),
        ("เมื่อวานกินอาหาร", vec![Temporal(Time::Past)]),
        ("กินอาหารได้", vec![Can]),
        ("ชอบกินอาหารมาก", vec![Intensity(Degree::High), Prefer]),
        ("อยากนอน", vec![Desire]),
        ("ไม่ได้ไปเที่ยวสวน", vec![Negate]),
    ] {
        let main = e.turn(&mut Session::default(), &format!("ผม{name}"));
        assert_eq!(main.chosen.unwrap().scope, ops, "{name}");
        let mut s = introduced(&e, name);
        let t = read(&e, &mut s, &format!("ถ้าพรุ่งนี้ผมจะให้แมว{name}ห้าตัว"));
        assert_eq!(t.status, Status::Ambiguous, "{name}");
        assert!(t.chosen.is_none() && !t.predicate_readings.is_empty());
        for r in &t.predicate_readings {
            assert_eq!(t.evidence[r.subject].concept, "cat");
            assert_eq!(r.scope, ops, "{name}");
            let mut span = String::new();
            for &i in &r.edges {
                let w = &t.evidence[i];
                span.push_str(&t.input[w.span.clone()]);
            }
            assert_eq!(span, name);
        }
        for c in &t.candidates {
            assert_eq!(c.scope, [Conditional, Temporal(Time::Future), Prospective]);
            assert_eq!(c.act, Act::Hypothesis);
        }
        for label in [format!("«{name}»"), format!("แก่{name}")] {
            let q = read(&e, &mut s, &format!("ผมให้แมว{label}"));
            assert!(q.predicate_readings.is_empty());
            assert!(matches!(
                q.chosen.unwrap().frame,
                Frame::Transfer {
                    recipient: Entity::Related(_, 1),
                    ..
                }
            ));
        }
    }
}

#[test]
fn scoped_party_transfer_changes_resources_and_introduction_order() {
    let mut rows = [
        "นที owner river -",
        "นาก noun otter animal",
        "ชม transitive watch visual",
        "ละคร object drama visual",
        "ใคร่ operator desire -",
    ];
    for _ in 0..2 {
        let e = Engine::with_resources(&rows.join("\n")).unwrap();
        for reverse in [false, true] {
            let mut names = ["ใคร่ชมละคร", "หยก"];
            if reverse {
                names.reverse()
            }
            let mut s = introduced(&e, names[0]);
            e.turn(&mut s, &format!("เพื่อนผมชื่อ«{}»", names[1]));
            for (from, actor, item, n) in [
                ("นที", Entity::Person("river".into()), "นาก", 3),
                (
                    "หยก",
                    Entity::Related("friend".into(), if reverse { 1 } else { 2 }),
                    "หมา",
                    7,
                ),
            ] {
                for explicit in [false, true] {
                    let label = if explicit {
                        "«ใคร่ชมละคร»"
                    } else {
                        "ใคร่ชมละคร"
                    };
                    let t = read(&e, &mut s, &format!("{from}ให้{item}{label}{n}ตัว"));
                    assert_eq!(
                        t.status,
                        if explicit {
                            Status::Understood
                        } else {
                            Status::Ambiguous
                        },
                        "{}",
                        t.input
                    );
                    assert_eq!(t.chosen.is_some(), explicit);
                    assert!(t.candidates.iter().any(|c|matches!(&c.frame,Frame::Transfer{giver,recipient:Entity::Related(_,id),quantity:Quantity::Exact(count),..} if giver==&actor && *id==if reverse{2}else{1} && *count==n)));
                    if !explicit {
                        assert_eq!(t.predicate_readings[0].scope, [Operator::Desire]);
                    }
                }
            }
        }
        rows.reverse();
    }
}

#[test]
fn scoped_party_budget_blocks_even_after_competition() {
    let e = Engine::default();
    let mut s = introduced(&e, "อาจจะไปเที่ยวสวน");
    let raw = "ผมให้แมวอาจจะไปเที่ยวสวน";
    let full = read(&e, &mut s, raw);
    assert_eq!(full.predicate_readings.len(), 2);
    for (limited, candidates, readings) in [
        (e.clone().with_budget(1), 0, 0),
        (e.clone().with_memory_limits(0, 256), 0, 0),
        (
            e.clone().with_lexical_limits(4096, full.evidence.len() - 1),
            0,
            0,
        ),
        (e.clone().with_work_limits(2048, 256, 0), 1, 0),
        (e.clone().with_work_limits(2048, 256, 1), 1, 1),
    ] {
        let t = read(&limited, &mut s, raw);
        assert_eq!((t.status, t.plan), (Status::Incomplete, Plan::Retry));
        assert!(t.chosen.is_none() && t.revision_after == 1 && t.proof_source.is_none());
        assert_eq!(
            (t.candidates.len(), t.predicate_readings.len()),
            (candidates, readings)
        );
    }
}

#[test]
fn scoped_party_compatibility_unknown_and_duplicate() {
    let e = Engine::default();
    for (name, object) in [("อยากกินเพลง", true), ("อยากกินเค้ก", false)]
    {
        let mut s = introduced(&e, name);
        let t = read(&e, &mut s, &format!("ผมให้แมว{name}"));
        assert_eq!(t.status, Status::Understood);
        assert_eq!(
            t.evidence
                .iter()
                .any(|w| w.class == Class::Object && w.compatibility.as_deref() == Some("audio")),
            object
        );
        assert_eq!(t.work.grouping > 0, object);
        assert!(t.predicate_readings.is_empty());
    }
    let mut s = Session::default();
    let intro = "เพื่อนผมชื่อ«อยากกินอาหาร»";
    let raw = "ผมให้แมว«อยากกินอาหาร»";
    assert!(read(&e, &mut s, raw).chosen.is_none());
    e.turn(&mut s, intro);
    e.turn(&mut s, intro);
    let t = read(&e, &mut s, raw);
    assert!(t.chosen.is_none() && t.issues.contains(&ReferenceIssue::CompetingActors));
    s.reset();
    assert!(read(&e, &mut s, raw).chosen.is_none());
}

#[test]
fn scoped_party_cannot_rewrite_counts_or_replace_proof() {
    let e = Engine::default();
    let mut s = introduced(&e, "อยากกินอาหาร");
    e.turn(&mut s, "ผมมีแมวหกตัว");
    e.turn(&mut s, "ผมมีแมวเจ็ดตัว");
    let prior = e.turn(&mut s, "ผมมีสัตว์รวมกี่ตัว").reasoning.unwrap();
    let raw = "ผมให้แมวอยากกินอาหารห้าตัว";
    let t = read(&e, &mut s, raw);
    assert!(t.status == Status::Ambiguous && t.proof_source.is_none());
    assert_eq!(
        e.turn(&mut s, "ทำไมถึงเป็นเจ็ด").reasoning.unwrap().trace,
        prior.trace
    );
    assert_eq!(e.turn(&mut s, "ผมไม่มีแมวเจ็ดตัว").plan, Plan::Dispute);
    let t = read(&e, &mut s, raw);
    assert!(t.chosen.is_none() && s.pending().is_none());
    assert_eq!(e.turn(&mut s, "สามตัว").revision_after, 4);
    assert!(matches!(
        e.turn(&mut s, "ผมมีแมวกี่ตัว").count_after,
        Some(CountStatus::Disputed { .. })
    ));
}

#[test]
fn setting_public_contrasts() {
    let e = Engine::default();
    for raw in [
        "บ้านผมฝนตกหนัก",
        "บ้านมาลีร้อนมาก",
        "บ้านผมเลี้ยงแมวสองตัว",
        "ผมเลี้ยงแมวสองตัว",
        "บ้านผมร้อนมาก",
        "ฝนตก",
    ] {
        let t = read(&e, &mut Session::default(), raw);
        assert_eq!(t.status, Status::Understood, "{raw}");
        assert!(t.chosen.is_some());
    }
}
#[test]
fn temperature_person() {
    for raw in ["ผมร้อนมาก", "มาลีร้อนมาก"] {
        let t = Engine::default().turn(&mut Session::default(), raw);
        assert_eq!(t.status, Status::Understood);
        assert_eq!(t.revision_after, 1);
    }
}
#[test]
fn setting_count_control() {
    let t = Engine::default().turn(&mut Session::default(), "ผมมีแมวสองตัว");
    assert_eq!(t.revision_after, 1);
    assert!(matches!(
        t.chosen.unwrap().frame,
        Frame::Possession(Possession {
            quantity: Quantity::Exact(2),
            ..
        })
    ));
}

fn setting_choice(t: &Turn) -> &Candidate {
    assert_eq!(t.status, Status::Understood, "{} {:?}", t.input, t.issues);
    let c = t.chosen.as_ref().unwrap();
    assert_eq!(t.candidates.as_slice(), std::slice::from_ref(c));
    assert_eq!(c.decision, Decision::Selected);
    assert!(c.fact_turn.is_none() && t.plan != Plan::Retry);
    for a in &c.anchors {
        let w = &t.evidence[a.edge];
        assert_eq!(t.input[w.span.clone()], w.surface);
        assert!(c.edges.contains(&a.edge));
        assert!(!matches!(
            a.role,
            Role::Actor | Role::Experiencer | Role::Destination
        ));
    }
    c
}

#[test]
fn setting_scope_and_factuality() {
    use Operator::*;
    let e = Engine::default();
    for (raw, scope, act) in [
        ("ฝนตก", vec![], Act::Assert),
        ("บ้านผมฝนตกหนัก", vec![Intensity(Degree::High)], Act::Assert),
        (
            "วันนี้บ้านผมฝนตกหนัก",
            vec![Temporal(Time::Today), Intensity(Degree::High)],
            Act::Assert,
        ),
        ("บ้านผมฝนไม่ตก", vec![Negate], Act::Assert),
        (
            "พรุ่งนี้บ้านผมฝนจะตก",
            vec![Temporal(Time::Future), Prospective],
            Act::Assert,
        ),
        ("เมื่อวานบ้านผมฝนตก", vec![Temporal(Time::Past)], Act::Assert),
        ("ถ้าบ้านผมฝนตก", vec![Conditional], Act::Hypothesis),
        ("บ้านผมฝนอาจจะตก", vec![Possible, Prospective], Act::Assert),
        ("บ้านผมฝนตกหรือยัง", vec![], Act::AskWhether),
    ] {
        let t = read(&e, &mut Session::default(), raw);
        let c = setting_choice(&t);
        assert_eq!(
            c.frame,
            Frame::NaturalEvent {
                location: (raw != "ฝนตก").then(|| Location {
                    place: "home".into(),
                    associate: Entity::Speaker
                }),
                phenomenon: "rain".into(),
                predicate: "fall".into()
            }
        );
        assert_eq!(c.scope, scope);
        assert_eq!(c.act, act);
        if act == Act::AskWhether {
            assert!(t.response.contains("หรือยัง") && t.response.contains("ไม่มีข้อมูล"))
        }
    }
}

#[test]
fn setting_person_and_place_do_not_share_state() {
    use Operator::*;
    let e = Engine::default();
    let mut s = introduced(&e, "กานต์");
    let person = Entity::Related("friend".into(), 1);
    for (raw, scope) in [
        ("บ้านกานต์ร้อนมาก", vec![Intensity(Degree::High)]),
        (
            "วันนี้บ้านกานต์ร้อนมาก",
            vec![Temporal(Time::Today), Intensity(Degree::High)],
        ),
        ("บ้านกานต์ไม่ร้อน", vec![Negate]),
    ] {
        let t = read(&e, &mut s, raw);
        let c = setting_choice(&t);
        assert_eq!(c.scope, scope);
        assert_eq!(
            c.frame,
            Frame::EnvironmentalState {
                location: Location {
                    place: "home".into(),
                    associate: person.clone()
                },
                condition: "hot".into()
            }
        );
        assert!(
            c.anchors
                .iter()
                .any(|a| a.role == Role::Associate && t.evidence[a.edge].surface == "กานต์")
        );
    }
    let t = e.turn(&mut s, "กานต์ร้อนมาก");
    assert_eq!(t.revision_after, 2);
    let c = t.chosen.unwrap();
    assert_eq!(
        c.frame,
        Frame::State {
            experiencer: person,
            condition: "hot".into()
        }
    );
    assert!(c.anchors.iter().any(|a| a.role == Role::Experiencer));
    read(&e, &mut s, "บ้านกานต์ไม่ร้อน");
    s.reset();
    for mut other in [s, Session::default()] {
        assert!(read(&e, &mut other, "บ้านกานต์ร้อนมาก").chosen.is_none());
    }
}

#[test]
fn setting_care_counts_stay_separate() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "ผมมีแมวเจ็ดตัว");
    e.turn(&mut s, "มาลีมีแมวสองตัว");
    for (raw, context, n) in [
        (
            "ผมเลี้ยงแมวสองตัว",
            CareContext::Individual(Entity::Speaker),
            2,
        ),
        (
            "บ้านผมเลี้ยงแมวสามตัว",
            CareContext::Household(Location {
                place: "home".into(),
                associate: Entity::Speaker,
            }),
            3,
        ),
        (
            "บ้านมาลีเลี้ยงแมวห้าตัว",
            CareContext::Household(Location {
                place: "home".into(),
                associate: Entity::Person("malee".into()),
            }),
            5,
        ),
    ] {
        let t = read(&e, &mut s, raw);
        let c = setting_choice(&t);
        assert_eq!(c.anchors.iter().any(|a| a.role == Role::Caretaker), n == 2);
        assert_eq!(
            c.frame,
            Frame::Caretaking {
                context,
                activity: "raise".into(),
                theme: "cat".into(),
                quantity: Quantity::Exact(n),
                classifier: Some(Classifier("animal".into()))
            }
        );
        assert_eq!(t.revision_after, 2);
    }
    assert_eq!(e.turn(&mut s, "ผมมีแมวกี่ตัว").plan, Plan::Recall(7));
    assert_eq!(e.turn(&mut s, "มาลีมีแมวกี่ตัว").plan, Plan::Recall(2));
}

#[test]
fn setting_resources_and_order() {
    let e=Engine::with_resources("เรือน place lodge household\nอบอ้าว state muggy ambient\nฟูมฟัก transitive foster care_animal\nลูกเห็บ object hail weather_ice\nโปรย transitive shower weather_ice").unwrap();
    for names in [["แก้ว", "นิล"], ["นิล", "แก้ว"]] {
        let mut s = Session::default();
        for n in names {
            assert_eq!(e.turn(&mut s, &format!("เพื่อนผมชื่อ«{n}»")).plan, Plan::Named)
        }
        for (i, name) in names.iter().enumerate() {
            let loc = Location {
                place: "lodge".into(),
                associate: Entity::Related("friend".into(), 1 + i as u64),
            };
            for (degree, d) in [("มาก", Degree::High), ("นิดหน่อย", Degree::Low)]
            {
                let t = read(&e, &mut s, &format!("เรือน{name}อบอ้าว{degree}"));
                let c = setting_choice(&t);
                assert_eq!(c.scope, [Operator::Intensity(d)]);
                assert_eq!(
                    c.frame,
                    Frame::EnvironmentalState {
                        location: loc.clone(),
                        condition: "muggy".into()
                    }
                );
            }
            for n in [2, 7] {
                let t = read(&e, &mut s, &format!("เรือน{name}ฟูมฟักหมา{n}ตัว"));
                assert_eq!(
                    setting_choice(&t).frame,
                    Frame::Caretaking {
                        context: CareContext::Household(loc.clone()),
                        activity: "foster".into(),
                        theme: "dog".into(),
                        quantity: Quantity::Exact(n),
                        classifier: Some(Classifier("animal".into()))
                    }
                );
            }
            let t = read(&e, &mut s, &format!("เรือน{name}ลูกเห็บโปรย"));
            assert_eq!(
                setting_choice(&t).frame,
                Frame::NaturalEvent {
                    location: Some(loc),
                    phenomenon: "hail".into(),
                    predicate: "shower".into()
                }
            );
        }
    }
    for raw in [
        "บ้านผมลูกเห็บตก",
        "บ้านผมฝนโปรย",
        "ผมฝนตก",
        "สวนผมเลี้ยงแมวสองตัว",
        "บ้านผมเลี้ยงหนังสือสองเล่ม",
        "บ้านผมเลี้ยงแมวสองเล่ม",
        "บ้านผมเหนื่อยมาก",
        "บ้านผมมีแมวสองตัว",
        "บ้านผมรู้สึกร้อนมาก",
    ] {
        let t = read(&e, &mut Session::default(), raw);
        assert!(t.chosen.is_none(), "{raw}");
    }
}

#[test]
fn setting_competing_names_and_limits() {
    let e = Engine::default();
    for raw in ["บ้านมาลีร้อนมาก", "วันนี้บ้านมาลีร้อนมาก", "บ้านมาลีเลี้ยงแมวสองตัว"]
    {
        let mut s = introduced(&e, "บ้านมาลี");
        let t = read(&e, &mut s, raw);
        assert_eq!(t.status, Status::Ambiguous);
        assert_eq!(t.candidates.len(), 2);
        assert!(t.chosen.is_none());
        for role in [
            Role::Location,
            if raw.ends_with("มาก") {
                Role::Experiencer
            } else {
                Role::Caretaker
            },
        ] {
            assert!(
                t.candidates
                    .iter()
                    .any(|c| c.anchors.iter().any(|a| a.role == role))
            );
        }
        for (limited, found) in [
            (e.clone().with_budget(1), false),
            (e.clone().with_budget(t.steps - 1), true),
            (e.clone().with_work_limits(2048, 256, 0), true),
            (e.clone().with_memory_limits(0, 256), false),
            (
                e.clone().with_lexical_limits(4096, t.evidence.len() - 1),
                false,
            ),
        ] {
            let u = read(&limited, &mut s, raw);
            assert_eq!(u.status, Status::Incomplete);
            assert!(u.chosen.is_none() && u.plan == Plan::Retry);
            assert_eq!(!u.candidates.is_empty(), found);
        }
    }
    let mut s = introduced(&e, "บ้านมาลี");
    assert!(matches!(
        e.turn(&mut s, "«บ้านมาลี»ร้อนมาก").chosen.unwrap().frame,
        Frame::State { .. }
    ));
    let mut s = introduced(&e, "บ้านรุ้ง");
    assert!(matches!(
        e.turn(&mut s, "บ้านรุ้งร้อนมาก").chosen.unwrap().frame,
        Frame::State { .. }
    ));
    let mut s = introduced(&e, "เลี้ยงแมว");
    let t = read(&e, &mut s, "ผมให้แมวเลี้ยงแมว");
    assert_eq!(t.status, Status::Ambiguous);
    assert_eq!(t.predicate_readings.len(), 1);
}

#[test]
fn setting_dispute_and_published_proof() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "ผมมีแมวเจ็ดตัว");
    let p = e.turn(&mut s, "ผมมีสัตว์รวมกี่ตัว").reasoning.unwrap();
    read(&e, &mut s, "บ้านผมเลี้ยงแมวสามตัว");
    assert_eq!(
        e.turn(&mut s, "ทำไมถึงเป็นเจ็ด").reasoning.unwrap().trace,
        p.trace
    );
    assert_eq!(e.turn(&mut s, "ผมไม่มีแมวเจ็ดตัว").plan, Plan::Dispute);
    read(&e, &mut s, "บ้านผมฝนตกหรือยัง");
    assert!(s.pending().is_none());
    read(&e, &mut s, "สามตัว");
    assert!(matches!(
        e.turn(&mut s, "ผมมีแมวกี่ตัว").count_after,
        Some(CountStatus::Disputed { .. })
    ));
}

#[test]
fn setting_partial_keeps_unbound_evidence() {
    let e = Engine::default();
    for raw in ["บ้านมาลีเหนื่อยมาก", "วันนี้บ้านผมอากาศแจ่มใส", "บ้านผมเลี้ยงแมวสองเล่ม"]
    {
        let t = read(&e, &mut Session::default(), raw);
        assert_eq!(t.status, Status::Partial, "{raw}");
        assert!(t.chosen.is_none() && t.response.contains("ประโยคเต็ม"));
        assert!(t.partials.iter().any(|p| {
            !p.unexplained.is_empty()
                && p.anchors.iter().any(|a| a.role == Role::Location)
                && !p
                    .anchors
                    .iter()
                    .any(|a| matches!(a.role, Role::Actor | Role::Experiencer))
        }));
    }
}

#[test]
fn setting_ambiguous_associate_and_explicit_boundaries() {
    let e = Engine::default();
    let mut s = introduced(&e, "มาลี");
    for raw in [
        "บ้านมาลีฝนตก",
        "บ้านมาลีร้อนมาก",
        "บ้านมาลีเลี้ยงแมวสองตัว",
        "บ้าน«มาลี»ฝนตก",
    ] {
        let t = read(&e, &mut s, raw);
        assert_eq!(t.status, Status::Ambiguous, "{raw}");
        assert!(t.chosen.is_none());
    }
    let mut s = introduced(&e, "ฝน");
    for raw in ["บ้านฝนฝนตก", "บ้าน«ฝน»ฝนตก", "บ้านฝนร้อนมาก"]
    {
        let t = read(&e, &mut s, raw);
        let c = setting_choice(&t);
        assert!(c.anchors.iter().any(|a| a.role == Role::Associate));
    }
}

#[test]
fn setting_force_is_independent_of_count_and_polarity() {
    let e = Engine::default();
    for (raw, act, scope) in [
        ("บ้านผมไม่ร้อนไหม", Act::AskWhether, vec![Operator::Negate]),
        ("บ้านผมเลี้ยงแมวสองตัวไหม", Act::AskWhether, vec![]),
        (
            "เมื่อวานมาลีไม่ได้เลี้ยงแมวสองตัว",
            Act::Assert,
            vec![Operator::Temporal(Time::Past), Operator::Negate],
        ),
        ("บ้านมาลีฝนไม่ได้ตก", Act::Assert, vec![Operator::Negate]),
        (
            "บ้านผมไม่ค่อยร้อน",
            Act::Assert,
            vec![Operator::Negate, Operator::Intensity(Degree::Attenuated)],
        ),
    ] {
        let t = read(&e, &mut Session::default(), raw);
        let c = setting_choice(&t);
        assert_eq!(c.act, act);
        assert_eq!(c.scope, scope);
        if act == Act::AskWhether {
            assert!(t.response.contains("ไม่มีข้อมูล"))
        }
    }
    // H3-QA-01 ตรวจรายงานจากคำรวมและรักษาหลักฐานทางแยกคำ
    let mut s = Session::default();
    let t = e.turn(&mut s, "ผมเลี้ยงสัตว์");
    assert_eq!((t.status, t.plan), (Status::Understood, Plan::Describe));
    assert_eq!((t.revision_before, t.revision_after), (0, 1));
    assert!(matches!(
        t.chosen.as_ref().unwrap().frame,
        Frame::Event { .. }
    ));
    assert!(t.rules.contains(&"resolve.decomposition"));
    let [support] = t.decompositions.as_slice() else {
        panic!()
    };
    assert_eq!(support.compound_edges, t.chosen.as_ref().unwrap().edges);
    assert_eq!(
        support.reading.frame,
        Frame::Caretaking {
            context: CareContext::Individual(Entity::Speaker),
            activity: "raise".into(),
            theme: "animal".into(),
            quantity: Quantity::Unspecified,
            classifier: None
        }
    );
    assert_eq!(support.reading.decision, Decision::Supporting);
    assert!(
        s.memory()
            .all(|(key, _)| matches!(key, Key::Semantic(_, Predicate::Event(_), _)))
    );
}

mod representation {
    use super::*;
    fn check(raw: &str, act: Act, negative: bool) {
        let mut s = Session::default();
        let t = Engine::default().turn(&mut s, raw);
        assert_eq!(t.status, Status::Understood);
        assert_eq!(
            t.plan,
            if act == Act::Assert {
                Plan::Describe
            } else {
                Plan::Unknown
            }
        );
        assert_eq!((t.context_before, t.context_after), (0, 1));
        assert_eq!(
            (t.revision_before, t.revision_after),
            (0, u64::from(act == Act::Assert))
        );
        assert!(!t.response.contains("ชื่อ") && t.pending.is_none() && t.focus_after.is_none());
        let c = t.chosen.unwrap();
        assert_eq!(
            c.frame,
            Frame::Event {
                actor: Entity::Speaker,
                activity: "keep_pets".into(),
                argument: None
            }
        );
        assert_eq!(c.act, act);
        assert_eq!(
            c.scope,
            if negative {
                vec![Operator::Negate]
            } else {
                vec![]
            }
        );
        assert_eq!(s.memory().count(), usize::from(act == Act::Assert));
        if act == Act::Assert {
            let (k, v) = s.memory().next().unwrap();
            assert_eq!(
                k,
                &Key::Semantic(
                    Entity::Speaker,
                    Predicate::Event(Content::Event("keep_pets".into(), None)),
                    Time::Present
                )
            );
            assert!(v.previous.is_none());
            let Value::Report(r) = &v.current else {
                panic!()
            };
            assert_eq!(r.datum, Datum::Polarity(!negative));
            assert_eq!(r.source, Source::UserReported);
            assert_eq!(r.turn, 1);
            assert_eq!(r.scope, c.scope);
        }
    }
    #[test]
    fn compound_assert() {
        check("ผมเลี้ยงสัตว์", Act::Assert, false)
    }
    #[test]
    fn compound_negate() {
        check("ผมไม่เลี้ยงสัตว์", Act::Assert, true)
    }
    #[test]
    fn compound_question() {
        check("ผมเลี้ยงสัตว์ไหม", Act::AskWhether, false)
    }
    #[test]
    fn compound_history() {
        let e = Engine::default();
        let mut s = Session::default();
        e.turn(&mut s, "ผมเลี้ยงสัตว์");
        e.turn(&mut s, "ผมไม่เลี้ยงสัตว์");
        assert_eq!(s.revision(), 2);
        assert_eq!(s.memory().count(), 1);
        let (_, v) = s.memory().next().unwrap();
        for (value, turn, polarity) in [
            (&v.current, 2, false),
            (v.previous.as_ref().unwrap(), 1, true),
        ] {
            let Value::Report(r) = value else { panic!() };
            assert_eq!(r.turn, turn);
            assert_eq!(r.datum, Datum::Polarity(polarity));
            assert_eq!(r.source, Source::UserReported);
        }
    }
    #[test]
    fn preference_control() {
        let mut s = Session::default();
        let t = Engine::default().turn(&mut s, "ผมชอบเลี้ยงสัตว์");
        assert_eq!(t.status, Status::Understood);
        assert_eq!(s.revision(), 1);
        assert!(matches!(
            s.memory().next().unwrap().0,
            Key::Semantic(Entity::Speaker, Predicate::Preference(_), Time::Present)
        ));
    }
}

const CARE_ROWS: &str = "อุ้ม transitive nurture care_animal\nกระต่าย noun rabbit animal\nอุ้มกระต่าย activity tend care:nurture:rabbit";

#[test]
fn declared_care_validates_kind_ids_units_and_conflicts() {
    for link in [
        "care:raise",
        "care::cat",
        "care:raise:",
        "care:raise:cat:dog",
        "care:Raise:cat",
        "care:raise:Cat",
        "care:missing:cat",
        "care:eat:cat",
        "care:raise:missing",
        "care:raise:malee",
        "care:raise:book",
        "other:raise:cat",
    ] {
        assert!(
            Engine::with_resources(&format!("ถนอม activity tend {link}")).is_err(),
            "{link}"
        );
    }
    for extra in [
        "โอบ activity tend care:nurture:dog",
        "โอบ activity tend care:raise:rabbit",
    ] {
        for rows in [
            format!("{extra}\n{CARE_ROWS}"),
            format!("{CARE_ROWS}\n{extra}"),
        ] {
            assert!(Engine::with_resources(&rows).is_err());
        }
    }
    assert!(Engine::with_resources("โอบ activity tend -").is_ok());
}

#[test]
fn declared_care_transfers_in_both_resource_orders() {
    let mut rows: Vec<_> = CARE_ROWS.lines().collect();
    for _ in 0..2 {
        let e = Engine::with_resources(&rows.join("\n")).unwrap();
        for (raw, actor, ops, act, revision) in [
            ("ผมอุ้มกระต่าย", Entity::Speaker, vec![], Act::Assert, 1),
            (
                "เมื่อวานมาลีไม่อุ้มกระต่าย",
                Entity::Person("malee".into()),
                vec![Operator::Temporal(Time::Past), Operator::Negate],
                Act::Assert,
                1,
            ),
            ("ผมอุ้มกระต่ายไหม", Entity::Speaker, vec![], Act::AskWhether, 0),
            (
                "ถ้าผมอุ้มกระต่าย",
                Entity::Speaker,
                vec![Operator::Conditional],
                Act::Hypothesis,
                0,
            ),
            (
                "ผมอาจจะอุ้มกระต่าย",
                Entity::Speaker,
                vec![Operator::Possible, Operator::Prospective],
                Act::Assert,
                0,
            ),
        ] {
            let mut s = Session::default();
            let t = e.turn(&mut s, raw);
            assert_eq!(t.status, Status::Understood, "{raw}");
            assert_eq!(t.revision_after, revision);
            assert_eq!(s.memory().count(), revision as usize);
            assert!(
                !t.response.contains("ชื่อ")
                    && t.pending.is_none()
                    && t.focus_after.is_none()
                    && t.reasoning.is_none()
            );
            let c = t.chosen.as_ref().unwrap();
            assert_eq!(
                c.frame,
                Frame::Event {
                    actor: actor.clone(),
                    activity: "tend".into(),
                    argument: None
                }
            );
            // อาจจะ มีทั้งขอบเดียวและ อาจ + จะ ต้องเก็บคู่หลักฐานของทั้งสองทาง
            let expected = if raw == "ผมอาจจะอุ้มกระต่าย" {
                2
            } else {
                1
            };
            assert_eq!(t.decompositions.len(), expected);
            assert_eq!(c.alternatives.len() + 1, expected);
            for edges in std::iter::once(&c.edges).chain(c.alternatives.iter()) {
                let support = t
                    .decompositions
                    .iter()
                    .find(|d| &d.compound_edges == edges)
                    .unwrap();
                let r = &support.reading;
                assert_eq!(
                    r.frame,
                    Frame::Caretaking {
                        context: CareContext::Individual(actor.clone()),
                        activity: "nurture".into(),
                        theme: "rabbit".into(),
                        quantity: Quantity::Unspecified,
                        classifier: None
                    }
                );
                for path in [c, r] {
                    assert_eq!(path.scope, ops);
                    assert_eq!(path.act, act);
                    for a in &path.anchors {
                        let w = &t.evidence[a.edge];
                        assert_eq!(raw[w.span.clone()], w.surface);
                    }
                }
                assert!(
                    r.anchors
                        .iter()
                        .any(|a| a.role == Role::Theme && t.evidence[a.edge].surface == "กระต่าย")
                );
            }
        }
        rows.reverse();
    }
}

#[test]
fn no_equivalence_from_shared_surface_partial_overlap_or_transitivity() {
    for link in ["-", "care:raise:rabbit", "care:nurture:dog"] {
        let e = Engine::with_resources(&CARE_ROWS.replace("care:nurture:rabbit", link)).unwrap();
        let t = read(&e, &mut Session::default(), "ผมอุ้มกระต่าย");
        assert_eq!(t.status, Status::Ambiguous);
        assert!(t.decompositions.is_empty() && t.chosen.is_none() && !t.response.contains("ชื่อ"));
    }
    let e = Engine::with_resources(&format!(
        "{CARE_ROWS}\nอุ้มกระต่าย activity protect care:nurture:rabbit"
    ))
    .unwrap();
    let t = read(&e, &mut Session::default(), "ผมอุ้มกระต่าย");
    assert_eq!(t.status, Status::Ambiguous);
    assert_eq!(t.candidates.len(), 3);
    assert!(t.chosen.is_none() && t.decompositions.is_empty());
    let e = Engine::with_resources(&format!("{CARE_ROWS}\nกระต่าย noun bunny animal")).unwrap();
    let t = read(&e, &mut Session::default(), "ผมอุ้มกระต่าย");
    assert_eq!(t.status, Status::Ambiguous);
    assert_eq!(t.decompositions.len(), 1);
    assert!(
        t.candidates
            .iter()
            .any(|c| matches!(&c.frame,Frame::Caretaking{theme,..} if theme=="bunny"))
    );
}

#[test]
fn care_refinement_never_borrows_event_authority() {
    let e = Engine::default();
    for (raw, theme, n, house) in [
        ("ผมเลี้ยงสัตว์สองตัว", "animal", Some(2), false),
        ("ผมเลี้ยงแมว", "cat", None, false),
        ("ผมเลี้ยงแมวสองตัว", "cat", Some(2), false),
        ("ผมเลี้ยงหมา", "dog", None, false),
        ("ผมไม่เลี้ยงแมว", "cat", None, false),
        ("บ้านผมเลี้ยงสัตว์", "animal", None, true),
        ("บ้านผมเลี้ยงแมวสองตัว", "cat", Some(2), true),
        ("ผมเลี้ยง สัตว์", "animal", None, false),
    ] {
        let t = read(&e, &mut Session::default(), raw);
        let c = setting_choice(&t);
        assert!(t.decompositions.is_empty());
        let Frame::Caretaking {
            context,
            theme: item,
            quantity,
            classifier,
            ..
        } = &c.frame
        else {
            panic!("{raw}")
        };
        assert_eq!(matches!(context, CareContext::Household(_)), house);
        assert_eq!(theme, item);
        assert_eq!(*quantity, n.map_or(Quantity::Unspecified, Quantity::Exact));
        assert_eq!(*classifier, n.map(|_| Classifier("animal".into())));
        assert_eq!(c.scope.contains(&Operator::Negate), raw == "ผมไม่เลี้ยงแมว");
    }
}

#[test]
fn compound_preserves_counts_disputes_and_sessions() {
    let e = Engine::default();
    let mut s = Session::default();
    for raw in ["ผมมีแมวเจ็ดตัว", "มาลีมีแมวสองตัว"]
    {
        e.turn(&mut s, raw);
    }
    let counts = |s: &Session| {
        s.memory()
            .filter(|(k, _)| matches!(k, Key::Count(_)))
            .map(|(k, v)| (k.clone(), v.current.clone(), v.previous.clone()))
            .collect::<Vec<_>>()
    };
    let before = counts(&s);
    let t = e.turn(&mut s, "ผมเลี้ยงสัตว์");
    assert_eq!((t.revision_before, t.revision_after), (2, 3));
    assert_eq!(before, counts(&s));
    for raw in ["ผมเลี้ยงแมวสามตัว", "บ้านผมเลี้ยงแมวสามตัว", "บ้านมาลีเลี้ยงแมวห้าตัว"]
    {
        assert_eq!(read(&e, &mut s, raw).revision_after, 3);
    }
    assert_eq!(e.turn(&mut s, "ผมมีแมวกี่ตัว").plan, Plan::Recall(7));
    assert_eq!(e.turn(&mut s, "มาลีมีแมวกี่ตัว").plan, Plan::Recall(2));
    let proof = e.turn(&mut s, "ผมมีสัตว์รวมกี่ตัว").reasoning.unwrap();
    e.turn(&mut s, "ผมเลี้ยงสัตว์ไหม");
    assert_eq!(
        e.turn(&mut s, "ทำไมถึงเป็นเจ็ด").reasoning.unwrap().trace,
        proof.trace
    );
    assert_eq!(e.turn(&mut s, "ผมไม่มีแมวเจ็ดตัว").plan, Plan::Dispute);
    let disputed = counts(&s);
    e.turn(&mut s, "ผมไม่เลี้ยงสัตว์");
    assert_eq!(disputed, counts(&s));
    assert!(s.pending().is_none());
    s.reset();
    for mut other in [s, Session::default()] {
        assert_eq!(e.turn(&mut other, "ผมเลี้ยงสัตว์ไหม").plan, Plan::Unknown);
        assert_eq!(other.revision(), 0);
    }
}

#[test]
fn compound_incomplete_search_or_comparison_cannot_write() {
    let e = Engine::default();
    let raw = "ผมเลี้ยงสัตว์";
    let full = e.turn(&mut Session::default(), raw);
    assert_eq!(full.work.grouping, 1);
    for (limited, n) in [
        (e.clone().with_budget(1), 0),
        (e.clone().with_budget(full.steps - 1), 1),
        (
            e.clone().with_lexical_limits(4096, full.evidence.len() - 1),
            0,
        ),
        (e.clone().with_work_limits(2048, 256, 0), 2),
        (e.clone().with_work_limits(2048, 1, 256), 1),
    ] {
        let t = read(&limited, &mut Session::default(), raw);
        assert_eq!(t.status, Status::Incomplete);
        assert_eq!(t.plan, Plan::Retry);
        assert_eq!(t.candidates.len(), n);
        assert!(t.chosen.is_none() && t.decompositions.is_empty());
    }
    let limited = Engine::with_resources(&format!(
        "{CARE_ROWS}\nอุ้มกระต่าย activity protect care:nurture:rabbit"
    ))
    .unwrap()
    .with_work_limits(2048, 256, 1);
    let t = read(&limited, &mut Session::default(), "ผมอุ้มกระต่าย");
    assert_eq!(t.work.grouping, 1);
    assert_eq!(t.plan, Plan::Retry);
    assert!(t.chosen.is_none() && t.decompositions.is_empty());
}

#[test]
fn shared_name_boundary_is_not_a_reason_to_request_delimiters() {
    let e = Engine::with_resources("กระต่าย noun rabbit animal\nกระต่าย noun bunny animal").unwrap();
    let mut s = introduced(&e, "กานต์");
    let t = read(&e, &mut s, "กานต์เลี้ยงกระต่าย");
    assert_eq!(t.status, Status::Ambiguous);
    assert!(!t.response.contains("ชื่อ") && !t.response.contains('«'));
    let mut s = introduced(&e, "บ้านมาลี");
    let t = read(&e, &mut s, "บ้านมาลีร้อนมาก");
    assert_eq!(t.status, Status::Ambiguous);
    assert!(t.response.contains("ชื่อ"));
}

#[test]
fn fc1_activity_history_and_split_denial() {
    let e = Engine::default();
    let mut s = Session::default();
    let mut replies = Vec::new();
    for (i, (raw, plan, f, care)) in [
        ("ผมเลี้ยงสัตว์", Plan::Describe, 1, false),
        ("ผมเลี้ยงสัตว์ไหม", Plan::Matches(true), 1, false),
        ("ผมเลี้ยง สัตว์ไหม", Plan::Unknown, 1, true),
        ("ผมไม่เลี้ยง สัตว์", Plan::Describe, 1, true),
        ("ผมเลี้ยงสัตว์ไหม", Plan::Matches(true), 1, false),
        ("ผมไม่เลี้ยงสัตว์", Plan::Describe, 2, false),
        ("ผมเลี้ยงสัตว์ไหม", Plan::Matches(false), 2, false),
    ]
    .into_iter()
    .enumerate()
    {
        let t = e.turn(&mut s, raw);
        assert_eq!(
            (t.status, t.plan, t.revision_after, t.context_after),
            (Status::Understood, plan, f, i as u64 + 1)
        );
        let c = t.chosen.unwrap();
        assert!(if care {
            matches!(c.frame, Frame::Caretaking { .. })
        } else {
            matches!(c.frame, Frame::Event { .. })
        });
        assert_eq!(c.scope.contains(&Operator::Negate), matches!(i, 3 | 5));
        assert!(s.pending().is_none() && t.focus_after.is_none() && t.proof_source.is_none());
        assert_eq!(s.memory().count(), 1);
        assert_eq!(s.memory().next().unwrap().1.previous.is_some(), f == 2);
        replies.push(t.response);
    }
    assert!(
        replies[3].contains("ไม่เลี้ยงสัตว์") && replies[3].contains("ไม่ได้ใช้ปรับข้อมูลกิจกรรม"),
        "{replies:?}"
    );
    for i in [0, 5] {
        assert!(replies[i].contains("รับข้อมูลกิจกรรม"));
    }
    for i in [1, 2, 4, 6] {
        assert!(!replies[i].contains("รับข้อมูลกิจกรรม"));
    }
}

#[test]
fn fc1_duplicate_reports_keep_history() {
    for raw in ["ผมเลี้ยงสัตว์", "ผมมีแมวสองตัว"]
    {
        let e = Engine::default();
        let mut s = Session::default();
        let a = e.turn(&mut s, raw);
        let b = e.turn(&mut s, raw);
        assert_eq!(
            (a.revision_after, b.revision_after, b.context_after),
            (1, 1, 2)
        );
        assert!(b.chosen.is_some() && b.plan == a.plan && s.pending().is_none());
        assert!(s.memory().next().unwrap().1.previous.is_none());
        assert!(
            !a.response.contains("ตรงกับข้อมูล") && b.response.contains("ตรงกับข้อมูล"),
            "{raw} {}",
            b.response
        );
    }
}

#[test]
fn fc1_resource_report_and_turn_only() {
    let e = Engine::with_resources(CARE_ROWS).unwrap();
    for actor in ["ผม", "มาลี"] {
        let mut s = Session::default();
        let a = e.turn(&mut s, &format!("{actor}อุ้มกระต่ายครับ"));
        assert_eq!(a.revision_after, 1);
        assert!(matches!(a.chosen.unwrap().frame, Frame::Event { .. }));
        assert!(a.response.contains("รับข้อมูลกิจกรรม"), "{}", a.response);
        for rest in ["อุ้ม กระต่าย", "ไม่อุ้มกระต่ายสองตัว"]
        {
            let t = read(&e, &mut s, &format!("{actor}{rest}"));
            assert!(matches!(t.chosen.unwrap().frame, Frame::Caretaking { .. }));
            assert!(t.response.contains("ไม่ได้ใช้ปรับข้อมูลกิจกรรม") && !t.response.contains("ข้อมูลเดิม"));
        }
    }
}

#[test]
fn fc1_no_short_answer_without_publication() {
    let e = Engine::default();
    for (raw, reply) in [
        ("ผมให้มาลีไป 5 ตัว", "แมว"),
        ("จะไม่ไปเที่ยวสวน", "ผมครับ"),
        ("ผมไปห้าง", "ห้าง"),
        ("ผมไปซอร์ก", "ซอร์ก"),
    ] {
        let mut s = Session::default();
        let a = e.turn(&mut s, raw);
        assert!(a.chosen.is_none() && a.pending.is_none() && s.pending().is_none());
        let b = e.turn(&mut s, reply);
        assert!(
            b.pending_before.is_none()
                && b.revision_after == 0
                && b.context_after == 2
                && b.focus_after.is_none()
        );
        assert!(a.response.contains("ประโยคเต็ม"), "{raw} {}", a.response);
    }
}

#[test]
fn fc1_published_prompt_is_single_turn() {
    let e = Engine::default();
    for (raw, reply) in [
        ("ผมอ่าน", "นิยาย"),
        ("ผมชอบ", "ชา"),
        ("วันนี้เหนื่อยมากเลยอะ", "ผมครับ"),
    ] {
        for interruption in ["", "ขอบคุณ", "reset"] {
            let mut s = Session::default();
            let a = e.turn(&mut s, raw);
            assert_eq!(a.response, s.pending().unwrap().question);
            match interruption {
                "reset" => s.reset(),
                "" => {}
                _ => {
                    e.turn(&mut s, interruption);
                }
            }
            let b = e.turn(&mut s, reply);
            assert_eq!(b.pending_before.is_some(), interruption.is_empty());
            assert_eq!(b.revision_after, u64::from(interruption.is_empty()));
            assert!(s.pending().is_none());
        }
    }
}

#[test]
fn fc1_nonactual_scope_does_not_confirm_event() {
    let e = Engine::default();
    for raw in ["ถ้าผมเลี้ยงสัตว์", "ผมอาจจะเลี้ยงสัตว์", "ผมอยากเลี้ยงสัตว์"]
    {
        let mut s = Session::default();
        let t = e.turn(&mut s, raw);
        assert!(!t.chosen.unwrap().scope.is_empty());
        assert!(!t.response.contains("รับข้อมูลกิจกรรม"));
        assert_eq!(e.turn(&mut s, "ผมเลี้ยงสัตว์ไหม").plan, Plan::Unknown);
    }
}

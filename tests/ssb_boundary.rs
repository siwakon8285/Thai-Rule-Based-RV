// SSB-DEC-01 ตรวจความสัมพันธ์และสิทธิ์แยกจากสถานะที่ใช้ถามกลับ
use thai_rule_based_rv::*;

fn no_authority(t: &Turn) {
    assert!(
        t.chosen.is_none() && t.candidates.is_empty(),
        "{:?}",
        t.input
    );
    assert!(
        t.pending.is_none() && t.focus_after.is_none() && t.topic_after.is_none(),
        "{:?}",
        t.input
    );
    assert!(t.reasoning.is_none() && t.proof_source.is_none());
    assert_eq!(t.revision_before, t.revision_after);
    assert_eq!(t.context_after, t.context_before + 1);
}
#[test]
fn boundary_matrix() {
    use Act::*;
    for prod in [false, true] {
        let mut e =
            Engine::with_resources("BR transitive braid cord\nTW object thread cord").unwrap();
        if prod {
            e = e.with_production_semantics();
        }
        for (i, (l, r, act)) in [
            ("ผมอ่าน", "หนังสือ", Some(Assert)),
            ("ผม", "อ่านหนังสือ", Some(Assert)),
            ("ผมไม่", "อ่านหนังสือ", Some(Assert)),
            ("เมื่อวาน", "ผมอ่านหนังสือ", Some(Assert)),
            ("ถ้า", "ผมอ่านหนังสือ", Some(Hypothesis)),
            ("ผมอ่านหนังสือ", "ไหม", Some(AskWhether)),
            ("ผมBR", "TW", Some(Assert)),
            ("ผมมีปลา", "9 ตัว", Some(Assert)),
            ("แก้เป็น", "9 ตัว", Some(Correct)),
            ("ผมชื่อ", "«ดาว»", Some(Assert)),
            ("ผมอ่าน", "หนังสือ ZT", None),
            ("ผมมีปลา", "กี่ตัว", Some(AskCount)),
            ("ปลาเป็น", "สัตว์ไหม", Some(AskWhether)),
            ("ผม", "อ่าน", None),
            ("ผมชอบ", "กาแฟ", Some(Assert)),
        ]
        .into_iter()
        .enumerate()
        {
            for (j, sep) in [" ", "\n", "\r\n", "\r", "\u{2028}", "\u{2029}", "\t"]
                .iter()
                .enumerate()
            {
                let mut s = Session::default();
                let seeded = matches!(i, 7 | 8 | 11);
                if seeded {
                    e.turn(&mut s, "ผมมีปลา 3 ตัว");
                }
                let raw = format!("{l}{sep}{r}");
                let t = e.turn(&mut s, &raw);
                let chosen = t.chosen.as_ref().map(|c| c.act);
                println!(
                    "SSB {prod} {} {j} {:?} {:?} {}>{} pending={} focus={} proof={} p={}",
                    i + 1,
                    t.status,
                    chosen,
                    t.revision_before,
                    t.revision_after,
                    s.pending().is_some(),
                    t.focus_after.is_some(),
                    t.reasoning.is_some(),
                    t.partials.len()
                );
                assert_eq!(t.input, raw);
                for edge in &t.evidence {
                    assert_eq!(edge.surface, raw[edge.span.clone()]);
                }
                if sep.contains(['\n', '\r', '\u{2028}', '\u{2029}']) {
                    no_authority(&t);
                    assert!(s.pending().is_none());
                    if seeded {
                        assert_eq!(e.turn(&mut s, "ผมมีปลากี่ตัว").plan, Plan::Recall(3));
                    }
                } else {
                    assert_eq!(chosen, act, "{raw:?}");
                    assert_eq!(
                        t.revision_after - t.revision_before,
                        u64::from(matches!(act, Some(Assert | Correct)))
                    );
                    assert_eq!(t.pending.is_some(), i == 13);
                    assert_eq!(t.focus_after.is_some(), seeded);
                    assert_eq!(t.reasoning.is_some(), i == 12);
                }
            }
        }
    }
}

#[test]
fn framing_pending_and_delivery() {
    let e = Engine::default().with_production_semantics();
    let mut s = Session::default();
    let t = e.turn(&mut s, "\n ผมอ่านหนังสือ \r\n");
    assert_eq!(t.revision_after, 1);
    let mut b = Session::default();
    assert!(
        e.turn_with_output(&mut b, "ผมอ่าน\nหนังสือ", |_| Err(
            ()
        ))
        .is_err()
    );
    assert_eq!(b.revision(), 0);
    assert!(b.pending().is_none());
    assert_eq!(e.turn(&mut b, "ผมอ่านหนังสือไหม").plan, Plan::Unknown);
    assert_eq!(e.turn(&mut s, "ผมอ่านหนังสือไหม").plan, Plan::Matches(true));
    assert!(e.turn(&mut b, "ผมอ่าน").pending.is_some());
    assert_eq!(e.turn(&mut b, "หนังสือ").revision_after, 1);
    b.reset();
    assert!(e.turn(&mut b, "ผมอ่าน").pending.is_some());
    no_authority(&e.turn(&mut b, "หนังสือ\nไหม"));
    assert!(b.pending().is_none());
}

#[test]
fn scope_evidence_and_competition() {
    let e = Engine::with_resources(
        "TW transitive braid cord\nYX object yarn cord\nYX negation not -\nZK object cotton cord",
    )
    .unwrap()
    .with_production_semantics();
    for raw in [
        "ผมชอบ\n«ชา,แต่ไม่กาแฟ»",
        "ผมTW\r\nZK",
        "ผมมี\nปลา 9 ตัว",
        "ผมอ่าน\nหนังสือ ZT",
        "ผมอ่านหนังสือ\nไม่",
        "ผมอ่าน\nหนังสือไหม",
        "ผมชอบชา\nไหม",
    ] {
        let t = e.turn(&mut Session::default(), raw);
        no_authority(&t);
        assert_eq!(t.input, raw);
        if raw.ends_with("ZT") {
            assert!(t.partials.len() >= 2);
            for p in &t.partials {
                assert!(p.missing.contains(&Role::Object));
                assert!(
                    p.unexplained
                        .iter()
                        .any(|g| g.kind == GapKind::Unknown && &raw[g.span.clone()] == "ZT")
                );
                assert!(
                    p.anchors
                        .iter()
                        .all(|a| t.evidence[a.edge].span.end <= raw.find('\n').unwrap())
                );
            }
        }
    }
    let t = e.turn(&mut Session::default(), "ผมTW YX ZK");
    assert_eq!(t.status, Status::Ambiguous);
    assert!(t.chosen.is_none());
    let t = e.turn(&mut Session::default(), "ผมชอบ«ชา,แต่ไม่กาแฟ»\n");
    assert_eq!(t.chosen.unwrap().scope, [Operator::Prefer]);
    let t = e.with_budget(0).turn(&mut Session::default(), "ผมTW\nZK");
    assert_eq!(t.status, Status::Incomplete);
    no_authority(&t);
}

#[test]
fn connector_supports_separate_clauses_not_split_roles() {
    let e = Engine::default().with_production_semantics();
    for sep in [" ", "\n", "\r\n"] {
        let raw = format!("มาลีไม่ค่อยชอบชา{sep}แต่{sep}ผมชอบกาแฟมากครับ");
        let t = e.turn(&mut Session::default(), &raw);
        no_authority(&t);
        let [a, b] = &t.clauses[0];
        assert!(a.scope.contains(&Operator::Negate) && !b.scope.contains(&Operator::Negate));
        assert_eq!(b.relation, Some(ClauseRelation::Contrast));
    }
    let t = e.turn(
        &mut Session::default(),
        "มาลีไม่ค่อยชอบชา แต่ ผมชอบ\nกาแฟมากครับ",
    );
    no_authority(&t);
    assert!(t.clauses.iter().all(|pair| pair[1].predicate.is_none()));
}

#[test]
fn no_indirect_permission_after_crossing() {
    let e = Engine::default().with_production_semantics();
    for failed in [false, true] {
        let mut s = Session::default();
        e.turn(&mut s, "ผมมีปลา 3 ตัว");
        let result = e.turn_with_output(
            &mut s,
            "ผมมีปลา\r\nกี่ตัว",
            |_| if failed { Err(()) } else { Ok(()) },
        );
        assert_eq!(result.is_err(), failed);
        if let Ok(t) = result {
            no_authority(&t);
        }
        let t = e.turn(&mut s, "แก้เป็น 7 ตัว");
        assert_eq!(t.revision_after, 1);
        assert_eq!(e.turn(&mut s, "ผมมีปลากี่ตัว").plan, Plan::Recall(3));
        let mut fresh = Session::default();
        let result = e.turn_with_output(
            &mut fresh,
            "ปลาเป็น\nสัตว์ไหม",
            |_| if failed { Err(()) } else { Ok(()) },
        );
        assert_eq!(result.is_err(), failed);
        let proof = e.turn(&mut fresh, "คุณรู้ได้ยังไง");
        assert!(proof.reasoning.is_none() && proof.proof_source.is_none());
    }
}

#[test]
fn competition_and_framing_survive_separator_changes() {
    let e = Engine::default().with_production_semantics();
    for pad in ["", "\n", "\r\n  "] {
        let raw = format!("{pad}ผมอ่านหนังสือ\nไหม{pad}");
        let t = e.turn(&mut Session::default(), &raw);
        no_authority(&t);
        assert_eq!(t.status, Status::Ambiguous);
        let bound = |p: &PartialReading| p.anchors.iter().any(|a| a.role == Role::Object);
        assert!(t.partials.iter().any(bound));
        assert!(
            t.partials
                .iter()
                .any(|p| !bound(p) && p.missing.contains(&Role::Object))
        );
        for p in &t.partials {
            assert!(p.unexplained.iter().any(|g| &raw[g.span.clone()] == "ไหม"));
        }
    }
}

// ตรวจจากบทบาทและผลต่อสถานะโดยไม่เรียกตัวเปรียบเทียบภายใน Engine
use thai_rule_based_rv::*;

fn inspect(e: &Engine, raw: &str) -> Turn {
    let t = e.turn(&mut Session::default(), raw);
    assert_eq!(raw, t.input);
    for w in &t.evidence {
        assert_eq!(w.surface, raw[w.span.clone()]);
    }
    for p in &t.partials {
        for g in &p.unexplained {
            let text = &raw[g.span.clone()];
            assert!(!text.trim().is_empty());
            if let GapKind::Unbound(i) | GapKind::UncertainBoundary(i) = g.kind {
                assert_eq!(t.evidence[i].span, g.span);
            }
        }
    }
    t
}
fn blocked(t: &Turn, status: Status) {
    assert_eq!(t.status, status, "{:?}", t.input);
    assert!(
        t.chosen.is_none()
            && t.pending.is_none()
            && t.focus_after.is_none()
            && t.topic_after.is_none()
            && t.reasoning.is_none()
    );
    assert_eq!(t.revision_after, 0);
}
#[test]
fn clause_stops_binding_even_when_whitespace_is_not_a_gap() {
    let e = Engine::default().with_production_semantics();
    for start in ["ผมอ่าน", "ผมไม่อ่าน", "เมื่อวานผมอ่าน", "ถ้าผมอ่าน"]
    {
        for sep in [
            "แต่",
            "และ",
            "เพราะ",
            "หรือ",
            ",",
            "，",
            ";",
            "！",
            "\n",
            "\r\n",
            " ZT\n",
        ] {
            let raw = format!("{start}{sep}มาลีมีหนังสือ");
            let t = inspect(&e, &raw);
            blocked(&t, Status::Partial);
            assert!(t.partials.len() >= 2);
            for p in &t.partials {
                assert_eq!(p.missing, [Role::Object]);
                assert!(
                    p.anchors
                        .iter()
                        .all(|a| t.evidence[a.edge].span.end <= start.len())
                );
                assert!(p.blocked.contains(&Blocked::FactWrite));
                assert!(
                    p.unexplained
                        .iter()
                        .any(|g| &raw[g.span.clone()] == "หนังสือ")
                );
                if sep.contains("ZT") {
                    assert!(
                        p.unexplained
                            .iter()
                            .any(|g| g.kind == GapKind::Unknown && &raw[g.span.clone()] == "ZT")
                    );
                }
            }
        }
    }
}
#[test]
fn ending_and_quote_boundaries() {
    let e = Engine::default().with_production_semantics();
    for gap in [" ", "\r", "\u{2028}", "\u{2029}", "\n", "\r\n"] {
        let t = inspect(&e, &format!("ผมชอบ ZT นะ{gap}ครับ"));
        // เมื่อแทรกช่องว่างกลางคำรวม เหลือเฉพาะทางแยก ไม่มีทางคู่แข่ง
        assert_eq!(t.partials.len(), 1);
        blocked(&t, Status::Partial);
        let t = inspect(&e, &format!("ผมชอบ ZT นะครับ{gap}?"));
        assert_eq!(t.partials.len(), 2);
        blocked(
            &t,
            if gap.contains(['\n', '\r', '\u{2028}', '\u{2029}']) {
                let mut lengths = Vec::new();
                for p in &t.partials {
                    assert!(p.unexplained.iter().any(
                        |g| matches!(g.kind,GapKind::Unbound(i) if t.evidence[i].surface=="?")
                    ));
                    let endings: Vec<_> = p
                        .anchors
                        .iter()
                        .filter(|a| a.role == Role::Ending)
                        .map(|a| t.evidence[a.edge].surface.as_str())
                        .collect();
                    assert_eq!(endings.concat(), "นะครับ");
                    lengths.push(endings.len());
                }
                lengths.sort();
                assert_eq!(lengths, [1, 2]);
                assert!(t.candidates.is_empty() && t.proof_source.is_none() && t.work.grouping > 0);
                assert_eq!(t.plan, Plan::Clarify);
                Status::Ambiguous
            } else {
                Status::Partial
            },
        );
    }
    for (tail, act, rev) in [("", Act::Assert, 1), ("ไหม", Act::AskWhether, 0)] {
        let t = inspect(&e, &format!("ผมชอบ«ชา,แต่ไม่กาแฟ»{tail}"));
        let c = t.chosen.unwrap();
        assert_eq!(c.act, act);
        assert_eq!(c.scope, [Operator::Prefer]);
        assert_eq!(t.revision_after, rev);
        assert!(
            c.edges.iter().any(|&i| t.evidence[i].class == Class::Quoted
                && t.evidence[i].surface == "«ชา,แต่ไม่กาแฟ»")
        );
    }
}
#[test]
fn scope_is_not_lexical_noise() {
    let e = Engine::default().with_production_semantics();
    for (raw, act, op, revision) in [
        ("ผมไม่อ่านหนังสือ", Act::Assert, Operator::Negate, 1),
        ("ถ้าผมอ่านหนังสือ", Act::Hypothesis, Operator::Conditional, 0),
        (
            "เมื่อวานผมอ่านหนังสือ",
            Act::Assert,
            Operator::Temporal(Time::Past),
            1,
        ),
    ] {
        let t = inspect(&e, raw);
        let c = t.chosen.unwrap();
        assert_eq!(c.scope, [op]);
        assert_eq!(c.act, act);
        assert_eq!(t.revision_after, revision);
    }
    let t = inspect(&e, "ผมอ่านแล้วมาลีมีหนังสือ");
    blocked(&t, Status::Ambiguous);
    assert!(t.evidence.iter().any(|w| w.class == Class::Changed));
    assert!(t.evidence.iter().any(|w| w.class == Class::Boundary));
}
#[test]
fn evidence_limits_and_sessions() {
    let e = Engine::default().with_production_semantics();
    let mut s = Session::default();
    for (raw, n) in [("ผมอ่านแต่มาลีมีหนังสือ", 4), ("ผมอ่านซอร์กหนังสือซอร์ก", 2)]
    {
        let t = e.turn(&mut s, raw);
        assert_eq!(t.partials.len(), n);
        assert_eq!(t.status, Status::Partial);
        for p in &t.partials {
            assert_eq!(p.missing, [Role::Object]);
            assert_eq!(
                p.anchors.iter().map(|a| a.role).collect::<Vec<_>>(),
                [Role::Actor, Role::Predicate]
            );
            if n == 4 {
                assert_eq!(&raw[p.unexplained[0].span.clone()], "แต่");
                assert!(matches!(p.unexplained[0].kind, GapKind::Unbound(_)));
                assert_eq!(p.unexplained.last().unwrap().span, 45..66);
            } else {
                assert_eq!(
                    p.unexplained
                        .iter()
                        .map(|g| g.span.clone())
                        .collect::<Vec<_>>(),
                    [18..33, 33..54, 54..69]
                );
                assert!(matches!(
                    p.unexplained[1].kind,
                    GapKind::UncertainBoundary(_)
                ));
                assert_eq!(t.unmatched, [18..33, 54..69]);
            }
        }
        for lim in [
            e.clone().with_work_limits(2048, 2048, 0),
            e.clone().with_work_limits(0, 2048, 2048),
        ] {
            let t = lim.turn(&mut Session::default(), raw);
            assert_eq!(t.status, Status::Incomplete);
            assert!(t.chosen.is_none() && t.revision_after == 0);
        }
    }
    let t = e.turn(&mut s, "ผมดื่มข้าว XYZ");
    let p = &t.partials[0];
    assert_eq!(p.missing, [Role::Object]);
    assert_eq!(p.unexplained.len(), 2);
    let g = &p.unexplained;
    assert_eq!(&t.input[g[0].span.clone()], "ข้าว");
    assert!(matches!(g[0].kind,GapKind::Unbound(i) if t.evidence[i].span==g[0].span));
    assert_eq!(g[1].kind, GapKind::Unknown);
    assert_eq!(&t.input[g[1].span.clone()], "XYZ");
    assert_eq!(t.unmatched, [g[1].span.clone()]);
    let t = e.turn(&mut s, "ผมมีแมว 3");
    assert_eq!(t.partials[0].missing, [Role::Classifier]);
    assert!(t.partials[0].unexplained.is_empty());
    let t = e.turn(&mut s, "ถ้าผมชอบชา");
    assert!(t.chosen.unwrap().scope.contains(&Operator::Conditional));
    assert_eq!(s.revision(), 0);
    let e = Engine::with_resources("KX noun cat animal")
        .unwrap()
        .with_production_semantics();
    let mut a = Session::default();
    let mut b = Session::default();
    e.turn(&mut a, "ผมมีKX 7 ตัว");
    for limit in [
        e.clone().with_lexical_limits(0, 100),
        e.clone().with_lexical_limits(10000, 0),
        e.clone().with_budget(0),
        e.clone().with_work_limits(0, 0, 0),
    ] {
        let t = limit.turn(&mut a, "ผมมีKX 8 ตัว");
        println!("{:?} {:?}", t.status, t.rules);
        assert!(
            t.status == Status::Incomplete
                && t.chosen.is_none()
                && t.revision_after == 1
                && t.pending.is_none()
        );
    }
    assert_eq!(e.turn(&mut b, "ผมมีแมวกี่ตัว").plan, Plan::Unknown);
    assert_eq!(e.turn(&mut a, "ผมมีแมวกี่ตัว").plan, Plan::Recall(7));
    a.reset();
    assert_eq!(e.turn(&mut a, "ผมมีKXกี่ตัว").plan, Plan::Unknown);
}

#[test]
fn transferred_intent_and_scope_rivals() {
    for rival in ["negation not -", "time past -"] {
        for reverse in [false, true] {
            let mut rows = [
                "BR transitive braid cord".to_string(),
                "TW object thread cord".into(),
                "YX object yarn cord".into(),
                format!("YX {rival}"),
            ];
            if reverse {
                rows.reverse();
            }
            let e = Engine::with_resources(&rows.join("\n"))
                .unwrap()
                .with_production_semantics();
            let t = inspect(&e, "ผมBR YX TW");
            blocked(&t, Status::Ambiguous);
            assert!(t.partials.iter().any(|p| {
                p.anchors
                    .iter()
                    .any(|a| a.role == Role::Object && t.evidence[a.edge].surface == "YX")
            }));
            assert!(t.partials.iter().any(|p| {
                p.unexplained
                    .iter()
                    .any(|g| matches!(g.kind,GapKind::Unbound(i) if t.evidence[i].surface=="YX"))
            }));
            let t = inspect(&e, "ผมBR TWไหม");
            assert_eq!(t.chosen.unwrap().act, Act::AskWhether);
            assert_eq!(t.revision_after, 0);
        }
    }
}

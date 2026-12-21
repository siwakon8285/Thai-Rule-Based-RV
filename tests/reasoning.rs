use thai_rule_based_rv::*;
fn ask(e: &Engine, s: &mut Session, input: &str) -> Turn {
    let t = e.turn(s, input);
    assert_eq!(t.revision_before, t.revision_after, "{input}");
    assert_eq!(t.context_after, t.context_before + 1);
    assert!(t.focus_after.is_none());
    assert_eq!(t.status, Status::Understood, "{input}: {}", t.response);
    t
}
#[test]
fn taxonomy() {
    for (q, a) in [
        ("แมวคืออะไร", "สัตว์เลี้ยงลูกด้วยนม"),
        ("แมวเป็นสัตว์ไหม", "ใช่"),
        ("สุนัขเป็นสัตว์เลี้ยงลูกด้วยนมไหม", "ใช่"),
        ("ปลาวาฬเป็นปลาไหม", "ไม่ใช่"),
        ("สัตว์เป็นแมวไหม", "ยังไม่ทราบ"),
    ] {
        let t = ask(&Engine::default(), &mut Session::default(), q);
        assert!(
            t.response.starts_with(a) || t.response.contains(a) && q.ends_with("อะไร"),
            "{}",
            t.response
        );
    }
}
#[test]
fn properties() {
    for (q, a) in [
        ("แมวมีคุณสมบัติอะไร", "เลี้ยงลูกด้วยนม"),
        ("แมวกับหมาเหมือนกันอย่างไร", "เลี้ยงลูกด้วยนม"),
        ("แมวกับหมาต่างกันอย่างไร", "เสียงร้อง"),
    ] {
        assert!(
            ask(&Engine::default(), &mut Session::default(), q)
                .response
                .contains(a)
        );
    }
}
fn seed() -> (Engine, Session) {
    let e = Engine::default();
    let mut s = Session::default();
    for x in ["ผมมีแมวสองตัว", "มาลีมีหมา9ตัว", "ผมมีหมาสี่ตัว", "ผมมีสุนัขสามตัว"]
    {
        e.turn(&mut s, x);
    }
    (e, s)
}
#[test]
fn inventory() {
    let (e, mut s) = seed();
    let t = ask(&e, &mut s, "ผมมีสัตว์อะไรบ้าง");
    assert!(
        t.response.contains("แมว 2 ตัว")
            && t.response.contains("สุนัข 3 ตัว")
            && !t.response.contains('9')
    );
}
#[test]
fn total() {
    let (e, mut s) = seed();
    assert!(
        ask(&e, &mut s, "ผมมีสัตว์รวมกี่ตัว")
            .response
            .contains("รวม 5 ตัว")
    );
}
#[test]
fn compare_counts() {
    let (e, mut s) = seed();
    assert!(
        ask(&e, &mut s, "ผมมีแมวกับหมาอย่างไหนมากกว่า")
            .response
            .contains("สุนัขมากกว่า 1 ตัว")
    );
}

fn check(e: &Engine, s: &mut Session, input: &str, v: Verdict) -> Reasoning {
    let t = ask(e, s, input);
    assert_eq!(t.plan, Plan::Reasoned(v), "{input} {}", t.response);
    let r = t.reasoning.unwrap();
    assert_eq!(r.trace.len(), t.reason_work.trace);
    assert_eq!(t.chosen.unwrap().frame, Frame::Reason(r.query.clone()));
    assert_eq!(r.verdict, v);
    r
}
const SUM: &str = "ผมมีสัตว์รวมกี่ตัว";
#[test]
fn explanation_and_open_world() {
    let e = Engine::default();
    let s = &mut Session::default();
    let r = check(&e, s, "แมว เป็น สัตว์ ไหมครับ", Verdict::Entailed);
    for (from, to) in [("cat", "mammal"), ("mammal", "animal")] {
        assert!(r.trace.contains(&Proof::IsA(from.into(), to.into())));
    }
    let r = check(&e, s, "ปลาวาฬเป็นปลาไหม", Verdict::Contradicted);
    assert!(r.trace.iter().any(|p| matches!(p, Proof::Disjoint(..))));
    for q in ["สัตว์เป็นแมวไหม", "หนังสือเป็นสัตว์ไหม", "ปากกาคืออะไร"]
    {
        check(&e, s, q, Verdict::Unknown);
    }
}
#[test]
fn loader_rejects_bad_references_duplicates_and_cycles() {
    for line in [
        "isa animal cat",
        "isa cat cat",
        "isa cat mammal",
        "isa fish missing",
        "disjoint dog cat",
        "property cat unknown เทา",
        "property cat voice อื่น",
        "concept missing living แมว",
        "concept music living เพลง",
        "unit living piece",
        "unit toy missing",
        "attribute voice local ซ้ำ",
        "concept toy typo ของเล่น",
        "concept toy living ของเล่น",
        "garbage",
    ] {
        assert!(
            Engine::with_knowledge("ของเล่น noun toy piece", line).is_err(),
            "{line}"
        );
    }
}
#[test]
fn conflicts_are_order_independent() {
    for rows in [
        "isa whale fish\nisa whale animal",
        "isa whale animal\nisa whale fish",
    ] {
        let e = Engine::with_knowledge("", rows).unwrap();
        let s = &mut Session::default();
        let r = check(&e, s, "วาฬเป็นปลาไหม", Verdict::Conflict);
        assert!(r.trace.contains(&Proof::IsA("whale".into(), "fish".into())));
        assert!(r.trace.iter().any(|p| matches!(p, Proof::Disjoint(..))));
        e.turn(s, "ผมมีวาฬ2ตัว");
        assert_eq!(check(&e, s, SUM, Verdict::Conflict).total, None);
    }
    let e = Engine::with_knowledge("", "property cat feeding ขัดกัน").unwrap();
    check(
        &e,
        &mut Session::default(),
        "แมวมีคุณสมบัติอะไร",
        Verdict::Conflict,
    );
}
#[test]
fn comparison_distinguishes_missing_from_difference() {
    let e = Engine::default();
    let s = &mut Session::default();
    for q in ["แมวกับหมาต่างกันอย่างไร", "สุนัขกับแมวแตกต่างกันยังไง"]
    {
        let r = check(&e, s, q, Verdict::Entailed);
        assert_eq!(r.findings.len(), 1);
        assert!(r.findings[0].contains("เมี้ยว") && r.findings[0].contains("โฮ่ง"));
        assert!(r.limitations.iter().any(|l| l.contains("เฉพาะแมว")));
        assert!(r.limitations.iter().any(|l| l.contains("ทั้งคู่")));
    }
}
const WORDS: &str = "นก noun bird animal\nนกแก้ว noun parrot animal\nเจ้านกแก้ว noun parrot animal";
const KB: &str = "concept bird living นก\nconcept parrot living นกแก้ว\nisa parrot bird\nisa bird animal\nattribute skin inherit ผิว\nproperty bird skin มีขนนก\nproperty bird voice จิ๊บ\ndisjoint bird mammal";
#[test]
fn transfer_through_resources_only() {
    let e = Engine::with_knowledge(WORDS, KB).unwrap();
    let s = &mut Session::default();
    assert_ne!(
        Engine::default().turn(s, "เจ้านกแก้วเป็นสัตว์ไหม").status,
        Status::Understood
    );
    let r = check(&e, s, "เจ้านกแก้วเป็นสัตว์ไหม", Verdict::Entailed);
    assert!(
        r.trace
            .contains(&Proof::IsA("parrot".into(), "bird".into()))
    );
    assert!(
        r.trace
            .contains(&Proof::IsA("bird".into(), "animal".into()))
    );
    check(&e, s, "สัตว์เป็นนกแก้วไหม", Verdict::Unknown);
    let r = check(&e, s, "นกแก้วมีคุณสมบัติอะไรบ้าง", Verdict::Entailed);
    assert_eq!(r.findings.len(), 1);
    assert!(r.findings[0].contains("มีขนนก"));
    assert!(
        !r.trace
            .iter()
            .any(|p| matches!(p,Proof::Property{key,..} if key=="voice"))
    );
    e.turn(s, "ผมมีเจ้านกแก้ว4ตัว");
    e.turn(s, "ผมมีนกแก้ว3ตัว");
    e.turn(s, "ผมมีแมวสองตัว");
    let r = check(&e, s, SUM, Verdict::Entailed);
    assert_eq!(r.total, Some(5));
    assert!(
        r.trace
            .iter()
            .any(|p| matches!(p,Proof::Report{roles,count:Some(3),..} if roles.item=="parrot"))
    );
}
#[test]
fn competing_senses_and_type_constraints() {
    let words = "สัตว์ noun title volume";
    let s = &mut Session::default();
    let e = Engine::with_resources(words).unwrap();
    assert_eq!(e.turn(s, SUM).status, Status::Ambiguous);
    let e = Engine::with_knowledge(words, "concept title publication สัตว์").unwrap();
    assert_eq!(e.turn(s, "สัตว์คืออะไร").status, Status::Ambiguous);
    let t = ask(&e, s, SUM);
    assert!(t.rules.contains(&"knowledge.incompatible_unit"));
    assert!(t.chosen.unwrap().rules.contains(&"knowledge.type_unit"));
    let e = Engine::with_resources("แมว noun unknown animal").unwrap();
    assert_eq!(e.turn(s, "แมวเป็นสัตว์ไหม").status, Status::Ambiguous);
}
#[test]
fn partial_queries_keep_gaps_and_do_not_cross_clauses() {
    let (e, mut s) = seed();
    for (input, missing) in [
        ("แมวเป็นซอร์กไหม", "ซอร์ก"),
        ("ผมมีสัตว์รวมกี่เล่ม", "เล่ม"),
        ("แมวคือ", "อะไร"),
    ] {
        let t = e.turn(&mut s, input);
        assert_eq!(t.status, Status::Partial, "{input}");
        assert!(t.response.contains(missing), "{}", t.response);
        assert!(t.reasoning.is_none() && t.chosen.is_none());
        assert_eq!(t.revision_after, 4);
    }
    for input in [
        "แมวเป็นสัตว์ไหมและผมมีแมวสามตัว",
        "ซอร์กแมวเป็นสัตว์ไหม",
        "ถ้าผมมีสัตว์รวมกี่ตัว",
        "เมื่อวานผมมีสัตว์อะไรบ้าง",
        "ผมมีแมว2ตัว,ผมมีสัตว์รวมกี่ตัว",
        "แมวไม่เป็นสัตว์ไหม",
        "ผมมีสัตว์รวมกี่ตัวแล้วผมมีหมา1ตัว",
    ] {
        let t = e.turn(&mut s, input);
        assert!(t.reasoning.is_none() && t.chosen.is_none(), "{input}");
        assert_eq!(s.revision(), 4);
    }
}
#[test]
fn only_current_owned_counts() {
    let (e, mut s) = seed();
    for input in [
        "ผมอยากมีแมว8ตัว",
        "ผมจะมีแมว9ตัว",
        "เมื่อวานผมมีแมว7ตัว",
        "ผมชื่อ«แมว»",
        "ผมชอบ«วาฬ»",
        "ผมเหนื่อย",
        "ผมอยากไปสวน",
        "ผมตั้งใจไปสวน",
    ] {
        e.turn(&mut s, input);
    }
    assert_eq!(e.turn(&mut s, "ผมไปสวนไหม").plan, Plan::Unknown);
    assert_eq!(e.turn(&mut s, "ผมเหนื่อยไหม").plan, Plan::Historical);
    let r = check(&e, &mut s, SUM, Verdict::Entailed);
    assert_eq!(r.total, Some(5));
    assert!(r.trace.contains(&Proof::Add(2, 3, 5)));
    assert_eq!(
        r.trace
            .iter()
            .filter_map(|p| if let Proof::Report { turn, .. } = p {
                Some(*turn)
            } else {
                None
            })
            .collect::<Vec<_>>(),
        [1, 4]
    );
    assert_eq!(
        check(&e, &mut s, "มาลีมีสัตว์รวมกี่ตัว", Verdict::Entailed).total,
        Some(9)
    );
    assert_eq!(
        check(&e, &mut Session::default(), SUM, Verdict::Unknown).total,
        None
    );
    s.reset();
    assert_eq!(check(&e, &mut s, SUM, Verdict::Unknown).total, None);
}
#[test]
fn disputes_and_mentions_are_not_numbers() {
    let (e, mut s) = seed();
    e.turn(&mut s, "ผมไม่มีหมา3ตัว");
    e.turn(&mut s, "ผมมีปลา");
    let r = check(&e, &mut s, SUM, Verdict::Entailed);
    assert_eq!(r.total, Some(2));
    assert_eq!(r.limitations.len(), 2);
    assert!(r.trace.iter().any(|p| matches!(
        p,
        Proof::Report {
            count: None,
            status: Some(CountStatus::Disputed { .. }),
            ..
        }
    )));
    assert!(r.trace.iter().any(|p| matches!(
        p,
        Proof::Report {
            count: None,
            status: None,
            ..
        }
    )));
    check(&e, &mut s, "ผมมีหมากับแมวอะไรมากกว่า", Verdict::Unknown);
    e.turn(&mut s, "ผมมีปลา4ตัว");
    assert_eq!(check(&e, &mut s, SUM, Verdict::Entailed).total, Some(6));
    s.reset();
    e.turn(&mut s, "ผมมีแมว");
    assert_eq!(check(&e, &mut s, SUM, Verdict::Unknown).total, None);
    e.turn(&mut s, "ผมไม่มีแมว");
    assert_eq!(check(&e, &mut s, SUM, Verdict::Entailed).total, Some(0));
}
#[test]
fn arithmetic_guards() {
    let (e, mut s) = seed();
    e.turn(&mut s, "ผมมีสัตว์5ตัว");
    let r = check(&e, &mut s, SUM, Verdict::Unknown);
    assert!(r.total.is_none() && r.limitations.join("").contains("ซ้อน"));
    s.reset();
    e.turn(&mut s, "ผมมีแมว4294967295ตัว");
    e.turn(&mut s, "ผมมีหมาหนึ่งตัว");
    let r = check(&e, &mut s, SUM, Verdict::Unknown);
    assert!(r.total.is_none() && r.limitations.join("").contains("เกิน"));
    e.turn(&mut s, "ผมมีหนังสือ8เล่ม");
    check(&e, &mut s, "ผมมีแมวกับหนังสืออย่างไหนมากกว่า", Verdict::Unknown);
    let mixed = Engine::with_knowledge("", "isa book animal").unwrap();
    s.reset();
    mixed.turn(&mut s, "ผมมีหนังสือ8เล่ม");
    mixed.turn(&mut s, "ผมมีแมว2ตัว");
    let r = check(&mixed, &mut s, SUM, Verdict::Entailed);
    assert!(r.limitations.join("").contains("หน่วย"));
    assert_eq!(r.total, Some(2));
}
#[test]
fn budgets_are_exact_and_independent() {
    let (e, mut s) = seed();
    let t = ask(&e, &mut s, SUM);
    let w = t.reason_work;
    let exact = Engine::default()
        .with_reasoning_limits(w)
        .with_memory_limits(t.memory_steps, 256);
    assert_eq!(check(&exact, &mut s, SUM, Verdict::Entailed).total, Some(5));
    for i in 0..7 {
        let mut l = w;
        let mut m = t.memory_steps;
        match i {
            0 => l.retrieval -= 1,
            1 => l.traversal -= 1,
            2 => l.rules -= 1,
            3 => l.evidence -= 1,
            4 => l.conclusions -= 1,
            5 => l.trace -= 1,
            _ => m -= 1,
        }
        let t = Engine::default()
            .with_reasoning_limits(l)
            .with_memory_limits(m, 256)
            .turn(&mut s, SUM);
        assert_eq!(t.status, Status::Incomplete, "{i}");
        assert!(t.chosen.is_none() && t.reasoning.is_none());
        assert_eq!(t.plan, Plan::Retry);
        assert_eq!(s.revision(), 4);
    }
}

#[test]
fn context_capacity_and_exact_replacement() {
    let e = Engine::default().with_memory_limits(64, 1);
    let s = &mut Session::default();
    assert_eq!(e.turn(s, "ผมมีแมว").plan, Plan::Existence);
    assert_eq!(e.turn(s, "ผมมีหมา").status, Status::Incomplete);
    assert_eq!(s.memory().count(), 0);
    assert_eq!(e.turn(s, "ผมมีแมว3ตัว").plan, Plan::Recorded(3));
    assert_eq!(e.turn(s, "ผมมีหมา").plan, Plan::Existence);
    assert_eq!(e.turn(s, "ผมมีหมา2ตัว").status, Status::Incomplete);
    let r = check(&e, s, SUM, Verdict::Entailed);
    assert_eq!(r.total, Some(3));
    assert_eq!(r.limitations.len(), 1);
    assert_eq!(e.turn(s, "แก้เป็น4ตัว").plan, Plan::Clarify);
    s.reset();
    assert!(check(&e, s, SUM, Verdict::Unknown).limitations.is_empty());
}
#[test]
fn distinct_ids_do_not_prove_disjointness() {
    let e = Engine::with_knowledge(WORDS, &KB.replace("disjoint bird mammal", "")).unwrap();
    let s = &mut Session::default();
    e.turn(s, "ผมมีแมวสองตัว");
    e.turn(s, "ผมมีนก3ตัว");
    let r = check(&e, s, SUM, Verdict::Unknown);
    assert!(r.total.is_none() && r.trace.iter().all(|x| !matches!(x, Proof::Add(..))));
}
#[test]
fn equal_aliases_and_duplicate_paths_do_not_multiply_reports() {
    let e = Engine::with_knowledge("", "isa dog animal").unwrap();
    let s = &mut Session::default();
    e.turn(s, "ผมมีหมา3ตัว");
    e.turn(s, "ผมมีสุนัข3ตัว");
    let r = check(&e, s, SUM, Verdict::Entailed);
    assert_eq!(r.total, Some(3));
    assert_eq!(
        r.trace
            .iter()
            .filter(|p| matches!(p, Proof::Report { .. }))
            .count(),
        1
    );
    assert_eq!(s.revision(), 1);
    let r = check(&e, s, "ผมมีหมากับสุนัขอะไรมากกว่า", Verdict::Entailed);
    assert_eq!(
        r.trace
            .iter()
            .filter(|p| matches!(p, Proof::Report { .. }))
            .count(),
        1
    );
    assert!(r.trace.contains(&Proof::Difference(3, 3, 0)));
}
#[test]
fn incomplete_composition_keeps_competitors_for_debug() {
    let e = Engine::with_resources("สัตว์ noun title volume")
        .unwrap()
        .with_reasoning_limits(ReasonWork::default());
    let t = e.turn(&mut Session::default(), SUM);
    assert_eq!(t.status, Status::Incomplete);
    assert_eq!(t.candidates.len(), 2);
    assert!(t.chosen.is_none());
}

mod cross_report {
    use super::*;
    const LIST: &str = "ผมมีสัตว์อะไรบ้าง";
    const MORE: &str = "ผมมีสัตว์กับวาฬอะไรมากกว่า";
    const PAIR: &str = "ผมมีแมวกับหมาอะไรมากกว่า";
    fn reports(e: &Engine, inputs: &[&str]) -> Session {
        let mut s = Session::default();
        for input in inputs {
            let t = e.turn(&mut s, input);
            assert_eq!(t.status, Status::Understood, "{input} {}", t.response);
        }
        s
    }
    fn conflict(e: &Engine, s: &mut Session, q: &str) -> Reasoning {
        let state = |session: &Session| {
            session
                .memory()
                .map(|(key, entry)| (key.clone(), entry.current.clone(), entry.previous.clone()))
                .collect::<Vec<_>>()
        };
        let before = state(s);
        let t = ask(e, s, q);
        assert_eq!(
            t.plan,
            Plan::Reasoned(Verdict::Conflict),
            "{q} {}",
            t.response
        );
        assert!(
            t.response.contains("ขัด")
                && t.response.contains("รายงาน")
                && !t.response.contains("จึงสรุปได้ว่า")
        );
        assert_eq!(before, state(s));
        let r = t.reasoning.unwrap();
        assert_eq!(r.verdict, Verdict::Conflict);
        assert!(r.total.is_none() && r.findings.is_empty() && !r.limitations.is_empty());
        assert!(
            !r.trace
                .iter()
                .any(|p| matches!(p, Proof::Difference(..) | Proof::Add(..)))
        );
        r
    }
    #[test]
    fn comparison_checks_transitive_subset() {
        let e = Engine::default();
        for (text, n) in [("ผมมีสัตว์หนึ่งตัว", 1), ("ผมไม่มีสัตว์", 0)]
        {
            let mut s = reports(&e, &[text, "ผมมีวาฬสองตัว"]);
            for q in [
                MORE,
                LIST,
                SUM,
                "ผมมีวาฬกับสัตว์อะไรมากกว่า",
                "ผมมีสัตว์เลี้ยงลูกด้วยนมรวมกี่ตัว",
            ] {
                let r = conflict(&e, &mut s, q);
                for (item, turn, count) in [("animal", 1, n), ("whale", 2, 2)] {
                    assert!(r.trace.contains(&Proof::Report {
                        roles: Roles {
                            owner: Entity::Speaker,
                            item: item.into()
                        },
                        turn,
                        source: Source::UserReported,
                        unit: Classifier("animal".into()),
                        count: Some(count),
                        status: Some(CountStatus::Usable)
                    }));
                }
                for (x, y) in [("whale", "mammal"), ("mammal", "animal")] {
                    assert!(r.trace.contains(&Proof::IsA(x.into(), y.into())));
                }
                assert_eq!(s.revision(), 2);
            }
        }
    }
    #[test]
    fn list_and_total_do_not_endorse_inconsistent_reports() {
        let e = Engine::default();
        for q in [LIST, SUM] {
            let mut s = reports(&e, &["ผมมีปลาวาฬ2ตัว", "ผมมีสัตว์1ตัว"]);
            conflict(&e, &mut s, q);
        }
    }
    #[test]
    fn disjoint_minimum_and_correction() {
        let e = Engine::default();
        let mut s = reports(
            &e,
            &["ผมมีสัตว์4ตัว", "ผมมีหมาสามตัว", "ผมมีแมวสองตัว", "ผมมีสุนัข3ตัว"],
        );
        for q in [
            SUM,
            LIST,
            PAIR,
            "ผมมีสัตว์กับแมวอะไรมากกว่า",
            "ผมมีสัตว์เลี้ยงลูกด้วยนมอะไรบ้าง",
        ] {
            let r = conflict(&e, &mut s, q);
            assert!(
                r.trace
                    .contains(&Proof::Disjoint("cat".into(), "dog".into()))
            );
            assert_eq!(
                r.trace
                    .iter()
                    .filter(|p| matches!(p, Proof::Report { .. }))
                    .count(),
                3
            );
            assert!(r.limitations.join("").contains('5'));
        }
        assert_eq!(s.revision(), 3);
        assert_eq!(e.turn(&mut s, "ผมมีสัตว์5ตัว").revision_after, 4);
        check(&e, &mut s, LIST, Verdict::Entailed);
        check(&e, &mut s, PAIR, Verdict::Entailed);
        let r = check(&e, &mut s, SUM, Verdict::Unknown);
        assert!(r.total.is_none() && r.limitations.join("").contains("ซ้อน"));
    }
    #[test]
    fn valid_subset_can_be_compared() {
        let e = Engine::default();
        for n in [2, 3] {
            let mut s = reports(&e, &[&format!("ผมมีสัตว์{n}ตัว"), "ผมมีวาฬ2ตัว"]);
            let r = check(&e, &mut s, MORE, Verdict::Entailed);
            assert!(r.trace.contains(&Proof::Difference(n, 2, n - 2)));
            check(&e, &mut s, LIST, Verdict::Entailed);
            check(&e, &mut s, SUM, Verdict::Unknown);
        }
    }
    #[test]
    fn existence_contradicts_zero_without_inventing_a_number() {
        let e = Engine::default();
        let mut s = reports(&e, &["ผมไม่มีสัตว์", "ผมมีวาฬ"]);
        for q in [MORE, LIST, SUM] {
            let r = conflict(&e, &mut s, q);
            assert!(r.trace.iter().any(|p|matches!(p,Proof::Report{roles,count:None,status:None,turn:2,..} if roles.item=="whale")));
            assert!(r.trace.contains(&Proof::PresenceConflict {
                parent: "animal".into(),
                child: "whale".into()
            }));
            assert!(r.limitations.join("").contains("ไม่มีสัตว์"));
            assert_eq!(s.revision(), 1);
        }
        e.turn(&mut s, "ผมมีสัตว์1ตัว");
        check(&e, &mut s, MORE, Verdict::Unknown);
    }
    #[test]
    fn zero_and_unknown_category_wording() {
        let e = Engine::default();
        let mut s = reports(&e, &["ผมไม่มีแมว", "ผมมีหมา3ตัว", "ผมมีหนังสือ1เล่ม"]);
        for q in [PAIR, SUM, LIST] {
            let t = ask(&e, &mut s, q);
            assert!(
                t.response.contains("ไม่มีแมว") && !t.response.contains("มีแมว 0 ตัว"),
                "{}",
                t.response
            );
            if q != PAIR {
                assert!(t.response.contains("ยังไม่มีหลักฐานว่าหนังสืออยู่ในหมวดที่ถาม"))
            }
            let r = t.reasoning.unwrap();
            if q == SUM {
                assert_eq!(r.total, Some(3));
                assert!(r.trace.contains(&Proof::Add(0, 0, 0)))
            }
        }
    }
    #[test]
    fn irrelevant_owners_categories_and_disputed_values() {
        let e = Engine::default();
        let mut s = reports(
            &e,
            &[
                "มาลีไม่มีสัตว์",
                "มาลีมีวาฬ2ตัว",
                "ผมมีสัตว์1ตัว",
                "ผมมีวาฬ3ตัว",
                "ผมมีวาฬหนึ่งตัว",
                "เมื่อวานผมมีวาฬ8ตัว",
                "ผมอยากมีวาฬ7ตัว",
            ],
        );
        check(&e, &mut s, MORE, Verdict::Entailed);
        e.turn(&mut s, "ผมมีวาฬ4ตัว");
        e.turn(&mut s, "ผมไม่มีวาฬ4ตัว");
        let r = check(&e, &mut s, SUM, Verdict::Entailed);
        assert_eq!(r.total, Some(1));
        assert!(
            !r.trace
                .iter()
                .any(|p| matches!(p,Proof::Report{roles,count:Some(_),..} if roles.item=="whale"))
        );
        e.turn(&mut s, "ผมมีวาฬ3ตัว");
        e.turn(&mut s, "ผมมีหนังสือ2เล่ม");
        e.turn(&mut s, "ผมมีปากกา1ด้าม");
        check(&e, &mut s, "ผมมีหนังสือรวมกี่เล่ม", Verdict::Entailed);
        check(&e, &mut s, "ผมมีหนังสือกับปากกาอะไรมากกว่า", Verdict::Unknown);
        conflict(&e, &mut s, MORE);
        check(&e, &mut Session::default(), MORE, Verdict::Unknown);
        s.reset();
        check(&e, &mut s, SUM, Verdict::Unknown);
    }
    #[test]
    fn other_units_or_types_are_not_consistency_evidence() {
        for (words, kb, text) in [
            ("", "isa book animal", "ผมมีหนังสือ3เล่ม"),
            (
                "หุ่น noun model animal",
                "unit replica animal\nconcept model replica หุ่น\nisa model animal",
                "ผมมีหุ่น3ตัว",
            ),
        ] {
            let e = Engine::with_knowledge(words, kb).unwrap();
            let mut s = reports(&e, &["ผมมีสัตว์1ตัว", text]);
            let r = check(&e, &mut s, SUM, Verdict::Entailed);
            assert_eq!(r.total, Some(1));
        }
    }
    #[test]
    fn transfer_with_and_without_disjointness() {
        let words = "สิ่งพิมพ์ noun publication volume\nตำรา noun manual volume\nคู่มือ noun manual volume\nวารสาร noun journal volume";
        let kb = "concept publication publication สิ่งพิมพ์\nconcept manual publication ตำรา\nconcept journal publication วารสาร\nisa manual publication\nisa journal publication";
        for disjoint in [false, true] {
            let data = if disjoint {
                format!("{kb}\ndisjoint manual journal")
            } else {
                kb.into()
            };
            let e = Engine::with_knowledge(words, &data).unwrap();
            let mut s = reports(
                &e,
                &[
                    "ผมมีสิ่งพิมพ์4เล่ม",
                    "ผมมีคู่มือ2เล่ม",
                    "ผมมีตำรา2เล่ม",
                    "ผมมีวารสาร3เล่ม",
                    "ผมมีแมว2ตัว",
                ],
            );
            for (q, v) in [
                ("ผมมีสิ่งพิมพ์อะไรบ้าง", Verdict::Entailed),
                ("ผมมีสิ่งพิมพ์รวมกี่เล่ม", Verdict::Unknown),
                ("ผมมีตำรากับวารสารอะไรมากกว่า", Verdict::Entailed),
            ] {
                if disjoint {
                    conflict(&e, &mut s, q);
                } else {
                    check(&e, &mut s, q, v);
                }
            }
            assert_eq!(check(&e, &mut s, SUM, Verdict::Entailed).total, Some(2));
        }
    }
    #[test]
    fn widened_minimum_and_budget() {
        let e = Engine::default();
        let mut s = reports(
            &e,
            &["ผมมีสัตว์4294967295ตัว", "ผมมีแมว4294967295ตัว", "ผมมีหมา1ตัว"],
        );
        let r = conflict(&e, &mut s, PAIR);
        assert!(r.limitations.join("").contains("4294967296"));
        assert!(r.trace.iter().any(|p| matches!(
            p,
            Proof::CountBound {
                minimum: 4294967296,
                maximum: u32::MAX,
                ..
            }
        )));
        let full = ask(&e, &mut s, PAIR);
        let mut limits = full.reason_work;
        limits.rules -= 1;
        let t = Engine::default()
            .with_reasoning_limits(limits)
            .turn(&mut s, PAIR);
        assert_eq!(t.status, Status::Incomplete);
        assert_eq!(t.plan, Plan::Retry);
        assert!(t.chosen.is_none() && t.reasoning.is_none() && t.focus_after.is_none());
        assert_eq!((t.revision_before, t.revision_after), (3, 3));
    }
    #[test]
    fn both_inconsistent_families_are_visible() {
        let e =
            Engine::with_knowledge("", "isa whale fish\nisa book pen\ndisjoint book pen").unwrap();
        let r = check(
            &e,
            &mut Session::default(),
            "วาฬเป็นหนังสือไหม",
            Verdict::Conflict,
        );
        for (x, y) in [("fish", "mammal"), ("book", "pen")] {
            assert!(r.trace.contains(&Proof::Disjoint(x.into(), y.into())));
        }
        let mut s = reports(&e, &["ผมมีหนังสือ1เล่ม", "ผมมีแมว1ตัว"]);
        check(&e, &mut s, SUM, Verdict::Entailed);
    }
}

#[test]
fn another_parent_of_a_reported_descendant_is_relevant() {
    let e = Engine::with_knowledge(
        "สัตว์น้ำ noun aquatic animal",
        "concept aquatic living สัตว์น้ำ\nisa whale aquatic",
    )
    .unwrap();
    let s = &mut Session::default();
    e.turn(s, "ผมมีสัตว์น้ำ1ตัว");
    e.turn(s, "ผมมีวาฬ2ตัว");
    for q in [SUM, "ผมมีสัตว์เลี้ยงลูกด้วยนมอะไรบ้าง"]
    {
        let r = check(&e, s, q, Verdict::Conflict);
        assert!(
            r.trace
                .contains(&Proof::IsA("whale".into(), "aquatic".into()))
        );
        assert!(r.trace.contains(&Proof::CountBound {
            parent: "aquatic".into(),
            children: vec!["whale".into()],
            maximum: 1,
            minimum: 2
        }));
    }
}
#[test]
fn incompatible_branch_is_excluded_before_consistency() {
    let e = Engine::with_knowledge(
        "ตำรา noun manual volume",
        "concept manual publication ตำรา\nisa manual book\nisa book animal",
    )
    .unwrap();
    let s = &mut Session::default();
    for q in ["ผมมีหนังสือ1เล่ม", "ผมมีตำรา2เล่ม", "ผมมีแมว3ตัว"]
    {
        e.turn(s, q);
    }
    assert_eq!(check(&e, s, SUM, Verdict::Entailed).total, Some(3));
    check(&e, s, "ผมมีหนังสือรวมกี่เล่ม", Verdict::Conflict);
}
#[test]
fn several_descendants_are_checked_without_double_counting_intermediate_groups() {
    let e = Engine::default();
    let s = &mut Session::default();
    for text in [
        "ผมมีสัตว์6ตัว",
        "ผมมีสัตว์เลี้ยงลูกด้วยนม5ตัว",
        "ผมมีแมว2ตัว",
        "ผมมีหมา3ตัว",
        "ผมมีปลา1ตัว",
    ] {
        e.turn(s, text);
    }
    check(&e, s, SUM, Verdict::Unknown);
    e.turn(s, "ผมมีสัตว์5ตัว");
    let r = check(&e, s, SUM, Verdict::Conflict);
    assert!(r.trace.iter().any(|p| matches!(
        p,
        Proof::CountBound {
            maximum: 5,
            minimum: 6,
            ..
        }
    )));
}

#[test]
fn minimum_requires_three_disjoint_groups_and_complete_trace() {
    let e = Engine::default();
    let s = &mut Session::default();
    for input in ["ผมมีสัตว์5ตัว", "ผมมีแมว2ตัว", "ผมมีหมา2ตัว", "ผมมีวาฬ2ตัว"]
    {
        e.turn(s, input);
    }
    for q in [SUM, "ผมมีสัตว์อะไรบ้าง", "ผมมีสัตว์กับหมาอะไรมากกว่า"]
    {
        let t = ask(&e, s, q);
        let r = t.reasoning.unwrap();
        assert_eq!(r.verdict, Verdict::Conflict);
        assert!(r.trace.contains(&Proof::CountBound {
            parent: "animal".into(),
            children: vec!["cat".into(), "dog".into(), "whale".into()],
            maximum: 5,
            minimum: 6
        }));
        assert_eq!(
            r.trace
                .iter()
                .filter(|p| matches!(p, Proof::Disjoint(..)))
                .count(),
            3
        );
        let mut limits = t.reason_work;
        limits.trace -= 1;
        let short = Engine::default().with_reasoning_limits(limits).turn(s, q);
        assert_eq!(short.status, Status::Incomplete);
        assert!(short.rules.contains(&"limit.trace"));
        assert!(short.reasoning.is_none() && short.chosen.is_none());
        assert_eq!(short.plan, Plan::Retry);
        assert_eq!(s.revision(), 4);
    }
}

// กราฟตาม G11 ลูกสามกลุ่ม 4+4+4 แยกกัน แต่แต่ละกลุ่มมีคู่ลวงจำนวน 5
fn bound_graph(reverse: bool, complete: bool) -> Engine {
    let mut words = vec![];
    let mut facts = vec![];
    for id in ["a", "b", "c", "d", "e", "f"] {
        words.push(format!("กลุ่ม{id} noun {id} animal"));
        facts.push(format!("concept {id} living กลุ่ม{id}"));
        facts.push(format!("isa {id} animal"));
    }
    for (x, y) in [("a", "b"), ("b", "c"), ("a", "d"), ("b", "e"), ("c", "f")] {
        facts.push(format!("disjoint {x} {y}"));
    }
    if complete {
        facts.push("disjoint a c".into());
    }
    if reverse {
        facts.reverse();
        words.reverse();
    }
    Engine::with_knowledge(&words.join("\n"), &facts.join("\n")).unwrap()
}

#[test]
fn disjoint_subset_survives_heavier_distractors() {
    // อ้างอิงอิสระ ตรวจ 64 ชุดจากตารางคู่โดยไม่เรียกตัวค้นของระบบ
    for complete in [true, false] {
        let mut pairs = vec![(0, 1), (1, 2), (0, 3), (1, 4), (2, 5)];
        if complete {
            pairs.push((0, 2));
        }
        let best = (0..64)
            .map(|mask| {
                let ids = (0..6).filter(|i| mask & (1 << i) != 0).collect::<Vec<_>>();
                if ids
                    .iter()
                    .any(|&i| ids.iter().any(|&j| i < j && !pairs.contains(&(i, j))))
                {
                    0
                } else {
                    ids.iter().map(|&i| [4, 4, 4, 5, 5, 5][i]).sum::<usize>()
                }
            })
            .max()
            .unwrap();
        assert_eq!(best, if complete { 12 } else { 9 });
        for reverse in [true, false] {
            let e = bound_graph(reverse, complete);
            let mut s = Session::default();
            e.turn(&mut s, "ผมมีสัตว์10ตัว");
            let mut rows = ["a4", "b4", "c4", "d5", "e5", "f5"];
            if reverse {
                rows.reverse();
            }
            for row in rows {
                e.turn(&mut s, &format!("ผมมีกลุ่ม{row}ตัว"));
            }
            assert_eq!(s.revision(), 7);
            for q in ["ผมมีสัตว์อะไรบ้าง", SUM] {
                let t = ask(&e, &mut s, q);
                let r = t.reasoning.unwrap();
                if best > 10 {
                    assert_eq!(r.verdict, Verdict::Conflict);
                    assert!(r.trace.contains(&Proof::CountBound {
                        parent: "animal".into(),
                        children: vec!["a".into(), "b".into(), "c".into()],
                        maximum: 10,
                        minimum: 12
                    }));
                    for (a, b) in [("a", "b"), ("b", "c"), ("a", "c")] {
                        assert!(r.trace.contains(&Proof::Disjoint(a.into(), b.into())));
                    }
                    assert!(
                        r.total.is_none() && !r.trace.iter().any(|p| matches!(p, Proof::Add(..)))
                    );
                } else {
                    assert_eq!(
                        r.verdict,
                        if q == SUM {
                            Verdict::Unknown
                        } else {
                            Verdict::Entailed
                        }
                    );
                    assert!(
                        !r.trace
                            .iter()
                            .any(|p| matches!(p, Proof::CountBound { .. }))
                    );
                }
                let mut limits = t.reason_work;
                limits.rules -= 1;
                let short = e.clone().with_reasoning_limits(limits).turn(&mut s, q);
                assert_eq!(short.status, Status::Incomplete);
                assert!(
                    short.reasoning.is_none()
                        && short.chosen.is_none()
                        && short.plan == Plan::Retry
                );
                assert_eq!(s.revision(), 7);
            }
        }
    }
}

#[test]
fn specific_attribute_uses_only_requested_evidence() {
    let e = Engine::default();
    for (noun, voice) in [("แมว", "เมี้ยว"), ("หมา", "โฮ่ง"), ("สุนัข", "โฮ่ง")]
    {
        let mut s = Session::default();
        let t = ask(&e, &mut s, &format!("{noun}ร้องอย่างไร"));
        let r = t.reasoning.unwrap();
        assert_eq!(t.plan, Plan::Reasoned(Verdict::Entailed));
        assert_eq!(t.chosen.unwrap().frame, Frame::Reason(r.query.clone()));
        assert!(t.response.contains(voice));
        assert_eq!(
            r.trace
                .iter()
                .filter(|p| matches!(p, Proof::Property { .. }))
                .count(),
            1
        );
        assert!(r.trace.iter().any(|p|matches!(p,Proof::Property{key,value,subject,origin} if key=="voice" && value==voice && origin==subject)));
        let why = ask(&e, &mut s, "คุณรู้ได้ยังไง");
        assert_eq!(why.proof_source, Some((1, 0)));
        assert_eq!(why.reasoning.unwrap().trace, r.trace);
        assert!(why.response.contains(voice));
    }
    check(&e, &mut Session::default(), "ปลาร้องยังไง", Verdict::Unknown);
}

#[test]
fn topical_definition_and_canonical_comparison() {
    let e = Engine::default();
    let s = &mut Session::default();
    let a = check(&e, s, "แมวคืออะไร", Verdict::Entailed);
    let b = check(&e, s, "แมวมันคืออะไรอะ", Verdict::Entailed);
    assert_eq!(a.query, b.query);
    assert_eq!(a.trace, b.trace);
    for q in ["หมากับสุนัขต่างกันไหม", "สุนัขกับหมาต่างกันอย่างไร"]
    {
        let t = ask(&e, s, q);
        assert_eq!(t.plan, Plan::Reasoned(Verdict::Contradicted));
        assert!(t.response.contains("แนวคิดเดียวกัน"));
        assert!(
            !t.reasoning
                .unwrap()
                .trace
                .iter()
                .any(|p| matches!(p, Proof::Compared { .. }))
        );
    }
    let t = ask(&e, s, "แมวกับสุนัขต่างกันไหม");
    assert_eq!(t.chosen.unwrap().act, Act::AskWhether);
    assert!(t.response.contains("เมี้ยว") && t.response.contains("โฮ่ง"));
    check(&e, s, "หนังสือกับปากกาต่างกันไหม", Verdict::Unknown);
}

#[test]
fn root_distinguishes_known_unit_from_missing_concept() {
    let e = Engine::with_knowledge("ตำรา noun manual volume", "").unwrap();
    let s = &mut Session::default();
    let root = check(&e, s, "หนังสือคืออะไร", Verdict::Unknown);
    assert!(root.trace.contains(&Proof::TypeUnit(
        "book".into(),
        SemanticType("publication".into()),
        Classifier("volume".into())
    )));
    assert!(root.findings.is_empty() && root.limitations.join("").contains("เล่ม"));
    let missing = check(&e, s, "ตำราคืออะไร", Verdict::Unknown);
    assert!(missing.trace.is_empty());
    assert!(e.turn(s, "ซอร์กคืออะไร").reasoning.is_none());
}

#[test]
fn mention_answers_existence_without_creating_count_authority() {
    let e = Engine::default();
    let mut s = Session::default();
    assert_eq!(ask(&e, &mut s, "ผมมีแมวไหม").plan, Plan::Unknown);
    e.turn(&mut s, "ผมมีแมว");
    let t = ask(&e, &mut s, "ผมมีแมวไหม");
    assert!(
        t.response.contains("เคย") && t.response.contains("ไม่ระบุจำนวน"),
        "{}",
        t.response
    );
    assert!(t.chosen.unwrap().fact_turn.is_none() && s.memory().next().is_none());
    assert_eq!(e.turn(&mut s, "แก้เป็นสามตัว").plan, Plan::Clarify);
    for raw in ["มาลีมีแมวไหม", "ผมมีหมาไหม", "เมื่อวานผมมีแมวไหม"]
    {
        assert_eq!(ask(&e, &mut s, raw).plan, Plan::Unknown);
    }
    assert_eq!(e.turn(&mut s, "ผมมีแมวกี่ตัว").plan, Plan::Unknown);
    assert_eq!(s.revision(), 0);
    let missing = e.turn(&mut s, "แก้เป็นสามตัว");
    assert_eq!(missing.plan, Plan::Clarify);
    assert!(missing.issues.contains(&ReferenceIssue::MissingFact));
    assert_eq!(e.turn(&mut s, "ผมมีแมวสองตัว").plan, Plan::Recorded(2));
    assert_eq!(e.turn(&mut s, "แก้เป็นสามตัว").plan, Plan::Recorded(3));
    e.turn(&mut s, "ผมมีแมว");
    assert_eq!(ask(&e, &mut s, "ผมมีแมวไหม").plan, Plan::Matches(true));
    e.turn(&mut s, "ผมไม่มีแมว");
    assert_eq!(ask(&e, &mut s, "ผมมีแมวไหม").plan, Plan::Matches(false));
    assert_eq!(e.turn(&mut s, "ผมมีแมว").plan, Plan::Dispute);
    assert_eq!(ask(&e, &mut s, "ผมมีแมวไหม").plan, Plan::Unknown);
    e.turn(&mut s, "ผมมีแมว2ตัว");
    assert_eq!(ask(&e, &mut s, "ผมมีแมวไหม").plan, Plan::Matches(true));
    s.reset();
    assert_eq!(ask(&e, &mut s, "ผมมีแมวไหม").plan, Plan::Unknown);
}

#[test]
fn attribute_transfer_respects_local_inherited_and_conflicting_values() {
    let lex = format!("{WORDS}\nผิว attribute skin -");
    let e = Engine::with_knowledge(&lex, KB).unwrap();
    let s = &mut Session::default();
    let r = check(&e, s, "นกคืออะไร", Verdict::Entailed);
    assert!(
        r.trace
            .contains(&Proof::IsA("bird".into(), "animal".into()))
    );
    let r = check(&e, s, "เจ้านกแก้วผิวยังไง", Verdict::Entailed);
    assert!(r.trace.iter().any(|p|matches!(p,Proof::Property{origin,subject,key,..} if origin.0=="bird" && subject.0=="parrot" && key=="skin")));
    check(&e, s, "นกแก้วร้องอย่างไร", Verdict::Unknown);
    check(&e, s, "นกร้องอย่างไร", Verdict::Entailed);
    let conflict =
        Engine::with_knowledge(&lex, &format!("{KB}\nproperty parrot skin ค่าอื่น")).unwrap();
    check(&conflict, s, "นกแก้วผิวอย่างไร", Verdict::Conflict);
    let root = Engine::with_knowledge(&lex, &KB.replace("isa bird animal", "")).unwrap();
    let r = check(&root, s, "นกคืออะไร", Verdict::Entailed);
    assert!(r.findings.join("").contains("จิ๊บ") && !r.limitations.is_empty());
    assert!(!r.trace.iter().any(|p| matches!(p, Proof::IsA(..))));
    assert!(Engine::with_knowledge("สี attribute missing -", "").is_err());
}

#[test]
fn mention_turn_is_scoped_to_owner_item_session_and_budget() {
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "มาลีมีสุนัข");
    for question in ["มาลีมีหมาไหม", "มาลีไม่มีหมาไหม"]
    {
        let t = e.turn(&mut s, question);
        assert_eq!(t.plan, Plan::Mentioned);
        assert_eq!(t.mention_turn, Some(1));
        assert_eq!(t.revision_after, 0);
        assert!(t.chosen.unwrap().fact_turn.is_none());
        let short = e
            .clone()
            .with_memory_limits(t.memory_steps - 1, 256)
            .turn(&mut s, question);
        assert_eq!(short.status, Status::Incomplete);
        assert!(short.mention_turn.is_none() && short.chosen.is_none());
        assert_eq!(
            e.turn(&mut Session::default(), question).plan,
            Plan::Unknown
        );
    }
    e.turn(&mut s, "มาลีมีหมาสองตัว");
    let t = ask(&e, &mut s, "มาลีมีสุนัขไหม");
    assert_eq!((t.plan, t.mention_turn), (Plan::Matches(true), None));
}

#[test]
fn knowledge_budget_and_published_trace_remain_bounded() {
    let e = Engine::default();
    let mut s = Session::default();
    let t = ask(&e, &mut s, "แมวร้องอย่างไร");
    for i in 0..6 {
        let mut l = t.reason_work;
        let fields = [
            &mut l.retrieval,
            &mut l.traversal,
            &mut l.rules,
            &mut l.evidence,
            &mut l.conclusions,
            &mut l.trace,
        ];
        *fields[i] -= 1;
        let short = e
            .clone()
            .with_reasoning_limits(l)
            .turn(&mut Session::default(), "แมวร้องอย่างไร");
        assert_eq!(short.status, Status::Incomplete);
        assert!(
            short.reasoning.is_none() && short.chosen.is_none() && !short.response.contains("เมี้ยว")
        );
    }
    let mut other = Session::default();
    assert!(
        e.turn_with_output(&mut other, "แมวร้องอย่างไร", |_| Err(()))
            .is_err()
    );
    let why = ask(&e, &mut other, "คุณรู้ได้ยังไง");
    assert!(why.proof_source.is_none() && why.reasoning.is_none());
    e.turn(&mut s, "ผมมีแมวสองตัว");
    let before = ask(&e, &mut s, SUM);
    e.turn(&mut s, "ผมมีแมวสี่ตัว");
    let why = ask(&e, &mut s, "ทำไมถึงเป็น2");
    assert_eq!(why.proof_source, Some((before.context_after, 1)));
    assert_eq!(
        why.reasoning.unwrap().trace,
        before.reasoning.unwrap().trace
    );
    assert_eq!(why.revision_after, 2);
}

#[test]
fn all_four_child_disjoint_graphs_agree_with_independent_subsets() {
    let names = ["กา", "ขา", "คา", "งา"];
    let pairs = [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)];
    let weights = [2u32, 3, 4, 5];
    let mut lex = vec![];
    let mut base = vec![];
    for (i, name) in names.iter().enumerate() {
        lex.push(format!("กลุ่ม{name} noun child{i} animal"));
        base.push(format!(
            "concept child{i} living กลุ่ม{name}\nisa child{i} animal"
        ));
    }
    for graph in 0..64 {
        let mut kb = base.clone();
        for (bit, (a, b)) in pairs.iter().enumerate() {
            if graph & (1 << bit) != 0 {
                kb.push(format!("disjoint child{a} child{b}"));
            }
        }
        let e = Engine::with_knowledge(&lex.join("\n"), &kb.join("\n")).unwrap();
        let mut s = Session::default();
        for (i, name) in names.iter().enumerate() {
            e.turn(&mut s, &format!("ผมมีกลุ่ม{name}{}ตัว", weights[i]));
        }
        assert_eq!(s.revision(), 4);
        let allowed = |set: usize| {
            pairs.iter().enumerate().all(|(bit, (a, b))| {
                set & (1 << a) == 0 || set & (1 << b) == 0 || graph & (1 << bit) != 0
            })
        };
        let sum = |set: usize| {
            weights
                .iter()
                .enumerate()
                .filter(|(i, _)| set & (1 << i) != 0)
                .map(|(_, n)| *n)
                .sum::<u32>()
        };
        let maximum = (1..16).filter(|&set| allowed(set)).map(sum).max().unwrap();
        for cap in [maximum, maximum - 1] {
            e.turn(&mut s, &format!("ผมมีสัตว์{cap}ตัว"));
            let r = check(
                &e,
                &mut s,
                "ผมมีสัตว์อะไรบ้าง",
                if maximum > cap {
                    Verdict::Conflict
                } else {
                    Verdict::Entailed
                },
            );
            let bounds = r
                .trace
                .iter()
                .filter_map(|step| match step {
                    Proof::CountBound {
                        children, minimum, ..
                    } => Some((children, minimum)),
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert_eq!(bounds.is_empty(), maximum == cap);
            for (ids, minimum) in bounds {
                let set = ids.iter().fold(0usize, |set, id| {
                    set | (1
                        << id
                            .0
                            .strip_prefix("child")
                            .unwrap()
                            .parse::<usize>()
                            .unwrap())
                });
                assert!(allowed(set) && set.count_ones() as usize == ids.len());
                assert_eq!(u64::from(sum(set)), *minimum);
                assert!(*minimum > u64::from(cap));
            }
        }
    }
}

#[test]
fn comparison_explanation_identifies_lexical_aliases() {
    let e = Engine::with_knowledge(WORDS, KB).unwrap();
    let mut s = Session::default();
    let t = ask(&e, &mut s, "นกแก้วกับเจ้านกแก้วต่างกันไหม");
    assert_eq!(
        t.reasoning.unwrap().trace,
        [Proof::SameConcept("parrot".into())]
    );
    let why = ask(&e, &mut s, "คุณรู้ได้ยังไง");
    assert!(why.response.contains("คลังคำ") && !why.response.contains("คุณสมบัติ"));
    assert_eq!(why.proof_source, Some((1, 0)));
}

// แยกกันทุกคู่ ยกเว้นสมาชิกของคู่เดียวกัน จึงใช้ได้มากที่สุดคู่ละหนึ่งกลุ่ม
#[test]
fn repeated_pairs_do_not_exhaust_traversal_before_twelve_children() {
    for n in [12, 16] {
        let mut kb = vec![];
        let mut words = vec![];
        let mut rows = vec![format!("ผมมีสัตว์{}ตัว", n / 2)];
        for i in 0..n {
            let name = format!("กลุ่มz{i:02}x");
            words.push(format!("{name} noun z{i:02} animal"));
            rows.push(format!("ผมมี{name}1ตัว"));
            kb.push(format!("concept z{i:02} living {name}\nisa z{i:02} animal"));
            for j in 0..i {
                if i / 2 != j / 2 {
                    kb.push(format!("disjoint z{j:02} z{i:02}"));
                }
            }
        }
        let e = Engine::with_knowledge(&words.join("\n"), &kb.join("\n")).unwrap();
        let mut s = Session::default();
        for row in &rows {
            e.turn(&mut s, row);
        }
        let t = e.turn(&mut s, "ผมมีสัตว์อะไรบ้าง");
        assert_eq!(t.revision_after, n + 1);
        if n == 12 {
            assert_eq!(t.plan, Plan::Reasoned(Verdict::Entailed));
            assert!(t.reason_work.traversal < t.reason_limits.traversal);
        } else {
            assert_eq!(t.status, Status::Incomplete);
            assert!(t.reasoning.is_none() && t.chosen.is_none() && t.plan == Plan::Retry);
        }
    }
}

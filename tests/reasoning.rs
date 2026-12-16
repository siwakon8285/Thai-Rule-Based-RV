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

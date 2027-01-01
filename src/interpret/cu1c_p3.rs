use super::*;

fn engines() -> [Engine; 2] {
    [
        Engine::default(),
        Engine::default().with_production_semantics(),
    ]
}

// ตรวจหลักฐานก่อน resolve แยกจากสิทธิ์ของข้อเสนอหลังเลือก
#[test]
fn full_path() {
    for e in engines() {
        for (social, act) in [("สวัสดี", Act::Greet), ("ขอบคุณ", Act::Thank)]
        {
            let s = Session::default();
            let raw = format!("เอไอ {social}นะครับ");
            let mut t = Turn::new(
                &s,
                raw.clone(),
                e.lex.clone(),
                e.limits,
                e.memory_budget,
                e.capacity,
            );
            t.scan_budget = e.scan_budget;
            t.edge_budget = e.edge_budget;
            t.budget = e.budget;
            e.lex.scan(&raw, &mut t).unwrap();
            Search {
                count_gate: CountGate::Single,
                blocked_inquiries: vec![],
                blocked_units: vec![],
                knowledge: Some(&e.knowledge),
                turn: &mut t,
                snapshot: &s,
            }
            .walk(false)
            .unwrap();
            assert!(t.chosen.is_none());
            assert!(t.candidates.len() >= 2, "{raw}: {:?}", t.candidates);
            for c in &t.candidates {
                assert_eq!(c.frame, Frame::Contact);
                assert_eq!(c.act, act);
                assert_eq!(c.reference, Reference::DirectSpeech);
                assert_eq!(c.anchors[0].role, Role::Address);
                assert_eq!(c.anchors[1].role, Role::Predicate);
                assert!(c.anchors[2..].iter().all(|a| a.role == Role::Ending));
                for (a, i) in c.anchors.iter().zip(&c.edges) {
                    assert_eq!(a.edge, *i);
                    let w = &t.evidence[*i];
                    assert_eq!(&raw[w.span.clone()], w.surface);
                }
            }
            let selected = e.turn(&mut Session::default(), &raw);
            let c = selected.chosen.unwrap();
            assert_eq!(c.alternatives.len() + 1, t.candidates.len());
            for path in &t.candidates {
                assert!(path.edges == c.edges || c.alternatives.contains(&path.edges));
            }
        }
    }
}

#[test]
fn transfer() {
    let rows = [
        "ผู้ช่วย address assistant -",
        "ฮัลโหล social greet -",
        "ขอบพระคุณ social thanks -",
    ];
    for rev in [false, true] {
        let mut words = rows;
        if rev {
            words.reverse()
        }
        let base = Engine::with_resources(&words.join("\n")).unwrap();
        for e in [base.clone(), base.with_production_semantics()] {
            for (head, act) in [
                ("หวัดดี", Act::Greet),
                ("ฮัลโหล", Act::Greet),
                ("ขอบใจ", Act::Thank),
                ("ขอบพระคุณ", Act::Thank),
            ] {
                for addr in ["AI", "ผู้ช่วย"] {
                    for ending in ["", "ครับ", "ค่ะ", "นะครับ"] {
                        let bare = format!("{head}{ending}");
                        let a = e.turn(&mut Session::default(), &bare);
                        let raw = format!("{addr}{bare}");
                        let t = e.turn(&mut Session::default(), &raw);
                        assert_eq!(t.status, Status::Understood, "{raw}");
                        assert_eq!(t.chosen.unwrap().act, act);
                        assert_eq!((t.plan, t.response), (a.plan, a.response));
                        assert_eq!(t.revision_after, 0);
                    }
                }
            }
        }
    }
}

#[test]
fn competition() {
    for extra in [
        "ฮัลโหล social greet -\nฮัลโหล social thanks -",
        "ฮัลโหล social thanks -\nฮัลโหล social greet -",
    ] {
        let e = Engine::with_resources(extra).unwrap();
        let t = e.turn(&mut Session::default(), "เอไอ ฮัลโหล");
        assert_eq!(t.status, Status::Ambiguous);
        assert!(t.chosen.is_none() && t.revision_after == 0);
        for act in [Act::Greet, Act::Thank] {
            assert!(t.candidates.iter().any(|c| c.act == act));
        }
    }
    // คู่แข่งเป็นอีกกรอบหนึ่งบนขอบเดียวกัน
    for extra in [
        "เอไอ owner guest -\nสวัสดี state happy -",
        "สวัสดี state happy -\nเอไอ owner guest -",
    ] {
        let e = Engine::with_resources(extra).unwrap();
        let t = e.turn(&mut Session::default(), "เอไอ สวัสดี");
        assert!(
            t.chosen.is_none() && t.revision_after == 0 && t.status == Status::Ambiguous,
            "{:?}",
            t.candidates
        );
    }
}

#[test]
fn partial_rival() {
    let e = Engine::with_resources("เอไอ owner guest -\nทัก transitive listen audio").unwrap();
    let t = e.turn(&mut Session::default(), "เอไอ ทัก");
    assert!(!t.partials.is_empty());
    assert!(t.candidates.iter().any(|c| c.frame == Frame::Contact));
    assert!(t.chosen.is_none() && t.status == Status::Ambiguous && t.revision_after == 0);
}

#[test]
fn authority() {
    for e in engines() {
        for (prefix, next, writes) in [
            (&["เพื่อนผมชื่อ«กานต์»"][..], "เขาชอบชา", true),
            (&["เพื่อนผมชื่อ«กานต์»", "กานต์ชอบอะไร"], "เขาชอบชา", false),
            (&["เพื่อนผมชื่อ«กานต์»", "พี่ผมชื่อ«อรุณ»"], "เขาชอบชา", false),
            (&["ผมมีแมวสองตัว"], "แก้เป็นสามตัว", false),
            (&["ผมมีแมวสองตัว"], "หมาอีกสามตัว", false),
            (&["ผมฟัง"], "เพลง", false),
            (&["ผมชื่อZelora"], "ใช่ครับ", false),
            (&["แมวร้องอย่างไร"], "คุณรู้ได้ยังไง", false),
            (&["มาลีชอบกาแฟ"], "เขาชอบอะไร", false),
        ] {
            for contact in ["สวัสดีครับ", "ขอบคุณครับ"] {
                for fail in [false, true] {
                    let run = |raw: &str| {
                        let mut s = Session::default();
                        for x in prefix {
                            e.turn(&mut s, x);
                        }
                        let identity = s.identity.clone();
                        let before = s.revision;
                        let turn = s.discourse.turn;
                        let topic = s.discourse.topic.clone();
                        let facts = format!("{:?}", s.facts);
                        let people = s.people.clone();
                        let proof = format!("{:?}", s.discourse.proof);
                        let t = e.analyze(&s, raw);
                        let (_, delta) = prepare(&t, &s);
                        assert!(
                            matches!(delta.change, Change::Keep) && delta.source.is_none(),
                            "{raw}"
                        );
                        assert!(s.validate(delta).is_some());
                        let result = e
                            .turn_with_output(&mut s, raw, |_| if fail { Err(()) } else { Ok(()) });
                        assert_eq!(result.is_err(), fail);
                        assert!(Arc::ptr_eq(&identity, &s.identity));
                        assert_eq!(s.revision, before);
                        assert_eq!(s.people, people);
                        assert_eq!(format!("{:?}", s.facts), facts);
                        assert_eq!(s.discourse.topic, topic);
                        assert_eq!(s.discourse.turn, turn + 1);
                        assert_eq!(format!("{:?}", s.discourse.proof), proof);
                        assert!(
                            s.discourse.focus.is_none()
                                && s.pending().is_none()
                                && s.discourse.published_name.is_none()
                        );
                        let u = e.turn(&mut s, next);
                        assert_eq!(u.revision_after, before + u64::from(writes), "{prefix:?}");
                        if writes {
                            assert!(
                                matches!(u.chosen.as_ref().unwrap().frame,Frame::Interest{actor:Entity::Related(ref relation,1),..} if relation=="friend")
                            );
                            assert_eq!(u.chosen.as_ref().unwrap().focus_turn, Some(1));
                            assert!(e.turn(&mut s, "กานต์ชอบอะไร").response.contains("ชา"));
                        }
                        format!("{u:?} {:?}", s.facts)
                    };
                    assert_eq!(run(contact), run(&format!("เอไอ {contact}")));
                }
            }
        }
    }
}

#[test]
fn rejected_proposal() {
    let e = Engine::default();
    for case in 0..3 {
        let mut s = Session::default();
        let (mut t, labels) = e.analyze_for_output(&s, "AI ขอบใจ");
        let (plan, delta) = prepare(&t, &s);
        assert_eq!(plan, Plan::Welcome);
        t.plan = plan;
        match case {
            0 => s.reset(),
            1 => s = Session::default(),
            _ => {
                e.turn(&mut s, "สวัสดี");
            }
        }
        let turn = s.discourse.turn;
        let rejected = e.finish_with_labels(&mut s, t, delta, labels);
        assert_eq!(rejected.plan, Plan::Retry);
        assert!(!rejected.response.contains("ยินดี"));
        assert_eq!(s.discourse.turn, turn);
        assert!(s.pending().is_none() && s.discourse.proof.is_none() && s.revision == 0);
    }
}

// ทางอ่านตอบรับที่ชนกับคำทักทายคัดค้านได้ แต่ไม่มีสิทธิ์ใช้ Address เปิดการตอบรับ
#[test]
fn excluded_act_competes() {
    for extra in ["โอเค social greet -", "ดี social thanks -"] {
        let e = Engine::with_resources(extra).unwrap();
        let word = extra.split_whitespace().next().unwrap();
        let bare = format!("{word}ครับ");
        let a = e.turn(&mut Session::default(), &bare);
        assert_eq!(a.status, Status::Ambiguous);
        let raw = format!("AI {bare}");
        let mut s = Session::default();
        let mut t = e.analyze(&s, &raw);
        assert!(t.candidates.iter().all(|c| c.act != Act::Acknowledge));
        assert!(t.chosen.is_none() && t.issues.contains(&ReferenceIssue::CompetingIntent));
        let (plan, delta) = prepare(&t, &s);
        t.plan = plan;
        assert_eq!(e.finish(&mut s, t, delta).plan, Plan::Clarify);
    }
}

#[test]
fn limits() {
    let raw = "เอไอ ขอบคุณนะครับ";
    for e in engines() {
        let t = e.turn(&mut Session::default(), raw);
        assert_eq!(t.plan, Plan::Welcome);
        let Work {
            partial: p,
            expansion: x,
            grouping: g,
        } = t.work;
        let (scan, edges, n) = (t.scan_steps, t.evidence.len(), t.steps);
        println!(
            "scan={scan} edges={edges} search={n} partial={p} expansion={x} grouping={g} memory={}",
            t.memory_steps
        );
        let exact = e
            .with_lexical_limits(scan, edges)
            .with_budget(n)
            .with_work_limits(p, x, g);
        assert_eq!(exact.turn(&mut Session::default(), raw).plan, Plan::Welcome);
        for low in [
            exact.clone().with_lexical_limits(scan - 1, edges),
            exact.clone().with_lexical_limits(scan, edges - 1),
            exact.clone().with_budget(n - 1),
            exact.clone().with_work_limits(p - 1, x, g),
            exact.clone().with_work_limits(p, x - 1, g),
            exact.with_work_limits(p, x, g - 1),
        ] {
            let r = low.turn(&mut Session::default(), raw);
            assert_eq!(r.status, Status::Incomplete, "{:?}", r.rules);
            assert!(r.chosen.is_none() && r.revision_after == 0 && r.plan == Plan::Retry);
        }
    }
}

#[test]
fn boundaries_and_expiry() {
    for e in engines() {
        for boundary in [
            "\r", "\n", "\u{b}", "\u{c}", "\u{85}", "\u{2028}", "\u{2029}",
        ] {
            let t = e.turn(&mut Session::default(), &format!("AI{boundary}สวัสดี"));
            assert!(t.chosen.is_none() && t.revision_after == 0);
        }
        for contact in ["AI ขอบคุณ", "AI สวัสดี"] {
            let mut s = Session::default();
            e.turn(&mut s, "ผมมีแมวสองตัว");
            let q = e.turn(&mut s, "รวมกี่ตัว");
            for age in 1..=3 {
                e.turn(&mut s, contact);
                assert_eq!(
                    s.discourse.proof.as_ref().map(|p| p.turn),
                    (age < 3).then_some(q.context_after)
                );
            }
            assert!(e.turn(&mut s, "ทำไมถึงเป็นสอง").proof_source.is_none());
            s.reset();
            assert!(s.facts.is_empty() && s.discourse.topic.is_none());
            e.turn(&mut s, "ผมชื่อZelora");
            assert!(s.discourse.published_name.is_some());
            e.turn(&mut s, contact);
            assert!(s.discourse.published_name.is_none() && s.pending().is_none());
            assert_eq!(e.turn(&mut s, "ใช่").revision_after, 0);
        }
    }
}

// ทางตอบรับเป็นพยานคัดค้านเท่านั้น ต้องไม่ใช้ Contact สะพานไปเขียนรอบถัดไป
#[test]
fn blocked_report_after_address() {
    for prod in [false, true] {
        let base = Engine::with_resources("โอเค social greet -").unwrap();
        let e = if prod {
            base.with_production_semantics()
        } else {
            base
        };
        for raw in ["โอเคครับ", "AI โอเคครับ"] {
            let mut s = Session::default();
            e.turn(&mut s, "เพื่อนผมชื่อ«กานต์»");
            let before = format!("{:?}", s.facts);
            let t = e.analyze(&s, raw);
            let (plan, delta) = prepare(&t, &s);
            assert_eq!(plan, Plan::Clarify, "{raw}");
            assert!(matches!(delta.change, Change::Clear));
            let t = e.turn(&mut s, raw);
            assert!(t.chosen.is_none() && t.status == Status::Ambiguous);
            assert!(t.candidates.iter().any(|c| c.act == Act::Greet));
            if raw.starts_with("AI") {
                assert!(t.issues.contains(&ReferenceIssue::CompetingIntent));
                assert!(t.candidates.iter().all(|c| c.act != Act::Acknowledge));
            }
            assert!(t.topic_after.is_none() && t.focus_after.is_none() && s.pending().is_none());
            assert_eq!((t.context_after, t.revision_after), (2, 1));
            let u = e.turn(&mut s, "เขาชอบชา");
            assert_eq!(u.plan, Plan::Prompt(Clarification::Person));
            assert_eq!(u.revision_after, 1);
            assert_eq!(before, format!("{:?}", s.facts));
        }
    }
}

#[test]
fn social_rivals_and_equivalence() {
    for (primary, other) in [
        ("greet", "ack"),
        ("thanks", "ack"),
        ("greet", "thanks"),
        ("thanks", "opening"),
    ] {
        for (a, b) in [(primary, other), (other, primary)] {
            let rows = format!("ผู้ช่วย address assistant -\nโบกมือ social {a} -\nโบกมือ social {b} -");
            let base = Engine::with_resources(&rows).unwrap();
            for e in [base.clone(), base.with_production_semantics()] {
                for address in ["AI", "ผู้ช่วย"] {
                    let mut s = Session::default();
                    let raw = format!("{address} โบกมือนะครับ");
                    let t = e.turn(&mut s, &raw);
                    assert_eq!(t.status, Status::Ambiguous, "{rows} {raw}");
                    assert!(t.chosen.is_none() && t.pending.is_none() && t.plan == Plan::Clarify);
                    if other == "opening" {
                        let t = e.turn(&mut s, &format!("{address} โบกมือ"));
                        assert_eq!(t.plan, Plan::Welcome);
                    }
                }
            }
        }
    }
    // opening สุภาพที่ต้นบททำหน้าที่เหมือน greet แต่หลังเปิดบทเป็นการตอบรับ
    let e = Engine::with_resources("ดี social greet -").unwrap();
    for raw in ["ดีครับ", "AI ดีครับ"] {
        let mut s = Session::default();
        assert_eq!(e.turn(&mut s, raw).plan, Plan::Greet);
        assert_eq!(e.turn(&mut s, raw).status, Status::Ambiguous);
    }
}

#[test]
fn no_lexical_veto() {
    let e =
        Engine::with_resources("ขอบใจ noun cat animal\nขอบ social ack -\nขอบใจ social opening -")
            .unwrap();
    let t = e.turn(&mut Session::default(), "AI ขอบใจ");
    assert_eq!(t.plan, Plan::Welcome);
    assert!(t.issues.is_empty());
    for raw in [
        "AI โอเค",
        "AI ดีครับ",
        "AI «ขอบใจ»",
        "AI ขอบใจ?",
        "ถ้าAI ขอบใจ",
        "AI ไม่ขอบใจ",
        "AI ขอบใจXYZ",
        "AI\nขอบใจ",
    ] {
        let t = e.turn(&mut Session::default(), raw);
        assert!(
            !t.candidates.iter().any(Candidate::addressed_contact),
            "{raw}"
        );
        assert!(!t.issues.contains(&ReferenceIssue::CompetingIntent));
        assert_eq!(t.revision_after, 0);
    }
}

#[test]
fn blocked_path_provenance_and_cutoffs() {
    for extra in ["โอเค social greet -", "โอเค social thanks -"] {
        let base = Engine::with_resources(extra).unwrap();
        for e in [base.clone(), base.with_production_semantics()] {
            let raw = "AI โอเคนะครับ";
            let t = e.turn(&mut Session::default(), raw);
            let rivals = &t.clarification_sources.blocked_social;
            assert_eq!(rivals.len(), 2);
            for r in rivals {
                assert_eq!(r.act, Act::Acknowledge);
                assert!(r.ending.softened && r.ending.polite);
                let words: Vec<_> = r.edges.iter().map(|&i| &t.evidence[i]).collect();
                assert_eq!(words[0].concept, "assistant");
                assert_eq!(words[1].concept, "ack");
                assert!(words[2..].iter().all(|w| w.class == Class::Particle));
                assert_eq!(words.last().unwrap().span.end, raw.len());
                for w in words {
                    assert_eq!(&raw[w.span.clone()], w.surface);
                }
            }
            let Work {
                partial: p,
                expansion: x,
                grouping: g,
            } = t.work;
            println!(
                "blocked {extra} scan={} edges={} steps={} partial={p} expansion={x} grouping={g} memory={}",
                t.scan_steps,
                t.evidence.len(),
                t.steps,
                t.memory_steps
            );
            let exact = e.clone().with_work_limits(p, x, g);
            let ok = exact.turn(&mut Session::default(), raw);
            assert_eq!((ok.status, ok.plan), (Status::Ambiguous, Plan::Clarify));
            assert!(ok.chosen.is_none() && ok.pending.is_none());
            for low in [
                e.clone().with_work_limits(p, x - 1, g),
                e.clone().with_work_limits(p, x, g - 1),
            ] {
                let t = low.turn(&mut Session::default(), raw);
                assert_eq!(t.status, Status::Incomplete);
                assert!(t.chosen.is_none() && t.plan == Plan::Retry && t.revision_after == 0);
            }
            for bad in [
                "AI «โอเค»",
                "AI โอเคไหม",
                "AI โอเค?",
                "AI ไม่โอเค",
                "AI\nโอเค",
                "AI โอเค QZ",
                "ถ้าAI โอเค",
            ] {
                let t = e.turn(&mut Session::default(), bad);
                assert!(t.clarification_sources.blocked_social.is_empty(), "{bad}");
                assert!(!t.candidates.iter().any(Candidate::addressed_contact));
            }
        }
    }
}

#[test]
fn rival_output_and_session_isolation() {
    let e = Engine::with_resources(
        "ผู้ช่วย address assistant -\nโบกมือ social thanks -\nโบกมือ social ack -",
    )
    .unwrap();
    for prefix in [
        &[][..],
        &["เพื่อนผมชื่อ«กานต์»"],
        &["เพื่อนผมชื่อ«กานต์»", "กานต์ชอบอะไร"],
        &["เพื่อนผมชื่อ«กานต์»", "พี่ผมชื่อ«อรุณ»"],
        &["ผมฟัง"],
        &["ผมมีแมวสองตัว"],
        &["แมวร้องอย่างไร"],
    ] {
        for fail in [false, true] {
            let run = |raw: &str| {
                let mut s = Session::default();
                for item in prefix {
                    e.turn(&mut s, item);
                }
                let facts = format!("{:?}", s.facts);
                let rev = s.revision;
                let before = s.discourse.turn;
                let proof = format!("{:?}", s.discourse.proof);
                let v = e.turn_with_output(&mut s, raw, |_| if fail { Err(()) } else { Ok(()) });
                if fail {
                    assert!(v.is_err())
                } else {
                    assert_eq!(v.unwrap().plan, Plan::Clarify)
                }
                assert_eq!(s.discourse.turn, before + 1);
                assert!(
                    s.discourse.topic.is_none()
                        && s.discourse.focus.is_none()
                        && s.pending().is_none()
                        && s.discourse.published_name.is_none()
                );
                assert_eq!(format!("{:?}", s.discourse.proof), proof);
                let next = e.turn(&mut s, "เขาชอบชา");
                assert_eq!(s.revision, rev);
                assert_eq!(format!("{:?}", s.facts), facts);
                format!("{next:?}")
            };
            assert_eq!(run("โบกมือครับ"), run("ผู้ช่วย โบกมือครับ"));
        }
    }
}

// การแข่งขันต้องตัดสินก่อนเผยแพร่หัวข้อและก่อนใช้สรรพนามในรอบต่อไป
fn sr_engines(extra: &str) -> [Engine; 2] {
    let e = Engine::with_resources(extra).unwrap();
    [e.clone(), e.with_production_semantics()]
}
fn sr_link(act: &str) {
    for word in ["ว่าไง", "ว่ายังไง"] {
        for rows in [
            format!("{word} social {act} -\nบอท address assistant -"),
            format!("บอท address assistant -\n{word} social {act} -"),
        ] {
            for e in sr_engines(&rows) {
                for prefix in ["", "AI ", "บอท "] {
                    for follow in ["เขาชื่ออะไร", "เขาชอบชา"]
                    {
                        let mut s = Session::default();
                        e.turn(&mut s, "เพื่อนผมชื่อ«กานต์»");
                        let before = format!("{:?}", s.facts);
                        let t = e.turn(&mut s, &format!("{prefix}{word}"));
                        assert_eq!((t.status, t.plan), (Status::Ambiguous, Plan::Clarify));
                        assert!(
                            t.chosen.is_none()
                                && t.topic_after.is_none()
                                && t.focus_after.is_none()
                                && t.pending.is_none()
                        );
                        if prefix.is_empty() {
                            assert_eq!(t.candidates.len(), 2);
                            assert_ne!(t.candidates[0].rules, t.candidates[1].rules);
                        } else {
                            assert_eq!(t.candidates.len(), 1);
                            assert!(t.issues.contains(&ReferenceIssue::CompetingIntent));
                        }
                        let u = e.turn(&mut s, follow);
                        assert!(
                            u.chosen.is_none()
                                && u.issues.contains(&ReferenceIssue::CompetingActors)
                        );
                        assert_eq!(format!("{:?}", s.facts), before);
                        assert_eq!((u.revision_after, u.context_after), (1, 3));
                    }
                }
            }
        }
    }
}
#[test]
fn sr_la01() {
    sr_link("thanks")
}
#[test]
fn sr_la02() {
    sr_link("greet")
}

fn sr_pending(kind: Clarification, setup: &[&str], word: &str, act: &str) {
    for e in sr_engines(&format!("{word} social {act} -")) {
        for prefix in ["", "AI ", "เอไอ "] {
            let mut s = Session::default();
            for raw in setup {
                e.turn(&mut s, raw);
            }
            assert_eq!(s.pending().map(|p| &p.kind), Some(&kind), "{setup:?}");
            let before = format!("{:?}", s.facts);
            let t = e.turn(&mut s, &format!("{prefix}{word}"));
            assert!(
                t.candidates
                    .iter()
                    .any(|c| c.reference == Reference::DirectSpeech && c.frame == Frame::Contact)
            );
            assert_eq!(
                t.candidates
                    .iter()
                    .any(|c| c.reference == Reference::Answer),
                prefix.is_empty(),
                "{word} {:?}",
                t.candidates
            );
            assert_eq!(
                t.status,
                Status::Ambiguous,
                "{prefix}{word} {:?}",
                t.candidates
            );
            assert!(
                t.chosen.is_none()
                    && t.topic_after.is_none()
                    && t.pending.is_none()
                    && t.plan == Plan::Clarify
            );
            assert_eq!(before, format!("{:?}", s.facts));
            if !prefix.is_empty() {
                assert!(t.issues.contains(&ReferenceIssue::CompetingIntent));
            }
        }
    }
}
#[test]
fn sr_la04() {
    for word in ["ไม่ใช่", "ยกเลิก"] {
        sr_pending(Clarification::PreferenceItem, &["ผมชอบ"], word, "greet");
    }
}
#[test]
fn sr_la05() {
    sr_pending(Clarification::Name, &["ผมชื่อผา"], "ใช่", "greet")
}
#[test]
fn sr_la06() {
    sr_pending(Clarification::Object, &["ผมฟัง"], "เพลง", "thanks")
}
#[test]
fn sr_destination() {
    sr_pending(Clarification::Destination, &["ผมไป"], "โรงเรียน", "greet")
}
#[test]
fn sr_item() {
    for w in ["ชา", "แมว", "วิ่ง"] {
        sr_pending(Clarification::PreferenceItem, &["ผมชอบ"], w, "thanks")
    }
}
#[test]
fn sr_act() {
    sr_pending(
        Clarification::PreferenceAct,
        &["ผมชอบชานะคะ"],
        "ใช่",
        "thanks",
    )
}
#[test]
fn sr_experiencer() {
    sr_pending(Clarification::Experiencer, &["เหนื่อยมาก"], "มาลี", "greet")
}
#[test]
fn sr_person() {
    sr_pending(
        Clarification::Person,
        &["เพื่อนผมชื่อ«กานต์»", "สวัสดี", "ชื่ออะไร", "เขาชอบชา"],
        "กานต์",
        "thanks",
    )
}
#[test]
fn sr_target() {
    sr_pending(
        Clarification::CountTarget,
        &["แก้เป็นสามตัว"],
        "แมวของผม",
        "greet",
    )
}
#[test]
fn sr_disputed() {
    sr_pending(
        Clarification::DisputedCount,
        &["ผมมีแมวสองตัว", "ผมไม่มีแมวสองตัว"],
        "สามตัว",
        "thanks",
    )
}

#[test]
fn sr_lifecycle() {
    for (setup, word, act) in [("ผมชื่อผา", "ใช่", "greet"), ("ผมฟัง", "เพลง", "thanks")]
    {
        for e in sr_engines(&format!("{word} social {act} -")) {
            for mode in [
                "absent", "expired", "reset", "revision", "foreign", "output", "raw", "turn",
                "offer",
            ] {
                let mut s = Session::default();
                if mode == "absent" {
                } else if mode == "output" {
                    assert!(e.turn_with_output(&mut s, setup, |_| Err(())).is_err());
                } else {
                    e.turn(&mut s, setup);
                    assert!(s.pending().unwrap().live(&s));
                    match mode {
                        "expired" => {
                            e.turn(&mut s, "สวัสดี");
                        }
                        "reset" => s.reset(),
                        "revision" => s.revision += 1,
                        "foreign" => s.identity = Arc::new(()),
                        "raw" => s.discourse.pending.as_mut().unwrap().raw.clear(),
                        "turn" => s.discourse.turn += 1,
                        "offer" if word == "ใช่" => s.discourse.published_name = None,
                        "offer" => continue,
                        _ => unreachable!(),
                    }
                }
                assert!(!s.pending().is_some_and(|p| p.live(&s)));
                let t = e.turn(&mut s, &format!("AI {word}"));
                assert!(t.clarification_sources.answer_evidence.is_empty(), "{mode}");
                assert_eq!(
                    t.chosen.as_ref().map(|c| c.act),
                    Some(if act == "greet" {
                        Act::Greet
                    } else {
                        Act::Thank
                    })
                );
                assert_eq!(t.revision_before, t.revision_after);
            }
        }
    }
}

#[test]
fn sr_invalid_and_bare() {
    for e in sr_engines("ชา social thanks -\nสามเล่ม social greet -") {
        for (setup, raw) in [
            (&["ผมฟัง"][..], "AI ชา"),
            (&["ผมมีแมวสองตัว", "ผมไม่มีแมวสองตัว"][..], "AI สามเล่ม"),
        ] {
            let mut s = Session::default();
            for x in setup {
                e.turn(&mut s, x);
            }
            assert!(s.pending().unwrap().live(&s));
            let t = e.turn(&mut s, raw);
            assert!(
                t.clarification_sources.answer_evidence.is_empty()
                    && t.chosen.as_ref().is_some_and(Candidate::addressed_contact)
            );
            assert_eq!(t.revision_before, t.revision_after);
        }
        for (setup, raw) in [("ผมฟัง", "เพลง"), ("ผมชื่อผา", "ใช่")]
        {
            let mut s = Session::default();
            e.turn(&mut s, setup);
            let t = e.turn(&mut s, raw);
            assert_eq!(t.chosen.unwrap().reference, Reference::Answer);
            assert_eq!(t.revision_after, 1);
        }
    }
}

#[test]
fn sr_unresolved() {
    for e in sr_engines("กานต์ social greet -") {
        for prefix in ["", "AI "] {
            let mut s = Session::default();
            for raw in ["เพื่อนผมชื่อ«กานต์»", "พี่ผมชื่อ«กานต์»", "เหนื่อยมาก"]
            {
                e.turn(&mut s, raw);
            }
            assert_eq!(s.pending().unwrap().kind, Clarification::Experiencer);
            let t = e.turn(&mut s, &format!("{prefix}กานต์"));
            assert!(t.chosen.is_none() && t.status == Status::Ambiguous);
            if !prefix.is_empty() {
                assert!(
                    t.clarification_sources
                        .answer_evidence
                        .iter()
                        .any(
                            |r| matches!(r.reading, grounding::AnswerReading::Unresolved)
                                && r.trace.objects()
                        )
                );
                assert!(t.identity_readings.is_empty() && t.referent_intents.is_empty());
                assert!(!t.rules.contains(&"context.same_name"));
                assert_eq!(t.clarification_cause(), ClarificationCause::Undetermined);
            }
        }
    }
}

#[test]
fn sr_mixed_source() {
    for e in sr_engines("โอเค social greet -") {
        let mut s = Session::default();
        for raw in ["เพื่อนผมชื่อ«AI โอเค»", "พี่ผมชื่อ«AI โอเค»", "เหนื่อยมาก"]
        {
            e.turn(&mut s, raw);
        }
        let t = e.turn(&mut s, "AI โอเค");
        assert!(
            t.rules.contains(&"contact.competing_intent") && t.rules.contains(&"context.same_name"),
            "{:?}",
            t.rules
        );
        assert_eq!(t.clarification_cause(), ClarificationCause::Mixed);
        assert!(t.chosen.is_none() && t.response.contains("ตีความได้หลายแบบ"));
    }
}

#[test]
fn sr_la03() {
    for (raw, act, partial) in [
        ("ผมเหนื่อย", "thanks", true),
        ("ผมมีแมวสองตัว", "greet", true),
        ("ชื่ออะไร", "thanks", false),
    ] {
        for e in sr_engines(&format!("{raw} social {act} -")) {
            for prefix in ["", "AI "] {
                let mut s = Session::default();
                e.turn(&mut s, "เพื่อนผมชื่อ«กานต์»");
                let t = e.turn(&mut s, &format!("{prefix}{raw}"));
                assert_eq!(t.status, Status::Ambiguous);
                assert!(t.chosen.is_none() && t.topic_after.is_none() && t.revision_after == 1);
                if partial && !prefix.is_empty() {
                    assert_eq!(t.partials.len(), 1)
                } else {
                    assert_eq!(t.candidates.len(), 2)
                }
            }
        }
    }
}

#[test]
fn sr_output_failure() {
    for e in sr_engines("ว่าไง social greet -\nใช่ social thanks -") {
        for raw in ["AI ว่าไง", "AI ใช่"] {
            for follow in ["เขาชื่ออะไร", "เขาชอบชา"] {
                let mut s = Session::default();
                e.turn(&mut s, "เพื่อนผมชื่อ«กานต์»");
                if raw == "AI ใช่" {
                    e.turn(&mut s, "ผมชื่อผา");
                    assert!(s.pending().is_some());
                }
                let facts = format!("{:?}", s.facts);
                let people = s.people.clone();
                assert!(e.turn_with_output(&mut s, raw, |_| Err(())).is_err());
                assert!(
                    s.discourse.topic.is_none()
                        && s.discourse.focus.is_none()
                        && s.pending().is_none()
                        && s.discourse.published_name.is_none()
                        && s.discourse.proof.is_none()
                );
                let t = e.turn(&mut s, follow);
                assert!(t.chosen.is_none());
                assert_eq!(s.people, people);
                assert_eq!(format!("{:?}", s.facts), facts);
            }
        }
    }
}

// วัดจากงานจริงของแต่ละทาง ตรวจเพดานพอดีและลดทีละตัวบน snapshot เดิม
#[test]
fn sr_work() {
    for (prefix, word, act) in [
        ("", "ว่าไง", "greet"),
        ("", "ว่ายังไง", "thanks"),
        ("", "โอเค", "greet"),
        ("", "ดีครับ", "thanks"),
        ("ผมชอบ", "ยกเลิก", "greet"),
        ("ผมชอบ", "ไม่ใช่", "thanks"),
        ("ผมฟัง", "เพลง", "thanks"),
        ("ผมไป", "บ้าน", "greet"),
        ("ผมชื่อผา", "ใช่", "greet"),
        ("ผมชอบชานะคะ", "ใช่", "greet"),
        ("ผมชอบ", "ชา", "thanks"),
        ("เหนื่อยมาก", "มาลี", "greet"),
        ("แก้เป็นสามตัว", "แมวของมาลี", "thanks"),
        ("ผมมีแมวสองตัว|ผมไม่มีแมวสองตัว", "สามตัว", "greet"),
        ("เพื่อนผมชื่อ«กานต์»|ชื่ออะไร|เขาชอบชา", "กานต์", "thanks"),
    ] {
        for e in sr_engines(&format!("{} social {act} -", word.trim_end_matches("ครับ"))) {
            let mut s = Session::default();
            for raw in prefix.split('|').filter(|x| !x.is_empty()) {
                e.turn(&mut s, raw);
            }
            let raw = format!("AI {word}");
            let t = e.analyze(&s, &raw);
            assert_eq!(t.status, Status::Ambiguous, "{raw} {prefix}");
            assert!(t.work.grouping > 0 && t.work.expansion >= 2);
            if !prefix.is_empty() {
                assert!(t.memory_steps > 0)
            }
            println!(
                "{prefix}|{raw}|{}|{}|{}|{}|{:?}|{}",
                e.sc1_scope,
                t.steps,
                t.scan_steps,
                t.evidence.len(),
                t.work,
                t.memory_steps
            );
            let mut exact = e
                .with_budget(t.steps)
                .with_lexical_limits(t.scan_steps, t.evidence.len());
            exact.memory_budget = t.memory_steps;
            exact.limits = t.work;
            assert_eq!(exact.analyze(&s, &raw).status, t.status);
            for k in 0..7 {
                let mut low = exact.clone();
                let budget = match k {
                    0 => &mut low.budget,
                    1 => &mut low.scan_budget,
                    2 => &mut low.edge_budget,
                    3 => &mut low.limits.partial,
                    4 => &mut low.limits.expansion,
                    5 => &mut low.limits.grouping,
                    _ => &mut low.memory_budget,
                };
                if *budget == 0 {
                    continue;
                }
                *budget -= 1;
                let cut = low.analyze(&s, &raw);
                let (plan, delta) = prepare(&cut, &s);
                assert_eq!(
                    (cut.status, plan),
                    (Status::Incomplete, Plan::Retry),
                    "{raw} {k}"
                );
                assert!(cut.chosen.is_none() && matches!(delta.change, Change::Clear));
            }
        }
    }
}

// หนึ่ง RAW มีคำเรียกได้คนละความยาวในแต่ละทาง ตรวจขอบจากทางจริงทั้งคู่
fn sr_cross_check(e: &Engine, setup: &str, raw: &str, contact: &str, answer: &str) {
    let mut s = Session::default();
    for x in setup.split('|') {
        e.turn(&mut s, x);
    }
    assert!(s.pending().unwrap().live(&s));
    let before = format!("{:?}", s.facts);
    let t = e.turn(&mut s, raw);
    assert_eq!(
        (&t.status, &t.plan),
        (&Status::Ambiguous, &Plan::Clarify),
        "{raw}"
    );
    assert!(t.chosen.is_none() && t.issues.contains(&ReferenceIssue::CompetingIntent));
    assert!(t.candidates.iter().all(Candidate::addressed_contact));
    assert!(
        t.candidates
            .iter()
            .any(|c| t.evidence[c.edges[0]].surface == contact)
    );
    let r = t
        .clarification_sources
        .answer_evidence
        .iter()
        .find(|r| t.evidence[r.anchors[0].edge].surface == answer)
        .unwrap();
    assert!(matches!(r.reading, grounding::AnswerReading::Resolved(_)));
    let path: Vec<_> = r.anchors.iter().map(|a| a.edge).collect();
    assert!(t.continuous_path(&path));
    for i in path {
        let w = &t.evidence[i];
        assert_eq!(&raw[w.span.clone()], w.surface);
    }
    assert_eq!(
        t.evidence[r.anchors.last().unwrap().edge].span.end,
        raw.len()
    );
    assert_eq!(format!("{:?}", s.facts), before);
    assert!(s.pending().is_none() && t.topic_after.is_none() && t.focus_after.is_none());
}

#[test]
fn sr_cross_producers() {
    for (setup, body) in [
        ("ผมฟัง", "เพลง"),
        ("ผมชื่อผา", "ใช่"),
        ("ผมไป", "โรงเรียน"),
        ("ผมชอบ", "ชา"),
        ("ผมชอบชานะคะ", "ใช่"),
        ("แก้เป็นสามตัว", "แมวของผม"),
        ("ผมมีแมวสองตัว|ผมไม่มีแมวสองตัว", "สามตัว"),
        ("ผมชอบ", "ไม่ใช่"),
        ("ผมชอบ", "ยกเลิก"),
    ] {
        for e in sr_engines(&format!("เอ address assistant -\nไอ{body} social thanks -")) {
            sr_cross_check(&e, setup, &format!("เอไอ{body}"), "เอ", "เอไอ");
        }
    }
}

#[test]
fn sr_cross_names() {
    for setup in ["เพื่อนผมชื่อ«กานต์»|ชื่ออะไร|เขาชอบชา", "เพื่อนผมชื่อ«กานต์»|เศร้ามาก"]
    {
        for body in ["กานต์", "หมายถึงกานต์"] {
            for e in sr_engines(&format!("ไอ{body} social greet -\nเอ address assistant -"))
            {
                sr_cross_check(&e, setup, &format!("เอไอ{body}"), "เอ", "เอไอ");
            }
        }
    }
}

#[test]
fn sr_cross_reverse() {
    for rows in [
        "เอ address assistant -\nไอทิวา object dawn audio\nทิวา social greet -",
        "ทิวา social greet -\nไอทิวา object dawn audio\nเอ address assistant -",
    ] {
        for e in sr_engines(rows) {
            sr_cross_check(&e, "ผมฟัง", "เอไอทิวา", "เอไอ", "เอ");
        }
    }
    for e in sr_engines("เอ address assistant -\nทิวา social thanks -") {
        sr_cross_check(&e, "เพื่อนผมชื่อ«ไอทิวา»|เศร้ามาก", "เอไอทิวา", "เอไอ", "เอ");
    }
    for e in sr_engines("เอ address assistant -\nไอ refer identify -\nทิวา social thanks -")
    {
        sr_cross_check(&e, "เพื่อนผมชื่อ«ทิวา»|เศร้ามาก", "เอไอ ทิวา", "เอไอ", "เอ");
    }
}

#[test]
fn sr_whole_referent() {
    for e in engines() {
        for name in ["AI สวัสดี", "เอไอ ขอบคุณ"] {
            for count in 0..=2 {
                for quoted in [false, true] {
                    if count == 0 && quoted {
                        continue;
                    }
                    let mut s = Session::default();
                    for who in ["เพื่อน", "พี่"].iter().take(count) {
                        e.turn(&mut s, &format!("{who}ฉันชื่อ«{name}»"));
                    }
                    e.turn(&mut s, "เศร้ามาก");
                    assert_eq!(s.pending().unwrap().kind, Clarification::Experiencer);
                    let raw = if quoted {
                        format!("«{name}»")
                    } else {
                        name.to_string()
                    };
                    let t = e.turn(&mut s, &raw);
                    assert!(t.clarification_sources.blocked_social.is_empty());
                    if count == 0 {
                        assert!(t.chosen.as_ref().is_some_and(Candidate::addressed_contact));
                        continue;
                    }
                    if quoted && count == 1 {
                        assert_eq!(t.chosen.unwrap().reference, Reference::Answer);
                        continue;
                    }
                    assert!(
                        t.status == Status::Ambiguous
                            && t.plan == Plan::Clarify
                            && t.chosen.is_none()
                    );
                    assert_eq!(t.revision_after, t.revision_before);
                    assert!(!t.issues.contains(&ReferenceIssue::CompetingIntent));
                    if quoted {
                        assert_eq!(t.clarification_cause(), ClarificationCause::Referent);
                        assert!(t.response.contains("หลายคน") && t.candidates.is_empty());
                    } else {
                        assert!(t.candidates.iter().any(Candidate::addressed_contact));
                        assert_eq!(
                            t.clarification_cause(),
                            ClarificationCause::Mixed,
                            "{name} {count}"
                        );
                        assert!(t.response.contains("ตีความได้หลายแบบ"));
                    }
                }
            }
        }
    }
}

// ขอบของช่องชื่อจาก open_slots มีสิทธิ์เดิมแม้ช่วงตรงกับชื่อที่ต้องตรวจฝั่งคำตอบ
#[test]
fn sr_cross_existing_label() {
    for e in sr_engines("ผม address assistant -\nผมชื่อ address assistant -\nชื่อกานต์ social thanks -")
    {
        let mut s = Session::default();
        e.turn(&mut s, "เพื่อนผมชื่อ«กานต์»");
        e.turn(&mut s, "เศร้ามาก");
        let t = e.turn(&mut s, "ผมชื่อกานต์");
        let labels: Vec<_> = t
            .evidence
            .iter()
            .enumerate()
            .filter(|(_, w)| w.class == Class::Label && w.surface == "กานต์")
            .collect();
        assert_eq!(labels.len(), 1);
        let (idx, label) = labels[0];
        assert!(
            !t.clarification_sources
                .answer_labels
                .contains(&(label.span.start, label.span.end))
        );
        assert!(
            t.candidates
                .iter()
                .any(|c| matches!(c.frame, Frame::Identity { .. }) && c.edges.contains(&idx))
        );
        assert!(
            t.clarification_sources
                .answer_evidence
                .iter()
                .any(|r| r.anchors.iter().any(|a| a.edge == idx))
        );
        assert!(t.chosen.is_none() && t.revision_before == t.revision_after);
    }
}

#[test]
fn sr_cross_controls() {
    for e in sr_engines(
        "เอ address assistant -\nไอเพลง social thanks -\nไอชา social greet -\nไอเพ social greet -",
    ) {
        for mode in [
            "absent",
            "expired",
            "reset",
            "invalid",
            "output",
            "incompatible",
        ] {
            let mut s = Session::default();
            if mode == "output" {
                assert!(e.turn_with_output(&mut s, "ผมฟัง", |_| Err(())).is_err());
            } else if mode != "absent" {
                e.turn(&mut s, "ผมฟัง");
                match mode {
                    "expired" => {
                        e.turn(&mut s, "สวัสดี");
                    }
                    "invalid" => s.discourse.pending.as_mut().unwrap().revision += 1,
                    "reset" => s.reset(),
                    _ => {}
                }
            }
            let raw = if mode == "incompatible" {
                "เอไอชา"
            } else {
                "เอไอเพลง"
            };
            let t = e.turn(&mut s, raw);
            assert!(
                t.chosen.as_ref().is_some_and(Candidate::addressed_contact),
                "{mode}"
            );
            assert!(t.clarification_sources.answer_evidence.is_empty() && t.issues.is_empty());
        }
        let mut s = Session::default();
        e.turn(&mut s, "ผมฟัง");
        let t = e.turn(&mut s, "เอไอเพลง?");
        assert!(
            !t.candidates.iter().any(Candidate::addressed_contact)
                && !t.clarification_sources.social_conflict
        );
    }
    for e in sr_engines("เอ address assistant -\nไอเพ social greet -") {
        let mut s = Session::default();
        e.turn(&mut s, "ผมฟัง");
        let t = e.turn(&mut s, "เอไอเพลง");
        assert!(t.evidence.iter().any(|w| w.class == Class::Social));
        assert!(
            t.candidates.is_empty()
                && !t.clarification_sources.social_conflict
                && !t.issues.contains(&ReferenceIssue::CompetingIntent)
        );
    }
}

#[test]
fn sr_cross_equivalence() {
    for (act, expected) in [("thanks", 1), ("greet", 2)] {
        for e in sr_engines(&format!(
            "เอ address assistant -\nไอเพลง social thanks -\nเพลง social {act} -"
        )) {
            let mut s = Session::default();
            let t = e.turn(&mut s, "เอไอเพลง");
            assert_eq!(t.candidates.len(), expected);
            if expected == 1 {
                assert_eq!(t.chosen.unwrap().alternatives.len(), 1)
            } else {
                assert!(t.chosen.is_none());
            }
            e.turn(&mut s, "ผมฟัง");
            let t = e.turn(&mut s, "เอไอเพลง");
            assert!(t.chosen.is_none() && t.issues.contains(&ReferenceIssue::CompetingIntent));
            assert_eq!(t.candidates.len(), expected);
            assert!(t.candidates.iter().all(Candidate::addressed_contact));
        }
    }
}

#[test]
fn sr_cross_authority() {
    for e in sr_engines("เอ address assistant -\nไอเพลง social thanks -") {
        for failed in [false, true] {
            for follow in ["เขาชื่ออะไร", "เขาชอบชา"] {
                let mut s = Session::default();
                e.turn(&mut s, "เพื่อนผมชื่อ«กานต์»");
                e.turn(&mut s, "ผมฟัง");
                let facts = format!("{:?}", s.facts);
                let people = s.people.clone();
                let rev = s.revision;
                let (mut proposal, labels) = e.analyze_for_output(&s, "เอไอเพลง");
                let (plan, delta) = prepare(&proposal, &s);
                assert!(matches!(delta.change, Change::Clear));
                proposal.plan = plan;
                let r = e.turn_with_output(&mut s, "เอไอเพลง", |_| {
                    if failed { Err(()) } else { Ok(()) }
                });
                assert_eq!(r.is_err(), failed);
                assert_eq!((s.revision, s.discourse.turn), (rev, 3));
                assert!(
                    s.discourse.topic.is_none()
                        && s.discourse.focus.is_none()
                        && s.discourse.published_name.is_none()
                        && s.discourse.proof.is_none()
                        && s.pending().is_none()
                );
                assert_eq!(s.people, people);
                let stale = e.finish_with_labels(&mut s, proposal, delta, labels);
                assert_eq!(stale.plan, Plan::Retry);
                assert_eq!(s.discourse.turn, 3);
                let t = e.turn(&mut s, follow);
                assert!(t.chosen.is_none());
                assert_eq!(format!("{:?}", s.facts), facts);
                assert_eq!(
                    e.turn(&mut Session::default(), "เอไอเพลง").plan,
                    Plan::Welcome
                );
            }
        }
    }
}

// ตรวจแยกต้นทุนที่เกิดจากการแบ่งคำเรียก ตำแหน่ง Refer ขอบชื่อ และการเทียบสาเหตุ
#[test]
fn sr_cross_work() {
    for (extra, setup, raw) in [
        (
            "แมวของ address assistant -\nมาลี social greet -",
            "เพื่อนผมชื่อ«มาลี»|แก้เป็นสามตัว",
            "แมวของมาลี",
        ),
        (
            "",
            "เพื่อนฉันชื่อ«AI สวัสดี»|พี่ฉันชื่อ«AI สวัสดี»|เศร้ามาก",
            "AI สวัสดีนะคะ",
        ),
        (
            "เอ address assistant -\nไอเพลง social thanks -",
            "ผมฟัง",
            "เอไอเพลง",
        ),
        (
            "เอ address assistant -\nไอ refer identify -\nทิวา social thanks -",
            "เพื่อนผมชื่อ«ทิวา»|เศร้ามาก",
            "เอไอ ทิวา",
        ),
        (
            "เอ address assistant -\nไอกานต์ social greet -",
            "เพื่อนผมชื่อ«กานต์»|ชื่ออะไร|เขาชอบชา",
            "เอไอกานต์",
        ),
        ("", "เพื่อนฉันชื่อ«AI สวัสดี»|พี่ฉันชื่อ«AI สวัสดี»|เศร้ามาก", "AI สวัสดี"),
    ]
    .into_iter()
    .chain(SR_EXPLICIT)
    .chain(SR_REJECTED)
    .chain([
        (
            "มาลี address assistant -\nเลี้ยงแมวสองตัว social greet -",
            "เพื่อนผมชื่อ«มาลี»",
            "มาลีเลี้ยงแมวสองตัว",
        ),
        (
            "มาลี address assistant -\nมีสัตว์รวมกี่ตัว social thanks -",
            "เพื่อนผมชื่อ«มาลี»",
            "มาลีมีสัตว์รวมกี่ตัว",
        ),
        (
            "กานต์มี address assistant -\nสัตว์รวมกี่ตัว social thanks -",
            "เพื่อนผมชื่อ«กานต์»|พี่ผมชื่อ«กานต์»",
            "กานต์มีสัตว์รวมกี่ตัว",
        ),
    ]) {
        for e in sr_engines(extra) {
            let mut s = Session::default();
            for x in setup.split('|') {
                e.turn(&mut s, x);
            }
            let t = e.analyze(&s, raw);
            assert!(t.status == Status::Ambiguous && t.chosen.is_none());
            assert!(t.work.grouping > 0 && t.memory_steps > 0);
            println!(
                "{raw}|{}|{}|{}|{}|{:?}|{}",
                e.sc1_scope,
                t.steps,
                t.scan_steps,
                t.evidence.len(),
                t.work,
                t.memory_steps
            );
            let mut exact = e
                .with_budget(t.steps)
                .with_lexical_limits(t.scan_steps, t.evidence.len());
            exact.memory_budget = t.memory_steps;
            exact.limits = t.work;
            let ok = exact.analyze(&s, raw);
            assert_eq!(ok.status, t.status);
            assert_eq!(ok.clarification_cause(), t.clarification_cause());
            for k in 0..7 {
                let mut low = exact.clone();
                let limit = match k {
                    0 => &mut low.budget,
                    1 => &mut low.scan_budget,
                    2 => &mut low.edge_budget,
                    3 => &mut low.limits.partial,
                    4 => &mut low.limits.expansion,
                    5 => &mut low.limits.grouping,
                    _ => &mut low.memory_budget,
                };
                if *limit == 0 {
                    continue;
                }
                *limit -= 1;
                let cut = low.analyze(&s, raw);
                let (plan, delta) = prepare(&cut, &s);
                assert_eq!(
                    (cut.status, plan),
                    (Status::Incomplete, Plan::Retry),
                    "{raw} {k}"
                );
                assert!(cut.chosen.is_none() && matches!(delta.change, Change::Clear));
            }
        }
    }
}

#[test]
fn sr_cross_ineligible() {
    for e in sr_engines("เอ address assistant -\nไอมาลี social greet -") {
        let mut s = Session::default();
        for word in ["เพื่อนผมชื่อ«กานต์»", "ชื่ออะไร", "เขาชอบชา"]
        {
            e.turn(&mut s, word);
        }
        assert_eq!(s.pending().unwrap().kind, Clarification::Person);
        let t = e.turn(&mut s, "เอไอมาลี");
        assert!(t.chosen.as_ref().is_some_and(Candidate::addressed_contact));
        assert!(t.issues.is_empty() && t.identity_readings.is_empty());
        assert!(
            t.clarification_sources
                .answer_evidence
                .iter()
                .any(
                    |r| matches!(r.reading, grounding::AnswerReading::Unresolved)
                        && !r.trace.objects()
                )
        );
    }
}

fn sr_check_cause(t: &Turn) {
    assert!(t.candidates.iter().any(Candidate::addressed_contact));
    assert!(t.chosen.is_none() && t.status == Status::Ambiguous && t.plan == Plan::Clarify);
    assert_eq!(t.revision_before, t.revision_after);
    assert_eq!(t.clarification_cause(), ClarificationCause::Mixed);
    assert!(t.response.contains("ตีความได้หลายแบบ"));
}

#[test]
fn sr_provenance_owner() {
    for e in sr_engines("แมวของ address assistant -\nมาลี social greet -") {
        let mut s = Session::default();
        e.turn(&mut s, "เพื่อนผมชื่อ«มาลี»");
        e.turn(&mut s, "แก้เป็นสามตัว");
        assert_eq!(s.pending().unwrap().kind, Clarification::CountTarget);
        let t = e.turn(&mut s, "แมวของมาลี");
        assert_eq!(t.issues, [ReferenceIssue::CompetingActors]);
        assert!(
            t.identity_readings
                .iter()
                .all(|r| t.evidence[r.edge].surface == "มาลี")
        );
        assert!(t.candidates.iter().all(Candidate::addressed_contact));
        sr_check_cause(&t);
    }
}

#[test]
fn sr_provenance_ending() {
    for e in engines() {
        let mut s = Session::default();
        for raw in ["เพื่อนฉันชื่อ«AI สวัสดี»", "พี่ฉันชื่อ«AI สวัสดี»", "เศร้ามาก"]
        {
            e.turn(&mut s, raw);
        }
        assert_eq!(s.pending().unwrap().kind, Clarification::Experiencer);
        let t = e.turn(&mut s, "AI สวัสดีนะคะ");
        assert_eq!(
            t.issues,
            [
                ReferenceIssue::CompetingIntent,
                ReferenceIssue::CompetingIntent
            ]
        );
        assert_eq!(t.referent_intents.len(), 2);
        assert_ne!(
            t.referent_intents[0].ending_edges,
            t.referent_intents[1].ending_edges
        );
        assert!(
            t.referent_intents
                .iter()
                .all(|r| t.continuous_path(&r.edges))
        );
        sr_check_cause(&t);
    }
}

#[test]
fn sr_provenance_conflict() {
    for rows in [
        "แมวของ address assistant -\nมาลี social thanks -",
        "มาลี social thanks -\nแมวของ address assistant -",
    ] {
        for e in sr_engines(rows) {
            let mut s = Session::default();
            for raw in [
                "มาลีชื่อ«มาลี»",
                "มาลีเปลี่ยนชื่อเป็น«ฟ้า»",
                "เพื่อนผมชื่อ«มาลี»",
                "แก้เป็นสามตัว",
            ] {
                e.turn(&mut s, raw);
            }
            assert_eq!(s.pending().unwrap().kind, Clarification::CountTarget);
            let t = e.turn(&mut s, "แมวของมาลี");
            assert_eq!(
                t.clarification_sources.producers,
                [ClarificationSource::OwnerConflict]
            );
            sr_check_cause(&t);
        }
    }
}

#[test]
fn sr_provenance_controls() {
    for e in engines() {
        for name in ["AI สวัสดี", "เอไอ ขอบคุณ"] {
            for count in 0..=2 {
                let setup = || {
                    let mut s = Session::default();
                    for who in ["เพื่อน", "พี่"].iter().take(count) {
                        e.turn(&mut s, &format!("{who}ฉันชื่อ«{name}»"));
                    }
                    s
                };
                let raw = format!("{name}นะคะ");
                for stage in 0..3 {
                    let mut s = setup();
                    if stage >= 1 {
                        e.turn(&mut s, "เศร้ามาก");
                    }
                    if stage == 2 {
                        e.turn(&mut s, "สวัสดี");
                    }
                    let t = e.turn(&mut s, &raw);
                    if stage == 1 && count > 0 {
                        sr_check_cause(&t);
                        for q in [format!("«{name}»นะคะ"), format!("{name}?")] {
                            let mut other = setup();
                            e.turn(&mut other, "เศร้ามาก");
                            let t = e.turn(&mut other, &q);
                            assert!(!t.candidates.iter().any(Candidate::addressed_contact));
                            assert!(!t.issues.is_empty());
                            assert_eq!(t.clarification_cause(), ClarificationCause::Referent);
                        }
                    } else {
                        assert!(t.chosen.as_ref().is_some_and(Candidate::addressed_contact));
                        assert!(!t.clarification_sources.social_conflict);
                    }
                }
            }
        }
    }
}

#[test]
fn sr_provenance_authority() {
    for (extra, setup, raw) in [
        (
            "แมวของ address assistant -\nมาลี social greet -",
            "เพื่อนผมชื่อ«มาลี»|แก้เป็นสามตัว",
            "แมวของมาลี",
        ),
        (
            "",
            "เพื่อนฉันชื่อ«AI สวัสดี»|พี่ฉันชื่อ«AI สวัสดี»|เศร้ามาก",
            "AI สวัสดีนะคะ",
        ),
    ]
    .into_iter()
    .chain(SR_EXPLICIT)
    .chain(SR_REJECTED)
    .chain([
        (
            "มาลี address assistant -\nเลี้ยงแมวสองตัว social greet -",
            "เพื่อนผมชื่อ«มาลี»",
            "มาลีเลี้ยงแมวสองตัว",
        ),
        (
            "มาลี address assistant -\nมีสัตว์รวมกี่ตัว social thanks -",
            "เพื่อนผมชื่อ«มาลี»",
            "มาลีมีสัตว์รวมกี่ตัว",
        ),
        (
            "กานต์มี address assistant -\nสัตว์รวมกี่ตัว social thanks -",
            "เพื่อนผมชื่อ«กานต์»|พี่ผมชื่อ«กานต์»",
            "กานต์มีสัตว์รวมกี่ตัว",
        ),
    ]) {
        for e in sr_engines(extra) {
            for fail in [false, true] {
                for follow in ["เขาชื่ออะไร", "เขาชอบชา"] {
                    let mut s = Session::default();
                    for x in setup.split('|') {
                        e.turn(&mut s, x);
                    }
                    let facts = format!("{:?}", s.facts);
                    let people = s.people.clone();
                    if fail {
                        assert!(e.turn_with_output(&mut s, raw, |_| Err(())).is_err());
                    } else {
                        sr_check_cause(&e.turn(&mut s, raw));
                    }
                    assert!(
                        s.pending().is_none()
                            && s.discourse.focus.is_none()
                            && s.discourse.proof.is_none()
                    );
                    assert!(e.turn(&mut s, follow).chosen.is_none());
                    assert_eq!(facts, format!("{:?}", s.facts));
                    assert_eq!(people, s.people);
                }
            }
        }
    }
}

const SR_EXPLICIT: [(&str, &str, &str); 2] = [
    (
        "มาลี address assistant -\nชอบชา social greet -",
        "เพื่อนผมชื่อ«มาลี»",
        "มาลีชอบชา",
    ),
    (
        "มาลี address assistant -\nมีแมวสองตัว social greet -",
        "มาลีชื่อ«มาลี»|มาลีเปลี่ยนชื่อเป็น«ฟ้า»|เพื่อนผมชื่อ«มาลี»",
        "มาลีมีแมวสองตัว",
    ),
];

fn sr_binding_case(index: usize, source: ClarificationSource) {
    let (rows, setup, raw) = SR_EXPLICIT[index];
    for extra in [
        rows.to_owned(),
        rows.lines()
            .rev()
            .collect::<Vec<_>>()
            .join("\n")
            .replace("greet", "thanks"),
    ] {
        for e in sr_engines(&extra) {
            let mut s = Session::default();
            for x in setup.split('|') {
                e.turn(&mut s, x);
            }
            assert!(s.pending().is_none());
            let t = e.turn(&mut s, raw);
            assert_eq!(
                t.issues,
                if source == ClarificationSource::SameName {
                    vec![
                        ReferenceIssue::CompetingActors,
                        ReferenceIssue::CompetingIntent,
                    ]
                } else {
                    vec![ReferenceIssue::CompetingActors]
                }
            );
            assert!(t.clarification_sources.producers.contains(&source));
            assert!(t.candidates.iter().all(Candidate::addressed_contact));
            assert!(
                t.rules.contains(&"context.blocked_report")
                    || source == ClarificationSource::OwnerConflict
            );
            sr_check_cause(&t);
            let edge = t.clarification_sources.full_referent.unwrap();
            assert_eq!(t.evidence[edge].class, Class::Owner);
            assert!(t.identity_readings.iter().any(|r| r.edge == edge));
        }
    }
}

#[test]
fn sr_binding_same_name() {
    sr_binding_case(0, ClarificationSource::SameName);
}

#[test]
fn sr_binding_owner_conflict() {
    sr_binding_case(1, ClarificationSource::OwnerConflict);
}

#[test]
fn sr_binding_controls() {
    for (rows, setup, raw) in SR_EXPLICIT {
        for e in engines() {
            let mut s = Session::default();
            for x in setup.split('|') {
                e.turn(&mut s, x);
            }
            let t = e.turn(&mut s, raw);
            assert_eq!(t.clarification_cause(), ClarificationCause::Referent);
            assert!(t.chosen.is_none() && !t.clarification_sources.social_conflict);
        }
        for e in sr_engines(rows) {
            let t = e.turn(&mut Session::default(), raw);
            assert!(
                t.candidates
                    .iter()
                    .any(|c| c.reference == Reference::Explicit && t.continuous_path(&c.edges))
            );
            assert!(t.candidates.iter().any(Candidate::addressed_contact));
            assert!(t.clarification_sources.full_referent.is_none());
        }
    }
    for e in sr_engines("มาลี address assistant -\nชอบ social greet -\nทิวา social thanks -")
    {
        for raw in ["มาลีชอบ", "มาลีทิวา", "«มาลี»ชอบชา"]
        {
            let mut s = Session::default();
            e.turn(&mut s, "เพื่อนผมชื่อ«มาลี»");
            let t = e.turn(&mut s, raw);
            assert!(!t.clarification_sources.social_conflict);
            assert_ne!(t.clarification_cause(), ClarificationCause::Mixed);
            if raw == "มาลีชอบ" {
                assert!(t.candidates.iter().any(Candidate::addressed_contact));
                assert!(t.issues.contains(&ReferenceIssue::CompetingActors));
                assert!(t.clarification_sources.full_referent.is_none());
            } else if raw == "มาลีทิวา" {
                assert!(t.chosen.as_ref().is_some_and(Candidate::addressed_contact));
            } else {
                assert!(!t.candidates.iter().any(Candidate::addressed_contact));
            }
        }
    }
}

const SR_REJECTED: [(&str, &str, &str); 5] = [
    (
        "มาลี address assistant -\nรู้สึกอย่างไร social greet -",
        "มาลีชื่อ«มาลี»|มาลีเปลี่ยนชื่อเป็น«ฟ้า»|เพื่อนผมชื่อ«มาลี»",
        "มาลีรู้สึกอย่างไร",
    ),
    (
        "วันนี้ address assistant -\nกานต์รู้สึกอย่างไร social greet -",
        "เพื่อนผมชื่อ«กานต์»|พี่ผมชื่อ«กานต์»",
        "วันนี้กานต์รู้สึกอย่างไร",
    ),
    (
        "วันนี้ address assistant -\nกานต์ชอบชา social greet -",
        "เพื่อนผมชื่อ«กานต์»|พี่ผมชื่อ«กานต์»",
        "วันนี้กานต์ชอบชา",
    ),
    (
        "มาลี address assistant -\nให้แมวผมห้าตัว social greet -",
        "เพื่อนผมชื่อ«มาลี»",
        "มาลีให้แมวผมห้าตัว",
    ),
    (
        "วัน address assistant -\nนี้กานต์รู้สึกอย่างไร social greet -",
        "เพื่อนผมชื่อ«กานต์»|พี่ผมชื่อ«กานต์»",
        "วันนี้กานต์รู้สึกอย่างไร",
    ),
];

fn sr_rejected_case((rows, setup, raw): (&str, &str, &str)) {
    for extra in [
        rows.to_owned(),
        rows.lines()
            .rev()
            .collect::<Vec<_>>()
            .join("\n")
            .replace("greet", "thanks"),
    ] {
        for e in sr_engines(&extra) {
            let mut s = Session::default();
            for x in setup.split('|') {
                e.turn(&mut s, x);
            }
            let t = e.turn(&mut s, raw);
            assert!(
                t.issues.contains(&ReferenceIssue::CompetingActors),
                "{raw} {:?}",
                t.issues
            );
            assert!(
                t.candidates.iter().all(Candidate::addressed_contact),
                "{raw}"
            );
            sr_check_cause(&t);
            let edge = t.clarification_sources.full_referent.unwrap();
            assert!(t.identity_readings.iter().any(|r| r.edge == edge));
        }
    }
}
#[test]
fn sr_rejected_deferred() {
    sr_rejected_case(SR_REJECTED[0]);
}
#[test]
fn sr_rejected_inquiry() {
    sr_rejected_case(SR_REJECTED[1]);
    sr_rejected_case(SR_REJECTED[4]);
}
#[test]
fn sr_rejected_interest() {
    sr_rejected_case(SR_REJECTED[2]);
}
#[test]
fn sr_rejected_transfer() {
    sr_rejected_case(SR_REJECTED[3]);
}
#[test]
fn sr_rejected_setting() {
    sr_rejected_case((
        "มาลี address assistant -\nเลี้ยงแมวสองตัว social greet -",
        "เพื่อนผมชื่อ«มาลี»",
        "มาลีเลี้ยงแมวสองตัว",
    ));
}
#[test]
fn sr_rejected_invalid() {
    for body in [
        "ให้ผมห้าตัว",
        "ให้แมวผมห้าเล่ม",
        "เลี้ยงแมวสองเล่ม",
        "มีสัตว์รวมกี่เล่ม",
        "ชอบ",
    ] {
        for e in sr_engines(&format!("มาลี address assistant -\n{body} social thanks -")) {
            let mut s = Session::default();
            e.turn(&mut s, "เพื่อนผมชื่อ«มาลี»");
            let t = e.turn(&mut s, &format!("มาลี{body}"));
            assert!(
                t.candidates.iter().any(Candidate::addressed_contact),
                "{body}"
            );
            assert_ne!(t.clarification_cause(), ClarificationCause::Mixed, "{body}");
        }
    }
}

#[test]
fn sr_eligibility_inventory() {
    for (noun, tail, eligible) in [
        ("สัตว์", "รวมกี่เล่ม", false),
        ("สัตว์", "รวมกี่ตัว", true),
        ("สัตว์", "อะไรบ้าง", true),
        ("ลูมา", "รวมกี่เล่ม", true),
    ] {
        let body = format!("{noun}{tail}");
        for (prefix, name, setup) in [
            ("มาลี", "มี", "เพื่อนผมชื่อ«มาลี»"),
            ("กานต์มี", "", "เพื่อนผมชื่อ«กานต์»|พี่ผมชื่อ«กานต์»"),
        ] {
            let raw = format!("{prefix}{name}{body}");
            for e in sr_engines(&format!(
                "ลูมา noun luma animal\n{prefix} address assistant -\n{name}{body} social thanks -"
            )) {
                let mut s = Session::default();
                for x in setup.split('|') {
                    e.turn(&mut s, x);
                }
                let t = e.turn(&mut s, &raw);
                assert!(
                    t.candidates.iter().any(Candidate::addressed_contact),
                    "{raw}"
                );
                assert!(
                    t.issues.contains(&ReferenceIssue::CompetingActors),
                    "{raw} {:?}",
                    t.issues
                );
                assert_eq!(t.status, Status::Ambiguous);
                assert!(t.chosen.is_none() && t.plan == Plan::Clarify && s.pending().is_none());
                assert_eq!(t.revision_before, t.revision_after);
                assert_eq!(
                    t.clarification_cause() == ClarificationCause::Mixed,
                    eligible,
                    "{raw}"
                );
                assert_eq!(t.clarification_sources.full_referent.is_some(), eligible);
            }
        }
    }
}

#[test]
fn sr_eligibility_limits() {
    for unit in ["ตัว", "เล่ม"] {
        let raw = format!("มาลีมีสัตว์รวมกี่{unit}");
        for e in sr_engines(&format!(
            "มาลี address assistant -\nมีสัตว์รวมกี่{unit} social greet -"
        )) {
            let mut s = Session::default();
            e.turn(&mut s, "เพื่อนผมชื่อ«มาลี»");
            let t = e.analyze(&s, &raw);
            let mut limits = e.reason_limits;
            limits.rules = t.reason_work.rules;
            limits.retrieval = t.reason_work.retrieval;
            assert!(limits.rules > 0 && limits.retrieval >= 2);
            let exact = e.clone().with_reasoning_limits(limits).analyze(&s, &raw);
            assert_eq!(exact.status, Status::Ambiguous);
            for rules in [false, true] {
                let mut low = limits;
                if rules {
                    low.rules -= 1;
                } else {
                    low.retrieval -= 1;
                }
                let cut = e.clone().with_reasoning_limits(low).analyze(&s, &raw);
                assert_eq!(cut.status, Status::Incomplete);
                assert!(cut.chosen.is_none());
                let (plan, delta) = prepare(&cut, &s);
                assert_eq!(plan, Plan::Retry);
                assert!(matches!(delta.change, Change::Clear));
            }
        }
    }
}

#[test]
fn sr_eligibility_no_authority() {
    for e in sr_engines("มาลี address assistant -\nมีสัตว์รวมกี่เล่ม social thanks -")
    {
        for fail in [false, true] {
            for follow in ["เขาชื่ออะไร", "เขาชอบชา"] {
                let mut s = Session::default();
                e.turn(&mut s, "เพื่อนผมชื่อ«มาลี»");
                let facts = format!("{:?}", s.facts);
                let people = s.people.clone();
                let raw = "มาลีมีสัตว์รวมกี่เล่ม";
                if fail {
                    assert!(e.turn_with_output(&mut s, raw, |_| Err(())).is_err());
                } else {
                    let t = e.turn(&mut s, raw);
                    assert_eq!(t.issues, [ReferenceIssue::CompetingActors]);
                    assert_eq!(t.clarification_cause(), ClarificationCause::Referent);
                    assert!(
                        t.chosen.is_none()
                            && t.status == Status::Ambiguous
                            && t.plan == Plan::Clarify
                    );
                }
                assert!(
                    s.pending().is_none()
                        && s.discourse.focus.is_none()
                        && s.discourse.proof.is_none()
                );
                assert!(e.turn(&mut s, follow).chosen.is_none());
                assert_eq!(facts, format!("{:?}", s.facts));
                assert_eq!(s.people, people);
            }
        }
    }
}

#[test]
fn sr_rejected_label_intent() {
    // คำเรียกทับต้นป้ายชื่อจึงถูกกันตั้งแต่ก่อนค้นบุคคล ไม่ใช่ SameName
    for e in sr_engines("กา address assistant -\nนต์มีสัตว์รวมกี่ตัว social thanks -")
    {
        let mut s = Session::default();
        for x in ["เพื่อนผมชื่อ«กานต์»", "พี่ผมชื่อ«กานต์»"]
        {
            e.turn(&mut s, x);
        }
        let t = e.turn(&mut s, "กานต์มีสัตว์รวมกี่ตัว");
        assert_eq!(t.issues, [ReferenceIssue::CompetingIntent]);
        assert!(t.clarification_sources.full_referent.is_none());
        assert_ne!(t.clarification_cause(), ClarificationCause::Mixed);
    }
}

// เทียบกรอบที่ถูกกันเฉพาะเพราะบุคคลกับกรอบเดียวกันเมื่อเหลือผู้ถูกอ้างคนเดียว
#[test]
fn sr_provenance_paths() {
    let identity = ["เพื่อนผมชื่อ«กานต์»", "พี่ผมชื่อ«อรุณ»"];
    let friends = [identity[0], "เพื่อนผมชื่อ«อรุณ»"];
    let preference = ["ผมชอบชา", "มาลีชอบชา"];
    for (setup, a, b, eligible) in [
        (friends, "เพื่อน", "ผมชื่ออะไร", true),
        (identity, "เขาชื่อ", "อะไร", true),
        (identity, "เขา", "ชอบชา", true),
        (identity, "เขา", "ชอบอะไร", true),
        (identity, "เขา", "เหนื่อยไหม", true),
        (identity, "ชอบ", "อะไร", false),
        (preference, "ชอบ", "อะไร", true),
        (identity, "เขา", "ชอบกินรถ", false),
        (identity, "เขา", "ชอบอยากชา", true),
        (identity, "เขา", "ชอบไม่ชา", false),
        (identity, "เขา", "ชอบจะชา", false),
        (identity, "เขาชื่อ", "อะไรไหม", false),
    ] {
        let raw = format!("{a}{b}");
        for act in ["greet", "thanks"] {
            let x = format!("{a} address assistant -");
            let y = format!("{b} social {act} -");
            for rows in [format!("{x}\n{y}"), format!("{y}\n{x}")] {
                for e in sr_engines(&rows) {
                    let mut s = Session::default();
                    for n in 0..=2 {
                        let t = e.analyze(&s, &raw);
                        assert!(
                            t.candidates.iter().any(Candidate::addressed_contact),
                            "{raw}"
                        );
                        let real = t.candidates.iter().any(|c| !c.addressed_contact());
                        assert_eq!(
                            real,
                            eligible && (n == 1 || n == 0 && setup == friends),
                            "{raw} {n}"
                        );
                        if n == 2 {
                            assert_eq!(
                                t.clarification_sources.full_referent.is_some(),
                                eligible,
                                "{raw}"
                            );
                            assert_eq!(
                                t.clarification_cause() == ClarificationCause::Mixed,
                                eligible,
                                "{raw}"
                            );
                            if eligible {
                                assert!(t.chosen.is_none() && t.status == Status::Ambiguous);
                                assert_eq!(t.issues, [ReferenceIssue::CompetingActors]);
                            }
                        }
                        if let Some(input) = setup.get(n) {
                            e.turn(&mut s, input);
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn sr_provenance_limits() {
    for e in sr_engines("ชอบ address assistant -\nอะไร social greet -") {
        let mut s = Session::default();
        for x in ["ผมชอบชา", "มาลีชอบชา"] {
            e.turn(&mut s, x);
        }
        let raw = "ชอบอะไร";
        let t = e.analyze(&s, raw);
        let mut exact = e
            .with_budget(t.steps)
            .with_lexical_limits(t.scan_steps, t.evidence.len());
        exact.memory_budget = t.memory_steps;
        exact.limits = t.work;
        let full = exact.analyze(&s, raw);
        assert_eq!(full.clarification_cause(), ClarificationCause::Mixed);
        for k in 0..7 {
            let mut low = exact.clone();
            let budget = match k {
                0 => &mut low.budget,
                1 => &mut low.scan_budget,
                2 => &mut low.edge_budget,
                3 => &mut low.limits.partial,
                4 => &mut low.limits.expansion,
                5 => &mut low.limits.grouping,
                _ => &mut low.memory_budget,
            };
            if *budget == 0 {
                continue;
            }
            *budget -= 1;
            let cut = low.analyze(&s, raw);
            let (plan, delta) = prepare(&cut, &s);
            assert_eq!((cut.status, plan), (Status::Incomplete, Plan::Retry));
            assert!(cut.chosen.is_none() && matches!(delta.change, Change::Clear));
        }
    }
}

#[test]
fn sr_provenance_publication() {
    for e in sr_engines("เพื่อน address assistant -\nผมชื่ออะไร social thanks -")
    {
        for fail in [false, true] {
            for follow in ["เขาชื่ออะไร", "เขาชอบชา"] {
                let mut s = Session::default();
                for x in ["เพื่อนผมชื่อ«กานต์»", "เพื่อนผมชื่อ«อรุณ»"]
                {
                    e.turn(&mut s, x);
                }
                let before = (s.revision(), s.people.clone(), format!("{:?}", s.facts));
                let raw = "เพื่อนผมชื่ออะไร";
                if fail {
                    assert!(e.turn_with_output(&mut s, raw, |_| Err(())).is_err());
                } else {
                    let t = e.turn(&mut s, raw);
                    assert_eq!(t.clarification_cause(), ClarificationCause::Mixed);
                    assert_eq!(t.plan, Plan::Clarify);
                }
                assert!(
                    s.pending().is_none()
                        && s.discourse.focus.is_none()
                        && s.discourse.proof.is_none()
                );
                assert!(e.turn(&mut s, follow).chosen.is_none());
                assert_eq!(
                    before,
                    (s.revision(), s.people.clone(), format!("{:?}", s.facts))
                );
            }
        }
    }
}

#[test]
fn sr_provenance_pending() {
    for extra in ["", "เพื่อน address assistant -\nผมชื่ออะไร social greet -"]
    {
        for e in sr_engines(extra) {
            let mut s = Session::default();
            for x in ["เพื่อนผมชื่อ«กานต์»", "เพื่อนผมชื่อ«อรุณ»", "ผมฟัง"]
            {
                e.turn(&mut s, x);
            }
            assert!(s.pending().is_some_and(|p| p.live(&s)));
            let t = e.turn(&mut s, "เพื่อนผมชื่ออะไร");
            assert_eq!(
                t.clarification_cause(),
                if extra.is_empty() {
                    ClarificationCause::Referent
                } else {
                    ClarificationCause::Mixed
                }
            );
            assert!(t.chosen.is_none() && s.pending().is_none());
            assert_eq!(t.revision_before, t.revision_after);
        }
    }
}

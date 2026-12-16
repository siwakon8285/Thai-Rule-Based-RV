use thai_rule_based_rv::{Engine, Plan, Session, Status::*};

#[test]
fn lexical_limits_are_independent_and_exact() {
    let input = "ผมมีแมว๔๒ตัว";
    let full = Engine::default().turn(&mut Session::default(), input);
    assert_eq!(full.plan, Plan::Recorded(42));
    let (steps, edges) = (full.scan_steps, full.evidence.len());
    let exact = Engine::default()
        .with_lexical_limits(steps, edges)
        .with_budget(full.steps);
    assert_eq!(
        exact.turn(&mut Session::default(), input).plan,
        Plan::Recorded(42)
    );
    for (work, cap, reason) in [
        (steps - 1, edges, "limit.scan"),
        (steps, edges - 1, "limit.edges"),
        (0, edges, "limit.scan"),
        (steps, 0, "limit.edges"),
    ] {
        let mut s = Session::default();
        Engine::default().turn(&mut s, "ผมมีแมว2ตัว");
        let r = Engine::default()
            .with_lexical_limits(work, cap)
            .turn(&mut s, input);
        assert_eq!(r.status, Incomplete);
        assert!(r.rules.contains(&reason));
        assert!(r.chosen.is_none() && r.focus_after.is_none());
        assert_eq!(r.steps, 0);
        assert!(r.scan_steps <= work && r.evidence.len() <= cap);
        assert_eq!(s.fact("speaker", "cat").unwrap().count, 2);
        assert_eq!((r.revision_before, r.revision_after), (1, 1));
        assert_eq!((r.context_before, r.context_after), (1, 2));
    }
}

#[test]
fn index_keeps_overlaps_and_ignores_unrelated_prefixes() {
    let input = " ผมมีแมวป่า ๒ ตัว ";
    let extra = "แมวป่า noun wildcat animal\nแมวป่า noun title volume\n";
    let a = Engine::with_resources(extra)
        .unwrap()
        .turn(&mut Session::default(), input);
    let more = (0..100)
        .map(|i| format!("แมวบ้าน{i} noun extra{i} animal\n"))
        .collect::<String>();
    let mut s = Session::default();
    let b = Engine::with_resources(&format!("{extra}{more}"))
        .unwrap()
        .turn(&mut s, input);
    assert_eq!(a.scan_steps, b.scan_steps);
    assert_eq!(b.plan, Plan::Recorded(2));
    assert_eq!(s.fact("speaker", "wildcat").unwrap().count, 2);
    let start = input.find("แมว").unwrap();
    assert_eq!(
        b.evidence.iter().filter(|e| e.span.start == start).count(),
        3
    );
    assert!(b.rules.contains(&"classifier.incompatible"));
    for e in b.evidence {
        assert_eq!(input.get(e.span), Some(e.surface.as_str()));
    }
}

#[test]
fn edge_exhaustion_cannot_hide_a_competing_reading() {
    let mut s = Session::default();
    let e = Engine::with_resources("ตัว classifier other -").unwrap();
    let full = e.turn(&mut Session::default(), "ผมมีแมว1ตัว");
    let r = e
        .with_lexical_limits(4096, full.evidence.len() - 1)
        .turn(&mut s, "ผมมีแมว1ตัว");
    assert_eq!(r.status, Incomplete);
    assert!(!r.evidence.is_empty() && r.candidates.is_empty());
    assert_eq!(s.revision(), 0);
}

#[test]
fn resource_aliases_reach_the_same_facts_and_labels() {
    let e = Engine::with_resources(include_str!("transfer.txt")).unwrap();
    for (form, canonical, id) in [
        ("รถยนต์", "รถ", "car"),
        ("จักรยานสองล้อ", "จักรยาน", "bike"),
        ("มอไซค์", "จักรยานยนต์", "motorbike"),
    ] {
        let mut s = Session::default();
        let input = format!("นิดมี{form} ๓ คันนะครับ");
        assert_eq!(Engine::default().turn(&mut s, &input).status, Unsupported);
        let r = e.turn(&mut s, &input);
        assert_eq!(r.plan, Plan::Recorded(3));
        let c = r.chosen.unwrap();
        assert!(
            c.edges
                .iter()
                .map(|&i| &r.evidence[i])
                .any(|x| x.surface == form && x.concept == id)
        );
        assert!(r.response.contains(canonical));
        assert_eq!(s.fact("nid", id).unwrap().count, 3);
        assert_eq!(
            e.turn(&mut s, &format!("นิดมี{canonical}กี่คันคะ")).plan,
            Plan::Recall(3)
        );
        assert_eq!(e.turn(&mut s, "แก้เป็นสี่คันครับ").plan, Plan::Recorded(4));
        assert_eq!(s.fact("nid", id).unwrap().count, 4);
    }
}

#[test]
fn equivalent_paths_keep_evidence_and_write_once() {
    let e = Engine::default();
    let mut s = Session::default();
    let input = "ฉันมีแมว2ตัวนะครับ";
    let r = e.turn(&mut s, input);
    assert_eq!(r.status, Understood);
    assert_eq!(r.candidates.len(), 1);
    let c = r.chosen.unwrap();
    assert_eq!(c.alternatives.len(), 1);
    assert!(r.rules.contains(&"resolve.equivalent"));
    assert_ne!(c.edges, c.alternatives[0]);
    for path in [&c.edges, &c.alternatives[0]] {
        assert_eq!(
            path.iter()
                .map(|&i| &input[r.evidence[i].span.clone()])
                .collect::<String>(),
            input
        );
    }
    assert_eq!((r.revision_before, r.revision_after), (0, 1));
    let short = e.with_budget(r.steps - 1).turn(&mut s, input);
    assert_eq!(short.status, Incomplete);
    assert!(short.chosen.is_none());
    assert_eq!(s.revision(), 1);
}

#[test]
fn ambiguity_survives_equivalence() {
    for extra in [
        "ผม owner other -",
        "แมว noun lion animal",
        "สอง number 3 -",
        "ครับ question polar -",
    ] {
        let mut s = Session::default();
        let r = Engine::with_resources(extra)
            .unwrap()
            .turn(&mut s, "ผมมีแมวสองตัวครับ");
        assert_eq!(r.status, Ambiguous, "{extra}");
        assert!(r.chosen.is_none() && r.candidates.len() >= 2);
        assert_eq!(s.revision(), 0);
    }
}

#[test]
fn polite_and_colloquial_contrasts() {
    let e = Engine::default();
    let mut s = Session::default();
    assert_eq!(e.turn(&mut s, "ผมมีหมาสองตัวครับ").plan, Plan::Recorded(2));
    for q in [
        "ผมมีสุนัข๒ตัวมั้ยครับ",
        "ผมมีหมา2ตัวไหม?",
        "ผมมีหมา2ตัวครับ?",
        "ผมมีหมา2ตัวคะ",
        "ผมมีหมา2ตัวไหมครับ",
    ] {
        assert_eq!(e.turn(&mut s, q).plan, Plan::Matches(true), "{q}");
    }
    assert_eq!(e.turn(&mut s, "ถ้าผมไม่มีหมานะครับ").plan, Plan::Conditional);
    let unknown = e.turn(&mut s, "ผมมีหมา3ตัวครับหรือไม่");
    assert_eq!(unknown.status, Partial);
    assert!(unknown.chosen.is_none() && unknown.focus_after.is_none());
    for bad in [
        "แก้เป็น3ตัวคะ",
        "ผมมีหมา3ตัวครับค่ะ",
        "ผมมีหมา3เล่มครับ",
        "ถ้าผมมีหมา3ตัวไหมครับ",
    ] {
        assert_eq!(e.turn(&mut s, bad).status, Unsupported, "{bad}");
    }
    assert_eq!(s.revision(), 1);
}

#[test]
fn social_acts_use_evidence_and_cannot_write() {
    use thai_rule_based_rv::{Act, Frame};
    let e = Engine::default();
    for (input, act, plan, word) in [
        ("สวัสดีครับ", Act::Greet, Plan::Greet, "สวัสดี"),
        ("หวัดดีค่ะ", Act::Greet, Plan::Greet, "สวัสดี"),
        ("โอเคนะครับ", Act::Acknowledge, Plan::Acknowledge, "รับทราบ"),
        ("ครับ", Act::Acknowledge, Plan::Acknowledge, "รับทราบ"),
        ("ขอบคุณค่ะ", Act::Thank, Plan::Welcome, "ยินดี"),
    ] {
        let mut s = Session::default();
        e.turn(&mut s, "ผมมีแมว2ตัว");
        let t = e.turn(&mut s, input);
        assert_eq!(t.status, Understood, "{input}");
        assert_eq!(t.plan, plan);
        let c = t.chosen.unwrap();
        assert_eq!(c.act, act);
        assert_eq!(c.frame, Frame::Contact);
        assert!(!c.edges.is_empty() && !c.rules.is_empty() && t.response.contains(word));
        assert!(t.focus_after.is_none());
        assert_eq!((t.context_after, t.revision_after), (2, 1));
        assert_eq!(e.turn(&mut s, "แก้เป็น7ตัว").plan, Plan::Clarify);
        assert_eq!(s.fact("speaker", "cat").unwrap().count, 2);
    }
}

#[test]
fn assistant_questions_compose_and_transfer() {
    use thai_rule_based_rv::{Act, Attribute, Frame};
    let e = Engine::with_resources("ผู้ช่วย address assistant -\nทำงาน action perform -").unwrap();
    let mut s = Session::default();
    for q in [
        "ชื่ออะไร",
        "คุณชื่ออะไรครับ",
        "ผู้ช่วยชื่ออะไรคะ?",
        "เธอชื่อว่าอะไร",
        "คุณคือใคร",
    ] {
        let t = e.turn(&mut s, q);
        let c = t.chosen.expect(q);
        assert_eq!(
            (c.act, c.frame),
            (Act::AskInfo, Frame::Assistant(Attribute::Name))
        );
        assert!(t.response.contains("Thai-Rule-Based-RV"));
        assert_eq!(t.plan, Plan::Inform(Attribute::Name));
    }
    for q in [
        "ทำอะไรได้บ้าง",
        "ผู้ช่วยทำงานอะไรได้บ้างครับ",
        "คุณช่วยอะไรได้",
        "คุณมีความสามารถอะไรบ้างคะ",
        "AI ทำอะไรได้บ้าง?",
    ] {
        let t = e.turn(&mut s, q);
        assert_eq!(t.plan, Plan::Inform(Attribute::Capabilities), "{q}");
        assert!(t.response.contains("จำนวน") && t.response.contains("บทสนทนา"));
        assert_eq!(
            t.chosen.unwrap().frame,
            Frame::Assistant(Attribute::Capabilities)
        );
        assert!(t.focus_after.is_none());
    }
    assert_eq!(s.revision(), 0);
}

#[test]
fn speaker_state_is_reported_without_quantity() {
    use thai_rule_based_rv::{Act, Entity, Frame};
    let e = Engine::with_resources("อ่อนเพลีย state tired -").unwrap();
    let mut s = Session::default();
    for (input, id, word) in [
        ("ผมเหนื่อย", "tired", "เหนื่อย"),
        ("ฉันรู้สึกอ่อนเพลียค่ะ", "tired", "เหนื่อย"),
        ("ฉันดีใจ", "happy", "ดีใจ"),
        ("ผมรู้สึกเศร้าครับ", "sad", "เศร้า"),
    ] {
        let t = e.turn(&mut s, input);
        let c = t.chosen.expect(input);
        assert_eq!(c.act, Act::Assert);
        assert_eq!(
            c.frame,
            Frame::State {
                experiencer: Entity::Speaker,
                condition: id.into()
            }
        );
        assert!(t.response.contains(word));
        assert!(t.rules.contains(&"memory.semantic_report"));
        assert!(t.focus_after.is_none());
        assert_eq!(
            s.revision(),
            match id {
                "tired" => 1,
                "happy" => 2,
                _ => 3,
            }
        );
        assert!(s.fact("speaker", "cat").is_none());
    }
}

#[test]
fn unsupported_scope_and_actor_are_not_removed() {
    use thai_rule_based_rv::{Act, Entity, Frame, Operator};
    for (input, actor, act, scope) in [
        (
            "ถ้าผมเหนื่อย",
            Entity::Speaker,
            Act::Hypothesis,
            vec![Operator::Conditional],
        ),
        (
            "มาลีเศร้า",
            Entity::Person("malee".into()),
            Act::Assert,
            vec![],
        ),
        (
            "ฉันไม่ดีใจ",
            Entity::Speaker,
            Act::Assert,
            vec![Operator::Negate],
        ),
        ("ผมเหนื่อยไหม", Entity::Speaker, Act::AskWhether, vec![]),
    ] {
        let mut s = Session::default();
        let t = Engine::default().turn(&mut s, input);
        assert_eq!(t.status, Understood);
        assert_eq!(s.revision(), u64::from(act == Act::Assert));
        let c = t.chosen.unwrap();
        assert!(matches!(c.frame,Frame::State{experiencer,..} if experiencer==actor));
        assert_eq!((c.act, c.scope), (act, scope));
        assert!(!t.response.contains("จำนวน"));
    }
    let e = Engine::default();
    let mut s = Session::default();
    let partial = e.turn(&mut s, "ผมมีแมว2ตัวก็จริง");
    assert_eq!(partial.status, Partial);
    assert!(partial.chosen.is_none() && partial.focus_after.is_none());
    let name = e.turn(&mut s, "มาลีชื่ออะไร");
    assert_eq!(name.status, Understood);
    assert_eq!(name.plan, Plan::Unknown);
    assert_eq!(name.chosen.unwrap().act, Act::AskInfo);
    assert_eq!(s.revision(), 0);
    for input in [
        "ผมทำอะไรได้บ้าง",
        "คุณมีแมว2ตัว",
        "สวัสดีผมมีแมว3ตัว",
        "ไม่โอเค",
        "ขอบคุณ?",
        "สวัสดีีี",
        "ทำอะไรไม่ได้บ้าง",
    ] {
        let t = e.turn(&mut s, input);
        assert_eq!(t.status, Unsupported, "{input}");
        assert!(t.chosen.is_none());
        assert_eq!(s.revision(), 0);
    }
}

#[test]
fn same_surface_with_different_acts_or_frames_is_ambiguous() {
    for extra in ["สวัสดี social ack -", "เหนื่อย state sad -"] {
        let mut s = Session::default();
        let input = if extra.starts_with("สวัสดี") {
            "สวัสดี"
        } else {
            "ผมเหนื่อย"
        };
        let t = Engine::with_resources(extra).unwrap().turn(&mut s, input);
        assert_eq!(t.plan, Plan::Clarify);
        assert!(!t.response.contains("สิ่งของ"));
        assert_eq!(t.status, Ambiguous);
        assert!(t.chosen.is_none());
        assert_eq!(s.revision(), 0);
    }
}

#[test]
fn scope_and_frame_conflicts_never_merge() {
    // สร้างคำซ้อนจำลองเพื่อให้เกิดหลายกรอบที่มีส่วนประกอบอื่นตรงกัน
    for (extra, input) in [
        ("ถ้าผม owner speaker -", "ถ้าผมมีแมว2ตัว"),
        (
            "ไม่ verb possess -\nมี noun cat animal\nแม number 0 -\nว classifier animal -",
            "ผมไม่มีแมว",
        ),
        (
            "ผม address assistant -\nรู้สึก name name -\nเหนื่อย what what -",
            "ผมรู้สึกเหนื่อย",
        ),
    ] {
        let mut s = Session::default();
        let t = Engine::with_resources(extra).unwrap().turn(&mut s, input);
        assert_eq!(t.status, Ambiguous, "{input}");
        let identities = t
            .candidates
            .iter()
            .filter(|c| matches!(c.frame, thai_rule_based_rv::Frame::Identity { .. }))
            .count();
        assert_eq!(identities, usize::from(extra.contains("name name")));
        assert_eq!(t.candidates.len(), 2 + identities);
        assert!(t.chosen.is_none() && t.focus_after.is_none());
        assert_eq!(s.revision(), 0);
    }
}

#[test]
fn exact_unicode_aliases_require_explicit_evidence() {
    let raw = "ผมมีcafe\u{301}๑ตัว";
    let a = Engine::with_resources("café noun alias animal").unwrap();
    let mut s = Session::default();
    let first = a.turn(&mut s, raw);
    assert_eq!(first.status, Partial);
    assert!(first.chosen.is_none() && first.focus_after.is_none());
    assert_eq!(
        &raw[first.partials[0].unexplained[0].span.clone()],
        "cafe\u{301}"
    );
    assert_eq!(s.revision(), 0);
    let b =
        Engine::with_resources("café noun alias animal\ncafe\u{301} noun alias animal").unwrap();
    let t = b.turn(&mut s, raw);
    assert_eq!(t.plan, Plan::Recorded(1));
    assert_eq!(t.input, raw);
    let edge = t.evidence.iter().find(|e| e.concept == "alias").unwrap();
    assert_eq!(&raw[edge.span.clone()], "cafe\u{301}");
    assert!(t.response.contains("café"));
}

#[test]
fn uncertain_endings_preserve_both_acts_and_original_paths() {
    use thai_rule_based_rv::{Act, Decision, Entity, Operator, Quantity, Reference};
    for (body, n, scope) in [
        ("มาลีมีแมวสองตัว", 2, vec![]),
        ("มาลีไม่มีแมว", 0, vec![Operator::NegatePossession]),
    ] {
        for (suffix, paths) in [("นะคะ", 2), ("นะ คะ", 1)] {
            let e = Engine::default();
            let mut s = Session::default();
            e.turn(&mut s, "มาลีมีแมว5ตัว");
            assert_eq!(s.fact("malee", "cat").unwrap().count, 5);
            let r = e.turn(&mut s, &format!("{body}{suffix}"));
            assert_eq!(r.status, Ambiguous, "{body}{suffix}");
            assert!(r.chosen.is_none() && r.focus_after.is_none());
            assert_eq!(r.plan, Plan::Clarify);
            assert!(r.response.contains("ถาม") && r.response.contains("บันทึก"));
            assert_eq!(r.candidates.len(), 2);
            for act in [Act::Assert, Act::AskWhether] {
                let c = r.candidates.iter().find(|c| c.act == act).unwrap();
                let f = c.frame.possession().unwrap();
                assert_eq!(f.roles.owner, Entity::Person("malee".into()));
                assert_eq!(f.roles.item, "cat");
                assert_eq!(f.quantity, Quantity::Exact(n));
                assert_eq!(c.scope, scope);
                assert_eq!(c.reference, Reference::Explicit);
                assert_eq!((c.fact_turn, c.focus_turn), (Some(1), None));
                assert_eq!(c.decision, Decision::RejectedAmbiguous);
                assert_eq!(1 + c.alternatives.len(), paths);
                let mut endings = std::iter::once(&c.edges)
                    .chain(&c.alternatives)
                    .map(|path| {
                        path.iter()
                            .map(|&i| &r.evidence[i])
                            .filter(|x| x.class == thai_rule_based_rv::Class::Particle)
                            .map(|x| &r.input[x.span.clone()])
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                endings.sort();
                assert_eq!(
                    endings,
                    if paths == 2 {
                        vec![vec!["นะ", "คะ"], vec!["นะคะ"]]
                    } else {
                        vec![vec!["นะ", "คะ"]]
                    }
                );
            }
            assert_eq!((r.context_before, r.context_after), (1, 2));
            assert_eq!((r.revision_before, r.revision_after), (1, 1));
            assert!(r.rules.contains(&"memory.ambiguous"));
            assert_eq!(s.fact("malee", "cat").unwrap().turn, 1);
            assert_eq!(e.turn(&mut s, "มาลีมีแมวกี่ตัว").plan, Plan::Recall(5));
        }
    }
}

#[test]
fn clear_questions_override_endings_without_overwriting() {
    use thai_rule_based_rv::{Act, Operator};
    let e = Engine::default();
    let mut s = Session::default();
    e.turn(&mut s, "มาลีมีแมว5ตัว");
    for input in [
        "มาลีมีแมวสองตัวคะ",
        "มาลีมีแมวสองตัวนะคะ?",
        "มาลีมีแมวสองตัวไหมนะคะ",
        "มาลีมีแมวสองตัวมั้ยนะ คะ",
        "มาลีไม่มีแมวไหม",
        "มาลีไม่มีแมวนะคะ?",
        "มาลีไม่มีแมวหรือเปล่านะคะ",
    ] {
        let r = e.turn(&mut s, input);
        assert_eq!(r.plan, Plan::Matches(false), "{input}");
        let c = r.chosen.unwrap();
        assert_eq!(c.act, Act::AskWhether);
        assert_eq!(
            c.scope.contains(&Operator::NegatePossession),
            input.contains("ไม่มี")
        );
        assert_eq!(c.fact_turn, Some(1));
        assert_eq!(r.revision_after, 1);
        assert_eq!(r.context_after, r.context_before + 1);
        assert_eq!(
            r.focus_after.as_ref(),
            Some(&c.frame.possession().unwrap().roles)
        );
    }
    let r = e.turn(&mut s, "มาลีมีแมวกี่ตัวนะคะ");
    assert_eq!(r.plan, Plan::Recall(5));
    assert_eq!(r.chosen.unwrap().act, Act::AskCount);
    assert_eq!(s.revision(), 1);
}

#[test]
fn correction_needs_unambiguous_intent_and_valid_focus() {
    use thai_rule_based_rv::{Act, Reference};
    let e = Engine::default();
    for suffix in ["นะคะ", "นะ คะ"] {
        let mut s = Session::default();
        e.turn(&mut s, "สมชายมีหนังสือ5เล่ม");
        e.turn(&mut s, "สมชายมีหนังสือกี่เล่ม");
        let r = e.turn(&mut s, &format!("แก้เป็น๒เล่ม{suffix}"));
        assert_eq!(r.status, Ambiguous);
        assert_eq!(r.plan, Plan::Clarify);
        for act in [Act::Correct, Act::AskWhether] {
            let c = r.candidates.iter().find(|c| c.act == act).unwrap();
            assert_eq!(c.reference, Reference::Focus);
            assert_eq!(c.rules.contains(&"focus.replace"), act == Act::Correct);
            assert_eq!(c.rules.contains(&"ask.polar"), act == Act::AskWhether);
            assert_eq!((c.focus_turn, c.fact_turn), (Some(2), Some(1)));
            assert_eq!(
                r.focus_before.as_ref(),
                Some(&c.frame.possession().unwrap().roles)
            );
        }
        assert_eq!((r.context_before, r.context_after), (2, 3));
        assert_eq!((r.revision_before, r.revision_after), (1, 1));
        assert!(r.chosen.is_none() && r.focus_after.is_none());
        assert_eq!(e.turn(&mut s, "แก้เป็น7เล่ม").plan, Plan::Clarify);
        assert_eq!(s.fact("somchai", "book").unwrap().count, 5);
        e.turn(&mut s, "สมชายมีหนังสือกี่เล่ม");
        let marked = e.turn(&mut s, &format!("แก้เป็น๒เล่ม{suffix}?"));
        assert_eq!(marked.status, Unsupported);
        assert!(marked.chosen.is_none() && marked.focus_before.is_some());
        assert_eq!(s.revision(), 1);
    }
}

#[test]
fn unambiguous_reports_and_scoped_hypotheses_still_work() {
    use thai_rule_based_rv::{Act, Operator};
    let e = Engine::default();
    let mut s = Session::default();
    for (input, act, count) in [
        ("ฉันมีสุนัข5ตัวค่ะ", Act::Assert, 5),
        ("แก้เป็น๔ตัวนะครับ", Act::Correct, 4),
        ("ฉันไม่มีหมานะครับ", Act::Assert, 0),
    ] {
        let r = e.turn(&mut s, input);
        assert_eq!(r.plan, Plan::Recorded(count));
        assert_eq!(r.chosen.unwrap().act, act);
        assert_eq!(r.revision_after, r.revision_before + 1);
    }
    for input in ["ถ้าฉันไม่มีหมานะคะ", "ถ้าฉันไม่มีสุนัขนะ คะ"]
    {
        let r = e.turn(&mut s, input);
        assert_eq!(r.plan, Plan::Conditional);
        let c = r.chosen.unwrap();
        assert_eq!(c.act, Act::Hypothesis);
        assert_eq!(c.scope, [Operator::Conditional, Operator::NegatePossession]);
        assert!(r.focus_after.is_none());
    }
    for input in ["ถ้าฉันมีหมา2ตัวนะคะ?", "ถ้าฉันไม่มีหมาไหมนะคะ", "แก้เป็น2ตัวนะคะ?"]
    {
        assert_eq!(e.turn(&mut s, input).status, Unsupported);
    }
    assert_eq!(s.revision(), 3);
}

#[test]
fn uncertain_intent_transfers_across_references_and_resources() {
    use thai_rule_based_rv::{Act, Reference};
    let e = Engine::with_resources(include_str!("transfer.txt")).unwrap();
    for (seed, input, owner, item, reference) in [
        (
            "ผมมีหมา5ตัว",
            "ฉันมีสุนัขสามตัวนะคะ",
            "speaker",
            "dog",
            Reference::Explicit,
        ),
        (
            "นิดมีมอไซค์5คัน",
            "เขามีจักรยานยนต์๔คันนะ คะ",
            "nid",
            "motorbike",
            Reference::ThirdPerson,
        ),
        (
            "สมชายมีปากกา5ด้าม",
            "เขาไม่มีปากกานะคะ",
            "somchai",
            "pen",
            Reference::ThirdPerson,
        ),
    ] {
        let mut s = Session::default();
        let before = e.turn(&mut s, seed);
        let r = e.turn(&mut s, input);
        assert_eq!(r.status, Ambiguous, "{input}");
        for act in [Act::AskWhether, Act::Assert] {
            let c = r.candidates.iter().find(|c| c.act == act).unwrap();
            assert_eq!(c.reference, reference);
            assert_eq!(
                c.focus_turn,
                (reference == Reference::ThirdPerson).then_some(1)
            );
            assert_eq!(
                before.focus_after.as_ref(),
                Some(&c.frame.possession().unwrap().roles)
            );
        }
        assert_eq!(s.fact(owner, item).unwrap().count, 5);
        assert_eq!(s.revision(), 1);
    }
}

#[test]
fn endings_respect_the_conversational_frame() {
    use thai_rule_based_rv::{Act, Frame};
    let e = Engine::default();
    let mut s = Session::default();
    for suffix in ["นะคะ", "นะ คะ"] {
        for (body, act) in [
            ("ขอบคุณ", Act::Thank),
            ("สวัสดี", Act::Greet),
            ("คุณชื่ออะไร", Act::AskInfo),
            ("ทำอะไรได้บ้าง", Act::AskInfo),
        ] {
            let t = e.turn(&mut s, &format!("{body}{suffix}"));
            let c = t.chosen.unwrap();
            assert_eq!(c.act, act);
            assert_eq!(c.alternatives.len(), usize::from(suffix == "นะคะ"));
            assert!(t.focus_after.is_none());
        }
        let t = e.turn(&mut s, &format!("ฉันเหนื่อย{suffix}"));
        assert_eq!(t.status, Ambiguous);
        assert_eq!(t.plan, Plan::Clarify);
        assert!(t.chosen.is_none());
        assert!(
            t.candidates
                .iter()
                .all(|c| matches!(c.frame, Frame::State { .. }))
        );
        assert!(!t.response.contains("บันทึก"));
    }
    assert_eq!(s.revision(), 0);
}

#[test]
fn no_assertion_from_incomplete_or_ungrounded_intent() {
    let e = Engine::default();
    let mut s = Session::default();
    let input = "ผมมีแมว2ตัวนะคะ";
    let full = e.turn(&mut s, input);
    assert_eq!(full.status, Ambiguous);
    assert!(full.chosen.is_none() && s.fact("speaker", "cat").is_none());
    let r = e.with_budget(full.steps - 1).turn(&mut s, input);
    assert_eq!(r.status, Incomplete);
    assert!(r.chosen.is_none() && !r.candidates.is_empty());
    assert_eq!(s.revision(), 0);
}

#[test]
fn particle_evidence_is_composed_by_concept() {
    use thai_rule_based_rv::{Act, Confirmation};
    let e = Engine::with_resources("จ๊ะ particle ask -\nนะจ๊ะ particle soft_ask -").unwrap();
    for (suffix, polite, softened, confirmation, act) in [
        ("ค่ะ", true, false, Confirmation::None, Some(Act::Assert)),
        ("นะ", false, true, Confirmation::None, Some(Act::Assert)),
        ("นะครับ", true, true, Confirmation::None, Some(Act::Assert)),
        (
            "คะ",
            true,
            false,
            Confirmation::Question,
            Some(Act::AskWhether),
        ),
        ("นะคะ", true, true, Confirmation::Possible, None),
        ("นะ จ๊ะ", true, true, Confirmation::Possible, None),
        ("นะจ๊ะ", true, true, Confirmation::Possible, None),
        (
            "นะจ๊ะ?",
            true,
            true,
            Confirmation::Possible,
            Some(Act::AskWhether),
        ),
        (
            "ไหมนะคะ",
            true,
            true,
            Confirmation::Possible,
            Some(Act::AskWhether),
        ),
    ] {
        let mut s = Session::default();
        let t = e.turn(&mut s, &format!("ผมมีแมว1ตัว{suffix}"));
        assert_eq!(t.chosen.as_ref().map(|c| c.act), act, "{suffix}");
        assert_eq!(t.candidates.len(), if act.is_some() { 1 } else { 2 });
        for c in &t.candidates {
            assert_eq!(c.ending.polite, polite);
            assert_eq!(c.ending.softened, softened);
            assert_eq!(c.ending.confirmation, confirmation);
            assert_eq!(c.ending.question_mark, suffix.ends_with('?'));
            assert_eq!(c.ending.polar, suffix.starts_with("ไหม"));
        }
        assert_eq!(s.revision(), u64::from(act == Some(Act::Assert)));
    }
}

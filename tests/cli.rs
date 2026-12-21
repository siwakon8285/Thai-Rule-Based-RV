use std::io::Write;
use std::process::{Command, Stdio};
use thai_rule_based_rv::{Engine, Plan, Request, Session, Status};

fn pipe(input: &str) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_thai-rule-based-rv"))
        .env("TERM", "xterm-256color")
        .env("COLUMNS", "120")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let result = child.wait_with_output().unwrap();
    assert!(result.status.success());
    String::from_utf8(result.stdout).unwrap()
}

#[test]
fn pipe_keeps_plain_output_until_exit_or_eof() {
    assert_eq!(pipe(""), "");
    assert_eq!(pipe("สวัสดีครับ\n/exit\n/debug\n"), "สวัสดีครับ\n");
    assert_eq!(
        pipe("/debug\n/debug\n/reset\nสวัสดีครับ"),
        "debug = true\ndebug = false\nล้างข้อมูลแล้ว\nสวัสดีครับ\n"
    );
    assert_eq!(pipe("  \n"), "ยังไม่เข้าใจข้อความนี้\n");
}

#[test]
fn debug_and_engine_use_only_the_current_raw_line() {
    let e = Engine::default();
    let mut s = Session::default();
    let mut expected = String::from("debug = true\n");
    let mut input = String::from("/debug\n");
    for raw in [
        "ผมมีแมวกี่ตัว",
        "ผมมีแมวกี่ตัว ",
        "ผมมีแมวกี่ตัว\u{a0}",
        "ผมมีแมวห้าตัว",
        "ผมมีแมวกี่ตัว ",
        "ผมมีแมวกี่ตัว ",
        "มาลีมีหมาห้าตัว",
        "ผมมีแมวกี่ตัว ",
        "/reset",
        "ผมมีแมวกี่ตัว ",
        " ผมมีแมวห้กี่ตัว ",
        " ผมมีแมวกี่ตัว ",
    ] {
        input.push_str(raw);
        input.push('\n');
        if raw == "/reset" {
            s.reset();
            expected.push_str("ล้างข้อมูลแล้ว\n");
            continue;
        }
        let t = e.turn(&mut s, raw);
        assert_eq!(t.input, raw);
        for edge in &t.evidence {
            assert_eq!(raw.get(edge.span.clone()), Some(edge.surface.as_str()));
        }
        if raw.contains("ห้กี่") {
            assert_eq!(t.status, Status::Partial);
            let Plan::AskMissing(Request::Explain(span)) = &t.plan else {
                panic!("ต้องถามถึงช่วงที่ยังตีความไม่ได้")
            };
            assert_eq!(&raw[span.clone()], "ห้");
            assert!(t.unmatched.contains(span));
            assert!(t.partials[0].unexplained.iter().any(|g| &g.span == span));
            assert!(t.response.contains("«ห้»") && t.response.contains("«แมว»"));
        } else {
            assert_eq!(t.status, Status::Understood);
            assert!(t.unmatched.is_empty() && t.partials.is_empty());
            assert!(!t.response.contains("«ห้»"));
            if raw.contains("กี่") {
                assert_eq!(
                    t.plan,
                    if s.revision() == 0 {
                        Plan::Unknown
                    } else {
                        Plan::Recall(5)
                    }
                );
            }
        }
        expected.push_str(&format!("{}\n{t:#?}\n", t.response));
    }
    assert_eq!(pipe(&input), expected);
}

#[test]
fn semantic_memory_survives_topic_changes_until_reset() {
    let output =
        pipe("ผมชื่อ«วายุ»\nผมชอบชา\nผมชื่ออะไร\n/debug\nผมชอบอะไร\n/debug\n/reset\nผมชื่ออะไร\n");
    assert!(output.contains("ตามที่คุณบอก คุณชื่อ วายุ"));
    assert!(output.contains("ตามที่คุณบอก คุณชอบชา"));
    assert!(output.contains("revision_after: 2,") && output.contains("topic_after: Some("));
    assert!(output.contains("UserReported") && output.contains("Preference("));
    let (_, after) = output.split_once("ล้างข้อมูลแล้ว").unwrap();
    assert!(!after.contains("วายุ") && after.contains("ยังไม่มีข้อมูล"));
}

#[test]
fn reasoning_trace_is_local_to_one_turn() {
    let out =
        pipe("ผมมีแมว2ตัว\nผมมีหมา3ตัว\n/debug\nผมมีสัตว์รวมกี่ตัว\n/debug\n/reset\nผมมีสัตว์รวมกี่ตัว\n/exit\n");
    assert!(
        out.contains("รวม 5 ตัว")
            && out.contains("Classified(")
            && out.contains("Add(")
            && out.contains("UserReported")
    );
    let after = out.split("ล้างข้อมูลแล้ว").last().unwrap();
    assert!(after.contains("ยังไม่ทราบ") && !after.contains("5 ตัว"));
}

#[test]
fn published_prompt_and_proof_in_debug() {
    let out = pipe(
        "/debug\nผมชื่อผา\nใช่ค้าบบ\nผมมีแมวสองตัว\nหมาอีกสามตัว\nรวมกี่ตัว\nทำไมถึงเป็นห้า\n/reset\nใช่\nผมชื่ออะไร\n",
    );
    for part in [
        "คุณชื่อผาใช่ไหมครับ",
        "ยินดีที่ได้รู้จักครับ คุณผา",
        "pending_before: Some",
        "Elongated(",
        "proof_source: Some",
        "2 + 3 = 5",
        "ล้างข้อมูลแล้ว",
    ] {
        assert!(out.contains(part), "{part}")
    }
    let after = out.split_once("ล้างข้อมูลแล้ว").unwrap().1;
    assert!(!after.contains("คุณผา") && after.contains("revision_after: 0"));
}

#[test]
fn whitespace_matrix_preserves_raw_edges_and_cli_debug() {
    use thai_rule_based_rv::{GapKind, Transformation};
    let e = Engine::default();
    let mut s = Session::default();
    for sep in ["", " ", "\u{a0}", "\t"] {
        let mut input = String::from("/debug\n");
        let mut expected = String::from("debug = true\n");
        s.reset();
        for pad in ["", " ", "\u{a0}", "\t"] {
            for n in ["2", "๒"] {
                for raw in [
                    format!("มาลีมีหมา{sep}{n}ตัว{pad}"),
                    format!("{pad}มาลีมีหมา{sep}{n}ตัว{pad}"),
                ] {
                    let t = e.turn(&mut s, &raw);
                    assert_eq!(
                        t.input.chars().map(u32::from).collect::<Vec<_>>(),
                        raw.chars().map(u32::from).collect::<Vec<_>>()
                    );
                    assert_eq!(t.plan, Plan::Recorded(2));
                    assert_eq!(t.revision_after, 1);
                    assert!(t.partials.is_empty() && t.unmatched.is_empty());
                    for w in &t.evidence {
                        assert_eq!(raw[w.span.clone()], w.surface);
                        assert_eq!(w.transformation, Transformation::Direct)
                    }
                    input.push_str(&format!("{raw}\n"));
                    expected.push_str(&format!("{}\n{t:#?}\n", t.response));
                }
            }
        }
        let raw = "มาลีมีหมาส2ตัว ";
        let t = e.turn(&mut s, raw);
        assert!(t.response.contains("«ส»"));
        assert!(
            t.partials[0]
                .unexplained
                .iter()
                .any(|g| matches!(g.kind, GapKind::UncertainBoundary(_))
                    && &raw[g.span.clone()] == "หมา")
        );
        assert!(t.unmatched.iter().any(|span| &raw[span.clone()] == "ส"));
        input.push_str(&format!("{raw}\n/reset\nใช่{sep}\n"));
        s.reset();
        let a = e.turn(&mut s, &format!("ใช่{sep}"));
        assert_eq!(s.revision(), 0);
        assert!(a.pending.is_none() && a.chosen.is_none());
        expected.push_str(&format!(
            "{}\n{t:#?}\nล้างข้อมูลแล้ว\n{}\n{a:#?}\n",
            t.response, a.response
        ));
        assert_eq!(pipe(&input), expected);
    }
}

#[test]
fn published_name_and_correction_use_their_own_turns() {
    let output = pipe(
        "ผมมีแมวสองตัว\nมาลีมีแมวสี่ตัว\nผมมีแมวกี่ตัว\nแก้เป็นสามตัว\nผมมีแมวกี่ตัว\nมาลีมีแมวกี่ตัว\nผมชื่อผา\nใช่ครับ\n/reset\nใช่ครับ\nผมชื่ออะไร\n",
    );
    let lines: Vec<_> = output.lines().collect();
    for (i, n) in [(2, "2 ตัว"), (4, "3 ตัว"), (5, "4 ตัว"), (6, "ผา"), (7, "ผา")]
    {
        assert!(lines[i].contains(n), "{output}");
    }
    assert_eq!(lines.len(), 11);
    assert!(!lines[9..].join("").contains("ผา"));
}

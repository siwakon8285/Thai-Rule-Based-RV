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

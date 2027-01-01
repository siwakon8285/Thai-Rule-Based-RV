use std::env;
use std::io::{self, BufRead, IsTerminal, Write};
use thai_rule_based_rv::{Engine, Session};

// ผลจาก FIGlet Slant โดย Glenn Chappell (1993) ปรับ metadata โดย Paul Burton (1996)
// เก็บเฉพาะภาพที่สร้างจาก https://www.figlet.org/fonts/slant.flf
const BANNER: &str = r"  ________  _____    ____     ____  __  ____    ______     ____  ___   _____ __________        ____ _    __
 /_  __/ / / /   |  /  _/    / __ \/ / / / /   / ____/    / __ )/   | / ___// ____/ __ \      / __ \ |  / /
  / / / /_/ / /| |  / /_____/ /_/ / / / / /   / __/______/ __  / /| | \__ \/ __/ / / / /_____/ /_/ / | / /
 / / / __  / ___ |_/ /_____/ _, _/ /_/ / /___/ /__/_____/ /_/ / ___ |___/ / /___/ /_/ /_____/ _, _/| |/ /
/_/ /_/ /_/_/  |_/___/    /_/ |_|\____/_____/_____/    /_____/_/  |_/____/_____/_____/     /_/ |_| |___/";

const HELP: &str = "/reset  ล้างข้อมูลในบทสนทนา
/debug  เปิดหรือปิดข้อมูลการวิเคราะห์
/help   แสดงคำสั่งทั้งหมด
/exit   ออกจากโปรแกรม";

struct Ui {
    interactive: bool,
    color: bool,
    columns: Option<usize>,
}

fn main() -> io::Result<()> {
    let (input, output) = (io::stdin(), io::stdout());
    let interactive = input.is_terminal() && output.is_terminal();
    let term = env::var("TERM").unwrap_or_default();
    let color = interactive
        && env::var_os("NO_COLOR").is_none()
        && [
            "xterm",
            "screen",
            "tmux",
            "rxvt",
            "linux",
            "ansi",
            "alacritty",
            "wezterm",
            "foot",
            "kitty",
        ]
        .contains(&term.split('-').next().unwrap_or_default());
    let columns = env::var("COLUMNS").ok().and_then(|s| s.parse().ok());
    run(
        input.lock(),
        output.lock(),
        Ui {
            interactive,
            color,
            columns,
        },
    )
}

fn run(input: impl BufRead, mut out: impl Write, ui: Ui) -> io::Result<()> {
    let (cyan, ai, bold, reset) = if ui.color {
        ("\x1b[96m", "\x1b[92m", "\x1b[1m", "\x1b[0m")
    } else {
        ("", "", "", "")
    };
    let help = if ui.interactive {
        HELP.lines()
            .map(|line| {
                let (command, description) = line.split_once(' ').expect("คำสั่งต้องมีคำอธิบาย");
                format!("  {cyan}{command}{reset} {description}")
            })
            .collect::<Vec<_>>()
            .join("\n")
    } else {
        HELP.to_owned()
    };
    if ui.interactive {
        let width = BANNER.lines().map(str::len).max().unwrap_or_default();
        if ui.columns.is_some_and(|columns| columns >= width) {
            writeln!(out, "\n{BANNER}\n")?;
        }
        writeln!(
            out,
            "{bold}  THAI-RULE-BASED-RV  |  V{}{reset}\n",
            env!("CARGO_PKG_VERSION")
        )?;
        writeln!(out, "  พิมพ์ข้อความแล้วกด Enter เพื่อสนทนา\n{help}\n")?;
    }
    let engine = Engine::default().with_production_semantics();
    let mut session = Session::default();
    let mut debug = false;
    let mut lines = input.lines();
    loop {
        if ui.interactive {
            write!(out, "{cyan}คุณ: {reset}")?;
            out.flush()?;
        }
        let Some(line) = lines.next() else {
            if ui.interactive {
                writeln!(out)?;
            }
            break;
        };
        let line = line?;
        // ตัดช่องว่างเฉพาะตอนตรวจคำสั่งและบรรทัดว่าง ส่งข้อความเดิมให้ Engine
        match line.trim() {
            "" if ui.interactive => continue,
            "/exit" => break,
            "/help" => writeln!(out, "{help}")?,
            "/reset" => {
                session.reset();
                writeln!(out, "ล้างข้อมูลแล้ว")?;
            }
            "/debug" => {
                debug = !debug;
                writeln!(out, "debug = {debug}")?;
            }
            _ => {
                let result = engine.turn_with_output(&mut session, &line, |response| {
                    publish(&mut out, ui.interactive, ai, reset, response)
                })?;
                if debug {
                    if ui.interactive {
                        writeln!(out, "──── Debug ────")?;
                    }
                    writeln!(out, "{result:#?}")?;
                }
            }
        }
        if ui.interactive {
            writeln!(out)?;
        }
    }
    Ok(())
}

fn publish(
    out: &mut impl Write,
    interactive: bool,
    ai: &str,
    reset: &str,
    response: &str,
) -> io::Result<()> {
    if interactive {
        write!(out, "{ai}AI: {reset}")?;
    }
    writeln!(out, "{response}")?;
    out.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn interact(input: &str, color: bool, columns: Option<usize>) -> String {
        let mut out = vec![];
        run(
            input.as_bytes(),
            &mut out,
            Ui {
                interactive: true,
                color,
                columns,
            },
        )
        .unwrap();
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn plain_terminal_keeps_prompt_and_skips_blank_turns() {
        let text = interact(
            "  \n\t\n/help\n/debug\n  สวัสดีครับ  \n/exit\nสวัสดีครับ",
            false,
            None,
        );
        assert!(text.starts_with("  THAI-RULE-BASED-RV  |  V"));
        assert!(text.contains(env!("CARGO_PKG_VERSION")));
        for line in HELP.lines() {
            assert_eq!(text.matches(line).count(), 2);
        }
        assert_eq!(text.matches("คุณ: ").count(), 6);
        assert_eq!(text.matches("AI: ").count(), 1);
        assert!(text.contains("AI: สวัสดีครับ\n"));
        assert!(text.contains("context_after: 1,"));
        assert!(text.contains(&format!("input: {:?},", "  สวัสดีครับ  ")));
        assert!(!text.contains('\x1b'));
        assert!(interact("", false, Some(20)).ends_with("คุณ: \n"));
    }

    #[test]
    fn wide_terminal_separates_conversation_and_debug() {
        let text = interact("/debug\nสวัสดีครับ\n/reset\n/exit\n", true, Some(120));
        assert!(text.starts_with(&format!("\n{BANNER}\n\n")));
        assert_eq!(BANNER.lines().count(), 5);
        assert!(BANNER.is_ascii() && !BANNER.contains('#'));
        let width = BANNER.lines().map(str::len).max().unwrap();
        assert!(interact("", false, Some(width)).contains(BANNER));
        assert!(!interact("", false, Some(width - 1)).contains(BANNER));
        assert!(text.contains(&format!(
            "\x1b[1m  THAI-RULE-BASED-RV  |  V{}\x1b[0m",
            env!("CARGO_PKG_VERSION")
        )));
        for line in HELP.lines() {
            let (cmd, description) = line.split_once(' ').unwrap();
            assert!(text.contains(&format!("\x1b[96m{cmd}\x1b[0m {description}")));
        }
        assert!(!text.contains("\x1b[90m") && !text.contains("\x1b[2m"));
        assert!(text.contains("\x1b[96mคุณ: \x1b[0m"));
        assert!(text.contains("\x1b[92mAI: \x1b[0mสวัสดีครับ"));
        assert!(text.contains("Debug") && text.contains("Turn {"));
        assert!(text.contains("ล้างข้อมูลแล้ว"));
        assert!(text.contains("──── Debug ────\nTurn {"));
        assert_eq!(
            text.matches("\x1b[").count(),
            2 * text.matches("\x1b[0m").count()
        );
    }

    #[derive(Default)]
    struct Writer {
        limit: Option<usize>,
        fail_flush: bool,
        bytes: Vec<u8>,
        flushes: usize,
    }
    impl Write for Writer {
        fn write(&mut self, data: &[u8]) -> io::Result<usize> {
            let available = self.limit.unwrap_or(usize::MAX) - self.bytes.len();
            if available == 0 {
                return Err(io::Error::other("เขียนไม่สำเร็จ"));
            }
            let n = available.min(data.len());
            self.bytes.extend_from_slice(&data[..n]);
            Ok(n)
        }
        fn flush(&mut self) -> io::Result<()> {
            self.flushes += 1;
            if self.fail_flush {
                Err(io::Error::other("ส่งไม่สำเร็จ"))
            } else {
                Ok(())
            }
        }
    }
    fn deliver(
        e: &Engine,
        s: &mut Session,
        raw: &str,
        w: &mut Writer,
    ) -> io::Result<thai_rule_based_rv::Turn> {
        e.turn_with_output(s, raw, |answer| publish(w, false, "", "", answer))
    }
    #[test]
    fn addressed_contact_delivery() {
        let e = Engine::default();
        for bare in ["สวัสดีครับ", "ขอบคุณครับ"] {
            for limit in [Some(0), Some(4), None] {
                let run = |raw: &str| {
                    let mut s = Session::default();
                    e.turn(&mut s, "เพื่อนผมชื่อ«กานต์»");
                    let mut w = Writer {
                        limit,
                        fail_flush: limit.is_none(),
                        ..Default::default()
                    };
                    assert!(deliver(&e, &mut s, raw, &mut w).is_err());
                    assert_eq!(w.flushes, usize::from(limit.is_none()));
                    if let Some(n) = limit {
                        assert_eq!(w.bytes.len(), n);
                    }
                    assert!(s.pending().is_none() && s.revision() == 1);
                    let t = e.turn(&mut s, "เขาชอบชา");
                    assert_eq!(t.revision_after, 2);
                    (w.bytes, format!("{t:?}"))
                };
                assert_eq!(run(bare), run(&format!("เอไอ {bare}")));
            }
        }
    }
    #[test]
    fn publication_requires_a_complete_line_and_flush() {
        let e = Engine::default();
        let mut s = Session::default();
        let mut ok = Writer::default();
        let t = deliver(&e, &mut s, "ผมชื่อผา", &mut ok).unwrap();
        assert_eq!(ok.bytes, format!("{}\n", t.response).as_bytes());
        assert_eq!(ok.flushes, 1);
        assert_eq!(s.pending().unwrap().question, t.response);
        e.turn(&mut s, "ใช่");
        assert_eq!(s.revision(), 1);
        for limit in [Some(0), Some(4), None] {
            e.turn(&mut s, "ผมชื่อวายุ");
            let mut writer = Writer {
                limit,
                fail_flush: limit.is_none(),
                ..Default::default()
            };
            assert!(deliver(&e, &mut s, "ผมชื่อธาร", &mut writer).is_err());
            if let Some(n) = limit {
                assert_eq!(writer.bytes.len(), n);
                assert_eq!(writer.flushes, 0)
            } else {
                assert_eq!(writer.bytes, "คุณชื่อธารใช่ไหมครับ\n".as_bytes());
                assert_eq!(writer.flushes, 1)
            }
            assert!(s.pending().is_none());
            e.turn(&mut s, "ใช่");
            assert_eq!(s.revision(), 1);
            assert!(e.turn(&mut s, "ผมชื่ออะไร").response.contains("ผา"));
        }
    }
    #[test]
    fn failed_reasoning_invalidates_old_proof_and_pending() {
        let e = Engine::default();
        for limit in [Some(0), Some(5), None] {
            let mut s = Session::default();
            e.turn(&mut s, "ผมมีแมวสองตัว");
            let q = "ผมมีสัตว์รวมกี่ตัว";
            e.turn(&mut s, q);
            e.turn(&mut s, "ผมชื่อผา");
            let mut w = Writer {
                limit,
                fail_flush: true,
                ..Default::default()
            };
            assert!(deliver(&e, &mut s, q, &mut w).is_err());
            assert!(s.pending().is_none());
            assert!(e.turn(&mut s, "ทำไมถึงเป็นสอง").reasoning.is_none());
            assert!(e.turn(&mut s, "รู้ได้ไง").reasoning.is_none());
            s.reset();
            w.bytes.clear();
            assert!(deliver(&e, &mut s, "แมวเป็นสัตว์ไหม", &mut w).is_err());
            assert!(e.turn(&mut s, "รู้ได้ไง").reasoning.is_none());
        }
    }
    #[test]
    fn commit_precedes_io_and_an_unrelated_failure_keeps_the_numbered_proof() {
        let e = Engine::default();
        let mut s = Session::default();
        e.turn(&mut s, "ผมมีแมวสองตัว");
        let q = e.turn(&mut s, "รวมกี่ตัว");
        let mut w = Writer {
            fail_flush: true,
            ..Default::default()
        };
        assert!(deliver(&e, &mut s, "ผมมีแมวสามตัว", &mut w).is_err());
        assert_eq!(s.fact("speaker", "cat").unwrap().usable_count(), Some(3));
        assert_eq!(s.revision(), 2);
        let t = e.turn(&mut s, "ทำไมถึงเป็นสอง");
        assert_eq!(t.proof_source, Some((q.context_after, q.revision_after)));
        assert_eq!(t.reasoning.unwrap().total, Some(2));
        e.turn(&mut s, "ผมชื่อผา");
        assert!(deliver(&e, &mut s, "ใช่", &mut w).is_err());
        assert!(s.pending().is_none());
        assert_eq!(s.revision(), 3);
        assert!(e.turn(&mut s, "ผมชื่ออะไร").response.contains("ผา"));
    }
}

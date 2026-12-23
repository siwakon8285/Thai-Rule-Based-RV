include!("../../src/lib.rs");
mod mapping;
mod if_r1 {
    use super::mapping::*;
    use super::{Engine, Session};
    use std::ops::Range;
    const EXTRA: &str = include_str!("extra.txt");
    fn run<'a>(raw: &'a str, p: Policy, spans: &[Range<usize>]) -> Report<'a> {
        diagnose(raw, "", p, Limits::default(), spans).unwrap()
    }

    #[test]
    fn oracle() {
        // อ้างช่วงไบต์จาก A (1), สระอำ (3), ก (3), นิคหิตกับสระอา (6), Z (1)
        let raw = "A\u{e33}ก\u{e4d}\u{e32}Z";
        let r = run(raw, Policy::Join, &[]);
        assert_eq!(r.raw, raw);
        assert_eq!(r.text, "AำกำZ");
        assert_eq!(
            r.map,
            vec![
                (0..1, 0..1, Copy),
                (1..4, 1..4, Copy),
                (4..7, 4..7, Copy),
                (7..13, 7..10, Join),
                (13..14, 10..11, Copy)
            ]
        );
        assert_eq!(r.project(7..10), Some(7..13));
        assert_eq!(r.forward(7..10), None);
        let s = run(raw, Policy::Split, &[]);
        assert_eq!(s.text, "A\u{e4d}าก\u{e4d}าZ");
        assert_eq!(
            s.map,
            vec![
                (0..1, 0..1, Copy),
                (1..4, 1..7, Split),
                (4..7, 7..10, Copy),
                (7..10, 10..13, Copy),
                (10..13, 13..16, Copy),
                (13..14, 16..17, Copy)
            ]
        );
        assert_eq!(s.project(1..4), None);
        assert_eq!(s.project(4..7), None);
        assert_eq!(s.project(1..7), Some(1..4));
        assert_eq!(s.project(2..7), None);
        assert_eq!(s.project(1..18), None);
        assert_eq!(s.project(1..1), None);
    }
    #[test]
    fn independent_sequences() {
        // ตารางอิสระระบุต้นทาง ผลที่คาด และความกว้างเป็นไบต์ ไม่เรียก Mapper สร้างคำตอบ
        let atoms = [
            ("ก", "ก", 3, 3),
            ("🌱", "🌱", 4, 4),
            ("ำ", "ำ", 3, 3),
            ("\u{e4d}า", "ำ", 6, 3),
            ("Z", "Z", 1, 1),
        ];
        for mut n in 0..625 {
            let (mut raw, mut expected, mut map) = (String::new(), String::new(), vec![]);
            for _ in 0..4 {
                let (a, b, x, y) = atoms[n % 5];
                n /= 5;
                map.push((
                    raw.len()..raw.len() + x,
                    expected.len()..expected.len() + y,
                    if x == y { Copy } else { Join },
                ));
                raw.push_str(a);
                expected.push_str(b);
            }
            let r = run(&raw, Policy::Join, &[]);
            assert_eq!((&r.text, &r.map), (&expected, &map));
            for (src, dst, _) in map {
                assert_eq!(r.project(dst.clone()), Some(src.clone()));
                assert_eq!(r.forward(src), Some(dst));
            }
            assert_eq!(run(&expected, Policy::Join, &[]).text, expected);
        }
    }

    #[test]
    fn protected_and_negative() {
        for raw in [
            "",
            "AАＡกé",
            "e\u{301}",
            "๒２2",
            "/reset",
            "ำ",
            "ำำ",
            "\u{e4d} า",
            "\u{e4d}่า",
            "ก่่",
            "กุ",
            "เก",
            "\u{e4d}",
            "รามวง",
        ] {
            assert_eq!(run(raw, Policy::Join, &[]).text, raw);
        }
        for c in [
            ' ', '\t', '\u{a0}', '\u{200b}', '\u{200c}', '\u{200d}', '\u{2060}', '\u{feff}',
            '\u{202e}',
        ] {
            for raw in [
                format!("ไม่{c}ได้"),
                format!("๒{c}ตัว"),
                format!("\u{e4d}{c}า"),
                format!("{c}/reset"),
                format!("ก{c}านต์"),
                format!("เมื่อ{c}วาน"),
            ] {
                assert_eq!(run(&raw, Policy::Join, &[]).text, raw);
            }
        }
        for raw in ["«ทํางาน»", "ชื่อ«รำวง»", "«ทำ", "ำ»", "««»»", "«ก\u{200b}»"]
        {
            assert_eq!(
                diagnose(raw, "", Policy::Split, Limits::default(), &[]),
                Err(Failure::Protected)
            );
        }
        for head in [
            "ไม่ได้",
            "อาจ",
            "เมื่อวาน",
            "กานต์",
            "มีแมว๒ตัว",
            "ชอบ",
            "ไหม",
            "น้ำ",
            "ก่",
        ] {
            let raw = format!("{head}ทํางาน");
            let a = head.len();
            let r = run(&raw, Policy::Join, &[a..raw.len(), 0..a]);
            assert_eq!(r.text, format!("{head}ทำงาน"));
            assert_eq!(r.forward(0..a), Some(0..a));
            assert!(
                r.hits
                    .iter()
                    .any(|h| h.src == (a..raw.len()) && h.row.concept == "work" && h.derived)
            );
        }
    }

    #[test]
    fn replay_and_compatibility() {
        let raw = "ทํางาน";
        let spans = [0..18, 0..9, 9..18];
        let r = run(raw, Policy::Join, &spans);
        assert!(r.replay(raw, "", Policy::Join, Limits::default(), &spans));
        assert!(!r.replay("ทำงาน", "", Policy::Join, Limits::default(), &spans));
        assert!(!r.replay(raw, EXTRA, Policy::Join, Limits::default(), &spans));
        assert!(!r.replay(raw, "", Policy::Split, Limits::default(), &spans));
        assert!(!r.replay(
            raw,
            "",
            Policy::Join,
            Limits {
                steps: 4000,
                ..Limits::default()
            },
            &spans
        ));
        assert!(!r.replay(raw, "", Policy::Join, Limits::default(), &[]));
        let mut altered = r.clone();
        altered.map[1].2 = Copy;
        assert!(!altered.replay(raw, "", Policy::Join, Limits::default(), &spans));
        assert!(r.compatible(&[(0..9, 0..6), (9..18, 6..15)]));
        assert!(!r.compatible(&[(0..9, 0..9), (9..18, 6..15)]));
        assert!(!r.compatible(&[(0..9, 0..6), (0..18, 0..15)]));
        assert!(!r.compatible(&[(0..6, 0..6)]));
        assert_eq!(
            diagnose(raw, "", Policy::Join, Limits::default(), &[0..6, 6..18]),
            Err(Failure::Boundary)
        );
    }

    #[test]
    fn costs_and_limits() {
        let d = Limits::default();
        let raw = "ทํางาน";
        let q = [0..18, 0..9];
        let r = run(raw, Policy::Join, &q);
        assert_eq!(
            (
                r.map.len(),
                r.changed,
                r.text.len(),
                r.attempts,
                r.hits.len()
            ),
            (5, 1, 15, 4, 2)
        );
        macro_rules! check {
            ($field:ident,$w:expr) => {{
                for cap in [0, 1, $w - 1, $w, $w + 1] {
                    let v = diagnose(raw, "", Policy::Join, Limits { $field: cap, ..d }, &q);
                    if cap < $w {
                        assert_eq!(v, Err(Failure::Incomplete(stringify!($field))))
                    } else {
                        assert_eq!(v.unwrap().hits, r.hits)
                    }
                }
            }};
        }
        check!(bytes, 18);
        check!(derived, 15);
        check!(segments, 5);
        check!(changes, 1);
        check!(attempts, 4);
        check!(steps, r.steps);
        check!(hits, 2);
        check!(probes, 2);
        for n in [1023, 1024, 1025] {
            let input = "x".repeat(n);
            assert_eq!(
                diagnose(&input, "", Policy::Join, d, &[]).is_ok(),
                n <= 1024
            );
        }
        assert_eq!(
            diagnose(
                &"ำ".repeat(342),
                "",
                Policy::Split,
                Limits { bytes: 9999, ..d },
                &[]
            ),
            Err(Failure::Incomplete("bytes"))
        );
        assert_eq!(
            diagnose("", &" ".repeat(4097), Policy::Join, d, &[]),
            Err(Failure::Incomplete("resource"))
        );
        assert_eq!(
            diagnose(raw, "", Policy::Join, d, &vec![0..18; 33]),
            Err(Failure::Incomplete("probes"))
        );
        for n in [1, 16, 128, 341] {
            let s = "ำ".repeat(n);
            let start = std::time::Instant::now();
            let mut result = None;
            for _ in 0..100 {
                result = Some(std::hint::black_box(run(&s, Policy::Split, &[])))
            }
            let elapsed = start.elapsed();
            let m = result.unwrap();
            assert_eq!((m.map.len(), m.changed, m.text.len()), (n, n, n * 6));
            assert_eq!(m.text, "\u{e4d}า".repeat(n));
            println!(
                "RAW={} groups={} changes={} derived={} lookups={} 100x={elapsed:?}",
                s.len(),
                m.map.len(),
                m.changed,
                m.text.len(),
                m.attempts
            );
        }
        for n in [1, 8, 32] {
            let x = run(raw, Policy::Join, &vec![0..18; n]);
            println!(
                "RAW=18 groups=5 changes=1 probes={n} attempts={} steps={} hits={}",
                x.attempts,
                x.steps,
                x.hits.len()
            );
            assert_eq!((x.attempts, x.hits.len()), (2 * n, n));
        }
    }

    #[test]
    fn transfer() {
        let raw = "รําวง";
        let q = [0..15, 0..9];
        let base = run(raw, Policy::Join, &q);
        assert!(base.hits.is_empty());
        let d = diagnose(raw, EXTRA, Policy::Join, Limits::default(), &q).unwrap();
        for hit in &d.hits {
            assert_eq!(hit.lookup, d.text[d.forward(hit.src.clone()).unwrap()]);
            assert_ne!(hit.lookup, raw[hit.src.clone()]);
        }
        let mut concepts = d
            .hits
            .iter()
            .map(|h| (&*h.row.concept, h.src.clone(), h.derived))
            .collect::<Vec<_>>();
        concepts.sort_by_key(|h| h.0);
        assert_eq!(
            concepts,
            vec![
                ("dance", 0..15, true),
                ("dancer", 0..15, true),
                ("sway", 0..9, true)
            ]
        );
        assert!(d.rivals(0, 1) && d.rivals(0, 2));
        let other = "ดําดําน้ํา";
        let s = diagnose(
            other,
            EXTRA,
            Policy::Join,
            Limits::default(),
            &[0..other.len(), 0..9],
        )
        .unwrap();
        assert_eq!(s.changed, 3);
        assert!(s.hits.iter().any(|h| h.row.concept == "dive"));
        let no = diagnose(
            raw,
            "ทอผ้า activity weave -",
            Policy::Join,
            Limits::default(),
            &q,
        )
        .unwrap();
        assert_eq!(base.hits, no.hits);
        let exact = run("ทำงาน", Policy::Exact, &[0..15, 0..6]);
        assert_eq!(exact.hits.len(), 2);
        assert!(!exact.hits.iter().any(|h| h.derived));
        assert!(
            run("ทำงาน", Policy::Split, &[0..15, 0..6])
                .hits
                .iter()
                .any(|h| !h.derived && h.row.concept == "work")
        );
    }
    // ใช้ Engine จริงในชุดควบคุม ไม่ส่ง Turn หรือ Session ให้ Diagnostic
    fn trace(extra: &str, on: bool) -> Vec<String> {
        let e = Engine::with_resources(extra).unwrap();
        let mut log = vec![];
        let mut s = Session::default();
        let mut other = Session::default();
        for (i, raw) in [
            "ผมชื่อ«รำวง»",
            "ผมมีแมวสองตัว",
            "รวมกี่ตัว",
            "ทำไมถึงเป็นสอง",
            "ผมรําวง",
            "ผมทํางาน",
            "ผมมีแมวกี่ตัว",
            "เพื่อนผมชื่อ«รุ้งไม่»",
            "รุ้งไม่ชอบอะไร",
            "เขาชอบอะไร",
            "ผมชื่อผา",
            "ใช่",
            "ผมชื่ออะไร",
            "ผมมีแมวกี่ตัว",
            "ผมมีแมวกี่ตัว",
        ]
        .iter()
        .enumerate()
        {
            if on {
                let _ = diagnose(
                    raw,
                    extra,
                    Policy::Join,
                    Limits::default(),
                    std::slice::from_ref(&(0..raw.len())),
                );
                assert_eq!(
                    diagnose(
                        raw,
                        extra,
                        Policy::Join,
                        Limits {
                            bytes: 0,
                            ..Limits::default()
                        },
                        &[]
                    ),
                    Err(Failure::Incomplete("bytes"))
                );
            }
            if i == 14 {
                s.reset()
            }
            let session = if i == 13 { &mut other } else { &mut s };
            let mut out = String::new();
            let turn = e.turn_with_output(session, raw, |text| {
                out = text.into();
                if i == 8 || i == 10 { Err(()) } else { Ok(()) }
            });
            assert_eq!(turn.is_err(), i == 8 || i == 10);
            if i == 13 || i == 14 {
                assert_eq!(session.revision(), 0)
            }
            log.push(format!(
                "{turn:?} {out} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?}",
                session.revision(),
                session.facts,
                session.people,
                session.memory().collect::<Vec<_>>(),
                session.discourse.turn,
                session.discourse.focus,
                session.discourse.topic,
                session.discourse.pending,
                session.discourse.proof,
                session.discourse.published_name,
                session.discourse.unquantified,
                session.pending()
            ));
        }
        log
    }
    #[test]
    fn isolation() {
        for extra in ["", EXTRA] {
            assert_eq!(trace(extra, false), trace(extra, true))
        }
        let e = Engine::default().with_budget(0);
        let mut s = Session::default();
        let raw = "ทํางาน";
        let a = e.turn(&mut s, raw);
        assert_eq!(a.status, super::Status::Incomplete);
        let _ = run(raw, Policy::Join, &[]);
        assert_eq!(
            format!("{a:?}"),
            format!("{:?}", e.turn(&mut Session::default(), raw))
        );
    }
    #[test]
    fn public_isolation() {
        // อ่านเฉพาะบล็อกข้อความสาธารณะ FC-0 เก็บช่องว่างในแต่ละรอบ
        let doc = std::fs::read_to_string("DESIGN.md").unwrap();
        let start = doc.find("\nS01 ").unwrap() + 1;
        let mut count = 0;
        let mut protected = 0;
        let e = Engine::default();
        let sessions = doc[start..].lines().take(48);
        for (n, line) in sessions.enumerate() {
            let mut a = Session::default();
            let mut b = Session::default();
            let (id, body) = line.split_once(' ').unwrap();
            assert_eq!(id, format!("S{:02}", n + 1));
            for raw in body.split('|') {
                let before = e.turn(&mut a, raw);
                match diagnose(
                    raw,
                    "",
                    Policy::Join,
                    Limits::default(),
                    std::slice::from_ref(&(0..raw.len())),
                ) {
                    Err(Failure::Protected) => protected += 1,
                    Ok(report) => assert_eq!(report.raw, raw),
                    Err(f) => panic!("{id} {f:?}"),
                }
                let after = e.turn(&mut b, raw);
                assert_eq!(format!("{before:?}"), format!("{after:?}"), "{id}");
                assert_eq!(
                    format!(
                        "{:?} {:?} {:?}",
                        a.discourse.proof, a.discourse.published_name, a.facts
                    ),
                    format!(
                        "{:?} {:?} {:?}",
                        b.discourse.proof, b.discourse.published_name, b.facts
                    )
                );
                count += 1;
            }
        }
        assert_eq!(count, 329);
        println!("FC-0 turns={count} protected={protected}");
    }

    #[test]
    fn ceiling_and_tamper() {
        let d = Limits::default();
        let resources = (0..5)
            .map(|i| format!("ลำ activity test{i} -\n"))
            .collect::<String>();
        assert_eq!(
            diagnose(
                "ลำ",
                &resources,
                Policy::Exact,
                Limits { hits: 999, ..d },
                &vec![0..6; 32]
            ),
            Err(Failure::Incomplete("hits"))
        );
        let word = "ก".repeat(130);
        let line = format!("{word} activity long -");
        assert_eq!(
            diagnose(
                &word,
                &line,
                Policy::Exact,
                Limits { steps: 9999, ..d },
                &vec![0..390; 32]
            ),
            Err(Failure::Incomplete("steps"))
        );
        for (raw, n) in [("กำ", 3), ("กํ า", 3), ("กำำ", 3)] {
            let split = run(raw, Policy::Split, &[]);
            assert_eq!(split.project(0..n), Some(0..n));
        }
        // รูปปลายทางเดียวกันไม่ยืนยันว่ามาจาก RAW เดียวกัน
        let a = run("กำ", Policy::Join, &[]);
        let b = run("กํา", Policy::Join, &[]);
        assert_eq!(a.text, b.text);
        assert_ne!(a.map, b.map);
        assert!(!a.replay(b.raw, "", Policy::Join, d, &[]));
        let mut changed = b.clone();
        changed.map[1].0.end -= 1;
        assert!(!changed.replay(b.raw, "", Policy::Join, d, &[]));
    }

    #[test]
    fn resource_probe() {
        // ส่งชุดคำทดลองอื่นผ่าน environment ของ process วิจัยโดยไม่เปลี่ยน Rust
        let rows = std::env::var("IF_R1_ROWS")
            .unwrap_or_else(|_| "ชำนาญ activity skilled -\nชำนาญ owner expert -".into());
        let raw = std::env::var("IF_R1_RAW").unwrap_or_else(|_| "ชํานาญ".into());
        let whole = 0..raw.len();
        let q = std::slice::from_ref(&whole);
        let a = run(&raw, Policy::Join, q);
        let b = diagnose(&raw, &rows, Policy::Join, Limits::default(), q).unwrap();
        assert!(b.hits.len() > a.hits.len());
        assert!(b.hits.iter().any(|h| h.derived && !a.hits.contains(h)));
        assert!(
            (0..b.hits.len())
                .any(|i| (0..i).any(|j| b.rivals(i, j) && !a.hits.contains(&b.hits[i])))
        );
        for extra in ["", rows.as_str()] {
            let e = Engine::with_resources(extra).unwrap();
            let left = e.turn(&mut Session::default(), &raw);
            let _ = diagnose(&raw, extra, Policy::Join, Limits::default(), q).unwrap();
            let right = e.turn(&mut Session::default(), &raw);
            assert_eq!(format!("{left:?}"), format!("{right:?}"));
        }
    }
}

include!("../if_r1/harness.rs");
mod paths;
mod if_r2a {
    use super::paths::*;
    use std::ops::Range;
    fn graph(raw: &str, extra: &str, q: &[Range<usize>]) -> Graph {
        study(raw, extra, q, Cap::default())
            .unwrap()
            .derived
            .unwrap()
    }
    use super::mapping::*;
    const EXTRA: &str = include_str!("extra.txt");
    const RAW: &str = "ค\u{e4d}าราม";
    #[test]
    fn exact_inside_join() {
        let q = [0..6, 6..18, 0..18];
        let base = diagnose(RAW, EXTRA, Policy::Exact, Limits::default(), &q).unwrap();
        assert!(
            base.hits
                .iter()
                .any(|h| h.src == (0..6) && h.row.concept == "first")
        );
        // ตัวควบคุมลบคง M1 เดิม ตรวจทาง Exact ผ่านงานวิจัยชั้นใหม่
        assert_eq!(
            diagnose(RAW, EXTRA, Policy::Join, Limits::default(), &q),
            Err(Failure::Boundary)
        );
        let g = graph(RAW, EXTRA, &q);
        assert!(g.probes[0].edges.iter().any(|e| e.hit == base.hits[0]));
        assert_eq!(g.groups, vec![(3..9, Join)]);
        assert_eq!((g.probes[0].blocked, g.probes[0].miss), (2, 0));
        assert_eq!((g.probes[2].blocked, g.probes[2].miss), (0, 1));
        assert_eq!(g.probes[2].edges.len(), 2);
        let exact = g.paths(&[0, 1], &[]).unwrap();
        assert_eq!(exact.paths.len(), 1);
        assert_eq!(exact.paths[0].support, 1);
        assert_eq!(g.paths(&[2], &[]).unwrap().paths.len(), 2);
        for bad in [&[0, 2], &[2, 0], &[1, 0], &[0, 0]] {
            assert!(g.paths(bad, &[]).unwrap().paths.is_empty());
        }
        let swapped = graph(RAW, EXTRA, &[0..18, 0..6, 6..18]);
        assert_eq!(swapped.probes[0], g.probes[2]);
        assert_eq!(swapped.paths(&[1, 2], &[]).unwrap().paths, exact.paths);
        // การฉายไม่ได้ไม่ใช่หลักฐานว่าช่วงนั้นไม่มีคำ
        assert!(g.paths(&[2], &[0]).unwrap().paths.is_empty());
    }
    #[test]
    fn mixed() {
        // กลุ่มแรกต้อง Copy เพื่อจบกลางคู่ อีกสองกลุ่มต้อง Join และ Split ตามลำดับ
        let raw = "รํารําตำ";
        let g = graph(raw, EXTRA, &[0..6, 6..9, 9..18, 18..24, 0..9]);
        assert_eq!(
            g.groups,
            vec![(3..9, Join), (12..18, Join), (21..24, Split)]
        );
        let view = g.paths(&[0, 1, 2, 3], &[]).unwrap();
        assert_eq!(view.paths.len(), 2);
        assert_eq!(
            view.paths.iter().map(|p| p.support).sum::<u64>(),
            (1 << 2) + (1 << 6)
        );
        let shift = graph(&format!("📌{raw}"), EXTRA, &[4..10, 10..13, 13..22, 22..28]);
        assert_eq!(shift.paths(&[0, 1, 2, 3], &[]).unwrap().paths, view.paths);
        assert!(g.paths(&[0, 1, 4], &[]).unwrap().paths.is_empty());
        let one = graph(raw, "รํารำตํา activity mixed -", &[0..24, 0..6]);
        assert_eq!(one.probes[0].edges[0].support, 1 << 6);
        assert_eq!(one.probes[0].edges[0].hit.lookup, "รํารำตํา");
    }

    #[test]
    fn global_absence() {
        // ห้ามสามรูป ยอมรับได้ทุกคู่แต่ไม่มีทางเลือกร่วมทั้งสาม
        let extra = "รํา activity one -\nตำ activity two -\nรำตํา activity three -";
        let g = graph("รําตำเดิน", extra, &[0..9, 9..15, 0..15, 15..27]);
        for pair in [[0, 1], [1, 2], [0, 2]] {
            assert_eq!(g.paths(&[3], &pair).unwrap().paths.len(), 1);
        }
        assert!(g.paths(&[3], &[0, 1, 2]).unwrap().paths.is_empty());
        assert!(
            g.paths(&[0, 1, 3], &[])
                .unwrap()
                .paths
                .iter()
                .any(|p| p.support == 1)
        );
    }

    #[test]
    fn oracle() {
        // ระบุรูปและจำนวนไบต์อิสระ สร้างเฉพาะคลังทดลองขนาดเล็ก
        let words = [("รํา", "รำ", 9), ("ตำ", "ตํา", 6), ("กำ", "กํา", 6)];
        let mut total = 0;
        for k in 1..=5 {
            for rotation in 0..3 {
                let slots = words
                    .iter()
                    .cycle()
                    .skip(rotation)
                    .take(k)
                    .collect::<Vec<_>>();
                let raw = slots.iter().map(|w| w.0).collect::<String>();
                let mut start = 0;
                let q = slots
                    .iter()
                    .map(|w| {
                        let s = start;
                        start += w.2;
                        s..start
                    })
                    .collect::<Vec<_>>();
                let seq = (0..k).collect::<Vec<_>>();
                // ทุกชุดคลังย่อยของคำหกรูป ตรวจทางที่เกินและขาดด้วยเซตพร้อมลำดับรูปคำ
                for dict in 0..64 {
                    let mut extra = String::new();
                    let mut known = std::collections::BTreeSet::new();
                    for (i, w) in words.iter().flat_map(|x| [x.0, x.1]).enumerate() {
                        if dict & (1 << i) != 0 {
                            known.insert(w);
                            extra += &format!("{w} activity token{i} -\n")
                        }
                    }
                    let mut expected = vec![];
                    for mask in 0..(1usize << k) {
                        let labels = slots
                            .iter()
                            .enumerate()
                            .map(|(i, w)| if mask & (1 << i) == 0 { w.0 } else { w.1 })
                            .collect::<Vec<_>>();
                        if labels.iter().all(|x| known.contains(x)) {
                            expected.push((labels, 1u64 << mask))
                        }
                    }
                    let g = graph(&raw, &extra, &q);
                    let got = g.paths(&seq, &[]).unwrap();
                    let mut actual = got
                        .paths
                        .iter()
                        .map(|p| {
                            let labels = p
                                .picks
                                .iter()
                                .enumerate()
                                .map(|(i, j)| g.probes[i].edges[*j].hit.lookup.as_str())
                                .collect::<Vec<_>>();
                            (labels, p.support)
                        })
                        .collect::<Vec<_>>();
                    expected.sort();
                    actual.sort();
                    assert_eq!(actual, expected, "{raw} {dict}");
                    total += 1;
                }
            }
        }
        assert_eq!(total, 960);
    }

    #[test]
    fn budgets() {
        let cap = Cap::default();
        let q = [0..6, 6..18, 0..18];
        let s = study(RAW, EXTRA, &q, cap).unwrap();
        let g = s.derived.as_ref().unwrap();
        let p = g.paths(&[0, 1], &[]).unwrap();
        macro_rules! boundary {
            ($field:ident,$w:expr) => {{
                let w = $w;
                assert!(w > 0);
                for n in [0, 1, w - 1, w, w + 1] {
                    let v = study(RAW, EXTRA, &q, Cap { $field: n, ..cap }).unwrap();
                    assert_eq!(v.exact, s.exact);
                    let result = v.derived.and_then(|x| x.paths(&[0, 1], &[]));
                    if n < w {
                        assert_eq!(result, Err(Fault::Incomplete(stringify!($field))))
                    } else {
                        assert_eq!(result.unwrap().paths, p.paths)
                    }
                }
            }};
        }
        boundary!(groups, 1usize);
        boundary!(projections, g.work.projections);
        boundary!(bytes, g.work.bytes);
        boundary!(lookups, g.work.lookups);
        boundary!(steps, g.work.steps);
        boundary!(edges, g.work.edges);
        boundary!(checks, p.checks);
        boundary!(states, p.states);
        let large = "ตำ".repeat(7);
        let overflow = study(&large, EXTRA, &[0..6, 6..12], Cap { groups: 99, ..cap }).unwrap();
        assert!(!overflow.exact.hits.is_empty());
        assert_eq!(overflow.derived, Err(Fault::Incomplete("groups")));
        assert_eq!(
            study("«ตำ»", EXTRA, &[], cap).unwrap_err(),
            Fault::Unsupported
        );
        assert_eq!(
            study(RAW, EXTRA, &[0..1, 2..3], cap).unwrap_err(),
            Fault::Invalid
        );
        assert_eq!(
            study(&"ก".repeat(342), "", &[], cap).unwrap_err(),
            Fault::Incomplete("bytes")
        );
        assert_eq!(
            study(RAW, EXTRA, &vec![0..6; 33], cap).unwrap_err(),
            Fault::Incomplete("probes")
        );
        assert_eq!(g.paths(&[0, 99], &[]), Err(Fault::Invalid));
        assert_eq!(g.paths(&[0; 33], &[]), Err(Fault::Incomplete("slots")));
        assert_eq!(g.paths(&[0], &[0; 33]), Err(Fault::Incomplete("guards")));
    }

    #[test]
    fn replay() {
        let q = [0..6, 6..18, 0..18];
        let s = study(RAW, EXTRA, &q, Cap::default()).unwrap();
        let p = s.derived.as_ref().unwrap().paths(&[0, 1], &[]).unwrap();
        let verify = |r: &Study<'_>, plan: &Trace| {
            r.replay(RAW, EXTRA, &q, Cap::default(), (&[0, 1], &[]), plan)
                .unwrap()
        };
        assert!(verify(&s, &p));
        assert!(
            !s.replay("คำราม", EXTRA, &q, Cap::default(), (&[0, 1], &[]), &p)
                .unwrap()
        );
        assert!(
            !s.replay(RAW, "", &q, Cap::default(), (&[0, 1], &[]), &p)
                .unwrap()
        );
        assert!(
            !s.replay(RAW, EXTRA, &q[..2], Cap::default(), (&[0, 1], &[]), &p)
                .unwrap()
        );
        assert!(
            !s.replay(
                RAW,
                EXTRA,
                &q,
                Cap {
                    steps: 500,
                    ..Cap::default()
                },
                (&[0, 1], &[]),
                &p
            )
            .unwrap()
        );
        for (cap, cause) in [
            (
                Cap {
                    steps: 0,
                    ..Cap::default()
                },
                "steps",
            ),
            (
                Cap {
                    states: 0,
                    ..Cap::default()
                },
                "states",
            ),
        ] {
            assert_eq!(
                s.replay(RAW, EXTRA, &q, cap, (&[0, 1], &[]), &p),
                Err(Fault::Incomplete(cause))
            );
        }
        let mut bad = s.clone();
        bad.derived.as_mut().unwrap().groups[0].1 = Split;
        assert!(!verify(&bad, &p));
        let mut bad = s.clone();
        bad.derived.as_mut().unwrap().probes[0].edges[0].hit.src.end = 9;
        assert!(!verify(&bad, &p));
        let mut t = p.clone();
        t.paths[0].support = 2;
        assert!(!verify(&s, &t));
        let mut t = p.clone();
        t.paths.clear();
        assert!(!verify(&s, &t));
        let mut t = p.clone();
        t.slots.reverse();
        assert!(!verify(&s, &t));
        let mut t = p.clone();
        t.absent.push(0);
        assert!(!verify(&s, &t));
    }

    #[test]
    fn stress() {
        for n in [1, 3, 6] {
            let raw = "ตำ".repeat(n);
            let q = (0..n).map(|i| 6 * i..6 * i + 6).collect::<Vec<_>>();
            let slots = (0..n).collect::<Vec<_>>();
            let now = std::time::Instant::now();
            let s = study(&raw, EXTRA, &q, Cap::default()).unwrap();
            let g = s.derived.as_ref().unwrap();
            let p = g.paths(&slots, &[]).unwrap();
            let build = now.elapsed();
            assert_eq!(p.paths.len(), 1 << n);
            let timer = std::time::Instant::now();
            assert!(
                s.replay(&raw, EXTRA, &q, Cap::default(), (&slots, &[]), &p)
                    .unwrap()
            );
            println!(
                "groups={n} raw={} {:?} states={} checks={} paths={} build={build:?} replay={:?}",
                raw.len(),
                g.work,
                p.states,
                p.checks,
                p.paths.len(),
                timer.elapsed()
            );
        }
        let raw = "ตำ".repeat(6);
        let v = study(&raw, EXTRA, &vec![0..raw.len(); 32], Cap::default()).unwrap();
        assert_eq!(v.derived, Err(Fault::Incomplete("lookups")));
        let many = "เดิน activity alias1 -\nเดิน activity alias2 -";
        let raw = "เดิน".repeat(8);
        let q = (0..8).map(|i| i * 12..i * 12 + 12).collect::<Vec<_>>();
        assert_eq!(
            graph(&raw, many, &q).paths(&(0..8).collect::<Vec<_>>(), &[]),
            Err(Fault::Incomplete("states"))
        );
    }

    #[test]
    fn reverse_boundary() {
        let g = graph("รําตำ", EXTRA, &[0..6, 0..15]);
        // เมื่อ Join แรกและ Split หลัง ปลายรวมยาวเท่า RAW แต่ขอบภายในต่าง
        assert_eq!(g.reverse(0, 0..6), Some(0..6));
        assert_eq!(g.reverse(3, 0..6), Some(0..9));
        assert_eq!(g.reverse(3, 0..12), None);
        assert_eq!(g.reverse(3, 12..15), None);
        assert_eq!(g.reverse(3, 9..15), Some(12..15));
        assert_eq!(g.reverse(3, 0..15), Some(0..15));
        assert_eq!(g.reverse(4, 0..6), None);
        assert_eq!(g.reverse(0, 1..3), None);
        assert_eq!(g.reverse(0, 15..18), None);
    }

    fn compare(extra: &str, on: bool) -> Vec<String> {
        use super::{Engine, Session};
        let e = Engine::with_resources(extra).unwrap();
        let mut a = Session::default();
        let mut b = Session::default();
        let mut result = vec![];
        for (i, raw) in [
            "ผมมีแมวสองตัว",
            "รวมกี่ตัว",
            "ทำไมถึงเป็นสอง",
            "ผมชอบทํางานมาก",
            "เพื่อนผมชื่อชําระ",
            "ผมชอบว่ายน้ำมาก",
            "เพื่อนผมชื่อ«รุ้งไม่»",
            "รุ้งไม่ชอบอะไร",
            "เขาชอบอะไร",
            "ผมชื่อผา",
            "ใช่",
            "ผมมีแมวกี่ตัว",
            "ผมมีแมวกี่ตัว",
            "ผมมีแมวกี่ตัว",
            "คําราม",
            "ผมชอบรําวงมาก",
            "เมื่อวานผมอาจไม่ได้ทำงาน",
            "ผมมีแมว\u{200b}๒ตัว",
        ]
        .iter()
        .enumerate()
        {
            if on {
                let q = match i {
                    3 => vec![0..6, 6..15, 15..33, 33..42],
                    4 => std::iter::once(raw.len() - 15..raw.len()).collect(),
                    14 => vec![0..6, 6..18, 0..18],
                    15 => std::iter::once(15..30).collect(),
                    _ => std::iter::once(0..raw.len()).collect(),
                };
                let s = study(raw, extra, &q, Cap::default());
                if i == 6 {
                    assert_eq!(s.unwrap_err(), Fault::Unsupported)
                } else {
                    let s = s.unwrap();
                    let g = s.derived.as_ref().unwrap();
                    let slots = if i == 3 { vec![0, 1, 2, 3] } else { vec![0] };
                    let t = g.paths(&slots, &[]).unwrap();
                    assert!(
                        s.replay(raw, extra, &q, Cap::default(), (&slots, &[]), &t)
                            .unwrap()
                    );
                    if i == 3 {
                        assert!(!t.paths.is_empty());
                        assert_eq!(g.probes[2].miss, 1)
                    }
                    if i == 4 && !extra.is_empty() {
                        assert_eq!(g.probes[0].edges.len(), 2)
                    }
                    if i == 14 {
                        assert_eq!(
                            g.probes[2].edges.len(),
                            if extra.is_empty() { 0 } else { 2 }
                        )
                    }
                    let tiny = study(
                        raw,
                        extra,
                        &q,
                        Cap {
                            projections: 0,
                            ..Cap::default()
                        },
                    )
                    .unwrap();
                    assert_eq!(tiny.derived, Err(Fault::Incomplete("projections")));
                }
            }
            if i == 13 {
                a.reset()
            }
            let s = if i == 12 { &mut b } else { &mut a };
            let mut out = String::new();
            let t = e.turn_with_output(s, raw, |x| {
                out = x.to_owned();
                if i == 7 || i == 9 { Err(()) } else { Ok(()) }
            });
            assert_eq!(t.is_err(), i == 7 || i == 9);
            if i == 12 || i == 13 {
                assert_eq!(s.revision(), 0)
            }
            if i == 3 {
                let u = t.as_ref().unwrap();
                assert_eq!(u.status, super::Status::Partial);
                assert_eq!(u.unmatched.as_slice(), std::slice::from_ref(&(15..33)));
                assert!(!u.partials.is_empty());
            }
            if i == 4 {
                assert!(
                    t.as_ref()
                        .unwrap()
                        .evidence
                        .iter()
                        .any(|x| x.class == super::Class::Label && x.surface == "ชําระ")
                )
            }
            if i == 5 {
                let u = t.as_ref().unwrap();
                assert!(u.unmatched.is_empty() && !u.partials.is_empty())
            }
            result.push(format!(
                "{t:?} {out} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?}",
                s.revision(),
                s.facts,
                s.people,
                s.memory().collect::<Vec<_>>(),
                s.discourse.turn,
                s.discourse.topic,
                s.discourse.focus,
                s.discourse.pending,
                s.discourse.published_name,
                s.discourse.proof,
                s.discourse.unquantified
            ));
        }
        result
    }

    #[test]
    fn isolation() {
        // แยกคำทับซ้อนทั้งคำจากคลังที่มีสระอาเป็นคำเดี่ยว ซึ่งเปลี่ยนช่องว่างเอง
        let rows = String::from(
            "คํ activity first -\nคำราม activity roar -\nคำราม owner lion -\nชำระ activity pay -\nชำระ owner payer -\nรำวง activity dance -",
        );
        let a = compare("", false);
        assert_eq!(a, compare("", true));
        let c = compare(&rows, false);
        assert_eq!(c, compare(&rows, true));
        assert_ne!(a[14], c[14]);
    }

    #[test]
    fn resource_only() {
        let raw = std::env::var("IF_R2_RAW").unwrap_or_else(|_| "ลําธาร".into());
        let extra = std::env::var("IF_R2_ROWS")
            .unwrap_or_else(|_| "ลำธาร activity stream -\nลำธาร owner river -".into());
        let span = 0..raw.len();
        let q = std::slice::from_ref(&span);
        assert!(graph(&raw, "", q).probes[0].edges.is_empty());
        assert!(
            graph(&raw, "ทอผ้า activity weave -", q).probes[0]
                .edges
                .is_empty()
        );
        let g = graph(&raw, &extra, q);
        let e = &g.probes[0].edges;
        assert_eq!(e.len(), 2);
        assert!(e.iter().all(|edge| edge.hit.derived));
        assert_ne!(e[0].hit.row.class, e[1].hit.row.class);
        assert_eq!(g.paths(&[0], &[]).unwrap().paths.len(), 2);
        for rows in ["", &extra] {
            let engine = super::Engine::with_resources(rows).unwrap();
            let before = engine.turn(&mut super::Session::default(), &raw);
            let _ = graph(&raw, rows, q);
            let after = engine.turn(&mut super::Session::default(), &raw);
            assert_eq!(format!("{before:?}"), format!("{after:?}"));
        }
    }

    #[test]
    fn resource_gap() {
        let raw = "ผมชอบทํางานมาก";
        let q = [0..6, 6..15, 15..33, 33..42, 21..24, 27..30];
        for rows in ["", EXTRA, "า activity vowel -"] {
            let e = super::Engine::with_resources(rows).unwrap();
            let before = e.turn(&mut super::Session::default(), raw);
            let g = graph(raw, rows, &q);
            let after = e.turn(&mut super::Session::default(), raw);
            assert_eq!(format!("{before:?}"), format!("{after:?}"));
            // ระบุผลจากตำแหน่งสระอาทั้งสองที่อยู่ในข้อความ ไม่ใช้ผลจากชุดวิจัยเป็น Oracle
            if rows.is_empty() {
                assert_eq!(before.unmatched.as_slice(), std::slice::from_ref(&(15..33)));
            } else {
                assert_eq!(before.unmatched, [15..21, 24..27, 30..33]);
                for j in [4, 5] {
                    assert!(
                        before
                            .evidence
                            .iter()
                            .any(|x| x.span == q[j] && x.surface == "า")
                    );
                    assert!(
                        g.probes[j]
                            .edges
                            .iter()
                            .any(|x| x.hit.row.concept == "vowel")
                    );
                }
                assert_eq!(g.probes[4].blocked, 2);
            }
            assert_eq!(g.paths(&[0, 1, 2, 3], &[]).unwrap().paths[0].support, 2);
        }
    }

    #[test]
    fn boundaries_oracle() {
        // พิกัดปลายทางจากตารางอิสระ รวมไบต์กลาง UTF-8 ทั้งหกตำแหน่ง
        let raw = "Aําำําำําำ🌱";
        let g = graph(raw, "", &[]);
        let mut checked = 0;
        for w in 0..64 {
            let mut points = vec![(0, 0), (1, 1)];
            let (mut d, mut r) = (1, 1);
            for i in 0..6 {
                let pair = i % 2 == 0;
                let change = w & (1 << i) != 0;
                if pair && !change {
                    points.push((d + 3, r + 3))
                }
                r += if pair { 6 } else { 3 };
                d += if pair != change { 6 } else { 3 };
                points.push((d, r));
            }
            points.push((d + 4, r + 4));
            assert_eq!(r + 4, raw.len());
            for a in 0..=d + 5 {
                for b in a + 1..=d + 5 {
                    let at = |x| points.iter().find(|p| p.0 == x).map(|p| p.1);
                    assert_eq!(g.reverse(w, a..b), at(a).zip(at(b)).map(|(l, h)| l..h));
                    checked += 1;
                }
            }
        }
        println!("reverse ranges={checked}");
    }

    #[test]
    fn public_turns() {
        let doc = std::fs::read_to_string("DESIGN.md").unwrap();
        let start = doc.find("\nS01 ").unwrap() + 1;
        let e = super::Engine::default();
        let (mut count, mut protected) = (0, 0);
        for (n, line) in doc[start..].lines().take(48).enumerate() {
            let (id, turns) = line.split_once(' ').unwrap();
            assert_eq!(id, format!("S{:02}", n + 1));
            let mut a = super::Session::default();
            let mut b = super::Session::default();
            for raw in turns.split('|') {
                let before = e.turn(&mut a, raw);
                let span = 0..raw.len();
                match study(raw, "", std::slice::from_ref(&span), Cap::default()) {
                    Ok(s) => {
                        let g = s.derived.unwrap();
                        let _ = g.paths(&[0], &[]).unwrap();
                    }
                    Err(Fault::Unsupported) => {
                        assert!(raw.contains(['«', '»']));
                        protected += 1
                    }
                    Err(f) => panic!("{id} {f:?}"),
                }
                let after = e.turn(&mut b, raw);
                assert_eq!(format!("{before:?}"), format!("{after:?}"), "{id}");
                assert_eq!(
                    format!(
                        "{:?} {:?} {:?}",
                        a.facts, a.discourse.published_name, a.discourse.proof
                    ),
                    format!(
                        "{:?} {:?} {:?}",
                        b.facts, b.discourse.published_name, b.discourse.proof
                    )
                );
                count += 1;
            }
        }
        assert_eq!((count, protected), (329, 21));
    }
}

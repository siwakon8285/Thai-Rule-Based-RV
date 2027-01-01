//! ตรวจเฉพาะ resolve ครั้งแรกของหนึ่ง Turn ไม่รวมการทวนสิทธิ์ภายหลัง
use super::*;
use std::cell::{Cell, RefCell};

const MAX: usize = 1024;

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub(super) enum Event {
    // หลัง trim ใช้ลำดับการเยี่ยม ความลึก และขอบท้ายเพื่อแยกทางที่มาบรรจบกัน
    Visit {
        partial: bool,
        offset: usize,
        start: usize,
        depth: usize,
        last_edge: Option<usize>,
    },
    Walk(bool),
    Drained(bool),
    Dead(usize),
    Edges {
        partial: bool,
        start: usize,
        first: usize,
        end: usize,
    },
    Gap(usize, usize),
    Gate(&'static str, bool),
    Enter(bool, [usize; 3]),
    Leave(Result<(), &'static str>, [usize; 3]),
    End(Result<(), &'static str>),
}
use Event::*;

#[derive(Debug, PartialEq, Eq)]
struct Trace {
    events: Vec<Event>,
    limit: usize,
    truncated: bool,
}

impl Trace {
    // ใช้ตรวจการไม่มีเหตุการณ์ได้เฉพาะเมื่อจบทั้งการเก็บและงานที่ครอบไว้
    fn complete(&self) -> Option<&[Event]> {
        self.observed()
            .filter(|events| matches!(events.last(), Some(End(Ok(())))))
    }

    // ครบเฉพาะขอบเขต O1 ไม่บอกว่า Runtime ค้นสำเร็จ
    fn observed(&self) -> Option<&[Event]> {
        (!self.truncated && matches!(self.events.last(), Some(End(_)))).then_some(&self.events)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Closed,
    Armed,
    Active,
}

thread_local! {
    static PHASE: Cell<Phase> = const { Cell::new(Phase::Closed) };
    static SLOT: RefCell<Option<Trace>> = const { RefCell::new(None) };
}

pub(crate) struct AnalysisScope(Phase);

impl Drop for AnalysisScope {
    fn drop(&mut self) {
        PHASE.set(self.0);
    }
}

// จอง analyze แรกแม้ไม่ถึง resolve พักสิทธิ์ของรอบนอกระหว่าง analyze ซ้อน
pub(crate) fn enter_analysis() -> AnalysisScope {
    let previous = PHASE.replace(Phase::Closed);
    if previous == Phase::Armed {
        PHASE.set(Phase::Active);
        AnalysisScope(Phase::Closed)
    } else {
        AnalysisScope(previous)
    }
}

pub(super) fn counts(t: &Turn) -> [usize; 3] {
    [t.candidates.len(), t.issues.len(), t.partials.len()]
}

// ไม่สร้างเหตุการณ์หลังหมดงบหรือหลังจบ resolve แรก
pub(super) fn record(event: impl FnOnce() -> Event) {
    if PHASE.get() != Phase::Active {
        return;
    }
    SLOT.with_borrow_mut(|slot| {
        let Some(trace) = slot else { return };
        if trace.truncated || matches!(trace.events.last(), Some(End(_))) {
            return;
        }
        if trace.events.len() == trace.limit {
            trace.truncated = true;
        } else {
            trace.events.push(event());
        }
    });
}

fn capture<T>(limit: usize, run: impl FnOnce() -> T) -> (T, Trace) {
    struct Clear;
    impl Drop for Clear {
        fn drop(&mut self) {
            PHASE.set(Phase::Closed);
            SLOT.take();
        }
    }
    let limit = limit.min(MAX);
    SLOT.with_borrow_mut(|slot| {
        assert!(slot.is_none(), "ห้ามเปิด capture ซ้อน");
        *slot = Some(Trace {
            events: Vec::with_capacity(limit),
            limit,
            truncated: false,
        });
    });
    PHASE.set(Phase::Armed);
    let _clear = Clear;
    let value = run();
    (value, SLOT.take().unwrap())
}

fn single(e: &Engine, raw: &str, limit: usize) -> (Turn, Trace) {
    let off = e.turn(&mut Session::default(), raw);
    let (on, trace) = capture(limit, || e.turn(&mut Session::default(), raw));
    assert_eq!(format!("{off:?}"), format!("{on:?}"));
    (on, trace)
}

#[test]
fn fixed_raw() {
    // กำหนดช่วงจากจำนวนไบต์และคลังเองก่อนดูเหตุการณ์
    for (prefix, word, op, start) in [("ผมชอบ", "XYZ", 6..15, 15), ("ผม ชอบ ", "QWERT", 7..16, 17)]
    {
        let raw = format!("{prefix}{word}");
        let end = start + word.len();
        let mut traces = vec![];
        for (row, class) in [
            ("", None),
            ("ZZZ object tea drink", None),
            ("negation not -", Some(Class::Negation)),
            ("object tea drink", Some(Class::Object)),
        ] {
            let extra = if class.is_some() {
                format!("{word} {row}")
            } else {
                row.into()
            };
            let (t, trace) = single(&Engine::with_resources(&extra).unwrap(), &raw, MAX);
            let mut expected = vec![(0..6, Class::Owner), (op.clone(), Class::Operator)];
            if let Some(c) = class {
                expected.push((start..end, c))
            }
            assert_eq!(
                t.evidence
                    .iter()
                    .map(|e| (e.span.clone(), e.class))
                    .collect::<Vec<_>>(),
                expected
            );
            let valid = class == Some(Class::Object);
            assert_eq!(t.chosen.is_some(), valid);
            assert_eq!(t.revision_after, u64::from(valid));
            let events = trace.complete().expect("ต้องมีหลักฐานจากจุดตัดสินใจจริง");
            assert!(events.contains(&Gate("candidates", !valid)));
            assert_eq!(events.contains(&Dead(start)), class.is_none());
            assert_eq!(events.contains(&Gap(start, end)), class.is_none());
            assert_eq!(
                events.contains(&Edges {
                    partial: true,
                    start,
                    first: 2,
                    end: 3
                }),
                class == Some(Class::Negation)
            );
            assert_eq!(events.iter().any(|e| matches!(e, Enter(true, _))), !valid);
            assert_eq!(
                events.iter().any(|e| matches!(e, Enter(false, _))),
                class.is_some()
            );
            if class.is_some() {
                assert!(events.windows(2).any(|pair| pair
                    == [
                        Enter(false, [0; 3]),
                        Leave(Ok(()), [usize::from(valid), 0, 0])
                    ]));
            }
            if !valid {
                assert!(
                    events
                        .windows(2)
                        .any(|pair| matches!(pair, [Enter(true, _), Leave(Ok(()), _)]))
                );
            }
            traces.push(trace);
        }
        assert_eq!(traces[0], traces[1]);
    }
}

#[test]
fn gap_oracle_and_cutoffs() {
    // สร้างลำดับจาก Owner 0..6, Operator 6..15 และช่องว่าง 15..18
    let visit = |partial, offset, depth, last_edge| Visit {
        partial,
        offset,
        start: offset,
        depth,
        last_edge,
    };
    let edges = |partial, start, first| Edges {
        partial,
        start,
        first,
        end: first + 1,
    };
    let expected = [
        Walk(false),
        visit(false, 0, 0, None),
        edges(false, 0, 0),
        visit(false, 6, 1, Some(0)),
        edges(false, 6, 1),
        visit(false, 15, 2, Some(1)),
        Dead(15),
        Drained(false),
        Gate("candidates", true),
        Gate("issues", true),
        Gate("partials", true),
        Gate("classifier.incompatible", true),
        Gate("context.unknown_person", true),
        Walk(true),
        visit(true, 0, 0, None),
        edges(true, 0, 0),
        visit(true, 6, 1, Some(0)),
        edges(true, 6, 1),
        visit(true, 15, 2, Some(1)),
        Gap(15, 18),
        visit(true, 18, 2, Some(1)),
        Enter(true, [0; 3]),
        Leave(Ok(()), [0, 0, 1]),
        Drained(true),
        End(Ok(())),
    ];
    let e = Engine::default();
    for cap in (0..=expected.len() + 1).chain([MAX, usize::MAX]) {
        let (t, tr) = single(&e, "ผมชอบXYZ", cap);
        assert_eq!(t.status, Status::Partial);
        assert_eq!(tr.events, expected[..cap.min(expected.len())]);
        assert_eq!(tr.truncated, cap < expected.len());
        assert_eq!(tr.complete().is_some(), cap >= expected.len());
        assert!(tr.events.capacity() <= MAX);
    }
    assert!(MAX * size_of::<Event>() + size_of::<Trace>() <= 65536);
}

#[test]
fn gate_and_runtime_limits() {
    let e = Engine::default();
    let (name, tr) = single(&e, "ผมชื่อดาว", MAX);
    assert_eq!(name.work.partial, 1);
    assert!(name.rules.contains(&"slot.unverified"));
    assert!(tr.complete().unwrap().ends_with(&[
        Drained(false),
        Gate("candidates", false),
        End(Ok(()))
    ]));
    for (engine, reason) in [
        (e.clone().with_budget(2), "limit.search"),
        (e.clone().with_work_limits(0, 256, 2048), "limit.partial"),
        (e.clone().with_work_limits(4, 256, 2048), "limit.partial"),
    ] {
        let (t, trace) = single(&engine, "ผมชอบXYZ", MAX);
        assert_eq!(t.status, Status::Incomplete);
        assert!(t.chosen.is_none());
        assert_eq!(t.revision_after, 0);
        let events = trace.observed().unwrap();
        assert!(trace.complete().is_none());
        assert_eq!(events.last(), Some(&End(Err(reason))));
        if reason == "limit.search" {
            assert!(!events.iter().any(|e| matches!(e, Gate(..))));
        } else if t.work.partial == 4 {
            assert!(events.ends_with(&[
                Enter(true, [0; 3]),
                Leave(Err(reason), [0; 3]),
                End(Err(reason))
            ]));
        } else {
            assert!(events.ends_with(&[Walk(true), End(Err(reason))]));
        }
        let (_, cut) = single(&engine, "ผมชอบXYZ", 1);
        assert!(cut.truncated && cut.observed().is_none());
    }
    let (_, before) = single(&e.with_lexical_limits(0, 0), "ผมชอบXYZ", MAX);
    assert!(before.events.is_empty() && before.observed().is_none());
}

#[test]
fn two_edges_one_offset() {
    // สองทางจบที่ไบต์เดียวกัน ต้องเห็นการเดินตามลำดับจริงทั้งคู่
    let e = Engine::with_resources("XYZ object tea drink\nXYZ negation not -").unwrap();
    let (turn, tr) = single(&e, "ผมชอบXYZ", MAX);
    assert_eq!(turn.evidence.len(), 4);
    let events = tr.complete().unwrap();
    assert!(events.contains(&Edges {
        partial: false,
        start: 15,
        first: 2,
        end: 4
    }));
    let ends = events
        .iter()
        .filter_map(|ev| match ev {
            Visit {
                partial: false,
                start: 18,
                depth: 3,
                last_edge,
                ..
            } => *last_edge,
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(ends, [2, 3]);
    assert_eq!(
        events
            .iter()
            .filter(|ev| matches!(ev, Enter(false, _)))
            .count(),
        2
    );
    assert!(!events.contains(&Walk(true)));
}

#[test]
fn short_circuit() {
    let engine = Engine::default();
    let names = [
        "candidates",
        "issues",
        "partials",
        "classifier.incompatible",
        "context.unknown_person",
    ];
    for (stop, raw) in [
        "ผมชอบชา",
        "เขาชอบอะไร",
        "ผมให้แมว",
        "ผมมีแมว3เล่ม",
        "«ยุพา»ชอบอะไร",
    ]
    .into_iter()
    .enumerate()
    {
        let (_, trace) = single(&engine, raw, MAX);
        let events = trace.complete().unwrap();
        let expected = names[..=stop]
            .iter()
            .enumerate()
            .map(|(i, n)| Gate(n, i != stop))
            .collect::<Vec<_>>();
        assert_eq!(
            events
                .iter()
                .copied()
                .filter(|e| matches!(e, Gate(..)))
                .collect::<Vec<_>>(),
            expected,
            "{raw}"
        );
        assert!(!events.contains(&Walk(true)));
    }
}

fn state(s: &Session) -> String {
    let d = &s.discourse;
    format!(
        "{:?}",
        (
            s.revision,
            &s.facts,
            &s.people,
            d.turn,
            &d.topic,
            &d.focus,
            &d.pending,
            &d.proof,
            &d.published_name,
            &d.unquantified
        )
    )
}

fn sequence(rows: &str, cap: Option<usize>) -> Vec<String> {
    let engine = Engine::with_resources(rows).unwrap();
    let mut a = Session::default();
    let mut b = Session::default();
    let mut result = Vec::new();
    for (i, raw) in [
        "ผมชอบXYZ",
        "ผมมีแมวสองตัว",
        "ผมมีหมาสามตัว",
        "ผมมีสัตว์รวมกี่ตัว",
        "ทำไมถึงเป็นห้า",
        "ผมมีแมวกี่ตัว",
        "เพื่อนผมชื่อ«นภาไม่»",
        "«นภาไม่»ชอบชา",
        "นภาไม่ชอบอะไร",
        "เขาชอบอะไร",
        "ผมชื่อดาว",
        "ใช่",
        "ผมมีแมวกี่ตัว",
        "ผมมีแมวสองตัว",
        "ผมมีแมวกี่ตัว",
    ]
    .into_iter()
    .enumerate()
    {
        if i == 12 {
            a.reset();
        }
        let s = if i == 5 { &mut b } else { &mut a };
        let mut output = String::new();
        let mut run = || {
            engine.turn_with_output(s, raw, |text| {
                output.push_str(text);
                if matches!(i, 10 | 13) {
                    Err(())
                } else {
                    Ok(())
                }
            })
        };
        let turn = if let Some(limit) = cap {
            let (turn, tr) = capture(limit, &mut run);
            if limit == MAX {
                assert!(tr.complete().is_some(), "{raw}");
            } else {
                assert!(tr.truncated && tr.observed().is_none())
            }
            turn
        } else {
            run()
        };
        assert_eq!(turn.is_err(), matches!(i, 10 | 13));
        if i == 3 {
            assert!(s.discourse.proof.is_some())
        }
        if matches!(i, 5 | 12) {
            assert_eq!(s.revision, 0)
        }
        if i == 10 {
            assert!(s.discourse.pending.is_none() && s.discourse.published_name.is_none())
        }
        if i == 13 {
            assert_eq!(s.revision, 1)
        }
        result.push(format!("{turn:?} {output} {} {}", state(&a), state(&b)));
    }
    result
}

#[test]
fn transfer_and_delivery() {
    let mut baseline = None;
    for rows in ["", "XYZ object tea drink"] {
        let off = sequence(rows, None);
        for cap in [0, 1, MAX] {
            assert_eq!(off, sequence(rows, Some(cap)));
        }
        if let Some(previous) = baseline {
            assert_ne!(off, previous)
        }
        baseline = Some(off);
    }
}

#[test]
fn public_replay() {
    let doc = std::fs::read_to_string("DESIGN.md").unwrap();
    let start = doc.find("\nS01 ").unwrap() + 1;
    let engine = Engine::default();
    let (mut count, mut peak, mut total) = (0, 0, 0);
    for (n, line) in doc[start..].lines().take(48).enumerate() {
        let (id, turns) = line.split_once(' ').unwrap();
        assert_eq!(id, format!("S{:02}", n + 1));
        let mut a = Session::default();
        let mut b = Session::default();
        let mut c = Session::default();
        for raw in turns.split('|') {
            let off = engine.turn(&mut a, raw);
            let (on, trace) = capture(MAX, || engine.turn(&mut b, raw));
            let (again, replay) = capture(MAX, || engine.turn(&mut c, raw));
            assert_eq!(format!("{off:?}"), format!("{on:?}"), "{id}");
            assert_eq!(format!("{on:?}"), format!("{again:?}"), "{id}");
            assert_eq!(state(&a), state(&b));
            assert_eq!(state(&b), state(&c));
            assert_eq!(trace, replay);
            assert!(trace.complete().is_some(), "{id} {raw}");
            let len = trace.events.len();
            peak = peak.max(len);
            total += len;
            count += 1;
        }
    }
    assert_eq!(count, 329);
    eprintln!(
        "ขนาดเหตุการณ์ {} ส่วนควบคุม {} สูงสุด {peak} รวม {total}",
        size_of::<Event>(),
        size_of::<Trace>()
    );
}

#[test]
fn internal_gap() {
    // ตรึงขอบซ้ายและขวา เปลี่ยนเฉพาะคำกลางสามไบต์
    for word in ["XYZ", "ฌ"] {
        let raw = format!("ผม{word}ชา");
        for (row, class) in [
            ("", None),
            ("ZZZ object tea drink", None),
            ("negation not -", Some(Class::Negation)),
            ("operator prefer -", Some(Class::Operator)),
        ] {
            let rows = if class.is_some() {
                format!("{word} {row}")
            } else {
                row.to_owned()
            };
            let (t, trace) = single(&Engine::with_resources(&rows).unwrap(), &raw, MAX);
            let mut edges = vec![(0..6, Class::Owner)];
            if let Some(c) = class {
                edges.push((6..9, c));
            }
            edges.push((9..15, Class::Object));
            assert_eq!(
                t.evidence
                    .iter()
                    .map(|e| (e.span.clone(), e.class))
                    .collect::<Vec<_>>(),
                edges
            );
            let events = trace.complete().unwrap();
            eprintln!("{raw} {class:?} {events:?}");
            assert_eq!(events.contains(&Gap(6, 9)), class.is_none());
            assert_eq!(t.chosen.is_some(), class == Some(Class::Operator));
            if class == Some(Class::Negation) {
                assert!(events.contains(&Edges {
                    partial: true,
                    start: 6,
                    first: 1,
                    end: 2
                }));
                assert!(events.contains(&Visit {
                    partial: true,
                    offset: 9,
                    start: 9,
                    depth: 2,
                    last_edge: Some(1)
                }));
            }
        }
    }
}

#[test]
fn observation_ceiling() {
    // แปดตำแหน่ง ตำแหน่งละสองขอบ ลำพัง Full มี 511 จุดเยี่ยมและ 256 ทางถึงท้าย
    let engine = Engine::with_resources("X object tea drink\nX negation not -").unwrap();
    let (turn, tr) = single(&engine, "XXXXXXXX", usize::MAX);
    assert_eq!(turn.evidence.len(), 16);
    assert_eq!(turn.steps, 511);
    assert_eq!(tr.events.len(), MAX);
    assert!(tr.truncated && tr.complete().is_none());
    assert_ne!(turn.status, Status::Incomplete);
}

#[test]
fn qa01_callback_ownership() {
    let normal = Engine::default();
    let early = normal.clone().with_lexical_limits(0, 0);
    let (_, expected) = single(&normal, "ผมชอบชา", MAX);
    let (_, inner) = single(&normal, "ผมมีแมวสองตัว", MAX);
    assert_ne!(expected, inner);
    for (engine, skipped) in [(&early, true), (&normal, false)] {
        for delivery in [Err(()), Ok(())] {
            let (mut a, mut b) = (Session::default(), Session::default());
            let (result, trace) = capture(MAX, || {
                engine.turn_with_output(&mut a, "ผมชอบชา", |_| {
                    normal.turn(&mut b, "ผมมีแมวสองตัว");
                    delivery
                })
            });
            assert_eq!(result.is_ok(), delivery.is_ok());
            assert_eq!(b.revision(), 1);
            if skipped {
                assert_eq!(a.revision(), 0);
                assert!(
                    trace.events.is_empty(),
                    "outer capture must not report inner Turn: {} events, inner={}, complete={}",
                    trace.events.len(),
                    trace == inner,
                    trace.complete().is_some()
                );
                assert!(trace.observed().is_none() && trace.complete().is_none());
            } else {
                assert_eq!(trace, expected);
            }
        }
    }
}

#[test]
fn qa01_later_limit() {
    let (t, trace) = single(
        &Engine::default().with_memory_limits(0, 256),
        "ผมชื่อเดิมอะไร",
        MAX,
    );
    assert_eq!(t.status, Status::Incomplete);
    assert!(t.rules.contains(&"limit.memory"));
    assert!(trace.complete().is_some());
}

#[test]
fn qa01_rearm_same_session() {
    let e = Engine::default();
    let mut session = Session::default();
    for (engine, limit) in [(e.clone().with_lexical_limits(0, 0), MAX), (e.clone(), 0)] {
        let (_, first) = capture(limit, || {
            engine.turn(&mut session, "ผมชอบชา");
            e.turn(&mut session, "ผมมีแมวสองตัว")
        });
        assert!(first.events.is_empty() && first.observed().is_none());
        assert_eq!(first.truncated, limit == 0);
        let (_, next) = capture(MAX, || e.turn(&mut session, "ผมมีแมวกี่ตัว"));
        assert!(next.complete().is_some());
    }
}

#[test]
fn qa01_nested_analysis_and_unwind() {
    let e = Engine::default();
    let (_, expected) = single(&e, "ผมชอบชา", MAX);
    let (_, trace) = capture(MAX, || {
        let _outer = enter_analysis();
        e.turn(&mut Session::default(), "ผมมีแมวสองตัว");
        record(|| Walk(false));
    });
    assert_eq!(trace.events, [Walk(false)]);
    assert!(trace.observed().is_none());
    assert!(
        std::panic::catch_unwind(|| capture(MAX, || {
            let _scope = enter_analysis();
            panic!("ทดสอบคืนสิทธิ์เมื่อออกกลางคัน")
        }))
        .is_err()
    );
    assert_eq!(single(&e, "ผมชอบชา", MAX).1, expected);
}

#[test]
fn sc1_parallel_edges() {
    for rows in [
        "XYZ object picture visual\nXYZ object rice food",
        "XYZ object rice food\nXYZ object picture visual",
    ] {
        let engine =
            Engine::with_resources(&format!("วาด transitive draw visual\n{rows}")).unwrap();
        for raw in ["ผมวาดXYZ", "ผมชอบวาดXYZ", "ผมชอบXYZ"] {
            let (t, trace) = single(&engine, raw, MAX);
            let events = trace.complete().unwrap();
            assert_eq!(
                events
                    .iter()
                    .filter(|e| matches!(e, Enter(false, _)))
                    .count(),
                2
            );
            assert!(!events.contains(&Walk(true)));
            if raw == "ผมชอบXYZ" {
                assert_eq!(t.status, Status::Ambiguous);
                assert_eq!(t.candidates.len(), 2);
                assert!(t.chosen.is_none() && t.revision_after == 0);
            } else {
                let c = t.chosen.unwrap();
                assert!(
                    matches!(c.frame,Frame::Event {argument:Some(Argument::Object(ref id)),..} if id=="picture")
                );
                assert!(
                    c.anchors
                        .iter()
                        .all(|a| t.evidence[a.edge].concept != "rice")
                );
            }
            let (_, cut) = single(&engine, raw, 0);
            assert!(cut.truncated && cut.observed().is_none());
        }
    }
}

#[test]
fn sc1_qa01_competition_and_limits() {
    for rows in [
        "RX negation not -\nRX object red pigment",
        "RX object red pigment\nRX negation not -",
    ] {
        let e = Engine {
            sc1_scope: true,
            ..Engine::with_resources(&format!(
                "PX transitive paint pigment\nVZ object blue pigment\n{rows}"
            ))
            .unwrap()
        };
        let raw = "ผมPX RX VZ";
        let (t, tr) = single(&e, raw, MAX);
        assert!(tr.complete().unwrap().contains(&Walk(true)));
        assert!(t.chosen.is_none() && t.revision_after == 0);
        assert_eq!(t.partials.len(), 2);
        for p in &t.partials {
            assert!(
                p.unexplained
                    .iter()
                    .any(|g| matches!(g.kind,GapKind::Unbound(i) if t.evidence[i].surface=="VZ"))
            );
            let first = p
                .anchors
                .iter()
                .any(|a| a.role == Role::Object && t.evidence[a.edge].surface == "RX");
            assert_eq!(first,p.unexplained.iter().all(|g| !matches!(g.kind,GapKind::Unbound(i) if t.evidence[i].class==Class::Negation)));
            assert_ne!(first, p.missing.contains(&Role::Object));
        }
        assert!(t.partials.iter().any(|p| p.missing.contains(&Role::Object)));
        assert!(
            t.partials
                .iter()
                .any(|p| !p.missing.contains(&Role::Object))
        );
        let (_, cut) = single(&e, raw, 0);
        assert!(cut.truncated && cut.observed().is_none());
        for engine in [
            e.clone().with_lexical_limits(0, 0),
            e.clone().with_budget(1),
            e.with_work_limits(t.work.partial - 1, 256, 2048),
        ] {
            let (t, tr) = single(&engine, raw, MAX);
            assert_eq!(t.status, Status::Incomplete);
            assert!(tr.complete().is_none() && t.chosen.is_none() && t.revision_after == 0);
        }
    }
}

#[test]
fn sc1_qa01_authority() {
    let a = Engine::default();
    let b = Engine {
        sc1_scope: true,
        ..a.clone()
    };
    for fail in [false, true] {
        let mut left = Session::default();
        let mut right = Session::default();
        let untouched = Session::default();
        let initial = state(&untouched);
        for raw in [
            "ผมมีแมวสองตัว",
            "ผมดื่มไม่ชา",
            "ผมมีแมวกี่ตัว",
            "เพื่อนผมชื่อ«นภาไม่»",
            "«นภาไม่»ชอบชา",
            "นภาไม่ชอบอะไร",
            "เขาชอบอะไร",
            "«นภาไม่»ชอบอะไร",
            "เขาชอบอะไร",
        ] {
            let send = |_: &str| {
                if fail && raw == "ผมดื่มไม่ชา" {
                    Err(())
                } else {
                    Ok(())
                }
            };
            let x = a.turn_with_output(&mut left, raw, send);
            let y = b.turn_with_output(&mut right, raw, send);
            assert_eq!(x.is_err(), fail && raw == "ผมดื่มไม่ชา");
            assert_eq!(x.is_err(), y.is_err());
            assert_eq!(state(&left), state(&right), "{raw}");
            if let (Ok(x), Ok(y)) = (x, y) {
                assert_eq!(x.status, y.status);
                assert_eq!(
                    (x.context_after, x.revision_after),
                    (y.context_after, y.revision_after)
                );
                if raw != "ผมดื่มไม่ชา" {
                    assert_eq!(x.response, y.response);
                }
            }
        }
        right.reset();
        assert_eq!(state(&right), initial);
        assert_eq!(state(&untouched), initial);
    }
}

#[test]
fn sc1_qa01_migration_sample() {
    let a = Engine::default();
    let b = Engine {
        sc1_scope: true,
        ..a.clone()
    };
    let compare = |rows: &str| {
        let (mut left, mut right) = (Session::default(), Session::default());
        let mut counts = [0usize; 5];
        for raw in rows.split('|') {
            let x = a.turn(&mut left, raw);
            let y = b.turn(&mut right, raw);
            assert_eq!(state(&left), state(&right), "{raw}");
            assert_eq!(
                (x.revision_after, x.context_after),
                (y.revision_after, y.context_after)
            );
            assert_eq!(
                format!("{:?}", (&x.candidates, &x.chosen)),
                format!("{:?}", (&y.candidates, &y.chosen)),
                "{raw}"
            );
            assert_eq!(x.evidence, y.evidence);
            let changes = [
                true,
                x.partials != y.partials,
                x.status != y.status,
                x.plan != y.plan,
                x.response != y.response,
            ];
            if changes[1..].contains(&true) {
                eprintln!("{raw} {changes:?}");
                if changes[4] {
                    eprintln!("{:?} {} → {:?} {}", x.plan, x.response, y.plan, y.response);
                }
            }
            for (n, delta) in counts.iter_mut().zip(changes) {
                *n += usize::from(delta);
            }
        }
        counts
    };
    let doc = std::fs::read_to_string("DESIGN.md").unwrap();
    let start = doc.find("\nS01 ").unwrap() + 1;
    let mut total = [0; 5];
    for line in doc[start..].lines().take(48) {
        for (n, v) in total
            .iter_mut()
            .zip(compare(line.split_once(' ').unwrap().1))
        {
            *n += v;
        }
    }
    eprintln!("Public {total:?}");
    assert_eq!(total[0], 329);
    total = [0; 5];
    let mut add = |row: &str| {
        for (n, v) in total.iter_mut().zip(compare(row)) {
            *n += v;
        }
    };
    for a in ["ผม", "เขา", "มาลี", "เมื่อวานผม", "ถ้าผม"]
    {
        for b in ["", "ไม่", "ชอบ", "ไม่ชอบ", "อยาก"] {
            for c in [
                "ชา",
                "ดื่มชา",
                "ดื่มข้าว",
                "ชามาก",
                "ทำงาน",
                "ดื่มข้าวไม่",
                "ดื่ม XYZ ข้าว",
                "ดื่มข้าว XYZ",
                "ชาXYZ",
                "ว่ายน้ำมาก",
                "ว่ายน้ำ มาก",
                "«ว่ายน้ำ»",
                "ไม่ชา",
                "ชาไม่",
                "ดื่มชาไหม",
                "ดื่มข้าว ชา",
            ] {
                add(&format!("{a}{b}{c}"));
            }
        }
    }
    add("เพื่อนผมชื่อ«นภาไม่»|«นภาไม่»ชอบชา|นภาไม่ชอบอะไร|เขาชอบอะไร|«นภาไม่»ชอบอะไร|เขาชอบอะไร");
    add("ผมมีแมวสองตัว|ผมชอบดื่มข้าวไม่|ผมมีแมวกี่ตัว|ถ้าผมมีแมวห้าตัว|ผมมีแมวกี่ตัว");
    eprintln!("Additional {total:?}");
    assert_eq!(total[0], 411);
}

#[test]
fn sc_mig_delivery() {
    let rows = "ขัด transitive polish gem\nพลอย object jewel gem\nลินิน object linen textile\nโปรด operator prefer -\nใคร่ operator desire -";
    let baseline = Engine::with_resources(rows).unwrap();
    let controlled = Engine {
        sc1_scope: true,
        ..baseline.clone()
    };
    for raw in [
        "ผมขัดไม่พลอย",
        "ผมโปรดไม่พลอย",
        "ผมขัดลินิน พลอย",
        "ผมขัดลินินไม่",
        "ผมขัดลินิน ZJB",
        "ผมขัด ZJB พลอย",
        "ผมโปรดใคร่พลอย ZJB",
        "ผมขัดพลอย",
        "ผมโปรดพลอย",
        "ผมโปรดZJBพลอย",
        "ผมอยากเลี้ยงแมว",
        "ผมชอบอยากชา JJJ",
        "ผมดื่มวันนี้ชา",
        "ผมดื่มไม่ชา",
        "ผมชอบไม่แมว",
    ] {
        let (t, trace) = single(&controlled, raw, MAX);
        assert!(trace.complete().is_some());
        let (_, cut) = single(&controlled, raw, 0);
        assert!(cut.truncated && cut.observed().is_none());
        for fail in [false, true] {
            let (mut a, mut b) = (Session::default(), Session::default());
            for (engine, s) in [(&baseline, &mut a), (&controlled, &mut b)] {
                engine.turn(s, "ผมมีแมวสองตัว");
            }
            let x = baseline.turn_with_output(&mut a, raw, |_| if fail { Err(()) } else { Ok(()) });
            let y = controlled.turn_with_output(&mut b, raw, |sent| {
                assert_eq!(sent, t.response);
                if fail { Err(()) } else { Ok(()) }
            });
            assert_eq!(x.is_err(), fail);
            assert_eq!(y.is_err(), fail);
            assert_eq!(state(&a), state(&b), "{raw}");
            if let (Ok(x), Ok(y)) = (x, y) {
                assert_eq!(x.evidence, y.evidence);
                assert_eq!(
                    format!("{:?}", (&x.candidates, &x.selection, &x.chosen)),
                    format!("{:?}", (&y.candidates, &y.selection, &y.chosen))
                );
                assert_eq!(
                    (x.scan_steps, x.steps, x.memory_steps),
                    (y.scan_steps, y.steps, y.memory_steps)
                );
                // charge_candidate คิดหนึ่งหน่วยต่อ Partial ที่สร้างเพิ่ม
                assert_eq!(
                    (x.work.partial, x.work.grouping),
                    (y.work.partial, y.work.grouping)
                );
                assert_eq!(
                    x.work.expansion + y.partials.len(),
                    y.work.expansion + x.partials.len()
                );
                eprintln!(
                    "{raw} {:?} {:?} → {:?} {:?} {}",
                    x.status, x.plan, y.status, y.plan, y.response
                );
            }
            assert_eq!(
                baseline.turn(&mut a, "ผมมีแมวกี่ตัว").response,
                controlled.turn(&mut b, "ผมมีแมวกี่ตัว").response
            );
            assert_eq!(state(&a), state(&b));
        }
    }
}

#[test]
fn sc_mig_expansion() {
    let raw = "ผมดื่มวันนี้ชา";
    let base = Engine::default().with_work_limits(2048, 0, 2048);
    let e = Engine {
        sc1_scope: true,
        ..base.clone()
    };
    assert_eq!(
        base.turn(&mut Session::default(), raw).status,
        Status::Unsupported
    );
    let (t, tr) = single(&e, raw, MAX);
    assert!(t.rules.contains(&"limit.expansion") && tr.complete().is_none());
    assert_eq!(
        (t.status, t.plan, t.revision_after),
        (Status::Incomplete, Plan::Retry, 0)
    );
    assert!(t.chosen.is_none() && t.pending.is_none());
    for n in [1, 2] {
        let (t, tr) = single(&e.clone().with_work_limits(2048, n, 2048), raw, MAX);
        assert_eq!(t.status, Status::Partial);
        assert!(tr.complete().is_some() && t.work.expansion == 1 && t.revision_after == 0);
    }
}

#[test]
fn sc_mig_competing_word() {
    for rows in [
        "RX negation not -\nRX object copper pigment",
        "RX object copper pigment\nRX negation not -",
    ] {
        let e = Engine {
            sc1_scope: true,
            ..Engine::with_resources(&format!(
                "PX transitive paint pigment\nVZ object red pigment\n{rows}"
            ))
            .unwrap()
        };
        let (t, tr) = single(&e, "ผมPX RX VZ", MAX);
        assert!(tr.complete().is_some());
        assert_eq!(t.partials.len(), 2);
        assert!(t.chosen.is_none() && t.pending.is_none() && t.revision_after == 0);
        assert!(
            t.response.contains("«RX»") && t.response.contains("หลายแบบ"),
            "{}",
            t.response
        );
    }
}

#[test]
fn sc_qa02_publication() {
    let base=Engine::with_resources("WX transitive weave fibre\nVQ object silk fibre\nVQ negation not -\nZK object cotton fibre").unwrap();
    let e = Engine {
        sc1_scope: true,
        ..base.clone()
    };
    let raw = "ผมWX VQ ZK";
    let (t, tr) = single(&e, raw, MAX);
    assert!(tr.complete().is_some() && t.status == Status::Ambiguous);
    for fail in [true, false] {
        let (mut a, mut b, untouched) =
            (Session::default(), Session::default(), Session::default());
        let empty = state(&untouched);
        for (engine, s) in [(&base, &mut a), (&e, &mut b)] {
            engine.turn(s, "ผมมีแมวสองตัว");
            // finish ใช้ Change::Clear ก่อนส่ง แม้ส่งไม่ได้ต้องไม่เผยแพร่คำถามค้าง
            let before = (s.revision, format!("{:?}", s.facts), s.discourse.turn);
            let result = engine.turn_with_output(s, raw, |text| {
                if engine.sc1_scope {
                    assert_eq!(text, t.response);
                }
                if fail { Err(()) } else { Ok(()) }
            });
            assert_eq!(result.is_err(), fail);
            assert_eq!(before.0, s.revision);
            assert_eq!(before.1, format!("{:?}", s.facts));
            assert_eq!(before.2 + 1, s.discourse.turn);
            assert!(s.discourse.focus.is_none() && s.discourse.topic.is_none());
            assert!(
                s.pending().is_none()
                    && s.discourse.published_name.is_none()
                    && s.discourse.proof.is_none()
            );
        }
        assert_eq!(state(&a), state(&b));
        assert_eq!(state(&untouched), empty);
        b.reset();
        assert_eq!(state(&b), empty);
    }
}

#[test]
fn foundation_walk() {
    for engine in [
        Engine::default(),
        Engine::default().with_production_semantics(),
    ] {
        for (raw, rejected) in [
            ("ผมมีแมว2เล่ม", true),
            ("ผมมีแมว2เล่ม XYZ", false),
            ("ผมมีแมว XYZ 2ตัว", false),
        ] {
            let (t, trace) = single(&engine, raw, MAX);
            let events = trace.complete().unwrap();
            println!("{raw} {events:?} {:?} {:?}", t.partials, t.plan);
            assert!(events.contains(&Drained(false)));
            assert_eq!(
                events
                    .iter()
                    .any(|e| matches!(e, Leave(Err("classifier.incompatible"), _))),
                rejected
            );
            assert!(events.contains(&Gate("classifier.incompatible", !rejected)));
            assert_eq!(events.contains(&Walk(true)), !rejected);
            assert_eq!(t.partials.is_empty(), rejected);
            assert!(t.chosen.is_none() && t.revision_after == 0);
        }
    }
}

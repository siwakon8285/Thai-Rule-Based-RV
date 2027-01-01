use thai_rule_based_rv::*;
// เก็บลำดับคลังและรอบตามทะเบียนเปรียบเทียบใน DESIGN.md
fn main() {
    let mut count = 0;
    for extra in [
        "",
        "PX transitive scan readable\nVX noun book volume\nVX object book readable",
        "PX transitive scan readable\nVX noun book volume\nVX object image visual",
        "PX transitive scan readable\nVX object book readable\nVX noun book volume",
    ] {
        let e = Engine::with_resources(extra).unwrap();
        #[cfg(prod)]
        let e = e.with_production_semantics();
        for line in [
            "ผมอ่านแต่มาลีมีหนังสือ",
            "ผมอ่านซอร์กหนังสือซอร์ก",
            "ผมPXแต่เขามีVX",
            "ผมPX และ VX",
            "ผมPXZTVXZT",
            "ผมPX VX",
            "ผมPX VX ZT",
            "ผมPX ZT VX",
            "ผมPXZTVXZT นะครับ",
            "ผมฟังแต่เขาชอบหนังสือ",
            "ผมดื่มข้าว XYZ",
            "ผมชอบชาXYZ",
            "ผมมีปลา 8 ตัว|แก้เป็น 3 ตัว|ผมมีปลากี่ตัว|ปลาเป็นสัตว์ไหม|คุณรู้ได้ยังไง",
            "ผมอ่าน, มาลีมีหนังสือ",
            "ผมอ่าน ZT แต่เขามีหนังสือ",
            "ผมอ่านหนังสือหรือเขาอ่านหนังสือ",
            "ผมอ่านหนังสือไหม",
            "ผมชอบชานะครับ",
            "ผมอ่านซอร์กหนังสือซอร์กไหม",
        ] {
            let mut s = Session::default();
            for raw in line.split('|') {
                count += 1;
                let t = e.turn(&mut s, raw);
                assert_eq!(raw, t.input);
                for a in &t.evidence {
                    assert_eq!(&raw[a.span.clone()], a.surface);
                }
                if matches!(
                    t.status,
                    Status::Partial | Status::Ambiguous | Status::Incomplete
                ) {
                    assert!(t.chosen.is_none() && t.revision_before == t.revision_after);
                }
                println!(
                    "{} {:?} {} {} {} {} {}",
                    raw,
                    t.status,
                    t.partials.len(),
                    t.chosen.is_some(),
                    t.revision_after,
                    t.response,
                    format_args!("{:?}", t.partials)
                );
            }
        }
    }
    assert_eq!(count, 92);
}

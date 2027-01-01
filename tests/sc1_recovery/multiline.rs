// แสดงผลการทวนหลังส่งหนึ่ง Turn คู่กับการตรวจสิทธิ์ใน ssb_boundary.rs
use thai_rule_based_rv::*;
fn main() {
    for prod in [false, true] {
        let mut e = Engine::default();
        if prod {
            e = e.with_production_semantics();
        }
        for sep in [" ", "\n", "\r\n"] {
            for tail in ["", " ZT"] {
                let mut s = Session::default();
                let raw = format!("ผมอ่าน{sep}หนังสือ{tail}");
                let t = e.turn(&mut s, &raw);
                let recall = e.turn(&mut s, "ผมอ่านหนังสือไหม");
                println!(
                    "production={prod} {raw:?} {:?} {:?} {}→{} {}",
                    t.status,
                    t.chosen.map(|c| c.act),
                    t.revision_before,
                    t.revision_after,
                    recall.response
                );
            }
        }
    }
}

#!/bin/sh
# รันจากรากโครงการ ใช้ Release ที่มีอยู่แล้ว เก็บผลและสำเนาทดสอบในพื้นที่แยก
set -eu
export LC_ALL=C
work=$(mktemp -d "${TMPDIR:-/tmp}/sc1-recovery.XXXXXXXX")
printf 'หลักฐาน %s\n' "$work"
lib=${1:-target/release/libthai_rule_based_rv.rlib}
cli=$(dirname "$lib")/thai-rule-based-rv
h=tests/sc1_recovery
rustc -Vv
set -- Cargo.toml Cargo.lock src/*.rs src/interpret/*.rs resources/* tests/*.rs tests/transfer.txt "$h"/* "$lib" "$cli"
shasum -a 256 "$@" > "$work/manifest"
cp tests/transfer.txt "$work/"
compile() {
    rustc --edition=2024 --extern "thai_rule_based_rv=$lib" "$@"
}
# เปลี่ยนเฉพาะการสร้าง Engine ในสำเนาชั่วคราว คงชื่อและ assertion ทุกตัว
production_copy() {
    sed -e 's/Engine::default()/Engine::default().with_production_semantics()/g' \
        -e 's/Engine::with_resources(/prod_resources(/g' \
        -e 's/Engine::with_knowledge(/prod_knowledge(/g' "$1" > "$2"
    cat >> "$2" <<'RS'

use thai_rule_based_rv::Engine as Prod;
#[allow(dead_code)]
fn prod_resources(s:&str)->Result<Prod,String>{Prod::with_resources(s).map(Prod::with_production_semantics)}
#[allow(dead_code)]
fn prod_knowledge(s:&str,k:&str)->Result<Prod,String>{Prod::with_knowledge(s,k).map(Prod::with_production_semantics)}
RS
}
run_suite() {
    compile --test "$1" -o "$work/$2"
    "$work/$2" --nocapture > "$work/$2.log" 2>&1 || { cat "$work/$2.log"; exit 1; }
    printf '%s ' "$2"
    grep -F "test result: ok. $3 passed; 0 failed; 0 ignored;" "$work/$2.log"
}
for pair in query:160 grounding:97 motion:78 reasoning:46 scope:20 composition:19 consistency:7 conversation:15 language:22 memory:29; do
    name=${pair%:*}
    production_copy "tests/$name.rs" "$work/$name.rs"
    run_suite "$work/$name.rs" "$name" "${pair#*:}"
    sed -n "s/^test \(.*\) \.\.\. ok$/$name::\1/p" "$work/$name.log" >> "$work/extended"
done
sort -u "$work/extended" > "$work/ids"
test "$(wc -l < "$work/ids")" -eq 493
run_suite tests/sc1_production.rs integration 8
grep 'Production migration inventory' "$work/integration.log"
run_suite "$h/oracle.rs" oracle 5
run_suite tests/ssb_boundary.rs ssb 6
# แยกบันทึกให้คงลำดับและไม่มีผลพิมพ์จากเทสต์อื่นแทรก
"$work/ssb" --exact boundary_matrix --nocapture > "$work/matrix.log"
sed -n 's/^SSB //p' "$work/matrix.log" > "$work/matrix.txt"
test "$(wc -l < "$work/matrix.txt")" -eq 210
sed 's/Engine::default();/Engine::default().with_production_semantics();/' src/main.rs > "$work/ui.rs"
export CARGO_PKG_VERSION=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml)
run_suite "$work/ui.rs" ui 5
compile "$h/multiline.rs" -o "$work/multiline"
"$work/multiline" > "$work/multiline.txt"
cat "$work/multiline.txt"
for mode in legacy prod; do
    compile --cfg "$mode" "$h/compare.rs" -o "$work/$mode"
    "$work/$mode" > "$work/$mode.txt"
done
paste "$work/legacy.txt" "$work/prod.txt" | awk -F '\t' '$1!=$2 {print NR}' > "$work/deltas"
printf 'ผมมีปลา 8 ตัว\nแก้เป็น 3 ตัว\nผมมีปลากี่ตัว\nปลาเป็นสัตว์ไหม\nคุณรู้ได้ยังไง\n' | "$cli" > "$work/cli.txt"
cat "$work/cli.txt"
shasum -a 256 "$@" > "$work/after"
cmp "$work/manifest" "$work/after"
cd "$work"
wc -l ids legacy.txt prod.txt deltas matrix.txt
shasum -a 256 ids legacy.txt prod.txt matrix.txt

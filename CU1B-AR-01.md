# CU1B-AR-01 · การทบทวนหลักฐานตรวจรับ CU-1B

**28 ธันวาคม 2026 · CU-1B ACCEPTANCE EVIDENCE READY FOR LEAD ARCHITECT REVIEW**  
**CU-1B Final Acceptance ON HOLD** · SC-1 OPEN · Production Acceptance ON HOLD

บันทึกส่งต่อฉบับนี้ต่อจาก [ดัชนี 27 ธันวาคม](PROJECT_HANDOVER.md) และ [รายงาน F04](DESIGN.md#cu1b-f04) เฉพาะสถานะหลัง CU1B-QA-ACC-01 เอกสารทั้งสองรวมถึง AGENTS.md และ README.md อยู่ใน SHA256SUMS ที่ตรึงไว้ จึงเก็บมติและผลตรวจไว้ในไฟล์เดียวนี้นอก Manifest ขั้นถัดไปให้ Lead Architect ทบทวนน้ำหนักหลักฐาน C04/C06/C10 แล้วส่ง Owner ตัดสินการตรวจรับขั้นสุดท้ายตาม [GOV-ROLES-03](DESIGN.md#gov-roles-03)

## 1. ฐานและความน่าเชื่อถือของหลักฐาน

**VERIFIED · Codex อ่านจากรากโครงการ** ฐาน working tree ที่ `GIT_OPTIONAL_LOCKS=0 git rev-parse HEAD` ให้ `2646163224fbbebb3d6e23ea7c9a51ea8737b593` ใช้ Manifest ระบุตัว Candidate โดยตรง เรียก `shasum -a 256 target/cu-1b-f04/SHA256SUMS` และ `shasum -a 256 -c target/cu-1b-f04/SHA256SUMS` จากราก ตรง 175/175 รายการ พาธใน Manifest อ้างจากราก แม้ไฟล์รายการจะอยู่ใต้ target

| รายการใต้ target/cu-1b-f04/ (F) | SHA-256 |
|---|---|
| SHA256SUMS ตรงค่า Owner | `2f6a94854d8a07b559c783f7458a3b1e0de4783aff61eb31fd0190949bbf1051` |
| source.sha256 | `3799d29e499db0c049a7fd3098c524b82f95737259b2dcdc2c7d09f1c5d29456` |
| build/release/thai-rule-based-rv | `e852fc284e7fff8f57a6084802a8a749797392fab5b5f1e68b63b1058fd89336` |
| build/release/libthai_rule_based_rv.rlib | `1f8829b4e38890b12e697ab9328a901c1be5b2e00b010c285096f11a70809e2b` |
| inventory/f04-before.tsv | `4764605ce53721aab9495bed592d94ba1d7078e53c0753d9f37daf0e800850ec` |
| logs/f04.tsv | `d621cb6127824b655732f6c67394e4fb6417063978fc51db524ccb1bd3de5d6c` |

**REPRODUCED · คำนวณจากไฟล์เดิมเท่านั้น** ตรวจรายการ source 39 ไฟล์ทั้ง F และฐาน `target/cu-1b-fi05-original/` ซึ่งมี `target/cu-1b-fi05/source.sha256` ตรงค่า `898663d2531acb541ed544f434b3519cbfd22e4aee2523b8fac505aaf088bce5` ใน DESIGN.md ส่วน FI-05 เทียบเนื้อหาแล้วต่างเฉพาะ src/anchors.rs, src/interpret.rs และ src/lib.rs สร้าง unified diff ในหน่วยความจำได้ตรง F/inventory/source.diff ทุกไบต์ การเทียบนี้ยืนยันความสอดคล้องของไฟล์ ส่วนการสร้าง binary ซ้ำจาก source ยัง **UNVERIFIED**

แหล่งอ้างอิงในตารางและผลเปรียบเทียบด้านล่าง

- **A/B** = `target/cu-1b/inventory/` ไฟล์ cu-1a.tsv, cu-1b.tsv และ dialogue-cu-1a.tsv, dialogue-cu-1b.tsv เป็นผล CU-1A และ CU-1B แรกตามลำดับ
- **R** = `target/cu-1b-r1/logs/` โดยเฉพาะ red, red-motion, cli และ dialogue.tsv ประกอบ [รายงาน F01–03](DESIGN.md#cu1b-r1) และ src/lib.rs ส่วน revision
- **D** = F/logs/dialogue.tsv เทียบลำดับ session จาก F/inventory/dialogue.rs และผลกลาง `target/cu-1b-fi05/logs/dialogue.tsv`
- **T** = F/inventory/f04.rs, f04-before.tsv, f04-delta.tsv และ F/logs/f04.tsv เลขแถวเริ่มที่ 1 ทั้ง D และ T
- **M** = DESIGN.md หัวข้อ Migration Register ของ CU-1B-R1 + FI-05 และรายงาน F04 ประกอบ F/inventory/regression.tsv, base706.tsv และ F/logs/cargo.log
- **O** = มติและรายงานที่ Owner ส่งใน CU1B-AR-01 ข้อ 2, 5–7 ยืนยันได้ว่ามีการรายงาน ผลดำเนินการของบุคคลอื่นอ้างตามรายงานเท่านั้น

## 2. มติและขอบเขตผู้ตรวจ

| ผู้รับผิดชอบ | หลักฐานและขอบเขต |
|---|---|
| Codex · Engineering Verification | **VERIFIED จาก M** ผลบันทึก Cargo รวมผ่าน 712 ตรวจคู่ suite กับ ID เดิมครบ 706 เพิ่ม 6 ใน anchors::f04 ป้าย new ของ 6 รายการในฐาน FI-05 เป็นสถานะของรอบก่อน จึงเทียบด้วยคู่ระบุตัวตนตาม recheck.sh |
| Gemini · Targeted Code Review | **VERIFIED ตามบันทึก O** PASS ผล Scratch Build แยกจากการรัน artifact ที่ตรึงไว้ **UNVERIFIED** รายละเอียด scratch และความเท่ากันระดับไบต์ |
| Dot · Independent Execution | **VERIFIED ตามบันทึก O** PASS Regression 712/712, Existing IDs 706/706, F04 Before/After 88 Turns, Follow-up 44/44 ตรงฐาน, Production Extended 493/493, Approved Migrations และ Authority Controls PASS ไม่พบ Acceptance Blocker ใหม่ในขอบเขต F04 ที่ตรวจ |
| ChatGPT · Lead Architect | **VERIFIED มติ O** CU1B-QA-ACC-01 ให้ Independent QA ACCEPTED — LIMITED SCOPE และ CU1B-QA-F04 CLOSED FINDING — LIMITED SCOPE ยืนยัน CU1-DEC-06 ผ่านการตรวจในขอบเขตที่อนุมัติ เป็น Evidence Review ตามอำนาจที่ Owner มอบหมาย ไม่มีการอ้างว่า ChatGPT ตรวจ F04 Source หรือรัน Candidate โดยตรง |
| Owner | **VERIFIED ตาม O** ดำเนิน Human Evaluation แล้ว คง Final Acceptance ON HOLD ยังไม่อนุญาต Merge, Release, Deployment หรือ Production Activation |

## 3. Evidence Matrix ตาม C01–C10

คอลัมน์หลักฐานเป็น **VERIFIED** จากไฟล์ที่ระบุ ยกเว้นการคำนวณซ้ำที่ระบุในข้อ 4 ข้อประเมินเป็น **INFERRED** ภายในกรณีที่ตรวจ ใช้ชื่อสัญญาตามโจทย์และ CU1-DEC-04 ใน [DESIGN.md](DESIGN.md#cu1b-runtime) ไม่มีการเพิ่มเกณฑ์ย้อนหลัง

| Contract | หลักฐาน | ข้อประเมินและขอบเขต |
|---|---|---|
| C01 Runtime Integration | D และ T เรียก Engine::turn กับ Session จริง มี R/cli และ src/anchors.rs ส่วน Completion::accepts เรียก src/interpret.rs ส่วน accepts_completion | มีการใช้ผลวิเคราะห์ในเส้นทางตอบจริง หลักฐานจาก harness และ CLI ครอบคลุมคนละชุด |
| C02 Intent Integrity | D 1, 10, 33 แยก “ฟังเพลงคะ” จาก “ฟังเพลงนะคะ” และ “ฟังไหมเพลง” ส่วน T 45–46 แสดงข้อขัดกันของคำถาม | บอกความเป็นไปได้ของคำถามโดยยังไม่เลือกเจตนาหรือยืนยันเหตุการณ์เกินหลักฐาน |
| C03 Grounded Communication | D 4, 6, 8 แยกผู้ชอบ กรรม เจ้าของและหน่วย ส่วน shared_actor_prompt ใน src/anchors.rs ตรวจความตรงกันของแผนรายทาง และ R/cli คง «ชา» | การเลือกสิ่งที่จะถามใช้บทบาทและขอบข้อความจริง การทวน RAW เพียงอย่างเดียวให้หลักฐานอ่อนกว่า |
| **C04 Useful Clarification** | A/B และ D 1–9 เลิกขอกิจกรรมที่มีแล้ว ถามสองช่องร่วมเมื่อจำเป็น T 61–64 ขอเจ้าของพร้อมหน่วยหรือชี้ชื่อซ้ำ | ลดภาระการเดาว่าขาดอะไรได้ แต่ยังต้องส่งใหม่ทั้งประโยค “อยากเติมอะไรหลังคำกริยา” ใช้ศัพท์ไวยากรณ์ และ Scope ให้หลายทางเลือก ยังไม่มีหลักฐานว่าลดเวลาหรือจำนวนรอบจริง |
| C05 Understanding versus Knowledge | D 18–25 คำถามขาดเจ้าของ → คำถามเต็มไม่มีข้อมูล → รายงานว่าไม่มี → ตอบศูนย์ → ข้อขัดแย้ง → จำนวนไม่ชัดเจน | แยกเข้าใจคำถามออกจากการมีคำตอบ รวมถึงงดใช้ศูนย์เดิมเมื่อเกิดข้อขัดแย้ง |
| **C06 Answerability** | T 45–54, 65–70 และ D 1–3 เทียบคำขอประโยคเต็มกับ Prompt(Object) และกรณีเติมช่องแล้วยังล้มเหลว | คำแนะนำสอดคล้องช่องรับจริงในคู่ที่ตรวจ การงดแนะนำวิธีที่ล้มเหลวมีหลักฐานชัด ส่วนความสำเร็จหลังผู้ใช้เรียบเรียงใหม่เองยัง **UNVERIFIED** |
| C07 Authority Preservation | T เทียบ Turn หลังแยก Plan และ response, D 18–25, M และ O เรื่อง Authority Controls | ไม่พบสิทธิ์ใหม่จากคำถามกลับในชุดนี้ คง FI-MIG-DEC-01 และ CU1B-MIG-DEC-01 รวม S18 แยกเกณฑ์ที่ย้าย 90/210 ออกจากผลต่างจริง 87 แถว |
| C08 Generalization | D ใช้ fish/image กลับลำดับ resource, T ใช้ VX สองลำดับ และ R กับ DESIGN.md รายงาน ZX/PY สำหรับ Motion | สนับสนุนการถ่ายโอนภายในบทบาทที่ทดสอบ ยังขยายข้อสรุปไปถึง open slots หรือภาษาทั่วไปไม่ได้ |
| C09 Provenance and Limits | R/red กับ cli กรณีคำอ้าง D 26–28 มี QZ ต่างตำแหน่ง T 55–60 มีช่วงอธิบายและ CR ส่วน M รายงานงบต่ำและ output failure | ตรวจย้อนกลับคำที่ใช้กับข้อจำกัดได้บางกรอบ ยังไม่มีหลักฐานว่าระบุสาเหตุที่เจาะจงได้ทุกทาง |
| **C10 Observable Improvement** | เทียบ A/B → R → D และ T ตามข้อ 4 ประกอบ O ข้อ 5 | สังเกตความต่างของบทบาทที่ถามและการเลิกให้คำแนะนำที่ทำตามไม่ได้ชัดในคู่ตัวอย่าง ความเป็นธรรมชาติและความต่างที่ผู้ใช้รับรู้โดยรวมยัง **UNVERIFIED** |

## 4. Before/After และความหมายของผลต่าง

**REPRODUCED · A/B, R, D, T** อ่าน TSV ตามลำดับและตรวจคีย์แถวก่อนเทียบ คำนวณจากบันทึกเดิมโดยไม่เรียก Runtime

- A → B ชุด 30 แถวเปลี่ยนคำตอบ 4 แถว ชุด dialogue 164 แถวเปลี่ยน 64 แถว ในทั้งสองชุดส่วนที่เหลือนอกคำตอบตรงกัน ชุด dialogue จาก B → R เปลี่ยนข้อความอีก 64 แถว จาก R → FI-05 → D ตรงกันทั้งหมด เมื่อเทียบ A กับ D โดยตรง Turn นอกคำตอบตรงกันและคำตอบต่าง 64 แถว จึงบวกจำนวนผลต่างข้ามรุ่นไม่ได้ ชุดนี้ใช้ 41 รอบซ้ำใน 4 เงื่อนไขทรัพยากร และไม่ได้แสดงผลต่างเฉพาะ F04
- T มี 44 คู่รวมคู่ควบคุมใน Legacy และ Production ตรวจคีย์และ Debug ของ Turn ที่ harness แยก Plan กับ response ออก ตรงกัน 88/88 รอบแรก 16 แถวเปลี่ยนทั้งแผนและคำตอบ 3 แถว Legacy เปลี่ยนเฉพาะคำตอบ อีก 25 แถวตรงเดิม รอบถัดไปตรงทุกฟิลด์ 44/44 ถอดรหัส Unicode escape และเทียบรายการผลต่างตรง f04-delta.tsv ทั้ง 19 แถว
- **ข้อจำกัดของการทดลอง T** ลำดับข้อความรอบสองกำหนดไว้ใน f04.rs และเริ่ม Session ใหม่ต่อคู่ ตัวอย่าง T 45–46 ทำตามคำแนะนำเก่าทั้งสองรุ่น จึงพิสูจน์ได้ว่าคำแนะนำเก่าใช้ไม่ได้ แม้ผลรอบสองตรงกันก็ยังสรุปไม่ได้ว่าคำแนะนำใหม่ช่วยให้คนแก้ข้อความสำเร็จทุกครั้ง

| ช่วง | VERIFIED จากตัวอย่างเดิม | INFERRED การเปลี่ยนที่มีสาระ |
|---|---|---|
| CU-1A → CU-1B | A/B และ D 4–9 “ชอบชาไหม” เปลี่ยนจากขอเจ้าของเป็นถามว่าหมายถึงใคร “มีปลากี่” จากขอเจ้าของอย่างเดียวเป็นขอทั้งเจ้าของและหน่วย | ใช้ความหมายที่รู้อยู่แล้วได้ดีขึ้นในการสื่อสาร ลดโอกาสต้องเดาช่องที่สอง ไม่มีหลักฐานว่าตีความประโยคเต็มได้เพิ่มจากผลต่างนี้ |
| F01 | R/red → cli “ถ้าฟังเพลงไหม” เดิมขอเติมชื่อ ต่อมาชี้ปัญหาโครงสร้าง T 79–80 เติมชื่อแล้วยัง Decline | คัดคำแนะนำตามขอบเขตเงื่อนไขกับคำถาม ช่วยเลี่ยงการแก้ผิดจุด แต่คำขอให้เรียบเรียงใหม่ยังไม่เจาะจงว่าจะคงเจตนาใด |
| F02 | R/red-activity → cli “อยากไปวิ่ง” จากขอแก้โครงสร้างในรอบ RED ระหว่างแก้ เป็นถามคน แล้ว “ผมอยากไปวิ่ง” ได้ Describe ส่วน “ชอบไป” ถามจุดหมายด้วย | การจำแนกกิจกรรมกับจุดหมายเป็น Semantic Improvement ในการเลือกช่องที่ขาด ไม่พบหลักฐานเพิ่มความรู้เรื่องสถานที่ |
| F03 | R/red → cli จาก “«ชอบ�ชา�ไหม»” เป็น “ชอบ«ชา»ไหม” | Communication Improvement ด้านความถูกต้องของช่วงคำอ้าง ผู้ใช้เห็นขอบเดิม ไม่มีหลักฐานเพิ่มการระบุตัวตน |
| F04 | T 45–54 “ผมมีปลากี่ไหม” เปลี่ยน NeedClassifier เป็น AskMissing(Scope) เติม “ตัว” แล้วยัง Decline แต่ “ผมมีปลากี่” เติมหน่วยได้ Unknown และ “ผมมีปลา2” เติมหน่วยได้ Recorded(2) | ใช้ข้อจำกัดทางความหมายเลือกแผนให้ตรงสิ่งที่เติมได้จริง รักษาความต่างระหว่างการถามกับการบอกจำนวน |
| แผนเดิมกับสำนวน | T Legacy “มีปลากี่” เพิ่มการขอหน่วยทั้งที่แผนเดิม ส่วน B → D แถว 1 เปลี่ยน “ส่งข้อความเดิมอีกครั้งโดยเติมชื่อหรือคำแทนตัว” เป็น “เติมชื่อหรือคำแทนตัวแล้วส่งเป็นประโยคเต็มอีกครั้ง” | กรณีแรกเปลี่ยนสิ่งที่ผู้ใช้ต้องจัดหา กรณีหลังส่วนใหญ่เป็น Surface Wording Change วิธีตอบและข้อมูลที่ต้องเติมเหมือนเดิม |

## 5. ข้อค้นพบ ข้อค้าง และข้อเสนอการตรวจรับ

**VERIFIED ตาม O และ M** ตัวขวางเดิม F04 ระดับ P2 ปิดเฉพาะขอบเขตที่ตรวจ คง FI-05 PASS / CLOSED FINDING และมติ Migration เดิม ไม่มี blocker ใหม่ที่ยืนยันได้จาก Independent QA ในขอบเขตนี้ ChatGPT ยังไม่พบ Contract Violation ใหม่ที่ยืนยันได้จากหลักฐาน Human Evaluation

**VERIFIED ตาม O · Directional Summary Only** Owner เห็นว่าภาษายังไม่เป็นธรรมชาติตามเป้าหมาย ยังแยกความต่างด้านการสื่อสารจากรุ่นก่อนออกได้ไม่ชัด และการสนทนาทั่วไปกับการใช้บริบทยังจำกัด ใช้เพื่อพิจารณา Acceptance และ Roadmap เท่านั้น ไม่ขอหรือใช้ข้อมูลส่วนตัวหรือ Sealed Held-out ในการพัฒนา

**INFERRED · ข้อเสนอถึง Lead Architect** คง Final Acceptance ON HOLD และรับฟังน้ำหนักหลักฐานทั้งสองด้าน

- เหตุผลสนับสนุนการรับเฉพาะขอบเขตมีน้ำหนักจาก D 4–9 และ T 45–54, 61–66 เพราะผู้ใช้ได้รับคำถามตรงบทบาทมากขึ้นและแยกวิธีตอบที่ Runtime รองรับได้ โดยไม่พบการขยายสิทธิ์ในชุดเปรียบเทียบ การมองว่าทุกกรณีเปลี่ยนเพียงสำนวนจึงขัดกับหลักฐาน
- ข้อจำกัดต่อการตัดสินขั้นสุดท้ายอยู่ที่การขยายข้อสรุปจากคู่ควบคุมไปสู่ประโยชน์ที่ผู้ใช้รับรู้จริง โดยเฉพาะ C04/C06/C10 หลักฐาน O ยังไม่สนับสนุนความต่างโดยรวม ส่วน T ไม่วัดการเลือกตอบเองหลังได้รับคำแนะนำใหม่ จึงเสนอให้แยกผลที่พิสูจน์ได้รายกรอบออกจากคำกล่าวอ้างกว้างเมื่อส่ง Owner ตัดสิน คงการพักตรวจรับตามมติเดิม ไม่มีการตั้งเกณฑ์ใหม่หรือเปิด P2 ซ้ำ
- **Non-blocking ในขอบเขต F04** ตาม [ทะเบียนเดิม](DESIGN.md#cu1b-r1) คง FI-04 ความเจาะจงเมื่อมีคำลงท้าย, FI-06 ช่องชื่อ, FI-07 การสะท้อนบุคคล และ FI-08 หนี้เทคนิค รวมถึง P3 ทั้งหมดตาม [ทะเบียน F04](DESIGN.md#cu1b-f04) ทั้ง OwnerConflict เมื่อหน่วยขัดกัน, o1 trace ใน cfg(test) และกรณีขาดกรรม “ไม่ค่อยชอบฟัง” ไม่เปลี่ยนระดับหรือปิดข้อใด D 26–28 ตอบกว้างเหมือนกันเมื่อ QZ ย้ายตำแหน่ง จึงจำกัดข้อสรุปเรื่องความเจาะจงของ C09 การเติมบริบทอัตโนมัติและบทสนทนาทั่วไปที่ยังไม่ครอบคลุมเป็น Coverage Gap จากหลักฐานที่มี

### Terminal และขอบเขตที่ยังไม่ได้ตรวจ

- **Terminal Cursor/Echo Anomaly — REPRODUCED BY OWNER OUTSIDE RUNTIME** ตาม O ข้อ 6 ผ่าน Python stdin โดยไม่ผ่าน Rust Runtime หลังลบข้อความทั้งหมดไม่พบข้อมูลค้างใน Input Buffer ในการทดลองที่รายงาน
- **RAW Input Anomaly — UNVERIFIED** และ **Causal Relationship — UNVERIFIED** ผลด้านการแสดงผลยังไม่ระบุต้นเหตุของ RAW
- **UNVERIFIED โดย Codex รอบนี้** การสร้าง artifact จาก source โดยตรง การรัน CLI, Regression หรือ Independent QA ซ้ำ ผล CI การตั้งค่าติดตามของ Dot และความสำเร็จในการสนทนานอกชุดที่มีหลักฐาน ไม่ได้ตรวจข้อมูลประเมินส่วนตัว

### การส่งต่อและ Roadmap

**VERIFIED ตาม DESIGN.md ส่วน CU-1 หัวข้อ 6 และ O ข้อ 7** คง CU-1C การเปิดบทสนทนาและกรอบไม่ครบ, CU-2 Contextual Completion, CU-3 Natural Correction และ CU-4 Memory History และ Temporal Semantics ตามลำดับและเงื่อนไขเดิม ข้อเสนอศึกษาของ Lead Architect ครอบคลุม Language & Intent Coverage, Semantic Composition, Knowledge Utilization, Natural Language Realization, Contextual Completion, Session Memory และ Conversational Continuity ยังไม่มี Implementation Authorization

งานนี้เพิ่มเฉพาะ CU1B-AR-01.md รักษาเส้นทาง รู้ → ประกอบความหมาย → เข้าใจเจตนา → ให้เหตุผล → สื่อสาร ไม่มีการแก้ Candidate, Runtime, Resources, Tests, Expected, Authority, Dependencies หรือดำเนินการ Git ที่เปลี่ยนสถานะ

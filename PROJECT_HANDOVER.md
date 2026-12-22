# PROJECT RULE-BASED AI — ดัชนีส่งต่องาน

Snapshot วันที่ 22 ธันวาคม 2026 · RV-007 OPEN · เป้าหมายพร้อมสาธิต 31 มกราคม 2027

## เริ่มอ่าน

1. [AGENTS.md](AGENTS.md) สำหรับอำนาจและข้อกำกับ และ [README.md](README.md) สำหรับพฤติกรรมที่ผู้ใช้เห็น
2. [DESIGN.md — Updated Project Objective and Showcase Roadmap](DESIGN.md#rv-007--updated-project-objective-and-showcase-roadmap) เป็น Source of Truth ของแผน มติ ผลตรวจ และ SHA-256 ดู Decision Record ของ FC3-S0 และผลตรวจซ้ำวันที่ 22 ธ.ค. ต่อท้าย
3. ตรวจ [Grounding](src/grounding.rs), [Candidate และ SelectedPath](src/interpret.rs), [Turn และ Authority](src/lib.rs), [Memory](src/memory.rs), [Reasoning](src/reasoning.rs) เทียบกับ [Grounding Tests](tests/grounding.rs) และ [Query Tests](tests/query.rs)

## เป้าหมายและหน้าที่

AI ภาษาไทยแบบกฎด้วย Rust สำหรับคำถามทั่วไป ให้ตอบถูก เป็นธรรมชาติ อ้างหลักฐานและรักษาบริบทได้ โดยไม่ใช้ LLM เป็นแกน รู้ → ประกอบความหมาย → เข้าใจเจตนา → ให้เหตุผล → สื่อสาร การต่อยอดผลิตภัณฑ์ยังไม่อนุมัติ หัวข้อและเกณฑ์แข่งขันยังไม่ทราบ

Owner อนุมัติ Contract ประเมินและจัดการ Git ทั้งหมด Codex ห้ามใช้ Git แม้เพื่ออ่านสถานะ ChatGPT ตรวจสถาปัตยกรรม Dot ทำ Independent QA แบบอ่านอย่างเดียว Codex พัฒนา ทดสอบและดูแลเอกสาร DONE ต้องผ่าน Owner Acceptance, Merge และ CI

## ฐานที่รวมแล้วและงานที่รอตรวจ

- ฐานอ้างอิง PR #9 หลัง PR #8 คือ `62e602ad2ede2a09db42bf118ffaa32bbeb0c5ef` Main CI ผ่านแล้ว Owner ให้ FC-2 DONE ตาม D1 คง FC2-QA-02 OPEN / INCONCLUSIVE เพราะไม่มี RAW Terminal เดิม
- FC3-S0 เป็น Candidate ในเครื่อง รอ Independent QA และ Owner Evaluation คง FC3-AUDIT-01 CONFIRMED P1 จนผ่าน QA ยังไม่รวมเข้า main
- D3 และ R3 ที่ Owner อนุมัติให้ย้ายเฉพาะกรณีหนึ่ง Reading ชี้คนละคนกับเจ้าของ ให้ระงับทางนั้น ไม่ย้ายยอด ไม่ใช้ Fact เลือกคน คง R3 เมื่อค้นครบและไม่มีหลักฐานขัดแย้ง D4 คงวงจร Focus เดิมเมื่อส่ง Direct Recall ล้มเหลวและแยกทบทวนภายหลัง

## ช่วงวางแผนและขั้นถัดไป

ธ.ค. 2026 วันที่ 21–27 ตรวจ S0 จากนั้น 28 ธ.ค.–8 ม.ค. 2027 วางแผน S1 เมื่อ S0 ผ่าน และ 9–14 ม.ค. วางแผน S2 เมื่อ S1 ผ่าน วันที่ 15–20 ม.ค. จำกัด FC-4 และภาษาตอบ วันที่ 21–24 ม.ค. รวมระบบ ตรวจ QA ประเมินโดย Owner และซ้อมสาธิต วันที่ 25–31 ม.ค. งดเพิ่มฟีเจอร์และรักษาเสถียรภาพ ทุกช่วงถัดไปต้องรออนุมัติ

**ขั้นถัดไป** ให้ ChatGPT และ Dot ตรวจ Candidate ตาม Fingerprints ใน DESIGN.md ทดลอง Rename / Dispute แล้วนำชื่อกลับมาใช้ ตรวจ Current/Previous, Focus, Pending, Proof, การส่งล้มเหลวและคำสั่งแก้รอบถัดไป จากนั้นส่ง Owner ประเมิน หยุดเมื่อพบข้อขัดแย้งใหม่ สิทธิ์ผิดบุคคล Regression หรือต้องเปลี่ยน Global Selection ห้ามเริ่ม S1/S2 เอง

รักษา Behavioral RED ก่อนแก้และ Regression เดิม ยกเว้นการย้ายสัญญาที่อนุมัติโดยชัดแจ้ง แยกผล Dev, Regression, Exploratory, Held-out และ Human ห้ามใช้ข้อมูลปิดปรับกฎ หาก Safety ไม่ผ่านให้ลดขอบเขตฟีเจอร์และรักษาเกณฑ์ตรวจ

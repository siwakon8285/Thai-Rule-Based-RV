# PROJECT RULE-BASED AI — ดัชนีส่งต่องาน

Snapshot Candidate FC3-S1-QA-01 หลัง PR #10 วันที่ 22 ธันวาคม 2026 · RV-007 OPEN · เป้าหมายพร้อมสาธิต 31 มกราคม 2027

## เริ่มอ่าน

1. [AGENTS.md](AGENTS.md) สำหรับอำนาจและข้อกำกับ และ [README.md](README.md) สำหรับพฤติกรรมที่ผู้ใช้เห็น
2. [DESIGN.md — Updated Project Objective and Showcase Roadmap](DESIGN.md#rv-007--updated-project-objective-and-showcase-roadmap) เป็น Source of Truth ของแผน มติ ผลตรวจ และ SHA-256 ดู POST-MERGE และ [ข้อเสนอ S1](DESIGN.md#fc3-s1--shared-semantic-identity-architecture-review) และผล Implementation ท้ายไฟล์
3. ตรวจ [Grounding](src/grounding.rs), [Candidate และ SelectedPath](src/interpret.rs), [Turn และ Authority](src/lib.rs), [Memory](src/memory.rs), [Reasoning](src/reasoning.rs) เทียบกับ [Grounding Tests](tests/grounding.rs) และ [Query Tests](tests/query.rs)

## เป้าหมายและหน้าที่

AI ภาษาไทยแบบกฎด้วย Rust สำหรับคำถามทั่วไป ให้ตอบถูก เป็นธรรมชาติ อ้างหลักฐานและรักษาบริบทได้ โดยไม่ใช้ LLM เป็นแกน รู้ → ประกอบความหมาย → เข้าใจเจตนา → ให้เหตุผล → สื่อสาร การต่อยอดผลิตภัณฑ์ยังไม่อนุมัติ หัวข้อและเกณฑ์แข่งขันยังไม่ทราบ

Owner อนุมัติ Contract ประเมินและจัดการ Git ทั้งหมด Codex ห้ามใช้ Git แม้เพื่ออ่านสถานะ ChatGPT ตรวจสถาปัตยกรรม Dot ทำ Independent QA แบบอ่านอย่างเดียว Codex พัฒนา ทดสอบและดูแลเอกสาร DONE ต้องผ่าน Owner Acceptance, Merge และ CI

## ฐานที่รวมแล้วและงานที่รอตรวจ

- main อ้างอิง PR #10 ที่ `c45984f78dbc82942da82318c9733aff2a676f38` ผ่าน PR CI และ Main CI แล้ว FC-2 DONE คง FC2-QA-02 OPEN / INCONCLUSIVE
- FC3-S0 DONE และ FC3-AUDIT-01 CLOSED เฉพาะ D3/R3 ตาม Owner Acceptance และ Dot QA คง D4 OPEN และ FC3-UX-01 ถึง 03 OPEN
- Owner อนุมัติ A–D และ C1–C3 สำหรับ StateInquiry และ Inventory แบบเต็ม Dot ให้ NEEDS REVISION ต่อ S1 เดิมจาก FC3-S1-QA-01 P1 OPEN การแข่งขันระหว่างชื่อกับเวลา หลังแก้ READY FOR INDEPENDENT QA RECHECK ยัง MERGE BLOCKED ดูหัวข้อ FC3-S1-QA-01 ท้าย [DESIGN.md](DESIGN.md) สำหรับกรณีทำซ้ำและ SHA-256 ใหม่ ยังไม่อนุมัติ S2
- D3 และ R3 ที่ Owner อนุมัติให้ย้ายเฉพาะกรณีหนึ่ง Reading ชี้คนละคนกับเจ้าของ ให้ระงับทางนั้น ไม่ย้ายยอด ไม่ใช้ Fact เลือกคน คง R3 เมื่อค้นครบและไม่มีหลักฐานขัดแย้ง D4 คงวงจร Focus เดิมเมื่อส่ง Direct Recall ล้มเหลวและแยกทบทวนภายหลัง

## ช่วงวางแผนและขั้นถัดไป

ธ.ค. 2026 วันที่ 21–27 ตรวจ S0 จากนั้น 28 ธ.ค.–8 ม.ค. 2027 วางแผน S1 เมื่อ S0 ผ่าน และ 9–14 ม.ค. วางแผน S2 เมื่อ S1 ผ่าน วันที่ 15–20 ม.ค. จำกัด FC-4 และภาษาตอบ วันที่ 21–24 ม.ค. รวมระบบ ตรวจ QA ประเมินโดย Owner และซ้อมสาธิต วันที่ 25–31 ม.ค. งดเพิ่มฟีเจอร์และรักษาเสถียรภาพ ทุกช่วงถัดไปต้องรออนุมัติ

**ขั้นถัดไป** ให้ Dot ตรวจซ้ำแบบอ่านอย่างเดียว เน้นชื่อเต็มกับเวลาและชื่อสั้น OwnerConflict หลังตรวจชนิด GroupReplay และงบหมดหลังพบทางแรก แล้วส่ง Owner ประเมิน หยุดเมื่อพบข้อขัดแย้ง สิทธิ์ผิดคน คู่แข่งหาย หรือต้องเปลี่ยน Global Selection และส่ง Architecture Review ห้ามเริ่ม S2 หรือ D4

รักษา Behavioral RED ก่อนแก้และ Regression เดิม ยกเว้นการย้ายสัญญาที่อนุมัติโดยชัดแจ้ง แยกผล Dev, Regression, Exploratory, Held-out และ Human ห้ามใช้ข้อมูลปิดปรับกฎ หาก Safety ไม่ผ่านให้ลดขอบเขตฟีเจอร์และรักษาเกณฑ์ตรวจ

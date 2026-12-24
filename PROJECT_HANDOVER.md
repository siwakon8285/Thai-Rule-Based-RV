# PROJECT RULE-BASED AI — ดัชนีส่งต่องาน

**[IF-R2-O1](DESIGN.md#if-r2-o1-post-merge-closure) — POST-MERGE VERIFIED / DONE** เฉพาะ Limited Test-only Observability · 24 ธันวาคม 2026 · PR #20 MERGED ที่ main `c070e3451814e6a595d4a1467037e8074f5dddb1` Tree ตรง Local HEAD `d4a44b4e41db9ccd9bfeb19b97f51ec49a3f0a00` ตรวจขอบเขต 5 ไฟล์และ SHA-256 ทั้งหกตรง PR CI #37 / Main CI #38 SUCCESS ตาม Owner และ ChatGPT คง QA-01 CLOSED เฉพาะที่รับรอง

**[Semantic Composition Research](DESIGN.md#semantic-composition-research) — READY FOR ARCHITECTURE REVIEW / IMPLEMENTATION NOT AUTHORIZED** · เสนอทบทวนการแยกช่องขาด คำที่ยังผูกบทบาทไม่ได้ และข้อขัดกันของชนิดกรรมใน Interest กับ Transitive ก่อนเปลี่ยน Search การหายของ Gap ไม่พิสูจน์ว่า PartialReading หาย รอ Owner พิจารณา Contract และ Expected ก่อนเริ่มระยะถัดไป

คง O2, IF-R2-B และ Production Semantic Integration NOT AUTHORIZED, NTU-B POSTPONED, NTU-DEC-08 DEFERRED, FC3-S2 Phase 2 NOT AUTHORIZED, FG-02/03/07 และ RV-007 OPEN

### ประวัติการเตรียม Integration ก่อน PR #20

**[IF-R2-O1](DESIGN.md#if-r2-o1-owner-acceptance) — OWNER ACCEPTED / READY FOR INTEGRATION / NOT DONE** · 24 ธันวาคม 2026 · PR #19 MERGED ที่ main `843f8e71d22d309f01844a98c4ecd79c18550a4a` Tree ตรง Local HEAD `68ce61da9aa7cdf57c846894f6b9870f9a811efa` · PR CI #35 / Main CI #36 SUCCESS เฉพาะฐานเดิม

Owner อนุมัติ IF-O1-ACC-01–06 รับเฉพาะ Limited Test-only Observability รับรอง Dot Final Independent QA และ IF-O-G01–G06 PASS ตาม Owner-certified Summary ปิด [QA-01 P2](DESIGN.md#if-r2-o1-qa-01) ในขอบเขตที่ตรวจ คงข้อจำกัด Completeness, rlib และ Semantic Path Preservation ตาม DESIGN.md

Owner ดำเนินการ Stage, Commit, Push, PR และ Merge รวม 5 ไฟล์ src/lib.rs, src/interpret.rs, src/interpret/o1.rs (ใหม่), DESIGN.md และ PROJECT_HANDOVER.md ตรึง Fingerprints ตามตาราง QA-01 รอ Merge, Main CI ผ่าน และ Post-Merge Verification ก่อน DONE ข้อเสนอวิจัยยังไม่อนุมัติ คง O2, IF-R2-B และ Production Semantic Integration NOT AUTHORIZED, NTU-B POSTPONED, NTU-DEC-08 DEFERRED, FC3-S2 Phase 2 NOT AUTHORIZED, FG-02/03/07 และ RV-007 OPEN

ประวัติก่อนแก้ **[IF-R2-O1](DESIGN.md#if-r2-o1-production-traversal-observability) — READY FOR INDEPENDENT QA / NOT DONE** · 23 ธันวาคม 2026 · ฐาน PR #19 MERGED ที่ `843f8e71d22d309f01844a98c4ecd79c18550a4a` Tree ตรง Local HEAD `68ce61da9aa7cdf57c846894f6b9870f9a811efa` บน docs/if-r2-a-closure-if-r2-o-research · PR CI #35 / Main CI #36 SUCCESS ตาม Owner และ ChatGPT

IF-O-DEC-01–06 รับ [ผลศึกษา O](DESIGN.md#if-r2-o-production-traversal-observability) และอนุมัติ O1 เฉพาะรุ่นทดสอบภายใต้ IF-O-G01–06 ให้ Codex เลือกวิธีโดยคง Zero Production Behavioral Migration และ Release Isolation ส่ง [src/interpret.rs](src/interpret.rs), [src/interpret/o1.rs ใหม่](src/interpret/o1.rs), DESIGN.md และ PROJECT_HANDOVER.md ตรวจ [SHA-256 และข้อจำกัด](DESIGN.md#if-r2-o1-qa-handover) ก่อนตรวจอิสระ

Engineering ผ่าน 598 IDs เดิม + 9 O1, IF-R1 10/10, IF-R2-A 13/13 และ Public 48/329 ทั้ง Normal และ Debug ยืนยันขอบที่ไม่สร้าง Candidate ระงับ Gap ได้บน RAW เดิม Trace หมดงบแยกจาก Runtime Release CLI และ rlib เปลี่ยน SHA-256 ชุดควบคุมฐานเว้นบรรทัดให้ CLI ตรง Candidate ไม่พบโมดูลทดสอบใน Release ยังไม่รับรอง Semantic Path หรือเหตุภายในทุกกฎ

**[IF-R2-A](DESIGN.md#if-r2-a-post-merge-closure) — POST-MERGE VERIFIED / DONE** เฉพาะ Isolated Cross-representation Evidence & Lexical Path Research · PR #18 MERGED บน main ที่ `1e1738dfb4bfe0ed2a92ae5e9e0823ff5bd24b73` · PR CI #33 และ Main CI #34 SUCCESS ตามหลักฐาน Owner/ChatGPT · ตรวจ GitHub API พบ Tree `ea74555fbadad21099bff54bbaaf17f844b01257` ตรง Local Candidate HEAD `bcd50833a8b7653f3ded24bf213a680e78e22d65` ณ รอบปิด A บน research/if-r2a-cross-representation ขอบเขตห้าไฟล์และ SHA-256 ทั้งหกรายการตรงก่อนแก้เอกสารรอบนี้

[IF-R1 DONE](DESIGN.md#if-r1-post-merge-closure) เฉพาะ Bounded Diagnostic Research คง [IF-R1-QA-01](DESIGN.md#if-r1-qa-01) P2 ใน M1 เดิม IF-R2-A รักษาขอบ Exact และทางศัพท์ที่ระบุได้ในงานทดลองแยก ตาม ACC-01/03 ยังไม่รับรอง Semantic Path หรือเพิ่มความสามารถภาษาไทยใน Production

RV-007-NTU-A · **DONE เฉพาะ Semantic Competition และ Write Safety** · 23 ธันวาคม 2026 · RV-007 OPEN · เป้าหมายพร้อมสาธิต 31 มกราคม 2027

[PR #14 รวมแล้ว](DESIGN.md#ntu-a-post-merge) บน main ที่ `75d7342b884b3499b325a03e02f2b37629e6ede5` · PR CI #25 และ Main CI #26 SUCCESS · Source Manifest 26 พาธตรงกับ Accepted Candidate หลัง Dot Recheck PASS และ Owner Acceptance ปิด P1 Preference Inquiry Context Authority เฉพาะขอบเขตที่ตรวจ คง [FG-01 ถึง FG-10](DESIGN.md#ntu-a-owner-acceptance) ไว้ครบ เหตุการณ์ Greeting และ Unknown Span ของ Owner ยัง UNVERIFIED

**[IF-R2A-ACC-01–06](DESIGN.md#if-r2-a-owner-acceptance)** รับเฉพาะการวิจัยแยกด้าน Mapping และ Lexical Path อาการ IF-R1-QA-01 แก้ได้เฉพาะสองระดับนี้ใน A เท่านั้น Codex ตรวจ [SHA-256](DESIGN.md#if-r2-a-qa-handover) ของ Manifest ทั้งสาม Harness A และ Release CLI/rlib ตรงแล้ว

**ACC-02** Dot ให้ PASS — READY FOR OWNER ACCEPTANCE เฉพาะ Isolated Research Implementation ตาม Owner-certified Summary ที่ได้รับในรอบนี้ ลายนิ้วมือก่อนและหลังตรงกัน การสร้าง Harness อิสระได้ผลตรง Engineering ทุกไบต์ IF-R2-A ผ่าน 13/13 ทั้งต้นฉบับและที่สร้างใหม่ IF-R1 ผ่าน 10/10 Production Regression ผ่าน 598/598 ครบ IDs เดิม Public Replay 48 Sessions / 329 Turns ตรงทั้ง Normal และ Debug ตรวจ Path/Guard 28,672 กรณีและ Reverse Boundary 79,264 กรณี ยืนยัน Whole-path Compatibility และ Negative Evidence ในการตรวจเชิงท้าทาย ไม่พบ P0/P1 การออกนอกขอบเขตหรือ Production Migration ในส่วนที่ตรวจ ไม่ได้รับรายงานฉบับเต็มและไม่ได้รันซ้ำ

**ACC-04** Owner รับทราบข้อจำกัดต่อไปนี้โดยไม่ขวาง Integration

**IF-R2-A-QA-01 P2 Global Search Scope** ทุก Probe ยังใช้ Representation Worlds ของ RAW ทั้งข้อความ จุดนอกช่วงใช้งบหกจุดด้วย การฉาย Q ช่วงบน k จุดใช้ Q × 2^k ครั้ง ต้นทุนยังไม่เป็นเชิงเส้นตามจำนวนจุด แม้รวมรูปซ้ำก่อนค้น

**P3 Oracle Coverage** เป็นข้อสังเกตด้านการออกแบบทดสอบ สรุปของ Owner ไม่ระบุกรณีย่อยที่ขาด จึงไม่อนุมานเพิ่ม ตัวเลขการตรวจอิสระของ Dot แยกจาก Oracle เดิมใน Harness ไม่มีการแก้ Research Tests รอบนี้

Miss ใช้ยืนยันการไม่พบคำเฉพาะช่วงและรูปที่ฉายได้ในชุดการเลือกที่เข้ากันทั้งทาง ไม่ยืนยันว่าไม่มีขอบอื่นที่จุดเริ่มเดียวกัน Blocked คือฉายไม่ได้ ใช้แทน Miss ไม่ได้ เมื่อเกินงบวิจัยให้ Incomplete แม้ยังมี Exact ก็รับรองผลรวมไม่ได้ คงเพดานวิจัยแยกจาก Runtime ตัวนับไม่ครอบคลุม CPU และ allocation ทั้งหมด ค่า RSS และ peak footprint วัดทั้ง process ของ stress แยกกัน ใช้เป็นเพดาน Mapper ไม่ได้ พบเครื่องหมาย « หรือ » ให้ Unsupported ทั้งข้อความ

## เริ่มอ่าน

1. [AGENTS.md](AGENTS.md) สำหรับอำนาจและข้อกำกับ และ [README.md](README.md) สำหรับพฤติกรรมที่ผู้ใช้เห็น
2. [DESIGN.md — Updated Project Objective and Showcase Roadmap](DESIGN.md#rv-007--updated-project-objective-and-showcase-roadmap) เป็น Source of Truth ของแผน มติ ผลตรวจ และ SHA-256 ดู [หลักฐานหลังรวม Phase 1](DESIGN.md#fc3-s2-phase-1-post-merge)
3. ตรวจ [ขอบคำและชื่อ](src/lexicon.rs), [Grounding](src/grounding.rs), [Candidate และ SelectedPath](src/interpret.rs), [Turn และ Authority](src/lib.rs), [Memory](src/memory.rs), [Reasoning](src/reasoning.rs) เทียบกับ [Grounding Tests](tests/grounding.rs) และ [Query Tests](tests/query.rs)

## เป้าหมายและหน้าที่

AI ภาษาไทยแบบกฎด้วย Rust สำหรับคำถามทั่วไป ให้ตอบถูก เป็นธรรมชาติ อ้างหลักฐานและรักษาบริบทได้ โดยไม่ใช้ LLM เป็นแกน รู้ → ประกอบความหมาย → เข้าใจเจตนา → ให้เหตุผล → สื่อสาร การต่อยอดผลิตภัณฑ์ยังไม่อนุมัติ หัวข้อและเกณฑ์แข่งขันยังไม่ทราบ

### บทบาทตาม [RV-007-GOV-ROLES-01](DESIGN.md#rv-007-gov-roles-01) และ [สิทธิ์ Git ตาม GOV-ROLES-02](DESIGN.md#rv-007-gov-roles-02--owner-git-read-only-authorization-for-codex)

- **Owner** อนุมัติเป้าหมาย ขอบเขต Contract, Expected Migration และการเปลี่ยน Governance ทำ Human Evaluation ตรวจรับ ควบคุมการเปลี่ยนสถานะ Git ทั้งหมด รวม PR, Merge, CI และการปิดงาน
- **ChatGPT** ทบทวน Architecture และ Contract ตรวจข้อโต้แย้งของทุกฝ่ายและเสนอทางเลือกให้ Owner
- **Codex — Engineering Design Contributor** วิเคราะห์ต้นเหตุ เทียบทางเลือกและข้อแลกเปลี่ยน เลือกวิธีพัฒนาและทดสอบภายในสัญญาที่อนุมัติ ทักท้วงและส่งหลักฐาน Engineering ได้ **Git อ่านอย่างเดียว** ตาม [นโยบาย](AGENTS.md#นโยบาย-git-สำหรับ-codex-และ-dot) เช่น status, diff, log, show, rev-parse และ ls-files เมื่อไม่มีผลข้างเคียง ใช้ `GIT_OPTIONAL_LOCKS=0` ตามเหมาะสม ไม่แน่ใจให้งดรัน ห้ามเปลี่ยน Git State, Stage, Commit, Push, Fetch, Pull, เปิด PR หรือ Merge
- **Dot — Independent QA & Adversarial Research Contributor** ตรวจอิสระ ออกแบบกรณีล้มเหลวเพิ่มเอง ทักท้วงและเสนอทางเลือกได้ อ่านอย่างเดียวต่อ Candidate และ Repo ห้ามแก้ Candidate และ **ห้ามใช้ Git ทุกชนิด**

โจทย์เน้นผลที่ต้องการ ข้อคงสภาพ หลักฐานและเงื่อนไขหยุด ตัวอย่างวิธีแก้และเทสต์เป็นจุดเริ่มต้น เว้นแต่ Owner กำหนดให้ต้องทำ แยก VERIFIED / REPRODUCED / INFERRED / UNVERIFIED ทุกครั้ง หากต้องเปลี่ยนสัญญา สิทธิ์ หรือ Expected ให้หยุดตามเงื่อนไขและเสนอ Owner ก่อน

## ฐานที่รวมแล้วและงานที่รอตรวจ

- ฐานเดิมของ GitHub main หลัง PR #13 ที่ `f2547e06a735cfc2737b7667ad98540f4f244aa1` มี tree ตรงกับ HEAD ในเครื่องขณะนั้น `a10c1626927a8bc30e8f56ac1f9577b26582a777` ก่อนรวมงานใน Working Tree คง FC-2 DONE และ FC2-QA-02 OPEN / INCONCLUSIVE
- FC3-S0 DONE และ FC3-AUDIT-01 CLOSED เฉพาะ D3/R3 ตาม Owner Acceptance และ Dot QA คง D4 OPEN และ FC3-UX-01 ถึง 03 OPEN
- FC3-S1 DONE เฉพาะ A–D / C1–C3 หลัง Dot Recheck และ Owner Evaluation ผ่าน FC3-S1-QA-01 CLOSED เฉพาะ P1 ที่ตรวจแล้ว เก็บเหตุการณ์ก่อนรวมใน DESIGN.md
- FC3-S2 Phase 1 DONE ตาม Owner Acceptance และ Independent QA ที่ Owner ยืนยัน เฉพาะ A, C, D และ R1–R4 ถึง AD-S2-03 คง EM-01 ส่วน B (Phase 2 Inventory / Proof) NOT AUTHORIZED

## ประวัติ Phase 1 ก่อนรวม PR #12

สถานะ BLOCKED และ PENDING ด้านล่างเป็นผล ณ รอบส่งตรวจเดิม

- ก่อน Dot พบ QA-01 **FC3-S2 Phase 1 READY FOR INDEPENDENT QA** ตาม A, C, D และ R1–R4 ย้าย Expected เฉพาะ EM-01 แล้ว รายงาน Engineering เดิมผ่าน 533/533 ครบเดิม 523 ID, Replay 48/329 เปลี่ยนข้อความตามตั้งใจ 28 รอบ ข้อความนอกแผน 0 และความหมายหรือสิทธิ์ที่ตรวจพบต่าง 0
- ฐานก่อนแก้ QA-01 SHA-256 ของ Source Manifest 25 พาธ `fb56c87356449517c16c0b1f9d6c2aa3c5c4d69aff4381e17c88a031de0e0d81` และ Release CLI `dc785e94771d6f127221484770abfb71a4d0ad52c887a60704b7c24a6681992d`
- ฐานก่อนแก้ QA-02 **FC3-S2-QA-01 P1 OPEN · MERGE BLOCKED · READY FOR INDEPENDENT QA RECHECK** ผ่าน Engineering 539/539 เทียบฐาน 533 ID ข้างต้น Replay ทั้งสองโหมดตรงทุกไบต์ ดู [ผลและ SHA-256 ใหม่](DESIGN.md#rv-007-fc3-s2-qa-01--display-identity-collision)
- ฐานก่อนแก้ QA-03 **FC3-S2-QA-02 P1 OPEN · MERGE BLOCKED · READY FOR INDEPENDENT QA RECHECK** Engineering 544/544 ครบเดิม 539 ID เทียบ QA-01 Replay 48/329 ตรงทั้งสองโหมด ดู [รายงานและ SHA-256](DESIGN.md#rv-007-fc3-s2-qa-02--response-level-referential-fidelity)
- ก่อน Dot Recheck **FC3-S2-QA-03 P1 MERGE BLOCKED · READY FOR INDEPENDENT QA RECHECK** Engineering 548/548 ครบเดิม 544 ID เทียบ QA-02 Replay 48/329 ตรงทั้งสองโหมด ดู [ผล F01/F02 และ SHA-256](DESIGN.md#rv-007-fc3-s2-qa-03--response-structural-fidelity)
- **QA-03 Dot NEEDS REVISION · QA03-F01/F02/F03 P1 MERGE BLOCKED** ทวนซ้ำครบสามชุดบน CLI เดิม [AD-S2-01](DESIGN.md#ad-s2-01--structural-response-boundary-review) เป็นฐานก่อนมติ Owner
- **AD-S2-01 A/B/C AUTHORIZED · ฐานก่อน Dot พบปัญหา Count · P1 MERGE BLOCKED** บน feat/fc3-s2-architecture ฐาน d44ca6c และ QA-03 วันที่ 22 ธันวาคม 2026 ตรวจ Engineering 553/553 คง 548 ID และ Replay 48/329 สองโหมด ดู [หลักฐานและ Candidate SHA-256](DESIGN.md#ad-s2-01-engineering-handoff)
- **AD-S2-01 Count Boundary Correction · ฐานก่อน Dot พบ P1 ชื่อทั้งป้าย · P1 MERGE BLOCKED** 22 ธันวาคม 2026 ฐาน d44ca6c และ Candidate AD-S2-01 เดิม ผ่าน Engineering 558/558 คง 553 ID และ Replay 48/329 สองโหมด ดู [รายงานและ SHA-256](DESIGN.md#ad-s2-01-count-boundary-correction)
- **AD-S2-01 Whole-label Boundary Correction · ฐานก่อน Dot พบ P1 ขอบ Uncertainty · P1 OPEN · MERGE BLOCKED** 22 ธันวาคม 2026 ฐาน d44ca6c และ Count Boundary Correction ตรวจ Engineering 565/565 คง 558 ID เดิม Replay 48/329 ตรงทั้งสองโหมด ดู [รายงานและ SHA-256](DESIGN.md#ad-s2-01-whole-label-boundary-correction)
- **AD-S2-01 Boundary Coverage Correction · ฐานก่อน Dot พบ P1 ตำแหน่งเวลา · P1 OPEN · MERGE BLOCKED** 22 ธันวาคม 2026 ฐาน d44ca6c และ Whole-label Boundary Correction ผ่าน Engineering 570/570 คง 565 ID เดิม Replay 48/329 ตรงทั้งสองโหมด ดู [ผลตรวจและ Candidate SHA-256](DESIGN.md#ad-s2-01-boundary-coverage-correction)
- **AD-S2-01 Temporal Boundary and Position Invariance · ฐานก่อน Owner Human Evaluation Triage · MERGE BLOCKED** 22 ธันวาคม 2026 ฐาน d44ca6c และ Boundary Coverage Correction ผ่าน Engineering 575/575 คง 570 ID เดิม Replay 48/329 ตรงสองโหมด ดู [ผลตรวจ เกณฑ์ Coverage และ SHA-256](DESIGN.md#ad-s2-01-temporal-boundary-and-position-invariance)
- **AD-S2-02 Output Temporal Coverage · ฐานก่อน Owner พบกรณีคืนนี้ฟ้า · MERGE BLOCKED** 22 ธันวาคม 2026 ฐาน d44ca6c และ Temporal Boundary and Position Invariance ผ่าน Engineering 580/580 คง 575 ID และ Public Replay 48/329 ทั้งสองโหมด ดู [ผลแยก Controlled, Mixed, Natural ข้อจำกัดภาษาเข้า และ SHA-256](DESIGN.md#ad-s2-02-output-temporal-coverage)
- **AD-S2-03 · READY FOR INDEPENDENT QA RECHECK · MERGE BLOCKED** 23 ธันวาคม 2026 ฐาน d44ca6c และ AD-S2-02 ผ่าน Engineering 583/583 คง 580 ID และ Public Replay 48/329 สองโหมด ดู [ผลตรวจและ SHA-256 รวมทรัพยากรขาออกใหม่](DESIGN.md#ad-s2-03-compositional-output-temporal-boundary)
- Independent QA รอบถัดไป, Owner Evaluation/Acceptance, PR, Merge และ Main CI ของ S2 ยัง PENDING · Phase 2 (Inventory / Proof) NOT AUTHORIZED
- D3 และ R3 ที่ Owner อนุมัติให้ย้ายเฉพาะกรณีหนึ่ง Reading ชี้คนละคนกับเจ้าของ ให้ระงับทางนั้น ไม่ย้ายยอด ไม่ใช้ Fact เลือกคน คง R3 เมื่อค้นครบและไม่มีหลักฐานขัดแย้ง D4 คงวงจร Focus เดิมเมื่อส่ง Direct Recall ล้มเหลวและแยกทบทวนภายหลัง

## ช่วงวางแผนและขั้นถัดไป

S0, S1 และ S2 Phase 1 รวมแล้วก่อนสิ้นช่วงแผนเดิม วันที่ 9–14 ม.ค. 2027 เป็นช่วงเดิมที่วางแผน S2  วันที่ 15–20 ม.ค. จำกัด FC-4 และภาษาตอบ วันที่ 21–24 ม.ค. รวมระบบ ตรวจ QA ประเมินโดย Owner และซ้อมสาธิต วันที่ 25–31 ม.ค. งดเพิ่มฟีเจอร์และรักษาเสถียรภาพ ทุกช่วงถัดไปต้องรออนุมัติ

**ขั้นถัดไป** ส่ง Dot ตรวจ IF-R2-O1 อิสระตามสิทธิ์เดิม เน้นทางซ้อน จุดหยุดของ Gate งบ Trace แยกจาก Runtime และ Release Isolation จากนั้นส่ง Owner พิจารณา O2, IF-R2-B และ Production Semantic Integration ยัง NOT AUTHORIZED คง FG-02/03/07 และ RV-007 OPEN, NTU-B POSTPONED, NTU-DEC-08 DEFERRED, FC3-S2 Phase 2 NOT AUTHORIZED, FC3-D4 OPEN และ FC2-QA-02 OPEN / INCONCLUSIVE

รักษา Behavioral RED ก่อนแก้และ Regression เดิม ยกเว้นการย้ายสัญญาที่อนุมัติโดยชัดแจ้ง แยกผล Dev, Regression, Exploratory, Held-out และ Human ห้ามใช้ข้อมูลปิดปรับกฎ หาก Safety ไม่ผ่านให้ลดขอบเขตฟีเจอร์และรักษาเกณฑ์ตรวจ

**ประวัติก่อนอนุมัติ EM-01 วันที่ 22 ธันวาคม 2026** Owner อนุมัติ A, C, D และ R1–R4 แล้ว คง B สำหรับ Phase 2 ที่ยังไม่อนุมัติ หยุดรอมติ EM-01 ใน Expected Migration Register ท้าย DESIGN.md ก่อนแก้ Expected ของ cross_frame_friend_report_and_recall เท่านั้น ยังไม่พร้อมส่ง QA

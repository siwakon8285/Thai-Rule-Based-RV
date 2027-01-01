# Thai-Rule-Based-RV · ดัชนีรับช่วงสำหรับ Lead Architect

**1 มกราคม 2027 · [CU1C-P3 v0.3.2f · OWNER ACCEPTED — LIMITED SCOPE / NOT DONE](DESIGN.md#p3-acc)**

[PR #22 · Accepted Baseline และ FCR-02 Research Documentation — MERGED / CI VERIFIED](DESIGN.md#fcr02-post-merge) · main `be27bc412a1482c962c4225db8363b86cc5b1770` · HEAD ในเครื่องขณะตรวจ `d6de9091652a6fda3f699e90abc64c4aa85447cf` มี tree ตรงกัน · Original Candidate Base HEAD 2646163224fbbebb3d6e23ea7c9a51ea8737b593 · [Manifest 250, Source 40, CLI และ rlib](DESIGN.md#p3-srf) · Lead Architect ให้ ARCHITECTURE ACCEPTED — LIMITED SCOPE ตาม DEC-01–07 และ SR-20–23 หลัง GEMINI-07 ผ่านทั้ง Source Review และ Pinned Runtime QA ในขอบที่ตรวจ ปิด P3-SRE-G01 เฉพาะขอบนี้ Owner รับเฉพาะ Contract P3 แล้ว

- Active Evidence ใช้ f และรักษาฐานเต็ม 11 ฐาน 2,338 รายการ แยก LA-01/02 และ SR-09 อีก 1,257 รายการ และ partial b อีก 119 รายการ
- Archived Evidence ยังไม่มีการย้ายตามมตินี้
- Retired Evidence ยังไม่มีการปลดระวาง
- Partially Preserved Evidence ใช้ CU-1C-P3-v0.3.2b-partial เฉพาะหลักฐานที่รักษาได้ Original Runtime unavailable
- [Storage Maintenance 1 มกราคม 2027](DESIGN.md#p3-c2-final) ลบ A+B, Additional 05, QA06/07 และ C2 สามไฟล์ครบตามมติ เก็บคู่เทียบและหลักฐานทุกชุด คง C ที่เหลือ HOLD / PROTECTED / D PROTECTED ห้ามแตะ Mobile หรือ Agent Sessions

**แผนถึง 31 มกราคม 2027** สาธิตความคืบหน้า 6 มกราคมด้วยบทสนทนาสาธารณะบน P3 รุ่น f หากตรวจตัวตนไม่ผ่านหรือเปิดไม่ได้ ให้หยุดใช้ f แล้ว ให้ใช้ P2-B ที่ตรวจ SHA แล้วในขอบเขต Pilot ความชอบผู้พูด หากรันไม่ได้ใช้ผลสาธารณะที่เก็บไว้และระบุว่าเป็นผลย้อนหลัง วันที่ 7–24 ให้จัดลำดับงานตามมติและผล QA ที่มีจริง วันที่ 25–31 สงวนรักษาเสถียรภาพ ลดฟีเจอร์ก่อนลดคุณภาพ วันและกติกาแข่งขันระดับชาติปลายเดือนยังไม่ยืนยัน

SC-1 / RV-007 OPEN · Production Acceptance ON HOLD · Next Phase Runtime Implementation / Production Activation / Release / Deployment NOT AUTHORIZED

## ดัชนีสำหรับแชตใหม่

| อ่านตามลำดับ | ส่วนใน DESIGN.md |
|---|---|
| 0. งานปัจจุบัน | [ผลหลัง Merge และ CI](DESIGN.md#fcr02-post-merge) · [มติและพื้นที่จัดเก็บ](DESIGN.md#p3-acc) · [Owner Evaluation และ Finding Register](DESIGN.md#p3-owner-evaluation) · [วิธีตรวจตัวตน](README.md#ตรวจตัวตนก่อนประเมิน) · [Guided Public](DESIGN.md#p3-guided) |
| สัญญาเพิ่มเติม | [DEC-03 / SR-18–23](DESIGN.md#p3-sr-dec-03) · [04](DESIGN.md#p3-sr-dec-04) · [05](DESIGN.md#p3-sr-dec-05) · [06](DESIGN.md#p3-sr-dec-06) · [06A](DESIGN.md#p3-sr-dec-06a) · [07 อนุมัติแล้ว](DESIGN.md#p3-sr-dec-07) |
| สัญญาปัจจุบัน | [DEC-01/02](DESIGN.md#p3-sr-decision) · [SR-09](DESIGN.md#p3-sr-investigation) · [SR-01–17](DESIGN.md#p3-sr-contract) · [Pending Matrix](DESIGN.md#p3-sr-inventory) |
| สัญญาและหลักฐาน | [B2 และ AUTH-C01–07](DESIGN.md#p3-b2) · [P3-AR-01–06](DESIGN.md#p3-ar-01) · [FIX-C01–07](DESIGN.md#p3-fix) · [RED/GREEN รุ่น f](DESIGN.md#p3-srf) |
| 1. มติ Roadmap และหลักฐาน P2-B | [Final Architecture Decision](DESIGN.md#road-final) · [ฐานตรึงและ migrations](DESIGN.md#road-identity) |
| 2. ข้อเสนอเดิมก่อน v0.2.1 | [โจทย์ตรวจ](DESIGN.md#road-p3-review) · [Proposed Contract ฉบับเต็ม](DESIGN.md#road-contract) · [Evaluation และ Guided](DESIGN.md#road-evaluation) |
| 3. หลักฐานประกอบ | [ฐานสิบระดับ](DESIGN.md#road-foundation) · [Communication](DESIGN.md#road-communication) · [Expansion Gates](DESIGN.md#road-gates) · [เหตุผลเลือก P3](DESIGN.md#road-options) |

## เริ่มแชตใหม่

1. อ่าน [AGENTS.md](AGENTS.md) แล้วใช้ดัชนีด้านบนหรือค้นค่า id ของ anchor ใน DESIGN.md มติล่าสุดมีผลเหนือข้อความสถานะเก่า แยก VERIFIED / REPRODUCED / INFERRED / UNVERIFIED ไม่เปิด Audit หรือ Regression ซ้ำเพราะเปลี่ยนแชต
2. ส่ง [บันทึกหลัง Merge](DESIGN.md#fcr02-post-merge) ให้ Lead Architect ทบทวน ผลวิจัยได้รับ ACCEPTED / LIMITED SCOPE จากการตรวจหลักฐานที่บันทึกไว้แล้ว คง G05/P1-F05 เป็นข้อจำกัดเฉพาะขอบเขต และ G08 INCONCLUSIVE เก็บ target/fcr02/ และหลักฐานเดิม ยังไม่เริ่ม F05 Implementation ใช้ Option A เตรียมสาธิตตามแผนด้านบน ตรวจ SHA ก่อนใช้ CLI ทุกครั้ง คงข้อจำกัดข้อมูลส่วนตัวและชุดปิด รอมติ Owner แยกสำหรับการลบหรือพัฒนาต่อ
3. หากมีความเสี่ยงที่บริบทจะขาดช่วง ให้เตือน Owner เตรียม Handover ล่วงหน้า ไม่อ้างว่าวัด Context Capacity ที่เหลือได้โดยตรง อัปเดต Living Documentation ตามงานที่อนุมัติ เก็บประวัติใน DESIGN.md และรักษา Mermaid กับคู่มือ macOS / Windows / Linux ใน [README](README.md)

## เป้าหมายและอำนาจ

AI ภาษาไทยแบบกฎ ตอบอย่างเป็นธรรมชาติและอธิบายหลักฐานได้ **รู้ → ประกอบความหมาย → เข้าใจเจตนา → ให้เหตุผล → สื่อสาร** เป้าสาธิต 31 มกราคม 2027 ลดขอบเขตก่อนลดคุณภาพ ตรึงต้นแบบวิจัย Python ห้ามกู้ แก้หรือพอร์ตตรง ใช้ Rust Runtime เดียว ไม่มี LLM, telemetry หรือการเก็บบทสนทนาถาวร

[GOV-ROLES-02](DESIGN.md#rv-007-gov-roles-02--owner-git-read-only-authorization-for-codex) และ [GOV-ROLES-04](DESIGN.md#gov-roles-04) ร่วมกับ GOV-ROLES-03 ส่วนที่ยังมีผล ให้ Owner ตัดสินขั้นสุดท้าย ทำ Human Evaluation และควบคุม Git ที่เปลี่ยนสถานะทั้งหมด ChatGPT ตัดสิน Architecture เฉพาะอำนาจที่มอบ Codex ทำวิศวกรรมและอ่าน Git ได้เท่านั้น Gemini ตรวจ Source และ Runtime อิสระแบบอ่านอย่างเดียว Dot เสริมเมื่อจำเป็น ทั้งสองห้าม Git ผลฝ่ายหนึ่งไม่แทนอีกฝ่าย

P2-C DEFERRED · Universal Content Plan NOT AUTHORIZED · Lexicon Scaling Review Gate RETAINED · P3 รุ่น f รับเฉพาะขอบเขตแล้ว ยังไม่อนุมัติการพัฒนา P2-C, P4, CU-2–CU-4, การเปลี่ยน Expected/API/Schema/กลไก Authority, การเพิ่ม dependency, Scam Detection, Merge เพิ่มเติม, Release, Deployment หรือ Production Activation

## ฐานตรึงและวิธีทดลอง

จากรากโครงการบน macOS arm64 ใช้ `target/cu-1c-p3-v032f/` หากไม่ตรงให้หยุด ห้าม rebuild ทดแทน ดู [คู่มือ](README.md) และ [ตัวอย่างสำหรับ Owner](DESIGN.md#p3-guided)

```sh
manifest=target/cu-1c-p3-v032f/SHA256SUMS
expected=de8da1c558a924a718cb14a78e53a830e5cf939be9f7ea0f308aae6f5aa835f3
printf '%s  %s\n' "$expected" "$manifest" | shasum -a 256 -c - &&
  test "$(awk 'END {print NR}' "$manifest")" = 250 &&
  LC_ALL=C shasum -a 256 -cq "$manifest" &&
  COLUMNS=120 ./target/cu-1c-p3-v032f/build/release/thai-rule-based-rv
```

- [ทะเบียนผลเดิม](DESIGN.md#p3-srf) Regression 809 IDs รวม Targeted P3 65 IDs คง Expected และ migrations เดิม ไม่ต้องรันซ้ำเพื่อย้ายแชต
- [ทะเบียนและ SHA](DESIGN.md#p3-owner-evaluation) ใช้ Historical Root ทั้งสิบเอ็ดฐาน รวม P3 v0.3.2a, v0.3.2c, v0.3.2d และ v0.3.2e ตรวจ LA-01, LA-02 และ SR-09 แยกกันตาม inventories ใน CU-1C-P3-LA/
- ฐานเก่าใต้ `../Thai-Rule-Based-RV-Evidence/` มี CU-1C-P3-v0.3.1, CU-1C-P2-B, CU-1C-P2-A, CU-1C-P1-R1, CU-1C-P1 และ CU-1B-F04 ซึ่งมี FI-05 ซ้อนอยู่ รักษา CU1C-DOC-01 ก่อนแก้ไฟล์ รวม DESIGN.md ที่ Runner อ่านจริงและ S01–S48 ตรวจ relative links ไป P2-A และ R1 และ absolute CLI path ที่ฝังใน Regression ห้ามสรุปว่าแยกรากได้ทุกโหมด ห้ามแก้ Manifest หรือทำสำเนาซ้ำ

## แผนที่สถาปัตยกรรมและมติ

[ฐานสิบระดับ](DESIGN.md#road-foundation) · [การเลือกสาระ](DESIGN.md#road-communication) · [วงจรสิทธิ์](DESIGN.md#cu1c-p2-0) · CLI และ API ใช้ Engine เดียว RAW → lattice → ทางแข่งขัน → consult/reason → assess/prepare → validate → Effective Plan → เรียบเรียง → commit เมื่อผ่าน → ส่ง → เผยแพร่ตามสิทธิ์ แยก Current/Previous และชื่อใน Session จาก Topic, Focus, Pending และ Proof ตรวจ identity, revision, context และที่มารายทาง ส่งล้มเหลวไม่ย้อน commit และไม่เผยแพร่สิทธิ์ใหม่

ทั้งห้าช่วง **ACCEPTED — LIMITED SCOPE / NOT DONE**

| ขอบเขต | หลักที่ต้องคง | มติ |
|---|---|---|
| [CU-1B](DESIGN.md#cu1b-runtime) | ประเมินหลักฐานให้ถามกลับอย่างมีประโยชน์ ตรวจว่าทำตามได้ ไม่ให้สิทธิ์ตอบสั้นเอง | [CU1B-ACC-01](DESIGN.md#cu1c-p1) |
| [CU-1C-P1 / R1](DESIGN.md#cu1c-p1-r1) | ใช้ความสัมพันธ์รายทางที่เห็นพ้องเพื่อขอประโยคเต็ม คงหลักฐาน Partial | [P1-ACC-01 และ API-01](DESIGN.md#cu1c-p2-0) |
| [CU1C-P2-A](DESIGN.md#cu1c-p2-a) | Unknown ของ IsA/Property และคำอธิบายจากรอบเดิม | [P2A-QA-ACC / ARCH / ACC](DESIGN.md#cu1c-p2-b-0) |
| [CU1C-P2-B](DESIGN.md#cu1c-p2-b) | Recall/Confirm ความชอบผู้พูด ผูกระดับกับรายงาน ไม่ขยายผลนอก Pilot | [P2B-QA-ACC / ARCH / ACC](DESIGN.md#road-final) |
| CU1C-P3 v0.3.2f | คำเรียกผู้ช่วยนำหน้าคำทักทายหรือขอบคุณอย่างเดียว | [Owner Acceptance](DESIGN.md#p3-acc) |

สำหรับฐาน P2-B เดิม Lead Architect ตรวจผล Gemini Scratch Build 743/743 และ Dot Pinned Artifact 743/743 แล้ว Candidate 199/199 ไม่พบการย้าย Expected ที่ไม่ได้รับอนุมัติหรือ Acceptance Blocker ใน Pilot

## ประเด็นที่ต้องทบทวน

- [Topic Schema Asymmetry](DESIGN.md#p3-owner-evaluation) OPEN เป็นหนี้ที่ไม่ขวางการประเมิน ต้องทบทวนก่อนขยาย Session Memory / ContextUse คง CR-04, P3-SRC-G02 และข้อค้นพบนอกขอบเดิม
- [Finding Register และด่านขยาย](DESIGN.md#road-gates) คง P2A-CR-01–04 และ P2B-CR-01–04 OPEN ทั้งแปดข้อ รวม Typed Evidence, Cross-domain และ Status/Pending คง P1 F04/F05, R1-F01–03, FI และ P3 observations ตรวจต้นทุนก่อนขยาย Lexicon ค่า Work ไม่ใช่ latency หรือ peak memory ประโยชน์ข้ามโดเมนยังไม่ยืนยัน
- [RAW-DIAG-ACC-01 / DEC-02](DESIGN.md#cu1c-p2-0) รับผล PTY เฉพาะที่รายงาน ความเชื่อมโยงกับเหตุเดิมยังไม่ยืนยัน พักการตรวจ ไม่เปิด RAW ใหม่ อ้าง CI เฉพาะสองรอบของ PR #22 และ main ตามหลักฐาน ไม่ขยายผลเป็นการตรวจ RAW บน Windows/Linux หรือความเข้าใจทั่วไปจากจำนวน Regression
- [P3](DESIGN.md#p3-sr-contract) รับ Address + Social Greet/Thank เท่านั้น ทาง Ack, Opening, Link + How และ Pending Answer หลัง Address ใช้คัดค้านตามเงื่อนไข ห้ามเพิ่มสิทธิ์ดำเนินการ คง P3-CR-01–04 OPEN
- [Evaluation Integrity](DESIGN.md#road-evaluation) · [ชุดตัวอย่างล่าสุด](DESIGN.md#p3-guided) ต้องส่งบทสนทนา Guided สาธารณะให้ Owner ทุกครั้งที่ตรวจรับ แยก Public Development, Regression, Public Exploratory, Guided, Free-form Owner และ Sealed Held-out ห้ามนำข้อมูลส่วนตัว คำติชม Debug หรือชุดปิดมาทำกฎ fixtures หรือ Expected ทั้งทางตรงและทางอ้อม เก็บเฉพาะสถานะและข้อสรุปที่ Owner อนุมัติ

# PROJECT RULE-BASED AI — Codex & Dot Role Governance (Revised)

> **หมายเหตุสถานะ ณ 23 ธันวาคม 2026**
>
> เอกสารนี้บันทึกมติ Governance ตามช่วงเวลาที่เกิดขึ้น
> ตัวเลข 533/533 และสถานะ QA ที่รอในเนื้อหาเดิม
> เป็น Historical Snapshot ไม่ใช่สถานะล่าสุด
>
> FC3-S2 Phase 1 / AD-S2-03: Regression 583/583 PASS,
> Independent QA PASS และ Owner Human Evaluation
> ผ่านในขอบเขตที่ทดลองแล้ว
>
> Formal Owner Acceptance, Merge และ Main CI ยังรอ
> FC3-S2 Phase 1 ยัง OPEN และ Phase 2 NOT AUTHORIZED
>
> สถานะปัจจุบันให้ยึด DESIGN.md และ PROJECT_HANDOVER.md


**Governance Decision:** RV-007-GOV-ROLES-01 (บทบาทร่วมคิดและตรวจอิสระ) + **RV-007-GOV-ROLES-02** (สิทธิ์ Git ของ Codex แบบอ่านอย่างเดียว)
**วันที่มติแก้ไข:** 22 ธันวาคม 2026
**สถานะ:** OWNER DIRECTED — DOCUMENTATION CORRECTION REQUIRED; ยังไม่ใช่หลักฐาน Merge
**เป้าหมายการผสาน:** `AGENTS.md`, `DESIGN.md`, `PROJECT_HANDOVER.md`
**ฐานอ้างอิงล่าสุด:** FC3-S1 merged PR #11, `main` `d44ca6cde12e3067f881db35a8fbf3032fd145af`
**สถานะ FC3-S2 Phase 1:** Engineering รายงาน 533/533 PASS; Independent QA / Owner Evaluation / PR/Main CI ยังรอ; Phase 2 NOT AUTHORIZED

> **มติ Owner ล่าสุดมีผลเหนือข้อความเดิมที่ห้าม Codex ใช้ Git ทุกชนิด:** Codex ได้รับอนุญาตให้ใช้คำสั่ง Git เพื่อ **อ่าน/ตรวจสอบเท่านั้น** โดยต้องไม่เปลี่ยน Working Tree, Index, `.git` metadata, Refs, Branches, Config หรือ Remote; Owner ยังเป็นผู้จัดการ Git ที่เปลี่ยนสถานะทั้งหมด. สิทธิ์ของ Dot ไม่เปลี่ยน: Independent QA แบบ Read-only และไม่ใช้คำสั่ง Git.

---

## 1. หลักร่วม: อิสระในการคิด ภายใต้ Contract

- หลักการพัฒนา: **รู้ → ประกอบความหมาย → เข้าใจเจตนา → ให้เหตุผล → สื่อสาร**. แก้ปัญหาที่กลไกกลาง ไม่ใช้ Exact-sentence Matching หรือ Test-specific Patches.
- Prompt ของ ChatGPT ควรระบุ **Objective, Approved Contract, Safety Invariants, Evidence Requirements และ Stop Conditions** เป็นหลัก; ตัวอย่างวิธีแก้และ Test Cases เป็นคำแนะนำตั้งต้น เว้นแต่ Owner อนุมัติให้เป็นข้อบังคับ.
- Codex และ Dot มีหน้าที่เสนอความเห็นที่ขัดแย้งกับ ChatGPT หรือกันเองได้เมื่อมีหลักฐาน. ไม่ถือว่าการผ่าน Tests จำนวนมากพิสูจน์ความถูกต้องในทุกกรณี.
- แยกผล **VERIFIED / REPRODUCED / INFERRED / UNVERIFIED**. Engineering PASS, Independent QA PASS, Owner Acceptance, PR Merge และ Main CI เป็นคนละ Gate.
- อิสระเชิงเทคนิค **ไม่ใช่** อำนาจเปลี่ยน Scope, Approved Expected Results, Authority, Memory/Publication Lifecycle, Dependencies หรือ Governance เอง. หากเกินขอบให้หยุดส่วนที่เกี่ยวข้องและส่ง Owner ตัดสิน.

## 2. บทบาทและอำนาจของทีม

### Owner — Final Authority

กำหนด Objective และ Roadmap; อนุมัติ Contract, Scope, Expected Migration และ Stop-condition Exceptions; ทำ Human Evaluation; ดำเนินการ Git ที่เปลี่ยนสถานะ (เช่น Stage/Commit/Push/PR/Merge) และรับรอง DONE เฉพาะเมื่อ Gate ครบ. การอนุญาตให้ Codex ใช้ Git อ่านไม่ได้โอนอำนาจ Git Management ให้ Codex.

### ChatGPT — Architecture & Contract Reviewer

ตรวจสถาปัตยกรรม วิเคราะห์ต้นเหตุ กำหนดความเสี่ยงและร่าง Prompt เปิดพื้นที่ Design Freedom; ประเมินผล Codex/Dot อย่างอิสระและพร้อมเปลี่ยนความเห็นเมื่อมีหลักฐานใหม่; เสนอ Contract ให้ Owner ตัดสิน ไม่อนุมัติแทน Owner.

### Codex — Engineering Design Contributor

1. อ่าน Source, Tests, Resources, Logs และหลักฐานจริงก่อนระบุต้นเหตุ แยกอาการออกจาก Root Cause และชี้ช่องว่างที่ Prompt อาจมองไม่เห็น.
2. เสนอ **Design Alternatives** และ Trade-offs เมื่อมีทางเลือกที่มีสาระ; โต้แย้งข้อเสนอของ ChatGPT หรือ Dot ด้วยหลักฐาน.
3. เลือก/ปรับ Implementation และ Test Design ภายใน Objective, Approved Scope และ Invariants โดยไม่ต้องทำตามวิธีระดับบรรทัดใน Prompt หากพบวิธีดีกว่า; รายงานเหตุผลและผลกระทบ.
4. ทำ Behavioral RED → GREEN, Controlled Contrasts, Metamorphic/Negative Controls, Resource-only Transfer, Regression, Budgets และ Replay พร้อมรายงานข้อจำกัด.
5. ตรวจ Candidate และฐานงานด้วย **Git read-only** ได้ตามนโยบายข้อ 3 เพื่อช่วยพิสูจน์ Diff, Baseline, Test Provenance และ Scope. ห้ามใช้ Git เพื่อเปลี่ยน Repository หรือเปิด PR.
6. หากพบ P0/P1, Contract Conflict, Required Expected Migration หรือ Design ที่ละเมิด Invariants ให้หยุดส่วนที่ติดข้ออนุมัติและเสนอ Minimal Reproduction + Alternatives/Trade-offs ให้ Owner พิจารณา.
7. รายงาน VERIFIED/REPRODUCED/INFERRED/UNVERIFIED และข้อเสนอ Follow-up ได้ แต่ห้ามเริ่มงานนอก Scope เองหรือประกาศ Independent QA PASS / DONE.

### Dot — Independent QA & Adversarial Research Contributor

1. ตรวจสมมติฐานและ Root Cause ของ Codex/ChatGPT อย่างอิสระ ไม่จำกัดกรณีทดสอบไว้เพียงที่ผู้พัฒนาส่งมา.
2. ออกแบบ Adversarial Cases, Controlled Contrasts, Metamorphic/Negative Controls, Boundary/Budget, Cross-frame, Cross-session และ Publication/Output Failure Checks เอง.
3. ตรวจ Fingerprint, Candidate Evidence, RAW/UTF-8 Span, Entity/Time/Scope/Authority, Snapshot, SelectedPath, Focus/Pending/Proof เท่าที่เข้าถึงได้จริง โดยแยกสิ่งที่ Reproduced กับ Inferred.
4. เสนอ Root Cause, Alternative Designs และการปรับ Test Strategy ได้; ทักท้วง Codex/ChatGPT ตามหลักฐาน และจำแนก Safety Blocker ออกจาก Non-blocking Improvement.
5. **Read-only ต่อ Candidate/Repository:** ห้ามแก้ Source, Tests, Resources, Docs, Expected Results; **ห้ามใช้ Git ทุกชนิด** ตามนโยบายเดิม; ห้าม Commit, Push, PR, Merge หรืออนุมัติแทน Owner.
6. เมื่อพบ P0/P1 ให้หยุดการรับรอง ส่ง Minimal Reproduction และผล Expected/Actual; รายงาน QA Verdict ภายใน Scope เท่านั้น: PASS / CONDITIONAL / NEEDS REVISION.

### Decision Rights Matrix

| บทบาท | วิเคราะห์/แย้ง/เสนอทางเลือก | แก้ Runtime/Tests/Docs ภายในอนุมัติ | Git อ่านอย่างเดียว | Git เปลี่ยนสถานะ / PR / Merge | QA อิสระ / Final Approval |
|---|---|---|---|---|---|
| Owner | ได้ | ควบคุม/อนุมัติ | ได้ | **Owner เท่านั้น** | Owner Final Acceptance |
| ChatGPT | ได้ | จัดข้อเสนอ ไม่แก้ Workspace แทน Codex โดยพลการ | ไม่จำเป็นต่อบทบาท | ไม่ทำแทน Owner | Architecture Review เท่านั้น |
| **Codex** | **ได้** | **ได้** | **ได้ ตามข้อ 3** | **ห้าม** | Self-verification ไม่ใช่ Independent QA |
| **Dot** | **ได้** | **ห้าม (Read-only)** | **ห้าม** | **ห้าม** | **Independent QA** |

## 3. Codex Git Read-only Policy (Owner-approved exception)

**นิยาม:** การอ่านประวัติ สถานะ การเปลี่ยนแปลง และข้อมูลที่ติดตามใน Git เพื่อวิเคราะห์งาน โดยไม่เปลี่ยน Working Tree, Staging Index, Git Metadata/Refs, Branch, Config หรือ Remote. ไม่เปิดสิทธิ์จัดการ Git ให้ Codex.

**ตัวอย่างที่อนุญาตเมื่อไม่ก่อ Side Effect:**

```bash
GIT_OPTIONAL_LOCKS=0 git status --short
GIT_OPTIONAL_LOCKS=0 git diff --stat
GIT_OPTIONAL_LOCKS=0 git diff -- src/lib.rs tests/query.rs
GIT_OPTIONAL_LOCKS=0 git diff --cached --name-only
GIT_OPTIONAL_LOCKS=0 git log --oneline -n 10
GIT_OPTIONAL_LOCKS=0 git show --stat HEAD
GIT_OPTIONAL_LOCKS=0 git rev-parse HEAD
GIT_OPTIONAL_LOCKS=0 git branch --show-current
GIT_OPTIONAL_LOCKS=0 git ls-files
```

**ข้อควรระวัง:** ตัวอย่างเป็นรายการอนุญาตแบบมีเงื่อนไข ไม่ใช่สิทธิ์ใช้ Git Subcommand อื่นทั้งหมด; ต้องเลือกโหมดอ่านจริง ไม่เรียก `--output` เพื่อเขียนไฟล์ ไม่ใช้ตัวเลือก `--ext-diff` ที่อาจรันโปรแกรมภายนอกที่มี Side Effect. ให้ใช้ `GIT_OPTIONAL_LOCKS=0` เมื่อเหมาะสมเพื่อลดการ Refresh Index แบบเขียน. หากคำสั่งอาจเปลี่ยนข้อมูลหรือไม่แน่ใจว่าปลอดภัย ให้ **ไม่รัน** และขอ Owner ดำเนินการ.

**ตัวอย่างที่ห้าม:** `git add`, `commit`, `push`, `pull`, `fetch`, `switch`, `checkout`, `restore`, `reset`, `merge`, `rebase`, `stash`, `clean`, `branch -d/-D`, `tag -d`, `update-index`, `apply`, `am`, `cherry-pick`, `revert`, `gc`, `repack`, `worktree add/remove`, `config` ที่เขียนค่า และทุกคำสั่ง/ตัวเลือกที่แก้ `.git`, index, refs หรือ working tree; รวมถึงการแก้ `.git` โดยตรงผ่านเครื่องมืออื่น. `fetch` ถูกห้ามแม้ไม่แก้ Source เพราะอัปเดต Remote-tracking Refs/Metadata.

**ข้อจำกัดเพิ่มเติม:** Codex สามารถแก้ Source/Tests/Docs ผ่าน Editor หรือเครื่องมือแก้ไฟล์ที่ได้รับอนุมัติใน Scope ได้ตามปกติ แต่ **ห้ามใช้ Git เป็นเครื่องมือแก้ไฟล์** และห้าม Stage/Commit/Push/เปิด PR/Merge. Owner เป็นผู้จัดการ Git ทุกการเปลี่ยนสถานะ.

## 4. Workflow และ Evidence Handoff

1. Owner อนุมัติ Objective/Contract; ChatGPT เสนอ Architecture และ Prompt โดยไม่บีบวิธี Implementation โดยไม่จำเป็น.
2. Codex วิเคราะห์ Root Cause, Alternative Designs และดำเนินงานภายใน Scope; ใช้ Git อ่านเพื่อ Audit Baseline/Diff ได้; ส่ง RED/GREEN, Test IDs, Replay, Fingerprints, Risks และ Unverified Areas.
3. Dot ทำ Independent QA แบบ Read-only และ **ไม่ใช้ Git**; ออกแบบ Cases เพิ่มและโต้แย้งตามหลักฐานจริง.
4. ถ้าเกิดข้อขัดแย้งหรือจำเป็นต้องเปลี่ยน Expected Results/Scope ให้ Owner ตัดสินก่อนดำเนินการส่วนนั้น.
5. Owner ทำ Human Evaluation, Git Commit/Push/PR/Merge และตรวจ CI. ประกาศ DONE หลังผ่าน Gate ทั้งหมดเท่านั้น.
6. Living Documentation ต้องแยก Current Status จาก Historical Status และไม่แก้ประวัติย้อนหลังให้ดูเหมือนใช้นโยบายใหม่มาตลอด.

## 5. ข้อความสำหรับผสานลงเอกสารหลัก

### 5.1 `AGENTS.md` — นโยบายปัจจุบัน

ภายใต้ **หน้าที่และอำนาจ / นโยบาย Git สำหรับ Codex** ให้แทนข้อห้ามแบบเหมารวมด้วย:

> **Codex — Engineering Design Contributor:** วิเคราะห์ต้นเหตุ เสนอทางเลือกและ Trade-offs เลือกวิธี Implementation ภายใน Approved Contract และทักท้วง ChatGPT/Dot ด้วยหลักฐานได้ **ได้รับอนุญาตให้ใช้ Git เฉพาะคำสั่งอ่านจริง** เช่น status, diff, log, show, rev-parse, branch --show-current, ls-files ภายใต้นโยบาย Git Read-only และ `GIT_OPTIONAL_LOCKS=0` เมื่อเหมาะสม. **ห้าม Stage, Commit, Push, Fetch, Pull, Checkout/Switch, Merge, Rebase, Reset, Restore, Clean หรือแก้ Git Metadata/Remote/Index**. Owner เท่านั้นที่ทำ Git Operations ที่เปลี่ยนสถานะ.
>
> **Dot — Independent QA & Adversarial Research Contributor:** ตรวจอิสระ ออกแบบกรณีทดสอบใหม่และเสนอการทบทวน Architecture/Tests ด้วยหลักฐาน **Read-only ต่อ Candidate และห้ามใช้ Git ทุกชนิด** ไม่แก้ Code/Tests/Docs หรืออนุมัติ Contract.

ตรวจค้นข้อความเก่าที่กล่าวว่า **Codex ห้าม Git ทุกชนิด** ใน `AGENTS.md` และแก้เฉพาะ *นโยบายปัจจุบัน* ให้สอดคล้องกับ Owner Direction. หากอยู่ใน Historical Record ให้คงไว้พร้อมระบุว่านโยบายเดิมถูกแทนที่เมื่อ 22 ธันวาคม 2026.

### 5.2 `DESIGN.md` — Governance Decision Record ใหม่

เพิ่มหัวข้อ **`RV-007-GOV-ROLES-02 — Owner Git Read-only Authorization for Codex`** ต่อท้าย Governance Decision เดิม:

- **Context:** นโยบายเดิมห้าม Codex ใช้ Git ทั้งหมด; Owner ปรับให้ Codex ใช้ Git อ่านได้เพราะช่วยตรวจ Baseline, Diff และ Provenance อย่างมีหลักฐาน.
- **Decision:** อนุญาตเฉพาะ Read-only Commands ที่ไม่เปลี่ยน Working Tree, Index, Metadata, Refs, Branch, Config หรือ Remote; Owner ยังควบคุม Commit/Push/PR/Merge และการเปลี่ยน Git State ทั้งหมด; Dot ยัง No Git.
- **Rationale:** เพิ่มความสามารถตรวจสอบ Engineering โดยไม่โอนสิทธิ์จัดการ Repository หรือกระทบ Separation of Duties.
- **Trade-offs:** Read-only Git ช่วยค้นความต่าง แต่บาง Subcommand มี Side Effect แอบแฝง จึงต้องบังคับคำสั่ง/ตัวเลือกที่ปลอดภัย และงดใช้เมื่อไม่มั่นใจ.
- **Applicability:** มีผลกับงาน Codex หลังมติ Owner ล่าสุด ไม่ย้อนหลังไปแก้ประวัติของรายงานที่ทำโดยไม่มี Git.
- **Stop Condition:** พบคำสั่งที่แก้ `.git`/index/refs/working tree หรือคำสั่ง Remote Update ให้หยุดและแจ้ง Owner.
- **Evidence:** ระบุคำสั่งที่ใช้และผลตรวจแบบ VERIFIED ในรายงาน Codex ตามจริง ห้ามอ้างว่าทำงาน Git ที่ Owner ไม่ได้อนุมัติ.

ตรวจบทอื่นที่สรุปนโยบาย Git ปัจจุบัน หากยังเขียนว่า Codex ห้าม Git แม้อ่านให้แก้ด้วยหมายเหตุว่า *เป็นประวัติก่อน GOV-ROLES-02* โดยไม่ลบหลักฐานหรือมติเดิม.

### 5.3 `PROJECT_HANDOVER.md` — Quick Snapshot

เพิ่มข้อความที่มองเห็นทันทีในส่วนบทบาท:

> **Codex:** Engineering Design Contributor มีอิสระเสนอ/เลือกวิธีภายใน Contract และทักท้วงได้; **Git ใช้ได้เฉพาะอ่าน** (`status`, `diff`, `log`, `show`, `rev-parse`, `ls-files` ฯลฯ เมื่อไม่ก่อ Side Effect) **ห้ามเปลี่ยน Git State, Commit, Push, PR หรือ Merge**. Owner จัดการ Git ที่เปลี่ยนสถานะทั้งหมด.
>
> **Dot:** Independent QA & Adversarial Research Contributor ตรวจอิสระแบบ Read-only; **ห้าม Git ทุกชนิด**, ห้ามแก้ Candidate.

คงข้อมูล Candidate/Gates ของ FC3-S2 ตามผลล่าสุด ไม่ประกาศ QA PASS หรือ DONE ล่วงหน้า.

## 6. Scope / Verification สำหรับการแก้เอกสารครั้งนี้

- **อนุมัติ:** แก้เฉพาะ `AGENTS.md`, `DESIGN.md`, `PROJECT_HANDOVER.md` เพื่อสะท้อน GOV-ROLES-02; ปรับถ้อยคำที่ซ้ำ/ขัดแย้งได้ตามเหตุผล.
- **ไม่อนุมัติ:** แก้ Runtime, Tests, Resources, Dependencies, README หรือ FC3-S2 Phase 2; ไม่เปิดสิทธิ์ Dot แก้ Candidate หรือใช้ Git.
- **ตรวจ:** Diff/Changed Paths และข้อความ Governance ที่ยังขัดกัน; เช็ก 25-path Source Manifest และ Release CLI SHA-256 ก่อน/หลังเมื่อเข้าถึง Candidate ได้.
- **Expected Candidate Fingerprints:** Source Manifest `fb56c87356449517c16c0b1f9d6c2aa3c5c4d69aff4381e17c88a031de0e0d81`; Release CLI `dc785e94771d6f127221484770abfb71a4d0ad52c887a60704b7c24a6681992d`.
- **สถานะ:** `RV-007-GOV-ROLES-02 DOCUMENTATION CORRECTION REQUIRED` จนกว่า Codex แก้เอกสาร และ Owner ตรวจรับ; FC3-S2 Phase 1 ยัง **READY FOR INDEPENDENT QA**, Phase 2 **NOT AUTHORIZED**.

---

**บันทึกเพื่อความต่อเนื่อง:** GOV-ROLES-01 เป็นประวัติมติเรื่องบทบาทอิสระของ Codex/Dot; GOV-ROLES-02 เป็นมติใหม่เรื่องสิทธิ์ Git เฉพาะ Codex. การเปลี่ยนมติไม่ใช่เหตุให้ย้อนแก้หลักฐานการตรวจหรืออ้างว่าคำสั่ง Git ที่เคยห้ามได้รับอนุญาตย้อนหลัง.

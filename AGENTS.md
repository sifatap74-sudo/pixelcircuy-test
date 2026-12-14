# PixelCircuit — AI Agent Operating Instructions

This document defines mandatory rules and collaboration protocols for **all AI coding agents** (including work across multiple separate Google Antigravity accounts) operating on the **PixelCircuit** repository.

---

## 1. Core Ground Rules

1. **Inspect Before Modifying Anything**
   - Always read the relevant source files (`src/...`) and integration tests (`tests/...`) before editing code, schemas, or documentation.
   - **Do not rely on `README.md` alone.** `README.md` is outdated and omits multiple implemented subsystems (including thermal modeling, linear/switching regulators, automatic ground referencing, and the Arduino Uno R3 / ATmega328P engine).
   - Verify symbol names, enums, catalog entries, and test coverage directly from disk. Mark anything you have not directly verified as **Unverified**.

2. **Prohibit Unnecessary Rewrites & Feature Removal**
   - Do **not** replace working subsystems with simplified stubs or mocked placeholders.
   - Preserve existing verified capabilities unless explicitly instructed to change them:
     - Nonlinear MNA + Newton-Raphson + `pnjlim` solver (`src/sim/dc.rs`, `src/sim/linear.rs`, `src/sim/workspace.rs`)
     - Automatic per-island mathematical reference selection (`src/core/netlist.rs`)
     - Backward Euler reactive C/L + Panasonic-calibrated cold ESR + coupled lumped thermal RC ODE (`src/sim/transient.rs`, `src/core/datasheet.rs`)
     - Datasheet-driven linear regulators (`reg_7805`, `reg_lm317`, `reg_ams1117_33`) and averaged TI `LM2596T-ADJ` buck converter (`reg_lm2596_adj`)
     - ATmega328P AVR emulator, Uno R3 power-tree enforcement (USB 5V / EXT 5V / VIN LDO / 2.7 V BOD / polyfuse), and multi-line sketch editor (`src/sim/avr/`, `src/app/sketch_editor.rs`)
     - Versioned `.pxc` project serialization (`src/core/persistence.rs`)
     - Native SDL2 + `SDL2_ttf` desktop UI (`src/main.rs`, `src/ui/`, `src/render/`, `src/app/`)
   - Prefer surgical edits over wide refactors when fixing bugs or adding targeted features.

3. **Require Tests After Relevant Code Changes**
   - Run the full suite before finishing any code or build-affecting task:
     ```bash
     cargo test --all-targets
     cargo build --bin pixelcircuit
     ```
     *(In environments where Rust is installed under `/root/.cargo/bin`, prepend `export PATH="/root/.cargo/bin:$PATH"`.)*
   - When adding or modifying electrical models, netlist rules, persistence fields, or AVR/UI logic, add or update corresponding tests in `tests/` (or `#[cfg(test)]` modules for UI/rendering helpers).
   - Never claim tests passed without running them after your final edit.

4. **Require Documentation Updates When Functionality Changes**
   - Whenever you add, fix, or change behavior, features, dependencies, persistence schema, or known issues:
     - Update **`CURRENT_STATE.md`** at the end of the session (status, test results, known limitations, next logical task).
     - Append an entry to **`CHANGELOG.md`** under `[Unreleased]` using its standard format (never invent dates, commits, or versions).
     - Update **`ROADMAP.md`** if a planned/in-progress item changes status.
     - Update **`ARCHITECTURE.md`** if modules, data flows, solver pipelines, catalog support tiers, or persistence format change.

5. **Explain Significant Architectural Decisions**
   - Document non-trivial design choices (e.g., solver topology stamps, numerical damping, datasheet selection, thermal parameter provenance, persistence compatibility, or UI state transitions) in:
     - Code comments / `datasheet.rs` assumptions where close to the math, **and**
     - `CURRENT_STATE.md` ("Recent Architectural Decisions" / handoff note) and `ARCHITECTURE.md` when system-wide.
   - Every architectural decision note should state: **Context**, **Decision**, **Datasheet/Engineering Basis**, **Alternatives/Tradeoffs**, and **Affected Files**.

6. **Protect Secrets, Config & Build Hygiene**
   - Never read, copy, print, or commit `.env`, `.env.*`, API keys, or credentials.
   - Never commit or document build artifacts (`target/`, `*.pdb`, `*.log`).
   - Do not modify `Cargo.toml` dependencies or `.pxc` format versions without explicitly verifying compatibility with existing tests (`tests/persistence_tests.rs`).

---

## 2. Multi-Account Collaboration Protocol (Google Antigravity)

This repository is intended for shared development across **multiple separate Google Antigravity accounts**.

> **Important Workspace Fact:** As of the current baseline, **no `.git` repository exists** inside `/app/applet`. Without version control branches/merges, concurrent edits by two accounts carry high overwrite risk.

### Rules to Avoid Conflicting Simultaneous Modifications

1. **Check & Claim Before Starting**
   - Read `CURRENT_STATE.md` first.
   - Check the **Active / Claimed Work** section before touching files. If another account has an active claim overlapping your target files, coordinate or choose a disjoint subsystem.
   - Record your session's target scope and touched modules in `CURRENT_STATE.md` when handing off.

2. **Work Along Natural Module Seams**
   Assign parallel tasks to **disjoint module domains** wherever possible:
   - **Domain A — Core Topology, Catalog & Persistence**: `src/core/*` (`catalog.rs`, `datasheet.rs`, `electrical.rs`, `netlist.rs`, `persistence.rs`, `explanations.rs`)
   - **Domain B — Analog/Mixed-Signal MNA & Transient Engine**: `src/sim/{linear,workspace,dc,transient,probes}.rs`
   - **Domain C — AVR / MCU Emulation & Toolchain**: `src/sim/avr/*`, `src/sim/mcu_toolchain.rs`
   - **Domain D — App State, Commands & Rendering**: `src/app/*`, `src/render/*`, `src/ui/*`
   - **Shared Integration Bottleneck (`src/main.rs`)**: `src/main.rs` (~3,249 lines) wires UI hit-maps, SDL2 events, keyboard shortcuts, and simulation stepping together. **Only one agent/session should modify `src/main.rs`, `src/app/state.rs`, `src/core/catalog.rs`, or `src/sim/dc.rs` at a time.**

3. **Respect Public Crate Boundaries**
   - `src/lib.rs` exposes only `pub mod core;` and `pub mod sim;`. Keep headless electrical, AVR, and persistence logic inside `core` and `sim` so integration tests (`tests/*.rs`) continue to run without requiring an SDL2 window or display server.
   - Keep SDL2 rendering and event handling in `src/app/`, `src/render/`, `src/ui/`, and `src/main.rs`.

4. **Session Handoff Checklist**
   Before ending any Antigravity session:
   - [ ] `cargo test --all-targets` passes cleanly after final edits (or exact failure is documented in `CURRENT_STATE.md`).
   - [ ] `cargo build --bin pixelcircuit` succeeds without new warnings or errors.
   - [ ] `CURRENT_STATE.md` updated with changed files, test counts, new limitations/decisions, and next recommended task.
   - [ ] `CHANGELOG.md` (and `ROADMAP.md` / `ARCHITECTURE.md` if applicable) updated truthfully.

---

## 3. Permanent Multi-Account Workflow, Handoff & Continuation Protocol

To allow multiple AI accounts (across separate Google AI Studio accounts/imports) to continue seamlessly without losing work, duplicating completed tasks, breaking existing functionality, or wasting usage limits, all accounts must follow these permanent rules:

### 3.1 Shared Source of Truth & Git Checkpoint Procedure
- GitHub is the shared source of truth across separate AI Studio imports; separate imports do **not** synchronize automatically.
- **Before starting any new task**:
  1. Inspect `git status`, current branch (`git branch -a`), latest commits (`git log -n 5`), and remote status (`git remote -v` / `git fetch` when safe).
  2. Never assume another account has not modified the repository.
  3. If `.git` is missing or the remote is unavailable, or if unexpected uncommitted changes / diverged histories exist, stop, investigate, and report the exact synchronization state instead of guessing or fabricating sync status.
- **Safety rules**: Never force-push (`git push --force`), never reset to an older commit to resolve conflicts, never overwrite another account's work, and never discard uncommitted changes without explicit user permission.

### 3.2 Small, Independent Tasks & Verification Discipline
- Execute work in small, independently verifiable checkpoints (architecture -> core -> integration -> edge cases -> performance/polish -> docs).
- Leave the project in a stable state after each completed unit; never leave broken intermediate code or claim unfinished work is complete.
- Never claim tests/builds passed unless actually executed after the final edit.

### 3.3 Shared Handoff File (`TASK_HANDOFF.md`) & Documentation Roles
- Maintain one shared handoff file at the repository root: **`TASK_HANDOFF.md`** (extend without destroying useful context; update after every meaningful checkpoint, not only at account switches).
- Respect existing documentation roles without creating unnecessary new files:
  - `AGENTS.md`: Permanent development and multi-account collaboration rules.
  - `TASK_HANDOFF.md`: Current progress, exact stopping point, next steps, Git sync status, and account-to-account handoff record.
  - `CURRENT_STATE.md`: Snapshot baseline & architectural decisions.
  - `ROADMAP.md`: Planned features, partial coverage, and milestones.
  - `CHANGELOG.md`: History of completed changes.
  - `ARCHITECTURE.md`: Technical design and implementation structure.
  - `README.md`: Project overview and usage instructions.
- `TASK_HANDOFF.md` must keep these 11 sections:
  1. Current objective
  2. Completed work
  3. Current implementation state
  4. Modified files
  5. Tests and verification
  6. Exact stopping point
  7. Remaining work
  8. Next steps
  9. Known issues and warnings
  10. Git synchronization
  11. Instructions for the next account

### 3.4 Automatic Usage-Limit Management & Continuation Prompts
- Do not wait for abrupt session interruption. Before starting an expensive task, ensure the previous checkpoint is saved; when approaching usage limits or ending a session:
  1. Stop accepting large new tasks and finish the smallest safe unit in progress.
  2. Save all completed work and run relevant checks/tests.
  3. Update `TASK_HANDOFF.md` (and `CURRENT_STATE.md` / `CHANGELOG.md` / `ROADMAP.md` / `ARCHITECTURE.md` if behavior changed).
  4. Commit and push to GitHub when authorized and safe.
  5. Generate a ready-to-copy `# PIXELCIRCUIT — CONTINUATION PROMPT` containing: Repository URL, Current objective, Completed work, Current state, Files involved, Tests performed, Exact stopping point, Remaining work, Next actions, Git state, Important warnings, and Instructions to the receiving account.
- Never place API keys, tokens, passwords, `.env` contents, or credentials in `TASK_HANDOFF.md`, commits, or continuation prompts.

### 3.5 Receiving Account Startup Sequence
When resuming from a continuation prompt or `TASK_HANDOFF.md`, **do not immediately start coding**:
1. Read the continuation prompt (if provided), `AGENTS.md`, `TASK_HANDOFF.md`, `CURRENT_STATE.md`, and relevant sections of `ROADMAP.md` and `ARCHITECTURE.md`.
2. Inspect the actual repository files, `git status`, branch, and local/remote commits, and synchronize safely if applicable.
3. Verify the previous account's handoff report against the actual files on disk before editing.
4. Do not repeat work already verified on disk; continue cleanly from the exact unfinished step.


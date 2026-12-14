# SMBCraft -- Product Requirements Document (PRD)

## Part 1: What SMBCraft Is (For Founders & Friends)

Running a small business usually means juggling ten browser tabs and ten monthly subscriptions: one app for invoices, another for expenses, a spreadsheet for cash runway, a separate tool for tasks, a wiki nobody updates, and an inbox full of unanswered follow-ups.

**SMBCraft** puts the entire back office of a small business into one fast, local desktop workstation on your own computer. No cloud lock-in, no per-seat SaaS tax, and your financial and customer data stays on your own hard drive.

From one window, a founder or small team can track clients, send and monitor invoices, keep contracts and renewal dates straight, log expenses and time, watch cash balance and monthly burn rate, manage team onboarding and everyday tasks, and keep a company handbook. When you start a company with SetupCraft, your founding details, team cards, opening capital, and first-30-days checklist flow straight into SMBCraft automatically.

**What SMBCraft deliberately does not do:** It does not silently send emails, file tax returns, or move bank money without your explicit say-so, and it never replaces your licensed tax advisor or lawyer. It gives you a clear, honest cockpit for running the business day to day.

---

## Part 2: Engineering & Acceptance Specification

- **Version:** 0.1.0 (active development, 2026-12-08)
- **Owner:** Sandra Schipal (Vienna)
- **Repository:** `https://github.com/sandraschi/smbcraft`
- **Stack:** Pure Rust (`eframe`/`egui 0.37`, `rusqlite 0.43`, `craft-biz`, `craft-biz-ui`, `craft-ai`, `craft-i18n`)

## 1. Purpose & Problem Statement

Small businesses, freelancers, and gestating startups (especially in AT/DACH, UK, and US) face SaaS sprawl across 10-15 disconnected cloud subscriptions (accounting, invoicing, CRM, pipeline, expenses, inventory, POS, HR, recruiting, tasks, helpdesk, wiki, forms, contracts, wealth). SMBCraft consolidates these into a single, local-first native GPU desktop suite (`smbcraft-app`) paired with a headless CLI + MCP server (`smbcraft-mcp`) sharing one SQLite-backed domain and event bus.

## 2. Architecture (3-Tier Workspace Seam)

| Layer | Crate | Responsibility |
|---|---|---|
| **L1 Core & Storage** | `smbcraft-core` | Pure-Rust domain engine, SQLite persistence (`rusqlite 0.43`), RBAC (`Role` + `Permission`), `Command` dispatch, undo/redo, linked-mode sibling DB readers/writers, `craft-biz` bus watch/status, founding/runway/14x/dilution/grant calculators, workflow engine (`FlowCraft`), and timesheets (`TimeCraft`). |
| **L2 AI & MCP** | `smbcraft-ai`, `smbcraft-mcp` | OpenAI-compatible local/BYO-key LLM client with live workspace grounding (`smb_assistant_context`), plus stdio JSON-RPC MCP server + CLI (`67+` tools) with strict RBAC enforcement. |
| **L3 Native UI** | `smbcraft-app` | Single native `egui`/`eframe` workbench embedding 17 standalone back-office craft applications in-process alongside native executive, workflow, timesheet, and AI views (19 bundled crafts total), 10 WCAG-checked skins, `Ctrl+Wheel` zoom, `Ctrl+K` command palette, and `EN`/`DE` locale. |

## 3. Bundled Crafts (19 Total)

| Domain | Crafts |
|---|---|
| **Executive** | `HelmCraft` (CEO/CFO cockpit, live fleet pulse, 1-click Craft Bus sync), `SetupCraft` (AT/UK/US founding wizard, cap table & 4-yr vesting, 14x employer cost & runway shock simulator, Wandeldarlehen/SAFE dilution, FFG/AWS/WAW/Innovate UK/SBIR grant directory) |
| **Finance & Billing** | `BillCraft` (invoicing + Kanban), `BuchCraft` (double-entry ledger + AT U30), `SpendCraft` (expenses, Fahrtenbuch, SEPA), `MoneyCraft` (treasury & portfolio) |
| **Sales & Operations** | `DealCraft` (sales CRM pipeline, leads, contacts, orgs, quotes, activities), `GainCraft` (customer success & contracts via `ContractCraft`), `AssetCraft` (IT inventory & AfA + `StockCraft` catalog/warehouse), `ShopCraft` (8-channel POS & storefronts), `TaskCraft` (Kanban & issues), `DeskCraft` (support helpdesk) |
| **People & Knowledge** | `TeamCraft` (HR & AZG time), `HireCraft` (recruiting pipeline), `TimeCraft` (weekly timesheets & billing), `WikiCraft` (FTS5 knowledge base & ADRs), `FormCraft` (forms & NPS) |
| **Automation & AI** | `FlowCraft` (approval-gated workflows & Craft Bus monitor), `Assistant` (live-grounded AI chat & Help) |

## 4. Linked-Mode DB & Event Bus Contract

- **Default mode (`%LOCALAPPDATA%\smbcraft\smbcraft.db`):** Each embedded craft opens its canonical sibling SQLite database under `%LOCALAPPDATA%\<craft>\` so standalone craft apps and SMBCraft share one live source of truth.
- **Isolated mode (`--db <path>` or tests):** Embedded crafts open sibling databases next to the override path or in temp directories, ensuring zero cross-test or prod pollution.
- **Cross-app `craft-biz` bus:** Crafts emit typed events (`deal.won`, `quote.accepted`, `contract.requested`, `task.requested`, `shop.order`, etc.); `smbcraft-core` watches completed/failed bus outcomes without mutating sibling inboxes and routes fresh events into `FlowCraft` workflows.

## 5. Deliberate Boundaries (Non-Goals)

- **Zero Electron / zero cloud lock-in:** Native Rust binary (~40 MB), offline-first SQLite.
- **Zero stored API keys:** Local Ollama / LM Studio by default, or env-supplied OpenAI-compatible key.
- **Human-in-the-loop automation:** `FlowCraft` never mutates financial/external state without explicit approval; payment reminders draft text only.
- **No toy CRUD duplicates:** Back-office pillars embed the real standalone craft apps rather than maintaining miniature reimplementations.

## 5a. Planned Cross-Craft Feature: Gesellschafter-Verrechnungskonto Watch (2026-12-14, not built)

- **Problem:** From fiscal years ending in 2027, Austrian § 8 Abs. 2a KStG treats a GmbH's open receivable against a natural-person shareholder (direct, indirect, nahestehende Personen) as distributed above EUR 50,000 at the Bilanzstichtag; 27.5 % KESt follows. Settlement or conversion into a fremdueblich loan must happen by the Stichtag.
- **SMBCraft's part:** HelmCraft card per active company, FlowCraft workflow "GVK Jahresende" (Bookkeeper and CEO steps with T-90/T-30/T-7 dates), Steuerberater export packet, assistant skill `gvk.md`; data from embedded BuchCraft (`buch_gvk_*` tools), loan drafts in ContractCraft, tasks in TaskCraft.
- **Acceptance:** fixtures A-F of the suite design pass end to end on a labelled demo company; no figures for non-Austrian companies; no booking or signing without approval; figures visible only to permitted roles.
- **Docs:** [09_verrechnungskonto.md](09_verrechnungskonto.md); suite design `mcp-central-docs/projects/craft-fleet-expansion/specs/2026-12-14-gesellschafter-verrechnungskonto-design.md`.

## 6. Release & Packaging Contract

- **Assets:** Plain Windows executables (`smbcraft-app.exe`, `smbcraft-mcp.exe`), per-user NSIS installer (`dist/smbcraft-<ver>-setup.exe`, no UAC, installs to `%LOCALAPPDATA%\Programs\SmbCraft`, preserves `%LOCALAPPDATA%\smbcraft` on uninstall), MCPB bundle, and `SHA256SUMS.txt`.
- **Verification gates:** `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace` (including headless `egui_kittest` accessibility/render checks), and `smbcraft-app.exe --smoke`.

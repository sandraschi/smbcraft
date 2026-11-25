# SMBCraft

Pure-Rust, local-first Small Business & Freelancer Backoffice Suite with a unified CLI + MCP `2026-07-28` command bus and SQLite persistence.

SMBCraft consolidates core small-business workflows into a single native desktop workbench (`smbcraft-app`) and headless automation server (`smbcraft-mcp`) with zero Electron, zero cloud lock-in, and zero runtime dependencies.

## Feature Matrix

| Capability | Status | Details |
|---|---|---|
| Executive Dashboard & P&L Rollup | **Implemented** | Real-time paid revenue, outstanding receivables, expenses, net cashflow, active contracts, open tasks |
| CEO & CFO Cockpit (`helmcraft` embedded + Executive Dashboard) | **Implemented** | Unified Executive Dashboard (P&L, receivables, cashflow, snapshots) + full embedded `helmcraft-app` Studio (10-view fleet telemetry cockpit, 12-month cashflow forecast, running projects, sources audit, board briefing export) |
| Invoicing & Subscriptions (`billcraft` embedded) | **Implemented** | Full embedded `billcraft-app`: invoices, line items, recurring subscriptions, ebInterface XML, XRechnung/Peppol parties, SEPA, Paid/Overdue KPIs |
| Expense Tracking (`spendcraft` pillar) | **Implemented** | Log vendor expenses, categories, deductible flags, and category rollups |
| Contracts & Lifecycle (`contractcraft` embedded) | **Implemented** | Full embedded `contractcraft-app`: pipeline board, clause risk scanning, version redline diff, Ed25519 seals & tamper verification, renewal deadlines, templates |
| Clients & Customer Success (`gaincraft` embedded) | **Implemented** | Full embedded `gaincraft-app`: Accounts & Customer 360, health scores, CTA cockpit board, renewals radar, usage import, bus signals |
| Operations & Issue Tracking (`taskcraft` embedded) | **Implemented** | Full embedded `taskcraft-app` Workstation: Kanban Board with swimlanes & filters, Issues Table, Milestones & burn-up, Git Sync & commit linking, Audit Log, Inspector drawer (comments, labels, blockers/relations), and fleet Signals Dock |
| Support Helpdesk (`deskcraft` embedded) | **Implemented** | Full embedded `deskcraft-app`: ticket views, conversation & reply composer, status board, SLA/unhappy-customer radar, macros, email ingest |
| Bank Accounts & Cash (`moneycraft` pillar) | **Implemented** | Multi-account balances, cash reserve tracking, and balance adjustments |
| Assets & Equipment (`assetcraft` embedded) | **Implemented** | Full embedded `assetcraft-app`: hardware & software inventory, Austrian AfA linear depreciation cockpit, software licenses & seat assignment, expiries/deadlines, QR labels & barcodes |
| Recruiting & Hiring (`hirecraft` embedded) | **Implemented** | Full embedded `hirecraft-app`: job requisitions, candidate pipeline, interview scorecards, offers, hire-to-bus events |
| Team & Contractors (`teamcraft` + `hirecraft`) | **Implemented** | Member directory, roles, hourly rates, and active status toggle |
| Company Knowledge Base (`wikicraft` embedded) | **Implemented** | Full embedded `wikicraft-app` Studio: starter Company Handbook & SOPs, Markdown reader/editor, SQLite FTS5 full-text search, `[[wiki-links]]` & backlinks, ADR Matrix, GitHub Wiki sync, Static Site Export |
| Forms & NPS Surveys (`formcraft` embedded) | **Implemented** | Full embedded `formcraft-app`: intake/survey form designer, live responses, NPS & sentiment analytics, detractor routing |
| Catalog & Stock (`stockcraft` + `shopcraft`) | **Implemented** | SKU catalog, unit prices, and live stock adjustments |
| SQLite Persistence (`rusqlite`) | **Implemented** | Bundled SQLite store at `%LOCALAPPDATA%\smbcraft\smbcraft.db` (or `--db <PATH>`) |
| Universal Command Bus (`L1/L2/L3`) | **Implemented** | Single `Command::dispatch` shared by CLI (`--json`), MCP stdio (`2026-07-28`), and `egui` app |
| High-Contrast Themes & Locale | **Implemented** | WCAG AAA Light/Dark themes, `Ctrl+Wheel` zoom, `English`/`Deutsch` locale, `Ctrl+K` Command Palette |
| Timesheets (`timecraft`) | **Implemented** | Time per member against contracts or internal projects, valued at member rates; contract budget meters (used % of contract value); unbilled time billed into Draft invoices; role-aware money visibility; CLI `time`, 5 MCP tools, CSV export |
| Workflows (`flowcraft`) | **Implemented** | Stored, role-bound automations from the MCP tools: manual, schedule, condition and event triggers; query, condition, AI, compose, approval and tool steps; nothing writes before a person approves. Nine templates (payment reminders, month-end close, weekly briefing, runway alarm, low-stock reorder, SOP to tasks, stand-up digest, contract renewals, onboarding). App, `smbcraft-mcp flows ...` and MCP. No background scheduler: due workflows start on request. |
| Payment reminders | **Implemented** | Reminder level and date per invoice (`smb_record_reminder`); drafts come from the AI, sending email is up to you |
| ShopCraft link (craft-biz bus) | **Implemented** | Imports ShopCraft events from the `billcraft` and `stockcraft` inboxes: daily paid sales invoices per shop, wholesale invoices, stock by SKU, refund tasks; unhandled events rejected with a reason; events start workflows. On request, no background service. |
| Bookkeeping & Tax / VAT (`buchcraft` embedded) | **Implemented** | Full embedded `buchcraft-app`: double-entry ledger, Austrian U30 VAT prefill, bank CSV inbox, journal, balances, account ledger, storno, drafts approval |
| NSIS Current-User Installer | **Partial** | `installer/craft-installer.nsi` + `scripts/release.ps1` scaffold vendored; release build pending |

## Architecture (3-Tier Workspace Seam)

- **L1 (`smbcraft-core`)**: Pure-Rust domain models, SQLite store (`db.rs`), P&L/ledger summary, and `Command::dispatch`.
- **L2 (`smbcraft-mcp`)**: CLI-first `clap` binary (full read/write/search/CSV across all 11 pillars) and `mcp` JSON-RPC `2026-07-28` stdio server (`36` tools, `mcpb/manifest.json`; reference in HELP.md and `smbcraft-mcp tools`).
- **L3 (`smbcraft-app`)**: Native `eframe`/`egui` GPU desktop suite calling `smbcraft-core` directly in-process.

## Quick Start

```powershell
# Build & launch the desktop suite (or double-click start.bat)
.\start.ps1

# Run craft floor + headless app & CLI smoke checks
.\start.ps1 -Smoke

# Run verification gates
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace

# Run CLI or MCP stdio server
.\start.ps1 -Cli summary
.\start.ps1 -Mcp
```

## Licensing

Dual-licensed under `MIT OR Apache-2.0`. See [LICENSE-MIT](./LICENSE-MIT), [LICENSE-APACHE](./LICENSE-APACHE), [NOTICE](./NOTICE), and [ATTRIBUTION.md](./ATTRIBUTION.md).

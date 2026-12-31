# SMBCraft

Pure-Rust, local-first Small Business & Freelancer Backoffice Suite embedding **18 full standalone back-office craft applications** in-process, with a unified CLI + MCP `2026-07-28` command bus, live cross-DB executive telemetry, 10 DJCraft-inspired WCAG-checked skins, and SQLite (`rusqlite 0.43`) persistence.

SMBCraft consolidates complete small-business operations into a single 81 MB native GPU desktop workbench (`smbcraft-app`; the installer is 28 MB) and headless automation server (`smbcraft-mcp`) with zero Electron, zero cloud lock-in, and zero runtime dependencies.

![SMBCraft Executive Overview](docs/screenshots/00_overview_midnight.png)

> **User Guide & Owner's Manual**: Start with the task-oriented [**User Guide**](docs/guide/index.md), or download the offline [**EPUB 3 e-book**](https://github.com/sandraschi/smbcraft/releases/download/v0.4.0/smbcraft-manual-v0.4.0.epub) (Apple Books, Kindle, Kobo, Calibre) or [**Print-Ready A5 PDF**](https://github.com/sandraschi/smbcraft/releases/download/v0.4.0/smbcraft-manual-v0.4.0.pdf) ([source files](docs/booklet/)).
>
> **Explore every sub-app with screenshots and detailed descriptions:** [Sub-Apps Visual Guide (`docs/SUBAPPS.md`)](docs/SUBAPPS.md) | **Full Operator Manual & MCP Reference:** [HELP.md](HELP.md)

## Feature Matrix

| Capability | Status | Details |
|---|---|---|
| Executive Dashboard & Live Fleet Pulse | **Implemented** | Attention list of what is late, low or waiting (also `smbcraft-mcp attention` and MCP `smb_attention`); Real-time P&L rollup + clickable **Live Craft Fleet Pulse** reading live metrics from all online sibling craft DBs (`billcraft`, `spendcraft`, `gaincraft`, `taskcraft`, `deskcraft`, `stockcraft`, `assetcraft`, `teamcraft`, `hirecraft`) |
| Founding & Legal Desk (`setupcraft`) | **Implemented** | Start-here wizard for **Austria (AT)**, **UK**, and **US** covering Solo (`Einzelfirma / EPU`, `Sole Trader`, `Single-Member LLC`) and Startup with Mates (`FlexCo / FlexKapG`, `GmbH`, `UK Ltd`, `Multi-Member LLC`, `Delaware C-Corp`), interactive checklist, and one-click workspace bootstrap (`TaskCraft`, `WikiCraft`, `Jurisdiction`, `Currency`) |
| CEO & CFO Cockpit (`helmcraft` embedded) | **Implemented** | Unified Executive Dashboard + full embedded `helmcraft-app` Studio (10-view fleet telemetry cockpit, 12-month cashflow forecast, running projects, sources audit, board briefing export) |
| Invoicing & Subscriptions (`billcraft` embedded) | **Implemented** | Full embedded `billcraft-app`: invoices, line items, recurring subscriptions, ebInterface XML, XRechnung/Peppol parties, SEPA, Paid/Overdue KPIs + live overdue sidebar badge |
| Bookkeeping & Tax / VAT (`buchcraft` embedded) | **Implemented** | Full embedded `buchcraft-app`: double-entry ledger, Austrian U30 VAT prefill, bank CSV inbox, journal, balances, account ledger, storno, drafts approval |
| Expenses, Travel & SEPA (`spendcraft` embedded) | **Implemented** | Full embedded `spendcraft-app`: Claims Inbox, Austrian Fahrtenbuch mileage log, `§26 EStG` domestic/foreign per diem + UK AMAP/US IRS mileage calculators, ISO 20022 SEPA `pain.001` XML export + live pending claims badge |
| Wealth, Portfolio & Markets (`moneycraft` embedded) | **Implemented** | Full embedded `moneycraft-ui` (11 workspaces): Personal Wealth & Inflation Simulator, Sovereign Portfolio Ledger (FIFO + Austrian KESt), Market Terminal, Multi-Compare, Derivatives, Paper Trade, Auditor, Backtester, persisted to `moneycraft.db` |
| Clients & Customer Success (`gaincraft` embedded) | **Implemented** | Full embedded `gaincraft-app`: Accounts & Customer 360, health scores, CTA cockpit board, renewals radar, usage import, live ARR in top bar |
| Contracts & Lifecycle (`contractcraft` embedded) | **Implemented** | Full embedded `contractcraft-app`: pipeline board, clause risk scanning, version redline diff, Ed25519 seals & tamper verification, renewal deadlines, templates |
| Assets & Equipment (`assetcraft` embedded) | **Implemented** | Full embedded `assetcraft-app`: hardware & software inventory, Austrian AfA linear depreciation cockpit, software licenses & seat assignment, expiries/deadlines, QR labels & barcodes |
| Catalog & Warehouse Stock (`stockcraft` embedded) | **Implemented** | Full embedded `stockcraft-app`: moving-average valuation, receive/issue/transfer/storno, lot & MHD expiry, pick lists, Inventur stocktaking, USB-HID barcode scanning + live low-stock badge |
| Omnichannel POS & Storefront (`shopcraft` embedded) | **Implemented** | Full embedded `shopcraft-app`: Retail POS (shifts, Z-Bon, 42-col ESC/POS receipts, hours, calendar, roster), Webshop, Amazon, Subscriptions, Digital Vault, Wholesale, Box Office, and Rental Fleet |
| Operations & Issue Tracking (`taskcraft` embedded) | **Implemented** | Full embedded `taskcraft-app`: Kanban Board with swimlanes & filters, Issues Table, Milestones & burn-up, Git Sync & commit linking, Audit Log, Inspector drawer + live open-issues badge |
| Support Helpdesk (`deskcraft` embedded) | **Implemented** | Full embedded `deskcraft-app`: ticket views, conversation & reply composer, status board, SLA/unhappy-customer radar, macros, email ingest + live open-tickets badge |
| Time, Leave & KV HR (`teamcraft` embedded) | **Implemented** | Full embedded `teamcraft-app`: Time Clock, Austrian AZG section 26 timesheet, absence calendar, Leave Approval Kanban, balances, capacity, AZG findings, KV minimum wage check + SMBCraft RBAC Onboarding & Employee Card |
| Recruiting & Hiring (`hirecraft` embedded) | **Implemented** | Full embedded `hirecraft-app`: job requisitions, candidate pipeline, interview scorecards, offers, hire-to-bus events + live open-reqs badge |
| Company Knowledge Base (`wikicraft` embedded) | **Implemented** | Full embedded `wikicraft-app`: seeded Company Handbook & SOPs, Markdown reader/editor, SQLite FTS5 full-text search, `[[wiki-links]]` & backlinks, ADR Matrix, GitHub Wiki sync, Static Site Export |
| Forms & NPS Surveys (`formcraft` embedded) | **Implemented** | Full embedded `formcraft-app`: intake/survey form designer, live responses, NPS & sentiment analytics, detractor routing |
| DJCraft-Inspired Skin Engine & UX | **Implemented** | **10 WCAG 2 contrast-verified skins** (`Midnight`, `Daylight`, `Fjord`, `Sakura`, `Ember`, `Carbon Studio`, `Starship Console`, `Baroque Velvet & Gold`, `Synthwave Outrun`, `High Contrast`), card shadows/glows/brackets/filigree, vector backdrops, Sun/Moon quick-toggle, 5-domain accordion sidebar, `Ctrl+Wheel` zoom, `English`/`Deutsch` locale |
| Global `Ctrl+K` Palette & Cross-App Search | **Implemented** | Command palette (word search in any order, full arrow-key use, undo/redo) + live read-only record search across `WikiCraft`, `GainCraft`, `BillCraft`, `TaskCraft`, `DeskCraft`, and `StockCraft` (RBAC-filtered) |
| Live-Grounded AI Assistant | **Implemented** | Local (Ollama, LM Studio) or cloud OpenAI-compatible chat grounded in SMBCraft + live metrics from all online embedded craft DBs; zero stored API keys |
| Timesheets (`timecraft`) | **Implemented** | Time per member against contracts or internal projects, valued at member rates; contract budget meters; unbilled time billed into BillCraft (one `timesheet.approved` per rate; a Draft invoice in SMBCraft when unlinked); role-aware money visibility; CLI `time`, 5 MCP tools, CSV export |
| Workflows (`flowcraft`) | **Implemented** | Stored, role-bound automations from the MCP tools: manual, schedule, condition and event triggers; query, condition, AI, compose, approval and tool steps; nothing writes before a person approves. Nine templates included. |
| Payment reminders | **Implemented** | Reminder level and date per invoice (`smb_record_reminder`); drafts come from the AI, sending email is up to you |
| ShopCraft link (craft-biz bus) | **Implemented** | The embedded crafts drain their own inboxes: BillCraft books each paid ShopCraft order as an invoice (wholesale orders due in 30 days, refunds cancel the invoice and file a TaskCraft task), StockCraft moves stock for shop sales and returns. **FlowCraft > Craft bus** shows waiting, applied and rejected events per craft with the rejection reasons, and **Watch now** starts workflows for applied events. |
| Linked mode (one source of truth) | **Implemented** | Running on a real database, SMBCraft reads and writes the embedded crafts' own data: invoices in BillCraft, tasks in TaskCraft, products and stock in StockCraft, expenses as BuchCraft draft bookings for the bookkeeper to approve, contracts as ContractCraft drafts to review, seal and execute there, through each craft's own store. Summary, cockpit, dashboard, lists, exports, assistant and workflows all show that data. Headless demo and tests keep SMBCraft's own records. |
| SQLite Persistence (`rusqlite 0.43`) | **Implemented** | Bundled SQLite store at `%LOCALAPPDATA%\smbcraft\smbcraft.db` (or `--db <PATH>`), sharing sibling DBs with standalone craft apps; unified `File > Seed All Craft DBs (Demo Company)` |
| Universal Command Bus (`L1/L2/L3`) | **Implemented** | Single `Command::dispatch` shared by CLI (`--json`), MCP stdio (`2026-07-28`), and `egui` app |
| NSIS Current-User Installer | **Implemented** | `smbcraft-<version>-setup.exe` on every [release](https://github.com/sandraschi/smbcraft/releases) (built by `installer/craft-installer.nsi` + `scripts/release.ps1`): installs per user without admin rights, keeps your data on uninstall. Not code-signed, so Windows SmartScreen warns on first run. No update check. |
| Two programs on one database | **Implemented** | Each save is counted. The app, the CLI and the MCP server refuse to save over changes they have not loaded, instead of erasing them; the MCP server loads the current data before every request. |
| Backup and restore of all databases | **Implemented** | SetupCraft > Backup: encrypted daily copies of all craft databases to a second device and to a restic REST server elsewhere, a weekly restore test, a printed recovery key, and restore on this or a new PC. CLI `smbcraft-mcp backup`, MCP `smb_backup_status`. The server path is tested against rest-server 0.15.0 with `--append-only`, and restic 0.20.0 reads the copies. See [HELP](HELP.md#backup-and-restore) for what is not covered. |
| Empty company on first run | **Implemented** | A new database is an empty company. The first start asks "Start my company" (SetupCraft) or "Explore the demo"; demo records carry a DEMO badge in the top bar until you start your own company. The CLI and MCP server also start empty. |

## Architecture (3-Tier Workspace Seam)

- **L1 (`smbcraft-core`)**: Pure-Rust domain models, SQLite store (`db.rs`), P&L/ledger summary, RBAC, workflows, craft-bus watch (`shopbus.rs`), linked views onto the embedded crafts (`billing.rs` via `billcraft-core`, `tasking.rs` via `taskcraft-store`, `stocking.rs` via `stockcraft-core`), omnibus fleet telemetry (`fleet.rs`), and `Command::dispatch`.
- **L2 (`smbcraft-mcp`)**: CLI-first `clap` binary (full read/write/search/CSV + `fleet status|search|crafts` + `setup guide|bootstrap` + `cap-table list|add|remove`) and `mcp` JSON-RPC `2026-07-28` stdio server (`73` tools: the 70 typed tools, the app tool, `smb_commands` and `smb_execute`; `mcpb/manifest.json`; reference in [HELP.md](HELP.md) and `smbcraft-mcp tools`).
- **L3 (`smbcraft-app`)**: Native `eframe`/`egui 0.37` GPU desktop suite embedding all 18 `<craft>-app` / `moneycraft-ui` / `setupcraft` library crates in-process, with unified read-only cross-DB telemetry (`live_metrics.rs`), `--skin` / `--page` launch flags, and DJCraft-inspired skin engine (`ui/theme.rs`).

## Install

1. Download `smbcraft-<version>-setup.exe` from the [latest release](https://github.com/sandraschi/smbcraft/releases/latest) and run it. It installs for your user only, to `%LOCALAPPDATA%\Programs\SMBCraft`, and needs no admin rights. The installer is not code-signed: Windows SmartScreen shows a warning, choose "More info" and "Run anyway". The release also has a portable zip and `SHA256SUMS.txt` to check the download.
2. Start SMBCraft from the Start menu. A new installation is an empty company and asks whether to start your own or explore the demo company "Vienna Studio". While the demo is loaded the top bar shows DEMO; nothing in it is yours.
3. Your data: SMBCraft's own records are in `%LOCALAPPDATA%\smbcraft\smbcraft.db`. Each embedded app (BillCraft, BuchCraft, StockCraft ...) keeps its own database in its own default folder under `%LOCALAPPDATA%`. Set up **SetupCraft > Backup** to keep encrypted copies of all of them.
4. Uninstall from Windows Settings. Your data stays where it is.

SMBCraft has not been used for a real company's books yet. Treat every tax figure and export as a draft to check with your accountant.

## Quick Start (from source)

Building needs the Rust toolchain and the embedded apps' repositories cloned next to this one (`..\billcraft`, `..\buchcraft` and the others in `crates/smbcraft-app/Cargo.toml`): they are path dependencies, so this repository alone does not build.

```powershell
# Build & launch the desktop suite (or double-click start.bat)
.\start.ps1

# Build optimized standalone release executable and jump straight to a craft/skin
cargo build --release -p smbcraft-app
.\target\release\smbcraft-app.exe --skin starship --page billcraft

# Run headless app & CLI smoke checks
.\start.ps1 -Smoke

# Run full verification gates (200+ tests + strict clippy)
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace

# Run CLI, omnibus fleet inspection, or MCP stdio server
.\start.ps1 -Cli summary
.\start.ps1 -Cli fleet crafts
.\start.ps1 -Cli fleet status
.\start.ps1 -Cli fleet search demo
.\start.ps1 -Mcp
```

> **First run tip:** Open `File > Seed All Craft DBs (Demo Company)` to populate SMBCraft and 8 embedded craft databases (`GainCraft`, `ContractCraft`, `DeskCraft`, `StockCraft`, `TeamCraft`, `BillCraft`, `SpendCraft`, `HireCraft`) in one click.

## Documentation

- **Owner's Manual Booklet**: [EPUB 3 e-book](docs/booklet/smbcraft-manual-v0.4.0.epub) · [Print-Ready A5 PDF](docs/booklet/smbcraft-manual-v0.4.0.pdf) · [`.designcraft` source](docs/booklet/smbcraft-manual-v0.4.0.designcraft)
- **Domain Sub-README Stack**:
  - [01. Executive Cockpit & Founding Desk (`HelmCraft` + `SetupCraft`)](docs/01_helmcraft_and_setupcraft.md)
  - [02. Invoicing & Double-Entry Bookkeeping (`BillCraft` + `BuchCraft`)](docs/02_billcraft_and_buchcraft.md)
  - [03. Expenses, Travel, SEPA & Wealth (`SpendCraft` + `MoneyCraft`)](docs/03_spendcraft_and_moneycraft.md)
  - [04. Clients, Contracts & Timesheets (`GainCraft` + `ContractCraft` + `TimeCraft`)](docs/04_gaincraft_and_contractcraft.md)
  - [05. Assets, Warehouse Stock & Omnichannel POS (`AssetCraft` + `StockCraft` + `ShopCraft`)](docs/05_stockcraft_assetcraft_shopcraft.md)
  - [06. Operations, Issues & Support Helpdesk (`TaskCraft` + `DeskCraft`)](docs/06_taskcraft_and_deskcraft.md)
  - [07. People, Recruiting, Knowledge & Surveys (`TeamCraft` + `HireCraft` + `WikiCraft` + `FormCraft`)](docs/07_teamcraft_hirecraft_wikicraft_formcraft.md)
  - [08. Workflows, Grounded AI, Skins & 72-Tool MCP Bus](docs/08_workflows_ai_skins_and_mcp.md)
  - [09. Gesellschafter-Verrechnungskonto Watch (planned, § 8 Abs. 2a KStG)](docs/09_verrechnungskonto.md)
- [Sub-Apps Visual Guide (`docs/SUBAPPS.md`)](docs/SUBAPPS.md) - Screenshots and detailed guides for the embedded apps, Workflows, AI Assistant, and the 10-skin gallery.
- [Operator Manual & MCP Reference (`HELP.md`)](HELP.md) - Roles (RBAC), CLI reference, Timesheets, Workflows, and the 70 typed MCP tools.
- Crate sub-READMEs: [`smbcraft-core`](crates/smbcraft-core/README.md) · [`smbcraft-ai`](crates/smbcraft-ai/README.md) · [`smbcraft-mcp`](crates/smbcraft-mcp/README.md) · [`smbcraft-app`](crates/smbcraft-app/README.md)
- [Changelog (`CHANGELOG.md`)](CHANGELOG.md) - Release history and integration milestones.
- [1970s promo poster (`assets/poster_70s.svg`)](assets/poster_70s.svg) - Printable SVG poster (1200x1800).

## Licensing

Dual-licensed under `MIT OR Apache-2.0`. See [LICENSE-MIT](./LICENSE-MIT), [LICENSE-APACHE](./LICENSE-APACHE), [NOTICE](./NOTICE), and [ATTRIBUTION.md](./ATTRIBUTION.md).

## Product Requirements

- [Product Requirements Document (PRD)](docs/PRD.md) - plain-language overview (Part 1) and engineering specification (Part 2).

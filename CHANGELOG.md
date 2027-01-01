# Changelog

## 0.6.0 - 2027-01-01

- Your company's address, VAT id, bank account and legal form can be set from SMBCraft (`smb_set_company_details`, `smbcraft-mcp company`), and so can a client's address and VAT id (`smb_set_client_address`, `smbcraft-mcp client-address`). Before, an invoice could not be issued until both were typed into BillCraft's own pages. `smb_company_details` shows what is stored and what is still missing.. A corrected client address also reaches the drafts that already use the old one.
- Draft invoices no longer count as Outstanding, as risks in the cockpit or in the receivables aging. Only sent invoices are owed.
- An invoice names its tax: 20 %, 13 %, 10 %, reverse charge, intra-EU supply or export, and the amount can be entered net (`tax`, `net`). Before, every invoice was the gross amount with 20 % Austrian VAT, also one to a business abroad. An exempt small business gets invoices without VAT. BillCraft's warnings, such as Austrian VAT for a business abroad, are shown with the new invoice.
- An expense gets its tax from the category and the vendor's country, or from `tax`: travel is booked to a travel account with 10 %, a service from abroad as reverse charge, goods from another EU country as an intra-EU acquisition. Before, a train ticket went to office supplies with 20 % and a foreign subscription was booked like an Austrian bill. The result says which tax was taken and why. A bill from abroad in a category SMBCraft does not know is refused until you name the tax, and an exempt small business deducts no input tax.
- SMBCraft's own VAT summary export (AT UVA / BMD) and its own ebInterface export are gone. Both assumed 20 % on everything and did not agree with the books. The VAT return and the journal export are in BuchCraft, e-invoices in BillCraft.
- Messages from BillCraft start with the point, not with "Store error: Validation error:", and name the command that fixes them.
- `smbcraft-mcp` built for debugging started with a stack overflow once the command set grew; the work now runs on a thread with a larger stack.
- "Connect AI Assistants" could break the `config.toml` of Codex when SMBCraft was already entered there with quotes or in an inline table. On Linux and macOS a private settings file of an AI client stays private and keeps its owner, and a linked one stays a link.
- A dark skin stays readable when Windows is in light mode, and a light one in dark mode.
- `zbus` 5.19.3 (Linux) closes RUSTSEC-2026-0752.

## 0.5.2 - 2026-12-31

- The programs start on a Windows without the Visual C++ runtime. Before, they needed `VCRUNTIME140.dll` and did not start on a fresh Windows.
- No black console window beside the app.
- A user guide (`docs/guide`).
- The space skin is now called "Starship Console". It looks the same, and your settings stay.
- Workflows and billing no longer give away more than the role may see: cost and profit in contract budgets, hourly rates after billing time, the content of bus events for crafts the role may not see, and what is in a run after rejecting it or while it waits. Timesheets no longer name clients to Stockroom and HR.
- Starting the company over no longer makes SMBCraft forget which bus events it has handled. In 0.5.1 and older, workflows could start a second time for events of the last 24 hours.
- Undo no longer brings back a workflow run that had finished and was dropped from the list. It could have been approved a second time.
- What one person's time is worth shows only to roles that see the team. Finance and Bookkeeper could work out hourly rates from it before. They still see the total per client and per contract.
- For the coming SMBCraft server: the company as a role may see it. Lists a role may not view are left out, and roles without team rights get only the names of team members.
- With a saved zoom other than 100% the first frame was laid out for a window of up to 14286 points instead of the real one. The saved zoom is applied once the window has its size.

## 0.5.1 - 2026-12-26

- Three new roles: Bookkeeper (`bookkeeper`), HR (`hr`) and Tax adviser (`tax_adviser`). The Tax adviser sees the figures and changes none of SMBCraft's own records. Roles do not reach inside the embedded crafts yet: whoever may open a craft's page can still edit there. SMBCraft 0.5.0 and older show a member with one of these roles as Operations.
- **Security:** agents over MCP can no longer approve workflow runs or clear all records. Up to 0.5.0, `smb_execute` ran `approve_run` and `reset_demo_seed` for an agent whose role allowed it, and `smb_founding_bootstrap` took `reset_demo`. Both stay available to a person in the window and on the command line.
- Undo and redo need every permission the change itself needed. Workflow runs and the bus history stay as they are, so an approval counts once and an event starts its workflows once. A viewer could undo anybody's last change before. Time handed to BillCraft can no longer be unlocked by undo; it could have been billed twice. For that, billing time to BillCraft clears the undo history. Importing from SetupCraft is always an undo step of its own.
- A refused change no longer clears redo.
- The assistant sends the figures of the embedded crafts only if the active role may see them, and "What the model sees" shows them too. The menu entry Refresh P&L Summary shows only to roles with the overview.
- Assigning hardware while onboarding needs the right to change assets.
- Starting a company, importing from SetupCraft, and changing the country, currency or shareholders are for the CEO. Operations could do this before. The list of shareholders, its CSV export and its part of the assistant's context show only to roles that see the team, so Finance no longer gets them.
- Fleet status, fleet search and `fleet crafts` leave out crafts the role may not see. Figures are left out, not shown as zero. The bus counts and history follow the same rule.
- Recording what the crafts did on the bus (`smb_bus_watch`, Sync Craft Bus) needs a role that may edit workflows, because it starts workflows.
- The database has a table for who changed what, written together with the change. Nothing fills it yet: the SMBCraft server will.

## 0.5.0 - 2026-12-24

- The sidebar, crafts, menus, filter, skin and layout pickers, welcome screen and command palette have stable automation ids, so screen readers and UI tests can address them. Two tests keep them there.
- Backup and restore of all databases (SetupCraft > Backup): encrypted daily copies to a second device and to a restic REST server elsewhere, a weekly restore test of each copy, a recovery key to print, and restore with a safety copy, also on a new PC. Problems show in the attention list. Also as `smbcraft-mcp backup` and the read-only MCP tool `smb_backup_status` (73 tools).
- Shared window library updated to craft-biz v0.3.11, together with all embedded crafts. StockCraft's Inventory page has sortable columns, Copy CSV and a detail pane.
- Two programs on one database no longer erase each other's work. Every save is counted; the app, the CLI and the MCP server refuse to save over changes they have not loaded. The MCP server loads the current data before each request and writes nothing for read-only requests. When the app's save is refused it loads the current data and asks you to repeat the last change.
- A database that cannot be opened is never replaced by the demo. `smbcraft-mcp` exits with an error; the app shows the demo company, says so, and saves nowhere.
- A change that could not be saved is reported as an error: the MCP tool call fails and the change is dropped, and CLI commands exit with code 1.
- A new database starts as an empty company. The first start asks "Start my company" or "Explore the demo". Demo records show a DEMO badge in the top bar. The CLI and MCP server also start empty, so examples that use demo ids need the demo loaded first.
- Importing your company from SetupCraft now removes the demo's records, such as its bank balance of EUR 24,650 and its two assets. They used to stay in your company. Records you added yourself stay, and undo brings the demo back.
- Starting a company over the demo now also removes the demo's team members, time entries, reminders and workflow runs.
- A BillCraft, BuchCraft, ContractCraft, StockCraft or TaskCraft database that is damaged or cannot be read is no longer shown as "no records" or EUR 0.00. Commands and MCP tools that need it fail and name it, the Overview says "Unreadable", the attention list has an urgent item, workflow conditions do not fire on the missing figures, and the assistant is told they are unknown. A craft that has not been used yet still reads as empty.
- Companies outside Austria, or with a currency other than EUR, no longer get EUR invoices with 20% Austrian VAT or expenses booked on Austrian accounts. SMBCraft keeps their invoices and expenses itself: in the company's currency, the amount as entered, no tax calculated. Records such a company already has in BillCraft or BuchCraft stay there, are not added to its figures, and are named in the attention list. The BillCraft and BuchCraft pages say that they work in EUR with Austrian VAT only.
- `smbcraft-mcp` commands that print an error now always exit with code 1.
- README has an Install section and corrected figures (72 MB app, 24 MB installer, 18 embedded apps, 72 MCP tools). The Storytold checklist no longer claims a fresh-clone build.

## 0.4.0 - 2026-12-22

- MCP server: the protocol version is negotiated with the client instead of being hardcoded, so clients on an older protocol can connect.
- Installer: asks you to close a running app before installing or uninstalling.

Added

- Attention list: what is late, low or waiting, most urgent first (overdue invoices, short
  runway, working-time findings, waiting workflows, expired and expiring contracts, low stock,
  open claims, leave requests and more). Same list on the Overview, as `smbcraft-mcp attention`,
  as the MCP tool `smb_attention` and in the assistant's context.
- Undo and redo by keyboard: `Ctrl+Z`, `Ctrl+Y` or `Ctrl+Shift+Z`. In a text field the keys
  still undo the typing.
- Command palette: matches words in any order, best match first; works by arrow keys; has undo,
  redo, bus sync and live refresh; shows no pages the role may not open.
- SetupCraft is embedded and replaces SMBCraft's own founding desk.

Changed

- Overview: figures, then the attention list beside the cash flow, then one tile per embedded
  craft. Page buttons sit in the page header.
- Sidebar entries fill the width and waiting items are counted in pills. Skin and layout pickers
  moved from the top bar to the status bar. Amounts are grouped in the chosen language's style.
- Loading demo data asks first and saves a dated copy of SMBCraft's own database.

Fixed

- Runway used all expenses ever logged as one month of spending; it now uses the average of the
  last 90 days.
- Two records created in quick succession could get the same id.
- Screenshots of the documentation: 10 of 26 were taken without the app's styling. All are retaken.
  The [sub-app guide](docs/SUBAPPS.md) has 29 more views and covers DealCraft, ShopCraft and
  SetupCraft.
- Live ticket, asset, issue and wiki counts read columns that the crafts had renamed.
- Onboarding steps of a new team member are created in TaskCraft in linked mode.
- An unknown asset is refused; contracts without a date renew in a year and not on a fixed day.
- CSV exports quote carriage returns. A mistyped hourly rate is reported and not saved as zero.
- A failed save is shown until it succeeds. Figures from the embedded crafts no longer go stale.
- Draft invoices no longer count as late in the receivables aging.
- The track of rings and donut charts lies under its arc.

Docs

- Docs: planned Gesellschafter-Verrechnungskonto watch for Austrian § 8 Abs. 2a KStG (deemed distribution above EUR 50,000 at the Bilanzstichtag, fiscal years ending from 2027). New `docs/09_verrechnungskonto.md`, PRD section 5a, README doc stack entry, cross-link in `docs/02_billcraft_and_buchcraft.md`. Design only; no code changed.

## 0.3.2 - 2026-12-14

- BillCraft 0.2.0 inside: invoices get a running number only when issued and are locked
  afterwards; issuing checks the § 11 UStG fields; corrections go through a Storno.
- Billing: SMBCraft drafts in BillCraft set the supply date (today, editable) and use
  BillCraft's gross prices, so the invoiced total is exactly the amount entered instead of a
  rounded net times 1.2. SMBCraft clients have no postal address: above EUR 400 gross, enter
  the customer address in BillCraft before sending (the linked test checks the refusal and
  the send afterwards).
- Founding guide: the Austrian GmbH entry states the EUR 10,000 / 5,000 minimum capital in
  force since 1 January 2024 (GesRAEG 2023) and no longer offers the abolished
  gruendungsprivilegierte GmbH.
- Build: craft-biz, craft-biz-ui, craft-host and craft-fonts come from the craft-biz
  repository at tag v0.3.0, so a fresh clone builds without a craft-biz checkout next to it.

## 0.3.1 - 2026-12-12

- Fix: the ARR / receivables / overdue readout in the menu bar no longer runs over the Help
  menu at 1280 px and below (`fits_in_bar`; test `top_bar_readout_never_runs_into_the_menus`).
  All 24 screenshots retaken with `capture_doc_screenshots`.
- Security: `rsa` 0.10 through BillCraft (RUSTSEC-2023-0071), `curve25519-dalek` 5.1 through
  ContractCraft (RUSTSEC-2026-0620), `p521` 0.14.1 (RUSTSEC-2026-0662), `serde_json` 1.0.157
  (RUSTSEC-2026-0649, RUSTSEC-2026-0650). `deny.toml` allows the fleet's own craft-biz and
  egui_gantt git sources. `cargo deny check` is clean.
- Build: transitional `[patch]` that sends craft-biz git references to the sibling checkout,
  so the suite keeps one copy of craft-biz while embedded crafts move to a pinned tag.

## 0.3.0 - 2026-12-12

Changes since v0.2.0 (commit subjects, newest first):

- i18n(smbcraft): wire catalogs and command registry into app, core and MCP server
- i18n(smbcraft): add TSV catalogs, command registry source and gate docs
- i18n(smbcraft-app): category headers and Insert menu labels through loc.t
- i18n(smbcraft-app): pass the language to embedded TaskCraft
- i18n(smbcraft-app): German for the menus, dialogs, Help, setup and funding pages
- ci: clone dealcraft next to smbcraft
- style: cargo fmt for onboarding.rs

## 0.2.0 - 2026-12-08

Changes since v0.1.0 (commit subjects, newest first):

- docs(readme): link Product Requirements Document (docs/PRD.md)
- docs(prd): add human-readable Part 1 per Two-Part PRD Standard
- docs: add llms.txt index for LLM agents
- feat(onboarding): import setupcraft package to SQLite DB and drain company.onboarded from SMB bus
- feat(tier2,tier3): add startup/UVA/BMD/ebInterface exports, BOM-to-runway link, bus flows, AI grounding, and UI tests
- feat(tier1,dealcraft): embed DealCraft (19th craft), add PRD, manifest hygiene, and NSIS build log
- docs(booklet): add DesignCraft A5 PDF + EPUB 3 Owner's Manual and vendored builder
- docs: add 8 domain sub-READMEs covering all 18 embedded SMBCraft apps and link manuals
- style(smbcraft-app): cargo fmt setup.rs (CI red on fmt --check since 3 Dec)
- feat(setup,helm): add 14x employer cost, convertible dilution, grant directory, and 1-click bus sync
- feat(smbcraft-core): contracts are ContractCraft drafts when linked
- fix(start): make PowerShell 5.1 find its own modules again
- feat(smbcraft-core): expenses become BuchCraft draft bookings when linked
- feat(smbcraft-core): products and stock live in StockCraft when linked; docs
- feat(smbcraft-core): tasks are TaskCraft issues when linked
- feat(smbcraft-core): invoices live in BillCraft when linked
- feat(smbcraft): watch the craft bus instead of draining it; link to the embedded crafts
- fix(smbcraft-app): check every embedded craft's UI text against the bundled fonts
- docs: add 1970s promo poster (assets/poster_70s.svg); HELP.md Functions heading for craft-floor gate
- ci: check out the sibling craft repos SMBCraft embeds

## [Unreleased]

### Added
- Contracts as ContractCraft drafts when linked: `smb_add_contract` drafts a contract in ContractCraft's store (client as counterparty, annual value, fixed term to the renewal date, placeholder text) for review, sealing and execution there; `smb_complete_contract` expires an executed contract and refuses drafts; every contract read (summary, cockpit, search, exports, insights, assistant, timesheets and the renewing-contracts workflow source) shows ContractCraft's contracts, statuses mapped and cancelled ones left out. `smb_add_contract` gains the `renewal_date` argument the CLI already had. Search now also reads linked invoices, expenses and tasks. smbcraft-core now depends on contractcraft-store and contractcraft-core.
- Expenses as BuchCraft draft bookings when linked: `smb_add_expense` makes a draft on the purchase-invoice book against the bank account (EKR account by category, input VAT split off when deductible, EKR chart seeded into an empty ledger) for the bookkeeper to approve; `smb_delete_expense` discards a draft or reverses a booked entry; expense reads show booked expense lines and open SMBCraft drafts at net. SpendCraft is deliberately not used (employee claims only). smbcraft-core now depends on buchcraft-store.
- Products and stock in StockCraft when linked: `smb_add_product` and `smb_adjust_stock` go through stockcraft-core's store on `stockcraft.db` (SKU as id, goods receipts at the moving-average cost, goods out refused below zero), and product reads (summary, cockpit low-stock risks, list, CSV export, assistant) show StockCraft's items with the average unit cost as price. smbcraft-core now depends on stockcraft-core.

### Changed
- Docs: README feature table and architecture, HELP (TimeCraft billing, FlowCraft craft bus, linked mode for invoices, tasks and stock, linked ids, tips) and `docs/SUBAPPS.md` describe the craft bus and linked mode instead of SMBCraft's former shop import.
- Tasks in TaskCraft when linked: `smb_add_task`, `smb_request_task` and `smb_toggle_task` go through taskcraft-store's tracker on `taskcraft.db` (first project or a new `SMB` one, TaskCraft history and blockers), and every task read (summary, cockpit, dashboard, list, CSV export, assistant) shows TaskCraft's issues. `smb_request_task` no longer goes through TaskCraft's bus inbox, so the issue key comes back at once. smbcraft-core now depends on taskcraft-store.
- Invoices in BillCraft when linked: `smb_add_invoice`, `smb_send_invoice`, `smb_mark_invoice_paid` go through billcraft-core's service on `billcraft.db` (gross amounts with 20% VAT, BillCraft's retention stamps and GainCraft notices), and every invoice read (summary, cockpit, insights, CSV export, assistant, list) shows BillCraft's invoices. smbcraft-core now depends on billcraft-core and craft-biz.
- Craft bus instead of SMBCraft's own shop import: the embedded crafts drain their own inboxes (BillCraft books ShopCraft orders, StockCraft moves stock, TaskCraft files `task.requested`), and SMBCraft watches their `done/` and `failed/` folders. FlowCraft > Craft bus shows waiting, applied and rejected events per craft with rejection reasons; **Watch now** (`smbcraft-mcp bus watch`, `smb_bus_watch`) records them and starts workflows for applied kinds. `smb_shop_inbox` and `smb_import_shop_events` are replaced by `smb_bus_status` and `smb_bus_watch`; `smbcraft-mcp shop` still works as an alias of `bus`.
- Linked mode (app and MCP server on a real database): workflow sources and condition metrics read BillCraft, StockCraft and TaskCraft databases read-only; `smb_request_task` (used by every task template) sends TaskCraft a `task.requested`; Bill time sends BillCraft one `timesheet.approved` per rate; reminders for BillCraft invoices are kept by SMBCraft.
- TimeCraft week grid (now the first TimeCraft page): people and contracts by Monday to Sunday, hours typed into cells, row, day and week totals, week navigation, billed cells marked, future days read-only; edits go through LogTime and DeleteTimeEntry.
- Workflow editor as a step chain (numbered markers on a line, approval gates as diamonds, writing tools in red, the failing step ringed, only the selected step opened, new steps inserted after the selection) and a progress strip on runs (done, waiting, halted, pending), with the log folded away.
- Cost rates per team member beside the billing rate (employee card, `smb_set_member_rates`): contract budgets now show cost, profit and margin to roles that see the team, flagged as estimated while someone has no cost rate. A waiting-runs counter in the top bar and on FlowCraft in the sidebar opens the runs that need approval or AI answers.
- Timesheets (TimeCraft): log time per member on a contract or internally (durations like 1:30, 1.5, 90m), contract budget meters (time value against contract value), unbilled time per client billed into one Draft invoice that locks the entries, hours for every timesheet role and money only for roles that see the team or invoices. New permissions ViewTime/EditTime (Finance reads, Operations and Stockroom log). Workflow sources `unbilled_time` and `contract_budget`, templates `bill_unbilled_time` and `contract_budget_watch`; CLI `time`; MCP `smb_log_time`, `smb_list_time`, `smb_delete_time_entry`, `smb_time_summary`, `smb_bill_time`; CSV export `time`; demo entries.
- ShopCraft link: SMBCraft reads ShopCraft's events from the craft-biz file bus (`billcraft` and `stockcraft` inboxes; protocol reimplemented and kept compatible by tests, checked end to end against ShopCraft's web shop). Paid orders become one paid sales invoice per shop and day, wholesale invoices Sent invoices, sold stock moves by SKU, refunds become tasks, unhandled events are rejected with a reason. Applied events start workflows (`order.paid`, `stock.low`, ...). FlowCraft > Shop inbox page, `smbcraft-mcp shop status|import`, `smb_shop_inbox`, `smb_import_shop_events`.
- Workflows (FlowCraft): stored automations that run as a role, with manual, schedule, condition and event triggers and query, condition, AI, compose, approval and tool steps. A run pauses at approval steps (nothing writes before a person approves; agents over MCP cannot approve) and at AI steps (answered by the configured provider on a worker thread, by hand, or by the calling agent). Nine templates for CEO, bookkeeper, task supervisor and HR. Desktop pages for workflows (editor), runs (review, approve, answer) and templates; `smbcraft-mcp flows ...`; 14 MCP tools; HELP.md Workflows section; German labels.
- Payment reminder level and date per invoice (`RecordReminder`, `smb_record_reminder`).
### Fixed
- Two characters the bundled font lacks (an ellipsis when cutting step and chart labels, a bullet in the waiting counter) made egui panic when drawn; replaced, and a test now checks every UI string and the German catalog.
- New expenses were always dated 2026-11-22 and invoices without a due date got 2026-12-31; they now use today and today + 30 days.
- MCP tool catalog (`smbcraft_core::tools`) as the single source for the server's `tools/list` schema, the new `smbcraft-mcp tools [--markdown]` reference, the HELP.md MCP Server section, the `.mcpb` manifest (now all 36 tools) and a new Help > MCP Server tab with setup, roles, filter, per-tool arguments, role badges and copyable examples. Tests run every documented example and check documented roles against enforcement, so the docs cannot drift.
- Desktop shell rebuilt around per-craft modules (`SubApp`): hierarchical navigation, six WCAG-checked skins (Midnight, Daylight, Fjord, Sakura, Ember, High Contrast), four layouts (Sidebar, Tabs, Rail, Split), painter-drawn charts, and view settings saved as `<db>.ui.json`.
- AI assistant: grounded chat in the desktop app plus an AI Provider page (Ollama, LM Studio, DeepSeek, OpenAI, OpenRouter, Anthropic or any OpenAI-compatible endpoint) over `craft-ai` from storytold/craft-libs. Keys are read from a named environment variable and never stored; settings live in `<db>.ai.json`, shared with the CLI.
- `smbcraft-ai` crate (provider presets, settings, prompt grounding, worker threads).
- Core `Command::Insights` (monthly cash flow, receivables aging, rollups) and `Command::AssistantContext` (role-filtered business context), with CLI `insights`, `context`, `ask`, `ai-models`, `ai-settings` and MCP tools `smb_insights`, `smb_assistant_context` (36 tools).
- Interface translations through `craft-i18n`: German moved from inline strings to the pre-cutover catalog `i18n/de.tsv` (223 rows); `build.rs` embeds a craft-i18n checkout when `CRAFT_I18N_DIR` is set.

### Changed
- `rusqlite` 0.40 -> 0.43 (bundled SQLite 3.54, fixes RUSTSEC-2026-0459).
- `deny.toml`: `unmaintained` takes a scope in cargo-deny 0.18+; chrono's unmaintained advisory is ignored with a reason (AGENTS.md rule 12 requires chrono).

## [0.1.0] - 2026-11-22

### Added
- Initial 3-tier Pure-Rust umbrella workspace (`smbcraft-core`, `smbcraft-mcp`, `smbcraft-app`).
- L1 SQLite-backed business core (`rusqlite` bundled) covering Clients, Invoices, Expenses, Contracts, Tasks, and P&L Summary via `Command::dispatch`.
- L2 `clap` CLI (`--json`, `--db`) and pure JSON-RPC MCP `2026-07-28` stdio server (`8` tools).
- L3 `eframe`/`egui` desktop suite with Dashboard, Invoices, Expenses, Contracts, Clients, Tasks, Chat, and 5-tab Help views, Dark/Light WCAG AAA themes, `English`/`Deutsch` locale, `Ctrl+Wheel` zoom, and `Ctrl+K` Command Palette.
- Seeded sample Vienna studio dataset for immediate first-paint exploration.

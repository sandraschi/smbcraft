# Changelog

## [Unreleased]

### Added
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

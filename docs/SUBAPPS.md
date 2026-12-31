# SMBCraft Sub-Apps Visual Guide

SMBCraft embeds **15 complete, standalone back-office Rust craft applications** in-process inside a single native GPU desktop workbench (`smbcraft-app`), alongside SMBCraft's own Workflows (`FlowCraft`), Timesheets (`TimeCraft`), and grounded `AI Assistant`.

Every embedded app runs its real production crate (`<craft>-app` / `moneycraft-ui`), reads and writes its real SQLite (`rusqlite 0.43`) database (shared seamlessly with the standalone executable), and feeds live KPIs, sidebar badges, `Ctrl+K` cross-app record search, and AI Assistant grounding.

> Back to main documentation: [README.md](../README.md) | [HELP.md](../HELP.md)

---

## Skin Gallery (10 WCAG-Checked Skins)

Modeled on DJCraft's Pro Skin Engine, SMBCraft ships **10 WCAG 2 contrast-verified skins** (4.5:1 text, 3:1 controls) with bespoke card decorations (`DropShadow`, `NeonGlow`, `OrnateDoubleBorder`, `PillBracket`), subtle vector-painted backdrops, and a 1-click Sun/Moon quick-toggle + Skin dropdown in the top bar (`Ctrl+Shift+T`).

| Midnight (Default) | Daylight (Light) |
|---|---|
| ![Midnight](screenshots/00_overview_midnight.png) | ![Daylight](screenshots/00_overview_daylight.png) |

| Starship Console (`PillBracket` + Starfield Grid) | Baroque Velvet & Gold (`OrnateDoubleBorder` + Damask) |
|---|---|
| ![Starship Console](screenshots/00_overview_starship.png) | ![Baroque Gold](screenshots/00_overview_baroque.png) |

| Synthwave Outrun (`NeonGlow` + Neon Horizon) | Carbon Studio (`DropShadow` + Carbon Weave) |
|---|---|
| ![Synthwave Outrun](screenshots/00_overview_synthwave.png) | ![Carbon Studio](screenshots/00_overview_carbon.png) |

Also included: **Fjord**, **Sakura**, **Ember**, and **High Contrast** (WCAG AAA).

---

## Executive Domain

### 1. HelmCraft (Executive Dashboard, CEO Cockpit & HelmCraft Studio)

- **SMBCraft Pages:** `Executive > HelmCraft (CEO)` (`Overview`, `HelmCraft Studio`, `Treasury & Runway`, `Risk Radar`, `Briefing & Snapshots`)
- **Embedded Crate:** `helmcraft-app` (`%LOCALAPPDATA%\helmcraft\helmcraft.db`)
- **What it does:** Combines SMBCraft's Executive Overview (featuring the live clickable **Live Craft Fleet Pulse** strip aggregating all sibling SQLite DBs in real time, P&L charts, runway radar, and board snapshots) with the full 10-view embedded `HelmCraft Studio` cockpit (12-month cashflow forecast, running projects, cross-DB source health audit, and board briefing export).

![HelmCraft Studio](screenshots/01_helmcraft_studio.png)

### SetupCraft (Founding Desk)

- **SMBCraft Pages:** `Executive > SetupCraft` (`Founding`)
- **What it does:** Guided founding for Austria, the UK and the US: legal form and checklist, craft apps by stage, cap table and vesting, funding. SMBCraft imports the result.

![SetupCraft](screenshots/18_setupcraft.png)

### Backup

- **SMBCraft Pages:** `Executive > SetupCraft` (`Backup`)
- **What it does:** Encrypted daily copies of all craft databases on a second device and outside your premises, a weekly restore test, a recovery key to print, and restore. Details: [HELP](../HELP.md#backup-and-restore).

![Backup](screenshots/23_backup.png)

---

## Finance & Billing Domain

### 2. BillCraft (Invoicing, Subscriptions & E-Invoicing)

- **SMBCraft Pages:** `Finance & Billing > BillCraft` (`Invoices`, `Subscriptions & Setup`)
- **Embedded Crate:** `billcraft-app` (`%LOCALAPPDATA%\billcraft\billcraft.db`)
- **Live Integration:** Overdue invoice count appears as a live sidebar badge and red `Overdue:` alert in the top bar; invoice records are searchable from `Ctrl+K`.
- **What it does:** Full Austrian/EU invoicing workbench with line items, recurring subscriptions, Paid/Issued/Overdue KPIs, ebInterface XML, XRechnung/Peppol party metadata, and SEPA payment references.

![BillCraft](screenshots/02_billcraft.png)

*The same invoices as a board, from draft to paid:*

![BillCraft pipeline board](screenshots/02b_billcraft_board.png)

### 3. BuchCraft (Double-Entry Bookkeeping & Austrian VAT / U30)

- **SMBCraft Pages:** `Finance & Billing > BuchCraft` (8 subpages: `Overview`, `Journal`, `Balances`, `Account Ledger`, `Bank CSV Inbox`, `U30 VAT Prefill`, `Drafts & Approval`, `Accounts & Setup`)
- **Embedded Crate:** `buchcraft-app` (`%LOCALAPPDATA%\buchcraft\buchcraft.db`)
- **What it does:** Sovereign Austrian double-entry bookkeeping (EKR chart of accounts), bank CSV import inbox (Erste George / Raiffeisen / Bank Austria), U30 VAT prefill calculation, storno reversals, and draft posting approval.

![BuchCraft](screenshots/03_buchcraft.png)

| Bank inbox: statement lines waiting to be booked | Journal, with a reversed entry and its storno |
|---|---|
| ![BuchCraft bank inbox](screenshots/03b_buchcraft_bank_inbox.png) | ![BuchCraft journal](screenshots/03c_buchcraft_journal.png) |

*The U30 VAT return, pre-filled from booked entries. It is not a filing: check it before you submit.*

![BuchCraft U30 pre-fill](screenshots/03d_buchcraft_vat.png)

### 4. SpendCraft (Expenses, Fahrtenbuch, EStG Travel & SEPA)

- **SMBCraft Pages:** `Finance & Billing > SpendCraft` (`Claims Inbox`, `Fahrtenbuch (Trips)`, `Reisekosten (EStG)`, `SEPA pain.001 Batches`)
- **Embedded Crate:** `spendcraft-app` (`%LOCALAPPDATA%\spendcraft\spendcraft.db`)
- **Live Integration:** Pending submitted claims appear as a live sidebar badge and in the Live Craft Fleet Pulse.
- **What it does:** Receipt & expense claim workflow with Austrian VAT split (`U20`/`U10`/`U13`), Kleinbetragsrechnung check, statutory Fahrtenbuch mileage log with passenger surcharge, Austrian BMF domestic & foreign per diem engine (`§26 EStG`) plus UK AMAP 2026 & US IRS 2026 mileage calculators, and ISO 20022 `pain.001.001.03` SEPA batch XML export.

![SpendCraft](screenshots/04_spendcraft.png)

| Fahrtenbuch: log a trip, get the allowance | Travel allowances by hours, country and meals |
|---|---|
| ![SpendCraft trips](screenshots/04b_spendcraft_trips.png) | ![SpendCraft travel allowances](screenshots/04c_spendcraft_travel.png) |

*Approved claims become one SEPA batch file for the bank:*

![SpendCraft SEPA batches](screenshots/04d_spendcraft_sepa.png)

### 5. MoneyCraft (Personal Wealth, Portfolio Ledger & Financial Terminal)

- **SMBCraft Pages:** `Finance & Billing > MoneyCraft` (`Wealth & Cashflow`, `Portfolio Ledger` + full 11-workspace switcher bar)
- **Embedded Crate:** `moneycraft-ui` (`%LOCALAPPDATA%\moneycraft\moneycraft.db`)
- **What it does:** Full embedded `moneycraft-ui` terminal including Personal Wealth & Inflation Erosion Simulator (Girokonto, Festgeld, Bausparer), Sovereign Portfolio Ledger (FIFO cost basis, Austrian 27.5% KESt estimate, broker CSV import), Bloomberg-style market chart terminal, multi-asset comparison, data source auditor, derivatives desk, paper trading sandbox, AI workflows, honeypot auditor, and backtester.

![MoneyCraft](screenshots/05_moneycraft.png)

---

## Sales & Operations Domain

### 6. GainCraft (Clients & Customer Success CRM)

- **SMBCraft Pages:** `Sales & Operations > GainCraft + ContractCraft` (`Clients & CRM`)
- **Embedded Crate:** `gaincraft-app` (`%LOCALAPPDATA%\gaincraft\gaincraft.db`)
- **Live Integration:** Active account count, total ARR, and at-risk account count feed the top bar, Live Craft Fleet Pulse, AI grounding, and `Ctrl+K` record search.
- **What it does:** Accounts & Customer 360 views, health scoring & churn-risk radar, CTA cockpit board, renewals pipeline, usage import, and cross-craft bus signals.

![GainCraft](screenshots/06_gaincraft.png)

| Accounts with the Customer 360 panel | CTA cockpit: what to do for which client, by due date |
|---|---|
| ![GainCraft accounts](screenshots/06b_gaincraft_accounts.png) | ![GainCraft CTA cockpit](screenshots/06c_gaincraft_actions.png) |

### 7. ContractCraft (Contract Lifecycle, Redlining & Ed25519 Seals)

- **SMBCraft Pages:** `Sales & Operations > GainCraft + ContractCraft` (`Contracts`)
- **Embedded Crate:** `contractcraft-app` (`%LOCALAPPDATA%\contractcraft\contractcraft.db`)
- **What it does:** Full contract lifecycle management with pipeline board, automated clause risk scanning, version redline diff viewer, cryptographic Ed25519 document sealing and tamper verification, renewal deadlines, and templates.
- **Linked from SMBCraft:** contracts added in SMBCraft (`smb_add_contract`) arrive here as drafts with placeholder text; review, seal and execute them here. SMBCraft's contract lists, totals and the renewing-contracts workflow read this database.

![ContractCraft](screenshots/07_contractcraft.png)

| All contracts with risks and next deadline | Versioned templates with placeholders |
|---|---|
| ![ContractCraft list](screenshots/07b_contractcraft_list.png) | ![ContractCraft templates](screenshots/07c_contractcraft_templates.png) |

### 8. AssetCraft (Hardware, Software Licenses & AfA Depreciation)

- **SMBCraft Pages:** `Sales & Operations > AssetCraft + StockCraft` (`Asset Registry`, `AfA Depreciation`, `Licenses & Seats`, `Expiries`, `QR Labels`)
- **Embedded Crate:** `assetcraft-app` (`%LOCALAPPDATA%\assetcraft\assetcraft.db`)
- **Live Integration:** Sidebar search live-filters the asset registry; total tracked assets surface in the Live Craft Fleet Pulse and sidebar footer.
- **What it does:** Hardware & equipment inventory, Austrian AfA linear depreciation schedules, software license seat assignment, certificate/warranty expiry radar, and QR/barcode label generation.

![AssetCraft](screenshots/08_assetcraft.png)

| AfA depreciation schedule per asset | Warranties, certificates, domains and inspections by due date |
|---|---|
| ![AssetCraft depreciation](screenshots/08b_assetcraft_depreciation.png) | ![AssetCraft expiries](screenshots/08c_assetcraft_expiries.png) |

### 9. StockCraft (Warehouse Inventory, Lots, Pick Lists & Inventur)

- **SMBCraft Pages:** `Sales & Operations > AssetCraft + StockCraft` (`Catalog & Stock`)
- **Embedded Crate:** `stockcraft-app` (`%LOCALAPPDATA%\stockcraft\stockcraft.db`)
- **Live Integration:** Low-stock SKU alerts drive the sidebar badge, Live Craft Fleet Pulse, sidebar footer, AI grounding, and `Ctrl+K` SKU search.
- **What it does:** Moving-average inventory valuation, goods receipt/issue/bin transfer/storno, lot & MHD expiry tracking, pick list fulfillment, Inventur stocktaking counts, Niederstwert write-downs, USB-HID barcode scanning, and ShopCraft bus inbox integration.

![StockCraft](screenshots/09_stockcraft.png)

| Stock movements: corrected by storno, never edited | Low stock, with a reorder plan |
|---|---|
| ![StockCraft movements](screenshots/09b_stockcraft_movements.png) | ![StockCraft low stock](screenshots/09c_stockcraft_low_stock.png) |

### 10. TaskCraft (Kanban Board, Issues, Milestones & Git Sync)

- **SMBCraft Pages:** `Sales & Operations > TaskCraft` (`Board`, `Issues Table`, `Milestones`, `Git Sync`, `Audit Log`)
- **Embedded Crate:** `taskcraft-app` (`%LOCALAPPDATA%\taskcraft\taskcraft.db`)
- **Live Integration:** Open issue count drives the sidebar badge, Live Craft Fleet Pulse, sidebar footer, AI grounding, and `Ctrl+K` issue search.
- **What it does:** Full issue & sprint workstation with Kanban swimlanes, priority/status filters, inspector drawer (comments, labels, blocker relations), milestone burn-up tracking, Git commit linking, and audit stream.

![TaskCraft](screenshots/10_taskcraft.png)

| Issues as a table | Milestones and burn-up |
|---|---|
| ![TaskCraft issues table](screenshots/10b_taskcraft_table.png) | ![TaskCraft milestones](screenshots/10c_taskcraft_milestones.png) |

### 11. DeskCraft (Customer Support Helpdesk & SLA Radar)

- **SMBCraft Pages:** `Sales & Operations > DeskCraft` (`Support Desk`)
- **Embedded Crate:** `deskcraft-app` (`%LOCALAPPDATA%\deskcraft\deskcraft.db`)
- **Live Integration:** Open ticket count drives the sidebar badge, Live Craft Fleet Pulse, sidebar footer, AI grounding, and `Ctrl+K` ticket search.
- **What it does:** Multi-view support helpdesk with ticket queues, conversation thread & reply composer, status board, SLA / unhappy-customer radar, reusable response macros, and email ingest.

![DeskCraft](screenshots/11_deskcraft.png)

*The same tickets as a board. Drag a card to change its status:*

![DeskCraft ticket board](screenshots/11b_deskcraft_board.png)

### DealCraft (Sales CRM)

- **SMBCraft Pages:** `Sales & Operations > DealCraft` (`Pipeline`, `My Work`, `Deals`, `Leads`, `Contacts`, `Organizations`, `Activities`, `Quotes`, `CRM Settings`)
- **Embedded Crate:** `dealcraft-app` (`%LOCALAPPDATA%\dealcraft\dealcraft.db`)
- **What it does:** Deals by stage with weighted pipeline value and a warning for deals without a next step, plus leads, contacts, organizations, planned activities and quotes.

| Pipeline by stage | Calls, meetings and tasks by due date |
|---|---|
| ![DealCraft pipeline](screenshots/21_dealcraft.png) | ![DealCraft activities](screenshots/21b_dealcraft_activities.png) |

### ShopCraft (Point of Sale & Storefronts)

- **SMBCraft Pages:** `Sales & Operations > ShopCraft` (`Retail POS`, `Webshop`, `Amazon`, `Subscriptions`, `Digital Vault`, `Wholesale`, `Box Office`, `Rental Fleet`)
- **Embedded Crate:** `shopcraft-app`
- **What it does:** Retail register with shifts and receipts, and the other sales channels listed above. Paid orders and returns go to `BillCraft` and `StockCraft` over the craft bus. The register sells only while a shift is open.

![ShopCraft register](screenshots/22_shopcraft.png)

---

## People & Knowledge Domain

### 12. TeamCraft (Time Clock, AZG Timesheet, Leave Kanban & KV Check)

- **SMBCraft Pages:** `People & Knowledge > TeamCraft` (`TeamCraft (Time, Leave & KV)`, `Onboard Employee`, `Employee Card`)
- **Embedded Crate:** `teamcraft-app` (`%LOCALAPPDATA%\teamcraft\teamcraft.db`)
- **Live Integration:** Pending leave requests + open AZG working-time violations drive the sidebar badge, Live Craft Fleet Pulse, and AI grounding.
- **What it does:** Full Personio/Clockodo-style HR operations suite: live Time Clock, Austrian AZG section 26 monthly timesheet, absence calendar with Austrian public holidays, drag-and-drop Leave Approval Kanban board, vacation balances, weekly capacity planning, working-time law violation checks, and Kollektivvertrag (KV) minimum wage verification - paired with SMBCraft's RBAC Onboarding & Employee Card.

![TeamCraft](screenshots/12_teamcraft.png)

| Absence calendar with public holidays | Leave requests: drag to approve or reject |
|---|---|
| ![TeamCraft absences](screenshots/12b_teamcraft_absences.png) | ![TeamCraft leave requests](screenshots/12c_teamcraft_leave.png) |

*Working-time law (AZG) findings. They are recorded, never corrected automatically:*

![TeamCraft working-time checks](screenshots/12d_teamcraft_working_time.png)

### 13. HireCraft (Recruiting Pipeline, Scorecards & Offers)

- **SMBCraft Pages:** `People & Knowledge > HireCraft` (`Recruiting & ATS`)
- **Embedded Crate:** `hirecraft-app` (`%LOCALAPPDATA%\hirecraft\hirecraft.db`)
- **Live Integration:** Open job requisitions drive the sidebar badge and AI grounding.
- **What it does:** Applicant tracking system (ATS) with job requisitions, stage-based candidate pipeline (`applied` -> `screening` -> `interview` -> `offer` -> `hired`), structured interview scorecards, offer management, and hire-to-bus events for `TeamCraft`.

![HireCraft](screenshots/13_hirecraft.png)

*Candidates as a table, with the open requisitions below:*

![HireCraft candidates](screenshots/13b_hirecraft_candidates.png)

### 14. WikiCraft (Company Knowledge Base, SOPs, FTS5 Search & ADRs)

- **SMBCraft Pages:** `People & Knowledge > WikiCraft` (`Pages & Editor`, `Search`, `ADR Matrix`, `Wiki Graph`)
- **Embedded Crate:** `wikicraft-app` (`%LOCALAPPDATA%\wikicraft\wikicraft.db`)
- **Live Integration:** Sidebar search triggers live SQLite FTS5 queries; wiki pages are searchable directly from `Ctrl+K`.
- **What it does:** Company-wide knowledge base pre-seeded with a starter Company Handbook, Onboarding Guide, SOP Guide, Client Intake SOP, Quarterly VAT Checklist, and IT Security Policy. Features Markdown reader/editor, SQLite FTS5 full-text search, `[[wiki-links]]` & backlinks, Architecture Decision Record (ADR) matrix, GitHub Wiki sync, and static site export.

![WikiCraft](screenshots/14_wikicraft.png)

| Decision records and their status | Links and backlinks between pages |
|---|---|
| ![WikiCraft decision records](screenshots/14b_wikicraft_decisions.png) | ![WikiCraft link graph](screenshots/14c_wikicraft_graph.png) |

### 15. FormCraft (Intake Forms, Surveys & NPS Analytics)

- **SMBCraft Pages:** `People & Knowledge > FormCraft` (`Form Designer`, `Responses`, `NPS & Analytics`, `Settings`)
- **Embedded Crate:** `formcraft-app` (`%LOCALAPPDATA%\formcraft\formcraft.db`)
- **What it does:** Drag-free intake & survey form designer, live response inbox, Net Promoter Score (NPS) and sentiment analytics, and detractor routing to `DeskCraft`/`GainCraft`.

![FormCraft](screenshots/15_formcraft.png)

*Net Promoter Score and sentiment for one form:*

![FormCraft NPS analytics](screenshots/15b_formcraft_nps.png)

---

## Automation & AI Domain

### 16. FlowCraft (Approval-Gated Workflows)

- **SMBCraft Pages:** `Automation & AI > FlowCraft` (`Workflows`, `Runs`, `Templates`, `Craft bus`)
- **What it does:** Role-bound automations built over SMBCraft's MCP tools with manual, schedule, condition, and craft-bus event triggers (started by **Craft bus > Watch now** when BillCraft, StockCraft or TaskCraft applied an event, such as a paid ShopCraft order). Every write step requires explicit human approval (`FlowCraft > Runs`). Ships 9 ready-to-use templates (payment reminders, month-end close, weekly briefing, runway alarm, low-stock reorder, SOP-to-tasks, stand-up digest, contract renewals, onboarding).

![FlowCraft](screenshots/16_workflows.png)

*Ready-made templates show every step before you add one:*

![FlowCraft templates](screenshots/16b_workflow_templates.png)

### 17. Grounded AI Assistant & Help Center

- **SMBCraft Pages:** `Automation & AI > Assistant` (`Chat`, `AI Provider`, `Help`)
- **What it does:** Local (Ollama, LM Studio) or cloud (OpenAI, DeepSeek, OpenRouter, Anthropic, Custom) AI chat grounded in **both** SMBCraft's workspace and live read-only metrics from all online embedded craft SQLite DBs. Never stores API keys (reads environment variables only).

![AI Assistant](screenshots/17_assistant.png)

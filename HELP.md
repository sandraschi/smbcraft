# SMBCraft Help

> For screenshots and full descriptions of every embedded sub-app and skin, see the [Sub-Apps Visual Guide](docs/SUBAPPS.md).

## Get Started

### What is this?

SMBCraft is a **pure-Rust, local-first Small Business & Freelancer Backoffice Suite**. It embeds **15 complete, standalone back-office craft applications** in-process inside one native GPU desktop workbench (`smbcraft-app`), backed by SQLite (`rusqlite 0.43`) databases under `%LOCALAPPDATA%\<craft>\` (or siblings of `--db <PATH>`).

### How does it tie in?

SMBCraft is the unified consolidation umbrella for the back-office Craft fleet (`helmcraft`, `billcraft`, `buchcraft`, `spendcraft`, `moneycraft`, `gaincraft`, `contractcraft`, `assetcraft`, `stockcraft`, `taskcraft`, `deskcraft`, `teamcraft`, `hirecraft`, `wikicraft`, `formcraft`), plus SMBCraft's own Workflows (`FlowCraft`), Timesheets (`TimeCraft`), and live-grounded `AI Assistant`.

- Launch with `.\start.ps1` (or `start.bat`, or `target\release\smbcraft-app.exe`).
- The first start shows an empty company and asks **Start my company** (opens SetupCraft) or **Explore the demo** (loads the demo company into SMBCraft's own records only). Demo records show a **DEMO** badge in the top bar.
- Open **File > Seed All Craft DBs (Demo Company)** to seed SMBCraft and the embedded SuiteApp databases in one click.
- Use the **Sun/Moon** button or **Skin** menu in the status bar (`Ctrl+Shift+T`) to switch between **10 WCAG-verified skins** (`Midnight`, `Daylight`, `Fjord`, `Sakura`, `Ember`, `Carbon Studio`, `Starship Console`, `Baroque Velvet & Gold`, `Synthwave Outrun`, `High Contrast`).
- Press **`Ctrl+K`** to run any command OR search live records across `WikiCraft`, `GainCraft`, `BillCraft`, `TaskCraft`, `DeskCraft`, and `StockCraft`.
- Use `View > English / Deutsch` to switch UI language across SMBCraft and the embedded apps.

## Functions

### Embedded Sub-Apps (by Sidebar Domain)

- **Executive**
  - **HelmCraft (CEO)**: Executive Overview with clickable **Live Craft Fleet Pulse** (real-time cross-DB KPIs), Treasury & Runway, Risk Radar, Briefing & Snapshots, plus full embedded `helmcraft-app` Studio (10 views).
- **Finance & Billing**
  - **BillCraft**: Full `billcraft-app` (invoices, line items, recurring subscriptions, ebInterface/XRechnung/Peppol, SEPA, live overdue sidebar badge).
  - **BuchCraft**: Full `buchcraft-app` (double-entry EKR ledger, Austrian U30 VAT prefill, bank CSV inbox, journal, balances, storno, draft approvals).
  - **SpendCraft**: Full `spendcraft-app` (Claims Inbox, Austrian Fahrtenbuch, `§26 EStG` domestic/foreign per diem, UK AMAP & US IRS mileage, ISO 20022 SEPA `pain.001` XML, live pending badge).
  - **MoneyCraft**: Full `moneycraft-ui` (11 workspaces: Personal Wealth & Inflation Simulator, Sovereign Portfolio Ledger with FIFO/KESt, Market Terminal, Multi-Compare, Derivatives, Paper Trade, Auditor, Backtester; persisted to `moneycraft.db`).
- **Sales & Operations**
  - **GainCraft + ContractCraft**: Full `gaincraft-app` (Accounts, Customer 360, health scores, CTA board, renewals, live ARR) + full `contractcraft-app` (pipeline, clause risk scan, redline diff, Ed25519 seals).
  - **AssetCraft + StockCraft**: Full `assetcraft-app` (hardware/software registry, AfA depreciation, licenses, expiries, QR labels) + full `stockcraft-app` (moving-average inventory, lots/MHD, pick lists, Inventur, barcode scan, live low-stock badge).
  - **TaskCraft**: Full `taskcraft-app` (Kanban board, issues table, milestones, Git sync, audit log, live open-issues badge).
  - **DeskCraft**: Full `deskcraft-app` (support ticket queues, reply composer, status board, SLA radar, macros, live open-tickets badge).
- **People & Knowledge**
  - **TeamCraft**: Full `teamcraft-app` (Time Clock, AZG section 26 timesheet, absence calendar, Leave Approval Kanban, balances, capacity, KV wage check, live leave/AZG badge) + SMBCraft RBAC Onboarding & Employee Card.
  - **HireCraft**: Full `hirecraft-app` (job requisitions, candidate pipeline, scorecards, offers, live open-reqs badge).
  - **TimeCraft**: Contract time logging, week grid, budget meters, billing of unbilled time into BillCraft.
  - **WikiCraft**: Full `wikicraft-app` (seeded Company Handbook & SOPs, Markdown editor, FTS5 search, `[[wiki-links]]`, ADR Matrix, Wiki Graph, static site export).
  - **FormCraft**: Full `formcraft-app` (form designer, responses, NPS & sentiment analytics).
- **Automation & AI**
  - **FlowCraft**: Approval-gated workflows with 9 templates, plus the **Craft bus** page (waiting, applied and rejected events of BillCraft, StockCraft and TaskCraft).
  - **Assistant**: Local/cloud AI chat grounded in SMBCraft + live metrics from all online embedded craft DBs, plus in-app Help.

## Usage

- **Desktop App**: `.\start.ps1` (or `cargo run -p smbcraft-app -- --role stockroom --skin starship --page stockcraft` to lock role, skin, and start page)
- **Roles (RBAC)**: `ceo` (full access), `finance` (invoices/expenses/accounts/contracts, no CEO Cockpit), `ops` (clients/contracts/tasks/assets/catalog/wiki, no finance/CEO), `stockroom` (catalog/assets/tasks/wiki only), `viewer` (read-only ops/catalog/wiki), `bookkeeper` (sees the overview, invoices, expenses, accounts, contracts, clients, time and wiki; changes expenses and accounts), `hr` (team, time and tasks; reads the wiki), `tax_adviser` (sees the overview, invoices, expenses, accounts, contracts and clients; changes nothing). Undo and redo need every permission the change itself needed; workflow runs and the bus history are never taken back. Founding, importing from SetupCraft and changing shareholders are for the CEO; SMBCraft's own cap table shows only to roles that see the team (the embedded SetupCraft desk on the Founding page has its own). Roles limit SMBCraft's own records, commands and pages; an embedded craft whose page a role may open can still be edited there. Enforced in `smbcraft-core` across UI, CLI, and MCP (`--role` or `SMBCRAFT_ROLE`).
- **Smoke Check**: `.\start.ps1 -Smoke` (or `cargo run -p smbcraft-app -- --smoke`)
- **App CLI Help**: `cargo run -p smbcraft-app -- --help`
- **CLI Read / Export / Omnibus Fleet**:
  - `.\start.ps1 -Cli status` / `summary` / `attention` / `cockpit` / `snapshots`
  - `.\start.ps1 -Cli fleet crafts` / `fleet status` / `fleet search demo`
  - `.\start.ps1 -Cli clients` / `invoices` / `expenses` / `contracts` / `tasks` / `accounts` / `assets` / `members` / `wiki` / `products`
  - `.\start.ps1 -Cli search wien`
  - `.\start.ps1 -Cli export-csv invoices`
- **CLI Write Commands (SQLite-persisted)**:
  - `.\start.ps1 -Cli add-client --name "Ada Lovelace" --company "Analytical Ltd"`
  - `.\start.ps1 -Cli add-invoice --client-id cli_tuw --title "Sprint 2" --amount-cents 150000`
  - `.\start.ps1 -Cli send-invoice inv_2026_003` / `pay-invoice inv_2026_002`
  - `.\start.ps1 -Cli add-expense --vendor "Conrad" --category Hardware --amount-cents 4900`
  - `.\start.ps1 -Cli add-task --title "File VAT" --priority high` / `toggle-task tsk_001`
  - `.\start.ps1 -Cli save-snapshot --note "Monthly close"`
- **MCP Stdio Server (73 tools, protocol `2026-07-28`, see [MCP Server](#mcp-server))**: `.\start.ps1 -Mcp` (or `cargo run -p smbcraft-mcp -- mcp`; `.mcpb` manifest in `mcpb/manifest.json`)
- **Shortcuts**: `Ctrl + K` Command Palette, `Ctrl + Z` undo, `Ctrl + Y` redo, `F1` Help, `Ctrl + Mouse Wheel` zoom.
- **Command Palette by keyboard**: type, press the down arrow to enter the list, `Enter` to run, `Esc` to close.
- **Demo data**: loading it replaces SMBCraft's own records after you confirm. A dated copy of `smbcraft.db` is saved beside it first; the embedded crafts' databases get demo records added and are not copied.

## Backup and restore

**SetupCraft > Backup** (role `ceo`) keeps two encrypted copies of the data of SMBCraft and all embedded crafts.

1. **Second device**: a folder on a USB drive or network storage, for the day the PC breaks.
2. **Outside your premises**: an `https://` restic REST server, for fire, theft and ransomware. Start it with `--append-only`: this PC can then add backups but not delete them.
3. **Recovery key**: print the sheet, keep it away from the PC and type its last 8 characters to confirm. Without the key nobody can open the backups. On this PC the key and the server password are in the Windows Credential Manager.

While SMBCraft is open it backs up once a day. Once a week, and right after a backup that has never been tested, it restores the newest backup of each copy into a work folder and checks every file and database. The page says "Backup OK" only when both copies are recent and tested and the key is confirmed; anything else is in the attention list on the Overview. Old backups are never deleted, so the copies grow slowly. The demo company is not backed up on its own.

**Restore**: pick a backup on the page and confirm. It is checked before anything is replaced, and the present data is kept in a `before-restore-<date>` folder next to it. If a step fails, everything is put back. Close crafts that run in their own window and MCP clients first. On a new PC choose "Restore from a backup" at the first start and enter the place and the key from the sheet.

Command line, for example for the Windows Task Scheduler (set up the copies on the page first):

- `smbcraft-mcp backup status` / `backup list [--off-site]`
- `smbcraft-mcp backup run [--due]` / `backup test`
- `smbcraft-mcp backup restore latest --yes [--off-site]`

`smb_backup_status` gives an MCP client the same status, read only.

**Not in the backup**: folders of notes registered in WikiCraft, downloaded language models, window settings, AI provider settings and events waiting on the craft bus. Back up notes folders separately.

The copies are ordinary restic repositories, so the free program restic can open them without SMBCraft: the password is the recovery key including the dashes.

## Timesheets

**TimeCraft > Week** is the quickest way in: people and contracts down the side, Monday to Sunday across. Type hours into a cell (`1.5`, `1:30`, `90m`); raising a cell logs the difference, lowering it removes the newest unbilled time of that cell, and billed time cannot be lowered. Future days are read-only. Use **Add row** for a person and contract with no time yet that week.

**TimeCraft > Log time** records time per team member: a day (today by default, never in the future), a duration (`1:30`, `1.5`, `90m` or `2h`), and optionally a contract, a project and a note. Time on a contract belongs to that contract's client and is billable unless you untick it; internal time is not.

- **Who sees what:** CEO, Operations, Stockroom and HR log and delete time; Finance reads it and bills it; Bookkeepers read it. Hours are visible to every role with timesheet access; what one person's time is worth only to roles that see the team, because it gives away the hourly rate. What the time for a client or on a contract adds up to also shows to roles that see invoices; if only one person worked on it, that amount still gives away their rate.
- **Billing:** **TimeCraft > Budgets & billing > Bill now** (or `smbcraft-mcp time bill --client cli_tuw`, or `smb_bill_time`) bills a client's billable, unbilled time up to a date at the members' rates. Linked to the embedded crafts (the app, the MCP server on a database) it sends BillCraft one `timesheet.approved` per rate and BillCraft drafts `INV-TS-<client>-<yyyymmdd>`; otherwise it makes one Draft invoice in SMBCraft. Those entries then point at the invoice and cannot be deleted.
- **Contract budgets:** per contract, the value of the time logged against the contract value ("used %"), green below 80%, amber from 80%, red from 100%.
- **Cost and profit:** each team member has a billing rate and a cost rate (**TeamCraft > Employee Card > Rates**, or `smb_set_member_rates`). Contract budgets then show, to roles that see the team, the cost of the time and the margin on it while a contract is active, and the profit (contract value minus cost) once it is completed. Without a cost rate the billing rate stands in and the line says it is an estimate.
- **Workflows:** the `bill_unbilled_time` template (bookkeeper, every 30 days) drafts one invoice per client after approval; `contract_budget_watch` (task supervisor, weekly) creates a task for every contract at 80% or more. Query steps can load `unbilled_time` and `contract_budget`.
- **Export:** `smbcraft-mcp export-csv time`.

```powershell
.\start.ps1 -Cli time log --member mem_steve --time 1:30 --contract ctr_001 --note "Sensor wiring"
.\start.ps1 -Cli time list --member mem_steve --from 2026-11-01
.\start.ps1 -Cli time summary
.\start.ps1 -Cli time bill --client cli_storytold
```

## Workflows

A workflow is a stored automation under **FlowCraft > Workflows**: a trigger, the role it runs as, and a list of steps built from the same tools as the MCP server. Anything that changes data waits for a person to approve it.

### Triggers

| Trigger | When it is due |
|---|---|
| Manual | Only when someone runs it. |
| Schedule | Every N days after the last real run. |
| Condition | When a metric crosses a threshold (runway months, cash, outstanding, overdue invoices, products at 5 or fewer, top client share %), at most once a day. |
| Event | When another craft sends that event, e.g. `order.paid` from ShopCraft. |

Nothing runs in the background. Due workflows start with **Run due now**, `smbcraft-mcp flows due`, `smb_run_due_workflows`, or a scheduled task that calls one of those. A workflow with a run still waiting is not started again.

### Steps

| Step | Does |
|---|---|
| `query` | Loads records into a named list: `overdue_invoices` (sent and past due, skipping those reminded recently), `draft_invoices`, `low_stock`, `renewing_contracts`, `open_tasks`, `wiki_lines` (one item per line or numbered step of a page), `open_onboarding`. |
| `condition` | Stops the run (status Stopped) unless `value op threshold` holds, e.g. `{{overdue.count}} > 0`. |
| `ai` | Asks the configured model, once or once per item; the answer is stored under `into`. The run waits until answers arrive. |
| `compose` | Fills a text template, or joins one line per item. |
| `approval` | Waits for a person. Every step that changes data must come after one; saving refuses anything else. |
| `tool` | Calls any SMBCraft tool (not the workflow tools), once or once per item. |

Values in `{{...}}`: `today`, `company`, `context` (the business summary the run's role may see), `metrics.runway_months` and the other metrics (roles with dashboard access only), `<list>.count`, `<list>.items`, `event.<field>` (empty of content if the run's role may not see the craft the event was for), and `item.<field>` inside a per-item step. A value that is exactly one `{{...}}` keeps its type, so `{"id": "{{item.id}}"}` passes a string and `{"delta_qty": "{{item.n}}"}` a number.

### Approval, AI and roles

- A run stops at each approval step and writes nothing until someone approves it (**FlowCraft > Runs**, or `smbcraft-mcp flows approve <run>`). The run page shows everything the run produced, such as reminder drafts, before you decide.
- AI steps are answered by the provider under **Assistant > AI Provider** on a worker thread, or you type the answers yourself. Over MCP the calling agent answers with `smb_answer_run`.
- Agents over MCP can start, answer and reject runs. They cannot approve one: `approve_run` is refused in `smb_execute` too.
- Only a role that can do everything the workflow's role can do may save, run, approve or delete it. Run details are shown to such roles only.
- A dry run lets approvals pass and only lists the writing tool calls.

### Templates

| Template | For | Runs as | Trigger | What it does |
|---|---|---|---|---|
| `payment_reminders` | Bookkeeper | Finance | Every 7 days | Drafts a reminder per overdue invoice, firmer with each reminder already sent, and records them as sent on approval. SMBCraft does not send email; copy the drafts. |
| `month_end_close` | Bookkeeper | Finance | Every 30 days | AI checklist from draft and overdue invoices. Read-only. |
| `weekly_briefing` | CEO | CEO | Every 7 days | AI briefing saved as a snapshot and a wiki page. |
| `runway_alarm` | CEO | CEO | Runway under 4 months | AI cost-cut list, a high-priority task and a wiki page. |
| `low_stock_reorder` | Task supervisor | Stockroom | Products at 5 or fewer | A reorder task per low product. |
| `sop_to_tasks` | Task supervisor | Operations | Manual | A task per step of a wiki SOP. |
| `standup_digest` | Task supervisor | Operations | Every day | Open tasks posted to the wiki. |
| `contract_renewals` | Task supervisor | Operations | Every 7 days | A task per contract renewing within 30 days. |
| `onboarding_tasks` | HR | CEO | Every day | A task per unfinished onboarding step (team records are CEO-only). |

The demo workspace starts with payment reminders, SOP to tasks and the stand-up digest.

### Command line

```powershell
.\start.ps1 -Cli flows list            # workflows, trigger, role, due, last run
.\start.ps1 -Cli flows templates
.\start.ps1 -Cli flows add payment_reminders
.\start.ps1 -Cli flows run wf_reminders --dry-run
.\start.ps1 -Cli flows run wf_reminders  # AI steps use the configured provider; --no-ai leaves them waiting
.\start.ps1 -Cli flows approve run_1a2b3c4d
.\start.ps1 -Cli flows due             # start every due workflow
.\start.ps1 -Cli flows save my-flow.json
```

A workflow file is the JSON shown under **Show JSON** in the editor, for example:

```json
{
  "name": "Open tasks to wiki",
  "run_as": "ops",
  "trigger": { "kind": "schedule", "every_days": 1 },
  "steps": [
    { "kind": "query", "source": { "kind": "open_tasks" }, "into": "open" },
    { "kind": "compose", "template": "- {{item.title}}", "into": "list", "for_each": "open", "separator": "\n" },
    { "kind": "approval", "message": "Post {{open.count}} tasks?" },
    { "kind": "tool", "tool": "smb_add_wiki_page", "args": { "title": "Open tasks {{today}}", "body": "{{list}}" } }
  ]
}
```

## ShopCraft link and the craft bus

ShopCraft, BillCraft, StockCraft and TaskCraft talk over the craft-biz file bus (`CRAFT_BIZ_BUS`, else `%LOCALAPPDATA%\craft-biz\bus`). Every craft drains its **own** inbox; SMBCraft never takes events out of theirs. Open the craft and drain its inbox (BillCraft: Drain inbox, StockCraft: Drain bus inbox, TaskCraft: Drain Cross-App Inbox) to apply what is waiting.

| Event | Inbox | What the craft does |
|---|---|---|
| `order.paid`, `ticket.issued`, `amazon.invoice_requested` | billcraft | One invoice per order (`INV-SHOP-<shop>-<order>`), issued and marked paid. VAT from `vat_cents`, `vat_pct` or `reverse_charge`, else 20% included. A re-delivered event changes nothing. |
| `b2b.invoice_due` | billcraft | One issued invoice for the wholesale account, due in 30 days. |
| `ticket.refunded` | billcraft | Cancels the ticket's invoice and sends TaskCraft a `task.requested` to book the refund (the event carries no amount). |
| `timesheet.approved` | billcraft | A line on the draft `INV-TS-<client>-<yyyymmdd>` (SMBCraft's **Bill time** sends these). |
| `channel.sale_committed` | stockcraft | Goods out per SKU line. Every line is checked first: an unknown SKU or a shortfall moves nothing and the event is rejected with the counts. |
| `channel.return_restocked` | stockcraft | Goods back in at the current average cost. |
| `task.requested` | taskcraft | An issue in the first project (title, description, priority, due date, assignee, labels). SMBCraft workflows send these. |
| `rental.booked`, `ticket.checked_in`, `sub.mandate_created`, `b2b.order_submitted`, `channel.stock_reserved` | billcraft / stockcraft | Acknowledged, no change. |
| anything else | any | Rejected, with the reason written into the event under `failed/`. |

**FlowCraft > Craft bus** shows, per craft, how many events wait, were applied and were rejected, with the reasons of recent rejections. **Watch now** (`smbcraft-mcp bus watch`, `smb_bus_watch`) records what the crafts applied or rejected since the last watch and starts the workflows listening for the applied kinds, for example an Event trigger on `order.paid` or `channel.sale_committed`. Events older than a day are recorded without starting workflows, so the first watch does not replay history. **Preview** (`--dry-run`) records and starts nothing. Counts and reasons show only for crafts the role may view. Watching needs a role that may edit workflows and see the craft: invoices for BillCraft, the catalog for StockCraft, tasks for TaskCraft.

### Linked to the embedded crafts

The app and the MCP server, running on a real database, link SMBCraft to the embedded crafts next to it (or each craft's own folder when SMBCraft uses `%LOCALAPPDATA%\smbcraft`). Then:

- Workflow sources read the crafts' databases, read-only: overdue and draft invoices from BillCraft, low stock from StockCraft, open tasks from TaskCraft. So do the overdue, outstanding, top-client and low-stock metrics of Condition triggers. A craft without a database reads as empty. One whose database cannot be read is an error, never zero: commands that need it fail and name it, and the attention list shows it as urgent.
- Only for companies in Austria that use EUR: invoices in BillCraft and expenses in BuchCraft, as described below. Any other company keeps both in SMBCraft itself, in its own currency, with the amount as entered and no tax calculated. Add them with `smb_add_invoice` and `smb_add_expense` or the CLI; the BillCraft and BuchCraft pages do not count for such a company.
- Invoices live in BillCraft. `smb_add_invoice` and the invoice tools create, issue and mark paid through BillCraft's own service on `billcraft.db` (ids `INV-SMB-<date>-<code>`). The amount is the total the client pays unless `net` is set. `tax` names the treatment: `20` (the default), `13`, `10`, `reverse_charge` (service to a business abroad), `intra_eu` (goods to a business in another EU country) or `export`; an exempt small business gets no VAT by default. Reverse charge and intra-EU invoices need the client's VAT id. BillCraft issues an invoice only when your company's address and, above the small-invoice limit, the client's address are known: set them with `smb_set_company_details` (`smbcraft-mcp company --street ... --postcode ... --city ... --country AT --uid ATU...`; without options it shows what is stored and what is missing) and `smb_set_client_address` (`smbcraft-mcp client-address <id> --street ...`). A draft made before the client's address was known gets it when it is sent. A draft is not owed yet: Outstanding, the risk list and the receivables aging count sent invoices only. The summary, cockpit, insights, CSV export, assistant and workflows read BillCraft's invoices. These changes cannot be undone from SMBCraft. SMBCraft's own demo invoices stay out of sight while linked.
- Products and stock live in StockCraft. `smb_add_product` and `smb_adjust_stock` go through StockCraft's own store on `stockcraft.db`: the id is the SKU, a new product's price is its opening unit cost and its stock a goods receipt, added stock is received at the current average cost, and taking stock away books goods out and is refused below zero. Lists, the cockpit's low-stock risks, exports and the assistant show StockCraft's items with the moving-average unit cost as price. These changes cannot be undone from SMBCraft.
- Expenses go to BuchCraft as draft bookings that the bookkeeper approves in **BuchCraft > Drafts**; nothing is booked behind their back. `smb_add_expense` takes the gross amount paid and makes a draft on the purchase-invoice book (ER) against the bank account, with the EKR expense account chosen from the category: hardware 680 (low-value asset, up to EUR 1,000 net) or 620, rent 7400, phone and internet 7380, software, hosting and infrastructure 7650, tax, legal and advisers 7750, insurance 7700, interest 8300, bank fees 7790, repairs 7200, contractors 5800, goods and materials 5000, office supplies 7600, travel (train, taxi, hotel, flight) 7340, which SMBCraft adds to the ledger with the first travel expense, and 7600 for anything else (the result says `category_matched: false`, so check the draft). Deductible expenses get their input VAT split off. Which tax applies is named with `tax` (`20`, `13`, `10`, `0`, `reverse_charge`, `intra_eu`) or chosen: the account's usual key for an Austrian vendor, 10 % for travel, reverse charge for a service from a vendor abroad (`vendor_country`, two letters; software then goes to 7655), an intra-EU acquisition for goods from another EU country, and no input tax for goods from a third country, whose import VAT is booked in BuchCraft from the customs notice. Flights, travel and rent abroad, and insurance, bank fees and interest get no input tax. A bill from abroad in a category SMBCraft does not know is refused until you name the tax. An exempt small business (`small_business` in the company details) deducts no input tax; tax it owes on bills from abroad is booked in BuchCraft. The result names the key (`tax_key`) and the reason (`tax_why`); check it as you check the account. An empty ledger gets BuchCraft's EKR chart first. Lists, totals, insights and exports show booked expense lines and SMBCraft's open drafts at net amounts (input VAT is a receivable, not a cost); hardware leaves the expense list once booked, because it is an asset. `smb_delete_expense` discards an open draft (`BD-...`) or books a reversal of a booked entry (`BK-...`). SpendCraft is not used for these: it holds employee claims that end in reimbursements.
- Contracts go to ContractCraft as drafts. `smb_add_contract` drafts one in ContractCraft (numbered `C-<year>-<n>`) with the client as counterparty, the value as annual value, a fixed term from today to the renewal date and a short placeholder text to replace with the agreed contract; review, sealing and execution happen in **ContractCraft**, and SMBCraft never seals or executes a contract itself. Until then it shows as a draft and adds no active value. Executed contracts are active, terminated and expired ones completed, cancelled ones left out; the renewal date is ContractCraft's current term end. `smb_complete_contract` moves an executed contract to expired and refuses drafts. Time can be logged against ContractCraft contracts by their number, and the client is the SMBCraft client whose company or name matches the counterparty.
- Tasks live in TaskCraft. `smb_add_task`, `smb_request_task` (all task templates use it) and `smb_toggle_task` file and move issues through TaskCraft's own tracker on `taskcraft.db`: the first project (or a new `SMB` project), labelled `smbcraft` plus the SMBCraft project. The summary, cockpit, dashboard, list, export and assistant read TaskCraft's issues. These changes cannot be undone from SMBCraft. Onboarding and founding checklists still add SMBCraft's own tasks.
- **Bill time** sends BillCraft one `timesheet.approved` per member rate; the entries are locked to `INV-TS-<client>-<yyyymmdd>`. It cannot be undone, the events are already sent.
- Reminders for BillCraft invoices are kept by SMBCraft (BillCraft has no reminder count), so the payment-reminder workflow still gets firmer and rests an invoice for a week.

Without links (headless demo, tests) SMBCraft uses its own records for all of this.

## MCP Server

`smbcraft-mcp mcp` speaks JSON-RPC 2.0 over stdio (MCP protocol `2026-07-28`) and exposes 73 tools: the 70 typed tools listed below, the app tool, `smb_commands` (every command id an agent may run, with its parameters) and `smb_execute` (run one of them by id). It loads the current data before every request and refuses to save over changes it has not loaded, so the desktop app and an agent can be open at the same time. It runs the same command bus as the desktop app and the CLI, so an agent sees exactly the data and rules you see, and every write lands in the same SQLite database.

### Connect a client

- **Claude Desktop (bundle)**: install the `.mcpb` bundle built from `mcpb/manifest.json`; it starts `smbcraft-mcp.exe mcp`.
- **Claude Desktop (manual)**: add to `claude_desktop_config.json`:

```json
{
  "mcpServers": {
    "smbcraft": {
      "command": "D:\\Dev\\repos\\smbcraft\\target\\release\\smbcraft-mcp.exe",
      "args": ["--role", "finance", "mcp"]
    }
  }
}
```

- **Any MCP client**: run `smbcraft-mcp [--db PATH] [--role ROLE] mcp`. From the repo, `.\start.ps1 -Mcp`.

### Database and role

- Without `--db` the server opens the default database (`%LOCALAPPDATA%\smbcraft\smbcraft.db`), the same one the desktop app uses, and seeds the demo studio on first start.
- `--role` (or the `SMBCRAFT_ROLE` environment variable) sets who the agent acts as: `ceo`, `finance`, `ops`, `stockroom`, `viewer`, `bookkeeper`, `hr` or `tax_adviser`. Tools outside the role return `isError: true`. Give an agent the narrowest role that does the job.
- Money is always integer euro cents: `150000` is EUR 1,500.00.
- Ids come from the list tools (`cli_tuw`, `inv_2026_003`, ...). Linked to the embedded crafts, invoices carry BillCraft ids (`INV-SMB-20261130-3DAF77`), tasks TaskCraft keys (`OPS-12`), products their SKU (`TXT-THRW-03`), expenses BuchCraft ids (`BD-4` for a draft, `BK-17-7650` for a booked line) and contracts ContractCraft numbers (`C-2026-003`); see [Linked to the embedded crafts](#linked-to-the-embedded-crafts).

### Calling a tool

```json
{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"smb_add_invoice","arguments":{"client_id":"cli_tuw","title":"Sprint 2","amount_cents":150000}}}
```

The result is one text content block holding the JSON response; `isError` is true when the command failed (validation, missing record, or role).

### Typical agent sequences

- **Bill a client**: `smb_list_clients` -> `smb_add_invoice` -> `smb_send_invoice` -> later `smb_mark_invoice_paid`.
- **Month-end look**: `smb_insights` (cash flow, aging) + `smb_executive_cockpit` (runway, risks) -> `smb_save_snapshot`.
- **Ground a model**: `smb_assistant_context` returns the same role-filtered text the in-app assistant sends.
- **Hand data to a spreadsheet**: `smb_export_csv`.

### Tool reference

Generated from the tool catalog (`smbcraft-mcp tools --markdown`); `smbcraft-mcp tools` prints the same with examples, and the desktop app shows it under **Help -> MCP Server**.

<!-- mcp-tools:begin -->

### Overview & executive

| Tool | What it does | Arguments | Roles |
|---|---|---|---|
| `smb_status` | Get SMBCraft workspace status and entity counts. | none | all roles |
| `smb_summary` | Compute P&L cashflow summary (paid revenue, outstanding, expenses, net, active contracts, open tasks). | none | ceo, finance, bookkeeper, tax_adviser |
| `smb_executive_cockpit` | Compute CEO & CFO Executive Cockpit (treasury cash, burn, runway, open risks, and board briefing). | none | ceo |
| `smb_insights` | Dashboard insights: monthly cash flow (paid, due, expenses), receivables aging, expense/asset/contract rollups, value per client, cash trend and task/onboarding completion. | `months`? integer (1-120) | ceo, finance, bookkeeper, tax_adviser |
| `smb_assistant_context` | Plain-text business context for the active role (only sections the role may view), as SMBCraft's assistant sends it to a model. | none | all roles |
| `smb_attention` | What needs a person today, most pressing first and limited to the active role: short runway, overdue and unsent invoices, contracts about to renew or ended, high-priority tasks, low stock and waiting workflow runs; linked to the embedded crafts also working-time findings, leave requests, expense claims, accounts at risk and open tickets. | none | all roles |
| `smb_backup_status` | Whether the data is safe: where the two backup copies are, when each was last made and passed its restore test, and what is wrong. Read only; setup and restore are on the Backup page and in `smbcraft-mcp backup`. | none | ceo |
| `smb_save_snapshot` (writes) | Save a timestamped CEO executive snapshot to SQLite. | `note`? string | ceo |
| `smb_list_snapshots` | List all saved CEO executive snapshots in SMBCraft. | none | ceo |
| `smb_fleet_status` | Read-only live KPIs and online status across all 15 embedded omnibus craft databases (BillCraft, SpendCraft, GainCraft, TaskCraft, DeskCraft, StockCraft, AssetCraft, TeamCraft, HireCraft, etc.). | `db_dir`? string | all roles, only crafts the role may view |
| `smb_founding_guide` | Company founding & legal-form orientation guides and step checklists for Solo (Einzelfirma / Sole Trader / LLC) or Startup with Mates in Austria (AT), UK, or US. | `country`? string (AT/UK/US), `mode`? string (solo/mates) | all roles |
| `smb_founding_bootstrap` (writes) | Configure SMBCraft jurisdiction/currency and seed founding checklist tasks, country playbook wiki pages, and an operating bank account for a new company. | `company_name` string, `country` string (AT/UK/US), `mode` string (solo/mates), `form_id` string | ceo |
| `smb_setup_import` (writes) | Import what SetupCraft sent over the craft-biz bus: company.founding from its founding desk (jurisdiction, currency, legal form, founding tasks and playbook, checklist ticks, cap table, one task per queued grant application) and company.onboarded from its wizard. Running it again adds nothing new. | `root`? string | ceo |
| `smb_list_shareholders` | List co-founder and shareholder equity grants, ownership %, cliff/vesting progress, and 83(b) status. | none | ceo, hr |
| `smb_add_shareholder` (writes) | Add a founder or shareholder equity grant with vesting schedule (default 48m, 12m cliff). | `name` string, `role`? string, `shares` integer, `vesting_months`? integer, `cliff_months`? integer, `paid_in_cents`? integer, `eighty_three_b_filed`? boolean | ceo |
| `smb_remove_shareholder` (writes) | Remove a shareholder grant from the cap table by id. | `id` string | ceo |

### Clients, invoices & contracts

| Tool | What it does | Arguments | Roles |
|---|---|---|---|
| `smb_list_clients` | List all clients in SMBCraft. | none | ceo, finance, ops, bookkeeper, tax_adviser |
| `smb_add_client` (writes) | Add a client to SMBCraft. | `name` string, `company`? string, `email`? string, `notes`? string | ceo, ops |
| `smb_delete_client` (writes) | Delete an unreferenced client by id (fails while invoices or contracts point at it). | `id` string | ceo, ops |
| `smb_set_client_address` (writes) | Set a client's postal address and VAT id, as invoices print them. New invoices for the client carry it, and a draft without an address gets it when it is sent. | `id` string, `street` string, `postcode` string, `city` string, `country` string, `uid`? string | ceo, ops |
| `smb_company_details` | Your company as invoices print it (name, address, VAT id, bank account, legal form, register data, small-business status) and the list of what is still missing before an invoice can be issued. Kept in BillCraft; only for companies that use it. | none | ceo, finance, bookkeeper, tax_adviser |
| `smb_set_company_details` (writes) | Change the named fields of your company as invoices print it; fields left out stay as they are. Returns the details and what is still missing. Kept in BillCraft; only for companies that use it. | `name`? string, `street`? string, `postcode`? string, `city`? string, `country`? string, `uid`? string, `email`? string, `iban`? string, `legal_form`? string, `seat`? string, `register_number`? string, `register_court`? string, `small_business`? boolean | ceo |
| `smb_list_invoices` | List the invoices: BillCraft's when SMBCraft runs linked to the embedded crafts (amount = gross, issued and overdue shown as Sent, canceled left out), otherwise SMBCraft's own. | none | ceo, finance, bookkeeper, tax_adviser |
| `smb_add_invoice` (writes) | Create a Draft invoice for a client_id. Linked to the embedded crafts it is created in BillCraft (id INV-SMB-<date>-<code>, one line; amount_cents is the total the client pays unless net is true; tax defaults to 20 %, or to none for an exempt small business; reverse_charge and intra_eu need the client's VAT id from smb_set_client_address; the client's stored address is put on the invoice); otherwise in SMBCraft, where tax and net are refused. | `client_id` string, `title` string, `amount_cents` integer, `due_date`? string, `tax`? string (20/13/10/reverse_charge/intra_eu/export), `net`? boolean | ceo, finance |
| `smb_send_invoice` (writes) | Send a Draft invoice. Linked to the embedded crafts this issues it in BillCraft (retention date stamped, GainCraft notified). | `id` string | ceo, finance |
| `smb_mark_invoice_paid` (writes) | Mark an invoice as Paid by id. Linked to the embedded crafts this marks the BillCraft invoice paid (issuing a draft first) and notifies GainCraft. | `id` string | ceo, finance |
| `smb_record_reminder` (writes) | Record a payment reminder for a Sent invoice (or an issued or overdue BillCraft invoice when linked): raises its reminder level and dates it today. | `id` string | ceo, finance |
| `smb_list_contracts` | List contracts: ContractCraft's contracts in SMBCraft's shape (ids C-<year>-<n>; draft, under review and pending signature show as draft, executed as active, terminated and expired as completed, cancelled left out; value is the annual value; renewal_date is the current term end) when SMBCraft runs linked to the embedded crafts, otherwise SMBCraft's own contracts. | none | ceo, finance, ops, bookkeeper, tax_adviser |
| `smb_add_contract` (writes) | Create a contract for a client_id (value in cents). Unlinked it is active at once. Linked to the embedded crafts it becomes a ContractCraft draft (client as counterparty, value as annual value, fixed term from today to renewal_date) with placeholder text, to be reviewed, sealed and executed in ContractCraft; ContractCraft numbers it. | `client_id` string, `title` string, `value_cents` integer, `renewal_date`? string | ceo, ops |
| `smb_complete_contract` (writes) | Mark an active contract as completed. Linked to the embedded crafts this moves an executed ContractCraft contract to expired; drafts are refused (finish or cancel them in ContractCraft). | `id` string | ceo, ops |

### Expenses & accounts

| Tool | What it does | Arguments | Roles |
|---|---|---|---|
| `smb_list_expenses` | List expenses: BuchCraft's booked expense lines and SMBCraft's open draft bookings (net of input VAT; ids BK-<entry>-<account> and BD-<draft>) when SMBCraft runs linked to the embedded crafts, otherwise SMBCraft's own expenses. | none | ceo, finance, bookkeeper, tax_adviser |
| `smb_add_expense` (writes) | Log a paid vendor bill (amount_cents is the gross amount paid). Linked to the embedded crafts it becomes a BuchCraft draft booking for the bookkeeper to approve: purchase-invoice book, EKR expense account from the category (category_matched says whether a keyword matched), input VAT split off when deductible, against the bank account. Without tax the key is chosen and tax_why says how: the account's usual key for an Austrian vendor (travel: 10 %), reverse charge for a service from abroad, intra-EU acquisition for goods from another EU country, none for goods from a third country. Unlinked, tax and vendor_country are refused. | `vendor` string, `category` string, `amount_cents` integer, `deductible`? boolean, `tax`? string (20/13/10/0/reverse_charge/intra_eu), `vendor_country`? string | ceo, finance, bookkeeper |
| `smb_delete_expense` (writes) | Delete an expense by id. Linked to the embedded crafts this discards an open BuchCraft draft (BD-...) or books a reversal (Storno) of a booked entry (BK-...); the ledger keeps both. | `id` string | ceo, finance, bookkeeper |
| `smb_list_accounts` | List all bank and cash accounts in SMBCraft. | none | ceo, finance, bookkeeper, tax_adviser |
| `smb_add_account` (writes) | Add a bank or cash account (balance in cents). | `name` string, `institution`? string, `balance_cents` integer | ceo, finance, bookkeeper |

### Tasks, assets & catalog

| Tool | What it does | Arguments | Roles |
|---|---|---|---|
| `smb_list_tasks` | List the tasks: TaskCraft's issues (canceled left out, key as id, project key as project) when SMBCraft runs linked to the embedded crafts, otherwise SMBCraft's own. | none | ceo, ops, stockroom, viewer, hr |
| `smb_request_task` (writes) | Ask for a task with details: filed in TaskCraft (first project, labels smbcraft and the project) when SMBCraft runs linked to the embedded crafts (the app, the MCP server on a database), otherwise added to SMBCraft's own tasks. Workflows use this. | `title` string, `description`? string, `project`? string, `priority`? string (low/medium/high), `due_date`? string, `assignee`? string | ceo, ops, stockroom, hr |
| `smb_add_task` (writes) | Add an operational task. Linked to the embedded crafts it becomes a TaskCraft issue in the first project (a project SMB is made when there is none). | `title` string, `project`? string, `priority`? string (low/medium/high) | ceo, ops, stockroom, hr |
| `smb_toggle_task` (writes) | Toggle a task done/open state by id. Linked to the embedded crafts this moves the TaskCraft issue (e.g. OPS-12) to done or back to todo; TaskCraft's blockers apply. | `id` string | ceo, ops, stockroom, hr |
| `smb_list_assets` | List all registered company assets in SMBCraft. | none | ceo, ops, stockroom, viewer |
| `smb_add_asset` (writes) | Register a company asset or hardware item (value in cents). | `name` string, `category`? string, `serial`? string, `value_cents` integer | ceo, ops, stockroom |
| `smb_list_products` | List catalog products and stock levels: StockCraft's items (SKU as id, price = moving-average unit cost) when SMBCraft runs linked to the embedded crafts, otherwise SMBCraft's own catalog. | none | ceo, ops, stockroom, viewer |
| `smb_add_product` (writes) | Add a product/SKU to the catalog. Linked to the embedded crafts it becomes a StockCraft item; unit_price_cents is then its opening unit cost and stock_qty is booked as a goods receipt. | `sku` string, `name` string, `unit_price_cents` integer, `stock_qty` integer | ceo, ops, stockroom |
| `smb_adjust_stock` (writes) | Adjust a product's stock by delta_qty. Linked to the embedded crafts (id = SKU) this books a StockCraft goods receipt at the current average cost or goods out, and refuses to go below zero; SMBCraft alone clamps at zero. | `id` string, `delta_qty` integer | ceo, ops, stockroom |

### Team & knowledge

| Tool | What it does | Arguments | Roles |
|---|---|---|---|
| `smb_list_members` | List all team members and contractors in SMBCraft. | none | ceo, hr |
| `smb_add_member` (writes) | Add a team member or contractor. | `name` string, `role`? string, `hourly_rate_cents` integer | ceo, hr |
| `smb_set_member_rates` (writes) | Set a team member's billing rate (what clients pay per hour) and cost rate (what an hour costs the business; drives profit per contract). | `id` string, `hourly_rate_cents`? integer, `cost_rate_cents`? integer | ceo, hr |
| `smb_list_wiki_pages` | List all internal wiki SOP pages in SMBCraft. | none | ceo, finance, ops, stockroom, viewer, bookkeeper, hr |
| `smb_add_wiki_page` (writes) | Add an internal SOP or wiki playbook page. | `title` string, `category`? string, `body` string | ceo, ops |

### Timesheets

| Tool | What it does | Arguments | Roles |
|---|---|---|---|
| `smb_log_time` (writes) | Log time for a team member, optionally on a contract (its client is taken from it) or for a client. Time with a client is billable unless billable is false. | `member_id` string, `minutes` integer, `date`? string, `contract_id`? string, `client_id`? string, `project`? string, `note`? string, `billable`? boolean | ceo, ops, stockroom, hr |
| `smb_list_time` | Time entries, newest first, with hours and (for roles that see the team) their value at the member's rate. | `member_id`? string, `from`? string, `to`? string, `unbilled_only`? boolean | ceo, finance, ops, stockroom, bookkeeper, hr |
| `smb_delete_time_entry` (writes) | Delete a time entry that is not billed yet. | `id` string | ceo, ops, stockroom, hr |
| `smb_time_summary` | Hours per member (billable share), time value against contract value per contract (used %), and unbilled time per client. | `from`? string, `to`? string | ceo, finance, ops, stockroom, bookkeeper, hr, money per client and contract only for roles that see the team or invoices, money per member only for roles that see the team |
| `smb_bill_time` (writes) | Bill a client's unbilled billable time (up to a date) at the members' rates. Linked to the embedded crafts, it sends BillCraft one timesheet.approved per rate and BillCraft drafts INV-TS-<client>-<date>; otherwise it makes one Draft invoice in SMBCraft. Either way the entries are then locked to that invoice. | `client_id` string, `until`? string | ceo, finance, and timesheet access |

### Workflows

| Tool | What it does | Arguments | Roles |
|---|---|---|---|
| `smb_list_workflows` | List workflows with their trigger, run-as role, whether the caller may run them, whether they are due, and the last run. | none | ceo, finance, ops, stockroom, viewer |
| `smb_get_workflow` | Get one workflow with its steps in JSON and in words. | `id` string | ceo, finance, ops, stockroom, viewer |
| `smb_workflow_templates` | List the ready-made workflows: payment reminders, month-end close, weekly briefing, runway alarm, low-stock reorder, SOP to tasks, stand-up digest, contract renewals, onboarding tasks. | none | ceo, finance, ops, stockroom, viewer |
| `smb_add_workflow_from_template` (writes) | Add a workflow from a template; edit it afterwards with smb_save_workflow. | `template` string (payment_reminders/month_end_close/weekly_briefing/runway_alarm/low_stock_reorder/sop_to_tasks/standup_digest/contract_renewals/onboarding_tasks/bill_unbilled_time/contract_budget_watch/at_compliance_calendar/uk_compliance_calendar/us_compliance_calendar/deal_won_handover/shop_order_fulfillment) | ceo, finance, ops, stockroom, and the caller's role must cover the workflow's run-as role |
| `smb_save_workflow` (writes) | Create or replace a workflow. An empty or unknown id creates one; a known id replaces it. Writing tool steps must follow an approval step. | `workflow` object | ceo, finance, ops, stockroom, and the caller's role must cover the workflow's run-as role |
| `smb_delete_workflow` (writes) | Delete a workflow. Its past runs stay in the run history. | `id` string | ceo, finance, ops, stockroom, and the caller's role must cover the workflow's run-as role |
| `smb_set_workflow_enabled` (writes) | Turn a workflow's trigger on or off (manual runs still work). | `id` string, `enabled` boolean | ceo, finance, ops, stockroom, and the caller's role must cover the workflow's run-as role |
| `smb_run_workflow` (writes) | Start a run. It goes on until it ends, or waits at an approval step (a person approves in SMBCraft or with the CLI; agents cannot approve) or at an AI step (answer with smb_answer_run). | `id` string, `dry_run`? boolean | ceo, finance, ops, stockroom, and the caller's role must cover the workflow's run-as role |
| `smb_answer_run` (writes) | Hand in the answers for a run waiting at an AI step, one per prompt in order; the run then continues. | `id` string, `answers` array | ceo, finance, ops, stockroom, and the caller's role must cover the workflow's run-as role |
| `smb_reject_run` (writes) | Stop a waiting run; nothing after the current step happens. | `id` string | ceo, finance, ops, stockroom |
| `smb_list_runs` | Recent runs, newest first, optionally for one workflow. | `workflow_id`? string | ceo, finance, ops, stockroom, viewer |
| `smb_get_run` | One run with its log, waiting approval or prompts, and the values it produced. | `id` string | ceo, finance, ops, stockroom, viewer, full details only when the caller's role covers the run-as role, else a summary |
| `smb_run_due_workflows` (writes) | Start every enabled workflow whose schedule or condition is due. | none | ceo, finance, ops, stockroom, runs only workflows the caller's role covers; the rest are listed as skipped |
| `smb_workflow_event` (writes) | Start the workflows that listen for an event, as another craft (e.g. ShopCraft) would send it. | `event` string, `payload`? object | ceo, finance, ops, stockroom, starts only workflows the caller's role covers |

### Craft bus

| Tool | What it does | Arguments | Roles |
|---|---|---|---|
| `smb_bus_status` | Craft-biz bus of the embedded crafts (BillCraft, StockCraft, TaskCraft): events waiting, applied and rejected per craft, the reasons of recent rejections, and SMBCraft's history of watched and sent events. The crafts drain their own inboxes: BillCraft books ShopCraft orders, StockCraft moves stock for shop sales. | `root`? string | all roles, counts, rejection details and history only for crafts the role may view |
| `smb_bus_watch` (writes) | Record what the embedded crafts applied or rejected on the bus since the last watch and start the workflows listening for the applied kinds (order.paid, channel.sale_committed, ...). Events older than a day are recorded without starting workflows. Inboxes are never touched. | `root`? string, `dry_run`? boolean | ceo, finance, ops, stockroom, watches billcraft with invoice viewing, stockcraft with catalog viewing and taskcraft with task viewing |

### Search & export

| Tool | What it does | Arguments | Roles |
|---|---|---|---|
| `smb_search` | Search across clients, invoices, expenses, contracts, and tasks. | `query` string | all roles |
| `smb_fleet_search` | Search across embedded omnibus craft SQLite databases (WikiCraft, GainCraft, BillCraft, SpendCraft, TaskCraft, DeskCraft, StockCraft, HireCraft). | `query` string, `limit`? integer (1-100), `db_dir`? string | all roles, only crafts the role may view |
| `smb_export_csv` | Export one entity as RFC 4180 CSV (the role needs view access to that entity). | `entity` string (clients/invoices/expenses/contracts/tasks/accounts/assets/members/wiki/products/time) | all roles |

`?` marks an optional argument. Amounts are integer euro cents.
<!-- mcp-tools:end -->

## Tips

- All changes (new clients, invoices, expenses, contracts, tasks) persist automatically to SQLite. Linked to the embedded crafts, invoices, tasks, stock, expenses and contracts are written to BillCraft's, TaskCraft's, StockCraft's, BuchCraft's and ContractCraft's own databases; undo does not reach those.
- Use `File -> Reset Demo Seed` if you want to restore the sample Vienna studio dataset.
- Connect AI agents via `smbcraft-mcp mcp` to draft invoices, log expenses, or query cashflow over MCP.
- Dry-run a workflow (`.\start.ps1 -Cli flows run <id> --dry-run`) before its first real run.
- Give each MCP agent the narrowest role (`--role`) that does the job.

## Other Crafts

SMBCraft sits alongside `helmcraft` (CEO & CFO Executive Cockpit reading backoffice telemetry), `graphcraft` (knowledge-graph & brainstorming studio), `gamecraft`, `djcraft`, and `sdrcraft` in the Pure-Rust ArtCraft ecosystem.

## AI Assistant

Open **Assistant -> Chat** to ask questions about the business. With *Include business data* on, each question carries a summary of the records your role may view (capped per list); *What the model sees* shows it exactly.

**Assistant -> AI Provider** picks the provider:

- **Ollama** (`http://localhost:11434/v1`) and **LM Studio** (`http://localhost:1234/v1`) run on this PC; nothing leaves it. Ollama models named `...:cloud` run on Ollama's servers and count as cloud.
- **DeepSeek**, **OpenAI**, **OpenRouter** and **Anthropic** are cloud services. Any other OpenAI-compatible endpoint works as **Custom**.
- API keys are never stored. Enter the *name* of the environment variable that holds the key (for example `DEEPSEEK_API_KEY`), set it in Windows, and restart SMBCraft.
- **Load models** asks the endpoint which models it offers; no business data is sent.

Settings are saved next to the database as `<name>.ai.json` and shared with the CLI:

```
.\start.ps1 -Cli ai-settings --preset ollama --model gemma4:12b
.\start.ps1 -Cli ai-models
.\start.ps1 -Cli ask "Which invoices are unpaid?"
.\start.ps1 -Cli context
.\start.ps1 -Cli insights --months 6
```

## Common Pitfalls & Safety

- **Linked writes are final.** Linked to the embedded crafts, invoices, stock changes and tasks
  are written into BillCraft, StockCraft and TaskCraft and cannot be undone from SMBCraft. Billed
  time is locked to its invoice, and billing time to BillCraft clears the undo history. Try a workflow with `--dry-run` first.
- **Money is in cents.** `amount_cents 150000` is EUR 1,500.00, not EUR 150,000.
- **Give agents the narrowest role.** MCP calls act with the `--role` they were started with; a
  `ceo` agent can change everything else, but over MCP no agent can approve a workflow run or clear the company's records (demo reset, founding with `reset_demo`). An agent that may run commands on your PC can still use the CLI.
- **Nothing is emailed.** Payment-reminder workflows draft the text; you copy and send it.
- **The assistant with a cloud provider** sends the role's business context to that provider.
  Use a local model for confidential figures.
- **One database for app, CLI and MCP** (`%LOCALAPPDATA%\smbcraft\smbcraft.db` unless `--db`), and
  the embedded crafts keep their own databases. Back up both.
- **Expenses are drafts** until the bookkeeper approves them in BuchCraft; check drafts whose
  category did not match (`category_matched: false`).

## Planned Extensions

No feature roadmap in this repo (as of 2026-12-13). Open items in `docs/STORYTOLD_BETA_TODO.md`:

- Dark and light desktop screenshots in `docs/screenshots/`.
- Push to GitHub and cut a release tag.
- Submit the ArtCraft community beta application.

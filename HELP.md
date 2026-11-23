# SMBCraft Help

## Get Started

### What is this?

SMBCraft is a **pure-Rust, local-first Small Business & Freelancer Backoffice Suite**. It bundles invoicing, expense tracking, contracts, client CRM, and operational tasks into one native desktop app backed by a single SQLite database (`%LOCALAPPDATA%\smbcraft\smbcraft.db` or `--db <PATH>`).

### How does it tie in?

SMBCraft is the unified consolidation umbrella for the backoffice Craft apps (`billcraft`, `spendcraft`, `buchcraft`, `contractcraft`, `gaincraft`, `taskcraft`), sharing one `Command::dispatch` core across the desktop workbench (`smbcraft-app`), CLI (`smbcraft-mcp`), and MCP `2026-07-28` stdio server.

Launch with `.\start.ps1` (or `start.bat`), or from `mcp-central-docs\starts\smbcraft-start.bat`. Use `View` -> `Dark` / `Light` for themes and `View` -> `English` / `Deutsch` for UI language.

## Functions

- **Dashboard**: Live P&L / cashflow rollup (paid revenue, outstanding invoices, expenses, net balance, active contracts, open tasks).
- **CEO Cockpit (`helmcraft`)**: Treasury cash, monthly burn, runway, executive risk radar, board briefing, and saved SQLite snapshots.
- **Invoices**: Create invoices tied to clients, track `Draft` / `Sent` / `Paid`, and mark invoices paid in one click.
- **Expenses**: Log vendor expenses with categories and tax-deductible flags.
- **Contracts**: Track client agreements, values, and renewal dates.
- **Clients**: Maintain your customer directory with company, email, and notes.
- **Tasks**: Track deliverables by project and priority.
- **Accounts (`moneycraft`)**: Track bank/cash accounts and total reserves.
- **Assets (`assetcraft`)**: Track hardware and company equipment values.
- **Team (`teamcraft`/`hirecraft`)**: Manage team members, contractors, and hourly rates.
- **Wiki (`wikicraft`/`formcraft`)**: Store internal SOPs and intake checklists.
- **Catalog (`stockcraft`/`shopcraft`)**: Manage SKUs, unit prices, and stock quantities.
- **Chat**: Local assistant panel in the `Chat` tab. Enter a model name before sending; an empty model displays `no model selected` and makes no network calls.

## Usage

- **Desktop App**: `.\start.ps1` (or `cargo run -p smbcraft-app`, or `cargo run -p smbcraft-app -- --role stockroom` to lock an employee session)
- **Roles (RBAC)**: `ceo` (full access), `finance` (invoices/expenses/accounts/contracts, no CEO Cockpit), `ops` (clients/contracts/tasks/assets/catalog/wiki, no finance/CEO), `stockroom` (catalog/assets/tasks/wiki only), `viewer` (read-only ops/catalog/wiki). Enforced in `smbcraft-core` across UI, CLI, and MCP (`--role` or `SMBCRAFT_ROLE`).
- **Smoke Check**: `.\start.ps1 -Smoke` (or `cargo run -p smbcraft-app -- --smoke`)
- **App CLI Help**: `cargo run -p smbcraft-app -- --help`
- **CLI Read / Export**:
  - `.\start.ps1 -Cli status` / `summary` / `cockpit` / `snapshots`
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
- **MCP Stdio Server (36 tools, protocol `2026-07-28`, see [MCP Server](#mcp-server))**: `.\start.ps1 -Mcp` (or `cargo run -p smbcraft-mcp -- mcp`; `.mcpb` manifest in `mcpb/manifest.json`)
- **Shortcuts**: `Ctrl + K` Command Palette, `F1` Help, `Ctrl + Mouse Wheel` zoom.

## MCP Server

`smbcraft-mcp mcp` speaks JSON-RPC 2.0 over stdio (MCP protocol `2026-07-28`) and exposes 36 tools. It runs the same command bus as the desktop app and the CLI, so an agent sees exactly the data and rules you see, and every write lands in the same SQLite database.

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
- `--role` (or the `SMBCRAFT_ROLE` environment variable) sets who the agent acts as: `ceo`, `finance`, `ops`, `stockroom` or `viewer`. Tools outside the role return `isError: true`. Give an agent the narrowest role that does the job.
- Money is always integer euro cents: `150000` is EUR 1,500.00.
- Ids come from the list tools (`cli_tuw`, `inv_2026_003`, ...).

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
| `smb_summary` | Compute P&L cashflow summary (paid revenue, outstanding, expenses, net, active contracts, open tasks). | none | ceo, finance |
| `smb_executive_cockpit` | Compute CEO & CFO Executive Cockpit (treasury cash, burn, runway, open risks, and board briefing). | none | ceo |
| `smb_insights` | Dashboard insights: monthly cash flow (paid, due, expenses), receivables aging, expense/asset/contract rollups, value per client, cash trend and task/onboarding completion. | `months`? integer (1-120) | ceo, finance |
| `smb_assistant_context` | Plain-text business context for the active role (only sections the role may view), as SMBCraft's assistant sends it to a model. | none | all roles |
| `smb_save_snapshot` (writes) | Save a timestamped CEO executive snapshot to SQLite. | `note`? string | ceo |
| `smb_list_snapshots` | List all saved CEO executive snapshots in SMBCraft. | none | ceo |

### Clients, invoices & contracts

| Tool | What it does | Arguments | Roles |
|---|---|---|---|
| `smb_list_clients` | List all clients in SMBCraft. | none | ceo, finance, ops |
| `smb_add_client` (writes) | Add a client to SMBCraft. | `name` string, `company`? string, `email`? string, `notes`? string | ceo, ops |
| `smb_delete_client` (writes) | Delete an unreferenced client by id (fails while invoices or contracts point at it). | `id` string | ceo, ops |
| `smb_list_invoices` | List all invoices in SMBCraft. | none | ceo, finance |
| `smb_add_invoice` (writes) | Create a Draft invoice linked to a client_id (amount in cents). | `client_id` string, `title` string, `amount_cents` integer, `due_date`? string | ceo, finance |
| `smb_send_invoice` (writes) | Transition a Draft invoice to Sent. | `id` string | ceo, finance |
| `smb_mark_invoice_paid` (writes) | Mark an invoice as Paid by id. | `id` string | ceo, finance |
| `smb_list_contracts` | List all contracts in SMBCraft. | none | ceo, finance, ops |
| `smb_add_contract` (writes) | Create an active contract linked to a client_id (value in cents). | `client_id` string, `title` string, `value_cents` integer | ceo, ops |
| `smb_complete_contract` (writes) | Mark an Active contract as Completed. | `id` string | ceo, ops |

### Expenses & accounts

| Tool | What it does | Arguments | Roles |
|---|---|---|---|
| `smb_list_expenses` | List all expenses in SMBCraft. | none | ceo, finance |
| `smb_add_expense` (writes) | Log a business expense (amount in cents). | `vendor` string, `category` string, `amount_cents` integer, `deductible`? boolean | ceo, finance |
| `smb_delete_expense` (writes) | Delete an expense by id. | `id` string | ceo, finance |
| `smb_list_accounts` | List all bank and cash accounts in SMBCraft. | none | ceo, finance |
| `smb_add_account` (writes) | Add a bank or cash account (balance in cents). | `name` string, `institution`? string, `balance_cents` integer | ceo, finance |

### Tasks, assets & catalog

| Tool | What it does | Arguments | Roles |
|---|---|---|---|
| `smb_list_tasks` | List all operational tasks in SMBCraft. | none | ceo, ops, stockroom, viewer |
| `smb_add_task` (writes) | Add an operational task. | `title` string, `project`? string, `priority`? string (low/medium/high) | ceo, ops, stockroom |
| `smb_toggle_task` (writes) | Toggle a task done/open state by id. | `id` string | ceo, ops, stockroom |
| `smb_list_assets` | List all registered company assets in SMBCraft. | none | ceo, ops, stockroom, viewer |
| `smb_add_asset` (writes) | Register a company asset or hardware item (value in cents). | `name` string, `category`? string, `serial`? string, `value_cents` integer | ceo, ops, stockroom |
| `smb_list_products` | List all catalog products and stock levels in SMBCraft. | none | ceo, ops, stockroom, viewer |
| `smb_add_product` (writes) | Add a product/SKU to the catalog. | `sku` string, `name` string, `unit_price_cents` integer, `stock_qty` integer | ceo, ops, stockroom |
| `smb_adjust_stock` (writes) | Adjust a catalog product stock_qty by delta_qty. | `id` string, `delta_qty` integer | ceo, ops, stockroom |

### Team & knowledge

| Tool | What it does | Arguments | Roles |
|---|---|---|---|
| `smb_list_members` | List all team members and contractors in SMBCraft. | none | ceo |
| `smb_add_member` (writes) | Add a team member or contractor. | `name` string, `role`? string, `hourly_rate_cents` integer | ceo |
| `smb_list_wiki_pages` | List all internal wiki SOP pages in SMBCraft. | none | all roles |
| `smb_add_wiki_page` (writes) | Add an internal SOP or wiki playbook page. | `title` string, `category`? string, `body` string | ceo, ops |

### Search & export

| Tool | What it does | Arguments | Roles |
|---|---|---|---|
| `smb_search` | Search across clients, invoices, expenses, contracts, and tasks. | `query` string | all roles |
| `smb_export_csv` | Export one entity as RFC 4180 CSV (the role needs view access to that entity). | `entity` string (clients/invoices/expenses/contracts/tasks/accounts/assets/members/wiki/products) | all roles |

`?` marks an optional argument. Amounts are integer euro cents.
<!-- mcp-tools:end -->

## Tips

- All changes (new clients, invoices, expenses, contracts, tasks) persist automatically to SQLite.
- Use `File -> Reset Demo Seed` if you want to restore the sample Vienna studio dataset.
- Connect AI agents via `smbcraft-mcp mcp` to draft invoices, log expenses, or query cashflow over MCP.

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

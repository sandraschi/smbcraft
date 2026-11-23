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
- **MCP Stdio Server (34 tools, protocol `2026-07-28`)**: `.\start.ps1 -Mcp` (or `cargo run -p smbcraft-mcp -- mcp`; `.mcpb` manifest in `mcpb/manifest.json`)
- **Shortcuts**: `Ctrl + K` Command Palette, `F1` Help, `Ctrl + Mouse Wheel` zoom.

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

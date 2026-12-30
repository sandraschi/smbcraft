# People, timesheets, hiring, wiki and surveys

The **People & Knowledge** domain brings HR, time tracking, recruiting, internal documentation and customer feedback together.

![TeamCraft working time and HR dashboard](../screenshots/12_teamcraft.png)

## HR (`TeamCraft`) and Recruiting (`HireCraft`)

- **TeamCraft**: Time Clock, Austrian AZG section 26 timesheet, absence calendar, Leave Approval Kanban, balances, capacity, KV minimum wage checks and SMBCraft RBAC Onboarding / Employee Card (including billing and cost rates).
- **HireCraft**: job requisitions, candidate pipeline, interview scorecards, offers and hire-to-bus events with live open-requisition badges.

## Timesheets and Contract Billing (`TimeCraft`)

- **TimeCraft -> Week**: fastest entry point - people and contracts down the side, Monday to Sunday across. Type `1.5`, `1:30` or `90m` into any cell (future days are read-only; billed time cannot be lowered).
- **Contract budgets & profit**: tracks logged value against contract value (green `<80%`, amber `>=80%`, red `>=100%`) and shows cost/margin to roles that see team rates.
- **Bill unbilled time**: click **TimeCraft -> Budgets & billing -> Bill now** (or `smbcraft-mcp time bill --client <id>`) to send `timesheet.approved` into BillCraft (drafting `INV-TS-<client>-<yyyymmdd>`) or create a Draft invoice in SMBCraft.

## Company Wiki (`WikiCraft`) and Surveys (`FormCraft`)

- **WikiCraft**: seeded Company Handbook & SOPs, Markdown editor, SQLite FTS5 full-text search, `[[wiki-links]]` with backlinks, ADR Matrix, Wiki Graph and static site export.
- **FormCraft**: intake and survey form designer, live responses, NPS and sentiment analytics, and detractor routing.

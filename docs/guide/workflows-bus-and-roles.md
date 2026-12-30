# Workflows, Craft Bus, RBAC roles and AI Assistant

SMBCraft enforces role-based permissions and human approval gates across UI, CLI and MCP so automation never writes silently behind your back.

![FlowCraft approval-gated workflows](../screenshots/16_workflows.png)

## Approval-gated Workflows (`FlowCraft`)

A workflow combines a **trigger** (`Manual`, `Schedule`, `Condition` or `Event`), a **role**, and a sequence of **steps** (`query`, `condition`, `ai`, `compose`, `approval`, `tool`):
- **Human approval is mandatory**: every step that modifies data must follow an `approval` step. Runs pause at **FlowCraft -> Runs** (or `smbcraft-mcp flows approve <run>`) so you can review drafts before anything writes. MCP agents can start, answer and reject runs, but are **refused** from approving them.
- **9 built-in templates**: `payment_reminders`, `month_end_close`, `weekly_briefing`, `runway_alarm`, `low_stock_reorder`, `sop_to_tasks`, `standup_digest`, `contract_renewals` and `onboarding_tasks` (plus `bill_unbilled_time` and `contract_budget_watch`).
- Nothing runs silently in the background; trigger due workflows with **Run due now**, `smbcraft-mcp flows due` or a scheduled task.

## Craft Bus (`FlowCraft -> Craft bus`)

Embedded crafts exchange events through the `craft-biz` bus:
- Paid **ShopCraft** orders automatically flow to **BillCraft** (booking an invoice; refunds cancel and file a **TaskCraft** task) and **StockCraft** (moving inventory).
- Inspect waiting, applied and rejected events (with rejection reasons) on **FlowCraft -> Craft bus** and click **Watch now** to trigger event workflows.

## Roles (RBAC)

Enforced in `smbcraft-core` across GUI, CLI and MCP (`--role` or `SMBCRAFT_ROLE`):
`ceo`, `finance`, `ops`, `stockroom`, `viewer`, `bookkeeper`, `hr` and `tax_adviser`. Undo/redo checks every permission the original change needed; workflow runs and bus history are never undone.

## Live-Grounded AI Assistant

Connect local models (Ollama, LM Studio) or an OpenAI-compatible provider under **Assistant -> AI Provider** (zero stored API keys). Prompts are grounded in SMBCraft plus live metrics from online embedded craft databases.

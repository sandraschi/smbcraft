# Finance, billing, bookkeeping and wealth

In linked mode (running on a real database), SMBCraft reads and writes directly through each embedded craft's own store so there is one source of truth across invoices, books, expenses and contracts.

![BillCraft invoicing embedded inside SMBCraft](../screenshots/02_billcraft.png)

## Executive Cockpit (`HelmCraft`) and Founding (`SetupCraft`)

- **Executive Overview**: real-time P&L rollup, Attention list (what is late, low or waiting), and the clickable **Live Craft Fleet Pulse** reading live metrics from all online sibling craft databases.
- **HelmCraft Studio**: 10-view telemetry cockpit, 12-month cashflow forecast, running projects and board briefing export.
- **SetupCraft**: guided founding checklists for **Austria** (`Einzelfirma / EPU`, `FlexCo / FlexKapG`, `GmbH`), **UK** (`Sole Trader`, `UK Ltd`) and **US** (`Single-Member LLC`, `Multi-Member LLC`, `Delaware C-Corp`).

## Invoicing (`BillCraft`) and Bookkeeping (`BuchCraft`)

- **BillCraft**: invoices, line items, recurring subscriptions, ebInterface XML, XRechnung/Peppol parties, SEPA and live overdue badges. Payment reminder levels are tracked per invoice (`smb_record_reminder`); AI drafts reminders and you send emails yourself.
- **BuchCraft**: double-entry EKR ledger, Austrian U30 VAT prefill, bank CSV inbox, journal, balances, storno and draft approvals (expenses filed in SMBCraft land here as draft bookings for the bookkeeper).

## Expenses (`SpendCraft`) and Wealth (`MoneyCraft`)

- **SpendCraft**: Claims Inbox, Austrian Fahrtenbuch mileage log, `§26 EStG` per diem, UK AMAP / US IRS mileage calculators and ISO 20022 SEPA `pain.001` XML export.
- **MoneyCraft**: 11 embedded workspaces including Personal Wealth & Inflation Simulator, FIFO Portfolio Ledger (with Austrian KESt estimate) and delayed-quote Market Terminal.

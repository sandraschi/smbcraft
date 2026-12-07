# Expenses, Travel, SEPA & Wealth (`SpendCraft` + `MoneyCraft`)

Track statutory mileage, domestic/foreign per diems, SEPA batch payouts, and sovereign wealth/portfolio projections in one unified finance domain.

![SpendCraft Expenses](screenshots/04_spendcraft.png)

## SpendCraft (Expenses, Fahrtenbuch, EStG Travel & SEPA)

- **Pages**: `Finance & Billing > SpendCraft` (`Claims Inbox`, `Fahrtenbuch (Trips)`, `Reisekosten (EStG)`, `SEPA pain.001 Batches`)
- **Embedded Crate**: `spendcraft-app` (`%LOCALAPPDATA%\spendcraft\spendcraft.db`)
- **Capabilities**: Receipt and expense claim workflow with Austrian VAT split (`U20` / `U10` / `U13`), Kleinbetragsrechnung check, statutory **Fahrtenbuch** mileage log with passenger surcharge, Austrian BMF domestic and foreign per diem engine (`§26 EStG`) plus UK AMAP 2026 & US IRS 2026 mileage calculators, and **ISO 20022 `pain.001.001.03` SEPA batch XML** export.
- **Live Integration**: Pending submitted claims surface as a live sidebar badge and feed the Live Craft Fleet Pulse.

## MoneyCraft (Personal Wealth, Portfolio Ledger & Financial Terminal)

- **Pages**: `Finance & Billing > MoneyCraft` (`Wealth & Cashflow`, `Portfolio Ledger` + full 11-workspace switcher bar)
- **Embedded Crate**: `moneycraft-ui` (`%LOCALAPPDATA%\moneycraft\moneycraft.db`)
- **Capabilities**: Personal Wealth & Inflation Erosion Simulator (Girokonto, Festgeld, Bausparer), Sovereign Portfolio Ledger (FIFO cost basis, Austrian 27.5% KESt estimate, broker CSV import), Bloomberg-style market chart terminal, multi-asset compare, data source auditor, derivatives desk, paper trading sandbox, AI workflows, honeypot auditor, and backtester.

![MoneyCraft Terminal](screenshots/05_moneycraft.png)

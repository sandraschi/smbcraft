# Invoicing & Double-Entry Bookkeeping (`BillCraft` + `BuchCraft`)

Sovereign EU/Austrian invoicing and double-entry accounting running in-process on shared SQLite databases with zero cloud lock-in.

![BillCraft Invoicing](screenshots/02_billcraft.png)

## BillCraft (Invoicing, Subscriptions & E-Invoicing)

- **Pages**: `Finance & Billing > BillCraft` (`Invoices`, `Subscriptions & Setup`)
- **Embedded Crate**: `billcraft-app` (`%LOCALAPPDATA%\billcraft\billcraft.db`)
- **Capabilities**: Line-item invoices, recurring subscriptions, Paid/Issued/Overdue KPIs, Austrian **ebInterface XML**, **XRechnung / Peppol** party metadata, SEPA payment references, and payment reminder tracking (`smb_record_reminder`).
- **Live Integration**: Overdue invoice counts surface as a live sidebar badge and top-bar alert; invoice records are searchable from `Ctrl+K`.
- **ShopCraft Bus**: Automatically books paid `ShopCraft` orders as invoices (30-day terms for wholesale; refunds cancel the invoice and open a `TaskCraft` task).

## BuchCraft (Double-Entry Ledger & Austrian VAT / U30)

- **Pages**: `Finance & Billing > BuchCraft` (`Overview`, `Journal`, `Balances`, `Account Ledger`, `Bank CSV Inbox`, `U30 VAT Prefill`, `Drafts & Approval`, `Accounts & Setup`)
- **Embedded Crate**: `buchcraft-app` (`%LOCALAPPDATA%\buchcraft\buchcraft.db`)
- **Capabilities**: Sovereign Austrian EKR chart of accounts, bank CSV import inbox (Erste George, Raiffeisen, Bank Austria), **U30 VAT prefill** calculation, storno reversals, and draft posting approval.
- **Linked Mode**: Expenses added in SMBCraft arrive in `BuchCraft` as draft bookings for the bookkeeper to review and post.

![BuchCraft Bookkeeping](screenshots/03_buchcraft.png)

## Planned: Gesellschafter-Verrechnungskonto Watch

Not built yet. BuchCraft will track each shareholder's Verrechnungskonto against the EUR 50,000 threshold of Austrian § 8 Abs. 2a KStG (from fiscal years ending in 2027), keep a loan register fed by ContractCraft and prepare a Steuerberater worksheet. See [09_verrechnungskonto.md](09_verrechnungskonto.md).

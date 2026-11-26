# `smbcraft-core` (L1 Small-Business Domain Engine & SQLite Store)

Pure-Rust L1 domain engine for **SMBCraft**:

- SQLite (`rusqlite 0.43`) store at `%LOCALAPPDATA%\smbcraft\smbcraft.db` (or `--db <PATH>`), sharing sibling DBs with standalone craft apps.
- Universal `Command::dispatch` bus: clients, invoices, payment reminders, contracts, expenses, accounts, tasks, assets, products/stock, team members, wiki pages, timesheets (`timecraft`), human-in-the-loop workflows (`flowcraft`), ShopCraft bus inbox, RBAC enforcement, and live omnibus fleet telemetry (`fleet.rs`).

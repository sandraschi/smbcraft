# Changelog

## [0.1.0] - 2026-11-22

### Added
- Initial 3-tier Pure-Rust umbrella workspace (`smbcraft-core`, `smbcraft-mcp`, `smbcraft-app`).
- L1 SQLite-backed business core (`rusqlite` bundled) covering Clients, Invoices, Expenses, Contracts, Tasks, and P&L Summary via `Command::dispatch`.
- L2 `clap` CLI (`--json`, `--db`) and pure JSON-RPC MCP `2026-07-28` stdio server (`8` tools).
- L3 `eframe`/`egui` desktop suite with Dashboard, Invoices, Expenses, Contracts, Clients, Tasks, Chat, and 5-tab Help views, Dark/Light WCAG AAA themes, `English`/`Deutsch` locale, `Ctrl+Wheel` zoom, and `Ctrl+K` Command Palette.
- Seeded sample Vienna studio dataset for immediate first-paint exploration.

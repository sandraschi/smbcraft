# SmbCraft v0.2.0

Changes since v0.1.0:

- docs(readme): link Product Requirements Document (docs/PRD.md)
- docs(prd): add human-readable Part 1 per Two-Part PRD Standard
- docs: add llms.txt index for LLM agents
- feat(onboarding): import setupcraft package to SQLite DB and drain company.onboarded from SMB bus
- feat(tier2,tier3): add startup/UVA/BMD/ebInterface exports, BOM-to-runway link, bus flows, AI grounding, and UI tests
- feat(tier1,dealcraft): embed DealCraft (19th craft), add PRD, manifest hygiene, and NSIS build log
- docs(booklet): add DesignCraft A5 PDF + EPUB 3 Owner's Manual and vendored builder
- docs: add 8 domain sub-READMEs covering all 18 embedded SMBCraft apps and link manuals
- style(smbcraft-app): cargo fmt setup.rs (CI red on fmt --check since 3 Dec)
- feat(setup,helm): add 14x employer cost, convertible dilution, grant directory, and 1-click bus sync
- feat(smbcraft-core): contracts are ContractCraft drafts when linked
- fix(start): make PowerShell 5.1 find its own modules again
- feat(smbcraft-core): expenses become BuchCraft draft bookings when linked
- feat(smbcraft-core): products and stock live in StockCraft when linked; docs
- feat(smbcraft-core): tasks are TaskCraft issues when linked
- feat(smbcraft-core): invoices live in BillCraft when linked
- feat(smbcraft): watch the craft bus instead of draining it; link to the embedded crafts
- fix(smbcraft-app): check every embedded craft's UI text against the bundled fonts
- docs: add 1970s promo poster (assets/poster_70s.svg); HELP.md Functions heading for craft-floor gate
- ci: check out the sibling craft repos SMBCraft embeds

## Install

Download the per-user `smbcraft-0.2.0-setup.exe` (no admin rights, adds a
Start Menu entry and an uninstaller) or the plain `.exe` files below.
`SHA256SUMS.txt` lists the checksums. The owner's manual is attached as PDF
(print, A5) and EPUB (phone, tablet, e-reader). The exes are unsigned:
Windows SmartScreen may ask, choose "More info" then "Run anyway".

---

_Previous release notes, kept for reference (full history in CHANGELOG.md):_

## 0.1.0 (2026-11-28)

First public GitHub release of **SMBCraft**, a pure-Rust, local-first Small Business & Freelancer Backoffice Suite embedding 16 standalone craft applications in-process with a unified CLI + MCP `2026-07-28` command bus (`smbcraft-mcp`), native GPU desktop workbench (`smbcraft-app`), and bundled SQLite (`rusqlite 0.43`) persistence.

### Highlights
- **16 Embedded Back-Office Crafts**: `setupcraft` (AT/UK/US founding wizard), `helmcraft` (CEO/CFO cockpit), `billcraft` (invoicing & Kanban pipeline), `buchcraft` (double-entry ledger & AT U30), `spendcraft` (expenses, Fahrtenbuch & SEPA), `moneycraft` (wealth & portfolio), `gaincraft` (CRM & Customer 360), `contractcraft` (contracts & Ed25519 seals), `assetcraft` (IT inventory & AfA), `stockcraft` (warehouse & barcode), `shopcraft` (8-channel POS & storefronts), `taskcraft` (Kanban & issues), `deskcraft` (support helpdesk), `teamcraft` (AZG time & HR), `hirecraft` (recruiting pipeline), `wikicraft` (FTS5 knowledge base), and `formcraft` (forms & NPS).
- **Executive Telemetry & Workflows**: Live cross-DB Fleet Pulse, TimeCraft weekly timesheets, FlowCraft approval-gated workflow engine (9 templates), ShopCraft event bus bridge, global `Ctrl+K` command palette, and live-grounded AI assistant.
- **Native GPU UI**: 10 WCAG-checked skins (including Daylight, High Contrast, LCARS, Baroque Velvet & Gold, Synthwave), `Ctrl+Wheel` zoom, `English`/`Deutsch` locale, and zero Electron or runtime dependencies.
- **Release Assets**: Plain Windows executables (`smbcraft-app.exe`, `smbcraft-mcp.exe`), per-user NSIS installer, MCPB bundle, and `SHA256SUMS.txt`.

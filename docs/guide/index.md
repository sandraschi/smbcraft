# SMBCraft User Guide

Welcome to SMBCraft, a local-first Small Business & Freelancer Backoffice Suite written in pure Rust. It embeds 18 standalone back-office craft apps in-process with live cross-DB executive telemetry, role-based access control (RBAC), approval-gated workflows, encrypted backups, 10 WCAG-verified skins and a 73-tool CLI/MCP bus.

**Note:** SMBCraft has not yet been used for a real company's books. Treat every tax figure and export as a draft to verify with your accountant.

![SMBCraft Executive Overview in Midnight skin](../screenshots/00_overview_midnight.png)

## Start here

1. [Getting started](getting-started.md): install SMBCraft, start an empty company or explore the Vienna Studio demo, switch skins and languages, and search everything with `Ctrl+K`.
2. [Finance, billing, bookkeeping and wealth](finance-and-billing.md): Executive Cockpit (`HelmCraft`), Founding Desk (`SetupCraft`), `BillCraft`, `BuchCraft`, `SpendCraft` and `MoneyCraft`.

## Operations, people and automation

3. [Clients, contracts, stock, POS and support](sales-stock-and-operations.md): `GainCraft`, `ContractCraft`, `AssetCraft`, `StockCraft`, `ShopCraft`, `TaskCraft` and `DeskCraft`.
4. [People, timesheets, hiring, wiki and surveys](people-timesheets-and-knowledge.md): `TeamCraft`, `TimeCraft` billing and contract budgets, `HireCraft`, `WikiCraft` and `FormCraft`.
5. [Workflows, Craft Bus, RBAC roles and AI Assistant](workflows-bus-and-roles.md): approval-gated `FlowCraft` automations, 9 templates, ShopCraft event bus, 8 RBAC roles and the grounded AI Assistant.
6. [Encrypted backup and restore](backup-and-restore.md): two-copy daily backups (`SetupCraft -> Backup`), weekly automated restore tests, recovery key and restoring on a new PC.

## Automation and help

7. [Working headless, CLI, MCP and shortcuts](working-headless-and-troubleshooting.md): `smbcraft-mcp` CLI & 73-tool stdio server, linked-mode concurrency safety and keyboard shortcuts.

## About this guide

- For visual tours of all 18 embedded apps, see [docs/SUBAPPS.md](../SUBAPPS.md).
- For deep per-domain reference and PRD specs, see `docs/01_*.md` through `docs/09_*.md`.
- The same chapters in `docs/guide/` also build the offline PDF and EPUB 3 Owner's Manual in `docs/booklet/`.

---
created: 2026-12-03T23:48:00+01:00
agent: agy
model: gemini-4
status: done
tags: [smbcraft, rust, handover, craft-biz, portfolio-audit]
pinned_head: 315bae2
pinned_dirty: 1
---

## What's happening right now
SMBCraft is at v0.1.0 (active development as of 2026-12-03, commit `315bae2`) as the flagship pure-Rust Small Business & Freelancer Backoffice Suite embedding 16 standalone back-office craft applications in-process (`setupcraft`, `helmcraft`, `billcraft`, `buchcraft`, `spendcraft`, `moneycraft`, `gaincraft`, `contractcraft`, `assetcraft`, `stockcraft`, `shopcraft`, `taskcraft`, `deskcraft`, `teamcraft`, `hirecraft`, `wikicraft`, `formcraft`), with 67 MCP tools, 10 WCAG-checked skins, live cross-DB executive telemetry, timesheets (`timecraft`), approval-gated workflows (`flowcraft`), and linked mode reading/writing sibling SQLite databases directly.

## Last concrete action
- Audited `Cargo.toml` (v0.1.0), `README.md`, `HELP.md`, `docs/SUBAPPS.md`, `mcpb/`, `installer/`, and latest commit `315bae2` (`feat(setup,helm): add 14x employer cost, convertible dilution, grant directory, and 1-click bus sync`).
- Verified `README.md` is fully up to date; left pre-existing dirty `Cargo.lock` untouched (`pinned_dirty: 1`).

## Next step
Add a formal `docs/PRD.md` summarizing SMBCraft's umbrella architecture and boundaries, and complete the NSIS installer release build (`installer/craft-installer.nsi` + `scripts/release.ps1`).

## Blockers
None.

## Open items from earlier handovers
None (first dated handover in this repository).

## Context the next agent needs
- **Replaces:** Fragmented multi-vendor SMB SaaS stack (QuickBooks/BMD, Stripe, Expensify, Linear, Zendesk, Gainsight, Ironclad, Personio, Greenhouse, Confluence, Typeform, Shopify POS, Snipe-IT) with a single ~40 MB native GPU desktop workbench (`smbcraft-app`) and headless MCP server (`smbcraft-mcp`).
- **Deliberate boundaries (not missing features):** Zero Electron, zero cloud lock-in, zero stored AI API keys (local Ollama/LM Studio or user-supplied OpenAI-compatible endpoint); workflow automation (`flowcraft`) never writes before human approval; payment reminders draft text only (sending email stays with the user).
- **Known honest gaps:** NSIS current-user installer is marked Partial (scaffold vendored, release build verified at `target/release/smbcraft-app.exe`); no standalone `docs/PRD.md` yet (detailed specs live in `README.md`, `HELP.md`, and `docs/SUBAPPS.md`).
- **Cross-app bus & linked mode:** Reads and writes embedded crafts' own SQLite databases in linked mode and surfaces waiting/applied/rejected `craft-biz` bus events in `FlowCraft > Craft bus`.

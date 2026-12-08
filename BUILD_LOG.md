# SMBCraft Build Log

## 2026-12-08 -- v0.1.0 + DealCraft Embed + Per-User NSIS Installer Verification

- **Embedded `dealcraft-app`** (9 CRM views under `SALES & OPERATIONS`: Pipeline, My Work, Deals, Leads, Contacts, Organizations, Activities, Quotes, CRM Settings), bringing SMBCraft to 19 bundled crafts (17 embedded standalone back-office apps).
- **Fixed pre-existing test gate failure**: `app::tests::ui_text_only_uses_characters_the_bundled_font_draws` failed after upstream `craft-biz-ui` added OS-fallback CJK translations (`i18n.rs`) and macOS Hiragino font names (`theme.rs`). Scoped CJK exclusion to `craft-biz-ui` while keeping strict bundled-font checks across all other crates and locales.
- **Manifest hygiene**: Added `[lints] workspace = true` to `xtask/Cargo.toml` and inherited `repository.workspace = true` in `crates/smbcraft-app/Cargo.toml`.
- **NSIS audit (`installer/craft-installer.nsi`)**:
  - Pure-Rust per-user installer (`RequestExecutionLevel user`, `Unicode true`, `SetCompressor /SOLID lzma`).
  - Installs to `$LOCALAPPDATA\Programs\SmbCraft`; app data stays in `%LOCALAPPDATA%\smbcraft` and is preserved on uninstall.
  - Bundles `smbcraft-app.exe`, `smbcraft-mcp.exe`, `README.md`, `HELP.md`, `CHANGELOG.md`, Start Menu shortcuts, and HKCU `Uninstall` / `App Paths` registry keys.
  - Note: `smbcraft-mcp.exe` is often held open by the active host MCP client on developer machines; release builds of `smbcraft-app.exe` and `makensis.exe` succeed cleanly using the built release binaries.

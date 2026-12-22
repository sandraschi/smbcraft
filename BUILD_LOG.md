# SMBCraft Build Log

## 2026-12-22 -- v0.4.0 (full release)

- **Gates**: `cargo run -p xtask -- ci`, all 7 steps (fmt, clippy, 248 tests passed and 1 ignored, assets, layers, wasm, deny), then the same tests again in `scripts/release.ps1`.
- **Where it was built**: a clean clone with clean clones of the sibling crafts beside it, `CARGO_TARGET_DIR` outside the repo, and `LOCALAPPDATA` pointed at an empty folder so no smoke test could open real databases. This also kept uncommitted StockCraft work out of the build.
- **First CI run failed at `assets`**: the new manual needs an ATTRIBUTION.md entry per file. Add it together with the manual.
- **Commit guard took the manual PDF for text** (its first bytes look like text). PDF, EPUB and DesignCraft files are now `binary` in `.gitattributes`.
- **Checks on the shipped files**: checksums, silent install, start, window looked at, MCP `initialize` and `tools/list` (72 tools), uninstall with nothing left behind.
- **Result**: GitHub release v0.4.0 with 8 assets; digests on GitHub match the local files. The 17 sibling crafts were released the same day.

## 2026-12-22 -- documentation screenshots without the app's styling

- **Bug**: `capture_doc_screenshots` opens a new egui context per shot, but the app styles a context only when the skin changes. Shots `10` to `19` had egui's default buttons, fields and spacing. Fixed by resetting `applied_skin` per shot.
- **Also fixed there**: render and save errors were ignored, so a failed shot kept the old image; demo-data toasts covered pages; crafts printed the local user path; the temporary databases were never deleted.
- **Fast run**: one process per craft with `SMBCRAFT_SHOTS=<name part>` takes about 30 seconds for all 55.

## 2026-12-12 -- v0.3.1 (top-bar fix, security updates, deny clean)

- **Gates**: `cargo run -p xtask -- ci` green (fmt, clippy, 226 tests passed and 1 ignored, assets, layers, wasm, deny); `craft-gates.py all` 6 of 6. CI run 49019777648 green on Linux, Windows and macOS before publishing.
- **Blocked binary, different way round it**: `target\release\smbcraft-mcp.exe` was again held open by the Antigravity host (PID 76720). Not stopped this time: the release was built with `CARGO_TARGET_DIR` pointed at a temporary directory (3.3 GB, removed afterwards). `scripts/release.ps1` respects that variable.
- **Screenshots**: `capture_doc_screenshots` needs `WGPU_BACKEND=vulkan` when started from a tool shell on Goliath; the default and dx12 fail with `Device(Lost)`.
- **Result**: smoke app/cli/MCP initialize ok; app 66.3 MB, mcp 8.8 MB, setup 22.1 MB, portable zip, mcpb 3.6 MB, SHA256SUMS; tag `v0.3.1` pushed; GitHub release with all 6 assets.

## 2026-12-12 -- v0.3.0 (i18n catalogs + command registry + German UI)

- **Gates, scoped**: `cargo fmt --all --check` (as run by `scripts/release.ps1`) also formats local path-dependencies and fails on rustfmt drift in the `databasecraft` checkout (`skills.rs`, `main.rs` - style-only, newer stable rustfmt). Not smbcraft code, other repo, left alone. smbcraft's own 5 crates pass `cargo fmt -p ... -- --check` (exit 0); `cargo clippy --workspace --all-targets --all-features -- -D warnings` exit 0; `cargo test --workspace` exit 0. Published with `-SkipGates` after these manual runs.
- **Blocked binary**: `target\release\smbcraft-mcp.exe` was held open by the Antigravity IDE host (PID 72340, running since 2026-12-09). Stopped with Sandra's explicit go, verified exit, re-ran publish.
- **Pre-existing warnings (siblings, not fixed here)**: `missing [lints] to inherit [workspace.lints]` in `wikicraft-app`, `moneycraft-ui`, `taskcraft-app` manifests. Belongs to those repos.
- **Result**: smoke 7/7 + app/cli/MCP initialize ok; `dist/` staged (app 65.8 MB, mcp 8.8 MB, setup 21.9 MB, portable zip, mcpb 3.6 MB, SHA256SUMS); tag `v0.3.0` pushed; GitHub release with all 6 assets.

## 2026-12-08 -- v0.1.0 + DealCraft Embed + Per-User NSIS Installer Verification

- **Embedded `dealcraft-app`** (9 CRM views under `SALES & OPERATIONS`: Pipeline, My Work, Deals, Leads, Contacts, Organizations, Activities, Quotes, CRM Settings), bringing SMBCraft to 19 bundled crafts (17 embedded standalone back-office apps).
- **Fixed pre-existing test gate failure**: `app::tests::ui_text_only_uses_characters_the_bundled_font_draws` failed after upstream `craft-biz-ui` added OS-fallback CJK translations (`i18n.rs`) and macOS Hiragino font names (`theme.rs`). Scoped CJK exclusion to `craft-biz-ui` while keeping strict bundled-font checks across all other crates and locales.
- **Manifest hygiene**: Added `[lints] workspace = true` to `xtask/Cargo.toml` and inherited `repository.workspace = true` in `crates/smbcraft-app/Cargo.toml`.
- **NSIS audit (`installer/craft-installer.nsi`)**:
  - Pure-Rust per-user installer (`RequestExecutionLevel user`, `Unicode true`, `SetCompressor /SOLID lzma`).
  - Installs to `$LOCALAPPDATA\Programs\SmbCraft`; app data stays in `%LOCALAPPDATA%\smbcraft` and is preserved on uninstall.
  - Bundles `smbcraft-app.exe`, `smbcraft-mcp.exe`, `README.md`, `HELP.md`, `CHANGELOG.md`, Start Menu shortcuts, and HKCU `Uninstall` / `App Paths` registry keys.
  - Note: `smbcraft-mcp.exe` is often held open by the active host MCP client on developer machines; release builds of `smbcraft-app.exe` and `makensis.exe` succeed cleanly using the built release binaries.

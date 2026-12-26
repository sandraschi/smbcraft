# SMBCraft Build Log

## 2026-12-26 -- v0.5.1 (full release, security)

- **Gates**: `cargo run -p xtask -- ci`, all 7 steps (332 tests passed, 1 ignored) on the release commit's content, then `scripts/release.ps1 -SkipGates`. CI on GitHub was green on Linux, Windows and macOS for 51ea044, the commit before the release commit; the release commit changes only the version, the changelog and the notes.
- **Where it was built**: `D:\Dev\_relbuild\smbcraft-0.5.1`, clean clones from GitHub of the 18 sibling crafts and databasecraft, smbcraft cloned from the local release commit, `CARGO_TARGET_DIR` outside the repo, `LOCALAPPDATA` pointed at an empty folder, 3 build jobs. 41 minutes, no failure.
- **Commits built from**: smbcraft cbb85b2; the siblings and databasecraft are the same commits as for v0.5.0 below. craft-biz is the git tag v0.3.11.
- **Installer audit**: same finding as for v0.5.0; `installer/craft-installer.nsi` is unchanged since v0.4.0.
- **Checks on the shipped files** (26, all passed): checksums, silent install, installed files identical to the shipped ones, MCP `initialize` and `tools/list` (73 tools), `status`, `smbcraft-app --smoke`, the three new roles, an agent refused for `approve_run`, `reset_demo_seed` and founding with `reset_demo`, silent uninstall with nothing left, the user's own database unchanged. The window was not opened and not looked at.
- **Not done before publishing**: commit 51ea044 (undo keeps the bus history) had no review by a second agent.
- **Sizes**: app 76.8 MiB, mcp 18.4 MiB, setup 27.0 MiB, portable zip 39.7 MiB, mcpb 7.4 MiB.
- **Result**: GitHub release v0.5.1 with 6 assets; digests on GitHub match the local files, and the downloaded installer is byte for byte the tested one. The manual was not rebuilt.

## 2026-12-24 -- v0.5.0 (full release)

- **Gates**: `cargo run -p xtask -- ci`, all 7 steps (fmt, clippy, 302 tests passed and 1 ignored, assets, layers, wasm, deny) on the release commit's content. `scripts/release.ps1` then ran with `-SkipGates`, because those gates had just passed on the same files.
- **Where it was built**: `D:\Dev\_relbuild\smbcraft-0.5.0`, clean clones from GitHub of smbcraft, its 18 sibling crafts and databasecraft (moneycraft needs it), `CARGO_TARGET_DIR` outside the repo, `LOCALAPPDATA` pointed at an empty folder. Another session was pushing to the crafts that morning, so the commits were recorded before the build.
- **Commits built from**: smbcraft 38300e6 (release commit on 0682fb1), assetcraft 6af2df0, billcraft 959a943, buchcraft 7a7e8ed, contractcraft 49456fa, dealcraft 14ec2ee, deskcraft 9061aa3, formcraft ce7f062, gaincraft 338be1a, helmcraft 18b9ae6, hirecraft 0780a4e, moneycraft eba4141, setupcraft 7f0fc29, shopcraft ff09ec4, spendcraft 8a0720f, stockcraft bd07bfd, taskcraft f98d984, teamcraft f2aefac, wikicraft d890f54, databasecraft 539f023. craft-biz is the git tag v0.3.11.
- **First release build failed**: `rustc-LLVM ERROR: out of memory` in `lopdf` with 6 build jobs while other sessions were compiling. The second run with `CARGO_BUILD_JOBS=3` passed.
- **Installer audit**: `installer/craft-installer.nsi` is the vendored per-user script, unchanged since v0.4.0. `TAURI_PRODUCTION_PITFALLS.md` sections A to J are about a Tauri webview with a Python backend; of them only the per-user paths and the close-the-running-app hook apply here, and both are in the script.
- **Checks on the shipped files**: checksums, silent install, MCP `initialize` and `tools/list` (73 tools) and `status` from the installed programs, `smbcraft-app --smoke`, silent uninstall with no folder, registry key or Start Menu entry left. The window was not opened and not looked at.
- **Sizes**: app 80.6 MB, mcp 19.3 MB (9.5 MB in v0.4.0; the backup code is new), setup 28.3 MB, portable zip 40.2 MB, mcpb 7.7 MB.
- **Result**: GitHub release v0.5.0 with 6 assets; digests on GitHub match the local files. The manual was not rebuilt; README links to the v0.4.0 manual.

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

# Storytold Beta Readiness Checklist - SMBCraft

**Target Intake:** https://getartcraft.com/beta

- [x] Standalone fresh-clone build (zero `../sibling` path deps)
- [x] Dual license `MIT OR Apache-2.0` (`LICENSE-MIT`, `LICENSE-APACHE`)
- [x] `NOTICE` non-affiliation disclaimer + `ATTRIBUTION.md` SPDX allowlist
- [x] `#![forbid(unsafe_code)]` and `clippy::deny(unwrap_used, expect_used, panic, todo, unimplemented)` across all crates
- [x] Universal Command Bus (`Command::dispatch`) shared by CLI, MCP stdio (`14` tools), and `egui` desktop app
- [x] High-contrast Light + Dark themes + `Ctrl + Wheel` zoom + all 8 craft-floor menus + 5-tab Help
- [x] Tier 3 test coverage (`>= 100` tests)
- [x] Cross-platform GitHub Actions CI workflow (`.github/workflows/ci.yml`)
- [x] `CHANGELOG_LATEST.md` + `scripts/release.ps1` + `installer/craft-installer.nsi`
- [ ] Dark + Light desktop screenshots captured (`docs/screenshots/`)
- [ ] Push to GitHub (`sandraschi/smbcraft`) and cut release tag
- [ ] Submit 4-field application at https://getartcraft.com/beta

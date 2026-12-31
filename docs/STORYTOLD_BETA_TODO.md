# Storytold Beta Readiness Checklist - SMBCraft

**Target Intake:** https://getartcraft.com/beta

Checked against the code on 2026-12-23. An earlier version of this list ticked the
fresh-clone build and gave 14 MCP tools; both were wrong.

- [ ] Standalone fresh-clone build. Not met: `crates/smbcraft-app`, `smbcraft-core` and `smbcraft-mcp` have 24 path dependencies on 17 sibling repositories (`../../../billcraft/...`), and CI clones 19 siblings at their head. Storytold rules 9 (no app-on-app crate dependencies) and 10 (git dependencies from storytold only) are both open. Started 2026-12-31: craft-biz (`biz/`) and hirecraft (`modules/hirecraft/`) now live in this repository and need no sibling; the other crafts follow one by one (plan: `mcp-central-docs/projects/smbcraft/SMBCRAFT_MONOREPO_PLAN.md`).
- [x] Dual license `MIT OR Apache-2.0` (`LICENSE-MIT`, `LICENSE-APACHE`)
- [x] `NOTICE` non-affiliation disclaimer + `ATTRIBUTION.md` SPDX allowlist
- [x] `#![forbid(unsafe_code)]` and `clippy::deny(unwrap_used, expect_used, panic, todo, unimplemented)` across all crates
- [x] Universal Command Bus (`Command::dispatch`) shared by CLI, MCP stdio (`73` tools), and `egui` desktop app
- [x] High-contrast Light + Dark themes + `Ctrl + Wheel` zoom + all 8 craft-floor menus + 5-tab Help
- [x] Tier 3 test coverage (`>= 100` tests)
- [x] Cross-platform GitHub Actions CI workflow (`.github/workflows/ci.yml`). The macOS job does not get a runner, so the run shows red; Windows and Linux pass.
- [x] `CHANGELOG_LATEST.md` + `scripts/release.ps1` + `installer/craft-installer.nsi`
- [x] Dark + Light desktop screenshots captured (`docs/screenshots/`)
- [x] Push to GitHub (`sandraschi/smbcraft`) and cut release tag (v0.4.0, 2026-12-22)
- [ ] Agent entry point refuses to start without `--automation-read-root` and `--automation-write-root` (rule 18). Not built: `smbcraft-mcp mcp` takes neither flag.
- [x] Skin names that are other companies' marks renamed (rule 22): the space skin is called "Starship Console" since 0.5.2.
- [ ] CI on storytold/craft-common-actions (rule 17).
- [ ] German reviewed by a person, or moved to storytold/craft-i18n (rule 16). It is machine translated today.
- [ ] Accessibility tree read with the screenshots (rule 21).
- [ ] Submit 4-field application at https://getartcraft.com/beta

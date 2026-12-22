# Attribution & Third-Party Licenses

SMBCraft uses exclusively permissive, non-copyleft open-source dependencies in compliance
with the Storytold `craft-contrib` SPDX allowlist (`MIT`, `Apache-2.0`, `BSD-2-Clause`,
`BSD-3-Clause`, `ISC`, `Unicode-3.0`, `Zlib`).

| Dependency | License | Purpose |
|---|---|---|
| `eframe` / `egui` | MIT / Apache-2.0 | Pure-Rust immediate-mode GPU GUI framework |
| `egui_kittest` | MIT / Apache-2.0 | Headless UI testing and snapshot verification |
| `serde` / `serde_json` | MIT / Apache-2.0 | Serialization and JSON-RPC data exchange |
| `clap` | MIT / Apache-2.0 | Type-safe CLI argument parsing |
| `thiserror` | MIT / Apache-2.0 | Ergonomic typed domain error handling |
| `uuid` | MIT / Apache-2.0 | Stable entity identifiers |
| `chrono` | MIT / Apache-2.0 | Timestamp and due-date handling |
| `rusqlite` | MIT | Bundled SQLite persistence |
| `dejavu` (via `craft-biz-ui`) | MIT / Apache-2.0 crate; fonts under the DejaVu (Bitstream Vera) font licence | Bundled DejaVu Sans fallback so symbols draw without system fonts |

## Asset Provenance

| Asset | Author | Source | Licence | Notes |
|---|---|---|---|---|
| `assets/smb.svg` | SMBCraft contributors | Original procedural vector emblem | MIT OR Apache-2.0 | App emblem / domain asset |
| `assets/poster_70s.svg` | SMBCraft contributors | Original vector artwork, written in this repo | MIT OR Apache-2.0 | 1970s-style promo poster |
| `assets/MANIFEST.txt` | SMBCraft contributors | Generated manifest in this repo: the size floor each shipping asset must meet | MIT OR Apache-2.0 | Not an image; read by the asset check, not shipped to users |
| `docs/screenshots/00_overview_baroque.png` | SMBCraft contributors | Rendered from the app with egui_kittest (wgpu) | MIT OR Apache-2.0 | README / HELP screenshot |
| `docs/screenshots/00_overview_carbon.png` | SMBCraft contributors | Rendered from the app with egui_kittest (wgpu) | MIT OR Apache-2.0 | README / HELP screenshot |
| `docs/screenshots/00_overview_daylight.png` | SMBCraft contributors | Rendered from the app with egui_kittest (wgpu) | MIT OR Apache-2.0 | README / HELP screenshot |
| `docs/screenshots/00_overview_lcars.png` | SMBCraft contributors | Rendered from the app with egui_kittest (wgpu) | MIT OR Apache-2.0 | README / HELP screenshot |
| `docs/screenshots/00_overview_midnight.png` | SMBCraft contributors | Rendered from the app with egui_kittest (wgpu) | MIT OR Apache-2.0 | README / HELP screenshot |
| `docs/screenshots/00_overview_synthwave.png` | SMBCraft contributors | Rendered from the app with egui_kittest (wgpu) | MIT OR Apache-2.0 | README / HELP screenshot |
| `docs/screenshots/01_helmcraft_studio.png` | SMBCraft contributors | Rendered from the app with egui_kittest (wgpu) | MIT OR Apache-2.0 | README / HELP screenshot |
| `docs/screenshots/02_billcraft.png` | SMBCraft contributors | Rendered from the app with egui_kittest (wgpu) | MIT OR Apache-2.0 | README / HELP screenshot |
| `docs/screenshots/03_buchcraft.png` | SMBCraft contributors | Rendered from the app with egui_kittest (wgpu) | MIT OR Apache-2.0 | README / HELP screenshot |
| `docs/screenshots/04_spendcraft.png` | SMBCraft contributors | Rendered from the app with egui_kittest (wgpu) | MIT OR Apache-2.0 | README / HELP screenshot |
| `docs/screenshots/05_moneycraft.png` | SMBCraft contributors | Rendered from the app with egui_kittest (wgpu) | MIT OR Apache-2.0 | README / HELP screenshot |
| `docs/screenshots/06_gaincraft.png` | SMBCraft contributors | Rendered from the app with egui_kittest (wgpu) | MIT OR Apache-2.0 | README / HELP screenshot |
| `docs/screenshots/07_contractcraft.png` | SMBCraft contributors | Rendered from the app with egui_kittest (wgpu) | MIT OR Apache-2.0 | README / HELP screenshot |
| `docs/screenshots/08_assetcraft.png` | SMBCraft contributors | Rendered from the app with egui_kittest (wgpu) | MIT OR Apache-2.0 | README / HELP screenshot |
| `docs/screenshots/09_stockcraft.png` | SMBCraft contributors | Rendered from the app with egui_kittest (wgpu) | MIT OR Apache-2.0 | README / HELP screenshot |
| `docs/screenshots/10_taskcraft.png` | SMBCraft contributors | Rendered from the app with egui_kittest (wgpu) | MIT OR Apache-2.0 | README / HELP screenshot |
| `docs/screenshots/11_deskcraft.png` | SMBCraft contributors | Rendered from the app with egui_kittest (wgpu) | MIT OR Apache-2.0 | README / HELP screenshot |
| `docs/screenshots/12_teamcraft.png` | SMBCraft contributors | Rendered from the app with egui_kittest (wgpu) | MIT OR Apache-2.0 | README / HELP screenshot |
| `docs/screenshots/13_hirecraft.png` | SMBCraft contributors | Rendered from the app with egui_kittest (wgpu) | MIT OR Apache-2.0 | README / HELP screenshot |
| `docs/screenshots/14_wikicraft.png` | SMBCraft contributors | Rendered from the app with egui_kittest (wgpu) | MIT OR Apache-2.0 | README / HELP screenshot |
| `docs/screenshots/15_formcraft.png` | SMBCraft contributors | Rendered from the app with egui_kittest (wgpu) | MIT OR Apache-2.0 | README / HELP screenshot |
| `docs/screenshots/16_workflows.png` | SMBCraft contributors | Rendered from the app with egui_kittest (wgpu) | MIT OR Apache-2.0 | README / HELP screenshot |
| `docs/screenshots/17_assistant.png` | SMBCraft contributors | Rendered from the app with egui_kittest (wgpu) | MIT OR Apache-2.0 | README / HELP screenshot |
| `docs/screenshots/18_setupcraft.png` | SMBCraft contributors | Rendered from the app with egui_kittest (wgpu) | MIT OR Apache-2.0 | README / HELP screenshot |
| `docs/screenshots/19_command_palette.png` | SMBCraft contributors | Rendered from the app with egui_kittest (wgpu) | MIT OR Apache-2.0 | README / HELP screenshot |
| `docs/screenshots/20_treasury.png` | SMBCraft contributors | Rendered from the app with egui_kittest (wgpu) | MIT OR Apache-2.0 | README / HELP screenshot |

## Release documentation assets

- `docs/booklet/cover_preview.png` -- Owner's manual generated from this repository's own Markdown docs and screenshots with Storytold DesignCraft (`designcraft-cli`) by Sandra Schipal (`MIT OR Apache-2.0`).
- `docs/booklet/smbcraft-manual-v0.1.0.designcraft` -- Owner's manual generated from this repository's own Markdown docs and screenshots with Storytold DesignCraft (`designcraft-cli`) by Sandra Schipal (`MIT OR Apache-2.0`).
- `docs/booklet/smbcraft-manual-v0.1.0.epub` -- Owner's manual generated from this repository's own Markdown docs and screenshots with Storytold DesignCraft (`designcraft-cli`) by Sandra Schipal (`MIT OR Apache-2.0`).
- `docs/booklet/smbcraft-manual-v0.1.0.pdf` -- Owner's manual generated from this repository's own Markdown docs and screenshots with Storytold DesignCraft (`designcraft-cli`) by Sandra Schipal (`MIT OR Apache-2.0`).
- `docs/booklet/smbcraft-manual-v0.2.0.designcraft` -- Owner's manual generated from this repository's own Markdown docs and screenshots with Storytold DesignCraft (`designcraft-cli`) by Sandra Schipal (`MIT OR Apache-2.0`).
- `docs/booklet/smbcraft-manual-v0.2.0.epub` -- Owner's manual generated from this repository's own Markdown docs and screenshots with Storytold DesignCraft (`designcraft-cli`) by Sandra Schipal (`MIT OR Apache-2.0`).
- `docs/booklet/smbcraft-manual-v0.2.0.pdf` -- Owner's manual generated from this repository's own Markdown docs and screenshots with Storytold DesignCraft (`designcraft-cli`) by Sandra Schipal (`MIT OR Apache-2.0`).
- `docs/booklet/smbcraft-manual-v0.3.2.designcraft` -- Owner's manual generated from this repository's own Markdown docs and screenshots with Storytold DesignCraft (`designcraft-cli`) by Sandra Schipal (`MIT OR Apache-2.0`).
- `docs/booklet/smbcraft-manual-v0.3.2.epub` -- Owner's manual generated from this repository's own Markdown docs and screenshots with Storytold DesignCraft (`designcraft-cli`) by Sandra Schipal (`MIT OR Apache-2.0`).
- `docs/booklet/smbcraft-manual-v0.3.2.pdf` -- Owner's manual generated from this repository's own Markdown docs and screenshots with Storytold DesignCraft (`designcraft-cli`) by Sandra Schipal (`MIT OR Apache-2.0`).

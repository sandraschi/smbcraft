# SmbCraft v0.3.1

Changes since v0.3.0:

- Fix: the ARR / receivables / overdue readout in the menu bar no longer runs over the Help
  menu at 1280 px and below. A readout that does not fit is left out; the same figures are on
  the Overview page. All 24 screenshots were retaken.
- Security: `rsa` 0.10 through BillCraft (RUSTSEC-2023-0071), `curve25519-dalek` 5.1 through
  ContractCraft (RUSTSEC-2026-0620), `p521` 0.14.1 (RUSTSEC-2026-0662), `serde_json` 1.0.157
  (RUSTSEC-2026-0649, RUSTSEC-2026-0650). `cargo deny check` is clean: advisories, bans,
  licences and sources.
- Shared kit: the Help dialogs come from the current craft-biz-ui (rendered Markdown, side
  tabs).
- Build: a transitional patch keeps one copy of craft-biz while the embedded crafts move to a
  pinned craft-biz tag (DealCraft is the first).

## Install

Download the per-user `smbcraft-0.3.1-setup.exe` (no admin rights, adds a
Start Menu entry and an uninstaller) or the plain `.exe` files below.
`SHA256SUMS.txt` lists the checksums. The owner's manual (print, A5 PDF and
EPUB 3 e-book) is attached to the v0.2.0 release page. The exes are unsigned:
Windows SmartScreen may ask, choose "More info" then "Run anyway".

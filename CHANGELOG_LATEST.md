# SmbCraft v0.3.2

Changes since v0.3.1:

- Invoices: BillCraft 0.2.0 inside. Invoices get a running number (`RE-2026-00001`) only when
  issued and are locked afterwards; issuing checks the § 11 UStG fields; corrections go
  through a Storno. Fill in your company in BillCraft before the first send.
- Billing: the invoiced total is exactly the amount entered in SMBCraft (BillCraft gross
  prices) and the supply date is set. SMBCraft clients have no postal address yet, so above
  EUR 400 gross enter the customer address in BillCraft before sending; SMBCraft shows what
  is missing.
- Founding guide: Austrian GmbH minimum capital EUR 10,000 (5,000 paid in) since 2024; the
  abolished gruendungsprivilegierte GmbH is no longer offered.
- Build: craft-biz comes from its repository at tag v0.3.0, so a fresh clone builds on its
  own.

## Install

Download the per-user `smbcraft-0.3.2-setup.exe` (no admin rights, adds a
Start Menu entry and an uninstaller) or the plain `.exe` files below.
`SHA256SUMS.txt` lists the checksums. The owner's manual (print, A5 PDF and
EPUB 3 e-book) is attached to the v0.2.0 release page. The exes are unsigned:
Windows SmartScreen may ask, choose "More info" then "Run anyway".

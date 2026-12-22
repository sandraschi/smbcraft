# SmbCraft v0.4.0

Changes since v0.3.2.

## What is new

- Attention list: what is late, low or waiting, most urgent first. On the Overview, as `smbcraft-mcp attention`, as the MCP tool `smb_attention`, and in the assistant's context.
- Undo and redo by keyboard (Ctrl+Z, Ctrl+Y), and a command palette that works by arrow keys.
- SetupCraft is embedded and replaces the old founding desk.
- New Overview with cash flow and one tile per embedded craft.
- Runway uses the average spending of the last 90 days. It used to count all expenses ever logged as one month.
- Loading demo data asks first and saves a dated copy of your database.
- Two records created in quick succession can no longer get the same id.
- A failed save stays visible until it succeeds. Draft invoices no longer count as late.
- MCP server: the protocol version is negotiated with the client instead of being hardcoded, so clients on an older protocol can connect.
- Installer: asks you to close a running app before installing or uninstalling.
- Sub-app guide with 29 more screenshots: `docs/SUBAPPS.md`.

## Downloads (Windows x64)

- `smbcraft-0.4.0-setup.exe`: installer for your user account, no admin rights needed.
- `smbcraft-app.exe`: the desktop window.
- `smbcraft-mcp.exe`: command line and MCP server.
- `smbcraft-v0.4.0.mcpb`: extension for Claude Desktop.
- `smbcraft-manual-v0.4.0.pdf` and `.epub`: the manual.
- `smbcraft-0.4.0-windows-x64-portable.zip`: the same programs in one folder.
- `SHA256SUMS.txt`: checksums.

The files are not code-signed. If Windows SmartScreen warns, choose More info > Run anyway.

---

Earlier releases:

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

# SmbCraft v0.6.0

## New in 0.6.0

### Invoices and expenses

- Set your company's address, VAT id, bank account and legal form, and a client's address and VAT id, from SMBCraft itself. Before, an invoice could not be issued until both were typed into BillCraft.
- An invoice names its tax: 20 %, 13 %, 10 %, reverse charge, intra-EU supply or export, and the amount can be entered net. Before, every invoice was the gross amount with 20 % Austrian VAT.
- An expense gets its tax from the category and the vendor's country, or from you. A bill from abroad in a category SMBCraft does not know is refused until you name the tax, and an exempt small business deducts no input tax.
- Draft invoices no longer count as Outstanding. Only sent invoices are owed.

### Removed

- SMBCraft's own VAT summary export (AT UVA / BMD) and its own ebInterface export. Both assumed 20 % on everything. The VAT return and the journal export are in BuchCraft, e-invoices in BillCraft.

### Fixed

- "Connect AI Assistants" could break the `config.toml` of Codex when SMBCraft was already entered there with quotes or in an inline table.
- A dark skin stays readable when Windows is in light mode, and a light one in dark mode.

## New in 0.5.2

- The programs start on a Windows without the Visual C++ runtime. Before, they needed `VCRUNTIME140.dll` and did not start on a fresh Windows.
- No black console window beside the app.
- Billing and workflow lists show no more than the role may see: contract profit, hourly rates, and the content of events and runs. Finance and Bookkeeper could work out what one person's time is worth.
- Undo no longer brings back a finished workflow run, which could have been approved a second time.
- Starting the company over no longer lets workflows start again for events of the last 24 hours.
- A saved zoom is applied once the window has its size.
- A user guide.
- The space skin is now called "Starship Console". It looks the same, and your settings stay.

## New in 0.5.1

Update from 0.5.0 or older if you connect an AI agent to SMBCraft.

### Security

- An AI agent connected over MCP can no longer approve workflow runs or clear all records, whatever its role. In 0.5.0 and older it could do both if its role allowed it. A person can still do both in the window and on the command line. An agent that may run commands on your PC can still use the command line.
- An approval counts once. Undo could bring back an approved run, which could then write a second time.
- Undo and redo need the rights of the change they take back. A viewer could undo anybody's last change.
- Starting a company, importing from SetupCraft, and changing the country, currency or shareholders are for the CEO. Operations could do this before.
- Fleet status, fleet search, bus counts and the assistant leave out crafts the active role may not see.

### What is new

- Three roles: Bookkeeper (`bookkeeper`), HR (`hr`) and Tax adviser (`tax_adviser`).
- The list of shareholders shows only to roles that see the team, so Finance no longer gets it.
- Recording what the crafts did on the bus needs a role that may edit workflows. Assigning hardware while onboarding needs the right to change assets.

### Fixed

- Time billed to BillCraft can no longer be unlocked by undo and billed twice. Billing time to BillCraft clears the undo history.
- Undo no longer makes SMBCraft forget an event from another craft, which would have started its workflows again.
- A refused change no longer clears redo.

## Known limits

- Roles do not reach inside the embedded crafts: whoever may open a craft's page can still edit there, also the Tax adviser.
- There is no sign-in yet. Whoever uses the window can switch to any role, so roles guard against mistakes, not against a person who wants in.
- SMBCraft 0.5.0 and older show a member with one of the new roles as Operations.
- One approval covers all later steps of a workflow run, including text an AI step writes after it. Add a second approval step where that matters.

## Downloads (Windows x64)

- `smbcraft-0.6.0-setup.exe`: installer for your user account, no admin rights needed.
- `smbcraft-app.exe`: the desktop window.
- `smbcraft-mcp.exe`: command line and MCP server.
- `smbcraft-v0.6.0.mcpb`: extension for Claude Desktop.
- `smbcraft-0.6.0-windows-x64-portable.zip`: the same programs in one folder.
- `SHA256SUMS.txt`: checksums.

The manual is unchanged since v0.4.0 and is attached to that release.

The files are not code-signed. If Windows SmartScreen warns, choose More info > Run anyway.

---

Earlier releases:

# SmbCraft v0.5.0

Changes since v0.4.0.

### What is new

- A new database starts as an empty company. The first start asks "Start my company" or "Explore the demo". Demo records show a DEMO badge in the top bar.
- Starting your company removes the demo's records, such as its bank balance, assets, team members and time entries. They used to stay in your company.
- Backup and restore of all databases (SetupCraft > Backup): encrypted daily copies to a second device and to a restic REST server elsewhere, a weekly restore test, a recovery key to print, and restore on a new PC. Also as `smbcraft-mcp backup` and the MCP tool `smb_backup_status`.
- Two programs on one database no longer erase each other's work. The app, the CLI and the MCP server refuse to save over changes they have not loaded.
- A database that cannot be opened is never replaced by the demo, and a change that could not be saved is reported as an error.
- A damaged or unreadable BillCraft, BuchCraft, ContractCraft, StockCraft or TaskCraft database shows as "Unreadable", not as "no records" or EUR 0.00.
- Companies outside Austria, or with a currency other than EUR, no longer get EUR invoices with 20% Austrian VAT. SMBCraft keeps their invoices and expenses itself, in their currency, with no tax calculated.
- BuchCraft has tax keys for reverse charge, intra-EU supply, export and small businesses. StockCraft has a sales forecast per item, and its Inventory page has sortable columns, Copy CSV and a detail pane.
- The sidebar, menus, pickers, welcome screen and command palette have stable automation ids for screen readers and UI tests.
- `smbcraft-mcp` commands that print an error now always exit with code 1. The MCP server has 73 tools.

## Known limits

- The CLI and MCP server start with an empty company, so examples that use demo ids need the demo loaded first.

## Downloads (Windows x64)

- `smbcraft-0.5.0-setup.exe`: installer for your user account, no admin rights needed.
- `smbcraft-app.exe`: the desktop window.
- `smbcraft-mcp.exe`: command line and MCP server.
- `smbcraft-v0.5.0.mcpb`: extension for Claude Desktop.
- `smbcraft-0.5.0-windows-x64-portable.zip`: the same programs in one folder.
- `SHA256SUMS.txt`: checksums.

The manual is unchanged since v0.4.0 and is attached to that release.

The files are not code-signed. If Windows SmartScreen warns, choose More info > Run anyway.

# SmbCraft v0.4.0

Changes since v0.3.2.

### What is new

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

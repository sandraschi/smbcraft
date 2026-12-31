# HireCraft v0.2.0

**Pre-release**, because it has 6 automated tests, below our floor of 20, and the README has no Implemented / Partial / Planned feature matrix yet.

Changes since v0.1.0.

## What is new

- Fixed: headings in the standalone window showed as empty boxes, because the window never loaded the shared fonts.
- Fixed: the standalone window never painted its background, so light mode showed dark text on black.
- Fixed: the MCP server reported version 0.1.0 whatever the real version was.
- Run hiring from the window: a drag-and-drop recruiting board, key figures and a labelled demo desk.
- Loading the demo data twice no longer creates duplicates.
- The window follows the English / Deutsch switch.
- MCP server: the protocol version is negotiated with the client instead of being hardcoded, so clients on an older protocol can connect.
- Shared window library updated to craft-biz v0.3.7.
- Uses the shared craft bus folder, so events from the other crafts arrive.
- MIT and Apache-2.0 licence files; the source builds from a fresh clone, without a craft-biz checkout beside it.
- Installer: asks you to close a running app before installing or uninstalling.

## Downloads (Windows x64)

- `hirecraft-0.2.0-setup.exe`: installer for your user account, no admin rights needed.
- `hirecraft-app.exe`: the desktop window.
- `hirecraft.exe`: command line and MCP server.
- `hirecraft-v0.2.0.mcpb`: extension for Claude Desktop.
- `hirecraft-0.2.0-windows-x64-portable.zip`: the same programs in one folder.
- `SHA256SUMS.txt`: checksums.

The files are not code-signed. If Windows SmartScreen warns, choose More info > Run anyway.

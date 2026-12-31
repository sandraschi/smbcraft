# Working headless, CLI, MCP and shortcuts

## Desktop launch flags (`smbcraft-app`)

```powershell
.\start.ps1
.\start.ps1 -Smoke
.\target\release\smbcraft-app.exe --role stockroom --skin starship --page stockcraft
```

## Command-line tool (`smbcraft-mcp`)

```powershell
# Overview, omnibus fleet search & CSV export
.\start.ps1 -Cli summary
.\start.ps1 -Cli attention
.\start.ps1 -Cli fleet crafts
.\start.ps1 -Cli fleet status
.\start.ps1 -Cli fleet search demo
.\start.ps1 -Cli export-csv invoices

# Write operations (SQLite-persisted, RBAC-checked)
.\start.ps1 -Cli add-client --name "Ada Lovelace" --company "Analytical Ltd"
.\start.ps1 -Cli add-invoice --client-id cli_tuw --title "Sprint 2" --amount-cents 150000
.\start.ps1 -Cli add-task --title "File VAT" --priority high

# Timesheets & workflows
.\start.ps1 -Cli time log --member mem_steve --time 1:30 --contract ctr_001 --note "Sensor wiring"
.\start.ps1 -Cli time bill --client cli_storytold
.\start.ps1 -Cli flows list
.\start.ps1 -Cli flows due
```

## MCP stdio server (73 tools)

Start with `.\start.ps1 -Mcp` or `smbcraft-mcp mcp` (protocol `2026-07-28`; Claude Desktop manifest in `mcpb/manifest.json`). Run `smbcraft-mcp tools` or see [HELP.md](../../HELP.md) for the full 73-tool list.

## Concurrency and troubleshooting

- **Two programs on one database**: every save is version-counted. The GUI, CLI and MCP server refuse to overwrite changes they have not loaded, and MCP reloads fresh data before every request.
- **Data locations**: SMBCraft's own database lives at `%LOCALAPPDATA%\smbcraft\smbcraft.db`; each embedded craft stores its database under its own `%LOCALAPPDATA%\<craft>\` folder.
- **Building from source**: requires the embedded craft repos cloned beside `smbcraft` (see `crates/smbcraft-app/Cargo.toml`).

## Keyboard shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Ctrl + K` | Command Palette & cross-app record search (arrows + `Enter`, `Esc` to close) |
| `Ctrl + Z` / `Ctrl + Y` | Undo / Redo (RBAC-checked) |
| `Ctrl + Shift + T` | Switch skin / Sun-Moon toggle |
| `F1` | Open in-app Help |
| `Ctrl + Mouse Wheel` | Zoom UI |

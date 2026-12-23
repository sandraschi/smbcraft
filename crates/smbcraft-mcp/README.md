# `smbcraft-mcp` (L2 CLI & 66-Tool MCP Stdio Server)

Dual-mode headless `clap` CLI (`--json`, CSV export, `fleet status|search|crafts`, `setup guide|bootstrap`, `cap-table list|add|remove`, `time`, `workflow`, `backup`) and `MCP 2026-07-28` JSON-RPC `stdio` server exposing 73 tools (documented in `HELP.md` and `smbcraft-mcp tools`).

```powershell
.\start.ps1 -Cli summary
.\start.ps1 -Mcp
```

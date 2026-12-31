# Workflows, Grounded AI, Skins & 72-Tool MCP Bus (`FlowCraft` + `Assistant` + `CLI/MCP`)

SMBCraft unifies human-approved automation, local/cloud AI grounding, 10 WCAG-verified skins, and a 72-tool headless CLI + MCP `2026-07-28` command bus.

![FlowCraft Workflows](screenshots/16_workflows.png)

## FlowCraft (Approval-Gated Workflows)

- **Pages**: `Automation & AI > FlowCraft` (`Workflows`, `Runs`, `Templates`, `Craft bus`)
- **Capabilities**: Role-bound automations over SMBCraft's MCP tools with manual, schedule, condition, and craft-bus event triggers (`Watch now`). Every write step requires explicit human approval (`FlowCraft > Runs`).
- **9 Built-in Templates**: Payment reminders, month-end close, weekly briefing, runway alarm, low-stock reorder, SOP-to-tasks, stand-up digest, contract renewals, and onboarding.

## Grounded AI Assistant & Help Center

- **Pages**: `Automation & AI > Assistant` (`Chat`, `AI Provider`, `Help`)
- **Capabilities**: Local (Ollama, LM Studio) or cloud (OpenAI, DeepSeek, OpenRouter, Anthropic, Custom) chat grounded in SMBCraft plus live read-only metrics from all online sibling craft SQLite DBs. Zero stored API keys (reads environment variables only).

![Grounded AI Assistant](screenshots/17_assistant.png)

## 10 WCAG-Checked Skins, Linked Mode & 69-Tool MCP Bus

- **Skins**: `Midnight`, `Daylight`, `Fjord`, `Sakura`, `Ember`, `Carbon Studio`, `Starship Console`, `Baroque Velvet & Gold`, `Synthwave Outrun`, and `High Contrast` (WCAG AAA), with `Ctrl+Shift+T` toggle and `English`/`Deutsch` locale.
- **Linked Mode**: On a real database (`%LOCALAPPDATA%\smbcraft\smbcraft.db`), SMBCraft reads and writes directly through each embedded craft's own store.
- **CLI & MCP (`smbcraft-mcp`)**: 73 JSON-RPC `2026-07-28` stdio tools (`smb_status`, `smb_executive_cockpit`, `smb_fleet_status`, `smb_founding_bootstrap`, `smb_bill_time`, `smb_run_workflow`, `smb_bus_watch`, etc.) plus `.\start.ps1 -Cli summary` and `.\start.ps1 -Mcp`.

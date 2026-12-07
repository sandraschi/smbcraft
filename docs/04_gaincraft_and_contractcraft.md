# Clients, Contracts & Timesheets (`GainCraft` + `ContractCraft` + `TimeCraft`)

Manage your full revenue lifecycle from customer health and cryptographic contract sealing to billable time tracking.

![GainCraft CRM](screenshots/06_gaincraft.png)

## GainCraft (Clients & Customer Success CRM)

- **Pages**: `Sales & Operations > GainCraft + ContractCraft` (`Clients & CRM`)
- **Embedded Crate**: `gaincraft-app` (`%LOCALAPPDATA%\gaincraft\gaincraft.db`)
- **Capabilities**: Accounts & Customer 360 views, health scoring and churn-risk radar, CTA cockpit board, renewals pipeline, usage import, and cross-craft bus signals.
- **Live Integration**: Active account count, total ARR, and at-risk accounts feed the top bar, Live Craft Fleet Pulse, AI Assistant grounding, and `Ctrl+K` record search.

## ContractCraft (Contract Lifecycle, Redlining & Ed25519 Seals)

- **Pages**: `Sales & Operations > GainCraft + ContractCraft` (`Contracts`)
- **Embedded Crate**: `contractcraft-app` (`%LOCALAPPDATA%\contractcraft\contractcraft.db`)
- **Capabilities**: Pipeline board, automated clause risk scanning, version redline diff viewer, **cryptographic Ed25519 document sealing** and tamper verification, renewal deadlines, and templates.
- **Linked Mode**: Contracts added via `smb_add_contract` arrive as drafts to review, seal, and execute inside `ContractCraft`.

![ContractCraft Contracts](screenshots/07_contractcraft.png)

## TimeCraft (Timesheets & Rate-Aware Billing)

- Log time per member against contracts or internal projects, valued at member rates with contract budget meters.
- Bill unbilled time directly into `BillCraft` (`smb_bill_time`), with role-aware money visibility, CLI `time`, 5 MCP tools, and CSV export.

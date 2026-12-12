# People, Recruiting, Knowledge & Surveys (`TeamCraft` + `HireCraft` + `WikiCraft` + `FormCraft`)

Complete HR compliance, applicant tracking, internal documentation, and NPS feedback without per-seat SaaS subscriptions.

![TeamCraft HR & Time](screenshots/12_teamcraft.png)

## TeamCraft (Time Clock, AZG Timesheet, Leave Kanban & KV Check)

- **Pages**: `People & Knowledge > TeamCraft` (`TeamCraft (Time, Leave & KV)`, `Onboard Employee`, `Employee Card`)
- **Embedded Crate**: `teamcraft-app` (`%LOCALAPPDATA%\teamcraft\teamcraft.db`)
- **Capabilities**: Live Time Clock, Austrian **AZG §26** monthly timesheet, absence calendar with Austrian public holidays, Leave Approval Kanban, vacation balances, weekly capacity planning, working-time violation radar, and **Kollektivvertrag (KV)** minimum wage check - paired with SMBCraft's RBAC Onboarding & Employee Card.

## HireCraft (Recruiting Pipeline, Scorecards & Offers)

- **Embedded Crate**: `hirecraft-app` (`%LOCALAPPDATA%\hirecraft\hirecraft.db`)
- **Capabilities**: Job requisitions, stage-based candidate pipeline (`applied` -> `screening` -> `interview` -> `offer` -> `hired`), structured interview scorecards, offers, and hire-to-bus events for `TeamCraft`.

![HireCraft Recruiting ATS](screenshots/13_hirecraft.png)

## WikiCraft (Company Knowledge Base, SOPs & FTS5 Search)

- **Embedded Crate**: `wikicraft-app` (`%LOCALAPPDATA%\wikicraft\wikicraft.db`)
- **Capabilities**: Pre-seeded Company Handbook, Onboarding Guide, SOP Guide, Client Intake SOP, Quarterly VAT Checklist, and IT Security Policy; Markdown editor, **SQLite FTS5** full-text search, `[[wiki-links]]` & backlinks, ADR matrix, GitHub Wiki sync, and static site export.

![WikiCraft Knowledge Base](screenshots/14_wikicraft.png)

## FormCraft (Intake Forms, Surveys & NPS Analytics)

- **Embedded Crate**: `formcraft-app` (`%LOCALAPPDATA%\formcraft\formcraft.db`)
- **Capabilities**: Intake and survey form designer, live response inbox, Net Promoter Score (NPS) and sentiment analytics, and detractor routing to `DeskCraft` and `GainCraft`.

![FormCraft NPS & Surveys](screenshots/15_formcraft.png)

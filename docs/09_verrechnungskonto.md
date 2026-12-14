# Gesellschafter-Verrechnungskonto Watch (planned: `HelmCraft` + `BuchCraft` + `ContractCraft` + `FlowCraft`)

**Status:** planned, not built (design 2026-12-14). This page describes the target; nothing here is in the app yet.
**Suite design:** `mcp-central-docs/projects/craft-fleet-expansion/specs/2026-12-14-gesellschafter-verrechnungskonto-design.md`

> Not tax advice. SMBCraft warns, prepares documents and records decisions. Whether a loan is
> fremdueblich and what is filed is decided with the Steuerberater.

## Why SMBCraft cares

From fiscal years ending in 2027, Austrian § 8 Abs. 2a KStG (Budgetbegleitgesetz 2027-2028) treats a
GmbH's open receivable against a shareholder who is a natural person (direct or indirect, plus
nahestehende Personen) as distributed, to the extent it exceeds **EUR 50,000 at the Bilanzstichtag**.
27.5 % KESt follows, payable within a week of the Zufluss. Settling or converting the balance into a
fremdueblich loan only helps if done **by the Stichtag**; at the closing it is too late.

Small GmbHs run private costs and withdrawals through the Verrechnungskonto all year. Nobody watches
it until the Steuerberater does the Jahresabschluss. SMBCraft already embeds the ledger, the contract
app and the task board, and knows the shareholders from SetupCraft, so it can watch the balance all
year and put the decision in front of the right person in time.

## What it will look like

| Where | What |
|---|---|
| Executive > HelmCraft | Card "Verrechnungskonten" for the active company: balance per shareholder group, forecast at the Stichtag, days left, KESt at risk, traffic light |
| Finance > BuchCraft | View "Verrechnungskonten" with Kontoblatt, loan schedule vs actual and the criteria checklist (embedded buchcraft) |
| Sales & Ops > ContractCraft | Template "Gesellschafterdarlehen (AT)" with risk rules (no interest, no end date, no repayment plan, signed after the Stichtag) |
| Automation > FlowCraft | Workflow "GVK Jahresende": Bookkeeper T-90 forecast and interest drafts, T-30 worksheet to the CEO, T-7 final check; CEO decides per group: settle, convert (opens a loan draft) or accept the fiction (recorded with name and date) |
| Operations > TaskCraft | Tasks from `gvk.warning`, `loan.payment_missed` and "KESt anmelden und abfuehren" after `gvk.assessed` |
| Export | Steuerberater packet: worksheet, sealed loan PDFs, schedule vs actual |
| Assistant | Bundled skill `gvk.md`: explains the rule with sources, answers from live figures, never declares a loan fremdueblich or a person nahestehend |

## Rules SMBCraft keeps

- Company switcher: figures and events belong to the company SMBCraft is switched to; companies never mix.
- Roles: only CEO, Bookkeeper and Steuerberater see GVK figures; a shareholder sees their own group (multi-user auth plan).
- Approval: FlowCraft never books or signs; it creates drafts and tasks.
- Jurisdiction: the feature appears only when the company's jurisdiction profile defines the rule (Austria). Germany and others: hidden.

## Bus events

`gvk.warning`, `loan.requested`, `loan.executed`, `loan.payment_missed`, `gvk.assessed`. Payloads in the suite design, section 5.

# HireCraft Help

HireCraft is a hiring board for small teams: open a role, move candidates through the stages,
keep interview scorecards in one private place, and hand a hire on to the other back-office
crafts. It does not scrape job sites or send messages to applicants.

## Get Started

### First steps

1. **Start the window** with `.\start.ps1`. To look around, fill an empty database with the
   Northwind Traders demo (`hirecraft demo-seed`).
2. **Open a requisition** for the role you are hiring for.
3. **Add candidates** with name and e-mail, linked to the requisition.
4. **Move them through the stages** and add a scorecard after each interview.
5. **Hire** the chosen candidate; the other crafts receive the hire.

## Functions

- **Requisitions** (open roles).
- **Candidates** with stage: applied, screening, interview, offer, hired, rejected.
- **Scorecards** with technical and culture ratings, averaged per candidate.
- **Candidate pane**: details, notes, offered salary, Hire button.
- **Hire hand-off** (`candidate.hired`) to ContractCraft, TeamCraft and AssetCraft.

## Usage (GUI, CLI & MCP)

### In the window

Pick a requisition, select a candidate to see the candidate pane, move the stage, add a
scorecard, press Hire.

### CLI

```powershell
hirecraft req-list
hirecraft cand-create <id> <req_id> "Joe Mocky" joe@mocky.example --notes "via referral"
hirecraft cand-list
```

`hirecraft <command> --help` shows the arguments of each command.

### MCP

`hirecraft mcp` (or `.\start.ps1 -Mcp`) serves `req_create`, `req_list`, `candidate_create`,
`candidate_get`, `candidate_list`, `candidate_advance`, `candidate_hire`, `scorecard_add` and
`hire_stats`.

## Tips & Tricks

- Write the scorecard right after the interview, before you talk with the others.
- Keep one requisition per role so the funnel per role stays readable.
- Put the source of a candidate (referral, job board) in the notes.
- Use the rejected stage instead of deleting a candidate; the record shows who was seen.
- `.\start.ps1 -Smoke` checks the app without opening a window.

## Common Pitfalls & Safety

- **Applicant data is personal data (GDPR).** Keep it only as long as the hiring needs it.
- **Scores outside 1-5 are not refused yet**; enter them carefully.
- **Hire sends events to three apps**; ContractCraft drafts an employment contract that still
  needs a lawyer's or your review, TeamCraft opens a thin employee record without the wage.
- **The hire does not carry start date or position yet**; enter them in TeamCraft.
- **Not a replacement for Greenhouse, Lever or Ashby** in larger hiring teams.

## Planned Extensions

From `docs/PRD.md` (as of 2026-12-13):

- Refuse scores outside 1-5.
- Start date, position and work description on the hire event.
- The employee page itself lives in TeamCraft (the planned Mitarbeiterkarte), not here.

## Other Crafts

- **ContractCraft** opens a draft employment contract from a hire.
- **TeamCraft** opens an employee record from a hire.
- **AssetCraft** records an equipment reminder for the new person.
- **SetupCraft** enters founding staff directly; they do not pass through HireCraft.

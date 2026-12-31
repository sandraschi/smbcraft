# HireCraft PRD

## Part 1: What HireCraft Is (For Founders & Friends)

Hiring your first few employees should feel personal and organized, not like digging through sixty scattered emails and PDF resumes to remember who you interviewed last Tuesday and what everyone thought of them.

**HireCraft** is a lightweight, local hiring board for small teams. You open a role, track candidates cleanly through each stage (applied, screen, interview, offer, hired), keep your interview notes in one private place on your own machine, and when someone accepts an offer, hand their details neatly over to your team and onboarding apps.

**What HireCraft deliberately does not do:** It does not scrape LinkedIn, spam applicants with automated rejections, or store personal applicant data on third-party servers. You stay in control of privacy and communication from first hello to signed offer.

---

## Part 2: Engineering & Acceptance Specification

Status 16 November 2026.

## What it does

- Requisitions, candidates, and stages: applied, screening, interview, offer, hired, rejected.
- A candidate pane: name, email, requisition, stage, scorecard average, notes, offered salary, Hire. This is a candidate record. It is not an employee card.
- Scorecards with technical and culture ratings. The store averages them. One store test.
- `hire_candidate` writes `candidate.hired` to the contractcraft, teamcraft, and assetcraft inboxes. Payload today: `candidate_id`, `name`, `email`, `req_id`, `salary_eur`, `azg_weekly_cap` 38.5, `annual_leave_days` 25. One core test checks that three files appear.
- Downstream drains that exist in those apps (checked 2026-11-16): ContractCraft opens a draft employment contract; TeamCraft opens a thin employee and drops the wage; AssetCraft records an equipment reminder and does not invent an asset or a cost.

## What it does not do yet

- Refuse a score outside 1-5.
- Carry start date, position, or work text on `candidate.hired`.
- An employee page. Personal data, photo, hire date, position, and current work live on the TeamCraft Mitarbeiterkarte. Founding staff are entered by SetupCraft and do not pass through this pipeline. Spec: `mcp-central-docs/projects/setupcraft/PRD.md`.
- Replace Greenhouse, Lever, or Ashby.

## Planned hire payload

When SetupCraft's later-hire path is built, Hire still means "this candidate is hired". The event adds a CEO-chosen start date, the requisition's position title, and a work-text draft. TeamCraft stores the offered gross as monthly gross and opens an incomplete card until photo, SVNR, and address are filled. HireCraft links to that card. It does not become the HR file.

## Done when

The score range is tested. The richer hire payload has a core test, and TeamCraft's drain test shows the card fields and the stored gross. See `BACKOFFICE_THIN_RUNT_PLAN.md` for the original thin-runt bar. The 2026-11-16 code already drains the thin event.

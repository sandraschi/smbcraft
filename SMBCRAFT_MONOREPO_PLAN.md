# SMBCraft monorepo plan

Date: 2026-12-31. Status: draft for Sandra's decision. Nothing has been changed in any repo.

## The problem, measured

SMBCraft cannot pass Storytold's "standalone fresh-clone build" bar:

- `smbcraft-app`, `smbcraft-core` and `smbcraft-mcp` have 29 path dependencies on sibling
  checkouts (`../../../billcraft/...`). CI clones 21 siblings at their head.
- `craft-biz` is a git dependency from `sandraschi`, not `storytold` (rule 10).
- Rule 9: an app should not depend on another app's crates.

Sibling repos as of today (Rust lines, excluding `target`):

| Repo | LOC | Crates | Outside deps besides craft-biz |
|---|---|---|---|
| assetcraft | 5,220 | 4 | none |
| billcraft | 10,392 | 4 | none |
| buchcraft | 8,252 | 4 | none |
| contractcraft | 5,893 | 4 | none |
| dealcraft | 13,442 | 5 | none |
| deskcraft | 4,967 | 4 | none |
| formcraft | 2,830 | 4 | none |
| gaincraft | 9,329 | 4 | none |
| helmcraft | 4,592 | 4 | none |
| hirecraft | 2,397 | 4 | none |
| moneycraft | 25,581 | 7 | path dep on `databasecraft`, storytold/craft-libs |
| shopcraft | 11,417 | 3 | none |
| spendcraft | 4,460 | 4 | none |
| stockcraft | 4,751 | 3 | none |
| setupcraft | 4,072 | 2 | none |
| taskcraft | 9,238 | 4 | none |
| teamcraft | 6,824 | 4 | none |
| wikicraft | 20,515 | 6 | none |
| craft-biz | 30,450 | 5 | git deps on `sandraschi/aicraft`, `sandraschi/egui_gantt` |

About 154k lines in 18 crafts plus 30k in craft-biz. The crafts do not depend on each other,
only on craft-biz. That makes the move mechanical: no dependency tangle to unpick.

## Decision: smbcraft becomes the monorepo. No `smbtotalcraft`.

- A new repo would need the admission gate and a name, and would start as a copy of 19 repos
  that drifts from day one. The existing `smbcraft` repo already is the suite; it only lacks
  the source of its parts.
- Crate names stay as they are (`billcraft-core`, `taskcraft-store`, ...). Only the paths in
  `Cargo.toml` change, so no Rust source changes for the move itself.
- Database locations stay as they are (`%LOCALAPPDATA%\<craft>\<craft>.db`). No data migration.
- Each craft keeps its own binary, built from the monorepo (`cargo build -p billcraft-app`).
  A standalone BillCraft still exists; it just lives in this repo.

This reverses one line of `architecture/CRAFT_BUNDLER_ARCHITECTURE.md` ("never vendor-copy",
back-office domains owned by the individual crafts). The rule behind it, one owner per domain,
is kept: the owner moves to smbcraft and the old repos stop being edited.

## Target layout

```
smbcraft/
  Cargo.toml              one workspace, one Cargo.lock, shared lints and dependency versions
  crates/                 smbcraft-core, -ai, -backup, -mcp, -app (as today)
  biz/                    craft-biz crates (shared shell and UI kit)
  modules/
    billcraft/crates/...  each craft's crates, internal layout unchanged
    taskcraft/crates/...
    ...
  xtask/
```

## Phases

### 0. Prepare

- Commit the open 0.5.2 work in smbcraft (5 modified files, `.cargo/` untracked).
- `stig sense` on all 19 repos; five of them had commits today (billcraft, contractcraft,
  shopcraft, taskcraft, wikicraft), so other agents may hold live claims. Claim smbcraft.
- Deposit the decision as a stig `decision` trace and update the ownership table.
- Verify: clean `git status` in smbcraft, no live foreign claim on the pilot repos.

### 1. Pilot: craft-biz and hirecraft

- Import with `git subtree add --prefix biz ...` and `--prefix modules/hirecraft ...`.
  History is kept, nothing is rewritten, no force-push.
- Add the crates to the workspace, point the `craft-biz` and `hirecraft-app` dependencies at
  the new paths, move their dependency versions and lints to the workspace tables.
- Verify: `cargo xtask ci` green; then clone smbcraft into an empty folder with no siblings
  and confirm hirecraft and craft-biz no longer need one.

### 2. Import the rest, one repo per commit

- Order: the five that `smbcraft-core` links first (billcraft, taskcraft, stockcraft,
  buchcraft, contractcraft), then the UI-only ones, smallest first.
- After each import: switch its paths, build, run its tests and smbcraft's.
- Freeze the source repo at the moment of import: a README banner pointing to
  `smbcraft/modules/<name>` and a stig warning, so no agent keeps working in the old copy.
- Verify per repo: tests that passed in the old repo pass in the new place, same count.

### 3. Cut the remaining outside dependencies

- craft-biz -> `sandraschi/egui_gantt`: import it as a crate in `biz/` (it is a widget), or
  offer it to storytold/craft-libs.
- craft-biz -> `sandraschi/aicraft`: replace with storytold `craft-ai`, which smbcraft already
  uses, or import the part that is needed.
- moneycraft -> `databasecraft`: see open decisions.
- Verify: `cargo metadata` shows no path outside the repo and no git source other than storytold.

### 4. CI and release

- Remove the 21-sibling clone step. Add a fresh-clone build job on Windows, Linux, macOS.
- Regenerate `ATTRIBUTION.md` and run the licence allowlist over the merged `Cargo.lock`.
- Release smbcraft plus the standalone binaries as plain exes with `SHA256SUMS.txt`.
- Tick "Standalone fresh-clone build" in `docs/STORYTOLD_BETA_TODO.md`.

### 5. Retire the old repos

- After two weeks without a needed fix in an old repo: archive it on GitHub (read-only, not
  deleted). Needs Sandra's go in the session log, per the fleet rule.
- Update `GOLIATH_MENAGERIE.md`, `BETA_CANDIDATES.md`, craft-deck cards and start scripts.

### 6. What the monorepo does not fix

The build blocker is the largest item, but these stay open before the beta form:

- `smbcraft-mcp mcp` must refuse to start without the two automation root flags (rule 18).
- Skin name "Star Trek LCARS" is another company's mark (rule 22).
- CI on storytold/craft-common-actions (rule 17).
- German is machine translated (rule 16).
- Accessibility tree read with the screenshots (rule 21).
- Jurisdiction packs: `BETA_CANDIDATES.md` calls it critical that the suite is not hardcoded
  to Austrian law (U30, AfA, AZG, KV, EStG per diems, EKR). This is the biggest piece of work
  left, and far easier in one repo than across 14.

## Open decisions for Sandra

1. **10-file limit.** A subtree import adds a whole repo in one commit (hundreds of files).
   It is a move with history, not a blind sweep, but it breaks the letter of the rule.
   Needs an explicit waiver for the import commits only.
2. **MoneyCraft.** 25k lines of personal wealth, derivatives and paper trading, and it pulls in
   `databasecraft`. Recommendation: keep it out of the Storytold build (leave it standalone,
   feature-flag the embed for your own builds). It is the weakest fit for "small-business suite"
   and the only craft with an outside path dependency.
3. **Old repos.** Recommendation: freeze at import, archive after the soak. The alternative,
   keeping them as thin shells that depend on the monorepo, keeps 18 repos alive for no gain.
4. **Standalone pitches.** `BETA_CANDIDATES.md` keeps open that TaskCraft could be pitched on
   its own. In the monorepo that stays possible as a separate binary, not as a separate repo.

## Risks

- Other agents editing an old repo after its import. Mitigation: freeze banner, stig warning,
  import the busy five last or right after their agents release.
- One workspace compiles about 185k more lines. CI gets slower; cache per crate and run module
  tests only when their folder changed.
- Unifying dependency versions across 19 workspaces can surface version conflicts. The pilot
  shows how bad this is before the other 17 are touched.

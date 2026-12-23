# FakeFind Audit: smbcraft

**Date**: 2026-12-23, on `446fdd1` plus the uncommitted demo-records fix. The audit itself was read-only.

**Status, later on 2026-12-23**: both CRITICAL findings and the HIGH finding on assistant zeros are fixed (see CHANGELOG, Unreleased). "Online" now needs successful queries for the crafts whose figures are read; for the others it still means that the file exists. A deleted database file still reads as "not used yet". The rest is open.

## Summary

- Total: 11. CRITICAL 2, HIGH 3, MEDIUM 4, LOW 2.
- "Tested" means reproduced with the debug `smbcraft-mcp` on throwaway databases. "Read" means seen in the code only.
- No `todo!`, mock data or dropped button results found by pattern search in smbcraft. The 18 embedded apps got the same stub search only, not an audit.

## Findings

### CRITICAL: crates/smbcraft-core/src/billing.rs:76 - an unreadable BillCraft database shows as "no invoices" (tested)
**What**: with `billcraft.db` overwritten by garbage, a EUR 5,000 invoice vanished: `summary` gave outstanding 0, `attention` did not mention it, all with `ok: true`. A missing file does the same. `invoices_view` ends in `unwrap_or_default()`; `stocking.rs:61` and the `query_i64(..).unwrap_or(0)` helpers in `fleet.rs` and `live_metrics.rs` follow the same pattern (read).
**Proposed**: tell "not there yet" from "cannot be read", return the error, show it as an urgent attention item.

### CRITICAL: crates/smbcraft-core/src/billing.rs:27 - a US company gets EUR invoices with 20 % Austrian VAT (tested)
**What**: after `setup bootstrap --country US` (currency USD), an invoice of 100000 cents came out as EUR, net 83333, tax 16667. An expense was booked in EUR, net of the same 20 %, to the Austrian account 7650. The README offers AT, UK and US. UK not tested.
**Proposed**: take currency and rate from the workspace, or refuse linked invoices and bookings outside Austria.

### HIGH: crates/smbcraft-app/src/live_metrics.rs:230 - the AI assistant is given zeros for apps that have no data (read)
**What**: once one app database exists, the prompt states figures for all nine, for example "BillCraft: 0 open invoices" without any BillCraft database.
**Proposed**: list only sources that were read, and name the ones that were not.

### HIGH: crates/smbcraft-core/src/lib.rs:1764 - fleet status ignores `--db` (tested)
**What**: `fleet status --db <test>` and MCP `smb_fleet_status` report on the databases in `%LOCALAPPDATA%`, not those beside the given database. `fleet search` has the same code (read).
**Proposed**: default to the linked folder (`craft_db_dir_for`).

### HIGH: crates/smbcraft-core/src/fleet.rs:407 - "online" only means that the file exists (tested)
**What**: `online` is `path.is_file()`. The app's "databases online" counts files that open, before any query has succeeded (read).
**Proposed**: run one query before saying online.

### MEDIUM: "Outstanding" counts drafts that were never sent (tested)
**What**: one draft of EUR 5,000 gives outstanding EUR 5,000. Existing tests expect this.

### MEDIUM: crates/smbcraft-app/src/live_metrics.rs:334 - drafts are blank lines in Ctrl+K search (query tested, app not)
**What**: the query shows `number`, which is empty until an invoice is issued.

### MEDIUM: crates/smbcraft-app/src/live_metrics.rs:123 - claim total includes rejected claims (read)

### MEDIUM: README "First run tip" recommends an action that cannot be undone
**What**: it tells new users to run "Seed All Craft DBs". The dialog says demo records are added to the embedded apps' databases and are not backed up; there is no way to remove them.

### LOW: docs give different counts
**What**: README and docs/08 title say 72 tools in places, the server lists 73. Fleet status covers 15 apps, the README says 18.

### LOW: moneycraft-app/src/main.rs:34 - window title uses the Bloomberg name (rule 22)

## Known gaps, already documented

- MCP server takes no `--automation-read-root` / `--automation-write-root` (rule 18, a MUST).
- German is machine translated and unreviewed.
- Verrechnungskonto watch is planned, not built.
- Installer is not code-signed; no update check.
- No macOS result: GitHub never gave the job a runner.

# Encrypted backup and restore

**SetupCraft -> Backup** (role `ceo`) keeps two encrypted copies of SMBCraft and all embedded craft databases using standard `restic` repositories.

![SMBCraft Backup and Restore workspace](../screenshots/23_backup.png)

## Two-copy backup strategy

1. **Second device**: a folder on a USB drive or local NAS, protecting against PC hardware failure.
2. **Off-site server**: an `https://` `restic` REST server started with `--append-only`, protecting against fire, theft and ransomware (this PC can add snapshots but cannot delete them).
3. **Recovery key**: print the recovery sheet, store it away from the PC, and type its last 8 characters to confirm. Without the recovery key, nobody can decrypt the backups. On this PC, the key and server password are stored in Windows Credential Manager.

## Daily backups and weekly restore tests

- While SMBCraft is open, it runs daily backups automatically.
- Once a week (and right after any untested backup), SMBCraft restores the newest snapshot of each copy into a temporary work folder and verifies every file and SQLite database.
- The Overview Attention list flags any problem until both copies are recent, tested and the key is confirmed. Old snapshots are never deleted automatically; the demo company is not backed up.

## Restoring data

- **On this PC**: pick a snapshot on **SetupCraft -> Backup** and confirm. Close standalone craft windows and MCP clients first. SMBCraft verifies the snapshot before replacing anything and preserves current data in a `before-restore-<date>` folder; if any step fails, everything rolls back.
- **On a new PC**: choose **Restore from a backup** on first launch and enter the repository location and recovery key from your printed sheet.
- **CLI & MCP**: `smbcraft-mcp backup status | list [--off-site] | run [--due] | test | restore latest --yes [--off-site]`, plus read-only `smb_backup_status`.
- **Not included in backups**: external WikiCraft notes folders, downloaded LLM models, window/AI settings and pending craft-bus events. Back up external notes folders separately.

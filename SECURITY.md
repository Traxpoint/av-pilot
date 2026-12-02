# Security Policy / Sicherheitsrichtlinie

## Supported Versions / Unterstützte Versionen

Security fixes are provided for the latest minor release series.

Sicherheitsupdates gibt es für die jeweils aktuelle Minor-Release-Serie.

## Reporting a Vulnerability / Schwachstelle melden

**Please report security issues privately, not via public issues.**

- **Contact:** Open a *private vulnerability report* on GitHub:
  https://github.com/Traxpoint/ssh-web-pilot/security/advisories/new
- Alternatively open an issue marked **"Security"** with no sensitive details:
  https://github.com/Traxpoint/ssh-web-pilot/issues
- Include: affected version, reproduction steps, impact, suggested mitigation.
- Response goal: acknowledgment within 7 days, fix depending on severity.
- Please do not include real credentials, hostnames or private keys in reports.

**Bitte Schwachstellen vertraulich und nicht über öffentliche Issues melden.**
Kontakt über ein *private vulnerability report* auf GitHub (Link oben) oder ein
Issue mit Markierung „Security" (ohne sensible Details). Keine echten
Zugangsdaten, Hostnamen oder privaten Schlüssel in Meldungen aufnehmen.

## Security-relevant documentation

- `security.txt` (RFC 9116): `/.well-known/security.txt`
- Audit log: `data/audit.jsonl` (retention configurable via `AUDIT_RETENTION_DAYS`, default 90 days)
- Per-user data export (GDPR Art. 15/20): `GET /api/user-export`
- Encrypted backups (AES-256-GCM with passphrase): archive create/restore/import
- Pseudonymization of deleted users' audit entries (GDPR Art. 17)

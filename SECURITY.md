# Security Policy / Sicherheitsrichtlinie

## Supported Versions / Unterstützte Versionen

| Version | Supported / Unterstützt |
|---|---|
| 2.0.x (latest) | yes / ja |
| < 2.0 (pre-releases / Vorabversionen) | no – please update / nein – bitte aktualisieren |

Security fixes are provided for the latest minor release series.

Sicherheitsupdates gibt es für die jeweils aktuelle Minor-Release-Serie.

## Reporting a Vulnerability / Schwachstelle melden

**Please report security issues privately, not via public issues.**

- **Contact:** Open a *private vulnerability report* on GitHub:
  https://github.com/Traxpoint/av-pilot/security/advisories/new
- Alternatively open an issue marked **"Security"** with no sensitive details:
  https://github.com/Traxpoint/av-pilot/issues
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
- Login throttling, mandatory password change of the default account, TOTP 2FA, LDAP, OIDC (PKCE)
- Per-user credential vault (AES-256-GCM, key in memory only), team vault
- Device inventory: SNMP communities, SNMPv3 and device passwords are write-only, encrypted with AES-256-GCM in `devices/secrets.json` and never logged; SNMP trap receiver stores only verified traps by default and is rate-limited
- HTTPS by default with HTTP→HTTPS redirect, CSP/HSTS headers, one-time tickets for WebSockets and downloads (no session tokens in URLs)
- Optional IP allowlist (`WEB_ALLOW`); proxy headers only from `TRUSTED_PROXIES`; SIEM export (`SIEM_MODE`)
- Request body limit 1 MB (uploads for SFTP/firmware: 512 MB, signed-in only)
- Port forwarding: network binds admin-only (`FORWARD_PUBLIC`), source IP allowlist (`FORWARD_ALLOW`), SOCKS5 with username/password on network addresses
- Trust-on-first-use for SSH host keys and RDP server certificates (`data/rdp_known_hosts.json`); RDP aborts before CredSSP on a key change
- SSH keys: only the owner (or an admin) can use a private key; legacy connections without an owner are moved to the team vault at startup
- VNC: framebuffer and update rectangles are bounds-checked (max. 8192×8192); TFTP: max. 32 concurrent transfers, 4 per client IP
- Supply chain: Dependabot, `cargo audit`, SBOM (GitHub Actions)

Details: [Benutzer, Sicherheit und Datenschutz](docs/referenz/benutzer-sicherheit.md#datenschutz-sicherheit-und-compliance) (de) ·
[Users, security and privacy](docs/en/users-security.md#privacy-security-and-compliance) (en)

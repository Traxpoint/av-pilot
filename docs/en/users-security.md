# Users, security and privacy

## Users, sign-in and permissions

### First sign-in
On first start the app creates the user **`admin` / `password`** in the group "Administrators"
and enforces a password change on first sign-in. This also applies to any local user still
using `password`. If `AVPILOT_TOKEN` is set on first start, its value is used as the initial
password (without a forced change).

### Local users and 2FA
Under **Security → Users & groups** (admins):
- **Groups** with an **admin flag**. Only admins manage users, groups, LDAP and SSO. The last active admin is protected.
- **Password** (PBKDF2-HMAC-SHA256, 600,000 rounds) and/or **TOTP** (RFC 6238, set up via QR code). With both, classic 2FA applies. Once TOTP is enabled the password can be removed; the user then signs in with the one-time code only.
- Drag users by their handle onto a group (**drag & drop**).
- Admins reset passwords and 2FA and disable users.
- **Sessions** end after 8 hours without use (browser closed; an open tab keeps them active) and after 7 days at the latest. Both can be changed under **Settings → Sign-in & permissions** (`SESSION_IDLE_HOURS`, `SESSION_MAX_DAYS`). `auth.json` only stores a hash of the session token.
- Changing your password ends all your **other** sessions (e.g. a forgotten browser); the current one stays signed in.
- A wrong one-time code and a wrong password give the same message; unknown user names take as long as known ones.
- **Login throttling:** 10 failed attempts lock the user name for 60 seconds for the address the attempts came from; the user can still sign in from other addresses. In addition, a limit of 20 failed attempts per client IP applies. Behind a reverse proxy set `TRUSTED_PROXIES`, otherwise all clients share the proxy's address.
- **Deleting or renaming users:** connections, keys, macros and folders of a deleted user pass to the admin who deletes the account; the personal vault is removed. An account created later under the same name inherits nothing. On rename, ownership and vault move along.

### LDAP / Active Directory
Under **Security → LDAP / Active Directory**: server and port (LDAPS supported), bind DN template
(e.g. `DOMAIN\{username}` or `cn={username},ou=users,dc=company,dc=com`), base DN, user filter,
optional service account for the group search, **automatic provisioning** of users and
**group mapping** (LDAP group → local group). The test button checks bind and group search.

- **Encryption:** LDAPS (usually port 636) or **StartTLS** on port 389. If the server uses a
  certificate from your own certificate authority, paste that CA certificate as PEM text; otherwise
  the system certificate store applies. Certificates are always verified. Without LDAPS or StartTLS,
  passwords cross the network unencrypted.
- **Group mapping compares exactly:** enter the group's full DN
  (`CN=AV-Admins,OU=Groups,DC=company,DC=com`) or just its name (`AV-Admins`); case does not
  matter. The DN is more precise because the same group name can exist in several parts of the
  directory.
- **Rules from versions up to 1.72** only compared part of the name (`admin` also matched
  `no-admins`). They keep working unchanged after the update, are marked yellow as
  "Substring (old)" and can be switched with **Compare exactly**; enter the full group name when
  you do. New substring rules can no longer be created.
- **Sign-in errors:** the sign-in page distinguishes wrong credentials, "directory server cannot be
  reached" and "LDAP is not set up correctly"; the exact cause is in the log.
- Testing against a changed server or service account asks for the service password again; the
  stored password is only ever sent to the stored server.

The app is tested against an LDAP simulator, not against a real Active Directory.

### Single sign-on (OIDC)
Under **Security → Single Sign-On (OIDC)**: issuer URL, client ID, optional client secret (empty =
public client, PKCE only), scopes, group claim, automatic provisioning and group mapping.
Register this redirect URI with the identity provider:

```
https://<app-address>:8080/api/auth/oidc/callback
```

Flow: authorization code flow with **PKCE**, verification of the signature (JWKS), nonce,
issuer, audience and expiry. Local sign-in and LDAP remain available in parallel. The sign-in is
bound by a cookie to the browser that started it (valid for 10 minutes).

- **Group claim:** name of the claim holding the groups, nested names work (`realm_access.roles`).
  The value may be a list or a text separated by commas/spaces.
- **Group mapping compares exactly** (whole group value, case-insensitive), one rule per line:
  `av-admins=Administrators`. Rules from versions up to 1.72 appear with a leading `~` and still
  compare only part of the name; remove the `~` to compare exactly. The app does not accept new
  `~` lines.
- Configuration changes apply immediately; if the identity provider rotates its signing keys, the
  app reloads them on the next sign-in.

Accounts are bound to **issuer + `sub`**, not to the name. A new account's user name comes from
`preferred_username`, otherwise the e-mail (only with `email_verified`), otherwise `sub`. An
existing local or LDAP account with the same name is **not** taken over (error
`oidc_username_taken`); disabled accounts stay disabled. OIDC accounts from versions before
1.27.9 are bound once on their first sign-in.

### Permissions per connection
Admins choose per connection which user groups may see it (empty = all). The app enforces
this on the server in all functions; connections that are not shared are invisible to other users.

### Encrypted vault
- Every connection has an **owner** (its creator, lock icon in the list). Only the owner sees and changes the credentials; admins cannot read them either.
- Passwords and passphrases are stored in `data/vaults/<user>.json`, encrypted with AES-256-GCM.
- The key is derived from the user's password (PBKDF2, 600,000 rounds; vaults from versions up to 1.71 are re-encrypted automatically at the next sign-in) and is held **in memory only**. After an app restart each user unlocks their vault once with their password.
- A password change re-encrypts the vault. If an admin resets the password or deletes the user, the vault is destroyed. This is intentional: without the password nothing can be recovered.
- For TOTP-only and SSO users the key is derived from a secret stored in `auth.json`. Their vault is then as well protected as the data directory.

### Team credentials
The owner can share a connection's credentials with the team (people icon in the list). Users
with view permission can **use** them for terminal, SFTP and forwards but **cannot see** them.
They are stored in a separate team vault (AES-256-GCM, key on the server only).

## Privacy, security and compliance

**Data processed:** user names, possibly e-mail addresses (OIDC), IP addresses (audit log, login
throttling), connection data, snippets, TOTP secrets, SSH keys and stored credentials (the latter
only encrypted in the vault).

- **Storage limitation:** audit events are deleted automatically after `AUDIT_RETENTION_DAYS` (default 90), traps (contain source addresses and possibly SNMPv3 user names) after `TRAP_RETENTION_DAYS` (default like audit), monitoring values after `MONITORING_RETENTION_DAYS`, the app log (Logging) after at most 30 days or 1 GB. Deleting a user also pseudonymises their app log entries; the data export contains them.
- **Erasure (GDPR Art. 17):** deleting a user pseudonymises their audit entries (name replaced by a hash, IP addresses removed) and destroys their vault.
- **Access (GDPR Art. 15/20):** each user can export their data as JSON under **Security → My account** (without passwords and private keys).
- **Encrypted backups:** archives are always encrypted with a passphrase (at least 8 characters, AES-256-GCM) because they contain private keys; restore and import require the same passphrase. Older unencrypted archives can still be imported.
- **Hardening:** security headers (CSP, HSTS), one-time tickets for WebSocket connections and downloads (no session tokens in URLs or logs), login throttling, IP allowlist.
- **SIEM:** audit events via syslog or webhook to Wazuh or other systems, with raised severity for failed sign-ins.
- **Supply chain:** Dependabot, `cargo audit` and an SBOM are produced in GitHub Actions.
- **Reporting vulnerabilities:** see [SECURITY.md](../../SECURITY.md) and `/.well-known/security.txt` (RFC 9116).
- Self-hosted, no data transfer to third parties. With OIDC cloud providers or third-party hosting, check data processing agreements (GDPR Art. 28).

---
[← Back to the manual](README.md)

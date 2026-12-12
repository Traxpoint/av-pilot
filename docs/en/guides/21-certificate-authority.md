# 21 · Own certificate authority (CA) for TLS certificates

AV Pilot can act as a **certificate authority (CA)** and issue TLS certificates: for its own web
interface and for AV devices that accept their own certificates (e.g. codecs, encoders, control
systems with an HTTPS interface). Once the **root certificate** is installed on the workstations,
browser certificate warnings disappear – even after address changes.

The CA lives in **Key management** (key icon at the top) → tab **Certificate authority**. Only admins
can create, issue and manage; every signed-in user sees the status and the root certificate. This guide
is also in the app: **F1** → **Guides** → *Certificate authority*.

## Structure and protection

- **Root CA** (ECDSA P-256, 10 years). Its private key is stored **only encrypted** in
  `/data/ca/root.key.enc` (AES-256-GCM, key derived from the **CA passphrase** with PBKDF2-SHA256 and
  600,000 rounds). The passphrase is never stored. The root is only needed to create and renew the
  intermediate CA.
- **Intermediate CA** (3 years) signs all certificates day to day, including the web interface
  certificate. Its key is in `/data/ca/intermediate.key` (readable only by the service).
- **Name constraints** on root and intermediate CA: certificates are only valid for the listed
  networks and domains. A stolen key cannot be used to impersonate internet sites. If one name type is
  missing from the list (only networks or only domains), AV Pilot blocks the other type completely.
- Private keys of **issued** certificates are not stored: they are delivered once with the download.
  With a CSR the key never leaves the device.
- **Backup**: include `/data/ca` in your backups. If it is lost, the CA must be created again and its
  new root certificate distributed to all workstations.
- **Active-active**: the CA is **not** synchronised with the partner node (keys never leave the
  device). Create the CA on one node; one intermediate CA per node is planned for a later version.

## Create the CA

![Create certificate authority](../../bilder/49-ca-anlegen-en.png)

1. Tab **Certificate authority**.
2. **Name** of the CA (appears in the certificate, e.g. site or company).
3. **CA passphrase** (min. 12 characters), entered twice. Keep it in a password manager – without it
   the intermediate CA cannot be renewed.
4. **Allowed networks and domains**, one entry per line: networks as `10.0.0.0/8` or a single
   address, domains as `company.local` (covers the domain and all subdomains). Prefilled with the
   private networks and local domains. Empty = no restriction (not recommended, AV Pilot asks).
5. **Use a certificate of this CA for the web interface** – AV Pilot issues itself a certificate for
   all its addresses within the name constraints and loads it without a restart. It is checked hourly
   and renewed when addresses change or it expires within 30 days. If `TLS_CERT`/`TLS_KEY` are set,
   that certificate takes precedence.
6. **Create CA**. This takes a moment (key derivation).

## Distribute the root certificate

![Status and root certificate](../../bilder/50-ca-status-en.png)

1. **Fingerprint** of the root CA – compare it on the target device before installing.
2. **Download the root certificate**: `.crt` (PEM, Windows/macOS/Linux) or `.cer` (DER, iOS/Android).
   Available without sign-in at `https://<AV-Pilot>/ca.crt` and `/ca.der`, so phones and new computers
   can load it directly.
3. **Instructions per system** – Windows (Trusted Root Certification Authorities, group policy in a
   domain), macOS (keychain *System*, “Always trust”), Firefox (own store or
   `security.enterprise_roots.enabled`), iOS/iPadOS (install the profile, then enable it under
   *Certificate trust settings*), Android, Linux.

## Issue a certificate

![Issue certificate](../../bilder/51-ca-ausstellen-en.png)

1. **Method**:
   - *Create key and certificate* – for devices whose interface expects a certificate plus key to upload.
   - *Sign a CSR from the device* – the device creates its own key and a certificate signing request
     (CSR, PEM `BEGIN CERTIFICATE REQUEST`). Name and addresses come from the CSR; more addresses can be
     added. Everything else (validity, usage) is set by the CA.
2. **Fill in from device** – takes name and address (plus mDNS names) from the device list.
3. **Names and IP addresses**, one per line. Only entries within the name constraints are possible.
   Above: **usage** (server/HTTPS, client or both) and **validity** (default 397 days, at most 825 days –
   Apple devices reject longer ones).
4. **Format**: *PEM* (certificate with chain `.crt` and key `.key`), *PKCS#12 / .pfx (AES-256)* or
   *PKCS#12 / .pfx (3DES)* for older devices, each with its own password (min. 8 characters).
5. **Issue and download** – the files appear as buttons; the key cannot be downloaded again later.
6. **Issued certificates** with name, addresses and expiry (orange: under 30 days, red: expired).
   ⤓ downloads the certificate with chain again (without key), 🗑 removes it from the list. Removing
   **does not revoke** – the certificate stays valid until it expires. Revocation lists (CRL) follow in
   a later version.

## Monitoring and maintenance

- **Self-monitoring** (check *Certificates*, system state under *Database*) warns when issued
  certificates expire within 30 days or have expired, when root or intermediate CA expire within 60
  days and when the web interface certificate could not be issued. The warning goes out like any other
  via the self-alarm mail.
- **Manage CA** (expand): switch the web interface certificate on/off, **renew the intermediate CA**
  (with passphrase; existing certificates stay valid) and **delete the CA** (with passphrase; the web
  interface falls back to the self-signed certificate).
- All actions are in the audit log (`ca.create`, `ca.issue`, `ca.sign`, `ca.intermediate.renew`,
  `ca.app_cert`, `ca.issued.remove`, `ca.delete`).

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
- **Backup**: `/data/ca` is always part of the [full backup](22-backup-and-update.md); in addition
  there is a separate, encrypted **CA backup** (see below). If the CA is lost, it must be created again
  and its new root certificate distributed to all workstations.
- **Active-active** (since v1.71): each node gets its own intermediate CA under the same root; the
  nodes verify each other against the root (see below). Private keys never leave the nodes.
- **Revocation** (since v1.71): certificates and intermediate CAs can be revoked; AV Pilot publishes
  revocation lists (CRL).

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
   **does not revoke** – use **Revoke** for that (next section).

## Revoke certificates (revocation list, CRL)

![Revoke certificates and revocation lists](../../bilder/78-ca-sperren-en.png)

1. Choose the **reason** (e.g. *key compromised*, *device taken out of service*, *superseded*).
2. **Revoke** next to the certificate. This cannot be undone; the CA publishes a new revocation list
   at once.
3. **Revoked certificates** stay in the list, struck through, with time and reason. They can only be
   removed once expired.
4. **Revocation lists**: the intermediate CA's list is renewed automatically (valid 7 days, renewed 2
   days before expiry and after every revocation). Download as `.crl` (DER) or PEM, without sign-in at
   `/ca.crl` or `/ca/crl/<name>.crl`. The **root** revocation list (for revoked intermediate CAs) is
   valid for one year and needs the passphrase to renew (*Manage CA* → **Renew root revocation list**).
5. **Addresses for the revocation list** (CRL distribution point, at most 4): certificates issued from
   now on point to `<address>/ca/crl/…` so that browsers and devices can check for revocation. Plain
   `http://` also works on the HTTPS port (AV Pilot serves the lists unencrypted there, as usual for
   CRLs). Empty = no reference; the lists can still be downloaded and imported on devices.

Note: many AV devices do not check revocation lists at all. If a key is compromised, also replace the
certificate on the device.

## Back up and restore the CA

![CA backup and restore](../../bilder/79-ca-sicherung-en.png)

1. **CA passphrase** – the backup checks it so that no unusable backup is created.
2. **Backup password** (min. 12 characters), twice. The file is additionally encrypted with it
   (AES-256-GCM, PBKDF2 600,000 rounds); the root key inside stays encrypted with the passphrase.
3. **Download CA backup** – one file with root, intermediate CAs (also replaced ones, for their
   revocation lists), the list of issued certificates and the revocation lists. Keep file and password
   apart from the device.
4. **Restore**: choose the backup file and enter its password. On a new device without a CA no
   passphrase is needed.
5. If a CA already exists, tick **Replace the existing CA**; this needs its passphrase in *Manage CA*.

The [full backup](22-backup-and-update.md) contains `/data/ca` as well. The CA backup is small and
suits a password manager or a safe.

## Import a company CA

![Import an existing CA](../../bilder/80-ca-import-en.png)

Instead of its own root, AV Pilot can work under your **company's certificate authority**. All company
computers then trust the certificates immediately. Only possible while no CA exists yet.

1. Choose the type: **Intermediate CA from the company CA** (recommended) or **Root CA with private
   key**.
2. **Create CSR for the intermediate CA** – AV Pilot creates the key and downloads the request. The
   company CA signs it as an intermediate CA (`CA:true`, `pathlen:0`, key usage *keyCertSign* and
   *cRLSign*). The key never leaves AV Pilot.
3. Paste the **certificate (PEM)** of the new intermediate CA. Leave the key field empty (the CSR's key
   is used). Alternatively paste certificate and key (PEM, PKCS#8, unencrypted) of an existing
   intermediate CA.
4. Paste the **chain up to the root**, root certificate included. AV Pilot checks every signature up to
   the root.
5. **Import CA**.

The **name constraints** apply in addition: AV Pilot only issues for the listed networks and domains,
even if the company CA allows more. With an imported intermediate CA, AV Pilot can neither renew the
intermediate CA nor issue one to a partner node; it still creates revocation lists for its own
certificates. RSA and ECDSA keys are accepted.

## Active-active: CA on both nodes

![CA with active-active partner](../../bilder/81-ca-partner-en.png)

With a [partner node](13-active-active.md) each node gets its **own intermediate CA under the same
root**. The root stays on the node where the CA was created.

1. **Partner CA** – the partner has no CA yet, an intermediate CA of this root, or a different root
   (delete the CA there first).
2. **Partner intermediate CA** with expiry.
3. **Partner TLS certificate** – once both nodes use a certificate of this CA for the web interface,
   they check the connection to the partner **against the root** instead of accepting any certificate.
4. **CA passphrase** of the root.
5. **Issue intermediate CA for the partner** (later: *renew*). The partner creates key and request
   itself, the root signs here; private keys never leave the nodes.

The nodes then synchronise issued certificates and revocations: each node also shows the partner's
certificates (with node name), revoking works on both nodes, and each node also serves the partner's
revocation list. `PEER_TLS_VERIFY` ([configuration](../configuration.md)) controls the check: `auto`
(default: verify once both nodes have a certificate of this CA), `on` (always verify, no connection
without a shared CA) or `off` (never verify; messages stay signed with `PEER_KEY`).

## Monitoring and maintenance

- **Self-monitoring** (check *Certificates*, system state under *Database*) warns when issued
  certificates expire within 30 days or have expired, when root or intermediate CA expire within 60
  days, when the web interface certificate could not be issued, when a revocation list could not be
  renewed and 30 days before the root revocation list expires. The warning goes out like any other
  via the self-alarm mail.
- **Manage CA** (expand): switch the web interface certificate on/off, **renew the intermediate CA**
  (with passphrase; existing certificates stay valid unless **Revoke the old intermediate CA** is
  ticked), **renew the root revocation list**, **revoke** intermediate CAs with the root (list
  *Other intermediate CAs of this root*) and **delete the CA** (with passphrase if the root key is on this node; the web
  interface falls back to the self-signed certificate).
- All actions are in the audit log (`ca.create`, `ca.issue`, `ca.sign`, `ca.intermediate.renew`,
  `ca.app_cert`, `ca.issued.remove`, `ca.delete`, `ca.revoke`, `ca.revoke_ca`, `ca.root_crl`,
  `ca.crl_urls`, `ca.import`, `ca.import.csr`, `ca.backup`, `ca.restore`, `ca.partner`,
  `ca.partner.install`).

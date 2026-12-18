# 32 · SSH certificate authority (SSH CA)

Instead of passwords or permanently stored keys, AV Pilot and your technicians sign in with **short-lived SSH
certificates**. Devices only trust the SSH CA's public key; anyone who leaves AV Pilot loses access at the latest when
their last certificate expires. The CA also signs the devices' host keys – this removes "trust on first use" and the
warning about unknown host keys. The guide is also in the app: **F1** → **Guides** → *SSH certificate authority*.

This works with devices running an **OpenSSH server** (Linux servers, encoder/media servers, control PCs). Many AV
devices have their own SSH server without certificate support – they keep using password or key.

## Terms

| Term | Meaning |
|---|---|
| **User CA** | signs user certificates. Devices list its public key in `TrustedUserCAKeys`. |
| **Host CA** | signs the devices' host keys. AV Pilot (and your `ssh` via an `@cert-authority` line) recognises devices by it. |
| **Principal** | device account a certificate may sign in as (e.g. `admin`, `root`). |
| **Role** | assigns principals to an AV Pilot user group, optionally with an address restriction or a fixed command. |

## Create the SSH CA and get your own certificate

![My SSH certificate](../../bilder/82-sshca-mein-zertifikat-en.png)

An admin opens the key icon (*Key management*) → **SSH CA** and clicks **Create SSH CA**. AV Pilot creates two
Ed25519 keys (user CA and host CA) in `/data/sshca` (readable only by the service). Existing CA keys (OpenSSH format,
without passphrase) can be imported instead.

1. Tab **SSH CA** (visible to everyone signed in; management for admins only).
2. Downloads: user CA, host CA, `known_hosts` line and revocation list. They are also available without sign-in at
   `/ssh-ca/user_ca.pub`, `/ssh-ca/host_ca.pub`, `/ssh-ca/known_hosts` and `/ssh-ca/revoked_keys`.
3. **How do I use it?** – short instructions for devices, your own SSH client and `known_hosts`.
4. Your principals and the maximum validity of your own certificates.
5. Paste your public key (contents of `id_ed25519.pub`) or pick one of your own keys stored in AV Pilot. RSA keys need
   at least 2048 bits.
6. **Issue and download certificate** – put the file next to the key as `id_ed25519-cert.pub`; `ssh` uses it
   automatically. `ssh-keygen -L -f ~/.ssh/id_ed25519-cert.pub` shows principals and expiry.

Users without a role (no principals) get no certificate.

## Roles and settings

![Roles and settings](../../bilder/83-sshca-rollen-en.png)

1. **User group** – each role belongs to a user group from *Security → Users & groups*.
2. **Principals** – the device accounts its members may sign in as (comma-separated). A user gets the principals of all
   their groups.
3. **Only from addresses** (optional, e.g. `10.20.0.0/16`) – written into the certificate as `source-address`. It
   applies only if **all** roles of a user have a restriction; otherwise part of the rights would be unrestricted.
   For connections from AV Pilot, AV Pilot's own address must match.
   **Fixed command** (optional) – `force-command`; applies only if all roles of a user name the same one.
4. Validity: **own certificates** (default 8 hours, at most 168), **connections from AV Pilot** (default 5 minutes)
   and **host certificates** (default 365 days).
   *The AV Pilot user name is a principal too* – handy when device accounts are named like the users.
5. **Certificates only with a second factor** – only accounts with TOTP or OIDC sign-in get certificates (also for
   connections from AV Pilot). Others see the hint that a second factor is required.
6. **Strict mode** – AV Pilot accepts unknown devices only with a valid host certificate of this CA; there is no more
   trust on first use. Host keys already known (`known_hosts`) stay valid.
7. **Save** (recorded in the audit log).

## Set up a device

![Set up a device](../../bilder/84-sshca-geraet-en.png)

Requirement: an SSH connection in AV Pilot to the device that signs in as `root` or as a user with **sudo without
password** (e.g. with a password for now).

1. Choose the **SSH connection**.
2. **Further names** in the host certificate (e.g. DNS names). The address of the connection is always included.
3. What is installed:
   - **Trust the user CA** – `TrustedUserCAKeys /etc/ssh/avpilot_user_ca.pub` (an existing `TrustedUserCAKeys` file
     is extended)
   - **Sign the host key** – AV Pilot fetches the host key the device offers (usually Ed25519), signs it and adds e.g.
     `HostCertificate /etc/ssh/ssh_host_ed25519_key-cert.pub`
   - **Revocation list** – `RevokedKeys /etc/ssh/avpilot_revoked_keys`
4. **Set up automatically** – AV Pilot backs up `sshd_config` as `sshd_config.avpilot-bak`, inserts the lines before
   the first `Match` block, checks with `sshd -t` (restoring the backup on errors) and reloads sshd. Existing sessions
   stay open.
5. **Show commands only** – the same script to copy if you prefer to run it yourself as root.
6. **Signed devices** with names and expiry. Self-monitoring (check *certs*) warns 30 days before a host certificate
   expires; simply set the device up again.

Afterwards the device account's password can go (e.g. `PasswordAuthentication no` – AV Pilot deliberately does **not**
change this itself).

## Connect with a certificate

![Connection with SSH certificate](../../bilder/85-sshca-verbindung-en.png)

1. **User name** – the device account; it must be one of your principals.
2. Sign-in method **SSH certificate**.
3. At every connection (terminal, SFTP, tunnel, Multi-Exec, also via a jump host) AV Pilot creates a new key and a
   certificate for **the signed-in user** that is valid for a few minutes. Nothing of it is stored. The rights depend on
   who uses the connection – not on who created it.
4. **Test connection**.

If sign-in fails, AV Pilot names the usual causes: the device does not trust the CA, the user name is not one of your
principals, the address restriction does not match.

## Log and revocation

**Issued certificates (log)** lists all issued certificates (own, for connections, host) with serial number, key ID
`avpilot:<user>:<kind>:<no>`, principals and expiry – also in the audit log (`sshca.*`). Own certificates can be
withdrawn with **Revoke**; devices receive the revocation list at the next **Set up a device** (or download it from
`/ssh-ca/revoked_keys`). Certificates for connections from AV Pilot expire after a few minutes and need no revocation.

**Delete SSH CA** (under *Manage SSH CA*) removes the keys; settings and roles remain. Devices that trust the old CA
must be set up again afterwards.

## Notes

- The CA keys are stored unencrypted (file mode 0600) in `/data/sshca` – like the intermediate CA key of the X.509 CA.
  Include the folder in your backups; the full backup contains it.
- Active-active: the SSH CA is **not** synchronised between the nodes. To use the same CA on both, import the keys on
  the second node.
- Your own `ssh` recognises signed devices with the line from **known_hosts line** in `~/.ssh/known_hosts`.

# 32 · SSH-Zertifizierungsstelle (SSH-CA)

Statt Passwörtern oder dauerhaft hinterlegten Schlüsseln melden sich AV Pilot und Ihre Techniker mit **kurzlebigen
SSH-Zertifikaten** an. Die Geräte vertrauen nur noch dem öffentlichen Schlüssel der SSH-CA; wer AV Pilot verlässt,
verliert den Zugang spätestens, wenn sein letztes Zertifikat abläuft. Zusätzlich signiert die CA die Host-Schlüssel der
Geräte – damit entfällt das „Vertrauen beim ersten Kontakt“ und die Warnung bei unbekannten Host-Schlüsseln. Die
Anleitung steht auch in der App: **F1** → **Anleitungen** → *SSH-Zertifizierungsstelle*.

Das funktioniert mit Geräten, auf denen ein **OpenSSH-Server** läuft (Linux-Server, Encoder-/Mediaserver,
Steuerrechner). Viele AV-Geräte haben einen eigenen SSH-Server ohne Zertifikatsunterstützung – für sie bleiben Passwort
oder Schlüssel.

## Begriffe

| Begriff | Bedeutung |
|---|---|
| **Benutzer-CA** | signiert Benutzerzertifikate. Ihr öffentlicher Schlüssel steht auf den Geräten in `TrustedUserCAKeys`. |
| **Host-CA** | signiert die Host-Schlüssel der Geräte. AV Pilot (und Ihr `ssh` per `@cert-authority`-Zeile) erkennt Geräte daran. |
| **Principal** | Gerätekonto, als das sich ein Zertifikat anmelden darf (z. B. `admin`, `root`). |
| **Rolle** | ordnet einer Benutzergruppe von AV Pilot Principals zu, optional mit Adressbeschränkung oder festem Befehl. |

## SSH-CA anlegen und eigenes Zertifikat holen

![Mein SSH-Zertifikat](../bilder/82-sshca-mein-zertifikat.png)

Ein Admin öffnet das Schlüssel-Symbol (*Schlüsselverwaltung*) → **SSH-CA** und klickt **SSH-CA anlegen**. AV Pilot
erzeugt zwei Ed25519-Schlüssel (Benutzer-CA und Host-CA) in `/data/sshca` (nur für den Dienst lesbar). Vorhandene
CA-Schlüssel (OpenSSH-Format, ohne Passphrase) lassen sich stattdessen importieren.

1. Reiter **SSH-CA** (alle Angemeldeten sehen ihn; Verwaltung nur Admins).
2. Downloads: Benutzer-CA, Host-CA, `known_hosts`-Zeile und Sperrliste. Sie liegen auch ohne Anmeldung unter
   `/ssh-ca/user_ca.pub`, `/ssh-ca/host_ca.pub`, `/ssh-ca/known_hosts` und `/ssh-ca/revoked_keys`.
3. **Wie nutze ich das?** – Kurzanleitung für Geräte, den eigenen SSH-Client und `known_hosts`.
4. Ihre Principals und die höchste Gültigkeit Ihrer eigenen Zertifikate.
5. Öffentlichen Schlüssel einfügen (Inhalt von `id_ed25519.pub`) oder einen eigenen, in AV Pilot gespeicherten
   Schlüssel wählen. RSA-Schlüssel brauchen mindestens 2048 Bit.
6. **Zertifikat ausstellen und herunterladen** – die Datei neben den Schlüssel als `id_ed25519-cert.pub` legen;
   `ssh` nimmt sie automatisch. Mit `ssh-keygen -L -f ~/.ssh/id_ed25519-cert.pub` sehen Sie Principals und Ablauf.

Wer sich ohne Rolle anmeldet (keine Principals), bekommt kein Zertifikat.

## Rollen und Einstellungen

![Rollen und Einstellungen](../bilder/83-sshca-rollen.png)

1. **Benutzergruppe** – jede Rolle gehört zu einer Benutzergruppe aus *Sicherheit → Benutzer & Gruppen*.
2. **Principals** – die Gerätekonten, als die sich die Mitglieder anmelden dürfen (durch Komma getrennt). Ein Benutzer
   bekommt die Principals aller seiner Gruppen.
3. **Nur von Adressen** (optional, z. B. `10.20.0.0/16`) – wird als `source-address` ins Zertifikat geschrieben. Das
   gilt nur, wenn **alle** Rollen eines Benutzers eine Beschränkung haben; sonst bliebe ein Teil der Rechte ohne.
   Bei Verbindungen aus AV Pilot muss die Adresse von AV Pilot selbst passen.
   **Fester Befehl** (optional) – `force-command`; gilt nur, wenn alle Rollen eines Benutzers denselben nennen.
4. Gültigkeit: **eigene Zertifikate** (Standard 8 Stunden, höchstens 168), **Verbindungen aus AV Pilot** (Standard
   5 Minuten) und **Host-Zertifikate** (Standard 365 Tage).
   *Der AV-Pilot-Benutzername ist auch ein Principal* – praktisch, wenn die Gerätekonten wie die Benutzer heißen.
5. **Zertifikate nur mit zweitem Faktor** – nur Konten mit TOTP oder OIDC-Anmeldung bekommen Zertifikate (auch für
   Verbindungen aus AV Pilot). Andere sehen den Hinweis *Zweiter Faktor nötig*.
6. **Strenger Modus** – AV Pilot nimmt unbekannte Geräte nur noch mit gültigem Host-Zertifikat dieser CA an; es gibt kein
   Vertrauen beim ersten Kontakt mehr. Bereits bekannte Host-Schlüssel (`known_hosts`) bleiben gültig.
7. **Speichern** (steht im Audit-Log).

## Gerät einrichten

![Gerät einrichten](../bilder/84-sshca-geraet.png)

Voraussetzung: eine SSH-Verbindung in AV Pilot zum Gerät, die sich als `root` oder als Benutzer mit **sudo ohne
Passwort** anmeldet (z. B. vorerst mit Passwort).

1. **SSH-Verbindung** wählen.
2. **Weitere Namen** im Host-Zertifikat (z. B. DNS-Namen). Die Adresse der Verbindung ist immer enthalten.
3. Was installiert wird:
   - **Benutzer-CA vertrauen** – `TrustedUserCAKeys /etc/ssh/avpilot_user_ca.pub` (eine vorhandene
     `TrustedUserCAKeys`-Datei wird ergänzt)
   - **Host-Schlüssel signieren** – AV Pilot holt den Host-Schlüssel, den das Gerät anbietet (meist Ed25519),
     signiert ihn und legt z. B. `HostCertificate /etc/ssh/ssh_host_ed25519_key-cert.pub` an
   - **Sperrliste** – `RevokedKeys /etc/ssh/avpilot_revoked_keys`
4. **Automatisch einrichten** – AV Pilot sichert `sshd_config` als `sshd_config.avpilot-bak`, fügt die Zeilen vor dem
   ersten `Match`-Block ein, prüft mit `sshd -t` (bei Fehlern wird die Sicherung zurückgespielt) und lädt sshd neu.
   Bestehende Sitzungen bleiben bestehen.
5. **Nur Befehle anzeigen** – dasselbe Skript zum Kopieren, wenn Sie es selbst als root ausführen möchten.
6. **Signierte Geräte** mit Namen und Ablauf. Die Selbstüberwachung (Prüfung *certs*) warnt 30 Tage vor Ablauf eines
   Host-Zertifikats; einfach erneut einrichten.

Danach kann das Passwort des Gerätekontos entfallen (z. B. `PasswordAuthentication no` – das ändert AV Pilot bewusst
**nicht** selbst).

## Mit Zertifikat verbinden

![Verbindung mit SSH-Zertifikat](../bilder/85-sshca-verbindung.png)

1. **Benutzername** – das Gerätekonto; es muss zu Ihren Principals gehören.
2. Anmeldeart **SSH-Zertifikat**.
3. Bei jedem Verbindungsaufbau (Terminal, SFTP, Tunnel, Multi-Exec, auch über einen Jump-Host) erzeugt AV Pilot einen
   neuen Schlüssel und ein Zertifikat für **den angemeldeten Benutzer**, das nur wenige Minuten gilt. Gespeichert wird
   davon nichts. Wer die Verbindung nutzt, bestimmt die Rechte – nicht, wer sie angelegt hat.
4. **Verbindung testen**.

Schlägt die Anmeldung fehl, nennt AV Pilot die üblichen Ursachen: Gerät vertraut der CA nicht, Benutzername gehört nicht
zu Ihren Principals, Adressbeschränkung passt nicht.

## Protokoll und Sperren

Unter **Ausgestellte Zertifikate (Protokoll)** stehen alle ausgestellten Zertifikate (eigene, für Verbindungen, Host) mit Seriennummer, Key-ID
`avpilot:<benutzer>:<art>:<nr>`, Principals und Ablauf – außerdem im Audit-Log (`sshca.*`). Eigene Zertifikate
lassen sich mit **Sperren** zurückziehen; die Sperrliste bekommen die Geräte beim nächsten **Gerät einrichten**
(oder per Download unter `/ssh-ca/revoked_keys`). Zertifikate für Verbindungen aus AV Pilot laufen nach wenigen
Minuten ab und brauchen keine Sperre.

**SSH-CA löschen** (unter *SSH-CA verwalten*) entfernt die Schlüssel; Einstellungen und Rollen bleiben. Geräte, die der alten
CA vertrauen, müssen danach neu eingerichtet werden.

## Hinweise

- Die CA-Schlüssel liegen unverschlüsselt (Dateirechte 0600) in `/data/sshca` – wie der Schlüssel der Zwischen-CA der
  X.509-CA. Das Verzeichnis gehört in die Datensicherung und ist in der Komplett-Sicherung enthalten.
- Active-Active: Die SSH-CA wird **nicht** zwischen den Knoten abgeglichen. Für beide Knoten dieselbe CA nutzen,
  indem Sie die Schlüssel auf dem zweiten Knoten importieren.
- Ihr eigener `ssh` erkennt signierte Geräte mit der Zeile aus **known_hosts-Zeile** in `~/.ssh/known_hosts`.

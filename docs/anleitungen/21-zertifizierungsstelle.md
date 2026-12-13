# 21 · Eigene Zertifizierungsstelle (CA) für TLS-Zertifikate

AV Pilot kann als **Zertifizierungsstelle (CA)** TLS-Zertifikate ausstellen: für die eigene
Weboberfläche und für AV-Geräte, die eigene Zertifikate annehmen (z. B. Codecs, Encoder,
Steuerungen mit HTTPS-Oberfläche). Wird das **Root-Zertifikat einmal** auf den Arbeitsplätzen
installiert, verschwinden die Zertifikatswarnungen im Browser – auch nach Adressänderungen.

Die CA liegt in **Schlüsselverwaltung** (Schlüssel-Symbol oben) → Reiter **Zertifizierungsstelle**.
Anlegen, Ausstellen und Verwalten dürfen nur Admins; alle Angemeldeten sehen Status und
Root-Zertifikat. Diese Anleitung steht auch in der App: **F1** → **Anleitungen** →
*Zertifizierungsstelle*.

## Aufbau und Schutz

- **Root-CA** (ECDSA P-256, 10 Jahre). Ihr privater Schlüssel liegt **nur verschlüsselt** in
  `/data/ca/root.key.enc` (AES-256-GCM, Schlüssel aus der **CA-Passphrase** mit PBKDF2-SHA256 und
  600 000 Runden). Die Passphrase wird nirgends gespeichert. Gebraucht wird die Root nur zum Anlegen
  und Erneuern der Zwischen-CA.
- **Zwischen-CA** (3 Jahre) signiert alle Zertifikate im Alltag, auch automatisch das Zertifikat der
  Weboberfläche. Ihr Schlüssel liegt in `/data/ca/intermediate.key` (nur für den Dienst lesbar).
- **Namensbeschränkung** (Name Constraints) auf Root und Zwischen-CA: Zertifikate gelten nur für
  die eingetragenen Netze und Domains. Ein gestohlener Schlüssel taugt damit nicht, um
  Internetseiten vorzutäuschen. Fehlt ein Namenstyp in der Liste (nur Netze oder nur Domains), sperrt
  AV Pilot den anderen Typ ganz.
- Private Schlüssel von **ausgestellten** Zertifikaten speichert AV Pilot nicht: Sie werden nur einmal
  mit dem Download ausgeliefert. Beim CSR-Verfahren verlässt der Schlüssel das Gerät gar nicht.
- **Sicherung**: Das Verzeichnis `/data/ca` gehört in die Datensicherung (in der
  [Komplett-Sicherung](22-sicherung-und-update.md) immer enthalten). Geht es verloren, muss die
  CA neu angelegt und ihr neues Root-Zertifikat auf allen Arbeitsplätzen verteilt werden.
- **Active-Active**: Die CA wird **nicht** mit dem Partnerknoten abgeglichen (Schlüssel verlassen das
  Gerät nicht). Legen Sie die CA auf einem Knoten an; eine Zwischen-CA je Knoten ist für eine spätere
  Version vorgesehen.

## CA anlegen

![Zertifizierungsstelle anlegen](../bilder/49-ca-anlegen.png)

1. Reiter **Zertifizierungsstelle**.
2. **Name** der CA (erscheint im Zertifikat, z. B. Standort oder Firma).
3. **CA-Passphrase** (mind. 12 Zeichen) zweimal eingeben. Im Passwortmanager aufbewahren – ohne sie
   lässt sich die Zwischen-CA nicht erneuern.
4. **Erlaubte Netze und Domains**, eine Zeile je Eintrag: Netze als `10.0.0.0/8` oder einzelne
   Adresse, Domains als `firma.local` (gilt für die Domain und alle Unterdomains). Vorbelegt sind die
   privaten Netze und lokale Domains. Leer = keine Beschränkung (nicht empfohlen, AV Pilot fragt nach).
5. **Zertifikat dieser CA für die Weboberfläche verwenden** – AV Pilot stellt sich selbst ein
   Zertifikat für alle eigenen Adressen aus, die in der Namensbeschränkung liegen, und lädt es ohne
   Neustart. Es wird stündlich geprüft und erneuert, wenn sich Adressen ändern oder es in 30 Tagen
   abläuft. Sind `TLS_CERT`/`TLS_KEY` gesetzt, hat das eigene Zertifikat Vorrang.
6. **CA anlegen**. Das dauert einen Moment (Schlüsselableitung).

## Root-Zertifikat verteilen

![Status und Root-Zertifikat](../bilder/50-ca-status.png)

1. **Fingerabdruck** der Root-CA – vor dem Installieren auf dem Zielgerät vergleichen.
2. **Root-Zertifikat herunterladen**: `.crt` (PEM, Windows/macOS/Linux) oder `.cer` (DER, iOS/Android).
   Ohne Anmeldung erreichbar unter `https://<AV-Pilot>/ca.crt` bzw. `/ca.der`, damit Telefone und neue
   Rechner es direkt laden können.
3. **Anleitung je System** – Windows (Vertrauenswürdige Stammzertifizierungsstellen, in der Domäne per
   Gruppenrichtlinie), macOS (Schlüsselbund *System*, „Immer vertrauen“), Firefox (eigener
   Zertifikatsspeicher oder `security.enterprise_roots.enabled`), iOS/iPadOS (Profil installieren und
   unter *Zertifikatsvertrauenseinstellungen* einschalten), Android, Linux.

## Zertifikat ausstellen

![Zertifikat ausstellen](../bilder/51-ca-ausstellen.png)

1. **Verfahren**:
   - *Schlüssel und Zertifikat erzeugen* – für Geräte, deren Oberfläche ein Zertifikat mit Schlüssel
     zum Hochladen erwartet.
   - *CSR des Geräts signieren* – das Gerät erzeugt selbst einen Schlüssel und eine
     Zertifikatsanforderung (CSR, PEM `BEGIN CERTIFICATE REQUEST`). Name und Adressen kommen aus dem
     CSR, weitere Adressen lassen sich ergänzen. Alle übrigen Angaben (Laufzeit, Verwendung) legt die
     CA fest.
2. **Aus Gerät übernehmen** – füllt Name und Adresse (plus mDNS-Namen) aus der Geräteliste.
3. **Namen und IP-Adressen**, eine je Zeile. Nur Einträge innerhalb der Namensbeschränkung sind
   möglich. Darüber: **Verwendung** (Server/HTTPS, Client oder beides) und **Laufzeit** (Standard 397
   Tage, höchstens 825 Tage – Apple-Geräte akzeptieren keine längeren).
4. **Format**: *PEM* (Zertifikat mit Kette `.crt` und Schlüssel `.key`), *PKCS#12 / .pfx (AES-256)*
   oder *PKCS#12 / .pfx (3DES)* für ältere Geräte, jeweils mit eigenem Passwort (mind. 8 Zeichen).
5. **Ausstellen und herunterladen** – die Dateien erscheinen als Knöpfe; der Schlüssel lässt sich
   danach nicht erneut laden.
6. **Ausgestellte Zertifikate** mit Namen, Adressen und Ablaufdatum (orange: unter 30 Tagen, rot:
   abgelaufen). ⤓ lädt das Zertifikat mit Kette erneut (ohne Schlüssel), 🗑 entfernt es aus der Liste.
   Entfernen **widerruft nicht** – das Zertifikat bleibt bis zum Ablauf gültig. Sperrlisten (CRL)
   folgen in einer späteren Version.

## Überwachung und Pflege

- Die **Selbstüberwachung** (Prüfung *Zertifikate*, Systemzustand unter *Datenbank*) warnt, wenn
  ausgestellte Zertifikate in 30 Tagen ablaufen oder abgelaufen sind, wenn Root oder Zwischen-CA in
  60 Tagen ablaufen und wenn das Zertifikat der Weboberfläche nicht ausgestellt werden konnte. Die
  Warnung läuft wie jede andere über die Selbst-Alarm-Mail.
- **CA verwalten** (aufklappen): Weboberflächen-Zertifikat ein-/ausschalten, **Zwischen-CA erneuern**
  (mit Passphrase; bisherige Zertifikate bleiben gültig) und **CA löschen** (mit Passphrase; die
  Weboberfläche fällt auf das selbstsignierte Zertifikat zurück).
- Alle Aktionen stehen im Audit-Log (`ca.create`, `ca.issue`, `ca.sign`, `ca.intermediate.renew`,
  `ca.app_cert`, `ca.issued.remove`, `ca.delete`).

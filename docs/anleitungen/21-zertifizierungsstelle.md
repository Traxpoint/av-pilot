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
- **Sicherung**: Das Verzeichnis `/data/ca` ist in der
  [Komplett-Sicherung](22-sicherung-und-update.md) immer enthalten; zusätzlich gibt es eine eigene,
  verschlüsselte **CA-Sicherung** (siehe unten). Geht die CA verloren, muss sie neu angelegt und ihr
  neues Root-Zertifikat auf allen Arbeitsplätzen verteilt werden.
- **Active-Active** (seit v1.71): Jeder Knoten bekommt eine eigene Zwischen-CA unter derselben Root;
  die Knoten prüfen sich gegenseitig gegen die Root (siehe unten). Private Schlüssel verlassen die
  Knoten nie.
- **Sperren** (seit v1.71): Zertifikate und Zwischen-CAs lassen sich widerrufen; AV Pilot
  veröffentlicht Sperrlisten (CRL).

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
   Entfernen **widerruft nicht** – dafür **Sperren** (nächster Abschnitt).

## Zertifikate sperren (Sperrliste, CRL)

![Zertifikate sperren und Sperrlisten](../bilder/78-ca-sperren.png)

1. **Sperrgrund** wählen (z. B. *Schlüssel kompromittiert*, *Gerät außer Betrieb*, *ersetzt*).
2. **Sperren** neben dem Zertifikat. Das lässt sich nicht rückgängig machen; die CA veröffentlicht
   sofort eine neue Sperrliste.
3. **Gesperrte Zertifikate** bleiben durchgestrichen in der Liste, mit Zeitpunkt und Grund. Entfernen
   lassen sie sich erst nach Ablauf.
4. **Sperrlisten**: Die Liste der Zwischen-CA wird automatisch erneuert (gültig 7 Tage, neu 2 Tage vor
   Ablauf und nach jeder Sperrung). Download als `.crl` (DER) oder PEM, ohne Anmeldung unter
   `/ca.crl` bzw. `/ca/crl/<name>.crl`. Die Sperrliste der **Root** (für gesperrte Zwischen-CAs) gilt
   ein Jahr und braucht zum Erneuern die Passphrase (*CA verwalten* → **Sperrliste der Root erneuern**).
5. **Adressen der Sperrliste** (CRL Distribution Point, höchstens 4): Ab jetzt ausgestellte
   Zertifikate verweisen auf `<Adresse>/ca/crl/…`, damit Browser und Geräte die Sperrung prüfen
   können. Klartext-`http://` funktioniert auch am HTTPS-Port (AV Pilot liefert die Listen dort
   unverschlüsselt aus, wie bei CRLs üblich). Leer = kein Verweis; die Listen lassen sich trotzdem
   herunterladen und auf Geräten einspielen.

Hinweis: Viele AV-Geräte prüfen Sperrlisten gar nicht. Bei einem kompromittierten Schlüssel deshalb
zusätzlich das Zertifikat auf dem Gerät ersetzen.

## CA sichern und wiederherstellen

![CA-Sicherung und Wiederherstellung](../bilder/79-ca-sicherung.png)

1. **CA-Passphrase** – die Sicherung prüft sie, damit keine unbrauchbare Sicherung entsteht.
2. **Passwort der Sicherung** (mind. 12 Zeichen) zweimal. Die Datei wird damit zusätzlich verschlüsselt
   (AES-256-GCM, PBKDF2 600 000 Runden); der Root-Schlüssel bleibt darin weiterhin mit der Passphrase
   verschlüsselt.
3. **CA-Sicherung herunterladen** – eine Datei mit Root, Zwischen-CAs (auch abgelöste, für deren
   Sperrlisten), Liste der ausgestellten Zertifikate und Sperrlisten. Datei und Passwort getrennt vom
   Gerät aufbewahren.
4. **Wiederherstellen**: Sicherungsdatei wählen und ihr Passwort eingeben. Geht auf einem neuen Gerät
   ohne CA ohne Passphrase.
5. Ist schon eine CA vorhanden, **Vorhandene CA ersetzen** anhaken; dafür ist deren Passphrase im
   Bereich *CA verwalten* nötig.

Die [Komplett-Sicherung](22-sicherung-und-update.md) enthält `/data/ca` ebenfalls. Die CA-Sicherung ist
klein und eignet sich für den Passwortmanager oder einen Tresor.

## Firmen-CA importieren

![Vorhandene CA importieren](../bilder/80-ca-import.png)

Statt einer eigenen Root kann AV Pilot unter der **Zertifizierungsstelle der Firma** arbeiten. Dann
vertrauen alle Firmenrechner den Zertifikaten sofort. Nur möglich, solange noch keine CA angelegt ist.

1. Art wählen: **Zwischen-CA von der Firmen-CA** (empfohlen) oder **Root-CA mit privatem Schlüssel**.
2. **CSR für die Zwischen-CA erzeugen** – AV Pilot erzeugt den Schlüssel und lädt die Anforderung
   herunter. Die Firmen-CA signiert sie als Zwischen-CA (`CA:true`, `pathlen:0`, Schlüsselverwendung
   *keyCertSign* und *cRLSign*). Der Schlüssel verlässt AV Pilot nicht.
3. **Zertifikat (PEM)** der neuen Zwischen-CA einfügen. Das Schlüsselfeld leer lassen (es gilt der
   Schlüssel des CSR). Alternativ Zertifikat und Schlüssel (PEM, PKCS#8, unverschlüsselt) einer
   vorhandenen Zwischen-CA einfügen.
4. **Kette bis zur Root** einfügen, Root-Zertifikat eingeschlossen. AV Pilot prüft jede Signatur bis
   zur Root.
5. **CA importieren**.

Die **Namensbeschränkung** gilt zusätzlich: AV Pilot stellt nur für die eingetragenen Netze und Domains
aus, auch wenn die Firmen-CA mehr erlaubt. Bei einer importierten Zwischen-CA kann AV Pilot weder die
Zwischen-CA erneuern noch einem Partnerknoten eine ausstellen; Sperrlisten für die eigenen Zertifikate
erzeugt AV Pilot trotzdem. RSA- und ECDSA-Schlüssel werden angenommen.

## Active-Active: CA auf beiden Knoten

![CA mit Active-Active-Partner](../bilder/81-ca-partner.png)

Mit einem [Partnerknoten](13-active-active.md) bekommt jeder Knoten eine **eigene Zwischen-CA unter
derselben Root**. Die Root liegt nur auf dem Knoten, auf dem die CA angelegt wurde.

1. **CA des Partners** – der Partner hat noch keine CA, hat eine Zwischen-CA dieser Root oder eine
   fremde Root (dann dort erst die CA löschen).
2. **Zwischen-CA des Partners** mit Ablaufdatum.
3. **TLS-Zertifikat des Partners** – sobald beide Knoten ein Zertifikat dieser CA für die
   Weboberfläche nutzen, prüfen sie die Verbindung zum Partner **gegen die Root** statt jedes Zertifikat
   blind anzunehmen.
4. **CA-Passphrase** der Root.
5. **Zwischen-CA für den Partner ausstellen** (später: *erneuern*). Der Partner erzeugt Schlüssel und
   Anforderung selbst, die Root signiert hier; private Schlüssel verlassen die Knoten nie.

Danach gleichen die Knoten ausgestellte Zertifikate und Sperrungen ab: Jeder Knoten zeigt auch die
Zertifikate des Partners (mit Knotennamen), Sperren geht auf beiden Knoten, und jeder Knoten liefert
auch die Sperrliste des Partners aus. Die Prüfung steuert `PEER_TLS_VERIFY`
([Konfiguration](../referenz/konfiguration.md)): `auto` (Standard: prüfen, sobald beide Knoten ein
Zertifikat dieser CA haben), `on` (immer prüfen, ohne gemeinsame CA keine Verbindung) oder `off`
(nie prüfen; die Nachrichten bleiben per `PEER_KEY` signiert).

## Überwachung und Pflege

- Die **Selbstüberwachung** (Prüfung *Zertifikate*, Systemzustand unter *Datenbank*) warnt, wenn
  ausgestellte Zertifikate in 30 Tagen ablaufen oder abgelaufen sind, wenn Root oder Zwischen-CA in
  60 Tagen ablaufen, wenn das Zertifikat der Weboberfläche nicht ausgestellt werden konnte, wenn eine
  Sperrliste nicht erneuert werden konnte und 30 Tage bevor die Sperrliste der Root abläuft. Die
  Warnung läuft wie jede andere über die Selbst-Alarm-Mail.
- **CA verwalten** (aufklappen): Weboberflächen-Zertifikat ein-/ausschalten, **Zwischen-CA erneuern**
  (mit Passphrase; bisherige Zertifikate bleiben gültig, außer **Alte Zwischen-CA sperren** ist
  angehakt), **Sperrliste der Root erneuern**, Zwischen-CAs mit der Root **sperren** (Liste *Weitere Zwischen-CAs dieser Root*)
  und **CA löschen** (mit Passphrase, falls der Root-Schlüssel auf diesem Knoten liegt; die
  Weboberfläche fällt auf das selbstsignierte Zertifikat zurück).
- Alle Aktionen stehen im Audit-Log (`ca.create`, `ca.issue`, `ca.sign`, `ca.intermediate.renew`,
  `ca.app_cert`, `ca.issued.remove`, `ca.delete`, `ca.revoke`, `ca.revoke_ca`, `ca.root_crl`,
  `ca.crl_urls`, `ca.import`, `ca.import.csr`, `ca.backup`, `ca.restore`, `ca.partner`,
  `ca.partner.install`).

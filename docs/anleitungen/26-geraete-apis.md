# 26 · Geräte-APIs in Multi-Exec

Viele AV-Geräte haben neben SSH eine eigene Steuer-Schnittstelle des Herstellers. Multi-Exec schickt
Nachrichten an diese APIs und zeigt die Antworten – für ein Gerät oder bis zu 20 gleichzeitig. Die
Anleitung steht auch in der App: **F1** → **Anleitungen** → *Geräte-APIs in Multi-Exec*. Nur Admins.

| API-Art | Geräte | Verbindung | Standard |
|---------|--------|-----------|----------|
| **Lightware LW3** | Lightware-Matrizen, UBEX, Taurus … | TCP, Zeilen mit CR LF, Signatur je Nachricht | Port 6107 |
| **SVSI N-Series** | AMX/Harman SVSI-Encoder und -Decoder | TCP, Befehle mit CR, nur eine Verbindung | Port 50002 |
| **Crestron REST** | DM NVX und andere CresNext-Geräte | HTTPS, Anmeldung über `/userlogin.html`, danach `GET/POST /Device…` | Port 443 |
| **HTTP/REST** | NMOS IS-04/IS-05 (Matrox ConvertIP, IPMX), andere REST-Geräte | HTTP(S), optional Basic-Auth | Port 80 |
| **TCP-Text** | Geräte mit einfacher Text-Schnittstelle | TCP, Zeilen mit CR LF | Port von Hand |

Die Art leitet AV Pilot aus der erkannten Plattform ab (Discovery bzw. Inventar). Crestron-
Steuerprozessoren und Projektoren mit AMX-Beacon bekommen keine API, andere Geräte lassen sich von
Hand einrichten.

## Nachrichten senden und Antworten sehen

![Geräte-APIs in Multi-Exec](../bilder/63-geraete-api.png)

1. Umschalter **SSH-Verbindungen | Geräte-APIs** über der Geräteliste.
2. **Alle Geräte** zeigt auch Geräte ohne erkannte API, um eine von Hand einzurichten.
3. API-Art, TLS und Port je Gerät. Der Punkt davor zeigt die letzte Erreichbarkeitsprüfung.
4. Schraubenschlüssel: API einrichten (siehe unten).
5. Nachrichten-Syntax der gewählten Geräte. Eine Nachricht pro Zeile; Makros aus der Bibliothek
   lassen sich laden und speichern wie bei SSH, `{host}`, `{port}`, `{username}` und eigene
   Platzhalter `{NAME}` werden ersetzt.
6. Ergebnis je Gerät: jede gesendete Nachricht (→) mit der Antwort des Geräts. Fehler stehen rot da,
   mit einem Hinweis, was am Gerät zu tun ist, und einem Knopf zum Einrichten.

Beispiele:

```text
# Lightware LW3 (die Signatur setzt AV Pilot selbst)
GET /.ProductName
CALL /MEDIA/VIDEO/XP:switch(I1:O1)

# SVSI
getStatus
set:12

# Crestron REST
GET /Device/DeviceInfo
# POST mit dem Teilbaum, der sich ändern soll (Pfade laut Crestron-REST-Dokumentation)
POST /Device {"Device":{ … }}

# NMOS
GET /x-nmos/node/v1.3/self
```

Bei HTTP-Zielen gilt `METHODE /pfad [Inhalt]`; ohne Methode wird `GET` gesendet. JSON-Inhalt bekommt
`Content-Type: application/json`. Bei Crestron meldet sich AV Pilot einmal an, schickt alle
Nachrichten in derselben Sitzung und meldet sich wieder ab.

## API einrichten

![Geräte-API einrichten](../bilder/64-geraete-api-einrichten.png)

1. **API-Art**: Automatisch (aus der Plattform), eine feste Art oder **Aus**. Port leer = Standard;
   HTTPS gilt für Crestron REST und HTTP.
2. **Benutzer und Passwort** des Geräts. Das Passwort liegt verschlüsselt bei den Gerätegeheimnissen
   (wie das Anmelde-Passwort in der Geräteansicht), leer = unverändert.
3. **Gerätekonfiguration**: was laut Hersteller-Dokumentation am Gerät eingestellt sein muss (siehe
   Tabelle unten), dazu die Nachrichten-Syntax.
4. **Am Gerät einrichten** (nur Crestron): AV Pilot meldet sich über eine SSH-Verbindung zur selben
   Adresse an der Konsole an, schaltet mit `AUTH ON` die Authentifizierung ein und legt den Benutzer
   von oben als Administrator an (Ablauf wie im Crestron-Beispielskript „Enable Authentication“).
   Vorher fragt die App ausdrücklich nach. Optional startet das Gerät danach neu (`REBOOT`), damit die
   Änderung greift. War die Authentifizierung schon an, ändert AV Pilot nichts.
5. **Verbindung prüfen**: eine harmlose Lese-Abfrage (`GET /.ProductName`, `getStatus`,
   `GET /Device/DeviceInfo`, `GET /`) mit Antwort.
6. **Automatisch einrichten**: AV Pilot sucht den offenen Port (bei Crestron erst 443, dann 80; bei
   HTTP 443, 80, 8080), speichert Art, Port und TLS sowie die eingetragenen Zugangsdaten und prüft die
   Verbindung. **Am Gerät wird dabei nichts verändert.** Ist nur ein Port ohne Verschlüsselung offen
   und würden Zugangsdaten gesendet, fragt die App vorher nach: Benutzername und Passwort gingen dann
   im Klartext über das Netz. Ohne Bestätigung wird nichts gespeichert und nichts gesendet.

## Was am Gerät eingestellt sein muss

| API-Art | Einstellung am Gerät | Typische Meldung, wenn sie fehlt |
|---------|---------------------|----------------------------------|
| Lightware LW3 | ab Werk an. Ist im Lightware Device Controller (Settings → Security) „Cleartext Login“ eingeschaltet, antwortet das Gerät erst nach einer Anmeldung – für die API ausschalten | „Anmeldung verlangt“ |
| SVSI | ab Werk an. Nur **eine** Verbindung gleichzeitig: eine dauerhaft verbundene Steuerung (NetLinx, N-Able) trennen. „Secure Ports Only“ in der Weboberfläche ausschalten | „Port belegt“ |
| Crestron REST | Authentifizierung an und ein Benutzer vorhanden (Weboberfläche → Settings → Security / Users oder **Am Gerät einrichten**) | „Authentifizierung aus“, „Anmeldung abgelehnt“ |
| HTTP/REST | REST-/NMOS-Schnittstelle in der Weboberfläche eingeschaltet; Zugangsdaten, falls verlangt | „HTTP 401“ |
| TCP-Text | Steuer-Port laut Hersteller-Dokumentation freigeben | „Port abgelehnt“ |

## Sicherheit und Protokoll

- Nur Admins sehen den Umschalter und dürfen Nachrichten senden.
- Jede Sendung, jede Einstellungsänderung und jede Einrichtung (in der App und am Gerät) steht im
  Audit-Log (`devapi.exec`, `devapi.settings`, `devapi.setup`, `devapi.device_setup`).
- **Zertifikate (HTTPS):** AV-Geräte haben fast immer selbstsignierte Zertifikate. AV Pilot merkt sich
  das Zertifikat beim ersten Kontakt (wie bei SSH-Schlüsseln und RDP) und zeigt den Fingerabdruck im
  Dialog „Geräte-API einrichten“. Meldet sich später eine Gegenstelle mit einem anderen Zertifikat,
  bricht die App mit „Zertifikat hat sich geändert“ ab, **bevor** Benutzername und Passwort gesendet
  werden. Wurde das Zertifikat am Gerät erneuert (Firmware-Update, Werksreset), im Dialog **Gemerktes
  Zertifikat verwerfen** wählen; der nächste Kontakt merkt das neue (Audit-Log `devapi.cert.forget`).
  Der erste Kontakt selbst ist nicht geschützt: Geräte deshalb in einem vertrauenswürdigen Netz
  einrichten.
- Antworten werden bis 64 KiB gelesen; eine Crestron-Sitzung wird auch nach einem Abbruch abgemeldet.
- Demo-Geräte (Demo-Szenarien) antworten simuliert; an ihnen ändert die Einrichtung am Gerät nichts.
- Die Antworten folgen den Hersteller-Dokumentationen und wurden mit Simulatoren getestet; echte
  Geräte und Firmware-Stände können abweichen.

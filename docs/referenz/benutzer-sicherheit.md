# Benutzer, Sicherheit und Datenschutz

## Benutzer, Anmeldung und Rechte

### Erste Anmeldung
Beim ersten Start legt die App den Benutzer **`admin` / `password`** in der Gruppe
„Administratoren“ an und erzwingt beim ersten Login einen Passwortwechsel. Das gilt auch für
jeden lokalen Benutzer, der noch `password` verwendet. Ist beim ersten Start `AVPILOT_TOKEN`
gesetzt, dient dessen Wert als Startpasswort (ohne erzwungenen Wechsel).

### Lokale Benutzer und 2FA
Unter **Sicherheit → Benutzer & Gruppen** (Admins):
- **Gruppen** mit **Admin-Flag**. Nur Admins verwalten Benutzer, Gruppen, LDAP und SSO. Der letzte aktive Admin ist geschützt.
- **Passwort** (PBKDF2-HMAC-SHA256, 600.000 Runden) und/oder **TOTP** (RFC 6238, Einrichtung per QR-Code). Mit beidem gilt klassische 2FA. Nach Aktivierung von TOTP kann das Passwort entfernt werden; dann meldet sich der Benutzer nur mit dem Einmalcode an.
- Benutzer per **Drag & Drop** am Griff auf eine Gruppe ziehen.
- Admins setzen Passwörter und 2FA zurück und deaktivieren Benutzer.
- **Sitzungen** enden nach 8 Stunden ohne Nutzung (Browser geschlossen; ein offener Tab hält sie aktiv) und spätestens nach 7 Tagen. Beides ist unter **Einstellungen → Anmeldung & Rechte** änderbar (`SESSION_IDLE_HOURS`, `SESSION_MAX_DAYS`). In `auth.json` steht nur ein Hash des Sitzungs-Tokens.
- Wer sein Passwort ändert, beendet damit alle **anderen** eigenen Sitzungen (z. B. einen vergessenen Browser); die aktuelle bleibt angemeldet.
- Falscher Einmalcode und falsches Passwort ergeben dieselbe Meldung, unbekannte Benutzernamen brauchen gleich lange wie bekannte.
- **Login-Bremse:** 10 Fehlversuche sperren den Benutzernamen für 60 Sekunden, und zwar für die Adresse, von der die Fehlversuche kamen; von anderen Adressen kann sich der Benutzer weiter anmelden. Zusätzlich gilt eine Grenze von 20 Fehlversuchen pro Client-IP. Hinter einem Reverse-Proxy `TRUSTED_PROXIES` setzen, sonst teilen sich alle Clients die Adresse des Proxys.
- **Benutzer löschen oder umbenennen:** Verbindungen, Schlüssel, Makros und Ordner eines gelöschten Benutzers gehen an den Admin, der löscht; der persönliche Tresor wird entfernt. Ein später angelegtes Konto gleichen Namens übernimmt nichts. Beim Umbenennen ziehen Besitz und Tresor mit.

### LDAP / Active Directory
Unter **Sicherheit → LDAP / Active Directory**: Server und Port (LDAPS möglich), Bind-DN-Vorlage
(z. B. `DOMAIN\{username}` oder `cn={username},ou=users,dc=firma,dc=de`), Base-DN, Benutzerfilter,
optionales Dienstkonto für die Gruppensuche, **automatisches Anlegen** von Benutzern und
**Gruppen-Mapping** (LDAP-Gruppe → lokale Gruppe). Der Test-Button prüft Bind und Gruppensuche.

- **Verschlüsselung:** LDAPS (meist Port 636) oder **StartTLS** auf Port 389. Nutzt der Server ein
  Zertifikat einer eigenen Zertifizierungsstelle, deren Zertifikat als PEM-Text eintragen; sonst gilt
  der Zertifikatsspeicher des Systems. Zertifikate werden immer geprüft. Ohne LDAPS und StartTLS gehen
  Passwörter unverschlüsselt über das Netz.
- **Gruppen-Mapping vergleicht genau:** Eintragen lässt sich der vollständige DN der Gruppe
  (`CN=AV-Admins,OU=Gruppen,DC=firma,DC=de`) oder nur ihr Name (`AV-Admins`); Groß-/Kleinschreibung
  spielt keine Rolle. Der DN ist eindeutiger, weil derselbe Gruppenname in mehreren Bereichen des
  Verzeichnisses vorkommen kann.
- **Regeln aus Versionen bis 1.72** verglichen nur einen Teil des Namens (`admin` traf auch
  `keine-admins`). Sie wirken nach dem Update unverändert weiter, sind in der Liste gelb als
  „Teilstring (alt)“ markiert und lassen sich mit **Genau vergleichen** umstellen; dabei den
  vollständigen Gruppennamen eintragen. Neue Teilstring-Regeln lassen sich nicht mehr anlegen.
- **Fehler bei der Anmeldung:** Die Anmeldeseite unterscheidet falsche Zugangsdaten, „Verzeichnisserver
  nicht erreichbar“ und „LDAP nicht richtig eingerichtet“; die genaue Ursache steht im Protokoll.
- Der Test mit einem geänderten Server oder Dienstkonto verlangt das Dienstkonto-Passwort erneut;
  das gespeicherte Passwort geht nur an den gespeicherten Server.

Die App ist gegen einen LDAP-Simulator getestet, nicht gegen ein echtes Active Directory.

### Single Sign-On (OIDC)
Unter **Sicherheit → Single Sign-On (OIDC)**: Issuer-URL, Client-ID, optional Client-Secret (leer =
öffentlicher Client, nur PKCE), Scopes, Gruppen-Claim, automatisches Anlegen und Gruppen-Mapping.
Beim Identity Provider als Redirect-URI eintragen:

```
https://<adresse-der-app>:8080/api/auth/oidc/callback
```

Ablauf: Authorization Code Flow mit **PKCE**, Prüfung der Signatur (JWKS), von Nonce, Issuer,
Audience und Ablaufzeit. Lokaler Login und LDAP bleiben parallel möglich. Die Anmeldung ist über
ein Cookie an den Browser gebunden, der sie begonnen hat (10 Minuten gültig).

- **Gruppen-Claim:** Name des Claims mit den Gruppen, auch verschachtelt (`realm_access.roles`).
  Der Wert darf eine Liste oder ein durch Komma/Leerzeichen getrennter Text sein.
- **Gruppen-Mapping vergleicht genau** (ganzer Gruppenwert, Groß-/Kleinschreibung egal), eine Regel
  je Zeile: `av-admins=Administratoren`. Regeln aus Versionen bis 1.72 stehen mit `~` am
  Zeilenanfang in der Liste und vergleichen weiter nur einen Teil des Namens; `~` entfernen, um genau
  zu vergleichen. Neue `~`-Zeilen übernimmt die App nicht.
- Änderungen an der Konfiguration gelten sofort; tauscht der Identity Provider seine
  Signaturschlüssel, lädt die App sie bei der nächsten Anmeldung neu.

Konten werden fest über **Issuer + `sub`** zugeordnet, nicht über den Namen. Der Benutzername
eines neuen Kontos kommt aus `preferred_username`, sonst aus der E-Mail (nur mit
`email_verified`), sonst aus `sub`. Ein bestehendes lokales oder LDAP-Konto mit gleichem Namen
wird **nicht** übernommen (Fehler `oidc_username_taken`); gesperrte Konten bleiben gesperrt.
OIDC-Konten aus Versionen vor 1.27.9 werden beim ersten Login einmalig gebunden.

### Rechte pro Verbindung
Admins wählen pro Verbindung die Benutzergruppen, die sie sehen dürfen (leer = alle). Die App
setzt das serverseitig in allen Funktionen durch; nicht freigegebene Verbindungen sind für andere
Benutzer unsichtbar.

### Verschlüsselter Tresor
- Jede Verbindung hat einen **Besitzer** (den Ersteller, Schloss-Icon in der Liste). Nur er sieht und ändert die Zugangsdaten; auch Admins können sie nicht lesen.
- Passwörter und Passphrasen liegen in `data/vaults/<benutzer>.json`, verschlüsselt mit AES-256-GCM.
- Der Schlüssel wird aus dem Benutzerpasswort abgeleitet (PBKDF2, 600.000 Runden; Tresore aus Versionen bis 1.71 werden bei der nächsten Anmeldung automatisch umgeschlüsselt) und liegt **nur im Arbeitsspeicher**. Nach einem Neustart der App entsperrt jeder Benutzer seinen Tresor einmal mit seinem Passwort.
- Eine Passwortänderung verschlüsselt den Tresor neu. Setzt ein Admin das Passwort zurück oder löscht er den Benutzer, wird der Tresor vernichtet. Das ist Absicht: Ohne Passwort ist nichts wiederherstellbar.
- Bei TOTP-only- und SSO-Benutzern wird der Schlüssel aus einem in `auth.json` gespeicherten Geheimnis abgeleitet. Ihr Tresor ist dann so gut geschützt wie das Datenverzeichnis.

### Team-Zugangsdaten
Der Besitzer kann die Zugangsdaten einer Verbindung für das Team freigeben (Personen-Icon in der
Liste). Benutzer mit Sichtrecht können Terminal, SFTP und Weiterleitungen damit **nutzen**, die
Zugangsdaten aber **nicht einsehen**. Sie liegen in einem eigenen Team-Tresor (AES-256-GCM,
Schlüssel nur auf dem Server).

## Datenschutz, Sicherheit und Compliance

**Verarbeitete Daten:** Benutzernamen, ggf. E-Mail-Adressen (OIDC), IP-Adressen (Audit-Log,
Login-Bremse), Verbindungsdaten, Snippets, TOTP-Geheimnisse, SSH-Schlüssel und gespeicherte
Zugangsdaten (diese nur verschlüsselt im Tresor).

- **Speicherbegrenzung:** Audit-Ereignisse werden nach `AUDIT_RETENTION_DAYS` (Standard 90) automatisch gelöscht, Traps (enthalten Quelladressen und ggf. SNMPv3-Benutzernamen) nach `TRAP_RETENTION_DAYS` (Standard wie Audit), Monitoring-Werte nach `MONITORING_RETENTION_DAYS`, das App-Log (Logging) nach höchstens 30 Tagen bzw. 1 GB. Beim Löschen eines Benutzers werden auch seine App-Log-Einträge pseudonymisiert; der Datenexport enthält sie.
- **Löschung (Art. 17 DSGVO):** Beim Löschen eines Benutzers werden seine Audit-Einträge pseudonymisiert (Name durch Hash ersetzt, IP-Adressen entfernt) und sein Tresor vernichtet.
- **Auskunft (Art. 15/20 DSGVO):** Jeder Benutzer exportiert unter **Sicherheit → Mein Konto** seine Daten als JSON (ohne Passwörter und private Schlüssel).
- **Verschlüsselte Backups:** Archive werden immer mit Passphrase (mind. 8 Zeichen, AES-256-GCM) verschlüsselt, weil sie private Schlüssel enthalten; Wiederherstellung und Import verlangen dieselbe Passphrase. Ältere, unverschlüsselte Archive lassen sich weiter einspielen.
- **Härtung:** Security-Header (CSP, HSTS), Einmal-Tickets für WebSocket-Verbindungen und Downloads (keine Sitzungs-Tokens in URLs oder Logs), Login-Bremse, IP-Allowlist.
- **SIEM:** Audit-Ereignisse per Syslog oder Webhook an Wazuh oder andere Systeme, mit erhöhter Priorität bei fehlgeschlagenen Logins.
- **Lieferkette:** Dependabot, `cargo audit` und eine SBOM werden in GitHub Actions erzeugt.
- **Schwachstellen melden:** siehe [SECURITY.md](../../SECURITY.md) und `/.well-known/security.txt` (RFC 9116).
- Selbst gehostet, ohne Datenübermittlung an Dritte. Bei OIDC mit Cloud-Anbietern oder bei Fremd-Hosting die Auftragsverarbeitung (Art. 28 DSGVO) prüfen.

---
[← Zurück zum Handbuch](../README.md)

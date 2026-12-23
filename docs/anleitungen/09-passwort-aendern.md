# 9 · Eigenes Passwort ändern

Jeder Benutzer ändert sein Passwort selbst unter **Sicherheit** → **Mein Konto**.

![Passwort ändern unter Sicherheit → Mein Konto](../bilder/20-passwort-aendern.png)

1. In der Symbolleiste auf das **Schild-Symbol** (Sicherheit) klicken.
2. **Aktuelles Passwort** eingeben.
3. **Neues Passwort** eingeben (mindestens 8 Zeichen).
4. Das neue Passwort **wiederholen**. Unter dem Feld steht sofort, ob beide Eingaben übereinstimmen
   (✓ grün) oder nicht (✗ rot). Mit dem **Auge** rechts im Feld blenden Sie die Eingabe 30 Sekunden
   zur Kontrolle ein; danach wird sie automatisch wieder verdeckt.
5. **Passwort ändern** klicken.

Ihr Tresor mit den gespeicherten Zugangsdaten wird dabei automatisch mit dem neuen Passwort neu
verschlüsselt; Sie müssen nichts neu eintragen.

## Weitere Einstellungen unter „Mein Konto“

- **2FA einrichten**: Einmalcodes per Authenticator-App (QR-Code scannen, Code bestätigen). Danach
  fragt die Anmeldung zusätzlich nach dem sechsstelligen Code.
- **Meine Daten exportieren (DSGVO)**: Konto, Verbindungen, Snippets und eigene Audit-Ereignisse als
  JSON, ohne Passwörter und private Schlüssel.

## Passwort vergessen?

Ein Admin setzt es unter **Sicherheit → Benutzer & Gruppen → Passwort zurücksetzen** zurück
([Anleitung 8](08-benutzer-und-rollen.md)). Dabei wird Ihr Tresor geleert: Gespeicherte
Zugangsdaten müssen Sie danach neu eintragen. LDAP- und SSO-Benutzer ändern ihr Passwort beim
jeweiligen Verzeichnisdienst.

---
[← 8 · Benutzer und Rechte](08-benutzer-und-rollen.md) · [Handbuch](../README.md)

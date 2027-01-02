# 8 · Benutzer, Gruppen und Rechte

AV Pilot kennt zwei Rollen: **Admins** und **Benutzer ohne Admin-Recht**. Die Rolle hängt an der
**Benutzergruppe**: Wer in mindestens einer Gruppe mit Admin-Flag ist, ist Admin. Benutzer und
Gruppen verwalten nur Admins unter **Sicherheit** (Schild-Symbol) → **Benutzer & Gruppen**.

## Gruppen anlegen

![Benutzer und Gruppen](../bilder/21-benutzer-gruppen.png)

Rechts unter **Benutzergruppen** stehen alle Gruppen mit Mitgliederzahl. Die Gruppe
„Administratoren“ gibt es von Anfang an.

1. **+ Benutzer** öffnet den Dialog für einen neuen Benutzer (siehe unten).
2. Für eine neue Gruppe den **Gruppennamen** eingeben, bei Bedarf **Admin-Gruppe** anhaken und
   **Gruppe anlegen** klicken.

Mit **Admin-Rechte geben** bzw. **Admin-Rechte entziehen** schalten Sie das Admin-Recht einer bestehenden
Gruppe ein oder aus, der Papierkorb oben rechts in der Karte löscht die Gruppe. Den letzten aktiven Admin schützt die App vor dem Aussperren.
**Quittieren erlauben** gibt einer Gruppe das Recht, Alarme zu quittieren (Alarmliste und
Statusanzeige), ohne dass ihre Mitglieder Admins sind, z. B. für die Schichtführung einer Leitstelle;
**Quittieren entziehen** nimmt es wieder ([Anleitung 31](31-statusanzeige.md#alarme-an-der-statusanzeige-quittieren)).

## Benutzer anlegen

![Dialog „Benutzer anlegen“](../bilder/22-benutzer-anlegen.png)

1. **Benutzername** eingeben.
2. **Passwort** (mindestens 8 Zeichen) zweimal eingeben.
3. Eine oder mehrere **Gruppen** anhaken. Ohne Admin-Gruppe ist der Benutzer ein normaler
   Benutzer.
4. **Benutzer anlegen**.

Teilen Sie das Passwort dem Benutzer mit; er kann es danach selbst ändern
([Anleitung 9](09-passwort-aendern.md)). Später ordnen Sie Benutzer per **Drag & Drop** zu: am
Griff (sechs Punkte) packen und auf eine Gruppe rechts ziehen. Ein **×** am Gruppen-Chip entfernt
die Mitgliedschaft. **Bearbeiten** ändert Namen oder sperrt ein Konto, **Passwort zurücksetzen**
öffnet ein Fenster mit neuem Passwort und Wiederholung (Vergleich und Auge wie beim eigenen
Passwort) und vergibt es (der verschlüsselte Tresor des Benutzers wird dabei geleert).

Benutzer aus **LDAP/Active Directory** oder per **Single Sign-On (OIDC)** werden beim ersten Login
automatisch angelegt und über ein Gruppen-Mapping zugeordnet; siehe
[Benutzer, Sicherheit und Datenschutz](../referenz/benutzer-sicherheit.md).

## Was sehen Benutzer ohne Admin-Recht?

**Verbindungen:** Jeder Benutzer kann eigene Verbindungen anlegen. Admins legen im
Verbindungsdialog unter **Sichtbar für Benutzergruppen** fest, wer eine Verbindung sieht
(leer = alle). Mit **Team-Zugangsdaten** dürfen andere die gespeicherten Zugangsdaten nutzen,
ohne sie zu sehen.

**Geräte & Überwachung:** Benutzer ohne Admin-Recht sehen den Gerätebaum, Zustand, Verlauf und
Traps, aber **nur lesend**. Das sagt der Hinweis über dem Baum:

![Geräteverwaltung nur lesend](../bilder/24-nur-lesen.png)

1. „Nur lesen – Änderungen sind Admins vorbehalten.“ Alle Felder sind gesperrt.

Es fehlen: **+ Gerät**, der Reiter **SNMP**, gespeicherte Zugangsdaten und SNMPv3-Benutzer, die
**Trap-Einstellungen** (von der E-Mail-Benachrichtigung sehen sie nur die Empfänger), die
**Datenbank-Wartung** und die **Discovery**. Das setzt der Server durch, nicht nur die Oberfläche.

Eine Übersicht aller Rechte steht im [Handbuch](../README.md#rollen-auf-einen-blick).

---
[← 7 · Datenbank-Wartung](07-datenbank-wartung.md) · [Handbuch](../README.md) · Weiter: [9 · Passwort ändern →](09-passwort-aendern.md)

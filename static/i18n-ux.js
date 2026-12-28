// AV Pilot – Texte der Nutzerführung (seit v1.93, static/ux.js) in allen elf Sprachen.
// Je Schlüssel eine Zeile mit den Sprachen in fester Reihenfolge (UX_LANGS); so fällt
// eine fehlende Übersetzung sofort auf. Die Texte werden in I18N_STRINGS (i18n.js)
// eingehängt und wie alle anderen über t() und data-i18n benutzt.
"use strict";

const UX_LANGS = ["en", "de", "fr", "it", "pl", "es", "cs", "da", "sv", "fi", "nl"];

const UX_STRINGS = {
  // --- Meldungen (Punkt 33) ---
  "ux.toast.close": ["Close", "Schließen", "Fermer", "Chiudi", "Zamknij", "Cerrar", "Zavřít", "Luk", "Stäng", "Sulje", "Sluiten"],
  "ux.notes.btn": ["Recent messages", "Letzte Meldungen", "Derniers messages", "Ultimi messaggi", "Ostatnie komunikaty", "Últimos mensajes", "Poslední hlášení", "Seneste meddelelser", "Senaste meddelanden", "Viimeisimmät ilmoitukset", "Laatste meldingen"],
  "ux.notes.title": ["Recent messages", "Letzte Meldungen", "Derniers messages", "Ultimi messaggi", "Ostatnie komunikaty", "Últimos mensajes", "Poslední hlášení", "Seneste meddelelser", "Senaste meddelanden", "Viimeisimmät ilmoitukset", "Laatste meldingen"],
  "ux.notes.clear": ["Clear", "Leeren", "Vider", "Svuota", "Wyczyść", "Vaciar", "Vymazat", "Ryd", "Rensa", "Tyhjennä", "Wissen"],
  "ux.notes.empty": ["No messages since this page was opened.", "Keine Meldungen, seit diese Seite geöffnet wurde.", "Aucun message depuis l'ouverture de cette page.", "Nessun messaggio dall'apertura di questa pagina.", "Brak komunikatów od otwarcia tej strony.", "No hay mensajes desde que se abrió esta página.", "Od otevření této stránky žádná hlášení.", "Ingen meddelelser, siden denne side blev åbnet.", "Inga meddelanden sedan sidan öppnades.", "Ei ilmoituksia tämän sivun avaamisen jälkeen.", "Geen meldingen sinds deze pagina is geopend."],

  // --- Alarme im Browser (Punkt 32) ---
  "ux.notify.label": ["Notify me about new critical alerts", "Bei neuen kritischen Alarmen benachrichtigen", "M'avertir des nouvelles alarmes critiques", "Avvisami dei nuovi allarmi critici", "Powiadamiaj o nowych alarmach krytycznych", "Avisarme de nuevas alarmas críticas", "Upozornit na nové kritické alarmy", "Giv besked om nye kritiske alarmer", "Meddela mig om nya kritiska larm", "Ilmoita uusista kriittisistä hälytyksistä", "Melden bij nieuwe kritieke alarmen"],
  "ux.notify.hint": [
    "Browser notification and a short sound, even when AV Pilot is in a background tab. Applies to this browser.",
    "Browser-Benachrichtigung und kurzer Ton, auch wenn AV Pilot in einem Tab im Hintergrund liegt. Gilt für diesen Browser.",
    "Notification du navigateur et bref signal sonore, même si AV Pilot est dans un onglet en arrière-plan. Valable pour ce navigateur.",
    "Notifica del browser e breve suono, anche se AV Pilot è in una scheda in secondo piano. Vale per questo browser.",
    "Powiadomienie przeglądarki i krótki dźwięk, także gdy AV Pilot jest na karcie w tle. Dotyczy tej przeglądarki.",
    "Notificación del navegador y un sonido breve, aunque AV Pilot esté en una pestaña en segundo plano. Se aplica a este navegador.",
    "Oznámení prohlížeče a krátký tón, i když je AV Pilot na kartě na pozadí. Platí pro tento prohlížeč.",
    "Browsermeddelelse og en kort lyd, også når AV Pilot ligger i en fane i baggrunden. Gælder for denne browser.",
    "Webbläsaravisering och en kort ton, även när AV Pilot ligger i en flik i bakgrunden. Gäller för den här webbläsaren.",
    "Selaimen ilmoitus ja lyhyt ääni, vaikka AV Pilot olisi taustalla olevassa välilehdessä. Koskee tätä selainta.",
    "Browsermelding en een kort geluid, ook als AV Pilot in een tabblad op de achtergrond staat. Geldt voor deze browser.",
  ],
  "ux.notify.denied": [
    "The browser blocks notifications for this page. Allow them in the site settings of the browser; the sound still works.",
    "Der Browser blockiert Benachrichtigungen für diese Seite. Bitte in den Website-Einstellungen des Browsers erlauben; der Ton funktioniert trotzdem.",
    "Le navigateur bloque les notifications pour cette page. Autorisez-les dans les paramètres du site ; le signal sonore fonctionne quand même.",
    "Il browser blocca le notifiche per questa pagina. Consentile nelle impostazioni del sito; il suono funziona comunque.",
    "Przeglądarka blokuje powiadomienia dla tej strony. Zezwól na nie w ustawieniach witryny; dźwięk działa mimo to.",
    "El navegador bloquea las notificaciones de esta página. Permítalas en la configuración del sitio; el sonido funciona igualmente.",
    "Prohlížeč pro tuto stránku blokuje oznámení. Povolte je v nastavení webu; tón funguje i tak.",
    "Browseren blokerer meddelelser for denne side. Tillad dem i browserens webstedsindstillinger; lyden virker alligevel.",
    "Webbläsaren blockerar aviseringar för den här sidan. Tillåt dem i webbplatsinställningarna; tonen fungerar ändå.",
    "Selain estää tämän sivun ilmoitukset. Salli ne selaimen sivustoasetuksissa; ääni toimii silti.",
    "De browser blokkeert meldingen voor deze pagina. Sta ze toe in de site-instellingen; het geluid werkt toch.",
  ],

  // --- Terminal: Ende oder Fehlschlag (Punkt 37) ---
  "ux.term.ended.title": ["Connection ended.", "Verbindung beendet.", "Connexion terminée.", "Connessione terminata.", "Połączenie zakończone.", "Conexión finalizada.", "Spojení ukončeno.", "Forbindelsen er afsluttet.", "Anslutningen avslutades.", "Yhteys päättyi.", "Verbinding beëindigd."],
  "ux.term.failed.title": ["Connection not possible.", "Verbindung nicht möglich.", "Connexion impossible.", "Connessione non possibile.", "Połączenie niemożliwe.", "Conexión no posible.", "Spojení není možné.", "Forbindelse ikke mulig.", "Anslutning inte möjlig.", "Yhteys ei onnistu.", "Verbinding niet mogelijk."],
  "ux.term.reconnect": ["Connect again", "Erneut verbinden", "Reconnecter", "Riconnetti", "Połącz ponownie", "Volver a conectar", "Připojit znovu", "Forbind igen", "Anslut igen", "Yhdistä uudelleen", "Opnieuw verbinden"],
  "ux.term.edit": ["Edit connection", "Verbindung bearbeiten", "Modifier la connexion", "Modifica connessione", "Edytuj połączenie", "Editar conexión", "Upravit spojení", "Rediger forbindelse", "Redigera anslutning", "Muokkaa yhteyttä", "Verbinding bewerken"],
  "ux.term.hint.refused": [
    "The device refuses port {port}. Is the service running there, and is the port right?",
    "Das Gerät lehnt Port {port} ab. Läuft der Dienst dort, und stimmt der Port?",
    "L'appareil refuse le port {port}. Le service y est-il actif, et le port est-il correct ?",
    "Il dispositivo rifiuta la porta {port}. Il servizio è attivo e la porta è corretta?",
    "Urządzenie odrzuca port {port}. Czy usługa tam działa i czy port jest poprawny?",
    "El dispositivo rechaza el puerto {port}. ¿Está activo el servicio y es correcto el puerto?",
    "Zařízení odmítá port {port}. Běží tam služba a je port správný?",
    "Enheden afviser port {port}. Kører tjenesten der, og er porten rigtig?",
    "Enheten avvisar port {port}. Körs tjänsten där, och stämmer porten?",
    "Laite hylkää portin {port}. Onko palvelu käynnissä ja portti oikea?",
    "Het apparaat weigert poort {port}. Draait de dienst daar, en klopt de poort?",
  ],
  "ux.term.hint.timeout": [
    "No answer from {host}. Is the device switched on and reachable in the network? Is the interface right?",
    "Keine Antwort von {host}. Ist das Gerät eingeschaltet und im Netz erreichbar? Stimmt die Schnittstelle?",
    "Pas de réponse de {host}. L'appareil est-il allumé et joignable sur le réseau ? L'interface est-elle correcte ?",
    "Nessuna risposta da {host}. Il dispositivo è acceso e raggiungibile in rete? L'interfaccia è corretta?",
    "Brak odpowiedzi od {host}. Czy urządzenie jest włączone i osiągalne w sieci? Czy interfejs jest poprawny?",
    "Sin respuesta de {host}. ¿Está encendido el dispositivo y accesible en la red? ¿Es correcta la interfaz?",
    "Žádná odpověď od {host}. Je zařízení zapnuté a v síti dostupné? Je rozhraní správné?",
    "Intet svar fra {host}. Er enheden tændt og tilgængelig på netværket? Er grænsefladen rigtig?",
    "Inget svar från {host}. Är enheten påslagen och nåbar i nätverket? Stämmer gränssnittet?",
    "Ei vastausta kohteesta {host}. Onko laite päällä ja tavoitettavissa verkossa? Onko liitäntä oikea?",
    "Geen antwoord van {host}. Staat het apparaat aan en is het bereikbaar in het netwerk? Klopt de interface?",
  ],
  "ux.term.hint.route": [
    "No route to {host}. Please check address, interface and network.",
    "Kein Weg zu {host}. Bitte Adresse, Schnittstelle und Netz prüfen.",
    "Aucune route vers {host}. Vérifiez l'adresse, l'interface et le réseau.",
    "Nessun percorso verso {host}. Controllare indirizzo, interfaccia e rete.",
    "Brak trasy do {host}. Sprawdź adres, interfejs i sieć.",
    "No hay ruta hacia {host}. Compruebe la dirección, la interfaz y la red.",
    "Žádná cesta k {host}. Zkontrolujte adresu, rozhraní a síť.",
    "Ingen rute til {host}. Kontrollér adresse, grænseflade og netværk.",
    "Ingen väg till {host}. Kontrollera adress, gränssnitt och nätverk.",
    "Ei reittiä kohteeseen {host}. Tarkista osoite, liitäntä ja verkko.",
    "Geen route naar {host}. Controleer adres, interface en netwerk.",
  ],
  "ux.term.hint.dns": [
    "The name {host} was not found. Please check the spelling or DNS.",
    "Der Name {host} wurde nicht gefunden. Bitte Schreibweise oder DNS prüfen.",
    "Le nom {host} est introuvable. Vérifiez l'orthographe ou le DNS.",
    "Il nome {host} non è stato trovato. Controllare l'ortografia o il DNS.",
    "Nie znaleziono nazwy {host}. Sprawdź pisownię lub DNS.",
    "No se encontró el nombre {host}. Compruebe la ortografía o el DNS.",
    "Název {host} nebyl nalezen. Zkontrolujte zápis nebo DNS.",
    "Navnet {host} blev ikke fundet. Kontrollér stavemåden eller DNS.",
    "Namnet {host} hittades inte. Kontrollera stavningen eller DNS.",
    "Nimeä {host} ei löytynyt. Tarkista kirjoitusasu tai DNS.",
    "De naam {host} is niet gevonden. Controleer de spelling of DNS.",
  ],
  "ux.term.hint.auth": [
    "Sign-in refused. Please check user name, password or key of the connection.",
    "Anmeldung abgelehnt. Bitte Benutzername, Passwort oder Schlüssel der Verbindung prüfen.",
    "Connexion refusée. Vérifiez le nom d'utilisateur, le mot de passe ou la clé de la connexion.",
    "Accesso rifiutato. Controllare nome utente, password o chiave della connessione.",
    "Logowanie odrzucone. Sprawdź nazwę użytkownika, hasło lub klucz połączenia.",
    "Inicio de sesión rechazado. Compruebe el usuario, la contraseña o la clave de la conexión.",
    "Přihlášení odmítnuto. Zkontrolujte uživatelské jméno, heslo nebo klíč spojení.",
    "Login afvist. Kontrollér forbindelsens brugernavn, adgangskode eller nøgle.",
    "Inloggningen avvisades. Kontrollera anslutningens användarnamn, lösenord eller nyckel.",
    "Kirjautuminen hylättiin. Tarkista yhteyden käyttäjänimi, salasana tai avain.",
    "Aanmelding geweigerd. Controleer gebruikersnaam, wachtwoord of sleutel van de verbinding.",
  ],
  "ux.term.hint.hostkey": [
    "The host key of the device does not match the stored one. Make sure it is the right device before removing the old key.",
    "Der Hostschlüssel des Geräts passt nicht zum gespeicherten. Prüfen Sie, ob es das richtige Gerät ist, bevor Sie den alten Schlüssel entfernen.",
    "La clé d'hôte de l'appareil ne correspond pas à celle enregistrée. Vérifiez qu'il s'agit du bon appareil avant de supprimer l'ancienne clé.",
    "La chiave host del dispositivo non corrisponde a quella salvata. Verificare che sia il dispositivo giusto prima di rimuovere la vecchia chiave.",
    "Klucz hosta urządzenia nie zgadza się z zapisanym. Upewnij się, że to właściwe urządzenie, zanim usuniesz stary klucz.",
    "La clave de host del dispositivo no coincide con la guardada. Compruebe que es el dispositivo correcto antes de quitar la clave antigua.",
    "Klíč hostitele zařízení neodpovídá uloženému. Než starý klíč odstraníte, ověřte, že jde o správné zařízení.",
    "Enhedens værtsnøgle passer ikke til den gemte. Kontrollér, at det er den rigtige enhed, før du fjerner den gamle nøgle.",
    "Enhetens värdnyckel stämmer inte med den sparade. Kontrollera att det är rätt enhet innan du tar bort den gamla nyckeln.",
    "Laitteen isäntäavain ei vastaa tallennettua. Varmista, että laite on oikea, ennen kuin poistat vanhan avaimen.",
    "De hostsleutel van het apparaat komt niet overeen met de opgeslagen sleutel. Controleer of het het juiste apparaat is voordat u de oude sleutel verwijdert.",
  ],

  // --- Sitzung (Punkt 38) und Wartezeit (Punkt 54) ---
  "ux.session.soon": [
    "Your sign-in ends at {time}. Please save your entries and sign in again afterwards.",
    "Ihre Anmeldung endet um {time}. Bitte speichern Sie Ihre Eingaben und melden Sie sich danach neu an.",
    "Votre session se termine à {time}. Enregistrez vos saisies puis reconnectez-vous.",
    "L'accesso termina alle {time}. Salvare i dati inseriti e poi accedere di nuovo.",
    "Sesja kończy się o {time}. Zapisz wprowadzone dane, a potem zaloguj się ponownie.",
    "Su sesión termina a las {time}. Guarde sus datos y vuelva a iniciar sesión después.",
    "Vaše přihlášení končí v {time}. Uložte zadané údaje a poté se přihlaste znovu.",
    "Dit login slutter kl. {time}. Gem dine indtastninger, og log derefter ind igen.",
    "Din inloggning upphör kl. {time}. Spara dina inmatningar och logga sedan in igen.",
    "Kirjautumisesi päättyy klo {time}. Tallenna syöttämäsi tiedot ja kirjaudu sen jälkeen uudelleen.",
    "Uw aanmelding eindigt om {time}. Sla uw invoer op en meld u daarna opnieuw aan.",
  ],
  "ux.busy": ["Please wait …", "Bitte warten …", "Veuillez patienter …", "Attendere …", "Proszę czekać …", "Espere …", "Čekejte prosím …", "Vent venligst …", "Vänta …", "Odota …", "Even geduld …"],

  // --- Anmeldung (Punkt 55): Der Server unterscheidet aus Sicherheitsgründen nicht,
  // ob der Name oder das Passwort falsch war; der Text sagt das jetzt auch. ---
  "login.err.invalid_credentials": ["User name or password is wrong", "Benutzername oder Passwort falsch", "Nom d'utilisateur ou mot de passe incorrect", "Nome utente o password errati", "Błędna nazwa użytkownika lub hasło", "Usuario o contraseña incorrectos", "Nesprávné uživatelské jméno nebo heslo", "Forkert brugernavn eller adgangskode", "Fel användarnamn eller lösenord", "Väärä käyttäjänimi tai salasana", "Gebruikersnaam of wachtwoord onjuist"],

  // --- Zustand auf einen Blick (Punkte 30, 31, 41, 44) ---
  "ux.top.status": ["Status display: state of all devices on one page (new tab)", "Statusanzeige: Zustand aller Geräte auf einer Seite (neuer Tab)", "Affichage d'état : état de tous les appareils sur une page (nouvel onglet)", "Display di stato: stato di tutti i dispositivi in una pagina (nuova scheda)", "Ekran stanu: stan wszystkich urządzeń na jednej stronie (nowa karta)", "Pantalla de estado: estado de todos los dispositivos en una página (pestaña nueva)", "Stavový displej: stav všech zařízení na jedné stránce (nová karta)", "Statusvisning: alle enheders tilstand på én side (ny fane)", "Statusvisning: alla enheters tillstånd på en sida (ny flik)", "Tilanäyttö: kaikkien laitteiden tila yhdellä sivulla (uusi välilehti)", "Statusweergave: toestand van alle apparaten op één pagina (nieuw tabblad)"],
  "ux.tree.roll": ["{bad} of {n} with a problem", "{bad} von {n} gestört", "{bad} sur {n} en défaut", "{bad} su {n} con problemi", "{bad} z {n} z problemem", "{bad} de {n} con problemas", "{bad} z {n} s poruchou", "{bad} af {n} med fejl", "{bad} av {n} med fel", "{bad}/{n} häiriössä", "{bad} van {n} met storing"],
  "ux.tree.first": ["Show devices with problems first", "Geräte mit Störung zuerst anzeigen", "Afficher d'abord les appareils en défaut", "Mostra prima i dispositivi con problemi", "Pokazuj najpierw urządzenia z problemem", "Mostrar primero los dispositivos con problemas", "Zobrazit nejprve zařízení s poruchou", "Vis enheder med fejl først", "Visa enheter med fel först", "Näytä häiriössä olevat laitteet ensin", "Apparaten met storing eerst tonen"],
  "ux.tree.only": ["Show only devices with problems", "Nur Geräte mit Störung anzeigen", "Afficher uniquement les appareils en défaut", "Mostra solo i dispositivi con problemi", "Pokazuj tylko urządzenia z problemem", "Mostrar solo los dispositivos con problemas", "Zobrazit jen zařízení s poruchou", "Vis kun enheder med fejl", "Visa bara enheter med fel", "Näytä vain häiriössä olevat laitteet", "Alleen apparaten met storing tonen"],
  "ux.tree.noproblems": ["No problems. All devices are reachable and have no open alert.", "Keine Störungen. Alle Geräte sind erreichbar und ohne offenen Alarm.", "Aucun défaut. Tous les appareils sont joignables et sans alarme ouverte.", "Nessun problema. Tutti i dispositivi sono raggiungibili e senza allarmi aperti.", "Brak problemów. Wszystkie urządzenia są osiągalne i bez otwartych alarmów.", "Sin problemas. Todos los dispositivos son accesibles y no tienen alarmas abiertas.", "Žádné poruchy. Všechna zařízení jsou dostupná a bez otevřeného alarmu.", "Ingen fejl. Alle enheder kan nås og har ingen åben alarm.", "Inga fel. Alla enheter är nåbara och utan öppet larm.", "Ei häiriöitä. Kaikki laitteet ovat tavoitettavissa eikä avoimia hälytyksiä ole.", "Geen storingen. Alle apparaten zijn bereikbaar en zonder open alarm."],
  "ux.empty.discover": ["Search for devices in the network", "Geräte im Netz suchen", "Rechercher des appareils sur le réseau", "Cerca dispositivi in rete", "Szukaj urządzeń w sieci", "Buscar dispositivos en la red", "Hledat zařízení v síti", "Søg efter enheder på netværket", "Sök efter enheter i nätverket", "Etsi laitteita verkosta", "Apparaten in het netwerk zoeken"],
  "ux.ov.state.crit": ["Fault. Devices affected: {n}", "Störung. Betroffene Geräte: {n}", "Défaut. Appareils concernés : {n}", "Guasto. Dispositivi interessati: {n}", "Awaria. Dotyczy urządzeń: {n}", "Fallo. Dispositivos afectados: {n}", "Porucha. Dotčená zařízení: {n}", "Fejl. Berørte enheder: {n}", "Fel. Berörda enheter: {n}", "Häiriö. Laitteita: {n}", "Storing. Getroffen apparaten: {n}"],
  "ux.ov.state.warn": ["Warning. Devices affected: {n}", "Warnung. Betroffene Geräte: {n}", "Avertissement. Appareils concernés : {n}", "Avviso. Dispositivi interessati: {n}", "Ostrzeżenie. Dotyczy urządzeń: {n}", "Advertencia. Dispositivos afectados: {n}", "Varování. Dotčená zařízení: {n}", "Advarsel. Berørte enheder: {n}", "Varning. Berörda enheter: {n}", "Varoitus. Laitteita: {n}", "Waarschuwing. Getroffen apparaten: {n}"],
  "ux.ov.state.ok": ["All devices are fine", "Alle Geräte in Ordnung", "Tous les appareils fonctionnent", "Tutti i dispositivi sono a posto", "Wszystkie urządzenia w porządku", "Todos los dispositivos están bien", "Všechna zařízení v pořádku", "Alle enheder er i orden", "Alla enheter fungerar", "Kaikki laitteet kunnossa", "Alle apparaten in orde"],
  "ux.ov.state.none": ["No devices recorded yet", "Noch keine Geräte erfasst", "Aucun appareil enregistré", "Nessun dispositivo registrato", "Brak zarejestrowanych urządzeń", "Aún no hay dispositivos registrados", "Zatím žádná zařízení", "Ingen enheder registreret endnu", "Inga enheter registrerade ännu", "Laitteita ei ole vielä lisätty", "Nog geen apparaten vastgelegd"],
  "ux.ov.crit": ["Critical alerts (open)", "Kritische Alarme (offen)", "Alarmes critiques (ouvertes)", "Allarmi critici (aperti)", "Alarmy krytyczne (otwarte)", "Alarmas críticas (abiertas)", "Kritické alarmy (otevřené)", "Kritiske alarmer (åbne)", "Kritiska larm (öppna)", "Kriittiset hälytykset (avoimet)", "Kritieke alarmen (open)"],
  "ux.ov.warn": ["Warnings (open)", "Warnungen (offen)", "Avertissements (ouverts)", "Avvisi (aperti)", "Ostrzeżenia (otwarte)", "Advertencias (abiertas)", "Varování (otevřená)", "Advarsler (åbne)", "Varningar (öppna)", "Varoitukset (avoimet)", "Waarschuwingen (open)"],
  "ux.ov.problems": ["Devices with problems ({n})", "Geräte mit Störung ({n})", "Appareils en défaut ({n})", "Dispositivi con problemi ({n})", "Urządzenia z problemem ({n})", "Dispositivos con problemas ({n})", "Zařízení s poruchou ({n})", "Enheder med fejl ({n})", "Enheter med fel ({n})", "Häiriössä olevat laitteet ({n})", "Apparaten met storing ({n})"],
  "ux.ov.more": ["and {n} more", "und {n} weitere", "et {n} de plus", "e altri {n}", "i jeszcze {n}", "y {n} más", "a dalších {n}", "og {n} flere", "och {n} till", "ja {n} muuta", "en nog {n}"],
  "ux.ov.open.status": ["Open status display", "Statusanzeige öffnen", "Ouvrir l'affichage d'état", "Apri display di stato", "Otwórz ekran stanu", "Abrir pantalla de estado", "Otevřít stavový displej", "Åbn statusvisning", "Öppna statusvisning", "Avaa tilanäyttö", "Statusweergave openen"],
  "ux.ov.open.alerts": ["Alert list", "Alarmliste", "Liste des alarmes", "Elenco allarmi", "Lista alarmów", "Lista de alarmas", "Seznam alarmů", "Alarmliste", "Larmlista", "Hälytysluettelo", "Alarmlijst"],
  "ux.ov.open.devices": ["Devices & monitoring", "Geräte & Überwachung", "Appareils & surveillance", "Dispositivi e monitoraggio", "Urządzenia i monitorowanie", "Dispositivos y supervisión", "Zařízení a monitorování", "Enheder og overvågning", "Enheter och övervakning", "Laitteet ja valvonta", "Apparaten & bewaking"],
  "ux.ov.recent": ["Recently used connections", "Zuletzt benutzte Verbindungen", "Connexions récemment utilisées", "Connessioni usate di recente", "Ostatnio używane połączenia", "Conexiones usadas recientemente", "Naposledy použitá spojení", "Senest brugte forbindelser", "Senast använda anslutningar", "Viimeksi käytetyt yhteydet", "Onlangs gebruikte verbindingen"],

  // --- Alarmliste (Punkt 36) ---
  "ux.alert.filter": ["Filter alerts …", "Alarme filtern …", "Filtrer les alarmes …", "Filtra allarmi …", "Filtruj alarmy …", "Filtrar alarmas …", "Filtrovat alarmy …", "Filtrér alarmer …", "Filtrera larm …", "Suodata hälytyksiä …", "Alarmen filteren …"],
  "ux.alert.sev": ["Severity", "Schwere", "Gravité", "Gravità", "Waga", "Gravedad", "Závažnost", "Alvorlighed", "Allvarlighet", "Vakavuus", "Ernst"],
  "ux.alert.sev.all": ["All severities", "Alle Schweregrade", "Toutes les gravités", "Tutte le gravità", "Wszystkie wagi", "Todas las gravedades", "Všechny závažnosti", "Alle alvorligheder", "Alla allvarlighetsgrader", "Kaikki vakavuudet", "Alle ernstniveaus"],
  "ux.alert.sev.crit": ["Critical only", "Nur kritisch", "Critiques uniquement", "Solo critici", "Tylko krytyczne", "Solo críticas", "Jen kritické", "Kun kritiske", "Bara kritiska", "Vain kriittiset", "Alleen kritiek"],
  "ux.alert.sev.warn": ["Warnings only", "Nur Warnungen", "Avertissements uniquement", "Solo avvisi", "Tylko ostrzeżenia", "Solo advertencias", "Jen varování", "Kun advarsler", "Bara varningar", "Vain varoitukset", "Alleen waarschuwingen"],
  "ux.alert.nomatch": ["No alert matches the filter.", "Kein Alarm passt zum Filter.", "Aucune alarme ne correspond au filtre.", "Nessun allarme corrisponde al filtro.", "Żaden alarm nie pasuje do filtra.", "Ninguna alarma coincide con el filtro.", "Filtru neodpovídá žádný alarm.", "Ingen alarm passer til filteret.", "Inget larm matchar filtret.", "Mikään hälytys ei vastaa suodatinta.", "Geen alarm komt overeen met het filter."],
  "ux.alert.note": ["Note for acknowledging (optional)", "Vermerk zum Quittieren (optional)", "Note d'acquittement (facultatif)", "Nota per la conferma (facoltativa)", "Notatka do potwierdzenia (opcjonalnie)", "Nota al confirmar (opcional)", "Poznámka k potvrzení (volitelné)", "Note til kvittering (valgfri)", "Anteckning vid kvittering (valfri)", "Huomautus kuittaukseen (valinnainen)", "Notitie bij bevestigen (optioneel)"],
  "ux.alert.note.title": [
    "Stored with the alert when you acknowledge it, for example who takes care of it (up to 200 characters)",
    "Wird beim Quittieren am Alarm gespeichert, z. B. wer sich kümmert (höchstens 200 Zeichen)",
    "Enregistrée avec l'alarme à l'acquittement, par exemple qui s'en occupe (200 caractères au plus)",
    "Salvata con l'allarme alla conferma, ad esempio chi se ne occupa (massimo 200 caratteri)",
    "Zapisywana przy alarmie podczas potwierdzania, np. kto się tym zajmuje (do 200 znaków)",
    "Se guarda con la alarma al confirmarla, por ejemplo quién se ocupa (máximo 200 caracteres)",
    "Uloží se k alarmu při potvrzení, např. kdo se o něj stará (nejvýše 200 znaků)",
    "Gemmes med alarmen ved kvittering, f.eks. hvem der tager sig af den (højst 200 tegn)",
    "Sparas med larmet vid kvittering, t.ex. vem som tar hand om det (högst 200 tecken)",
    "Tallennetaan hälytykseen kuitattaessa, esim. kuka hoitaa asian (enintään 200 merkkiä)",
    "Wordt bij het bevestigen bij het alarm opgeslagen, bijv. wie het oppakt (maximaal 200 tekens)",
  ],
  "ux.alert.ackall": ["Acknowledge all shown ({n})", "Alle sichtbaren quittieren ({n})", "Acquitter toutes les alarmes affichées ({n})", "Conferma tutti i visibili ({n})", "Potwierdź wszystkie widoczne ({n})", "Confirmar todas las visibles ({n})", "Potvrdit všechny zobrazené ({n})", "Kvittér alle viste ({n})", "Kvittera alla visade ({n})", "Kuittaa kaikki näkyvät ({n})", "Alle getoonde bevestigen ({n})"],
  "ux.alert.ackall.title": ["Acknowledge all shown alerts that are not acknowledged yet", "Alle angezeigten, noch nicht quittierten Alarme quittieren", "Acquitter toutes les alarmes affichées non encore acquittées", "Conferma tutti gli allarmi visualizzati non ancora confermati", "Potwierdź wszystkie wyświetlone, jeszcze niepotwierdzone alarmy", "Confirmar todas las alarmas mostradas aún sin confirmar", "Potvrdit všechny zobrazené, dosud nepotvrzené alarmy", "Kvittér alle viste alarmer, der endnu ikke er kvitteret", "Kvittera alla visade larm som ännu inte är kvitterade", "Kuittaa kaikki näkyvät, vielä kuittaamattomat hälytykset", "Alle getoonde, nog niet bevestigde alarmen bevestigen"],
  "ux.alert.ackall.confirm": ["Acknowledge {n} alerts?", "{n} Alarme quittieren?", "Acquitter {n} alarmes ?", "Confermare {n} allarmi?", "Potwierdzić alarmy: {n}?", "¿Confirmar {n} alarmas?", "Potvrdit alarmy: {n}?", "Kvittér {n} alarmer?", "Kvittera {n} larm?", "Kuitataanko {n} hälytystä?", "{n} alarmen bevestigen?"],
  "ux.alert.ackall.done": ["{n} alerts acknowledged", "{n} Alarme quittiert", "{n} alarmes acquittées", "{n} allarmi confermati", "Potwierdzone alarmy: {n}", "{n} alarmas confirmadas", "Potvrzené alarmy: {n}", "{n} alarmer kvitteret", "{n} larm kvitterade", "{n} hälytystä kuitattu", "{n} alarmen bevestigd"],
  "ux.alert.ackall.partial": ["{ok} of {n} alerts acknowledged, the rest failed", "{ok} von {n} Alarmen quittiert, der Rest ist fehlgeschlagen", "{ok} alarmes sur {n} acquittées, les autres ont échoué", "{ok} di {n} allarmi confermati, gli altri non riusciti", "Potwierdzono {ok} z {n} alarmów, reszta nie powiodła się", "{ok} de {n} alarmas confirmadas, el resto falló", "Potvrzeno {ok} z {n} alarmů, zbytek selhal", "{ok} af {n} alarmer kvitteret, resten mislykkedes", "{ok} av {n} larm kvitterade, resten misslyckades", "{ok}/{n} hälytystä kuitattu, loput epäonnistuivat", "{ok} van {n} alarmen bevestigd, de rest is mislukt"],
};

(function () {
  for (const [key, row] of Object.entries(UX_STRINGS)) {
    UX_LANGS.forEach((lang, i) => {
      if (I18N_STRINGS[lang] && row[i]) I18N_STRINGS[lang][key] = row[i];
    });
  }
})();

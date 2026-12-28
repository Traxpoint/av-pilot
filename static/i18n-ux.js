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
};

(function () {
  for (const [key, row] of Object.entries(UX_STRINGS)) {
    UX_LANGS.forEach((lang, i) => {
      if (I18N_STRINGS[lang] && row[i]) I18N_STRINGS[lang][key] = row[i];
    });
  }
})();

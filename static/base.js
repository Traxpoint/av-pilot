// Basis-Pfad der Oberfläche hinter einem Reverse-Proxy, z. B. /apps/av-pilot auf dem
// NETGEAR Align Controller. Der Server trägt ihn in <meta name="avp-base"> ein
// (BASE_PATH, unter AppHub /apps/<APP_NAME>); leer = Oberfläche liegt unter „/“.
// Muss vor allen anderen Skripten geladen werden.
const AVP_BASE = ((document.querySelector('meta[name="avp-base"]') || {}).content || "").replace(/\/+$/, "");

// Absoluten App-Pfad ("/api/…", "/ws/…") unter den Basis-Pfad legen; alles andere
// (relative Pfade, http(s)://, blob:, data:) bleibt unverändert.
function u(p) {
  if (!AVP_BASE || typeof p !== "string" || !p.startsWith("/") || p.startsWith("//")) return p;
  if (p === AVP_BASE || p.startsWith(AVP_BASE + "/")) return p;
  return AVP_BASE + p;
}

if (AVP_BASE) {
  // fetch("/api/…") überall automatisch unter den Basis-Pfad legen
  const origFetch = window.fetch.bind(window);
  window.fetch = (input, init) => origFetch(typeof input === "string" ? u(input) : input, init);
  // Links im HTML mit absolutem Pfad (z. B. SSO-Anmeldung) anpassen
  document.addEventListener("DOMContentLoaded", () => {
    document.querySelectorAll('a[href^="/"]').forEach((a) => a.setAttribute("href", u(a.getAttribute("href"))));
  });
}

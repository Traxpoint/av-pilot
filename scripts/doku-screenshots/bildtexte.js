// Bildtexte (Schaubilder, Demo-Eingaben) für die Sprachen it/pl/es/cs/da/sv/fi/nl; de/en/fr stehen in den Skripten.
// bt(lang, bereich, V) → Objekt oder undefined; {V} wird durch die Versionsnummer ersetzt.
const DATA = require('./bildtexte.json');
function bt(lang, part, V) {
  const o = DATA[lang] && DATA[lang][part];
  if (!o) return undefined;
  return JSON.parse(JSON.stringify(o).split('{V}').join(V || ''));
}
module.exports = { bt };

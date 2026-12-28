#!/usr/bin/env python3
"""Fehlermeldungen des Servers für die Oberfläche übersetzbar machen (seit v1.90).

Der Server meldet Fehler auf Deutsch (so stehen sie auch im App-Log). Dieses Skript
sammelt alle Meldungstexte aus src/ (ApiError, Err, anyhow!, bail!, ok_or, context,
"error"-Felder) und erzeugt static/srvmsg.js: je Meldung ein Muster (Platzhalter wie {}
oder {host} werden zu Lücken) und die Übersetzung aus server-messages.<lang>.json.
Die Oberfläche (srvText in app.js) übersetzt damit jede Server-Meldung in alle elf Sprachen
(de ist das Original); fehlt ein Eintrag in einer Sprachdatei, gilt Englisch.

  python3 scripts/i18n/server-messages.py           # static/srvmsg.js neu schreiben
  python3 scripts/i18n/server-messages.py --check   # Fehler, wenn Meldungen ohne Übersetzung sind
"""
import glob, json, os, re, sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
HERE = os.path.dirname(os.path.abspath(__file__))
PAT = re.compile(
    r'(ApiError::(?:bad_request|not_found|forbidden)\(\s*(?:format!\(\s*)?|Err\(\s*(?:format!\(\s*)?|anyhow!\(\s*|bail!\(\s*|'
    r'ok_or\(\s*|ok_or_else\(\|\|\s*(?:format!\(\s*)?|"(?:error|message|msg|detail)":\s*(?:format!\(\s*)?|context\(\s*|with_context\(\|\|\s*(?:format!\(\s*)?)'
    r'"((?:[^"\\]|\\.)*)"', re.S)
GERMAN = re.compile(r'[äöüÄÖÜß]|\b(nicht|der|die|das|ist|fehlt|Ungültig|kein|keine|zu|und|oder|für|mit|Gerät|bei|ein|eine|nur|Datei|Verbindung|Schlüssel)\b')


def norm(s):
    return re.sub(r'\\\n\s*', '', s).replace('\\"', '"').replace('\\n', '\n')


def collect():
    found = set()
    for f in sorted(glob.glob(os.path.join(ROOT, 'src', '**', '*.rs'), recursive=True)):
        src = open(f, encoding='utf-8').read()
        cut = src.find('#[cfg(test)]')
        if cut > 0:
            src = src[:cut]
        for m in PAT.finditer(src):
            txt = norm(m.group(2))
            if re.search(r'[A-Za-zÄÖÜäöüß]{3}', txt) and not re.fullmatch(r'[a-z_]+', txt) and GERMAN.search(txt):
                found.add(txt)
    return found


def tokens(fmt):
    """Rust-Formatstring -> Liste aus ('lit', text) und ('ph', name)."""
    out, i = [], 0
    while i < len(fmt):
        if fmt.startswith('{{', i):
            out.append(('lit', '{')); i += 2
        elif fmt.startswith('}}', i):
            out.append(('lit', '}')); i += 2
        elif fmt[i] == '{':
            j = fmt.index('}', i)
            name = fmt[i + 1:j].split(':')[0]
            out.append(('ph', name)); i = j + 1
        else:
            out.append(('lit', fmt[i])); i += 1
    return out


def to_entry(de, tr):
    td = tokens(de)
    names = [n for k, n in td if k == 'ph']
    rx = '^' + ''.join(re.escape(v) if k == 'lit' else '([\\s\\S]+?)' for k, v in td) + '$'
    # Übersetzung: Platzhalter nach Name zuordnen, gleichnamige ({}) der Reihe nach
    used = {}
    tpl = ''
    for k, v in tokens(tr):
        if k == 'lit':
            tpl += v.replace('$', '$$')
            continue
        idxs = [i for i, n in enumerate(names) if n == v]
        if not idxs:
            raise SystemExit(f'Platzhalter {{{v}}} fehlt im Original: {de!r}')
        c = used.get(v, 0)
        tpl += '${' + str(idxs[min(c, len(idxs) - 1)] + 1) + '}'
        used[v] = c + 1
    return rx, tpl, len(names)


SRV_TEXT_JS = r"""
let SRV_MSG_RX = null;
// Meldung des Servers (deutsch) in die Sprache der Oberfläche übersetzen. Unbekannte
// Texte bleiben unverändert; eingesetzte Teile (z. B. Fehlertexte darunter) werden
// ebenfalls übersetzt, und "Text: Grund" wird in beiden Teilen versucht.
function srvText(msg, depth = 0) {
  const m = String(msg == null ? "" : msg);
  const lang = typeof LANG === "string" ? LANG : "en";
  if (lang === "de" || !m || depth > 4) return m;
  const pick = (e) => (e && (e[lang] ?? e.en));
  const ex = pick(SRV_MSG_EXACT[m.trim()]);
  if (ex !== undefined) return ex;
  if (!SRV_MSG_RX) SRV_MSG_RX = SRV_MSG_PATTERNS.map(([rx, tr]) => [new RegExp(rx), tr]);
  for (const [rx, tr] of SRV_MSG_RX) {
    const hit = rx.exec(m.trim());
    if (!hit) continue;
    const tpl = pick(tr);
    if (tpl === undefined) continue;
    return tpl.replace(/\$\$|\$\{(\d+)\}/g, (all, n) => (all === "$$" ? "$" : srvText(hit[Number(n)] ?? "", depth + 1)));
  }
  const cut = m.indexOf(": ");
  if (cut > 0) {
    const a = m.slice(0, cut), b = m.slice(cut + 2);
    const ta = srvText(a, depth + 1), tb = srvText(b, depth + 1);
    if (ta !== a || tb !== b) return ta + ": " + tb;
  }
  return m;
}

// Statuszeilen des Servers im Terminal ("\r\n\x1b[1;31mVerbindung fehlgeschlagen: …\x1b[0m\r\n")
// übersetzen; alle anderen Daten gehen unverändert durch.
const SRV_TERM_RX = /^(\r?\n?)(\x1b\[[0-9;]*m)(\[?)([^\x1b]*?)(\]?)(\x1b\[0m\r?\n?)$/;
function srvTermBytes(buf) {
  const lang = typeof LANG === "string" ? LANG : "en";
  if (lang === "de" || buf.length > 2048 || !(buf[0] === 0x1b || (buf[0] === 0x0d && buf[2] === 0x1b))) return buf;
  let s;
  try { s = new TextDecoder("utf-8", { fatal: true }).decode(buf); } catch (_) { return buf; }
  const m = SRV_TERM_RX.exec(s);
  if (!m) return buf;
  const tr = srvText(m[4]);
  return tr === m[4] ? buf : new TextEncoder().encode(m[1] + m[2] + m[3] + tr + m[5] + m[6]);
}
"""


def main():
    msgs = collect()
    langs = {}
    for f in sorted(glob.glob(os.path.join(HERE, 'server-messages.*.json'))):
        lang = f.rsplit('.', 2)[-2]
        langs[lang] = json.load(open(f, encoding='utf-8'))
    missing = sorted(m for m in msgs if m not in langs.get('en', {}))
    check = '--check' in sys.argv
    # Jede Sprachdatei muss alle Meldungen der englischen enthalten (sonst Englisch als Ersatz)
    gaps = {lang: sorted(set(langs.get('en', {})) - set(t)) for lang, t in langs.items() if lang != 'en'}
    gaps = {k: v for k, v in gaps.items() if v}
    if check and gaps:
        for lang, keys in gaps.items():
            print(f'server-messages.{lang}.json: {len(keys)} Meldungen fehlen, z. B. ' + json.dumps(keys[0], ensure_ascii=False))
        sys.exit(1)
    if check and missing:
        print('Server-Meldungen ohne englische Übersetzung (scripts/i18n/server-messages.en.json):')
        for m in missing:
            print('  ' + json.dumps(m, ensure_ascii=False))
        sys.exit(1)
    exact, pats = {}, []
    for lang, table in langs.items():
        for de, tr in table.items():
            rx, tpl, n = to_entry(de, tr)
            if n == 0:
                exact.setdefault(de, {})[lang] = tpl.replace('$$', '$')
            else:
                pats.append((de, rx, lang, tpl))
    bypat = {}
    for de, rx, lang, tpl in pats:
        bypat.setdefault(rx, {'de': de})[lang] = tpl
    # Längere (spezifischere) Muster zuerst
    plist = sorted(bypat.items(), key=lambda x: -len(x[1]['de']))
    import io
    o = io.StringIO()
    if True:
        o.write('/* AV Pilot – Übersetzungen der Server-Meldungen (erzeugt von scripts/i18n/server-messages.py, nicht von Hand ändern) */\n')
        o.write('"use strict";\n')
        o.write('const SRV_MSG_EXACT = ' + json.dumps(exact, ensure_ascii=False, sort_keys=True, indent=0) + ';\n')
        o.write('const SRV_MSG_PATTERNS = [\n')
        for rx, e in plist:
            tr = {k: v for k, v in e.items() if k != 'de'}
            o.write('  [' + json.dumps(rx, ensure_ascii=False) + ', ' + json.dumps(tr, ensure_ascii=False, sort_keys=True) + '],\n')
        o.write('];\n')
        o.write(SRV_TEXT_JS)
    out = o.getvalue()
    target = os.path.join(ROOT, 'static', 'srvmsg.js')
    if check:
        cur = open(target, encoding='utf-8').read() if os.path.exists(target) else ''
        if cur != out:
            print('static/srvmsg.js ist veraltet: python3 scripts/i18n/server-messages.py ausführen')
            sys.exit(1)
        print(f'ok: {len(msgs)} Server-Meldungen übersetzt, static/srvmsg.js aktuell')
        return
    with open(target, 'w', encoding='utf-8') as f:
        f.write(out)
    print(f'static/srvmsg.js: {len(exact)} feste Texte, {len(plist)} Muster; ohne Übersetzung: {len(missing)}')
    for m in missing:
        print('  fehlt: ' + json.dumps(m, ensure_ascii=False))


main()

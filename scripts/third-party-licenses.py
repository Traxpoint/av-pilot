#!/usr/bin/env python3
"""Erzeugt THIRD-PARTY-LICENSES.txt: Lizenz- und Urheberhinweise aller Komponenten, die in
den ausgelieferten Programmen stecken (Rust-Crates samt gebündelter C-Bibliotheken und die
Skripte in static/vendor).

Aufruf im Repo:  python3 scripts/third-party-licenses.py [--check]
  --check  schreibt nichts; Exit-Code 1, wenn die Datei nicht zu Cargo.lock und static/vendor passt
Braucht nur cargo (lädt die Crates in den lokalen Cargo-Cache) und Python 3.
Nach jeder Änderung an Cargo.lock oder static/vendor neu erzeugen.
"""
import hashlib
import json
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "THIRD-PARTY-LICENSES.txt"
# Ziele der ausgelieferten Programme: Container-Image (musl) und Linux-Pakete (glibc)
TARGETS = ["x86_64-unknown-linux-musl", "x86_64-unknown-linux-gnu"]
FEATURES = "vendored-openssl"
NAMES = re.compile(r"^(licen[sc]e|copying|notice|unlicense|copyright)", re.I)
# gebündelte Fremdquellen innerhalb von Crates: (Crate, Pfad im Crate, Bezeichnung)
BUNDLED = [
    ("openssl-src", "openssl/LICENSE.txt", "OpenSSL"),
    ("libssh2-sys", "libssh2/COPYING", "libssh2"),
    ("aws-lc-sys", "aws-lc/LICENSE", "AWS-LC"),
    ("ring", "third_party/fiat/LICENSE", "fiat-crypto (in ring)"),
]
VENDOR = [
    ("xterm.js 5.5.0 (static/vendor/xterm.min.js, xterm.min.css)", "MIT", "static/vendor/xterm.LICENSE"),
    ("@xterm/addon-fit 0.10.0 (static/vendor/addon-fit.min.js)", "MIT", "static/vendor/addon-fit.LICENSE"),
    ("@xterm/addon-search (static/vendor/addon-search.min.js)", "MIT", "static/vendor/addon-search.LICENSE"),
    ("qrcode-generator 1.4.4 (static/vendor/qrcode.min.js)", "MIT", "static/vendor/qrcode.LICENSE"),
    ("Lucide Icons (static/icons.js)", "ISC", "static/vendor/lucide.LICENSE"),
]


def run(*cmd):
    return subprocess.run(cmd, cwd=ROOT, check=True, capture_output=True, text=True).stdout


def used_ids():
    ids = set()
    for t in TARGETS:
        out = run("cargo", "tree", "--locked", "--features", FEATURES, "--target", t,
                  "-e", "normal,build", "--prefix", "none", "--format", "{p}")
        for line in out.splitlines():
            m = re.match(r"^(\S+) v(\S+)", line.strip())
            if m:
                ids.add((m.group(1), m.group(2)))
    return ids


def lock_hash():
    """Fingerabdruck der Fremd-Crates im Cargo.lock (Name, Version, Prüfsumme) – die eigene
    Versionsnummer zählt nicht, damit ein Versionssprung die Datei nicht veralten lässt."""
    text = (ROOT / "Cargo.lock").read_text()
    items = []
    for block in text.split("[[package]]")[1:]:
        if 'source = "' not in block:
            continue
        g = lambda k: (re.search(rf'^{k} = "([^"]*)"', block, re.M) or [None, ""])[1]
        items.append(f'{g("name")} {g("version")} {g("checksum")}')
    for _, _, path in VENDOR:
        items.append(hashlib.sha256((ROOT / path).read_bytes()).hexdigest())
    return hashlib.sha256("\n".join(sorted(items)).encode()).hexdigest()


def norm(text):
    return "\n".join(l.rstrip() for l in text.replace("\r\n", "\n").strip("\n").split("\n"))


def build():
    meta = json.loads(run("cargo", "metadata", "--locked", "--features", FEATURES, "--format-version", "1"))
    ids = used_ids()
    own = {p["id"] for p in meta["packages"] if p["source"] is None}
    pkgs = sorted((p for p in meta["packages"] if (p["name"], p["version"]) in ids and p["id"] not in own),
                  key=lambda p: (p["name"].lower(), p["version"]))
    texts = {}   # Hash -> Text
    users = {}   # Hash -> [Bezeichnung]
    rows = []
    without = []

    def add(label, text):
        t = norm(text)
        h = hashlib.sha256(t.encode()).hexdigest()[:12]
        texts[h] = t
        users.setdefault(h, []).append(label)

    for p in pkgs:
        d = pathlib.Path(p["manifest_path"]).parent
        lic = p.get("license") or ("siehe " + p["license_file"] if p.get("license_file") else "unbekannt")
        label = f'{p["name"]} {p["version"]}'
        rows.append((label, lic, p.get("repository") or ""))
        files = sorted(f for f in d.iterdir() if f.is_file() and NAMES.match(f.name))
        if p.get("license_file"):
            lf = d / p["license_file"]
            if lf.is_file() and lf not in files:
                files.append(lf)
        if not files:
            authors = ", ".join(p.get("authors") or []) or "siehe Projektseite"
            without.append((label, lic, authors, p.get("repository") or ""))
        for f in files:
            add(f"{label} ({f.name})", f.read_text(errors="replace"))
        for crate, rel, name in BUNDLED:
            if p["name"] == crate and (d / rel).is_file():
                add(f"{name}, gebündelt in {label} ({rel})", (d / rel).read_text(errors="replace"))
    for label, lic, path in VENDOR:
        rows.append((label, lic, ""))
        add(label, (ROOT / path).read_text())

    lock = lock_hash()
    o = []
    o.append("AV Pilot – Lizenz- und Urheberhinweise der enthaltenen Fremdkomponenten")
    o.append("AV Pilot – licence and copyright notices of the third-party components it contains")
    o.append("")
    o.append("AV Pilot selbst steht unter der GPL-3.0-or-later (Datei LICENSE), Quelltext:")
    o.append("https://github.com/Traxpoint/av-pilot")
    o.append("Die ausgelieferten Programme (Container-Image, .deb/.rpm/.tar.gz) enthalten die unten")
    o.append("genannten Komponenten. Erzeugt mit scripts/third-party-licenses.py.")
    o.append(f"Stand der Komponenten (Fingerabdruck): {lock}")
    o.append("")
    o.append("=" * 78)
    o.append(f"1. Komponenten / components ({len(rows)})")
    o.append("=" * 78)
    for label, lic, repo in rows:
        o.append(f"- {label} | {lic}" + (f" | {repo}" if repo else ""))
    o.append("- SQLite (gebündelt in libsqlite3-sys) | Public Domain | https://sqlite.org/copyright.html")
    o.append("")
    o.append("=" * 78)
    o.append("2. Komponenten ohne eigene Lizenzdatei im Paket / without a licence file in the package")
    o.append("=" * 78)
    o.append("Für sie gilt der Standardtext der genannten Lizenz (https://spdx.org/licenses/),")
    o.append("Urheber laut Paketangabe:")
    for label, lic, authors, repo in without:
        o.append(f"- {label} | {lic} | {authors}" + (f" | {repo}" if repo else ""))
    o.append("")
    o.append("=" * 78)
    o.append(f"3. Lizenztexte / licence texts ({len(texts)} verschiedene)")
    o.append("=" * 78)
    for h in sorted(texts, key=lambda h: users[h][0].lower()):
        o.append("")
        o.append("-" * 78)
        o.append("Gilt für / applies to:")
        for u in users[h]:
            o.append(f"  {u}")
        o.append("-" * 78)
        o.append(texts[h])
    return "\n".join(o) + "\n"


def main():
    if "--check" in sys.argv:
        lock = lock_hash()
        ok = OUT.is_file() and f"Stand der Komponenten (Fingerabdruck): {lock}" in OUT.read_text()
        if not ok:
            print("THIRD-PARTY-LICENSES.txt passt nicht zum Cargo.lock – "
                  "python3 scripts/third-party-licenses.py ausführen", file=sys.stderr)
        sys.exit(0 if ok else 1)
    OUT.write_text(build())
    print(f"{OUT.name} geschrieben")


if __name__ == "__main__":
    main()

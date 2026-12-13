//! Makro-/Skript-Bibliothek (Multi-Exec und Terminal): Prüfung, Ordnerpfade,
//! Import aus .txt/.json/Dateien ohne Endung, Export und Skriptausführung.
//!
//! Gespeichert werden die Einträge als `Snippet` in `store.json` (damit landen sie
//! automatisch in der Komplett-Sicherung und im Benutzer-Export).

use crate::models::{MacroVar, Snippet};
use serde_json::{json, Value};

pub const MAX_NAME: usize = 100;
pub const MAX_DESC: usize = 1000;
pub const MAX_FOLDER: usize = 160;
pub const MAX_FOLDER_DEPTH: usize = 6;
pub const MAX_LINES: usize = 500;
pub const MAX_BYTES: usize = 64 * 1024;
pub const MAX_VARS: usize = 20;
pub const MAX_IMPORT_ITEMS: usize = 200;
/// Ende-Markierung des Here-Documents, mit dem Skripte an ihren Interpreter gehen.
pub const SCRIPT_EOF: &str = "__AVPILOT_SCRIPT_END__";
/// Eingebaute Platzhalter (pro Verbindung ersetzt), nicht als eigene Variable erlaubt.
pub const BUILTIN_VARS: [&str; 3] = ["host", "username", "port"];

/// Ordnerpfad normalisieren: Trenner "/" (auch "\\"), Teile getrimmt, leere entfernt.
pub fn normalize_folder(path: &str) -> Result<String, String> {
    let parts: Vec<String> = path
        .split(['/', '\\'])
        .map(|p| p.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|p| !p.is_empty())
        .collect();
    if parts.len() > MAX_FOLDER_DEPTH {
        return Err(format!("Ordner höchstens {MAX_FOLDER_DEPTH} Ebenen tief"));
    }
    if parts.iter().any(|p| p == "." || p == "..") {
        return Err("Ungültiger Ordnername".into());
    }
    if parts.iter().any(|p| p.chars().any(|c| c.is_control())) {
        return Err("Ungültiges Zeichen im Ordnernamen".into());
    }
    let out = parts.join("/");
    if out.chars().count() > MAX_FOLDER {
        return Err(format!("Ordnerpfad höchstens {MAX_FOLDER} Zeichen"));
    }
    Ok(out)
}

/// Liegt `cat` im Ordner `folder` oder darunter?
pub fn in_folder(cat: &str, folder: &str) -> bool {
    cat == folder
        || (cat.len() > folder.len()
            && cat.starts_with(folder)
            && cat.as_bytes()[folder.len()] == b'/')
}

/// Ordnerpräfix `from` durch `to` ersetzen (für Umbenennen/Verschieben von Ordnern).
pub fn rename_folder(cat: &str, from: &str, to: &str) -> String {
    if cat == from {
        return to.to_string();
    }
    let rest = &cat[from.len() + 1..];
    if to.is_empty() {
        rest.to_string()
    } else {
        format!("{to}/{rest}")
    }
}

fn valid_var_name(n: &str) -> bool {
    let mut ch = n.chars();
    matches!(ch.next(), Some(c) if c.is_ascii_alphabetic() || c == '_')
        && ch.all(|c| c.is_ascii_alphanumeric() || c == '_')
        && n.len() <= 32
}

/// Eintrag prüfen und normalisieren (Name, Ordner, Art, Zeilen, Variablen).
pub fn validate(s: &mut Snippet) -> Result<(), String> {
    s.name = s.name.trim().to_string();
    if s.name.is_empty() {
        return Err("Name ist erforderlich".into());
    }
    if s.name.chars().count() > MAX_NAME || s.name.chars().any(|c| c.is_control()) {
        return Err(format!(
            "Name höchstens {MAX_NAME} Zeichen, ohne Steuerzeichen"
        ));
    }
    s.category = normalize_folder(&s.category)?;
    s.description = s.description.trim().to_string();
    if s.description.chars().count() > MAX_DESC {
        return Err(format!("Beschreibung höchstens {MAX_DESC} Zeichen"));
    }
    s.kind = match s.kind.trim() {
        "" | "macro" => "macro".into(),
        "script" => "script".into(),
        _ => return Err("Art muss „macro“ oder „script“ sein".into()),
    };
    // Mehrzeilige Einträge (z. B. aus alten Clients) in Zeilen aufteilen
    let lines: Vec<String> = s
        .commands
        .iter()
        .flat_map(|c| {
            c.replace("\r\n", "\n")
                .replace('\r', "\n")
                .split('\n')
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
        .collect();
    s.commands = if s.kind == "macro" {
        lines
            .into_iter()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect()
    } else {
        let mut l: Vec<String> = lines
            .into_iter()
            .map(|l| l.trim_end().to_string())
            .collect();
        while l.last().is_some_and(|x| x.is_empty()) {
            l.pop();
        }
        while l.first().is_some_and(|x| x.is_empty()) {
            l.remove(0);
        }
        l
    };
    if s.commands.is_empty() {
        return Err("Mindestens ein Befehl ist erforderlich".into());
    }
    if s.commands.len() > MAX_LINES {
        return Err(format!("Höchstens {MAX_LINES} Zeilen"));
    }
    if s.commands.iter().map(|c| c.len() + 1).sum::<usize>() > MAX_BYTES {
        return Err("Höchstens 64 KB Inhalt".into());
    }
    if s.kind == "script" && s.commands.iter().any(|l| l.trim() == SCRIPT_EOF) {
        return Err(format!("Die Zeile {SCRIPT_EOF} ist reserviert"));
    }
    if s.variables.len() > MAX_VARS {
        return Err(format!("Höchstens {MAX_VARS} Variablen"));
    }
    let mut seen = Vec::new();
    for v in &mut s.variables {
        v.name = v
            .name
            .trim()
            .trim_start_matches('{')
            .trim_end_matches('}')
            .to_string();
        v.label = v.label.trim().chars().take(100).collect();
        v.default = v.default.chars().take(500).collect();
        if !valid_var_name(&v.name) {
            return Err(format!(
                "Ungültiger Variablenname „{}“ (Buchstaben, Ziffern, _)",
                v.name
            ));
        }
        if BUILTIN_VARS.contains(&v.name.to_ascii_lowercase().as_str()) {
            return Err(format!("{{{}}} ist ein eingebauter Platzhalter", v.name));
        }
        if seen.contains(&v.name) {
            return Err(format!("Variable „{}“ doppelt", v.name));
        }
        seen.push(v.name.clone());
    }
    Ok(())
}

/// Befehl für die Ausführung eines Skripts per SSH-exec bauen. Mit Shebang
/// (`#!/bin/bash`, `#!/usr/bin/env python3`) bekommt der genannte Interpreter das
/// Skript als Here-Document; ohne Shebang läuft es in der Login-Shell des Geräts.
pub fn script_command(lines: &[String]) -> Result<String, String> {
    let first = lines.first().map(|l| l.trim()).unwrap_or("");
    if let Some(interp) = first.strip_prefix("#!") {
        let interp = interp.trim();
        let ok = !interp.is_empty()
            && interp.len() <= 120
            && interp
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "/_.+- ".contains(c));
        if !ok {
            return Err("Ungültige Shebang-Zeile".into());
        }
        if lines.iter().any(|l| l.trim() == SCRIPT_EOF) {
            return Err(format!("Die Zeile {SCRIPT_EOF} ist reserviert"));
        }
        let body = lines[1..].join("\n");
        return Ok(format!("{interp} <<'{SCRIPT_EOF}'\n{body}\n{SCRIPT_EOF}\n"));
    }
    Ok(lines.join("\n"))
}

// ---------------------------------------------------------------------------
// Import
// ---------------------------------------------------------------------------

fn file_stem_ext(filename: &str) -> (String, Option<String>) {
    let base = filename.rsplit(['/', '\\']).next().unwrap_or("").trim();
    match base.rfind('.') {
        Some(i) if i > 0 && i + 1 < base.len() => {
            let ext = base[i + 1..].to_ascii_lowercase();
            // Nur „echte“ Endungen abtrennen (keine Versionsnummern wie „reset-v1.2“)
            if ext.chars().all(|c| c.is_ascii_alphanumeric())
                && ext.chars().any(|c| c.is_ascii_alphabetic())
                && ext.len() <= 5
            {
                (base[..i].to_string(), Some(ext))
            } else {
                (base.to_string(), None)
            }
        }
        _ => (base.to_string(), None),
    }
}

fn blank(name: &str, folder: &str) -> Snippet {
    Snippet {
        id: String::new(),
        name: name.to_string(),
        category: folder.to_string(),
        commands: Vec::new(),
        owner: None,
        created_at: 0,
        description: String::new(),
        kind: "macro".into(),
        variables: Vec::new(),
        shared: false,
        allowed_groups: Vec::new(),
        updated_at: 0,
    }
}

fn str_field<'a>(v: &'a Value, keys: &[&str]) -> Option<&'a str> {
    keys.iter().find_map(|k| v.get(*k).and_then(Value::as_str))
}

fn lines_of(v: &Value) -> Vec<String> {
    match v {
        Value::String(s) => s
            .replace("\r\n", "\n")
            .split('\n')
            .map(str::to_string)
            .collect(),
        Value::Array(a) => a
            .iter()
            .filter_map(|x| x.as_str().map(str::to_string))
            .collect(),
        _ => Vec::new(),
    }
}

fn vars_of(v: Option<&Value>) -> Vec<MacroVar> {
    match v {
        Some(Value::Array(a)) => a
            .iter()
            .filter_map(|x| match x {
                Value::String(n) => Some(MacroVar {
                    name: n.clone(),
                    ..Default::default()
                }),
                Value::Object(_) => Some(MacroVar {
                    name: str_field(x, &["name"])?.to_string(),
                    default: x
                        .get("default")
                        .map(|d| {
                            d.as_str()
                                .map(str::to_string)
                                .unwrap_or_else(|| d.to_string())
                        })
                        .unwrap_or_default(),
                    label: str_field(x, &["label", "description"])
                        .unwrap_or("")
                        .to_string(),
                }),
                _ => None,
            })
            .collect(),
        Some(Value::Object(m)) => m
            .iter()
            .map(|(k, d)| MacroVar {
                name: k.clone(),
                default: d
                    .as_str()
                    .map(str::to_string)
                    .unwrap_or_else(|| d.to_string()),
                label: String::new(),
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn from_json_item(v: &Value, fallback_name: &str, folder: &str) -> Result<Snippet, String> {
    if !v.is_object() {
        return Err("JSON: Einträge müssen Objekte sein".into());
    }
    let name = str_field(v, &["name", "title"]).unwrap_or(fallback_name);
    let mut s = blank(name, folder);
    if let Some(f) = str_field(v, &["folder", "category", "ordner"]) {
        s.category = join_folder(folder, f);
    }
    s.description = str_field(v, &["description", "beschreibung"])
        .unwrap_or("")
        .to_string();
    let script = v.get("script");
    s.kind = str_field(v, &["kind", "type", "art"])
        .map(str::to_string)
        .unwrap_or_else(|| {
            if script.is_some() {
                "script".into()
            } else {
                "macro".into()
            }
        });
    s.commands = match (script, v.get("commands").or_else(|| v.get("befehle"))) {
        (Some(sc), _) => lines_of(sc),
        (None, Some(c)) => lines_of(c),
        _ => Vec::new(),
    };
    s.variables = vars_of(v.get("variables").or_else(|| v.get("vars")));
    Ok(s)
}

fn join_folder(base: &str, sub: &str) -> String {
    match (base.is_empty(), sub.trim().is_empty()) {
        (true, _) => sub.to_string(),
        (false, true) => base.to_string(),
        (false, false) => format!("{base}/{sub}"),
    }
}

/// Klartext (.txt oder ohne Endung): eine Zeile pro Befehl. Kopfzeilen
/// `# name: …`, `# description: …`, `# folder: …`, `# kind: …`, `# var: NAME=Vorgabe`
/// am Anfang (nach einem evtl. Shebang) werden als Metadaten gelesen.
fn from_text(content: &str, fallback_name: &str, folder: &str) -> Snippet {
    let mut s = blank(fallback_name, folder);
    let lines: Vec<&str> = content.split('\n').collect();
    let mut i = 0;
    let mut shebang = None;
    if lines.first().is_some_and(|l| l.starts_with("#!")) {
        shebang = Some(lines[0].to_string());
        i = 1;
    }
    let mut kind = None;
    while i < lines.len() {
        let Some(rest) = lines[i].trim().strip_prefix('#') else {
            break;
        };
        let Some((k, v)) = rest.split_once(':') else {
            break;
        };
        let v = v.trim();
        match k.trim().to_ascii_lowercase().as_str() {
            "name" => s.name = v.to_string(),
            "description" | "beschreibung" => s.description = v.to_string(),
            "folder" | "ordner" | "category" => s.category = join_folder(folder, v),
            "kind" | "art" | "type" => kind = Some(v.to_ascii_lowercase()),
            "var" | "variable" => {
                let (n, d) = v.split_once('=').unwrap_or((v, ""));
                s.variables.push(MacroVar {
                    name: n.trim().into(),
                    default: d.trim().into(),
                    label: String::new(),
                });
            }
            _ => break,
        }
        i += 1;
    }
    s.kind = kind.unwrap_or_else(|| {
        if shebang.is_some() {
            "script".into()
        } else {
            "macro".into()
        }
    });
    let mut body: Vec<String> = Vec::new();
    if let Some(sb) = shebang {
        body.push(sb);
    }
    body.extend(lines[i..].iter().map(|l| l.to_string()));
    s.commands = body;
    s
}

/// Datei-Inhalt in Bibliothekseinträge umwandeln (noch ohne id/owner).
/// JSON bei Endung .json oder wenn der Inhalt (ohne Endung) mit `{`/`[` beginnt
/// und als JSON lesbar ist; sonst Klartext.
pub fn parse_import(filename: &str, content: &str, folder: &str) -> Result<Vec<Snippet>, String> {
    let folder = normalize_folder(folder)?;
    if content.len() > 1024 * 1024 {
        return Err("Datei zu groß (max. 1 MB)".into());
    }
    let content = content
        .trim_start_matches('\u{feff}')
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    if content.trim().is_empty() {
        return Err("Datei ist leer".into());
    }
    let (stem, ext) = file_stem_ext(filename);
    let stem = if stem.is_empty() {
        "Import".to_string()
    } else {
        stem
    };
    let looks_json = matches!(content.trim_start().chars().next(), Some('{' | '['));
    let json: Option<Value> = match ext.as_deref() {
        Some("json") => {
            Some(serde_json::from_str(&content).map_err(|e| format!("JSON nicht lesbar: {e}"))?)
        }
        Some(_) => None,
        None if looks_json => serde_json::from_str(&content).ok(),
        None => None,
    };
    let mut out = Vec::new();
    match json {
        Some(v) => {
            let items: Vec<&Value> = match &v {
                Value::Array(a) => a.iter().collect(),
                Value::Object(_) => match v
                    .get("macros")
                    .or_else(|| v.get("snippets"))
                    .or_else(|| v.get("items"))
                {
                    Some(Value::Array(a)) => a.iter().collect(),
                    _ => vec![&v],
                },
                _ => return Err("JSON: Objekt oder Liste erwartet".into()),
            };
            if items.is_empty() {
                return Err("JSON enthält keine Einträge".into());
            }
            if items.len() > MAX_IMPORT_ITEMS {
                return Err(format!("Höchstens {MAX_IMPORT_ITEMS} Einträge pro Datei"));
            }
            for (n, it) in items.iter().enumerate() {
                let fb = if items.len() == 1 {
                    stem.clone()
                } else {
                    format!("{stem} {}", n + 1)
                };
                let mut s = from_json_item(it, &fb, &folder)?;
                validate(&mut s).map_err(|e| format!("„{}“: {e}", s.name))?;
                out.push(s);
            }
        }
        None => {
            let mut s = from_text(&content, &stem, &folder);
            validate(&mut s).map_err(|e| format!("„{}“: {e}", s.name))?;
            out.push(s);
        }
    }
    Ok(out)
}

/// Bei Namensgleichheit im selben Ordner „Name (2)“, „Name (3)“ … wählen.
pub fn unique_name(name: &str, folder: &str, existing: &[(String, String)]) -> String {
    let taken = |n: &str| {
        existing
            .iter()
            .any(|(en, ef)| ef == folder && en.eq_ignore_ascii_case(n))
    };
    if !taken(name) {
        return name.to_string();
    }
    (2..1000)
        .map(|i| format!("{name} ({i})"))
        .find(|n| !taken(n))
        .unwrap_or_else(|| name.to_string())
}

// ---------------------------------------------------------------------------
// Export
// ---------------------------------------------------------------------------

fn safe_filename(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || "-_.() ".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect::<String>()
        .trim()
        .trim_matches('.')
        .replace(' ', "_");
    if s.is_empty() {
        "makro".into()
    } else {
        s.chars().take(80).collect()
    }
}

fn json_item(s: &Snippet) -> Value {
    let mut v = json!({
        "name": s.name,
        "kind": s.kind,
        "commands": s.commands,
    });
    if !s.category.is_empty() {
        v["folder"] = json!(s.category);
    }
    if !s.description.is_empty() {
        v["description"] = json!(s.description);
    }
    if !s.variables.is_empty() {
        v["variables"] = json!(s.variables);
    }
    v
}

/// Export als Datei: (Dateiname, Inhalt, MIME-Typ).
/// - "json": strukturiert; ein Eintrag als Objekt, mehrere als Paket `{format, macros: […]}`.
/// - "txt":  Befehle mit Metadaten-Kopf (`# name: …`), wieder importierbar.
/// - "raw":  nur der Inhalt ohne Kopf und ohne Dateiendung (direkt als Skriptdatei nutzbar).
///
/// Ordnerpfade im Paket sind relativ zu `base` (dem exportierten Ordner).
pub fn export(
    items: &[Snippet],
    format: &str,
    base: &str,
) -> Result<(String, String, &'static str), String> {
    if items.is_empty() {
        return Err("Nichts zum Exportieren".into());
    }
    let rel = |s: &Snippet| -> Snippet {
        let mut c = s.clone();
        c.category = if base.is_empty() {
            c.category
        } else if c.category == base {
            String::new()
        } else if in_folder(&c.category, base) {
            c.category[base.len() + 1..].to_string()
        } else {
            c.category
        };
        c
    };
    match format {
        "json" => {
            if items.len() == 1 {
                let s = rel(&items[0]);
                let body = serde_json::to_string_pretty(&json_item(&s)).unwrap_or_default();
                Ok((
                    format!("{}.json", safe_filename(&s.name)),
                    body + "\n",
                    "application/json",
                ))
            } else {
                let list: Vec<Value> = items.iter().map(|s| json_item(&rel(s))).collect();
                let v = json!({"format": "avpilot-macros", "version": 1, "macros": list});
                let name = if base.is_empty() {
                    "av-pilot-makros".to_string()
                } else {
                    safe_filename(base.rsplit('/').next().unwrap_or(base))
                };
                Ok((
                    format!("{name}.json"),
                    serde_json::to_string_pretty(&v).unwrap_or_default() + "\n",
                    "application/json",
                ))
            }
        }
        "txt" | "raw" => {
            if items.len() != 1 {
                return Err("Mehrere Einträge nur als .json exportierbar".into());
            }
            let s = &items[0];
            let mut out = String::new();
            let mut body: &[String] = &s.commands;
            if format == "txt" {
                if s.kind == "script" && s.commands.first().is_some_and(|l| l.starts_with("#!")) {
                    out.push_str(&s.commands[0]);
                    out.push('\n');
                    body = &s.commands[1..];
                }
                out.push_str(&format!("# name: {}\n", s.name));
                if !s.description.is_empty() {
                    out.push_str(&format!(
                        "# description: {}\n",
                        s.description.replace('\n', " ")
                    ));
                }
                out.push_str(&format!("# kind: {}\n", s.kind));
                for v in &s.variables {
                    out.push_str(&format!(
                        "# var: {}={}\n",
                        v.name,
                        v.default.replace('\n', " ")
                    ));
                }
            }
            for l in body {
                out.push_str(l);
                out.push('\n');
            }
            let fname = safe_filename(&s.name);
            if format == "txt" {
                Ok((format!("{fname}.txt"), out, "text/plain"))
            } else {
                // ohne Endung: evtl. vorhandene Endung im Namen bleibt Teil des Namens
                Ok((fname, out, "application/octet-stream"))
            }
        }
        _ => Err("Format muss txt, json oder raw sein".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk(name: &str, cat: &str, kind: &str, cmds: &[&str]) -> Snippet {
        let mut s = blank(name, cat);
        s.kind = kind.into();
        s.commands = cmds.iter().map(|c| c.to_string()).collect();
        s
    }

    #[test]
    fn folder_normalize_and_rename() {
        assert_eq!(normalize_folder(" A / B//c ").unwrap(), "A/B/c");
        assert_eq!(normalize_folder("x\\y").unwrap(), "x/y");
        assert!(normalize_folder("a/../b").is_err());
        assert!(normalize_folder("1/2/3/4/5/6/7").is_err());
        assert!(in_folder("A/B", "A"));
        assert!(!in_folder("AB", "A"));
        assert!(in_folder("A", "A"));
        assert_eq!(rename_folder("A/B/C", "A/B", "X"), "X/C");
        assert_eq!(rename_folder("A/B", "A/B", "X/Y"), "X/Y");
        assert_eq!(rename_folder("A/B", "A", ""), "B");
    }

    #[test]
    fn validate_macro_and_script() {
        let mut m = mk(
            " Neustart ",
            " Geräte / NVX ",
            "",
            &["  reboot ", "", "uptime\nhostname"],
        );
        validate(&mut m).unwrap();
        assert_eq!(m.name, "Neustart");
        assert_eq!(m.category, "Geräte/NVX");
        assert_eq!(m.kind, "macro");
        assert_eq!(m.commands, vec!["reboot", "uptime", "hostname"]);

        let mut s = mk(
            "Skript",
            "",
            "script",
            &["", "#!/bin/sh", "if true; then", "  echo ok", "fi", "", ""],
        );
        validate(&mut s).unwrap();
        assert_eq!(
            s.commands,
            vec!["#!/bin/sh", "if true; then", "  echo ok", "fi"]
        );

        let mut bad = mk("x", "", "batch", &["a"]);
        assert!(validate(&mut bad).is_err());
        let mut empty = mk("x", "", "macro", &["", "  "]);
        assert!(validate(&mut empty).is_err());
        let mut v = mk("x", "", "macro", &["echo {IP}"]);
        v.variables = vec![MacroVar {
            name: "{IP}".into(),
            default: "10.0.0.1".into(),
            label: String::new(),
        }];
        validate(&mut v).unwrap();
        assert_eq!(v.variables[0].name, "IP");
        v.variables.push(MacroVar {
            name: "host".into(),
            ..Default::default()
        });
        assert!(validate(&mut v).is_err());
        v.variables[1].name = "1x".into();
        assert!(validate(&mut v).is_err());
    }

    #[test]
    fn script_command_uses_shebang() {
        let l = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert_eq!(
            script_command(&l(&["echo a", "echo b"])).unwrap(),
            "echo a\necho b"
        );
        let c = script_command(&l(&["#!/usr/bin/env python3", "print(1)"])).unwrap();
        assert_eq!(
            c,
            format!("/usr/bin/env python3 <<'{SCRIPT_EOF}'\nprint(1)\n{SCRIPT_EOF}\n")
        );
        assert!(script_command(&l(&["#!/bin/sh; rm -rf /", "x"])).is_err());
        assert!(script_command(&l(&["#!/bin/sh", SCRIPT_EOF])).is_err());
    }

    #[test]
    fn import_text_and_noext() {
        let r = parse_import("reboot.txt", "reboot\r\n\r\nuptime\n", "").unwrap();
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].name, "reboot");
        assert_eq!(r[0].kind, "macro");
        assert_eq!(r[0].commands, vec!["reboot", "uptime"]);

        let r = parse_import(
            "check-nvx",
            "#!/bin/sh\n# description: Status\nif true; then\n  echo ok\nfi\n",
            "Crestron",
        )
        .unwrap();
        assert_eq!(r[0].name, "check-nvx");
        assert_eq!(r[0].kind, "script");
        assert_eq!(r[0].category, "Crestron");
        assert_eq!(r[0].description, "Status");
        assert_eq!(
            r[0].commands,
            vec!["#!/bin/sh", "if true; then", "  echo ok", "fi"]
        );

        // Version im Namen ist keine Endung
        let r = parse_import("reset-v1.2", "reset", "").unwrap();
        assert_eq!(r[0].name, "reset-v1.2");
        // .sh u. a. = Klartext
        let r = parse_import("x.sh", "echo 1", "").unwrap();
        assert_eq!(r[0].name, "x");
        // ohne Endung, aber JSON-Inhalt
        let r = parse_import("paket", r#"{"name":"A","commands":["a"]}"#, "").unwrap();
        assert_eq!(r[0].name, "A");
        assert!(parse_import("leer.txt", " \n ", "").is_err());
    }

    #[test]
    fn import_json_forms() {
        let one = r#"{"name":"Lautstärke","description":"d","folder":"Audio","commands":"vol {LEVEL}\nsave","variables":{"LEVEL":"50"}}"#;
        let r = parse_import("a.json", one, "Import").unwrap();
        assert_eq!(r[0].category, "Import/Audio");
        assert_eq!(r[0].commands, vec!["vol {LEVEL}", "save"]);
        assert_eq!(
            r[0].variables[0],
            MacroVar {
                name: "LEVEL".into(),
                default: "50".into(),
                label: String::new()
            }
        );

        let list = r##"[{"commands":["a"]},{"name":"S","script":"#!/bin/bash\necho x"}]"##;
        let r = parse_import("set.json", list, "").unwrap();
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].name, "set 1");
        assert_eq!(r[1].kind, "script");

        let bundle =
            r#"{"format":"avpilot-macros","version":1,"macros":[{"name":"x","commands":["y"]}]}"#;
        assert_eq!(parse_import("b.json", bundle, "").unwrap()[0].name, "x");
        assert!(parse_import("b.json", "{kaputt", "").is_err());
        assert!(parse_import("b.json", r#"{"name":"x","commands":[]}"#, "").is_err());
    }

    #[test]
    fn export_roundtrip() {
        let mut m = mk(
            "Neustart NVX",
            "Crestron/NVX",
            "macro",
            &["reboot", "echo {ZIEL}"],
        );
        m.description = "Startet neu".into();
        m.variables = vec![MacroVar {
            name: "ZIEL".into(),
            default: "a b".into(),
            label: String::new(),
        }];
        let mut s = mk(
            "Prüfen",
            "Crestron",
            "script",
            &["#!/bin/bash", "for i in 1 2; do", "  echo $i", "done"],
        );
        validate(&mut s).unwrap();

        for fmt in ["txt", "json"] {
            let (name, body, _) = export(std::slice::from_ref(&m), fmt, "").unwrap();
            let back = parse_import(&name, &body, "").unwrap();
            assert_eq!(back[0].name, m.name, "{fmt}");
            assert_eq!(back[0].commands, m.commands, "{fmt}");
            assert_eq!(back[0].description, m.description, "{fmt}");
            assert_eq!(back[0].variables, m.variables, "{fmt}");
            let (_, body, _) = export(std::slice::from_ref(&s), fmt, "").unwrap();
            let back = parse_import(&format!("p.{fmt}"), &body, "").unwrap();
            assert_eq!(back[0].kind, "script", "{fmt}");
            assert_eq!(back[0].commands, s.commands, "{fmt}");
        }
        let (name, body, _) = export(std::slice::from_ref(&s), "raw", "").unwrap();
        assert_eq!(name, "Prüfen");
        assert_eq!(body, "#!/bin/bash\nfor i in 1 2; do\n  echo $i\ndone\n");
        let back = parse_import(&name, &body, "").unwrap();
        assert_eq!(back[0].commands, s.commands);

        // Paket: Ordner relativ zum exportierten Ordner, beim Import unter Zielordner
        let (name, body, _) = export(&[m.clone(), s.clone()], "json", "Crestron").unwrap();
        assert_eq!(name, "Crestron.json");
        let back = parse_import(&name, &body, "Neu").unwrap();
        assert_eq!(back[0].category, "Neu/NVX");
        assert_eq!(back[1].category, "Neu");
        assert!(export(&[m.clone(), s], "txt", "").is_err());
    }

    #[test]
    fn unique_names() {
        let ex = vec![
            ("A".to_string(), "".to_string()),
            ("A (2)".to_string(), "".to_string()),
        ];
        assert_eq!(unique_name("A", "", &ex), "A (3)");
        assert_eq!(unique_name("A", "X", &ex), "A");
    }
}

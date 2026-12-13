# 25 · Macros and scripts in Multi-Exec

Keep recurring command sequences and scripts in the **library**, organise them in folders, exchange
them as files and run them with Multi-Exec on many devices at once. The guide is also in the app:
**F1** → **Guides** → *Macros & scripts in Multi-Exec*.

Library and running are one menu item: the lightning icon in the toolbar opens **Macros, scripts &
Multi-Exec**, with the library on the left and the device selection and commands on the right. (Up to
v1.58.0 there were two icons.) In a terminal the code-brackets icon sends an entry to the device
(searchable list, sorted by folder).

## Macro or script?

| Type | How it runs | Good for |
|------|-------------|----------|
| **Macro** | one command per line, empty lines are dropped | short command sequences, device CLIs |
| **Script** | unchanged as a whole (indentation, empty lines, here-documents). With `#!/bin/bash`, `#!/bin/sh` or `#!/usr/bin/env python3` in the first line it runs with that interpreter, otherwise in the device's login shell | loops, conditions, Python |

Placeholders: `{host}`, `{username}`, `{port}` are filled in per device. Your own placeholders
`{NAME}` (letters, digits, `_`) are asked for by Multi-Exec before running. `${VAR}` in scripts stays a
shell variable and is not replaced.

## Library in Multi-Exec

![Library in Multi-Exec](../../bilder/60-makro-bibliothek-en.png)

1. Tools: new macro/script, new folder, import files, export the whole library.
2. Folders (any depth, e.g. `Crestron/NVX`). A click opens the folder and makes it the target for
   **New** and **Import**. Entries and folders can be moved by drag & drop.
3. Actions of an entry: load, edit, duplicate, export, delete. A lock marks entries shared by someone
   else (run and copy only).
4. The loaded entry with folder and name.
5. Type: macro or script.
6. **Save** overwrites your loaded entry, **Save as …** creates a new one. The sheet icon next to it
   clears the field for new commands.
7. Values for your own placeholders, pre-filled with the entry's defaults.
8. Run on the selected devices.

## Edit a macro or script

![Edit a macro or script](../../bilder/61-makro-bearbeiten-en.png)

1. Folder path, levels separated by `/`; empty = top level.
2. Type.
3. Content.
4. Own variables, one per line as `NAME=default`.
5. Sharing: other users see the entry and may run and copy it, but not change it. Admins can also
   limit sharing to user groups.

Without sharing only the owner (and admins) see an entry.

## Import and export

![Export formats](../../bilder/62-makro-export-en.png)

1. Export format of an entry:
   - **.txt** – the commands with header lines (`# name: …`, `# description: …`, `# kind: …`,
     `# var: NAME=default`), importable again and editable in any editor.
   - **.json** – structured: `name`, `folder`, `kind`, `description`, `commands`, `variables`.
   - **Without extension** – only the content, e.g. to put a script onto a device via SFTP.
2. **Import**: one or more files into the selected folder. `.json` may be a single entry, a list or an
   exported package (subfolders are kept). Everything else (`.txt`, `.sh`, no extension) is plain
   text; a first line `#!…` makes it a script. Equal names in the same folder get “(2)”. Max. 1 MB per
   file, 500 lines / 64 KB per entry.
3. **Export all** or, in a folder row, **export folder**: a `.json` package with relative folder paths.

Example of an importable `.json` file:

```json
{
  "name": "Switch stream",
  "folder": "Crestron/NVX",
  "kind": "macro",
  "description": "Point the encoder at another source",
  "commands": ["streamlocation {URL}", "showstatus"],
  "variables": [{ "name": "URL", "default": "rtsp://192.0.2.81/live.sdp" }]
}
```

## Where the library is stored

In `/data/store.json` – so it is part of the [full backup](22-backup-and-update.md) and of your own
data export (Security → My account). Create, change, delete, import and export are in the audit log.

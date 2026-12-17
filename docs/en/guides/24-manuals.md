# 24 · Manuals and datasheets for devices

In the **Devices & monitoring** window every device has the **Manuals** tab. It holds datasheets,
manuals, quick start guides, release notes and other technical documents needed to operate the
device. Stored files live on the controller and are therefore **available without internet access**.
The guide is also in the app: **F1** → **Guides** → *Manuals and datasheets*.

All signed-in users can view documents; only admins can add, delete and change settings.

## Assignment: manufacturer and model

Documents belong to a **manufacturer** and optionally a **model** – exactly as entered on the
device's **General** tab (case and double spaces do not matter). A datasheet for "Polaris Vision
PV-E400 IPMX" therefore appears on all 40 encoders of that model but is stored only **once**.
Documents for **all models** (e.g. the manufacturer's support portal) appear on every device of that
manufacturer. Without a manufacturer the tab only shows a hint.

## View documents

![Manuals tab](../../bilder/65-handbuecher-en.png)

1. Select the device → tab **Manuals**.
2. Admins only: storage used, number of documents, waiting downloads and bandwidth. **Pause** stops
   all downloads (e.g. during an event), **Reload missing** queues all failed or missing downloads
   again. Below it you see what is being downloaded.
3. **Open** shows a stored PDF, image or text document in a new browser tab, the arrow saves it to
   your computer, the chain icon opens the original address. Other file types (ZIP, Word …) are
   always downloaded.
4. Status: **Waiting** / **Downloading** (with percent), **Stored** (size), **Error** (reason below
   the title), **Link** (only a reference), **Not available** (file missing, e.g. after a backup
   without manuals).
5. **Where to find documents**: for known manufacturers (NETGEAR, Crestron, AMX/HARMAN, Matrox,
   Lightware, Audinate, Biamp, Q-SYS, Barco, Shure, Blackmagic, AJA, Extron …) there is a button to
   the **support page**; **Search the web** opens a web search for datasheet and manual. Both open in
   **your** browser.

> AV Pilot **does not search the internet by itself** and never guesses addresses. It only downloads
> what an admin explicitly enters – no wrong assignments, no automatic scraping of vendor sites.

## Add documents (admins)

![Add document and download settings](../../bilder/66-handbuch-hinzufuegen-en.png)

1. **Address (URL)**: the **direct** address of the file (PDF, ZIP, TXT, MIB …), e.g. right-click →
   *Copy link address* on the manufacturer's download page. Optional **title** and **type**
   (datasheet, manual, quick start, installation guide, release notes, API/protocol, other);
   **Applies to**: this model only or all devices of the manufacturer.
2. **Action**: *Download and store in the app* or *Only save as link*. Web pages (HTML) can only be
   saved as links – if an address returns a web page instead of a file, the entry shows an error.
3. **Add**: the download runs in the background. Temporary errors (network, timeout, server error
   5xx) are retried up to three times after 10 and 20 minutes; permanent ones (404, web page, too
   large, storage limit) stay as **Error**.
4. Or **Choose file** and **Upload** – useful when the controller has no internet access. Title, type
   and scope from above apply.
5. **Download settings** (all devices): bandwidth, max. file size and storage limit for all documents.

### Normal operation comes first

- **Only one download at a time**, 5 seconds pause between files, and not before 30 seconds after
  the app started.
- **Bandwidth** is limited (default **256 KiB/s**, 64 KiB/s to 10 MiB/s); a change applies at once,
  even to the running download.
- **Pause** stops immediately; an interrupted download starts over later.
- **Storage**: max. file size (default 200 MB), limit for all documents (default 2 GB), and at least
  **1 GB always stays free** – the GB406 has about 37 GB of app storage shared by monitoring history,
  logs, firmware and backups.
- Only `http://` and `https://`; addresses with credentials and loopback, link-local and multicast
  addresses are rejected, also when a name resolves there or the address is written differently
  (`[::ffff:127.0.0.1]`). An HTTP proxy is used via `HTTPS_PROXY`/`HTTP_PROXY`; the proxy then
  resolves the names.
- Downloads and errors are in the app log (category `manuals`), adding/deleting/settings in the audit
  log.

## Manuals in the full backup

![Backup asks about manuals](../../bilder/67-sicherung-handbuecher-en.png)

1. When documents are stored, the **full backup** asks whether to include them. An answer is
   required (otherwise a hint and a red frame).
   - **Yes, include**: the files are included, the backup gets larger accordingly.
   - **No, remove the links to the files**: the list of documents (title, address, checksum) stays in
     the backup, but the link from the database to the files is removed in the backup, so a restore
     stays consistent.
2. **Create full backup**.

Automatic backups before updates and the safety copy before a restore **never** include the files
(on a restore the files stay on the controller anyway).

After a restore:

- **Same controller**: the files are still there; AV Pilot links the entries again at start-up by
  checksum.
- **New controller**: entries show **Not available**. **Reload missing** downloads all addresses
  again; please upload uploaded files again.

Location: `/data/manuals.db` (list) and `/data/manuals/files/` (files, once per checksum).

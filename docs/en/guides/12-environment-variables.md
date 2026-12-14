# 12 · Set options with environment variables

Where and how to enter environment variables on the Align Controller, what valid values look like and how to check the effect.

This guide is also built into the app: **F1** → tab **Guides**.

> **Easier since v1.59:** set all these values in the admin menu **Settings** (gear icon), see
> [guide 27](27-settings.md). Values saved there take precedence over the environment variables of the app.
> The procedure below is only needed for `DATA_DIR`, `AVPILOT_TOKEN`, `SETTINGS_OVERRIDE`, port mappings and volumes.

## Where are environment variables entered?

![Where are environment variables entered?](../../../static/help/en/env-where.png)

Some options are not in the web interface but only available as an **environment variable** of the app, e.g. the second Align Controller for redundancy, the external heartbeat or the archive drive. They apply to the whole installation and are read at start-up.

1. Sign in to the **Align Controller**.
2. Open the **app management**.
3. Install **AV Pilot** or open the installed app for editing. In the **environment variables** section, enter the **name** and the **value**, or change an existing entry. The app's `app.json` lists all variables with their defaults; if a variable is missing from the list, add it.
4. **Save** and **restart** the app. AV Pilot reads the values only at start-up. The data in the `/data` volume is kept.

Port mappings (e.g. UDP 162 → 1162) and volumes (e.g. `/archive`) are set in the same app management. The exact menu and field names depend on the Align Controller firmware, so this help only describes the procedure. After an app update, check that your values are still there.

With Docker instead of the Align Controller: `docker run -e NAME=value …` or `environment:` in docker-compose.

## What valid values look like

![What valid values look like](../../../static/help/en/env-format.png)

1. **Name** exactly as given, upper case with underscores, e.g. `PEER_URL`.
2. **On/off**: `on` or `off`.
3. **Numbers** without a unit. Whether seconds, days or MB are meant is stated with the variable, e.g. `HEARTBEAT_INTERVAL=60` (seconds).
4. **Lists** comma-separated without spaces; networks in CIDR notation (`192.168.1.0/24`), single addresses without a prefix (`10.0.0.5`).
5. **Addresses (URL)** in full with `https://` and port, e.g. `https://10.0.0.2:8080`.
6. **Empty** means default value or feature off. Never put values in quotes.

An invalid value usually results in the default. Errors in important settings (e.g. `PEER_KEY` too short) are reported as errors in **Logging**.

## Check the effect

![Check the effect](../../../static/help/en/env-check.png)

1. As an admin, open the yellow **database** icon above the device tree.
2. The **System status** box shows all self-monitoring checks, including those enabled by environment variables such as *Redundancy partner*, *Heartbeat* and *System clock*.
3. Each line shows the state and details, e.g. the partner's address or the last heartbeat.

Start-up messages and configuration errors are in **Logging** (category System, e.g. `peer.start`, `peer.config`). The following guides describe the variables by topic; all variables in one table: tab *Reference* or `docs/en/configuration.md`.

---
[← Back to the manual](../README.md)

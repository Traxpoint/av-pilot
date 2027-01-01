# 1 · First sign-in and overview

After installation (see the [README](../../../README.en.md#quick-start-docker)) open
`https://<controller-address>:8080` in your browser. On the first visit the browser warns about the
self-signed certificate; that is expected. Accept the warning once or install your own certificate
(`TLS_CERT`/`TLS_KEY`, see [configuration](../configuration.md)).

## Sign in

![Sign-in dialog](../../../static/help/en/login.png)

1. Enter the **username**. On a new installation: `admin`.
2. Enter the **password**. On a new installation: `password`.
3. Click **Sign in**.

If your account uses 2FA, also enter the six-digit one-time code. If single sign-on is configured,
**Sign in with SSO** appears below.

## Replace the initial password

On the first sign-in with `admin` / `password` the app immediately asks for your own password.
Nothing else can be used until you have set it.

![Set a new password](../../../static/help/en/pwchange.png)

1. **Current password**: `password`.
2. **New password**: at least 8 characters.
3. **Repeat** the new password.
4. The **eye** shows the input for 30 seconds so you can spot typos. Below the repeat field you see at
   once whether both new passwords match.
5. **Save password and continue**.

> **Tip:** create a second admin right away ([guide 8](08-users-and-roles.md)). A forgotten admin
> password can only be reset by another admin.

After that, admins see the **setup wizard** with the first steps for operation
([guide 34](34-setup-wizard.md)).

## The main window

![Main window with toolbar and sidebar](../../../static/help/en/main.png)

1. **+ Connection**: new SSH, Telnet, RDP or VNC connection ([guide 2](02-create-connection.md)).
2. **Network tree**: the Devices & monitoring window with device tree, state, history and traps ([guide 3](03-add-device.md), [5](05-monitoring.md)) and the **Discovery** tab, which finds devices on the LAN ([guide 4](04-discovery-snmp.md)).
3. **Shield**: security with your account, password, 2FA and user management ([guide 8](08-users-and-roles.md), [9](09-change-password.md)).
4. **Question mark**: built-in help with illustrated guides (key **F1**).
5. Sidebar **filter** (key **/**): find connections by name or address.

The other icons are key (SSH keys and certificate authorities), lightning (macros, scripts &
Multi-Exec: library and running on several devices), drive (firmware store and installation), archive
(backup and export), and for admins also scroll (logging) and gear (settings). All icons and shortcuts
are listed in [usage](../usage.md).

On the right is the **user menu** (person icon with your name): appearance light, dark or like OS,
language, accessibility mode and **My account** (password, 2FA) ([guide 30](30-personal-settings.md)). At the far
right, **Log out** (red) signs you out.

## Built-in help

**F1** or the question mark opens the built-in manual with the tabs **Guides** (these guides with
pictures) and **Reference**, in the interface language (your own choice in the user menu, otherwise
the browser language). The **About** tab shows version, build date and license.

---
[← Manual](../README.md) · Next: [2 · Create a connection →](02-create-connection.md)

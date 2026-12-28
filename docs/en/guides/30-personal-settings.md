# 30 · Set language, color scheme and accessibility

Every user sets the language, the color scheme (light/dark/like system) and whether AV Pilot runs in
**accessibility mode**. The setting belongs to the **user account**: it applies in every browser and on
every computer you sign in with.

![User menu: appearance, language, accessibility and My account](../../bilder/72-persoenlich-en.png)

Everything personal is in the **user menu** at the far right of the top bar (person icon with user
name). A click or Enter opens it:

1. Open the **user menu**.
2. **Appearance**: *Light*, *Dark* or *Like OS* (follows the operating system). Takes effect
   immediately; switch with the arrow keys.
3. **Language**: one of the eleven interface languages (Deutsch, English, Français, Italiano, Polski,
   Español, Čeština, Dansk, Svenska, Suomi, Nederlands) or *Browser language* (default, follows the
   browser's language setting). The page reloads in the new language right away and opens the user
   menu again. If connections are open, AV Pilot asks first (**Reload now**), because reloading closes
   them; otherwise the language applies the next time the page loads.
4. **Accessibility mode** on/off (see below).
5. **My account: password, two-factor, data export…** opens Security → My account (only with user
   accounts).

Esc or a click outside closes the menu. Everything is saved with the account (with open access only
in the browser).

## Accessibility mode

For people with low vision, using a screen reader or working without a mouse. When on:

- **High contrast** in light and dark design (text at least 4.5:1, mostly above 7:1), clear borders
  on input fields, thick focus outline.
- **Terminal for screen readers**: SSH and Telnet output is read by NVDA, JAWS, Orca or VoiceOver
  (also in the detached terminal window); the cursor does not blink.
- **Buttons always visible**: edit, delete and SFTP in the connection list no longer appear only on
  mouse hover.
- **Larger click targets** (at least 28 × 28 pixels) for small icon buttons.
- **State also shown by shape**: reachable = circle, down = diamond, unknown = ring.
- **No animations**, links underlined.
- **Keyboard**: dialogs move focus inside, keep it there while tabbing and return it to the button
  that opened them. The tabs of open sessions can be reached with Tab (←/→ switch, Enter jumps into
  the session, Delete closes).

The mode only applies to users who switch it on. For everyone, only invisible changes apply:
dialogs, fields and tabs are named for screen readers and messages are announced. RDP and VNC
sessions show the picture of another computer and cannot be read aloud.

## Good to know

- After sign-in AV Pilot applies the account's values. Another user on the same browser gets their
  own settings after signing in.
- With **open access** (no user accounts set up) the settings are only kept in that browser.
- Works for LDAP and SSO users as well; the values are stored with the account in `auth.json` and
  are part of backups.

---
[← 29 · AV Pilot and the NETGEAR Align AppHub](29-align-apphub.md) · [Manual](../README.md)

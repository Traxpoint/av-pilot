# 9 · Change your own password

Every user changes their own password under **Security** (shield icon) → **My account**.

![Change password under Security → My account](../../../static/help/en/pw.png)

1. Click the **shield icon** (Security) in the toolbar.
2. Enter your **current password**.
3. Enter the **new password** (at least 8 characters).
4. **Repeat** the new password. Right below the field you see at once whether both entries match
   (✓ green) or not (✗ red). The **eye** on the right of the field shows the input for 30 seconds,
   then hides it again automatically.
5. Click **Change password**.

Your vault with the stored credentials is re-encrypted with the new password automatically; you do not
have to enter anything again.

## More under “My account”

- **Set up 2FA**: one-time codes via an authenticator app (scan the QR code, confirm a code). After that,
  sign-in also asks for the six-digit code.
- **Export my data (GDPR)**: account, connections, snippets and your own audit events as JSON, without
  passwords and private keys.

## Forgot your password?

An admin resets it under **Security → Users & groups → Reset password**
([guide 8](08-users-and-roles.md)). This empties your vault: you have to enter stored credentials again.
LDAP and SSO users change their password at their directory service.

---
[← 8 · Users and roles](08-users-and-roles.md) · [Manual](../README.md)

# 8 · Users, groups and permissions

AV Pilot has two roles: **admins** and **users without admin rights**. The role comes from the **user
group**: anyone in at least one group with the admin flag is an admin. Only admins manage users and
groups under **Security** (shield icon) → **Users & groups**.

## Create groups

![Users and groups](../../../static/help/en/users.png)

On the right under **User groups** you see all groups with their member count. The “Administrators”
group exists from the start.

1. **+ User** opens the dialog for a new user (see below).
2. For a new group, enter the **group name**, tick **admin group** if needed and click **Create group**.

**Grant admin rights** / **Revoke admin rights** switches the admin right of an existing group on or off;
the bin at the top right of the card deletes the group. The app protects the last active admin from being locked out.
**Allow acknowledging** gives a group the right to acknowledge alerts (alert list and status display)
without its members being admins, e.g. for the shift lead of a control room; **Disallow acknowledging**
takes it away again ([guide 31](31-status-display.md#acknowledging-alerts-on-the-status-display)).

## Create a user

![“Create user” dialog](../../../static/help/en/newuser.png)

1. Enter the **username**.
2. Enter the **password** (at least 8 characters) twice.
3. Tick one or more **groups**. Without an admin group the user is a regular user.
4. **Create user**.

Tell the user the password; they can change it themselves afterwards
([guide 9](09-change-password.md)). Later you assign users by **drag & drop**: grab the handle (six
dots) and drop the user on a group on the right. **×** on a group chip removes the membership. **Edit**
renames or disables an account, **Reset password** opens a window with the new password and its repeat (match check and eye as
for your own password) and sets it (this empties the user's encrypted vault).

Users from **LDAP/Active Directory** or **single sign-on (OIDC)** are created automatically on their first
sign-in and assigned through a group mapping; see [users, security and privacy](../users-security.md).

## What users without admin rights see

**Connections:** every user can create their own connections. In the connection dialog admins decide
under **Visible for user groups** who sees a connection (empty = everyone). With **team credentials**
others may use the stored credentials without seeing them.

**Devices & monitoring:** users without admin rights see the device tree, state, history and traps, but
**read-only**. The note above the tree says so:

![Device management read-only](../../../static/help/en/readonly.png)

1. “Read only – changes are reserved for admins.” All fields are locked.

Missing are: **+ Device**, the **SNMP** tab, stored credentials and SNMPv3 users, the **trap settings**
(of the e-mail notification they only see the recipients), **database maintenance** and **discovery**.
The server enforces this, not just the interface.

An overview of all permissions is in the [manual](../README.md#roles-at-a-glance).

---
[← 7 · Database maintenance](07-database-maintenance.md) · [Manual](../README.md) · Next: [9 · Change password →](09-change-password.md)

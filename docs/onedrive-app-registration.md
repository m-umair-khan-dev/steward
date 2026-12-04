# OneDrive app registrations

To sign in to OneDrive, Microsoft needs to know which app is asking. That is
an *app registration* in Microsoft Entra, identified by an *application
(client) ID*. Steward is a public client: there is no secret, and no server
of ours. Sign-in happens on Microsoft's page, the tokens go straight to your
computer's keyring, and your files travel only between your computer and
Microsoft. Whoever owns the registration gets **no access** to your account
or your files: they control the app's name, the permissions it asks for, and
whether it can be used at all.

Steward's releases carry their own registration. You can also use **your
own** (part 1). Part 2 is for maintainers.

---

## 1. Use your own app registration

For people who prefer it, and for organisations whose administrators require
their own registration.

1. Sign in at <https://entra.microsoft.com> (any Microsoft account; if it
   asks for a directory, create a free Azure account: app registrations cost
   nothing).
2. **Identity › Applications › App registrations › New registration**
   - Name: anything, for example `Steward (mine)`.
   - Supported account types:
     - *Single tenant* if only your organisation's accounts will sign in;
     - *Accounts in any organizational directory and personal Microsoft
       accounts* for personal accounts too.
   - Redirect URI: platform **Public client/native (mobile & desktop)**,
     value `http://localhost`.
3. **API permissions › Add a permission › Microsoft Graph › Delegated
   permissions:** `Files.ReadWrite.All`, `User.Read`, `offline_access`,
   `Sites.Read.All`. In an organisation, an administrator may need to click
   **Grant admin consent**.
4. Do **not** create a client secret or certificate: Steward never uses one.
5. Copy the **Application (client) ID** and, for a single-tenant
   registration, the **Directory (tenant) ID** from the Overview page.
6. In Steward: **Preferences › Cloud › Use My Own App Registration…** (or the
   link in the Add Account window). Paste the client ID, and the directory
   ID or your domain (`contoso.onmicrosoft.com`) for a single-tenant
   registration; leave the directory empty otherwise. Then **Sign In**.

Steward remembers which registration each account uses (in
`~/.config/steward/cloud.json`, readable only by you; the IDs are not
secrets). The sign-in itself stays in the keyring.

---

## 2. Maintainers: Steward's own registration

### Set up

- **Owner:** a directory you control personally (not an employer's), so the
  registration stays with the project.
- **Supported account types:** *Accounts in any organizational directory and
  personal Microsoft accounts* (sign-in goes through `common`).
- **Redirect URI:** Public client/native, `http://localhost`.
- **API permissions (delegated):** `Files.ReadWrite.All`, `User.Read`,
  `offline_access`, `Sites.Read.All`. Nothing application-level.
- **No client secret, no certificate.** Under Authentication, *Allow public
  client flows* can stay off (Steward uses the authorization code flow with
  PKCE).
- **Branding & properties:** name `Steward`, logo (the app icon), home page
  <https://github.com/m-umair-khan-dev/steward>, terms of service and
  **privacy statement**
  <https://github.com/m-umair-khan-dev/steward/blob/main/PRIVACY.md>.
- **Owners:** at least two people, so the project never loses access.

### Build settings (never in the code)

| Where | Setting |
|---|---|
| GitHub › Settings › Secrets and variables › Actions › **Variables** | `STEWARD_ONEDRIVE_CLIENT_ID` = the application ID |
| same | `STEWARD_ONEDRIVE_TENANT`: **leave unset** for the public release (unset means any account); set it only for a single-organisation build |
| A developer's local `.env` (git-ignored, kept out of Docker images) | the same two names |

A build without a client ID still works: Add Account then asks for the
user's own registration (part 1).

### Publisher verification checklist

Verification puts a blue *verified* badge and the publisher's name on
Microsoft's consent screen, and many organisations block apps from
unverified publishers.

- [ ] A **Microsoft AI Cloud Partner Program** account (free), with its
      **Partner (MPN) ID**, verified for the publisher (the person or company).
- [ ] A **domain** the publisher controls, verified in the Entra directory
      (Custom domain names), and the **publisher domain** of the registration
      set to it (Branding & properties).
- [ ] The person verifying is an administrator in the directory and has the
      MPN account's admin or account-admin role.
- [ ] Branding complete: name, logo, home page, terms, privacy statement.
- [ ] **Branding & properties › Publisher verification › Add MPN ID** and
      verify.
- [ ] Check the consent screen with a personal and a work account: name,
      logo, *verified* badge, the four permissions and nothing more.

### Keep it trustworthy

- Ask for no more permissions than the four above; a new permission is a
  visible change on the consent screen and needs a release note.
- Never add a client secret or a redirect URI other than `http://localhost`.
- Review the registration's owners once a year.
- If the registration is ever compromised, delete it and publish a release
  with a new ID: users sign in again, and nothing else changes for them.

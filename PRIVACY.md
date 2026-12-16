# Privacy

Steward is a file manager. It works on your computer, with your files, and
it has no servers of its own: no account with us, no analytics, no
telemetry, no advertising. Nobody working on Steward can see your files, your
searches or how you use the app.

## What stays on your computer

- **Your files** and everything Steward knows about them: the search index,
  folder sizes, thumbnails, workspaces, bookmarks and settings. They live in
  your home folder (`~/.local/share/steward`, `~/.cache/steward`,
  `~/.config/steward` and the GNOME settings) and nowhere else.
- **Search inside files** reads documents on your computer, each in a
  sandbox with no network.

## When Steward goes online

Steward connects to the internet only for these, and only when you use them:

| What | Where it connects | What is sent |
|---|---|---|
| **Bookmarks:** the title and picture of a link you save (on by default; Preferences › General turns it off) | The site of that link | An ordinary request for that page |
| **Check for Updates** (once a day by default; Preferences › General sets weekly, monthly or never) | GitHub: `api.github.com` for the newest release of Steward; `github.com` for the download, only when you press Download and Install, or by itself if you turned on *Install updates automatically* | An ordinary request with the user agent "Steward/<version>". Not which files you have, how you use Steward, or any ID |
| **Report a Bug** | Opens GitHub in your browser | Only what you choose to submit there |
| **OneDrive**, after you add an account | Microsoft: `login.microsoftonline.com` to sign in, `graph.microsoft.com` for your files | What syncing needs: your files and folders in the OneDrive folders you choose, and requests about them |

## OneDrive

- **Signing in happens on Microsoft's own page**, in your browser. Steward
  never sees your password.
- **Your sign-in is kept in your computer's keyring** (GNOME Keyring), never in
  a file, and never sent anywhere but Microsoft.
- **Your files travel only between your computer and Microsoft**, over HTTPS.
  Steward's developers have no server in between and cannot see them.
- **The app registration.** To sign in, Microsoft needs to know which app is
  asking: Steward's releases carry an *app registration* (an "application
  ID") for that. It identifies the app; it gives its owner no access to
  your account or your files. If you or your organisation prefer, you can
  sign in with **your own** app registration instead (Add Account › Use my
  own app registration). See [docs/onedrive-app-registration.md](docs/onedrive-app-registration.md).
- **Signing out** removes the sign-in from the keyring and Steward's sync
  records; the files already on your computer stay unless you choose to move
  them to the Trash. Your OneDrive itself is not changed by signing out.
- What Microsoft does with your OneDrive data is covered by
  [Microsoft's privacy statement](https://privacy.microsoft.com/privacystatement).

## Packages

The snap and Flatpak versions run confined: they reach only what the store's
rules allow them (your home folder, drives you plug in, and the network for
the features above).

## Questions

Steward is open source: everything above can be checked in the code at
https://github.com/m-umair-khan-dev/steward. Questions about privacy are
welcome as an issue there.

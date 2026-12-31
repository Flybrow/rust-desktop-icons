# Privacy policy

[Français](PRIVACY.fr.md) · Last updated: December 31, 2026 · Applies to Rust Desktop Icons 1.7 and later

**In short:** no account, no telemetry, no ads. Your settings and your files stay on your PC. The app sends nothing about you or your files to its authors, who run no server.

## What is kept on your PC

Everything is in one folder, `%LOCALAPPDATA%\RustDesktopIcons`, which only your Windows account and the administrators of the PC can normally open.

| What | Details |
| --- | --- |
| Settings | `config.json`: your fences, their names, look and place, the sorting rules, the text of your notes, the paths of the files, folders and pictures you show, the addresses of cameras, streams and web videos |
| Backup of the settings | The version before the last change (`config.json.bak`). A text you have just deleted can stay in it until the next change. A damaged settings file is set aside, not deleted |
| Camera logins | Encrypted by Windows for your account. They are never written in the logs nor in an export |
| Pictures of videos and cameras | The last picture of a video or a camera, to show it while it is not playing (`media`). It is not encrypted. It is deleted at the next start once no fence shows that video or camera |
| YouTube and Twitch | The cookies and cache of their players (`web`). Deleted at the next start once no fence shows them |
| Your files | Only if **Keep files on the desktop** is off: the files you put in a fence are moved to `fences` |
| Logs | `errors.log` and `crash.log`: when the app starts, closes or fails, with its version. They can contain file names, folder names and addresses. A log starts over at 1 MB, and the one before is kept |
| Program files | Downloaded updates, the full video player if you accepted it, the module that hides icons in File Explorer, icons of pinned commands |

The history used by **Undo** (20 actions at most) is only in memory. It is gone when the app closes.

The app also adds its entries to the Windows registry of your account (right-click menus) and a task that starts it with Windows, if you keep these options on.

## What it reads

To do its work, the app looks at your Desktop, the folders and files you show in fences, the wallpaper, the list of games kept by Windows, the location of your OneDrive folder and the window in front. It follows mouse clicks only to recognize a double-click or a box drawn on the desktop. It does not record what you type or click in other programs. None of this leaves your PC.

## What it connects to

| What | When, and what the other side sees |
| --- | --- |
| GitHub, for updates | 30 seconds after the start, then every 6 hours. GitHub sees your IP address and the version of the app. Turn it off in **Settings → General**. An update is downloaded only when you click **Install** |
| GitHub, for the full video player (mpv) | Once, only if you accept it for a video that Windows cannot play. GitHub sees the same |
| A network folder | While a fence shows it. The other PC sees what Windows sends to open any shared folder |
| A camera or a live stream | While a fence shows it. The camera or the site sees your IP address, and the login you typed for that camera. The link is as protected as the camera allows: many of them do not encrypt it |
| YouTube and Twitch | While a fence shows one of their videos. They see the same as in a web page: your IP address and their cookies |

Updates and the full video player are downloaded over HTTPS and checked against their SHA-256.

YouTube and Twitch play in their own player, inside Microsoft Edge WebView2, a part of Windows that may exchange data with Microsoft. Their rules apply: [YouTube terms](https://www.youtube.com/t/terms), [Google privacy policy](https://policies.google.com/privacy), [Twitch privacy notice](https://legal.twitch.com/legal/privacy-notice/), [Microsoft privacy statement](https://www.microsoft.com/privacy/privacystatement). For downloads: [GitHub privacy statement](https://docs.github.com/site-policy/privacy-policies/github-general-privacy-statement).

## What happens to your files

- **Keep files on the desktop** is on for new installs: your files do not move, only their desktop icons are hidden.
- With that option off, files from the Desktop are moved to the folder of the app. A file from another folder stays where it is: the fence gets a shortcut.
- Sorting rules only move files from the Desktop to your fences, and from one fence to another. You choose them.
- A file you drop in a fence that shows a folder goes to that folder, even a network one.
- **Delete** sends to the Recycle Bin. **Shift+Delete** deletes for good, after the confirmation of Windows.
- Deleting a fence puts its files back on the Desktop.

An export of the configuration (**Settings → General**) holds your settings, your notes, the paths and the addresses, and a code computed from an identifier of your PC, only used to recognize an export of the same PC. It holds no login and none of your files. Read it before you share it: some stream addresses contain a private key.

## How to erase everything

Uninstall the app from the Windows settings. Files kept in its folder go back to the Desktop, notes are saved there as text files, then the folder and its registry entries are deleted. If a file cannot be put back, the folder is kept and the app tells you. A module that File Explorer is still using can be left in the temporary folder of Windows. Exports you saved elsewhere are yours to delete.

## Questions and changes

Ask on [GitHub](https://github.com/Flybrow/rust-desktop-icons/issues). Issues are public: do not put anything private there, and read a log before you attach it.

If the app starts to keep or send something else, this page changes with that version. All its versions are in its [history](https://github.com/Flybrow/rust-desktop-icons/commits/main/PRIVACY.md).

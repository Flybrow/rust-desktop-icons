## What's new in Rust Desktop Icons 1.6.0

### New

- **Open with a single click (issue #8):** icons open with one click, a double click, or as in File Explorer, your choice in Settings.
- **Lock icons (issue #9):** the icons of a fence can no longer be moved, deleted or renamed by mistake, and new files still come in.
- **Short context menu (issue #10):** right-clicking an icon opens a short, instant menu where you pin the Windows commands you use (Shift+right-click opens the full menu).
- **Custom icons:** Change icon… gives a file, folder or shortcut the icon you want, and Restore icon brings its own back.
- **Empty spaces and separators:** Insert ▸ Empty space or Separator gives a fence some air, and they move like icons.
- **Customize one fence:** Customize… in a fence's menu opens the look and behavior settings of that fence only (all its tabs), without the icon settings for a fence of notes.
- **Round each corner on its own:** Settings ▸ Appearance ▸ Fences gives every corner of the fences its own radius, from square to 16 px.
- **Search as you type:** an option in Settings (Behavior ▸ Opening) filters the fence as soon as you type a letter.
- **Bar outside the fence:** a fence without a title area shows its bar above it when there is room, without covering the icons.
- **Desktop in OneDrive:** when OneDrive syncs your Desktop, the app offers once to keep the files on the desktop.
- **Rename with a slow click:** a second click on the name of a selected icon renames it, as in File Explorer.
- **Reorder tabs:** Move tab left or right in a fence's menu changes the order of its tabs (up or down for a side bar).

### Improvements

- **Files stay on the desktop by default** for new installs: a fence only hides their icons, so File Explorer, OneDrive and your scripts still find them (your current setting is kept).
- **Settings reorganized:** General, Appearance (Fences, Icons, Title bar), Behavior (Fences, Opening, Context menu, Desktop, Sorting rules), Keyboard shortcuts and Privacy, in a wider, airier window with a soft new look (rounded cards, tinted icons): sections in the sidebar, small groups of settings, and a link under a changed setting to reset it.
- **A clearer fence menu:** a right-click shows what you do with the fence, grouped by intent, in a menu drawn like the settings; the look of one fence goes through Customize….
- **One look everywhere:** messages, questions, the update window, the search and the menus of the tray icon and of an icon now use the soft style of the settings.
- **Clearer filters:** Filter files opens a window that explains how filters work and lists the active ones, each removable with ✕; name patterns and layout names are typed in the same window.
- **Settings values open as a drop-down list** in the same style, with the keyboard or the mouse.
- **Live reordering:** while you drag an icon, an empty space or a separator, the others glide to their new place.
- **The selection clears** when an icon opens or when you click elsewhere.
- **Ctrl + rubber band** adds icons to the selection instead of replacing it.
- **Settings explanations are shown whole** in every language.
- **A portal on an offline network share no longer freezes the app:** it is read again every 30 s in the background, without reloading the other tabs.
- **Lighter on the PC:** text draws faster, thumbnails are reused, the configuration is only written when it changes, the keep-on-desktop mode saves once per sort and does nothing while nothing changes, dragging thousands of icons stays fluid, and drops from network folders no longer wait on the network.
- **Settings scroll with the keyboard** (arrows, Page Up/Down, Home/End).

### Fixes

- **No freeze on a shortcut to an offline network folder:** right-clicking or opening it no longer waits for the share.
- **Keep files on the desktop, turned on just before a logoff,** finishes at the next start: every file it moved stays in its fence.
- **Sorting keeps working when the Public desktop cannot be read,** and Sort now says so when your own Desktop cannot be read.
- **Safer configuration:** a locked backup no longer blocks saving and is never replaced by an empty configuration, a lost configuration is reported, an import no longer pins old desktop files, an import from another PC keeps the files you keep on this desktop in a fence, and undo after a screen change keeps the fences on screen.
- **Open file location and Change icon** go to the program of a shortcut that has arguments.
- **Hide all closes a rename box left open,** and Duplicate during a peek shows the copy at once.
- **Smoother settings and menus:** hovering only redraws the highlight; long menus scroll, right-to-left languages open menus to the left.
- **Right-clicking shortcuts and programs is as fast as in File Explorer** (it took up to 0.3 s longer with an NVIDIA graphics card).
- **No more crash** when clicking an icon's name in a very narrow fence, or selecting text in a small note.
- **Sort now no longer closes the app** on a shortcut that is not a game.
- **Automatic sorting is more accurate:** a file that arrives during a pass is sorted next, a folder still being copied waits for the end, and a file you cut or drag from a fence to the desktop, or paste in a fence showing the desktop, stays there.
- **Ctrl+Z undoes what you expect:** it no longer undoes an older action after a move Windows made or an automatic sort, keeps the tab shown, and gives the right name back after a change of case. A paste that brings nothing and an error message during a drag no longer erase the history.
- **Files are better protected:** a read-only or customized folder keeps its settings when it changes drive, a name ending in a dot targets the right file, and interrupted copies are cleaned up.
- **AltGr no longer triggers shortcuts** (such as Ctrl+Z with AltGr+Z on a Polish keyboard).
- **Shift+F10 and the Menu key open the menu where you work:** at the selected icon, or the fence menu when nothing is selected, wherever the mouse is.
- **Privacy mode shows nothing it should hide:** names are masked again after a peek, the drag-and-drop image and the rename box are masked too, and Settings in front reveal nothing.
- **In a folder opened inside a fence,** Open folder opens that folder, and a drop on the bar lands in it.
- **A system icon dropped on a note** stays where it was instead of disappearing.
- **Closing the update window during the download** cancels the install.
- **Desktop icons come back** if the app stops abruptly during Hide all.
- **A fence opened by hovering rolls up** when a window opens over it.
- **A fence without a title area against the top of the screen** no longer leaves a gap when its bar hides.
- **More reliable:** a fence off every screen comes back on screen, an Explorer restart, a logoff or an update keeps Hide all and the name being typed, renaming refuses names Windows reserves, search ignores more accents and finds the files of a fence showing a folder.
- **Messages fit the screen at every display scale:** a long list of errors no longer pushes the buttons off screen, and texts are no longer cut at 125 to 175 %, in messages as in Settings.
- **Public desktop shortcuts stay where they are** when keep mode is off, even once Windows sees them as games.
- **Customize… keeps a color on its fence** when the settings shortcut is pressed while the color picker is open.
- **Questions answer to the first letter of their buttons** in every language, and Start with Windows shows Off when Windows refuses it.

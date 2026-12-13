## What's new in Rust Desktop Icons 1.5.1

### Improvements

- **Update offers wait for your game:** when a new version comes out while you play or present in full screen, the offer waits until you are done.
- **Failed updates are reported:** if an update cannot be installed, the app says so the next time it starts.

### Fixes

- **Win+D shows the desktop again over full-screen games** and other full-screen windows (issue #7).
- **Files moved to another drive are safer:** an interrupted copy no longer leaves a cut-off file under the real name.
- **Automatic sorting waits for files still in use,** such as a file being copied or a recording, instead of showing an error, and no longer moves a new folder while you name it.
- **Undo (Ctrl+Z) undoes the right thing:** after deleting or pasting files it no longer undoes an older action, a note keeps the text you typed, and a file renamed on its way in gets its name back.
- **Documents and folders in a Games folder** are no longer sorted as games.
- **Age rules no longer send files back and forth** between two tabs.
- **A new fence no longer takes the place of a deleted one** when you restore a saved layout.
- **Offline folders stay marked as unavailable** when you switch tabs, and the tab you look at loads first.
- **Fences keep their size** when you change the display scale.
- **More reliable:** pasting text into a note, the filter after adding a tab, shortcut capture in Settings, language change and double-click on the desktop after sleep.

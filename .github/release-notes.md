## What's new in Rust Desktop Icons 1.6.1

### New

- **List of apps to open a file with (#11):** in the short context menu, Open with lists the apps that open this type of file, with their icons, and Choose another app… opens the Windows list.
- **Animations of icons, tabs and menus (#11):** icons react to the mouse, the active tab glides and menus fade in; they follow the animation setting of Windows.
- **Switch for each animation:** a new Animations page in the settings (Appearance) turns each one on or off, or all of them at once, and sets the unroll speed.

### Improvements

- **Better use of memory:** the app gives back the memory used by the settings and menus once they are closed, and loads the Windows menu extensions only when the mouse enters a fence.
- **Notes kept when you uninstall:** each note is saved as a text file on the desktop, like the files of the fences, even if another program holds a file.
- **Notes in Arabic and Hebrew:** they are written from the right, and the caret, the mouse and the selection follow the text.
- **Name rules with several patterns:** one rule takes a whole list, such as `*.pdf;*.docx`, and turns automatic sorting on if it was off.
- **Files dragged out of an archive:** they are copied into the fence instead of getting a shortcut to a temporary file.
- **Safer import:** a configuration from another PC asks before it connects to the servers its portals point to.
- **Smoother touchpad scrolling:** a slow two-finger scroll now works in fences, settings, menus and lists.
- **Translations reviewed:** hundreds of texts corrected in the 25 languages.

### Fixes

- **Program dropped on another program fixed:** it goes into the fence instead of starting the program under the mouse. A document dropped on a program still opens with it.
- **Selection after a right-click fixed (#11):** an icon no longer stays selected once its menu is closed.
- **Icons of pinned commands fixed (#11):** a command pinned to the short menu keeps the icon it has in the Windows menu; those pinned with 1.6.0 get theirs back the first time you use them.
- **Fences placed on the right or at the bottom fixed:** they stay against their edge when the screens, the taskbar or the scaling change, get their exact place back when a bar only shows for a while, and Duplicate puts the copy next to the fence.
- **Mouse and touchpad fixed:** a quick tap or a long press is no longer taken for a drag, a right-click aims at the icon it was made on, a fence let go while the mouse still moves stays where it was let go (an icon too, on Windows 11), and a click that barely moves no longer changes the sort order.
- **Portals fixed:** a portal to a drive plugged in later shows the changes of its folder again, like a folder deleted and made again, keeps the order of its icons while the drive is away, and a slow network share no longer holds back the other tabs of its fence.
- **Automatic sorting fixed:** it leaves alone a download in progress, a folder shown by a portal, a OneDrive file that is only online and a file the filter of its tab would hide. A folder with an open file is sorted once that file is closed, and a file moved by an age rule, then brought back with Ctrl+Z, stays where you put it back. It also works when the Desktop, on a network share, is only ready after you sign in.
- **Filter of a tab fixed:** Filter files also applies to files kept on the desktop, and moving an icon keeps the order of the files the filter hides.
- **Second screen fixed:** the Glass theme and the wallpaper color follow the picture shown on that screen.
- **Rolled fences fixed:** an open one can be made smaller, stays open while you select or resize in it, and no longer jumps when you drag it during its animation.
- **Fences moved as a group fixed:** Escape puts the whole group back in place.
- **Renaming fixed:** changing tabs keeps the extension, and a message that appears no longer applies a half-typed name.
- **Icons taken out of a fence fixed:** dropped on the Recycle Bin or on a folder of the desktop, an icon goes into it instead of landing next to it, and it is moved instead of copied when the Desktop is on another drive.
- **Files kept on the desktop fixed:** they keep their place when the Desktop folder moves to another drive or when Office saves over them, and files that leave a fence, or a deleted fence, show up at once instead of staying hidden under another one.
- **Undo (Ctrl+Z) fixed:** it follows files renamed several times, takes back the last action even while a message is open, and says when a file cannot be put back.
- **Drives and network shares dropped in a fence fixed:** their shortcut gets the right name.
- **Notes fixed:** Ctrl+Z undoes words instead of letters, an emoji is erased in one go, and numbers above 9 are no longer cut in lists.
- **Keyboard fixed:** after a menu or Ctrl+Z, keys go to the fence, and after a peek at the desktop, to the program you were in. A message that opens no longer takes the letters you type, Alt+F4 cancels a message or a question, and an emoji can be typed in the filter and the search.
- **Crash on long filter lists fixed:** the filter window no longer closes the app, and scrolls when there are many filters.
- **Other fixes:** a file released quickly goes where it is released, a system icon and files dragged together all move, deleting a file elsewhere no longer reloads every fence, a cancelled update is no longer offered again right away, and an 11th layout no longer replaces the oldest one.

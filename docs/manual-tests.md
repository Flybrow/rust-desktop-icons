# Manual checks before a release

Everything else is covered by `cargo test` and the E2E examples (run them in Windows Sandbox, see CLAUDE.md).
These need real hardware the Sandbox does not have. Tick them on the release build installed from the MSI.

## Several monitors and mixed scaling (e.g. a 100 % landscape screen + a 150 % portrait screen)
- [ ] A fence on each screen keeps its size and position after a restart.
- [ ] Dragging a fence from one screen to the other: icons and names change size once, nothing blurs, snapping guides line up.
- [ ] Settings, search, what's new and the update popup open on the screen under the mouse, at the right size; moving them
      to the other screen re-fits them (no cut-off text).
- [ ] Unplug the second screen: its fences come to the main screen. Plug it back: they return where they were.
- [ ] Same with Settings → Behavior → Desktop → When the screen changes = **Don't adjust**: fences of the unplugged screen still come to the main screen.
- [ ] Change the resolution or the scaling of one screen: fences follow (Settings → Behavior → Desktop → When the screen changes).
- [ ] Right-click menus and submenus of a fence on the second screen open above other windows.
- [ ] Ctrl+wheel, then the wheel, in a fence of pictures dragged to a screen with another scaling: thumbnails are redrawn sharp.
- [ ] Two grouped fences, one per screen with different scalings: dragging one moves the other by the same distance, neither changes size.
- [ ] A question (delete a fence) dragged by its header to the other screen re-fits: its text and its Yes/No buttons stay inside it and answer to the mouse.

## Windows 10 (22H2)
A Hyper-V VM (Quick Create → "Windows 10 MSIX packaging environment", local account) runs the E2E examples and these checks;
drive it with PowerShell Direct and the Hyper-V WMI keyboard/mouse/thumbnail (`Msvm_Keyboard`, `Msvm_SyntheticMouse`, `GetVirtualSystemThumbnailImage`).
- [x] Win+D and the taskbar "Show desktop" corner: fences stay visible (Explorer moves the desktop view into a WorkerW raised above every window); pressing again puts windows back above the fences.
- [x] Install, update from the previous version, uninstall: same results as `msi.ps1` in the Sandbox.
- [x] Virtual desktops: "Show on" lists the desktops; switching desktops shows/hides the bound fences.
- [x] The desktop right-click entries "Create an RDI fence" and "Create an RDI portal fence…" work.

## Look at 125 % or 150 % scaling
The E2E examples are DPI aware (`support::aware`, `support::scale`); the suites pass in the Windows 10 VM at 125 % (1920x1080), run as a normal user.
- [ ] Ctrl+wheel through every icon size: icons stay sharp (no blur, no jagged edges) at every step.
- [ ] Ctrl+F in a fence: the search field, its hint, the caret and ✕ are aligned in the title bar; the caret blinks.
- [ ] A rolled fence with Large corners: all four corners are round, nothing square shows behind them.
- [ ] A small screen with a high scaling (1366x768 at 125 %, 1920x1080 at 175 %): the settings window fits the screen, every
      page of its side menu shows and opens on a click anywhere on its line, and long pages scroll with the wheel and the keys.

## Mode Automatic
- [ ] Switch Windows between light and dark mode (Settings → Personalization → Colors): the settings window, menus and
      fences that use the default color follow at once, without restarting the app.

## Privacy mode with two screens
- [ ] Reveal "When the desktop is in use": clicking the desktop of either screen shows the fences' content, clicking a window masks it again.

## Full-screen games (issue #7; the Sandbox only has borderless windows)
- [ ] In a real game in exclusive full screen and in borderless full screen: Win+D shows the desktop with its fences, Win+D again (or Alt+Tab) brings the game back.
- [ ] Windows 10 VM: the same with a full-screen window, and a click on a fence never brings it above an open window.
- [ ] An automatic update offer that arrives during the game waits until the game is closed.

## Daily use for a day
- [ ] After a few hours: no lag when hovering fences; Task Manager shows memory roughly stable (well under 100 MB).
- [ ] Sleep / resume and lock / unlock: fences are still there and drawn.

## Keep files on the desktop (icons hidden inside Explorer)
- [ ] Windows 10: pinned icons disappear from the desktop (no stack in the bottom-right corner), F5 does not show them.
- [ ] Two screens: pinned icons placed on the second screen are hidden too; a loose icon dragged between screens never shows them.
- [ ] Microsoft Defender / SmartScreen does not flag the app or `%LOCALAPPDATA%\RustDesktopIcons\hook\rdi_hook-*.dll`.
- [ ] Update to a newer version while the mode is on: icons stay hidden; after the next Explorer restart only the new DLL is left in `hook\`.
- [ ] Windows on ARM: the mode still works through the stack fallback (no ARM64 DLL).

## OneDrive (the Sandbox has no OneDrive account)
- [ ] With the Desktop backed up by OneDrive (Known Folder Move) and the mode off: the first start asks once to keep files on
      the desktop; **Yes** turns the mode on and fenced files go back to the Desktop folder, still shown in their fences;
      **No** keeps things as they are and the question never comes back.

## Opening items like File Explorer
- [ ] File Explorer → Folder options → "Single-click to open an item": a fence set to "Like Windows" opens icons with one
      click; switching the option back to double-click applies without restarting the app.

## Short context menu and pinned commands (the Sandbox has no third-party shell extension)
- [ ] With Notepad++ (or 7-Zip) installed: **More options…** → right-click **Edit with Notepad++** → **Pin to the short menu**;
      the short menu then opens the file in Notepad++, and an entry inside a submenu (7-Zip → Extract here) works too.
- [ ] A PC with a very long Windows menu: the short menu opens without the delay of the full one.
- [ ] A PC with an NVIDIA driver: right-clicking a shortcut or an exe in a fence opens the Windows menu as fast as on the desktop
      (`assets/app.manifest`; `RDI_PERF=1` logs `menu.ready`).

## Side bars with Chinese, Japanese or Korean titles (the Sandbox has no CJK font)
- [ ] A vertical fence titled e.g. "文件夹" shows upright characters, top to bottom, none overlapping; "Tools" stays rotated.

## Portal to a USB stick (the Sandbox has no removable drive)
- [ ] A portal showing a folder of a USB stick: unplug it ("Folder unavailable"), plug it back, then copy a file into that folder with File Explorer: the fence shows it at once.

## Wallpaper Engine (animated desktop)
- [ ] With Wallpaper Engine running, a fence using **Glass** or **Color from wallpaper** shows the live wallpaper (not the static Windows fallback blue).
- [ ] Moving a Glass fence from a bright part of the live wallpaper to a dark part (or left vs right) changes the frosted look to match what is under the fence now.
- [ ] Capture cost on a large desktop is acceptable when fences redraw (full desktop host shot on a worker, cropped per fence). Glass follows Wallpaper Engine animation in well under a second; a still wallpaper does not keep redrawing.

## Glass theme
- [ ] Two screens, one picture each or one picture over both (every fit: fill, fit, stretch, tile, center, span): a glass fence and a fence colored by the
      wallpaper on each screen follow the picture behind them, and moving one to the other screen redraws it (`audit20_e2e -- --only wall` covers one case).
- [ ] Change the wallpaper (and with a slideshow): glass fences follow it; names stay readable on a very bright and on a very dark wallpaper.
- [ ] A glass fence with the bar at the bottom (near the bottom edge): switching tabs does not make it jump.

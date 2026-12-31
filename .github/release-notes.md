## What's new in Rust Desktop Icons 1.7.2

### New

- **New kind of fence for your photos:** a fence shows one photo, several, or a whole folder one after the other, in oak, walnut, painted wood or glass, with a white border or like an instant photo. Your files stay where they are, and a logo (PNG, SVG) keeps its transparent background.
- **New kind of fence for your videos:** a fence plays your videos, with controls that appear under the mouse, and resumes them where they were. One click keeps a video above your other windows, as small as you like, or fills the screen with it.
- **New kind of fence for cameras and live streams:** a fence shows an IP camera (RTSP or MJPEG) with as little delay as possible, a live stream, YouTube or Twitch. The login of a camera is stored encrypted on your PC.
- **Open a photo or a video in a fence:** right-click the file in File Explorer, then Open with Rust Desktop Icons. The link of a stream opens the same way.
- **Background photo in your fences:** the picture you choose shows behind the icons, as faint as you like. It is in the settings, Appearance → Fences, or in Customize… for one fence only.
- **Animated wallpapers supported:** the Glass theme and the color from the wallpaper follow a wallpaper that moves, such as those of Wallpaper Engine. Nothing runs while the fences are covered, and an option on the Animations page slows this down to once a minute.
- **Create a fence with a right-click on the desktop:** icons, folder, note, photos, slideshow or camera, every kind of fence is there, as in the New menu of Windows, the tray icon and the menu of a fence. On Windows 11, this entry is under Show more options.
- **Create a fence by drawing a box:** drag it on the desktop with the right mouse button, then click Create a fence: it takes the place of the box, with the icons that were inside. The arrow beside it offers the five other kinds, and an option on the Desktop page of the settings turns this off.
- **Options to hide the app:** in the settings, on the General page, one takes it out of the right-click menus of Windows, the other hides its tray icon.

### Improvements

- **Name a new fence right away (1.7.2):** the title of an icon fence is selected as soon as it is created, so you only have to type. Enter keeps the name, Esc leaves the default one.
- **Smoother fences:** a rolled-up fence opens without a hitch, whatever the tab, and stays much steadier while the PC is busy. Under the mouse, only what changes is drawn again, at least five times faster than before.
- **Clearer tray menu:** each kind of fence has its icon and one line that says what it is for, and the menu only keeps what you use every day.
- **Animations even if those of Windows are off:** the settings tell you that Windows turned them off, and any animation of the fences can still be turned on by itself.
- **New license, GPL-3.0:** Rust Desktop Icons stays free, and any program made from it must now stay open source too. Versions up to 1.6.1 stay under the MIT license.

### Fixes

- **Light menu in dark mode fixed (1.7.2):** the Windows menu of an icon is now dark when the app is dark, and light when it is light.
- **Empty photo fence when the PC starts fixed (1.7.1):** a fence that shows a photo, a slideshow or a video could stay empty when the PC starts, when File Explorer restarts or when the screens change, until the app was started again. Your files were never touched.
- **Duplicate fences when the PC starts fixed:** each fence could open two times, one copy exactly over the other, and a deleted fence then left a copy on the screen that could not be moved or clicked. Each fence now opens once.
- **Show desktop (Win+D) fixed:** it works again after a click in a fence: the desktop shows even over a full-screen window, a second Win+D brings your windows back, and every fence comes with the desktop, not only the first one.
- **Fences too dark at the edges of the screen fixed:** with the Glass theme, a fence against an edge is no longer darker.
- **Open file location fixed:** with another file manager than File Explorer, there is no wrong Folder unavailable message any more, and the fences no longer freeze while the other program opens.
- **Use without Windows Explorer fixed:** Choose another app… opens a whole window in the middle of the screen, and a double-click on the empty desktop hides and shows the icons again.
- **Folder left open in a fence fixed:** with the option Back to the start when clicking elsewhere, it also closes when you go from the settings to a program whose window had opened in the background.
- **Misplaced new fence fixed:** it appears under the mouse instead of just above it.

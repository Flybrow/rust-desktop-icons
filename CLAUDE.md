# Rust Desktop Icons

Open-source Fences 6 alternative for Windows 10/11: customizable desktop rectangles ("fences") that hold icons.

## Primary rule (non-negotiable)
- **No god files**: one responsibility per module. When a file mixes concerns or grows past ~250 lines (data tables like
  `i18n/table.rs` excepted), split it into a folder module (`foo/mod.rs` + focused files) before adding more.
- **Strict DRY**: any logic written twice is factored (helper fn, shared const, `App`/`win` method). Check existing
  helpers (`win/`: `register_with`, `progman`, `keep_bottom`, `work_area_at`, `wheel`, `typed`; `App::fence_of`,
  `Config::fence`, `app::edit`/`app::change` (mutate + save + report), `fence::update`, `layered::popup` (themed popup
  windows: open (sized for the target monitor's DPI)/show/hit/resize/paint/follow_dpi), `tray::timers` (every tray timer
  id + `set`; `trim_soon` gives freed heap back to Windows 10 s after the last menu, settings window, dialog or folder load), `win::edit_popup`/`take_text` (popup text box, used by fence rename and `prompt::ask`), `win::literal` (escapes `&` in any
  menu text), `win::pump(msg, alive)` (message loop of a drawn menu or list, over once `alive` says no), `win::dragged(h, screen)` (the only caller of `DragDetect`, which also says yes after 500 ms without a move: a press already released, or held without moving, is a click), `win::message_pos` (where the mouse was for the message being handled; `cursor_pos` is where it is now: a release or a drag must use the first, or a fast mouse drops things past their target; `drop_pos` for the end of an OLE drag: Windows 10 drops where the mouse is now, and `GetMessagePos` may still say where the drag began), `win::Click` (`again`: the second click of a double click, never a choice in a list the first one just opened), `win::quitting`, `domain::pick::notches` (wheel deltas to whole steps), `win::bitmap` (`Pixels`, `read`/`take`/`make` 32 bpp DIBs, `icon` from an HICON, `real` skips HBMMENU_* values; drawn menus show an entry's MIIM_BITMAP when it has no glyph), `store::locked` (open read-only, share-read only, + bytes), `grid::floored` (floor that only grows while kept), `domain::cluster` (one drawn character: every caret step, erase and cut goes through it), `win::wheel_px` (wheel to px, keeps the remainder of slow touchpad steps), `popup::offer` (show a window of ours without taking the keyboard from someone typing: `fence::typing`, `message::typing`, `search::active`), `win::front`/`activate`/`visible`/`ours`/`free_mouse` (`win/zorder.rs`: never the raw calls), `win::silent` (start a program without a console window: a plain `Command` run from a process without a console opens a Terminal window, 12 per `cargo test` before), `store::list` (a folder's paths; a listing cut short is an error), `shell::icons` (every icon drawn, resting and moving caches)) before writing new code.

## Stack
Rust 2024 (stable: 1.98 locally, CI follows the latest, 1.100 at the last fix), `windows` 0.62 (raw Win32/GDI), serde/serde_json, ureq 3 (rustls), sha2, unicode-bidi + unicode-segmentation (notes, emoji). MSI via WiX 5.0.2. The CRT is linked statically (`.cargo/config.toml`, `+crt-static`):
the exe must never import `VCRUNTIME140.dll` (a clean Windows does not have it; the MSI ships only the exe).

## Commands (verified)
- Test: `cargo test --workspace` (the `hook` crate has its own tests) — single: `cargo test grid_layout`
- Mutation testing (host only, unit tests, ~2 h for all pure code): `cargo mutants --jobs 3 --timeout 90 --file src/domain/<f>.rs ...`;
  `--iterate` re-tests only the previous survivors. Coverage: `cargo llvm-cov --summary-only`.
- Lint / format: `cargo clippy --workspace --all-targets -- -D warnings` / `cargo fmt` (CI: `fmt --check`, clippy and tests with `--workspace --locked`, `cargo audit`)
- Build: `cargo build --release`
- MSI (local): needs WiX 5.0.2 (`dotnet tool install wix --version 5.0.2`) + `wix extension add -g WixToolset.UI.wixext/5.0.2 WixToolset.Util.wixext/5.0.2`:
  `wix build installer/main.wxs -d Version=0.1.0 -arch x64 -ext WixToolset.UI.wixext -ext WixToolset.Util.wixext -o target/rdi.msi`
- Release: bump `version` in Cargo.toml, write the changelog in English in `.github/release-notes.md` and in French in `.github/release-notes.fr.md` (release body + both embedded in the exe, shown once after an update by `whatsnew.rs`, whose test requires the version in the title), commit, push tag `vX.Y.Z` → `.github/workflows/release.yml` builds and publishes MSI + `.sha256` (the update popup shows `.github/release-notes.<lang>.md` read from the tag on raw.githubusercontent.com
  for the languages in `release::TRANSLATED` (add one there with its file), else the English release body: `Release::notes_in`).

## Layout
- `src/domain/` pure logic, all unit-tested: `model.rs` (Fence/Tab; `Fence::bar`/`strip`/`rect`: logical bar height, the bar of a given window rect, the stored rect), `look.rs` (Look: colors, icons, names, title bar, wallpaper, thumbnails,
  `Corner` radius 0/4/6/8/12/16 px, `corners` one per corner (top left, top right, bottom right, bottom left as seen on screen; `set_corner` keeps `corner` alone when all four match, `radii`; `Side::bar_radii` turns them for a side bar's rotated frame, drawn with `render::Radii`), `glass`: Glass theme, opacity 10-100 % (`PERCENTS`, `MIN` = 10 %; Glass fades its frost below 30 %: `frost::veil`),
  `borderless`: "No title area" (issue #5): an open, non-rolled fence reserves no bar (`layout::borderless`, `chrome` without the bar, `Geo.over`: the body is the whole window); resting 250 ms on the bar-side edge (`peek::REVEAL` timer, `View.arm`) sets `View.reveal`; with room on that side of the work area (`Side::room`, issue #10) the window grows by the bar outside the fence (`View.out`, `layout::outside` adds it in `shape`, `origin` shifts the window, `persist` strips it with `Side::strip`, `layout::rest` keeps the wallpaper sample on the resting footprint, `apply` moves it in one `UpdateLayeredWindow`), so the icons never move or get covered; a fence dropped
with its bar outside against the work-area edge (`Side::glued`) keeps its body there and the bar goes over the icons (`persist`), so no gap is left once it hides; without room the bar is drawn over the icons; it hides once the mouse leaves the bar and the edge; `Geo.bar` is 0 while hidden, so tabs/caption hit tests ignore it), `theme.rs` (`Theme` Dark/Light/Auto, `Config::retheme` swaps only the default fence color),
  `history.rs` (undo steps: config before + file ops, nesting, cap 20, `rebase` so an undo is never recorded, `pause`/`cut`/`unpause`: a step whose message or native dialog is up waits (`undo::paused`; `undo::apart`, the automatic passes, works the same way), what is done meanwhile is a step of its own; tests in `history_tests.rs`), `config.rs` (Config, `sanitized`: the legacy `Tab.recycle` becomes `Tab.system`), `kind.rs` (file types + game
  shortcut detection for rules: store markers and `Games`/`Jeux` folders (`is_game`), or `known`: the exe, its folder or the folder above one
  Windows Game Bar recorded (`shell::games` reads `HKCU\System\GameConfigStore\Children`); a shortcut's own target kind comes before Apps (`candidates`; game evidence counts only for program or store targets, so a
  document or folder inside `Games` is not a game); `Kind::Other` = "Everything else", the inbox rule `Config::rule_for` falls back to),
  `order.rs` (per-tab sort + custom order, `Tab.desc` reverses any sort but Custom; gaps (issue #10): `|space|N`/`|line|N` names in `Tab.order` (no file
  name can hold `|`) are empty spaces and separators, loaded as items with `icon` -1 only while the tab sorts Custom (`loader::gap`), `add_gap`, `keep`
  puts them back where they were after a sort change, and the names a tab's "Filter files…" hides after a move; they never reach shell calls or search hits (`search/hits.rs`): `select::selection` leaves them out, `select::gaps` lists them),
  `motion.rs` (micro animations, pure: `Fx` per-item effects `Kind` Press (icon held at `PRESSED` while the button is down, springs back), Launch (halo of the icon grows and fades), Hover (tile fades in, icon lifts 2 px while hovered), Select (tile grows in), Arrive (new file pops in when a reload adds items to the same tab), `tab_at` (active tab mark glides, `TAB_MS`), `MENU_MS`; `fence/fx.rs` starts them only when `app::moves(Motion)` says so (`motions.rs`: one `Motion` per animation, the ones turned off are listed in `Config.still`; the old `roll_ms` 0 becomes four of them; `Config::any_moves` drives the "all" switch; each start logs its mark `fx.<motion>`, `Motion::mark`; `App::moves` also asks `win::animations`, SPI_GETCLIENTAREAANIMATION, except for Roll/Size/Fade, which take their time from `Config::motion_ms`; every new animation needs its `Motion`, its row on the Animations page and a check in `audit21_e2e` `motion`), runs them on the pacer (`fx::tick` renders, `fx::settle` leaves the pacer once no slide, roll or effect runs) and `paint/compose.rs` + `marks.rs` draw them (scaled/lifted icons, halo blended into the icon layer, faded tiles); a second tab switch glides on from where the mark is (`tab_at` takes a float start); an unroll reuses the cached frame unless `fx::gliding`; the Launch halo starts after `shell::open` returned (perf mark `opened`), `WM_FRAME` marks `frame`; drawn menus open at once, fade in and slide 10 px over 220 ms (`Level.born`/`home`, `FADE` timer; hit tests and `menu.items` use `Level::rect` = the resting place)),
  `slide.rs` (live reorder: `live` = the order while dragging (the dragged items take the place under the cursor, `grid::Flow::slot` = last after
  the end), `restore` on cancel, `Slide` glides each item from where it was drawn (`MS`); `fence/slide.rs`: `begin`/`over`/`commit`/`cancel`
  reorder `View.items` during a gap drag (`select`) or an OLE drag of a fence's own icons (`target.rs`: DragEnter/Over/Leave/Drop), the order is
  saved only on drop (`arrange::keep`) and only if the icons that were there changed places (`slide::unmoved`: a file that lands meanwhile is no new order), frames come from the pacer (`slide::tick` before `anim::tick`, which leaves the pacer only when no slide runs)),
  `short.rs` (short context menu: `Config.short` on/hidden `Entry`s/pinned `Command`s (a shell verb or the menu text path, `clean` drops accelerators),
  `Entry::edits` hidden on locked icons, `fits` the selection), `faces.rs` (custom icons: `Config.faces` path → icon file + index, `reface` follows renames
  and app moves (every `store::move_named` calls `app::refaced`; the icons inside a moved folder follow it; `Config::repinned` does both the order and the icon of a pinned file Explorer renamed), `expand` for `%vars%` in picked icon paths; the loader draws them through `shell::face` = `Shell_GetCachedImageIndexW`),
  `columns.rs` (per-tab view `Mode` Icons/List/Details/Tiles/Content (`Fence::zooms`: Ctrl+wheel changes the icon size in the first two only, never on a note): `Tab.view` None follows `look.list`; Details columns:
  `Tab.columns` None = defaults, Name is implicit, first and takes the rest; `spans`/`edge`/`resize`/`toggle`, `click` sorts then reverses), `anim.rs`, `grid.rs` (`Flow`: item positions with `Align` left/center/right,
  last row included; `cw` is the column width (`Cell.w`: the icon cell, 260 px tiles, or the whole grid width for List/Details/Content); build it with
  `fence::layout::flow`, which mirrors the alignment for right-side bars), `vertical.rs`
  (vertical title layout: a title with ideographic characters stacks every character upright top to bottom, `column` keeps one
  space per run and ends a cut title with "…"; Latin-only titles stay rotated sideways), `icons.rs`, `color.rs`, `zone.rs`,
  `snap.rs` (screen edges, other fences' edges and equal spacing -> `Guide` lines, icon-grid sizes `grid_len`),
  `screens.rs` (monitor setups: `Screen.dpi` (0 in old configs), `docked`: a fence against the right or bottom edge keeps that edge when the taskbar, the scaling or the screens change (`settle` for a fence kept where it is, `scale` for a scaled one); `Config::adapt` keeps / scales / restores a per-setup `Layout`, setting `screen_adapt`; `stranded`/`reach`: a fence on
  no current screen is clamped into the nearest work area, whatever the setting),
  `layouts.rs` (`Layout`, named `Snapshot`s from the tray menu, `Config::restore` scales them to the current screens,
  at most `SNAPSHOTS` = 10, an 11th is refused with `T::TooManyLayouts`; `Config::duplicate(id, &Around)` + `beside`: copy of a fence next to it as it is drawn (`fence::around`: footprints, margin, bar), else the nearest free spot, never over another fence; new ids, no files/pins/system icons/group),
  `wallpaper.rs` (how Windows lays a picture on a screen: `Fit`, `drawn`, `at`; `beyond`: does an area reach another screen than the primary), `pace.rs` (`Pace`: when a changed folder is read again: 150 ms, never later than 1 s, and less and less often (up to 10 s) while a file is only rewritten and nothing shown changes),
  `cluster.rs` (grapheme clusters over `[char]`), `bidi.rs` (`levels`, `Order`: caret places and drawn pieces of a row that holds Arabic or Hebrew),
  `compat.rs` (`known`/`or_default` deserializers: unknown enum values written by a newer version are dropped or
  defaulted instead of rejecting the whole config; use them on every config enum field; `int`/`index`/`text` clamp odd numbers and
  null titles), `ids.rs` (id generator that never wraps to 0, `sanitize_ids`: unique tab ids across fences, at most `TABS` = 64 tabs
  per fence (`Fence::add_tab` refuses more: per-tab messages must stay below `WM_LOADED`)),
  `stack.rs` (pure plan for "keep files on the desktop": hidden stack cell, icons to hide/show and where, `row` for drops),
  `inherit.rs` (look inheritance: `Fence.custom` lists the `Field`s changed on that fence; `Config::inherit` copies every
  other field from `Config.look`, run on load (legacy configs: fields that differ from the default become custom) and after
  any Settings change; per-fence edits must go through `Fence::set(field, ..)` (`Config::restyle(id, edit)` marks every field an edit changed,
  `own`/`unset` for one field); `reset_look` clears overrides; a legacy `Field::List`
  override becomes the `view` of the fence's tabs and is dropped, so `look.list` is only the default view for tabs without one),
  `hotkey.rs` (`Hotkey` mods/vk + label, reserved system combos rejected, `Slot` peek/search/hide all/new fence/settings:
  all configurable, never equal; `Config::key`/`set_key`/`sanitize_keys`),
  `matching.rs` (`glob` name patterns, `NameRule` (several patterns separated by `;`, checked before kind rules; `Config::add_name_rule` also turns automatic sorting on), per-tab `Expire` age rule (`loops_back`: a rule chain that leads back to its source is refused), `Config::targets`/`place_name`),
  `groups.rs` (`Fence.group` + `mates`/`group_with`/`ungroup`, `immovable`: a locked fence holds its whole group in place; virtual desktops: registry GUID parsing, `Fence::shown_on`),
  `backup.rs` (`Config::import` keeps this PC's fields and prefs, `strange_servers`/`without`: the portals of an import that point at servers this PC does not use are asked about first, `rewind` (undo) restores prefs too; both list orphan tabs to empty and system icons to restore;
  exports carry `machine` (SHA-256 of MachineGuid, never the raw GUID): an export from another PC gets fresh fence/tab ids, this PC's
  orphan folders are not emptied and `app::recover` brings them back),
  `search.rs` (accent-folding ranking, `keep` for the live filter, result place label, double-click test),
  `privacy.rs` (`Privacy`: privacy mode, what to mask and when to reveal (hover / desktop in use / never) -> `Mask`; the fence render
  draws gray bars for names, plain squares for icons and dots for titles; `visibility/privacy.rs` follows the foreground window for
  the desktop reveal; hover reveal and portals (magnifier) re-render on mouse enter/leave, plain fences still do not).
  `press.rs` (`Click` System/Double/Single in `Look.click` (inherited, `Field::Click`): System follows File Explorer's single-click option
  (`shell::single_click`); `Press::then`: Open (single click, no Ctrl/Shift), Rename (a second click on the name of the only selected icon of
  a fence that already had the focus), else Select; `double_opens`; `locked_verb`: shell verbs refused on locked icons; `may_move_files`: shell verbs
  after which the undo history ends (`undo::forget`)).
  `note/` (note tabs: `Tab.note` Some = the tab holds text, no folder; `Tab::files` is the test for tabs that hold files (not a portal,
  not a note) used by rules, Move to, keep mode, deletion; `clean` keeps lines, caps `MAX` chars; `doc/` rich text stored as light
  markup: line marks `# `/`## `/`- `/`1. `/`[ ] `/`[x] `, inline toggles `**` `*` `__`, `{#bbggrr}`..`{/}` colors (COLORREF), `\` escapes;
  `{f|Name}`..`{/f}` font and `{s|pt}`..`{/s}` size runs (`Style.font` is an interned id: `fonts::id`/`name`), and a first line `{note|Name|pt}` for
  the whole note (`Doc.font`/`size`); `fonts.rs` (default Comic Sans MS 12 pt, else Segoe UI: `app::note_font`; recommended list, font menu, sizes in points);
  `wrap.rs` lays rows out with per-character ascents/descents (`Shape`): a row is as tall as its biggest text, runs share `Row.base`, and a row that starts with Arabic or Hebrew is written from the right (`Row.rtl`, `Row::pieces`, `covered`);
  word wrap + caret/hit/selection geometry from per-character advances; `edit/` the `Editor`: `set_font`/`set_size` (selection, else the whole note), insert, Enter continues lists,
  Backspace drops a mark, styles on the selection or pending for typing, blocks, tasks, words, undo/redo grouping typing, `MAX`),
  `recover.rs` (`Config::orphans`/`recover`: non-empty `fences/<id>` folders no files tab uses (a note or portal never owns a folder; files tabs
  keep their id over them in `sanitize_ids`) come back at startup in a
  "Recovered files" fence, `app::recover` + `store::filled_dirs`; `Config::gather(tabs, at)` builds those fences, also used by a foreign import in keep mode to keep this PC's pinned tabs). Test-only: `upgrade.rs` loads real configs of every
  released shape (`fixtures/v*.json`, add one when the config format changes), `props.rs` proptest invariants (grid,
  keyboard steps, note markup round trip, bar sides, screen scaling, `beside`, snapping, globs, search, random/damaged JSON configs: unique fence/tab ids,
  `sanitized` idempotent).
- `store/` persistence (`mod.rs`, `path.rs` names, long paths and renames that never overwrite (`rename_new`/`put_new`), `files.rs` moves and emptied folders, `copy.rs`: a cross-volume copy never follows
  reparse points, is staged under `<name>.rdi.part` and renamed once complete (an interrupted copy never leaves a truncated file under the real
  name; `drop_parts` deletes leftover `*.rdi.part` (`PART`) in fence folders at startup, `link_into` saves under one too), and deletes a source only once `settled` has flushed every copy to disk (up to 16 threads) and only if
  unchanged (a source folder that got new files meanwhile is reported); `busy` (sharing/lock violation); `tab_dirs`/`evacuate` report read errors, uninstall deletes only known
  app files (`remove_app_files`); tests in `tests.rs`; `Config::parse` accepts a UTF-8 BOM; `tab_dir`: portal path or `fences/<tab id>`); `i18n/` (`mod.rs` logic, `keys.rs` the `T` enum, `table.rs` 25 languages);
  `backup.rs` export/import of the config JSON (file dialogs in `shell/pick.rs`; import confirms; `adopt` empties orphan tab folders to the desktop and rebuilds, shared with undo; it re-applies theme, screens and privacy, and autostart/updates only when they changed);
  `undo.rs` (`step(|| action)` around every user action entry point (Ctrl+Z restores configs but keeps each fence's current tab: `history::keep_tabs`; a tab switch alone is no step); fence/tray menus, drop, keys, moves, settings acts, prompts, rules;
  `store::move_into`, `link_into` and item renames note file ops (`Op::Copied` for a file copied in: undone only while the copy is unchanged, and to the Recycle Bin, `shell::recycle`; `Op::Lasting` through `undo::seal` for a part that cannot be undone, such as a folder copied from an archive: the whole step and the ones before it are dropped, never undone in part); `undo()` moves files back in reverse (`revert`, unit-tested: never overwrites, skips what is gone, reports locked files) then `adopt(rewind)`; Ctrl+Z via `undo::shortcut`; a file renamed on its way in gets its own name back (`store::move_named`);
  shell operations we cannot revert (delete, paste, recycle, Public-desktop transfer, a drop File Explorer performs on a folder inside a fence, a drag out that Explorer moved) call `undo::forget`; a note being edited is split from
  the steps recorded meanwhile (`History::under_last`/`under_open`, `fence::note_edits`), so undoing a move never rewinds its text; `fence::settle_edits` saves the note or name being typed before a menu's step opens, so the Undo it offers takes that back first);
  `update/` updater: `release.rs` (pure, tested: GitHub release JSON, versions, notes, checksum, progress), `net.rs` (trusted
  URLs only, streamed download with progress), `install.rs` (msiexec + relaunch chain; debug builds never install), `mod.rs` check/download (the MSI is saved as `<data>\installer\rust-desktop-icons-<version>-x64.msi` and re-checked after
  writing, then held share-read only (`store::locked`) until msiexec returns (msiexec accepts it, checked on Windows 10). Windows
  Installer records that folder as the install source, which repair and maintenance need (issue #5: error 1706 -> 1603 once the
  source, a %TEMP% file, was deleted), so `clean` only deletes installers of older versions (`release::stale`: older than the running one, in `installer` and %TEMP%)
  and uninstall removes the folder; `tray/updates.rs` deletes the file only after a failed install and ignores update checks while `INSTALLING`).
  `tray/updates.rs` drives it: auto (6 h) and manual checks open the themed popup (notes, Install / Later), download progress is
  coalesced (`LATEST` + `QUEUED`, never one message per chunk); a manual check asked during an automatic one gets its answer (`ASKED`), download/checksum failures say so (`UpdateDownloadFailed`). Debug `RDI_FAKE_VERSION=0.0.1` pretends to be old (E2E: `update_e2e`), `RDI_SLOW_DOWNLOAD=<ms>` sleeps after each 64 KB chunk (so the test can cancel a download on a fast network).
  An automatic offer waits while the user is busy (full-screen game, presentation: `SHQueryUserNotificationState`). msiexec logs to
  `<msi without .msi>.log` beside it; the relaunch gets the exit code (`--relaunch <code>`) and a failed install is reported at start (`update::failed_install`).
- `dialog/` themed popup (what's new, update available/progress, notices): `layout.rs` pure + tested, `paint.rs`, `mod.rs` state, `window.rs` proc (a click needs its own button down; closing it while downloading cancels the install);
  a 72 px header (`HEAD`: app icon from the exe resource through `layered/logo.rs`, title, "Rust Desktop Icons" under it, `Spec.badge` version pill);
  notes go through `update::notes::parse` (sections with a glyph by order (new, improvements, fixes) and their item count, one card per bullet:
  "Title" + its whole first sentence, never cut, so a note's first sentence must say what it brings, not a menu path; full notes behind "Read everything";
  `dialog/notes.rs` places lines and cards, a fade covers the bottom of the body while more is below);
  the body height is a whole number of lines with a scrollbar (thumb geometry: `domain/scroll.rs`, shared with fences and the settings window), and the dialog and the settings window re-fit their screen on
  WM_EXITSIZEMOVE/WM_DISPLAYCHANGE (a window moved to another screen of the same DPI gets no WM_DPICHANGED);
  shares the settings look through `layered/chrome.rs` (background, round close button, outline, and the dark/light `Palette` of the soft theme: slate / blue-gray `bg`, `card`, `tint` (accent tints: selection, icon pastilles, notes, reset pills), `accent` (toggles) chosen by
  `app/theme.rs`: Auto reads `AppsUseLightTheme`, the tray re-applies it on WM_SETTINGCHANGE "ImmersiveColorSet"). Fence lines/hover use
  `color::ink` of their own color, so light fences get dark ink.
  `rules/` desktop watcher + auto-sort (`mod.rs`; `ready.rs`: files younger than 10 s (a folder is as young as its youngest file, however deep), an empty file some program will fill (`reserved`: 10 min, then only while a download runs beside it) and files OneDrive only keeps online (`online_only`, never downloaded to be sorted); files or folders another program holds open (`store::held`) and everything while Explorer's rename box
  is open on the desktop (`hide::renaming`) are retried later (every 3 s, backing off to 60 s when the same files keep waiting: `retry_in`); a file that is only rewritten never pushes back a pass already asked (`wait_for`); a Desktop that is not there at the start is looked for every 60 s without any message (`bind`; `shell::known` asks for the path unverified, then checks the folder itself: Windows remembers for the whole process that a known folder was missing); a file is never sorted into a tab whose filter hides it (`Config::target_for`, `Tab::takes`), nor a folder shown by a portal moved (`Config::portal_in`); files that arrive during a pass stay unseen so the next pass sorts them; paths the app itself puts on the desktop (drag out, Ctrl+X, the Windows menu's Cut: `rules::expect_on_desktop`, `awaited.rs`) are expected with the source size + date (any folder matches: copies get a new date) and stay `awaited` for 10 min, so a pass before they appear cannot forget them and another file with that name is still sorted; automatic passes (`rules::run`, `age::run`) use `undo::apart` (their own step even while a menu step is open) and wait while a mouse button is down (`age::run` also while a name is being typed); `batch.rs` `Batch` is the shared mover (keep mode: one `keep::place`, so one save, per target tab; reloads only the fences it touched); both the user and the
  Public desktop are watched, Public items are sorted only in keep mode (moving them needs admin rights); `games.rs` classifies an item and
  keeps shortcuts that were not games when sorted, rechecked on the hourly `AGE` tick so a game sorts itself once Windows has seen it run),
  `rules/age.rs` age rules (tray timer `AGE`: 1 min after start, then hourly; debug `RDI_AGE_MS` shortens it; an item brought back to its tab (undo) is not taken again before it changes or the app restarts: `MOVED`); new desktop files Explorer drops under a
  fence are moved to a free visible cell (`Desk::uncover` with `fence::footprints`, never while a button is down); `prefs.rs` global prefs;
  `report.rs` errors: `report::alert` (dialog + `errors.log`), `report::later(tray, T, detail)` from a worker thread (`WM_REPORT` -> `report::received`), `report::tell` (information, no log), `report::cannot_start(T, err)`
  (a feature that cannot run: clipboard, drag and drop, auto-sort, hotkeys), `report::log`, panic hook and `SetUnhandledExceptionFilter` -> `crash.log` + `visibility::rescue`;
  `uninstall.rs` (`--uninstall`, run by the MSI on real uninstall only: moves every `fences/*` folder found on disk back to the desktop, never trusting the config,
  and deletes the app folder only once they are gone; notes are saved as text files on the desktop even when a file could not be moved, a `config.json.bad-*` is kept
  (`store::set_aside`), and `store::clear` renames a hook DLL Explorer still holds into %TEMP% so the folder goes).
- `src/keep/` "keep files on the desktop" mode (`keep_on_desktop`: `Config::default` on for new installs, a saved config without the field stays off): `mod.rs` toggle + migration both ways (`sync`) + `reconcile` (follows renames via file id),
  `migrate.rs` runs the migration (`sync`) on a thread and applies it on the tray thread (`WM_KEEP` -> `finish`); each file moved to the Desktop is first noted in `<data>/keep.journal` (`domain::pins::journal`), so a migration cut short (logoff, crash) is finished by `resume` at the next start (`keep::settle` deletes the journal only once the config holding the new pins is saved),
  `cloud.rs` (`offer_cloud`, at startup: a Desktop inside a OneDrive folder (`domain/cloud.rs` `synced`, roots from `shell::cloud_roots`: the
  `OneDrive*` variables and `HKCU\Software\Microsoft\OneDrive\Accounts\*\UserFolder`; debug builds read only `RDI_CLOUD`) asks once
  (`Config.cloud_asked`, kept by import/undo) to turn this mode on; E2E in `recover_e2e`),
  `place.rs` drop/paste/rules place files on the Desktop and pin them to a tab (a pin may stay outside the current Desktop when the Desktop folder changed: `stays`; `freed` brings it to the Desktop when it leaves a fence, `bring_back` when the fence or tab is deleted, then `rules::uncover_soon`; `rules::brought_back`: a file the app puts back on the Desktop (deleted fence, undo) is not sorted again and never stays under another fence; `keep::show_at` places icons at the drop point once Explorer lists them), `keeper.rs` hides pinned icons (3 s timer: `tick` skips the pass while the pins hash (`DONE`) and the hooked desktop view (`inject::same_view`) are unchanged), moves the icons whose pin was just removed out from under the fences (`uncover_freed`) and restores desktop flags (also the stack on exit: `keep::shutdown`).
  Preferred hiding (like Fences): `inject.rs` loads `hook/` (crate `rdi-hook`, cdylib built by `build.rs` with a nested `cargo build --release`,
  embedded in the exe and extracted by `keep/dll.rs` to `<data>/hook/rdi_hook-<sha>.dll`, SHA-256 checked before every load and kept open share-read only (`store::locked`) until the hook is gone, so it cannot be swapped; older copies deleted, or at reboot when elevated) into explorer.exe with `SetWindowsHookExW(WH_GETMESSAGE)` on the
  desktop thread only. Commands are messages posted to `SHELLDLL_DefView` (wParam = our pid; never do the work inside a sent message: COM refuses
  outgoing calls there); the pinned paths travel through a shared-memory section `Local\RustDesktopIcons.Hide.<pid>` (`hook/src/map.rs` the seqlock map, `hook/src/shared.rs` the slot layout and constants: `SEQ`, `TRAY`,
  stats + `STAGE`, a request number (`ASK`, answered in `ANSWER` by the pass that served it, so a late pass is never taken for a newer request: `rdi_hook::heard`), `DONE` = success, `NOT_WATCHED` when it cannot watch our process: the filter would be off, so the stack takes over). In explorer, `view.rs` gets the desktop IShellView (WM_GETISHELLBROWSER, else IShellWindows), `filter.rs` wraps
  the desktop view callback through `IShellFolderView::SetCallback` so its `IFolderFilter::ShouldShow` refuses pinned items at insertion (F5, new
  files, renames never flash), and `RemoveObject`/`AddObject` handle pins that change. `guard.rs` pins the DLL (the wrapper stays referenced by the
  view) before anything else and watches our process (`hook/src/exit.rs`, shared with `inject.rs`, which watches explorer the same way and wakes the
  keeper when it dies): when RDI dies, the filter lets everything through and the view is refreshed. The hook code
  must never panic (it would take explorer down). The tray never waits for a pass: `inject::push` posts it and returns `Pending`; the DLL posts
  `rdi_hook::reply()` to the tray (`TRAY` slot) when done, which runs `keep::apply` again. `domain/flight.rs` (pure, tested) decides send / wait /
  done / failed (no answer in `wait_ms` (2 s + 0.5 ms per path, max 30 s) or a pass that stopped early: stack fallback, retried after 60 s). No desktop view yet (Explorer restarting):
  retried every 100 ms. If the hook cannot load, `keeper` falls back to the stack below.
  Fallback: hidden icons are stacked in one free cell at the bottom-right of the primary work area (`corner_slot`) under `cover.rs`, a small window painting the wallpaper (`PaintDesktop`).
  When the stack moves to another cell, the cover spans both cells for 250 ms (Explorer moves the icons after the cover).
  Never park icons off-screen: Explorer pulls every item that is not fully on a monitor back on screen at each drop (visible flash). Hidden icons that get selected are deselected at once.
  `domain/pins/` (pure, tested): `Pin` + `pin_keys` (lowercase HashSet), `follow.rs` reconcile (a missing pin moves or goes only when still missing
  `GRACE_MS` later, never onto a `~*.tmp` name; a pin of an old Desktop stays while its file or its drive is not there to say otherwise, and never takes a file of the same name on the new one; `keep::reconcile` does nothing when a desktop listing fails), `slots.rs` free slots (inside the area) + the hidden stack cell; `shell/hide.rs` is the IFolderView2 wrapper. Debug builds only touch the real desktop with `RDI_REAL_DESKTOP=1`.
  End-to-end test: `cargo build && cargo run --example keep_e2e [-- --restart-explorer]` (real Desktop, isolated `LOCALAPPDATA`, test files `*.rdie2e`).
- `src/app/` global state: `mod.rs` App + `with` + startup, `view.rs` per-window state, `res.rs` fonts/glyphs/menu
  entries with icons, `fences.rs` create/rebuild fences (`rebuild` after a user action shows hidden fences, `reopen` after an automatic one
  (screens, Explorer restart) keeps Hide all), `screens.rs` monitor list (adapted at startup and 1.5 s after the
  tray gets `WM_DISPLAYCHANGE` or a work area that really changed (taskbar resized, `SPI_SETWORKAREA`), then `reopen`, which ends open note edits as undo steps of their own (`fence::finish_notes`); when only work areas changed, `Config::shift` (`domain/areas.rs`) moves the docked fences and those a title would hide under the bar (`reach`), and `Rest` (the places of every fence in the last `KEPT` areas) gives each one its exact place back once an area returns (a docked keyboard, a taskbar that hides), unless it was moved meanwhile; `Config::catch_up` does the same for the config an undo restores; new fences and prompts are sized with `win::scale_at`, the DPI of the cursor's monitor); `src/tray/` tray icon/menu (`updates.rs` update scheduling, `layouts.rs` the Layouts submenu: save, restore, rename, delete).
- `src/render/` pure pixel ops: `mod.rs` blending + `Canvas`, `pixels.rs` gray/tint/straight alpha, `blur.rs`, `turn.rs` (rotate, blit, `blend`),
  `frost.rs` (Glass theme: the `PaintDesktop` capture behind the open footprint shrunk by `SCALE`, blurred, made vivid, tinted with the fence color (`strength`: opacity
  maps 30 % to the bare wallpaper, 85 % to the default tint, 100 % to an almost solid color) and clamped by `legible` so names stay readable; cached per footprint). Glass fences draw no frame; their bar is `fence/glassbar.rs` (tabs spread over the
  width, active tab in a pill, semibold title following `title_align`/`title_size`, `bar_color` as a tinted strip, corners follow `radii` and tiles `radius`, no item count, `layout::bar` = `GLASS_TITLE`), blended over the body.
  Every look setting must show on Glass: `glass_e2e` draws one glass fence per setting and compares each `RDI_DUMP` canvas with a base one;
  debug `RDI_GLASS=1` forces Glass on every fence at load, so any E2E suite runs on Glass (`support::bar_h` gives the bar height to the examples).
  A simulated Mica and a Fluent style were tried and removed: DWM Mica never shows on layered, never-active windows, and
  `PaintDesktop` only paints the primary monitor (use screen coordinates, not virtual-screen offsets, as `fence/wallpaper.rs` does).
- `src/layered/` shared per-pixel window painting (`Frame`: text mask, compositing, present; `Dib`; `glyph.rs`
  Segoe MDL2 icon glyphs, also rendered to menu bitmaps via `App::entry`/`App::sub`, which also store the glyph in the item data);
  `menu/` the drawn menus (soft theme: the fence menu, the tray menu, the short item menu and the Details header menu; the Windows item menu and its "Pin" menu stay native for shell extensions): `track(owner, HMENU, at, rtl)` reads a normal Win32 menu (`win::entries`: text without `&`,
  trailing "\t✓" check, submenu, glyph) and shows it as layered topmost levels (`level.rs`: placement `root`/`beside`, `hit`; `paint.rs`),
  run by its own modal loop (capture, hover opens a submenu at once (only real mouse moves count), a level taller than the screen scrolls (`place.rs`: `fit`/`reveal`/`wheel`), right to left opens submenus on the left, an empty submenu reads as a disabled entry, arrows/Enter/Esc/Left/Right, a click outside cancels);
  ids and handlers stay those of the HMENU. Debug builds write `<data>/menu.items` (level, screen rect, sub/check flags, text).
- `src/shell/` Win32 shell wrappers: `mod.rs` paths/icons/open, `ops.rs` (`delete`, `transfer`/`transfer_to`: shell file operations), `assoc.rs` (`apps`: the recommended handlers of a file type (`SHAssocEnumHandlers`) with name and icon (a Store app's through its package logo), `open(path, id)` finds the handler again and invokes it (a failure is logged and opens the Windows dialog): the short menu's Open with ▸ submenu, which works without explorer.exe, + "Choose another app…" = `SHOpenWithDialog`; `fence/openwith.rs` loads the list on a thread (up to several seconds cold: never on the UI thread) and fills the open submenu through `layered::menu::refresh`; only for `domain::short::listable` files), `data.rs`
  (IDataObject/HDROP: `files`, `dropped`, `object`), `details.rs` (`Info`: local dates, type name, sizes; loaded only for rich modes), `reg.rs` registry (`reg_bytes`), `thumb.rs` (IShellItemImageFactory thumbnails (`Arc`, reused when `Thumb.stamp` = modified/size/px still matches), made in the loader thread for `kind::thumbable` files at the scaled icon size,
  stored at most at that size (`render::shrink`) in `Item.thumb`, for the active tab only and at most 48 MB per load (`loader::THUMB_BUDGET`; cached tabs drop them, a cache hit reloads them), blitted with `render::blit_fit`), `vdesk.rs` virtual desktops
  (current + ids from HKCU VirtualDesktops, Win10 SessionInfo fallback, names), `pick.rs` folder/JSON file dialogs,
  `menu.rs` (item context menu: `Pick::Shell`/`Own`, our ids from `OWN`, `prepend` adds "Move to", `insert_own` before the last entry, `note` a grayed hint,
`find`/`command_at` for pinned commands), `verbs.rs` (`face`, `pick_icon` (PickIconDlg), `open_with`, `locate`, `properties`), `link.rs` (`link_target`, `folder_target`, `link_into`, `launches`/`document` for drops on a program, `bring_all`: files of an archive are copied, the others linked), `watch.rs` (+ `notify_moved` after every move; no SHCNE_FREESPACE nor extended events: Windows sends those for any delete anywhere), `ids.rs` (`file_ids`: the ids of a whole folder in one read, for pins), `clip.rs` (the clipboard is tried several times while another program holds it),
  `wallpaper/` (`read.rs` on a thread: pictures of the screens other than the primary (IDesktopWallpaper + WIC, 480 px), kept until the wallpaper or the screens change (`forget`), `WM_WALLS` when they arrive late, `WALLS` timer retries 3 times; `beyond_primary` paints them where `PaintDesktop` leaves the primary's), `dnd.rs`,
  `system.rs` (system icons: Recycle Bin, This PC, User's Files, Network, Control Panel as `::{CLSID}` items,
  name/icon from the shell, desktop visibility via HideDesktopIcons)
  (`drag_out` = OLE drag via SHDoDragDrop with our IDropSource: a drop on the desktop can be cancelled
  for Explorer and handled by the app (`Landing`: `Ours` for pinned icons, `Moves` for files of a fence when the Desktop is on another drive (`store::leaves_the_drive`; Ctrl or Alt gives it back to Explorer), else `Explorer`), unless the icon under the mouse takes files itself (`Desk::under`, asked through accessibility: folder, zip, Recycle Bin, program for documents); the app calls OleInitialize). The keeper never calls Explorer while a mouse button is down.
  E2E helpers shared by the examples live in `examples/support`.
- `src/fence/` fence window: `mod.rs` shared helpers, `proc.rs` the window procedure, `fonts.rs`, `layout/` geometry (`mod.rs` shape/apply/persist/hit, `extent.rs` chrome, tail,
  margin, `fit`, `length`: auto height of a side-bar fence, floored by `View.reach` while the mouse is inside), `items.rs` icons, `paint/` (`mod.rs` render/store/prepare, `compose.rs` one fence frame, `marks.rs` hover/selection tiles, privacy masks, rubber band, scrollbar, `notes.rs` a note tab's body and toolbar) + `header.rs` rendering,
  `cell.rs` (`Cell` w/h/mode/name_w/line: icon, label, tile and text flags of one item; list rows put a small icon
  (max 32 px) left of a one-line name; grid helpers get `Cell::span` (columns x row height)), `modes.rs` (`mode`, `metrics`, `shape`, `head`,
  `spans` of the active tab), `detail.rs` (secondary lines: Details columns, Tiles type/size, Content date/size, dimmed in the mask),
  `columns.rs` (Details header: click sorts, edge drag resizes (`View.resize`, saved on release), right-click toggles columns, paint),
  `tabs.rs` tabs/portals/notes, `note/` (note tab edited in place, no child window: `View.note` holds the `Editor`; one click in the
  text starts editing at that spot (a task box click only toggles it), Enter/F2/"Edit note" at the end; `shape.rs` lays the doc out with
  Segoe UI variants (`App::styled`: italic/underline/strike) measured by `layered::extents`; `paint.rs` draws default-color runs through the
  label mask (cached), each other color and the task checks in extra mask passes, selection and boxes on the canvas, our own caret (system
  caret kept hidden at the same spot for IMEs); `toolbar.rs` (B/I/U, H1/H2, bullets, numbers, tasks, color with a palette row, font and size boxes that open `pick/` (Word-like drop-down: a WS_EX_NOACTIVATE popup, so the note keeps the focus and forwards keys,
  type-ahead and the wheel; every installed font drawn in its own face, recommended ones first; list state `domain/pick.rs`); the toolbar wraps into rows) lives in the
  `Geo.head` strip while editing (`modes::head`); `input.rs` mouse (drag selects, double click selects a word), `keys.rs` keys and
  clipboard text (`shell::clip::text`; copied files survive the app: `clip::keep` flushes the clipboard on quit); Escape, Ctrl+Enter, focus loss, tab switch save (`finish`), plus a 2 s idle autosave (`SAVE` timer);
  a rolled note fence stays open while editing; drops and paste of files on a note tab are ignored; E2E `note_e2e`), `anim.rs` unroll + chameleon fade, `peek.rs` hover, `menu.rs` (the fence menu by intent: rename, filter, View/Sort by/Sorting rules, Add ▸ (tabs, empty space, separator, system icons), open folder, Customize…, Roll, Lock position/icons, Layout ▸ (vertical title, group, virtual desktops), duplicate, Move tab left/right (up/down on a side bar: `Fence::move_tab`, `domain/tab_order.rs`; `tabs::shift` remaps `View.dirty` and rewatches, since change messages are per tab index), delete, new fence, settings; a fence's look only goes through Customize…; shown by `menu::track`, which gives back the fence's window of now with the picked entry: the fences may be rebuilt while a menu is open, so every fence menu goes through it or `menu::held`), `actions.rs`, `edit.rs` rename (fence title and icon names in the popup edit box; `names::renamed`, `names::reserved`
  refuses Windows device names, `Config::repin` makes a pin follow a renamed icon), `ghost.rs` the drag-out image,
  `drop.rs` (from outside / onto a tab header / reorder inside a tab), `target.rs` (IDropTarget; only an item that
  holds files (`shell::holds_files`: a folder, a shortcut to a folder, a zip) takes a drop on it, through its own shell IDropTarget; a program (`shell::launches`: exe, script, shortcut to one) takes a drop only when every dropped file is a `shell::document`, and opens them as in Explorer (the drop then moves nothing); programs dropped on a program never start it,
  so the drop goes into the fence; drags of items already in fences only go into real folders, or open with a program when they are documents of another tab; the release point is aimed at again before the drop, since a slow `DragEnter` of an item leaves the last aim behind the mouse (debug `RDI_SLOW_AIM`); a shortcut to the Recycle Bin (`shell::to_the_bin`) deletes like our own icon), `select.rs` (click,
  Ctrl+click, rubber band, drag out; the selection is cleared when an item opens and when the focus goes to another app or fence (`select::left`,
  `browse::away`); gaps drag with `View.gap_drag`), `short.rs` (the short item menu when `Config.short.on` (Shift+right-click and system icons keep
  the Windows one): our own entries, pinned commands run by building the shell menu and `Native::find`, **More options…** = `native::show(.., more)`,
  which tracks without `TPM_RIGHTBUTTON` so `host.rs` gets `WM_MENURBUTTONUP` and `native::pin` offers "Pin to the short menu" (`menu::command_at`)),
  the keyboard: `menu::held` gives it back after a menu (to the fence, or to the program before when nothing was picked), `app::reopen` to the fence that had it, `press::focused` tells a click that
  gives the focus, `message::front` to a message that waited; E2E `audit21_e2e` `focus.rs`,
  `host.rs` WM_ACTIVATE: when the menu host loses activation the fence that opened the menu runs `select::away` (a right-clicked icon no longer stays selected); pinned commands keep the icon of their Windows entry (`store::pins`: `<data>/pins/<Command::key>.px`, pruned at startup by `app::tidy`, never on a damaged or held config).
  `native.rs` (the Windows item menu + Change icon, Restore icon, Insert ▸ before its last entry), `icon.rs` (Change icon… = `shell::pick_icon`),
  `gaps.rs` (Insert ▸ Empty space / Separator, removal, gap menu), `arrange.rs` (per-tab sort and rules submenus), `browse.rs` (folders and folder shortcuts (`.lnk` to a folder without arguments, `shell::folder_target`) opened inside
  the fence: `View.browse` stack, `browse::tab` swaps the active tab for a portal-like view used by loader/drop/paste, back via
  a click on the left third of the bar ("← folder" is always left-aligned there) or Backspace; an open rolled fence never shrinks (`View.floor`, so a smaller folder never leaves the mouse outside), goes `home` once
  it has rolled up, and with `look.home` focus moving to another app or another fence does too (`browse::left`; our menus and popups never do); hovering the bar switches tabs only when the mouse enters another tab's part of it (`View.bar_tab`) at once (a 150 ms pause to
  avoid switching when leaving across the bar was tried and removed at the user's request), and never while browsing (the tabs are hidden); a double click on the back arrow goes back instead of rolling the fence (`View.backed`);
  leaving the tab (click, Ctrl+Tab, add, remove) drops the folder without caching its items as the tab's own; the fence menu's "Open folders ▸ In the fence / In File Explorer" sets `look.browse`, a folder's own
  right-click menu starts with "Open in the fence"), `moveto.rs` ("Move to" submenu of an item's menu), `group.rs` (group submenu; mates follow
  WM_MOVING via `grab`/`follow`/`release` and are left out of snapping), `desks.rs` ("Show on" virtual desktop submenu),
  `press.rs` (item clicks: `released` opens or arms the `RENAME` timer (double-click time, cancelled by a double click, another
  press, a key, an open, the mouse leaving or focus loss; `View.fresh` (set by WM_SETFOCUS, taken by the next press) tells a click that just focused the
  fence; the rename spot is the drawn name only (`cell::name_rect`); `fire` needs the fence open and the name inside the rows); `locked`: `Fence.lock_items` "Lock icons" freezes the icons
  already there: no drag out or reorder, no Delete/Ctrl+X/rename (`edit::item` refuses), no Move to, Delete/Cut/Rename removed from the shell
  menu (`Native::drop_verbs`), age rules skip it (`Config::due`); drops, paste and rules still add files; E2E `click_e2e`),
  `filter.rs` (live filter: Ctrl+F, typing a letter when `Config.type_filter` is on (Settings → Behavior → Opening → Search as you type), the fence menu or, on portals and while filtering, the magnifier at the end of the active tab (`header::loupe_end`; the whole bar while filtering); typing narrows
  `View.items` through `search::keep` (accent-folding, order kept); the bar then shows `field.rs`, a search field (faint rounded fill, magnifier, grayed hint, ✕, caret blinking at `GetCaretBlinkTime` through the `CARET` timer while focused) while `View.filter.all` keeps the full list that the loader and
  tab switches go through (`filter::show`/`clear`); Backspace/Escape edit or close it, Enter opens the first match, focus loss closes an empty one;
  E2E `filter_e2e`), `wallpaper.rs` (fence color from the wallpaper behind it: `PaintDesktop` into a DIB over the fence's stored size (`spot` = `layout::rest`: `f.w` x `f.h` without a bar shown outside, so every tab and a revealed bar get the same color), cached per rect in `View.wall`, reset on
  WM_SETTINGCHANGE/SPI_SETDESKWALLPAPER; also the glass capture `frost`), `nav.rs` (arrow/Home/End/Page keys through `grid::step`, Ctrl+Tab), `system.rs` (system icons placement:
  menu, drag, drop), `window.rs` (create, z-order: `raise` for peek), `owner.rs` (owner = desktop host; a fence created before Progman exists starts the tray `ADOPT` timer, `adopt` re-owns strays; `left`: a program that comes to the front closes the folder and the selection of every fence, asked again 100 ms later (`LEFT` timer) while Windows still says the front window is ours), `host.rs` (hidden topmost window that owns
  every fence popup menu, so submenus stay above topmost windows; it forwards owner-draw menu messages to `native`), `snap.rs` (move/size snapping, Alt = free) + `guides.rs` (alignment lines: thin popups owned by the
  dragged fence). The drag anchor is taken on WM_NCLBUTTONDOWN: WM_ENTERSIZEMOVE only arrives after the first mouse move.
- System icons: `domain/system.rs` (`Sys`, pure) lives in `Tab.system` (legacy `recycle: true` migrates in `Config::sanitized`);
  `app/desk_icons.rs` hides them on the desktop while placed and restores the original HideDesktopIcons value
  (`Config.desk_icons`) when removed; dropping one on the desktop shows it. E2E: `cargo run --example system_e2e`.
- `src/visibility/`: `mod.rs` hide/show everything (fences + desktop listview unless `Config.hide_desktop` is off; only a list it hid
  is shown again; `rescue` from the panic hook) and peek
  (fences unowned + topmost via `fence::raise`, `overlay.rs` dim layer, ends on Esc, outside click or foreground change; `leave_peek` gives the keyboard back to the program that
  was in front (`BACK`)),
  `dblclick.rs` (WH_MOUSE_LL double-click on the empty desktop, item hit test through `Desk::item_at` once buttons are up),
  `hotkeys.rs` (RegisterHotKey on the tray, capture from the settings rows), `desks.rs` (virtual desktops, only while a fence
  is bound to a desktop: `shell::vwatch` waits on RegNotifyChangeKeyValue in a thread and posts `WM_DESKS`; 400 ms polling is
  the fallback if the watch cannot start; shows/hides fences; `show_all` and peek respect it). The double-click hook runs on its own thread
  (a blocked UI thread would make Windows drop a low-level hook). On exit: `keep::drain` waits for a running keep-mode migration (max 30 s) and applies it, `keep::shutdown` puts a stack back; `reopen` commits open rename boxes (`fence::commit_edits`). Startup re-shows the desktop icon list only if a previous run died after hiding it (`icons.hidden` marker in the data folder). Typing in a fence while peeking opens `src/search/`
  (`hits.rs` collects items from every view and tab cache, `paint.rs`, topmost layered window, closes on deactivate).
- Elevated runs: `win::allow` lets Explorer's messages through UIPI (`WM_ASK` from the desktop verbs, `WM_TRAY`, `TaskbarCreated`, the
  hook DLL's `keep::reply`); it does nothing unless `win::elevated()` (token elevation, cached).
- `src/prompt.rs`: text prompts drawn by `message::input` (`message/form/`: title, explanation, a borderless EDIT popup owned by the message window over a drawn
  field (`WM_CTLCOLOREDIT` themes it, `place` follows WM_MOVE), optional list of removable chips; geometry `layout::block`, tested): `filter` (a tab's `Tab.filter`:
  active filters as chips with ✕, Enter adds the typed ones (`matching::patterns` splits on `;`/`,`, dedupes), OK applies), `pattern` (name rules), `layout_name`
  (tray Layouts). Debug `<data>/message.items` (chip screen rects + text) for `support::dialog_items`. Synchronous: no callbacks, no tray focus handling.
- `src/settings/` settings window (custom drawn, a value opens `dropdown/` (a drawn list under its chip: `choose(owner, anchor, items)` with its own modal loop, keys, wheel, scrolling past 10 entries; `Panel.anchors`/`clicked` give the chip of the clicked row; debug `<data>/dropdown.items` and `settings.pages` for the E2E helpers `support::settings::choose`/`page`/`set`; `settings::show` (hotkey, Customize…) does nothing while a row action runs (`act::acting`: lists, color picker, file dialogs); `rows::fitted_at(a, page, dpi)` measures texts with the window's scaled fonts and widths and converts back to logical px, value chips are capped to `CHIP_TEXT`), sidebar of `nav::PAGES` (`nav.rs`, 12 pages: General, Appearance ▸ Fences/Icons/Title bar/Animations, Behavior ▸ Fences/Opening/Context menu/Desktop/Sorting rules, Keyboard shortcuts, Privacy; `GROUPS` are fixed section titles (uppercase, dimmed, not clickable) above their pages, `entries` lists every page, `breaks` draws a line above each section; the window is landscape (`WIDTH` 910 x at most `HEIGHT` 640, then it scrolls by wheel or keys (`layout::key_step`); `layout::width` narrows it on small screens and `layout::item` shrinks the sidebar entries so every page stays reachable), `Panel.page` indexes `PAGES`, `current` clamps it to `allowed` (a list: a fence holding only notes (`Fence::holds_items`) gets no Icons/Opening page, no Lock icons row, and its fence menu no icon entries)); a page starts with a big `Ctl::Title`, notes are slim banners outside the cards, `header` rows name small groups of 2-4 settings (an empty header is a small gap; `pages::tidy` drops headers left empty in Customize…), every row is as tall as its text (`rows::fitted` measures descriptions and notes into `Row.text_h`), and a row's `reset` is an accent link on its own line under the description ("↺ Reset to default", or "Use the setting of all fences" for `Act::Unset`: `Row.link`/`link_w` measured in `fitted`, `layout::link`/`on_reset`, underlined while hovered: `Panel.link_hot`). Debug builds write each painted row (y, height, actionable, label) to `<data>/settings.rows`, the scroll to `settings.scroll` and each handled row click to `settings.clicked` (written before the action runs): `examples/support/settings.rs` finds rows by label (`row`, `spot`, a trailing `*` matches a prefix), so no E2E hard-codes row positions; `row` scrolls with Home/End (the wheel only if keys did not reach), clicks at the painted scroll and waits for `settings.clicked` (a click still queued when the test posts WM_CLOSE is lost: posted messages come before input); `RDI_TRACE=1` prints each row click): `rows.rs` `Row`/`Act`/`Ctl`
  + row builders, `pages.rs` content per page (`build(a, page)`, window height = `tallest` allowed page or sidebar, capped to `HEIGHT` and the work area, then it scrolls), `rules.rs` name/age rule editing
  (prompt + menus), `layout.rs` pure row geometry, `paint/` (`mod.rs` the soft theme: rounded cards, a 32 px tinted pastille per row glyph, values in chips, the reset link as a pill, sidebar selection as a tinted pill; `parts.rs` toggle, swatch, chip, pill, debug row map), `act.rs`, `mod.rs` window. Appearance ▸ Fences starts with Theme
  (Default / Glass, `Act::Glass`) then Mode (`T::Theme`, Dark/Light/Auto); a fence's own theme is set in Customize….
  One fence's own settings (issue #10): fence menu **Customize…** → `settings::customize(id)` sets `Panel.fence` (the window closes when that fence is gone: `settings::gone` on the fence's WM_DESTROY); `pages::target`/`allowed` then show only the
  pages `OWN` (Appearance ▸ 3 + Behavior ▸ Fences/Opening) built from that fence's look (title "Customize the tabbed fence – (tab, tab)" when it has several tabs), without the `Act::global` rows, with a `reset` link (`Act::Unset(field)`, `Act::field`) on what it changed,
  Lock position / Lock icons, and Reset; `style.rs` routes `restyle` to `Config::restyle` for that fence; `settings::open` goes back to every fence.
- Layout E2E: `cargo build && cargo run --example layout_e2e [-- --shots <dir>] [--desktop]` (startup scaling, snapping +
  guides, grid resize, drop onto a folder; `--desktop` also checks a new file under a fence on the real Desktop). Side bars and auto
  height: `side_e2e` (left/right bars, exact rows without a scrollbar, reveal on a borderless side bar, locked fence, horizontal
  auto height, double-click roll, missing portal folder placeholder).
  Shared example helpers: `examples/support` (`app` launches the debug exe isolated; examples are per-monitor DPI aware (`aware`, called by `app`/`work`) and size fences with `scale`, `wait`/`waited`/`poll`, windows,
  capture), `desk.rs` (desktop view), `input.rs` (SendInput mouse/keyboard). Peek/search/quick hide E2E:
  `cargo run --example peek_e2e [-- --shots <dir>]` (presses keys; uses Win+D when no desktop spot is visible).
  Menus: `cargo run --example menu_e2e [-- --shots <dir>]` (fence menu, submenu and an item's Windows menu stay above a
  topmost window). Features: `cargo run --example features_e2e [-- --shots <dir>]` (age rule, grouped fences moving
  together, folder opened inside a fence and Backspace, every settings page). `actions_e2e` (every fence menu command (tab moves and their undo too),
  Ctrl+wheel, Move to, paste, Shift+Delete, search Enter, Ctrl+double-click, title-bar back arrow, reorder, drag between fences,
  rubber band, tab click), `settings_e2e` (every settings row through clicks, shortcut capture/reset, rule editing, export/import
  with debug `RDI_PICK=<file>` replacing the file dialogs, one fence's Customize… pages and their reset links: `fence.rs`), `tray_e2e` (tray menu through `WM_TRAY`, layouts),
  `undo_e2e` (undo of moves, Move to, fence deletion with its file, rename via Ctrl+Z, duplicate, tray Undo),
  `display_e2e` (thumbnails, title alignment/size, bar on hover, wallpaper color, filtered portal, arrow keys, Ctrl+Tab; reads the
  `RDI_DUMP` canvases, `KEEP_DUMPS=<dir>` keeps them), `rules_e2e` (name/kind/"Everything else" rules and Sort now on the real Desktop, `*.rdie2e` files only; Sort now is tested
  with a name rule only so no user file can move), `vdesk_e2e` (temporary virtual desktop, closed at the end), `uninstall_e2e`,
  `views_e2e` (Details/Tiles/Content drawn, header sort/reverse/resize/column menu, View submenu, magnifier at the end of the active tab,
  a rolled fence keeping its size when a smaller folder opens), `custom_e2e` (issue #10: bar shown above a fence without a title area and the first row
  clickable, selection cleared, search as you type, short menu + pinned command + pinning from More options…, Change icon…, empty spaces and separators), `browse_e2e` (folders opened in a fixed fence with tabs, a rolled fence and a side bar, and a folder shortcut (Enter, right-click): back arrow, double click, tab switches,
  Ctrl+Tab, Backspace, deleted folder, roll-up; reads what is shown through Ctrl+A/Ctrl+C), `recover_e2e` (orphan fence folders come back in a "Recovered files" fence, damaged config restored from `.bak`, BOM config),
  `costs_e2e` (counts from `RDI_PERF` marks `render`/`settings`/`dialog`/`load`/`thumb`/`save`/`keep.apply` and `settings.text`/`settings.measure`/`menu.text` (text passes and measures, cached in `Panel.labels`/`Level.labels`/`rows::SIZES`, so hovering redraws only the highlight), read with `support::perf`: wheel at a bound, thumbnails reused, a window over an opened rolled fence rolls it up, Customize… redraws one fence, settings mouse leave, polls/retries of one tab, keep mode saves/reloads/idle passes; `--only ui|keep|stack|group|retry` (`retry`: debug `RDI_HOOK_FAIL_ONCE` fails the first hook pass, the stack must give way to the hook within 90 s: `inject::retry_due`)); debug `perf::slow` delays: `RDI_SLOW_OPEN`, `RDI_SLOW_APPS`, `RDI_SLOW_DOWNLOAD` (ms)), `audit19_e2e` (one app run per scene, `--only drop,roll,…`: a program dropped on a program, the keep-mode journal after a failed save, pinned icons on the backup config, clipboard after quit, an unreachable shortcut target, a missing portal after a tab switch, an early double click while unrolling upward, filter + system icon / open folder, Move to on a system icon, slow touchpad wheel, no-title-area resize/rename/filter/gap menu, search selection, clicks in another program, rules behind a prompt, filter chips, the OneDrive question on quit), `audit_e2e` (regressions of the audit bugs: drag across tabs, separator undo/Escape/tab switch, rename keeps order, AltGr, Shift+F10, notice while peeking, borderless search field, note toolbar, Recycle Bin drops, Customize of a deleted fence, a crash during Hide all (debug `RDI_CRASH_MS` raises an access violation), the stack put back on exit (debug `RDI_NO_HOOK` forces the stack), cut/paste to the desktop, a custom icon following an age rule, Public items on keep-off (also a Public shortcut that turns into a game after keep is turned off), a rename box kept on WM_CLOSE, F2 on a privacy-masked icon, the note font list while hovering or losing capture, Shift+F10 with nothing selected (fence menu at `fence::keyboard_spot`); each check was seen failing on a build without its fix), `audit20_e2e` and `audit21_e2e` (same shape, `--only` scenes: several screens and wallpapers, taskbar changes, duplicate, open rolled fences, group Escape, mixed drags, message keys, name rules, Arabic notes, emoji, moved or unreachable Desktop, Office saves, documents and programs dropped on a program (`open`), one switch per animation (`motion`), files dragged with a system icon (`mixed`, `share`), files released on icons of the desktop (`onto`), pins of an old Desktop folder (`moved`), Explorer restarted or started late (`hidden`, `late`), work area changed (`taskbar`, `reserved`), theme changed under a prompt (`dusk`), order and speed of input (`timing.rs`: quick taps `taps`, long presses `arrow`/`holding`, a right click made before the mouse moved on `flick`, a file during a drag `landing`), things let go while the mouse moves on (`release.rs`: `letgo`, `gapgo`, `icongo`), a hidden bar during a drag (`sprung`), a double click on a list (`twice`), a portal deleted while one of its folders is open (`adrift`), what happens while a question, a message or a menu is open (`meanwhile.rs`: `offer`, `leaving`, `under`, `rebuilt`, `older`, `listed`; `interrupted.rs`: `again`, `field`, `appslate`, `absent`, `columns`, `reshaped`, `rulegone`, `typing`, `logoff`), an undo from the menu of a note (`notemenu`, `notenew`), a portal drive that comes late (`drivelate`), pins of an old Desktop (`oldpin`, `adopt`), where the keyboard goes (`focus.rs`: `peekback`, `undotwice`, `menukeys`, `writing`, `homeward`, `beside`, `sifting`, `slowname`), slow folders and shares, portals made again, folders opened while loading (`loading.rs`: `slowdir`, `lanes`, `reborn`, `twicein`, `beneath`), what automatic sorting leaves alone and tabs hopped before they are read (`sorting.rs`: `sieve`, `chatty`, `latedesk`, `agedback`, `hopping`, `unread`, `steady`), files given back to the Desktop (`returned.rs`: `giveback`); audit20 `far`: the Desktop on another drive; debug `RDI_BLIND=<file>`: the desktop cannot be watched while that file exists), `soak_e2e` (`SOAK_MIN` minutes of everyday actions; GDI/USER/handles/private bytes must stay flat: `support::usage`),
  `load_e2e` (41 fences, 3,800 files: time to draw, memory, idle CPU), `perf_e2e` (animation smoothness, release build), `hook_probe` (manual diagnostic of the Explorer hook DLL: loads it and prints the filter state; not part of the suites). `look_e2e` checks what is drawn through the `RDI_DUMP` canvases (`support::dump`): corners, a rolled fence's
  corners, list rows, a 40 px icon, the search field and its blinking caret, the settings window brightness per theme (`support::grab`),
  privacy masking (Hover and Never). Pixel helpers (`dump::bands`, `dump::edges`) look for sharp steps between neighbor pixels, so they work on Glass's blurred background too. `peek_e2e` also runs quick hide with `hide_desktop` off, `browse_e2e` the `home` option.
  `support::tray` posts tray icon messages. Debug builds tag every layered window with the
  `RDI_DRAWN` prop (last present had visible pixels); `support::fences` only lists drawn fences, so every E2E fails on a fence
  that never paints. Installer: `../rdi-sandbox/bundle/msi.ps1` (a folder beside the repo, not in it) (Sandbox: MSI 0.9.4 -> current while running -> uninstall).
  What the Sandbox cannot test (several monitors, mixed DPI, Windows 10) is listed in `docs/manual-tests.md`.
  `E2E_SHEET=1` (scenes of audit19/20/21, `support/run.rs`): a blank window over every screen swallows stray clicks and keys and the fences are topmost, so these scenes can run on a PC in use; those that need the real Desktop skip themselves (audit21 `office`/`away`) or stay in the Sandbox (audit19 `drop`/`journal`, audit20 `migrate`/`blind`/`explorer`/`desk`). `support/apps.rs` registers three harmless handlers for `.txt` (not on Windows 10, `support::windows_10`: new handlers make it open its own "Open with" window), `support/cover.rs` the window of another program (`uncover` closes it), `support/source.rs` a window files are really dragged from.
  A fresh Sandbox has Windows animations off (`support::animate` turns them on for every suite that follows) and shows file extensions (most PCs hide them): a scene that
  compares pixels keeps the mouse off the icons (hover lifts them 2 px), one that renames a file uses `.url` (its extension is always hidden).
  Menu helpers: `examples/support/menu.rs` finds entries by text in native menus and, through `menu.items`, in the drawn fence menu (`pick(&["Layout", "Group with"])`, `right_pick` right-clicks one (pinning), `checked`: our
  menus show checks as a trailing "	✓"); `clip.rs` puts files on the clipboard. E2E runs move the real mouse: any user
  input meanwhile (even a screenshot) makes them fail.
- `installer/main.wxs` per-user MSI (installs to `%LOCALAPPDATA%\Programs`). Start with Windows is a per-user logon task, not the Run key
  (Windows starts Run entries one by one, 30 s apart, so RDI came up minutes late): `domain/autostart.rs` (task XML: logon trigger for this
  user, least privilege, priority 4, no time limit, battery allowed; user and task name from the account SID, `win::user_sid`), `shell/task.rs` (Task Scheduler COM, needs COM
  initialized), `shell/autostart.rs` (`set_autostart`; the Run value is only a fallback when the task cannot be registered; `sync_autostart`
  at startup migrates the Run value to the task and turns autostart off if Task Manager's Startup apps disabled the entry: the
  `StartupApproved` value alone, since the old MSI removes the Run value before the new exe starts);
  `--uninstall` removes both. Debug builds never touch either. Sandbox: `../rdi-sandbox/bundle/autostart.ps1` (1.4.0 -> current, disabled entry kept off, task run, a chain started from
  the task outlives it, uninstall) and `logon.ps1` (started by the task before Explorer).
- README: `README.md`/`README.fr.md` (header, buttons, cards) and `docs/features.md`/`features.fr.md` (one row per feature): a new feature goes in both languages.
  Images in `docs/readme/` are generated from `../rdi-sandbox/header` (a folder beside the repo, not in it; commands in its `LISEZMOI.md`). A heading that starts with an
  icon carries its own `<a name>`; two-column tables take `38%` then `1000` px (GitHub's layout ignores the % when it sizes a table:
  under 834 px a gap stays on its 1012 px pages), three columns fit a phone only with `&shy;` in the long words. `tools/tables.mjs` there checks every width.
  Badges: `.github/badges/draw.py` (standard library only; `shapes.json` holds the words and digits as outlines) draws version, `.msi` downloads, installer size and languages;
  `.github/workflows/badges.yml` runs it every night, after each release and when it changes, and force-pushes one commit to the `badges` branch the README reads.

## Conventions
- User wants terse code: no comments, compact formatting (`rustfmt.toml` max_width 140).
- Business rules go in `domain/` with tests; Win32 code stays thin.
- Global state is `thread_local RefCell` accessed only via `app::with` (try_borrow). Never call Win32 APIs that
  send messages (DestroyWindow, SetWindowPos, TrackPopupMenu, MessageBox, CreateWindow) inside `with`.
  A `borrow()` temporary lives to the end of its statement: `(c.borrow().len() < N).then(|| c.borrow_mut()..)` panics, and a panic in
  a window procedure aborts the app (`0xC0000409`, "panic in a function that cannot unwind"; it crashed Sort now on any non-game shortcut).
- New UI string: add a `T` variant and translate it in all 25 rows of `i18n/table.rs` (tests check completeness).

## Robustness rules
- Never ignore a user-visible failure: collect errors and call `report::failures`/`report::alert` outside `app::with`.
  Removing a fence or tab goes through `Config::remove_fence`/`remove_tab` (drops the rules that target it). Imports must pass
  `domain::backup::is_export`; an export without `machine` asks `T::ImportSamePc`. A shortcut taken by another slot says so
  (`settings::act::taken`, `Config::holder`); hotkeys another program holds are reported at startup (`hotkeys::warn`).
  Yes/no questions use `report::confirm(h, T)`; alerts, notices and questions are drawn in the soft style by `src/message/` (`ask(text, Kind, labels, cancel)`: its own modal loop, Enter = first button, Esc = cancel, a letter answers the button whose label starts with it (`layout::initial`); `fit` measures with the scaled font at the scaled width, caps the text to whole lines that fit the work area and re-fits on WM_DPICHANGED; `layout.rs` pure + tested (takes the scale); debug `<data>/message.txt` for `support::dialog_text`; `support::dialogs`/`answer` handle it and native boxes) and fall back to a Windows box when the app state is gone (uninstall, crash); `message::input` adds a text field (see `src/prompt.rs`). After changing `Config.look`, call `fence::restyle_all()`.
- `store::save` skips a write whose bytes equal the last one while the file and `.bak` are untouched (`LAST`), else writes `config.json.tmp` + `sync_all` + rename and keeps `config.json.bak`; an unreadable config (`Config::parse`:
  JSON object only, UTF-8 BOM accepted) is renamed `config.json.bad-<ts>` (`Damage::SetAside`); a file that cannot be read (locked, after 2 s of retries) or renamed is
  `Damage::Held`: the app runs on the backup but `save_to` refuses to write until restart, and both cases alert. A save failure alerts once until a save succeeds again. `sanitized` never lets two tabs share an id (= a folder).
- Items keep a system image-list index (`Item.icon: i32`), never an HICON: icons are drawn on demand via
  `shell::draw_icon` (`shell/icons.rs`, `(px, rest)`: an animated icon is scaled from the list of its resting size `rest`, else a bounce would decode the 256 px list; a size that is not one of the image lists' native sizes (asked with GetIconSize, they follow the
  DPI) is drawn from the next bigger list and shrunk with `render::shrink` (area average), cached per list/index/size up to 6 MB and
  copied with SetDIBitsToDevice, no GDI object kept). Folder reads + icon lookups run on a thread (`fence/loader/`: `mod.rs` requests and results, `read.rs` one tab; two lanes per
  fence, local and network (`far`), one load at a time in each, so a slow share never holds back the other tabs; `domain/lanes.rs` (pure, tested: `View.lanes`) keeps the generations, the running loads and the queued `Key`s: `request` (what the tab shows changed)
  makes the running load obsolete, `again` (watch, `POLL`, `MISSING`, thumbnails) and `fill` (a tab shown before it was read) only queue the tab, else a slow folder that keeps changing would never show; while a
  folder is open in a tab the tab itself is read too (`Key.1`) so the search stays right; debug `RDI_SLOW_LOAD`/`RDI_SLOW_SHARE` (ms); a panicking load still posts an empty batch in debug builds only: release uses `panic = "abort"`, so nothing in the loader may panic);
  each tab has its own change message (`WM_CHANGED + tab index`, `WM_LOADED` sits after that range). A running load older than
  `STUCK_MS` (30 s, `LOST_MS` for `again`) no longer blocks new ones, and its end is ignored (`finished`). `tabs::swap` changes the tab shown (click, add, remove): what was read is cached, never a tab left before its first load (`View.shown`). A portal whose folder is missing sets `View.missing`: the body shows
  "Folder unavailable" and the `MISSING` timer (10 s) retries until the folder is back (`loader::retry`); a folder that cannot be watched
  is reloaded by the `POLL` timer (30 s, only the tabs in `View.blind`: `items::poll`); `fence/roots.rs`: the folder of each local portal is remembered by its file id (`View.roots`); deleted and made again, or on a drive taken out and plugged in (`POLL`, a tab shown, `WM_DEVICECHANGE` in the tray: `fence::drives_changed`), it is another folder, so the watches are made again (`tabs::rewatch`, which keeps the scroll, unlike `bind`); the desktop folders are watched only by tabs holding pins (`View.desk_watch`, `items::reload` watches again when that set changes); network portals (`shell::remote`) are never watched nor touched on the UI thread (an offline share would freeze it): polled, and `MISSING` retries go through the loader (`rewatch` once the folder is back). A load posts one batch per tab as soon as it is read, and only the last one frees its lane; an empty request does nothing. Messages never carry a
  pointer in lParam: payloads go through `mail.rs` (process-wide mailbox, key in lParam, unknown keys ignored).
- Present layered windows outside `app::with` (UpdateLayeredWindow re-enters the window proc).
- Bar side: `domain/side.rs` (pure, tested) maps between window and canonical grid coordinates for the 4 bar sides
  (`Geo`: bar/body rects, `head` = Details header strip between the bar and the rows (`head_rect`, `rows` = clip of the items; content y < 0 is the header), `to_content`/`to_window`, hit zones, `far` rule). `Fence.vertical` puts the bar on the side;
  `layout::orient` picks `View.side` (rolled fences only when folded, open ones at rest): Bottom/Right when there is no
  room below/right. `f.x/f.y` is always the bar top-left; the window grows away from it (`layout::origin`, `crop`).
  Items hug the bar (Bottom/Right mirror the grid). The bar is drawn in its own `Frame`, rotated clockwise
  (`render::rotate_cw`) for vertical bars and blitted over the body (`header::paint`). A title with ideographic (CJK)
  characters is not rotated: every character of it (Latin ones too) is stacked upright, top to bottom, in a bar-sized `Frame`
  that starts from the rotated bar pixels (`header::upright`, `domain::vertical::column`); Latin-only titles keep the rotated line. E2E: `cargo run --example unroll_e2e [-- --shots <dir>]`.
- Roll/fade animation never re-renders per frame: `paint::draw(.., open=true)` once into `View.frame`, then
  `Frame::present_part` crops it; ticks use the QPC clock (`win::now_ms`; DWM vblank timing goes stale on an idle desktop, never use it) and come
  from `fence/pacer.rs` (one thread, high-resolution waitable timer + timeBeginPeriod(1) only while something animates, absolute schedule at the
  screen refresh, 60 Hz minimum, posts `WM_FRAME` once per pending tick: USER timers ignore timeBeginPeriod and tick at 15.6/31 ms), WM_SIZE skips render
  while animating (`View.sizing` marks self-caused resizes); a render asked during an animation only sets `View.stale` (drawn once at the end,
  never drops the frame). A tick counts at most `anim::STEP_MS` (34 ms) of elapsed time, so a late frame (a miss that has to draw) slows the animation instead of
  skipping it; the frame is kept in `View.frame` for the whole animation even on fences that do not cache it. Rolled fences roll up as soon as the mouse leaves
  (WM_MOUSELEAVE/WM_NCMOUSELEAVE -> `peek::check`; the 200 ms `PEEK` timer is only the fallback). A tab switch of a fully open fence glides its extent
  (`View.grow` = from + progress, `anim::extent` taken before the switch, `anim::grow` after: it draws and presents the new tab at once at the old extent, then ticks glide it and a normal render ends it; `layout::sizes` returns the eased extent and a frame of the
  larger of both sizes, so the usual tick path crops it); the content changes at once (a slide and a crossfade were tried in 1.3.0 and rejected by the user);
  rolling up cancels it. The open frame is cached (canvas only, `Frame::compact`) for every rolled fence and chameleon fence (`anim::cached`),
  so an unroll never starts with a full render (about 1 MB per rolled fence); `PREPARE` rebuilds it 150 ms after invalidation. `RDI_PERF=1` (release too) logs render/tick
  timings to `<data>/perf.log` (`perf.rs`); `perf_e2e` (run the release exe from the Sandbox) prints intervals and costs per scenario. `anim::start` does nothing when the fence is already at its targets
  (a plain fence no longer re-renders on mouse enter/leave), a reload whose items did not change skips `layout::apply`, drag-over
  checks each hovered item once per drag (`Target.checked`), `layered::measure` reuses one DC per thread, the system locale is read once.
  Label cache: names are ~70% of a fence render, so while the mouse is inside a fence `View.labels` keeps the label mask and
  its blur (`layered::Labels`, 2 bytes/px) keyed by size, body, scroll, cell/icon/scale/font and the visible names+positions
  (`paint::labels_key`); hover/selection renders reuse it (`Frame::layers_with`, test `cached_labels_paint_the_same_pixels`).
  Icons draw straight from the system image list (`IImageList::Draw`, no HICON),
  blur works on u8 buffers, hot paths read the fence via `read(h, ..)` instead of cloning it. `blur` divides by reciprocal multiply (`divider`, exact up to d = 15) and runs the vertical pass row-wise (`columns`). The fence wheel clamps to `View.max_scroll` (set by `compose`) and draws only if it moved; the settings window draws on wheel/keys only if it scrolled, on mouse leave only if something was lit, and hit tests use the rows last painted (`Panel.shown`). The install animation repaints the bar over `Dialog.base` (`dialog::paint::spin`). `Canvas::rrect` fast-paths straight rows and `blur` only processes rows with text (tests prove equality).

## Gotchas
- `assets/app.manifest` (embedded by `build.rs`) declares Windows 10/11 (`supportedOS`). Never remove it: without it Windows tells the
  process it runs on Windows 8, and NVIDIA's context menu extension (`nv3dappshext`, `VerifyVersionInfoW` >= 6.3 check) then reloads the
  driver profile database on every right-click of a shortcut or exe (~200 ms; Explorer skips it). Item menus must stay as fast as Explorer's
  (~100-160 ms warm); `shell::menu::warm` builds one shortcut menu on a thread when the mouse first enters a fence, so the first right-click is not cold and an app left alone does not hold the shell extensions (6-7 MB).
  `RDI_PERF=1` logs `menu.items`/`menu.query`/`menu.ready [names]` per item menu.
- Debug builds use a separate single-instance mutex, so they run beside the installed app. For visual checks, run the debug exe
  with `LOCALAPPDATA` pointed at a scratch dir (never touch the user's real data) and `RDI_DUMP=<file>` to dump the canvas.
- Background blur was tried and rejected (v0.3): DWM system backdrops go solid on inactive windows, and the
  undocumented SetWindowCompositionAttribute accent rendered opaque black with GDI content. Keep the layered path.
- Debug `RDI_TOP=1` makes fences topmost and unowned so screenshots can capture them.
- A new window starts at the top of the z-order without WM_WINDOWPOSCHANGING, so `fence::create` calls `raise(h, top())` after
  showing it (otherwise a new fence covers open windows until something moves it).
- Auto height: `Fence::auto_height()` (top/bottom bars, and side bars in Icons view only). A side-bar auto fence is sized by its
  width (left/right edges, `Zone::across_only`; `persist` saves the width) and its length follows the content (`extent::length`);
  a top/bottom-bar one keeps `width_only`. Snapping skips the edges auto height owns. Whole rows never scroll: `grid::max_scroll`
  ignores the bottom margin (`extent::margin`). The last row counts its real content (`cell::content`: icon + measured names), plus a bottom gap equal to the
  top one (`layout::tail`); `grid::extent`/`max_scroll` use the same tail so there is no leftover scroll. Hover/selection tiles hug their item
  (`cell::tile`, names measured only for highlighted items) so they never run past a short last row; an empty space or separator's tile
  covers its whole cell in Icons view (`cell::gap_tile`).
- Switching tabs resets `View.scroll` and `View.floor`, so a rolled fence takes the new tab's height (a folder opened inside keeps the floor).
  Bottom/right-bar fences that change size are drawn and moved in one `UpdateLayeredWindow` (`paint::render_at` from `layout::apply`): no jump.
- The active tab is saved with the next config save (at the latest on exit), not on every switch.
- Fences are `UpdateLayeredWindow` windows: no WM_PAINT, call `fence::render`; child controls don't show (rename edit is a popup).
- Fence windows are owned by the desktop host (`win::desk_host`: the window holding `SHELLDLL_DefView`, Progman or a visible WorkerW) and forced to `HWND_BOTTOM`
  (`win::keep_bottom`), except when Windows moves them with their owner, relative to a non-topmost window of the desktop's thread: on Windows 11,
  Win+D over a full-screen window raises Progman with its owned fences (issue #7). E2E: `zorder_e2e` (Win+D over full-screen and maximized
  windows, clicks on a fence never bring it above a window).
  On Windows 10, "Show desktop" moves the view into a full-screen WorkerW raised above every window: `fence/owner.rs` re-owns the fences
  (`adopt`) on every foreground change and on Explorer's WorkerW/Progman show/hide events (`bind`, hooks rebound when Explorer's pid changes). Windows 10 is tested
  in a Hyper-V VM (see `docs/manual-tests.md`); Explorer restart → `TaskbarCreated` → tray icon re-added (`tray::add_icon` retries every 2 s while Shell_NotifyIcon fails, also at logon), `reopen()` (keeps Hide all), then the desktop watch re-bound (`rules::bind`, last because it may show a message).
- The updater only accepts URLs under this repo's releases; the MSI asset must have a matching `<name>.msi.sha256`.
- MSI `UpgradeCode` and component GUIDs must never change.
- The MSI closes the running app first (`util:CloseApplication` → WM_CLOSE; Restart Manager → WM_QUERYENDSESSION/WM_ENDSESSION,
  both handled by the tray window, which saves and quits). Relaunch after an update: the updater runs msiexec through
  `cmd /c ... & start exe --relaunch` (`update::install::chain`, tested) and the MSI `Launch` action also passes `--relaunch`;
  with that flag `app::instance::claim` waits up to 15 s for the old instance's mutex, then exits quietly if one still runs.
  Start and close reasons go to `errors.log`. E2E: `cargo run --example relaunch_e2e`.
- The desktop right-click verbs (`HKCU\Software\Classes\DesktopBackground\Shell\RustDesktopIcons` and `RustDesktopIcons.Portal`) are written by the
  release app at startup (localized, run `exe --new` / `exe --portal`; a running instance gets them as `tray::Ask` through `WM_ASK`), removed by the MSI on uninstall. On Windows 11 it only shows under
  "Show more options" (the modern menu needs a packaged IExplorerCommand).
- `store::move_into` refuses to move a folder into itself and only falls back to copy+delete across volumes (never deletes a
  complete copy). Use `fence::view(h, ..)` for per-window state, `Config::tab` for fence/tab lookups.
- Desktop files are always moved, never copied: public-desktop items go through `shell::transfer` (UAC), only files
  from other folders become shortcuts. Debug builds never touch the real desktop (verb, system icon visibility).
- MSI desktop shortcut: created on first install (checkbox, default on). On upgrades it is only recreated if it still
  exists on the desktop (`SHORTCUTEXISTS` FileSearch), so a shortcut the user deleted never comes back.

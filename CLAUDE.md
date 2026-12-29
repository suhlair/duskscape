# duskscape. - guide for an AI helping someone change their own copy

You are helping a person make duskscape. their own. Assume they are not a programmer: talk in plain words, do the technical
part yourself, and tell them what to click to see the result.

duskscape. is a desktop replacement for Windows 11: apps, games, music, PC stats, search and an optional taskbar. It is one
Rust program, `bin\duskscape.exe`. There is no web page and no UI toolkit. `docs\pitfalls.md` lists what is easy to break:
read the part for the area you touch before you change it.

## 1. First: does this need code at all?

Much of it is already a setting. Look here first, and say so if it is:
- **Settings**: themes, colours, background, music rings, layouts, sizes, animations. It has a search box.
- **Settings > Edit look**: move, resize, recolour or hide parts of the screen; add text, pictures, stats, widgets.
- **Settings** also has which apps and games show, extra features, the taskbar and backups.
- `Make your own theme.txt`: a whole look in one small file, no building needed.

## 2. Before the first change

1. Ask them to use Settings > General > "Back up everything".
2. Work in the source folder, not in an installed copy. If `git` is there and the folder is not a repository yet, run
   `git init`, then commit everything, so any change can be undone. Commit after each change that works.
3. Building needs Rust's GNU toolchain. If `cargo` is missing, ask before installing it:
   `rustup-init -y --default-host x86_64-pc-windows-gnu` (from rustup.rs). It is a big download, and `app\target` grows to about 1 GB.
4. Only one duskscape. runs at a time. A copy in another folder has its own `data\`, so it starts with fresh settings:
   restore the backup from step 1 in it.

## 3. The loop for every change

1. **Say back what they want** in a sentence or two. If it is down to taste, ask, with your own pick first.
2. **Find the place** with the map below. Search before you read: many files have thousands of long lines.
3. **Make the smallest edit that does the whole job**, in the style of the file. Prefer a new choice or switch to replacing what is there.
4. **Check**: `cargo test --release` in `app\`, with the same settings `app\build.bat` uses (its `TC`, `PATH` and `RUSTFLAGS`
   lines). A plain `cargo build` can make a program that crashes on start.
5. **Look at it** for anything drawn: copy `app\target\release\duskscape.exe` to a temporary folder, run it there with a
   `--snapshot-...` option (section 6) while their duskscape. is running, and open the PNG. You can't see their screen, so don't say it looks right without this.
6. **Put it in place**: the person closes duskscape. (power button > "Close duskscape."), then run `cmd /c "app\build.bat < nul"`.
7. **Start it** through Windows, so it is not closed when you are: `explorer.exe "<full path>\bin\duskscape.exe"`.
8. **Tell them** what changed, where to look, and what you did not check.

If a build or test fails, don't install it. Fix it or undo the edit.

## 4. Never

- Run `duskscape.exe` with no option, or one it may not know, as a test: that starts the real desktop. Use `--snapshot-...`.
- Move their mouse, press their keys or click in duskscape. to test. They try it; you say what to try.
- Call anything that shuts down, deletes or ends programs: `/power/*`, `/bin/empty`, `/temp/clear`, `/kill/*`, any recycle route.
- Delete or rewrite `data\` or `config\apps.json`. Those are the person's settings, notes and lists.
- Break "the Windows taskbar always comes back": on switching duskscape.'s taskbar off, on closing, and after a crash (the
  watchdog in `main.rs`). After touching any of that, have the person try all three. Ctrl+Alt+Backspace is the way out.
- Turn something typed into a command. Windows send an id or a list position; the hub looks up what to run in its own lists.
- Open the hub to other computers. It listens on 127.0.0.1 and checks who is asking.
- Let a theme or widget file run a program or open a link. They are data only.
- Add something that goes online, runs all the time or needs administrator without asking first and saying what it costs.
- Add a tweak that switches off a Windows protection.

## 5. The map

`app\src\` - the windows
- `main.rs` start-up, messages between windows, the watchdog, the main loop; `windows.rs` duskscape.'s own windows
- `nhome.rs` the main screen; its pages are in `nhome\`: `home_page.rs`, `music.rs`, `games.rs`, `system.rs`; clicks and keys
  `input.rs`, right-click menus `menus.rs`, what it loads `data.rs`
- `npages.rs` what Settings and Tweaks share; `ncustom.rs` the Settings page; `nsettings.rs` its lists of apps and games; `ntweaks.rs` Tweaks; `nsetup.rs` first run
- `nbar.rs` the taskbar; `nprev.rs` its previews; `tray.rs` the "^" panel; `nnotify.rs` the clock's panel; `nsnap.rs` snapping
- `nsearch.rs` search; `nclip.rs` clipboard and screenshot; `nwidgets.rs` weather, to-do, calendar; `nsheet.rs` System's closer looks
- `neditor.rs` Edit look; `ndecor.rs` things added with it; `npieces.rs` stats placed with it
- `nwall.rs` backgrounds; `nrings.rs` and `rings.hlsl` the music rings; `nink.rs` the moving ink; `nglow.rs` the live wallpapers; `nrain.rs` rain; `nascii.rs` the background in letters; `nbg.rs` other monitors; `neon.rs` the Neon style
- `gfx.rs` all drawing; `anim.rs` all movement; `ncontrols.rs` switches, sliders, text boxes; `npop.rs` menus and pickers
- `media.rs` music and sound; `spotify.rs` Spotify's queue; `keys.rs` the Windows key; `profiles.rs` per-game settings

`app\src\hub\` - the part that keeps settings and answers the windows on 127.0.0.1:4777
- `routes.rs` every request; `settings.rs` every setting, its default (`DEFAULTS`) and what may be saved (`apply`)
- `look.rs` what themes, Edit look and widgets may hold; `backup.rs`; `games.rs`; `search.rs`; `system.rs`

`scripts\tweaks.ps1` is the list of PC tweaks. PowerShell here is 5.1: no `&&`, `?:` or `??`.

## 6. How drawing works

- Every box, line and icon is placed by hand with numbers in a window's `draw`. Moving one thing means changing the sums
  of whatever sits under or beside it too. Heights are added up before drawing.
- `gfx::fill` a box, `gfx::line` + `gfx::text` text, `gfx::svg` an icon, `gfx::draw` a picture. Sizes are multiplied by the monitor's scale.
- Something is clickable only if, while drawing, it did `hits.push((rect, Hit::Something))`.
- Keep the `ed(...)`, `begin`/`end` and `part(...)` wrappers when you move code, or the person's Edit look changes stop applying.
- A window redraws only when asked (`request_redraw`) or while something is animating.
- It must still fit a 1366x768 screen.

Snapshots draw a window into a PNG from the running duskscape.'s data and change nothing:
- `--snapshot-home x.png`, with any of `--layout NAME`, `--page-media`, `--page-games`, `--page-system`,
  `--page custom|tweaks`, `--custom-section NAME`, `--settings TAB`, `--search TEXT`, `--set KEY VALUE`, `--beta ID`, `--size W H`
- `--snapshot-bar 0 x.png` the taskbar; `--snapshot-pop x.png mixer|tray|clock|queue`; `--snapshot-preview x.png`; `--snapshot-bg 1 x.png`

`--set` and `--beta` try a setting or a switch without saving it. Exit code 127 afterwards is normal.

## 7. Recipes

- **Change a colour, size or distance everywhere**: find where that part is drawn, change the number, take a snapshot.
- **A new on/off feature**: a row `ext("Name", "what it does", "id")` on its page in `ncustom.rs`, then `has("id")` where it acts. Off by default.
- **A new look switch**: a switch row on the Settings page (`ncustom.rs`), then `beta("id")` where it draws.
- **A new setting**: its default and check in `hub\settings.rs`, a row in `ncustom.rs` or `nsettings.rs`, read with `self.s.get("key")`.
- **A new Home layout**: its id in `layout()` (`nhome.rs`), its places in `draw_home` (`nhome\home_page.rs`), a row in
  `LAYOUTS` (`npages.rs`), its small picture in `ncustom.rs`, and the id in `hub\settings.rs` and `THEME_PICK` (`hub\look.rs`).
- **A new stat**: `STATS` and `stats_in` (`npieces.rs`), and `clean_decor` (`hub\look.rs`).
- **A new thing a window can ask for**: a line in `hub\routes.rs`. Open programs through `reveal(...)`, or they appear behind duskscape.
- **A new PC tweak**: one entry in `$Tweaks` (`scripts\tweaks.ps1`), with what it gives, what it costs and how it is undone.

## 8. When something goes wrong

- duskscape. is stuck or the taskbar is gone: Ctrl+Alt+Backspace.
- It crashes: `data\hub-crash.log`. The taskbar shows over a game: `data\bar-log.txt`.
- A change made things worse: `git revert` it, build again. Settings are odd: restore the backup.

## 9. Sharing a changed copy

The licence is in `LICENSE`. Leave out `data\`, `config\apps.json` and `app\target\`: the first two are personal, the last is huge.
A look alone is best shared as a `.duskscapetheme` file (Settings > Themes).

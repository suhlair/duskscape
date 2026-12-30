# duskscape. - things that are easy to break

Read the part for the area you are changing. Names in backticks are functions or variables: find them with
`grep -rn NAME app/src scripts`. (Moved here from CLAUDE.md, which keeps only the map.)
The hub is `app\src\hub\` now; where a name below is written the old JavaScript way (`trimQueue`, `steamCover`), look for its
snake_case twin there.

## Areas

- **Taskbar and fullscreen games** (the tick in `main.rs`): a bar hides while a window that fills its monitor is on top
  (`on_top_full`: the window at the monitor's centre, not duskscape., not the desktop) or in front (`covered`), and stays down
  while that game is merely behind a click (`held`). The Windows key in a game lifts search, Home and the backdrops over it
  (`over_game`, always-on-top) until the search closes; then they go back to the bottom and the game (`over_fg`) is put in
  front again, or the taskbar stays over the game. Every time a bar is shown over a fullscreen window a line goes to
  `data\bar-log.txt` (`bar_log`): read it before guessing. Never tested by sending keys: ask the person to try a game.
  The last word, down, up or left as it is, is `bar_hides` (`other_windows.rs`, tested).
- **A hidden taskbar draws nothing** (slid fully away it is hidden too: `gone`), so a crossfade asked for meanwhile waits and would start
  from the frame before it went. Show a bar only through `come_up` (`nbar.rs`): shown, the waiting fade dropped, drawn at once.
- **Taskbar clicks** (`Msg::Focus`, `main.rs`; `click_minimises`, `other_windows.rs`, tested): "in front" is not "seen". A
  game left on screen covers the window Windows calls in front, so a click must bring it up (and minimise the full-screen
  window over it), never minimise it. Windows may refuse a plain SetForegroundWindow: fall back to `bring_to_front`. In
  `nbar.rs` a press must survive a window list change and a few pixels of wobble (a pin "dragged" onto its own place is a
  click), yet `Hit::Item(i)` is a position: a press also keeps the app's id, so icons shifting under it never click another
  app. A list change re-looks at the hover (`list_moved`) but brings a preview back only if one was on its way or up. A
  preview card's click minimises a game over it too (`covered_by`). Several windows, none in front: the last used one,
  and a minimised one sits at the back of Windows' order (`last_used`, tested). Every click, and every lost one, is a
  `bar click` line in `data\bar-log.txt`: read it before guessing.
- **Windows' own pins** (`READ_PINS`, `hub\system.rs`): programs have a shortcut in User Pinned\TaskBar, but a Store app (Outlook, Microsoft Store) is only in
  the registry's Taskband > Favorites. Those bytes also give Windows' order. `FavoritesChanges` there says when to read again: a Store pin doesn't touch the folder.
- **Hide duskscape.** (taskbar right-click; `Msg::Hide`, `duskscape_hidden`): bars, Home and backdrops hidden, Windows' taskbar
  shown; the Windows key, or anything that asks for duskscape., brings it all back first.
- **Wooting keyboard** (`wooting.rs`): loads `bin\wooting-rgb-sdk64.dll` (vendor\wooting, MPL 2.0) on its own thread, re-sends
  its colours every 500 ms while lit, and gives the keyboard back to its own lighting in a game. No colour at all usually
  means lighting or brightness is off in Wootility, not a bug here. A 32-bit program can't load the DLL: test with the flags.
- **Spotify's volume** (`media.rs`): the Music page's slider sets Spotify's own volume in Windows' mixer (its audio
  session), not the in-app slider, which ignores being set from outside. The taskbar's "^" panel is always the PC's own
  volume (`pcvol`, `pcVol`).

- **Windows key** (`key_hook` in `app\src\keys.rs`): the key is swallowed and replayed, never "cancelled afterwards" (that lost
  a race and let the Start menu open). The hook is uninstalled the whole time a game
  whose profile says Windows key "off" is running (`profiles.rs`, Settings > Game profiles; Valorant ships that way, for
  its anti-cheat), in front or not, and nothing overrides that. In any other game the key opens duskscape. over the game.
  The hook runs on its own thread (`key_thread`, re-installed every 30s); the window thread only sets HOOK_WANTED.
  A busy window thread made Windows skip the hook and open Start. Ctrl+Windows deliberately opens the real Start menu
  (sends Ctrl+Esc, or a Windows tap, marked as injected so the hook lets it through).
  Windows gives the hook nothing while an administrator's window (Task Manager) is in front: Windows' own search then opens, and the tick
  (`start_took`, main.rs) puts duskscape.'s in its place, and holds the front for 1.5s (`start_chase`: Windows' search takes it back as it finishes opening), unless Start was asked for on purpose (`START_ASKED`) or a key-off game runs.
- **Graphics memory, what misleads:** IDXGIFactory1::IsCurrent false does not mean another graphics card (Windows says it a few seconds after sign-in too): compare the adapter before throwing the connection away. A shared picture opened on a
  second connection stays in Task Manager's "dedicated" number after it is freed: the "local" counter is what is really held. A test with hidden windows shows less than the real program: Windows' own copy of each shown window (8 MB at 1920x1080) is counted in ours too.
- **Video background memory** (`nwall.rs`): Media Foundation takes about 70 MB of RAM just by being open, and more with its stock of frames
  (`MF_LOW_LATENCY` stops that). A short calm loop is kept as JPEGs (`Loop`, 12 MB at most) and the player closed.
- **Search on the mouse's monitor**: on a backdrop monitor, `main.rs` raises that backdrop (`RAISED`) and the backdrop
  draws its own search panel (`nbg.rs`, the same `nsearch.rs`).
- **Spotify queue** (`app\src\spotify.rs`):
  read through UI Automation by the English names of Spotify's own controls ("Queue", "Next up", "Play X by Y").
  If Spotify changes them, fix the names in both. After a song picked in Spotify's search the panel names the new song at once but
  keeps the old list for seconds (`still_old`, `nhome.rs`: that list is not shown; Home reads 4 more times over 20s). The panel has two tabs (Queue, Recently played) and remembers the last one:
  on Recently played there is no "Next up" list, so `queue_tab` picks Queue (in the background only while Spotify is not in front). A background read (`peek`) switches Spotify's Queue panel on once per
  Spotify window (else Up next stays empty after every start), answers `shut` if it was shut again by hand; Home asks
  again while its Up next line is empty (`queue_at` in `nhome.rs` tick: 3s doubling to a minute). Covered, it asks nothing and catches up when seen again (`peek_queue`, `came_back`). Never read Spotify's files or login. The hub asks
  `spotify::ask` (`spotify()` in `app\src\hub\routes.rs`: read | peek | restart | like | play <title>), answered on one
  worker thread and remembers the queue element, so a read is fast and music requests never wait behind it. The hub
  writes the click log.
  Home's list can be older than the hub's `queue`, so a click sends the song's TITLE (and covers are looked up by
  `?k=title+artist`); never go back to index-only, it played the wrong song after a skip. `trimQueue` drops the playing
  song and everything before it; Next drops the first entry at once. Only the next 20 songs are read.
  A click always re-finds the queue grid (a remembered one can go stale after a jump and press nothing), and the hub
  checks 1.2s later that Windows reports that song, pressing once more if not. Covers: a Deezer reply without a `data`
  list (rate limit) is not cached; search falls back to the title without "(feat..)"/"- Remix", then title alone with the same artist.
  Facts found by looking (2026-11-17): Spotify only draws ~10 queue rows (the rest are IsOffscreen, and their Play button
  does nothing until `ScrollItemPattern.ScrollIntoView`), and while minimised Spotify updates its own queue panel 10-20s
  late, still listing songs that already played. So every read is passed through `trimQueue` (drops the playing song and
  all before it), and Home re-reads every 4s while visible and on returning from behind other windows.
  A click searches the WHOLE queue (not the 20 shown), compares titles case/space-insensitively, scrolls an off-screen row
  in and re-takes its button, and answers played / gone / failed. Each click is logged to `data\spotify-log.txt` (last
  200: wanted title, where found, result, Spotify's next 6) - read it first when a click "isn't in the queue".
  Memory: the music glows are small pre-softened pictures stretched (`gfx::soft_glow`), not a live blur.
- **Speed:** /audio, /mic and /bin are answered in milliseconds (`app\src\jobs.rs`) and old temp files by the hub itself (`old_temp`).
  Lists that still need a PowerShell start (/tweaks, /tweaks/startup, 0.3-0.5 s each), and those
  three as well, go through `remembered()` in `hub\mod.rs`: answered from the last read at once, re-read in the background,
  warmed 20 s after start; `forget(key)` after anything that changes them. Add new slow lists the same way.
  Push, not polling: the hub reads the song once a second for everyone and, on a change (or a position jump), and after
  /artcolor, /live and every settings save, says `tell("song")` / `tell("look")` (`hub\mod.rs`: straight onto the event loop); the windows reload the song / settings in its windows at once. The windows' own timers are slow back-ups (10-30 s).
  Memory: the search (search.ps1) helper exits when idle (90 s, the sweep in `start_finder`, `hub\search.rs`; the Spotify one is gone: spotify.rs does it) and restart on the next use; the search panel wakes search on open (POST /search/warm). Don't add timed
  re-reads of the queue: they kept that 100 MB helper awake.
  A remembered "Next up" element can outlive the real one (still answers, zero rows), so every read and click first forgets
  every remembered element (`forget`, spotify.rs; trusting one caused "Nothing is queued up" while Spotify had 60). An empty read is then believed: no second one.
- **Beta try-outs** must stay removable: they only add a look or a runtime value (the album-cover colour is never
  saved over `settings.accent`). Game box art comes from Steam's own cache on the PC (`steam_cover` in `hub\games.rs`), never the internet.
- **PC tweaks** (`scripts\tweaks.ps1`): this-user settings only (HKCU, no admin), every one undoable from `data\tweaks-undo.json`, nothing applied
  without a click: one tweak = one click (undoable), the bulk buttons (switch on recommended, undo all, uninstall apps) ask twice. BIOS and overclocking are advice text only.
  Tweaks with `admin = $true` (HKLM, power plans) and all-users startup apps are handed to an elevated copy of the script
  (`Elevated`), so Windows asks first; it writes its failures to a `-Result` file. Never elevate the whole request: HKCU must stay the user's. Run it with `-SelfTest` after changing apply/undo, and `node scripts\test-tweaks.js` after changing the list.
  The page shows only the list's plain words (name, gain, cost); registry names stay behind "Details". "Changed by you" = on and in the undo
  record; `-Undo all` puts back exactly those. A tweak taken off the list keeps its entry with `gone = 'why'`: it can still be undone by whoever
  switched it on, never switched on. No tweak may switch off a Windows protection (the test refuses it).
- **The taskbar's background** (with Taskbar look on anything but Solid): `nbar.rs` paints the bottom of duskscape.'s own backdrop (same layers as
  Home and `nbg.rs`, sized against the screen above) instead of a real transparent window. A real one (tao
  `with_transparent`) was tried and drew a stray title strip; keep the painted version unless that is solved.
  With "Hide it until needed" (`barhide`) every monitor's bar slides by itself (`Slide`) and comes up over other windows, so it is really see-through (`nbar::see_through`): a layered window given its frame
  pixel by pixel (`gfx::surface_of`, `hand_over`), no copy of the background and nothing redrawn when that moves. A spot with nothing drawn lets clicks through, so `paint_back` lays an unseen trace over the whole strip: a right click beside the buttons opens the taskbar's menu.
  With "See-through taskbar" (`clearbar` extra) on, the bar on duskscape.'s monitor also carries on the Music page's cover; that is all the switch does now. Home POSTs `/live` ({page, art, dock height},
  `Home::send_prefs`), the hub hands it out as `liveView` in /settings, and the bar redraws the
  Music page's blurred cover, with the same sizes as Home. Change those sizes in both places.
  The same faint fixed grain (`gfx::grain_tile`) lies over Home, bar and backdrops, offset so it continues across the
  taskbar edge: separate windows dither dark gradients differently, which read as a faint line.
- **Layout "Edge"** (`nhome\edge.rs`): the top right panel is as wide as the strip's things were in the frame before
  (`strip_l`), so a changed width asks for one more draw (`again`, `nhome.rs`). Its colour (`panel_col`) is shared with the themes' taskbar tint.
- **Games page** (`load_library` in `nhome\data.rs`): GET `/library` = every installed Steam game with Steam's own
  `LastPlayed` and `SizeOnDisk` from its appmanifest, plus Roblox's newest log time. Play = POST `/library/play/<appid>`,
  right-click = `/library/where/<appid>`; both only accept appids from the last `/library` scan. Other Home games use `/go`.
- **Playtime** (`hub\games.rs`; off = `noplaytime` in `settings.beta`): Steam games use Steam's own minutes from every account's `localconfig.vdf` (per game, the account that played it last; only Playtime/LastPlayed/Playtime2wks are read, never keep anything else from that file). Other games: once a minute the hub asks duskscape.exe for the running program names (`procs`, jobs.rs) and adds the time to `data\playtime.json` (temp file + rename). A game whose program can't be told (a launcher, an unknown link) gets no number at all. `/library` carries the ready-made words (`time`, `since`).
- Music page: the top strip stays visible but floats over the album background. The user rejected both
  hiding it with a hover reveal (felt jumpy) and hiding it outright (hard to get off the page).
- Edit mode: dragging a top/left edge measures where the far edge landed and shifts by the difference, so boxes the
  layout anchors at the bottom (the music bar) shrink in place. A click selects the button/tile, not its text.
  Undo/redo (Ctrl+Z / Ctrl+Y, `neditor.rs`): any new code that changes `settings.styles`, `decor` or `fontAll` must go through the editor's undo (every save sends all three).
- **Queue covers** (`qcovers` extra): one of the four things in duskscape. that go online (`README.md` lists them). `queue_cover` in `hub\system.rs` sends a song's
  title and first artist to Deezer's public search. Keep it its own off-by-default switch, and say so wherever it is offered.
  The menu's covers are fetched when the queue is read (`Msg::QueueCovers`, `preload` in `npop.rs`), not at the click: three at a
  time, only new songs. With a queue style other than the Up next line nothing reads the queue before the click, so nothing is ready.
  The hub's store of covers must never be emptied whole (that threw away the ones loaded ahead): past 60 it keeps the queued songs'.
  Every queue read (the menu's too) forgets the remembered list and reads all of it: after a pick the old list still answered,
  and the menu showed only the few songs after the picked one.
- **Staying in front**: clicking duskscape. itself while it is raised sends no `pin`; `main.rs` drops it back when another
  program's window comes to the front (`main_was_front`). Esc, the Windows key and opening something still send `pin`. A backdrop with its search open does the same,
  and its search shuts (`back_was_front`).
- **Monitors** (`monitors.rs`, `windows.rs`): a monitor's number moves when one is plugged in or another becomes the main one, so the
  chosen one is followed by Windows' name for it (`monitor_for`, tested) and its new number saved. duskscape. sizes every window in real
  pixels itself: `window_rules` refuses the size Windows suggests on a zoom change (WM_DPICHANGED), and `main.rs` asks for the redraw.
- **Screens off** (`SCREEN_OFF`, `window_rules`): Home counts as covered (`behind`) and the backdrops' tick does nothing; both are drawn
  again when the screens come on.
- **The tick** in `main.rs` (`MainEventsCleared`) runs after every message and every wake. Windows says when a window
  changes (`events.rs`: `SetWinEventHook`, out-of-context only, removed while Valorant runs) and `Msg::WinEvent` runs the
  tick at once, at most every 30ms (for changed titles alone once a second), with the window list. The timer is only the safety net: 450ms when idle, 150ms while
  the tick counts time (`waiting`), 40ms with a sliding taskbar, 16ms mid-slide, 1s in Game mode. `timed` chores (hub,
  Valorant, Windows' taskbar) stay at 450ms; the window list also refreshes every 1.8s unasked. Anything new that needs
  a quick pace must add itself to `waiting` or a `next_wake`; a wake time left in the past spins the loop at 100% CPU.
- **First run**: no `data\settings.json` means a new user, and Home opens the setup (`nsetup.rs`). `config\apps.json`
  is git-ignored and created from `config\apps.default.json`; never commit a personal `apps.json`.
- **Taskbar pins**: `settings.barPins` / `settings.barHidden` only. Do not write to Windows' own pin folder.
- **Scans** (Settings > Tools): recycle (never delete), and only files from a scan the server itself just made (`Hub::scan`, `hub\routes.rs`).
  "Whole PC" duplicates must keep skipping Windows, program and game folders (`pc_skip`): they hold identical files on purpose.

- **The taskbar over a background you chose** (a still picture too; the album's glow it draws itself) (`bar_sees`, `Under` in `nwall.rs`; `follow` in `nbar.rs`): the bar is its own window and can't share
  pictures, so the screen above draws its background as tall as the whole monitor and keeps the lowest rows (`Cut`) for the bar, which redraws right
  after it (only when that background changed: `Shown.n`). Anything new drawn in `Wall::under` must be handed on with `keep`, or it stops at the seam (test: `the_bar_carries_the_background_on`).

## Known limits

- Win+D still hides duskscape.; it sits above the real desktop, it does not replace it.
- The Windows-key extra uses a keyboard hook, so some games' anti-cheat may dislike it.
- `config\apps.json` (and the sort tools in the Tools tab) are specific to the PC it was made on.

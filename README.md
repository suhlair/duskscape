# duskscape.

**Stuck, or your taskbar is gone? Press Ctrl+Alt+Backspace:** the Windows taskbar comes back and duskscape. restarts. More in `What duskscape. touches.txt`.

**How to use it (controls, right-click menus, keys): [the manual](MANUAL.md).**

![duskscape. Home: an album cover, the clock, the song and your apps, all in the album's colours](docs/main.jpg)

A desktop for Windows 11 that moves with your music. It sits behind your windows, where the desktop normally is, and puts
your music, games, apps and PC stats in one place, coloured by the album you are playing. Its own taskbar and search are there if you want them.

Windows 11. Free. Everything stays on your PC: duskscape. goes online only for four things. Three are off until you
switch them on: the weather on Home (the town you typed goes to Open-Meteo), album covers in Spotify's queue (song names go to Deezer), lyrics (the song's name and artist go to LRCLIB). The fourth is on from the start, and you can turn it off in the first setup, on the notice itself or in Settings > General:
"Tell me when there's a new version" (it asks GitHub for the newest version's number when duskscape. starts, then once a day). It never downloads or installs an update by itself: only when you click Update, and only a file that carries our own update stamp (separate from the Windows signature, which duskscape. doesn't have).

## What it does

- **Home**: clock, now-playing card with controls, sound output and microphone pickers, your apps and games.
- **Music page**: big album art, a progress bar you can click to jump, volume, and a separate volume for each app.
- **Settings**: every choice on one page, with a search box: Themes, Colours, Background, Layout & size, Edit look, Home, Music, Games,
  Taskbar, Search & keys, Tools and General.
- **Scans** (Settings > Tools): find the biggest files in a folder, and find duplicate files in a folder or across the whole PC. Anything you remove goes to the
  Recycle Bin, never straight to deletion.
- **System page**: processor, memory, graphics card, storage, Recycle Bin.
- **Search** (start typing, or click the menu button): apps, Windows settings, and files and folders from Windows' own
  search index, with previews, "Run as administrator" and "Open file location". Right-click a result for the same.
- **Taskbar** (optional): pinned and open apps as icons, live previews when you hover, right-click menu. The Windows
  taskbar is only hidden while duskscape.'s is on, and comes back by itself if duskscape. ever stops.
  It can sit on any side of the screen, in three sizes. Looks: see-through, blurred, frosted, solid, or a floating "Glass" bar with white or full-colour icons, as wide as the screen or only as wide as your apps.
- **Right-click the background** for new folder, display settings, Personalize, Terminal, duskscape.'s settings and
  Close duskscape. "Show more options" is Windows' own desktop menu (View, Sort by, New, what other programs add), in the same look.
- **Second monitor**: shows the backdrop with a "Move duskscape. here" button.
- **Edit look**: click anything on screen and change its colours, outline, roundness, size, font, or drag it somewhere
  else and stretch it. One thing at a time or a whole group.
- **Your own widgets**: in Edit look, "+ Add" puts PC stats (ring, bar, number or graph), weather, a calendar, a to-do list
  or a music visualizer anywhere, on your other monitors too. Ctrl+click several things and "Save as widget" to keep them
  as one, or export them as a `.duskscapewidget` file for someone else. A widget is only data: it can't run anything.
- **Layouts**: eight arrangements of the Home page to pick from: Cover, Minimal, Stage, Headline, Focus, Edge, Picture, and Empty (you add the parts you want).
- **Backgrounds**: a picture, slideshow, video or GIF of your own (with a speed slider), music rings, moving ink or rain on the glass,
  and any of them drawn in small letters (ASCII). Pixel art can stay sharp. Right-click the background on Home for brightness and colour vibrancy sliders.
- **Mouse cursor**: a cyberpunk set, or any cursor pack of your own from a folder. Off brings back the one you had.
- **Style**: Mix (the album colour behind everything), Solid (one flat colour) and Neon.
- **Themes**: pick one of 21 ready-made looks (each shown before it is used, and easy to undo), save your whole look as one file to share, or load someone else's.
- **First-run setup**: a few short pages to pick a look, a layout, the music player and the taskbar, each shown on the screen as you pick it. duskscape. finds your apps, Steam games and folders by itself; "Change" shows the list.
- **Look switches** (Settings), each next to what it changes: colours that follow the album cover, a full now-playing
  Music page, bigger text and tiles, high contrast. Fourteen colour themes, with "Back to my colours".
- **PC tweaks** (an extra): Windows settings grouped by what you get (faster games, a quicker PC, fewer ads, more privacy, a
  tidier Start menu and taskbar, quieter notifications, less clutter), with a search box, each in plain words with what it costs, each undone by switching it off, or all at once in "Save and undo"; the few with
  a real trade-off are folded away under More in their group; optional removal of preinstalled apps; your tweaks saved to a file and loaded on another PC; and advice for your own parts (memory profile, BIOS, overclocking).
- **Its own taskbar** in place of Windows', with the apps you have pinned (untick it in the first setup, or in Settings > Taskbar, to keep Windows' own).
- **Extras**, all off until you switch them on in Settings: Windows key opens duskscape.'s search, number keys
  switch page, microphone picker, screenshot (a Home button and a search tab), clipboard in search, quick notes, close frozen apps, clear old temp files.

## Install

1. **[Download duskscape-setup.exe](https://github.com/suhlair/duskscape/releases/latest/download/duskscape-setup.exe)**, open it and press Install. It needs no administrator.
2. duskscape. isn't signed, so Windows may say "Windows protected your PC". Click **More info**, then **Run anyway**, if you got it from here.
3. duskscape. opens with a short setup: pick a look, a layout, the music player and the taskbar. It finds your apps and games by itself; "Change" on the last page lets you untick any.

duskscape.'s own taskbar takes the place of Windows' (with the apps you have pinned there) unless you untick it in the setup; switch it any time in Settings > Taskbar.

- **Close it:** right-click the background, or the power button in the top-right corner, then **Close duskscape.**
- **Update it:** click "Version ... is out" at the top of the screen, then **Update now**. Or open a newer duskscape-setup.exe yourself (versions before 1.1.0 have no Update button). Your settings stay.
- **Remove it:** Windows Settings > Apps > Installed apps > duskscape. > Uninstall. It asks whether to delete your settings too.

## Make it yours

- **Which apps, games and folders show**: the first-run setup, then Settings (menu button, top-left) any time.
- **Looks**: Settings > Themes, Colours, Background and **Edit look**.

## Make it your own with an AI

You don't need to code. Download the source, open the folder in an AI coding tool such as Claude Code or Codex, and say
what you want changed. `CLAUDE.md` tells it how duskscape. works, how to build it and what never to touch.

To build it by hand: install Rust's GNU toolchain (`rustup-init -y --default-host x86_64-pc-windows-gnu`), close duskscape.,
then double-click `app\build.bat`. Start the result with `bin\duskscape.exe`; it keeps its own settings in that folder.

## Licence

Free to use, change and share, but not to sell: [PolyForm Noncommercial 1.0.0](LICENSE). The parts duskscape. is made with keep
their own licences: [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt). Made by suhlair.

## Safety

- The server listens on 127.0.0.1 only and refuses requests that don't come from duskscape. itself.
- The windows never send commands. They send "item 3 of that list" and the server looks up what to run from its own lists.
- Anything that deletes or shuts down asks twice (except the taskbar's End task, which ends the program at once, as Windows' own does). Nothing like that ever runs by itself.
- "Run as administrator" always goes through Windows' own permission box.

## Known limits

- Win+D ("show desktop") still hides duskscape.; it sits on top of the real desktop rather than replacing it.
- The Windows-key extra listens for that one key. The listener is removed completely while Valorant or
  League of Legends runs, or any game you set to "off" in its game profile; in other games it stays on. It never touches a game's files or memory.
- "Pin" and "Unpin" on duskscape.'s taskbar only change duskscape.'s own list. Windows does not let apps edit its pin list.
- The Spotify queue is read from the open Spotify app, which must be restarted once in a readable mode (duskscape. offers the
  button). It needs Spotify in English with its Queue panel open, and can break when Spotify changes its design.
- Apps pinned to the Windows taskbar from the Microsoft Store don't show as pinned.

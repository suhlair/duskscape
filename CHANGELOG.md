# Changelog

What changed in duskscape., newest first. One plain line per change.

## 1.1.4 (test release, 2026-12-31)

- **Search previews fixed:** a drawing with a clear middle showed up blank or cut off in the search's preview since the grey-box fix.
- **A moving background can't lock you out any more:** if duskscape. closes twice in a row within a minute of starting, it opens the next time with the video or GIF background (and the GIFs placed in Edit look) left still, and says so. Pick another one and it plays again.
- **Steadier on slow PCs:** duskscape. closed itself when its own server missed two quick checks in a row. It now takes four, and the reason is written down.
- **No more grey boxes round some icons:** a program that only has a small icon showed it tiny, in a thin grey frame, on the taskbar and in the app list. It now fills its place. Icons already saved are put right once.
- **Less processor work at rest with "Hide the taskbar" on:** while the taskbar is away, duskscape. looks round about twice a second instead of up to 25 times. The mouse at the edge brings the taskbar up as fast as before.
- **A lighter start:** the search helper no longer starts until something needs it, new icons are made by one helper program instead of one each, two taskbars read the pinned apps once, and the Tweaks lists are only read if the Tweaks page is on.
- **Less work while things move:** the visualizer over a video only redraws its own part, karaoke keeps its shade from frame to frame, and the small button on other screens is drawn the simple way.
- **The System page counts temp files much faster** on a PC with a big "claude" temp folder, because it skips the folders it never counts.
- Windows renaming themselves no longer wake duskscape. while its taskbar is hidden.

## 1.1.3 (test release, 2026-12-30)

- **Windows' own taskbar is no longer lifted to the front again and again while a game runs:** with a game profile that keeps Windows' taskbar (Valorant has it that way), duskscape. asked for it about twice a second, and each time it was put on top. That could make the mouse pointer flicker in the game. It now stays where it is.
- **duskscape. also runs on Windows 10 (22H2, 64-bit).** Tried in a test machine, not yet on a PC with its own graphics card. On Windows 11 all of this stays as it was. On Windows 10:
  - A Windows taskbar at the top, left or right, or several rows high, gets its own place back when duskscape. closes.
  - Windows 10's own search is recognised, so the Windows key goes between it and duskscape.'s, and it can't be ended by mistake.
  - Menus, the volume and clock panels, the previews and the setup window get a thin edge, which Windows 10 does not draw itself.
  - Headings are no longer far too heavy and the song's times keep their fixed width, though Windows 10 lacks both fonts.
  - Search leaves out the two Settings pages Windows 10 does not have, and Tweaks the nine it could do nothing with.
  - "Open Windows' notifications" presses Windows 10's own key for it.
  - Store apps such as Mail get a full-sized icon, not a tiny one in the middle of a blue square.
  - Bare pieces of Windows, such as its hidden typing window, get no button on the taskbar.
  - Start over the whole screen is not taken for a game by Game mode.
  - Windows' taskbar, while you peek at it, stays until Alt+Tab is closed.
- **duskscape. also starts on the "N" editions of Windows,** which come without Windows' video parts. A video background there needs Microsoft's free Media Feature Pack.
- **Less graphics memory, the same picture:**
  - A plain MP4 (H.264) video is shown straight from where the graphics card unpacks it, with no copy of each frame: about 3 MB less at 1920x1080.
  - A still background that fills the screen is kept in a smaller form: 1.8 MB less at 1920x1080, 4 at 2560x1440.
  - Two screens of one size share the picture of the moving ink, the music rings or a stretched live wallpaper: 3.5 MB less at 1920x1080, 14 at 4K.
  - The little stars are kept once for all screens and taskbars: 2.3 MB less for each one after the first.
  - A taskbar that is hidden, by itself or under a game, gives its memory back until it comes up: 0.4 MB each.
  - Home no longer holds the Music page's big cover, nor shadows and glows the layout never shows.
- **Going through videos no longer piles up memory:** what a closed video used goes back about a second after the switch. After a few switches that left 57 MB less behind, and the highest point was 110 MB, not 160.
- **A lighter start:** the check that your graphics card unpacks videos right is done once and remembered, until the card, its driver or duskscape. changes. A start with a video then needs 10 to 12 MB less RAM at its highest point.
- **A new background picture needs less RAM while it loads:** 7 to 8 MB less at the highest point, at every start and every change of picture.
- **GIFs placed in Edit look take far less RAM:** about 5 to 13 MB where it was 33 to 43, with every frame the same.
- **Settings takes less memory:** the pictures of the ready-made themes and your presets leave the graphics card when you go to another page of Settings (about 13 MB with 25 of them), and opening Themes needs 5 to 8 MB less RAM at its highest point.
- **RAM creeps up far less the longer duskscape. runs (NVIDIA cards):** the driver keeps a little for good each time a program starts a new thread, and duskscape. now uses the same few again. That was up to about 6 MB a day, worked out, not measured.
- **duskscape. gives freed RAM back sooner,** with Windows' newer way of handing out memory (Windows 10 version 2004 and later).
- **Game profiles: less work while programs start and stop.** The check for running games no longer reads the whole list of programs because one was just closing.
- **A little less RAM all the time:** a still background's file is not kept in memory once it is drawn, and drawing the background letters leaves 1 to 2 MB less behind.
- **Text on screen is kept in less than 1 KB of RAM a line, not 18:** about 1.7 MB less for every hundred lines, and drawing them takes a little less time. Every letter looks the same, turned ones too.
- **The moving ink and the music rings start faster:** the ink's first time after a graphics driver update takes 0.2 seconds or less, not 0.4, and the rings show after 4 thousandths of a second, not 85.
- **Two screens of one size share the background from Home too:** with a video under letters or rain, each still drew its own while Home was open, because the two counted the rain over heights one row apart. The graphics card now needs about 45% less time for the two backgrounds (3.3 ms, not 5.8, for each frame of the video in a test with two 1920x1079 windows). Home's rain sits up to 2 pixels elsewhere, as on the other screen.
- **Fewer drawings while a song plays:** over a moving background, the song's bar and time go along with the background's next frame and no longer ask for a drawing of all of Home between two of them.
- **Less copying with two screens:** while a page is open on one that draws its own background over the video (Games, System, Settings and Tweaks in the Edge and Picture layouts), the other no longer makes a copy of each video frame's background that nobody uses.
- **A plain taskbar over a video stands still again:** with a see-through look chosen only for while the search is open, or while it wears the colour of the window above it, it was drawn again for each frame of the video.
- **A video background with letters and rain is a little lighter on your graphics card** on two alike screens (drawing the background is about a tenth less work; playing the video costs what it did): the letters and the rain share one full-screen copy, and the Brightness is worked out once for both screens. The picture is exactly the same.

## 1.1.2 (2026-12-30)

- **Much less graphics memory with a video background:** up to 40% less on two 1920x1080 screens with a video, letters and rain. The picture is the same. What makes it up:
  - duskscape. now tells the graphics card itself how to unpack a plain H.264 video (its own smaller copies are that kind), with the two pictures it needs and not six. It first checks on your graphics card, with two tiny clips, that every pixel comes out right; if not, or with any other video, Windows does it as before.
  - The video uses the same connection to the graphics card as the windows, not one of its own.
  - Letters, rain and stronger colours are worked out in a frame that is already there, not in copies of their own.
  - A video is drawn in parts, so no full-size working picture is needed.
  - A screen covered before its video started lets the picture shown until then go.
- **Less RAM while duskscape. just sits there:** a plain MP4 background is read from the file one picture at a time, not megabytes ahead; lines of text from pages you closed are let go within seconds; and the song's cover is no longer fetched again every second.
- **Two screens with the same video take about a third less of your graphics card:** the second one takes over the first one's finished background when both would be the same.
- **The Music page takes less of your graphics card:** the background its cover hides is no longer drawn under it.
- **A video could start out taking 35 MB or more too much and stay that way** when Windows wrongly said the graphics card had changed. That no longer happens.
- **Letters without gaps:** at a few lines on the screen the background letters were a touch off in brightness. They are right now.
- **Smaller jumps in memory:** a very big album cover, the Settings > Themes page, opening or exporting a theme and saving or restoring a backup no longer hold whole pictures and files in memory several times over.
- **A damaged video no longer stops the background:** it is skipped, and the next one plays.
- **A program's new icon shows on the taskbar:** an updated or changed program kept its old picture there; it is now made again when the program changes.
- **Rain and ASCII letters take less of your graphics card:** rain about half as much and letters about a sixth less. What is the same for a whole drop or letter is worked out once instead of for every pixel. It looks exactly the same.
- **Less graphics memory while a video plays:** about 6 MB less at 1920x1080, because Windows' video decoder keeps two pictures fewer. Every frame is the same.
- **Graphics memory left over after a song or page change goes back within seconds,** about 8 MB for each 1920x1080 screen. It could stay for up to a minute.

## 1.1.1 (2026-12-30)

### New

- **A search key of your own** (Settings > Search & keys > Search key, off until you pick one): F1 to F11, or a combination such as Alt + Space, opens duskscape.'s search from any program, for a broken Windows key or a keyboard without one. Games whose profile turns the Windows key off, such as Valorant, keep this key too.
- **A search button on the taskbar** (Settings > Taskbar, off until you switch it on): a magnifying glass that opens search, on every side, size and look of the taskbar.
- **Press the Windows key twice for Windows' own search:** once opens duskscape.'s search, and once more while it is open closes it and opens Windows' own. To just close ours, press Esc. Over a full-screen game the second press only closes it.
- **Rename your saved looks:** in Settings > Themes, click the name under a preset, type a new one and press Enter.
- **"No lyrics for this song" can be hidden:** its x hides it for that song or for good. The switch to bring it back is in Settings > Music.

### Better

- **Less graphics memory while a video plays:** about 28 MB less at 1920x1080. A video at your screen's size is now kept the compact way it is stored and coloured as it is drawn, so it is just as sharp and its colours are a touch truer.
- **Less graphics memory with a live wallpaper:** it is drawn straight onto the screen instead of into a picture of its own first, about 8 MB less for each 1920x1080 screen. It looks exactly the same.
- **Less graphics memory with Vibrancy or a brightness over 100:** the screen is changed a quarter at a time instead of copied whole, about 6 MB less at 1920x1080. It looks exactly the same.
- **Search finds many more Windows settings:** Memory integrity, Firewall, Real-time protection and the other Windows Security pages, restore points, User Account Control, mouse acceleration, page file, Task Scheduler and more. One typing mistake in a word is forgiven when nothing else fits ("memory integirty").
- **Karaoke is easy to find:** the microphone is always by the music buttons on Home, and right-clicking the song has "Karaoke" at the top. The first click asks whether duskscape. may look the words up online, then it starts. No more going to Settings first.
- **Karaoke words are easy to read on any background:** a soft dark shade lies behind them, and the lines still to come are brighter.
- **The Afterglow theme's light travels round the screen:** one long soft glow goes slowly along the edges, faster when the song gets loud or hits a beat, slower when it is quiet, and it stops when the music does. So does the background "Edge light" in any other look.
- The album cover on the Music page now grows in softly when the song changes, as it does on Home.

### Fixed

- **Arrow keys change pages on the first press:** after minimising a window, or a click on another screen's background, the keyboard could stay with a window that was no longer there, so duskscape. only heard the keys after a few clicks. Now Home gets it by itself, and with any click on the background.
- **Graphics memory left over after trying backgrounds goes back within seconds:** going through the live wallpapers left about 40 MB behind, which could stay for a minute or longer.
- "Save as preset" no longer leaves a crash note in Windows' own log: the hidden copy that takes the picture crashed while closing, after the picture was done.

## 1.1.0 (2026-12-29)

### New

- **An Update button, from this version on:** click "Version ... is out" at the top, then "Update now" (or "Update" in Settings > General). duskscape. gets the new version, checks that it is really ours, then closes and opens again. Your setup stays, and nothing downloads until you click. Don't want it at the top? Its x can hide it until the next version or for good; Settings > General still has the button. To get 1.1.0 itself, download the setup file once more.
- **Keep what was on your desktop:** the first setup now asks whether to bring over your old desktop or pick from a list. Apps, games, folders and loose files all show up on Home, as links: nothing on your real desktop is moved or copied. Do it any time later with Settings > Home > Bring over my old desktop, which asks for a second click and only adds what is missing. Undo beside it takes off only what it added, never what you had, and never a real file.
- **Live wallpapers** (Settings > Background > Live wallpapers, off until you pick one): twelve slow moving pictures drawn on your graphics card. Tide, Veil, Lantern, Dune, Mist and Orbit are made for duskscape.; Halo, Strand, Ribbon, Molten, Petal and Nacre are from Afterglow by sharknado55, used with permission. They keep their own colours or turn towards the album cover's, and a switch lets them speed up with the music.
- **A quick tour:** after the first setup a short card shows what everyone should know, and "Show me around" points at the real things one by one, with their keys and right-clicks. You can skip it at any step, and see it again from Settings > General.
- **Right-click any app, game, folder or file on Home:** open it, open the folder it is in, or hide it. The clock, album cover, music player and sound buttons can be hidden with a right-click too. To bring something back, go to Settings > Home: whole parts are under Show on Home; single apps, games and files, and the widgets, are in their own lists there.
- **Hid something by accident?** The message stays for 6 seconds and a click on it undoes the hiding. Later, right-click the empty background of Home: the top line brings back hidden parts, such as the clock or the music player. A single app, game or file comes back in Settings > Home. "Reset everything" in Edit look brings hidden parts back too, and one Undo there reverses all of it.
- **Drag open apps on the taskbar** into any order, also ones that are not pinned. The icon stays right under your mouse and changes places half way over the next one, and an app opening or closing meanwhile no longer drops it. Pinned and open apps can be mixed; the order of the pinned ones is kept, the others keep their place until they close.
- **Four mouse cursors** (Settings > General > Mouse cursor, off until you pick one): Cyberpunk (a slim neon blade), Minimal dark, Pixel art and Glass, for all of Windows. Only the busy ones move. "Your own" uses any cursor pack from a folder, and Off brings back the cursor you had. Removing duskscape. does that too.
- **A short Glass taskbar:** in Settings > Taskbar, set Taskbar look to Glass, then switch on "Only as wide as its apps" under it (off until you do). The bar is only as long as what is on it, in the middle, like a dock, and your background shows beside it.
- **Your own keys for changing pages** (Settings > Search & keys > Page keys): pick a key for the next page, the previous page, or one page. A letter you pick no longer starts a search.
- **Easier ways back to Home:** a Home button at the top left of Settings and Tweaks, Esc on their first page, and right-click the background of any page > Back to Home.
- **The System page shows every drive,** not only C:, each with its free space. Click one to see what fills it. To see one drive at a time instead, switch on "One drive at a time" in Settings > Tools.
- **Hide the page switcher** (Settings > Layout & size): no dots or page names at the top. Keys 1 to 9 and the left and right arrows change page, and it comes back while your mouse is at the top of the screen, so you are never stuck. In the Edge and Picture layouts the panel at the top right closes in round the power button meanwhile. "Never show it" under it keeps it away for good; right-clicking the background still gets you to Home and Settings.
- **Select several things in Edit look:** drag a box over them, then move or delete them together (duskscape.'s own parts are only hidden).
- **Animation speed:** a slider under Animations (Settings > Layout & size), from four times slower to four times faster. The middle is as before.
- **Add your own files and folders to Home:** Settings > Home > Files, then "Add a file" or "Add a folder". Taking one off Home never deletes the real file.
- **Scroll on the taskbar to change the volume** (Settings > Taskbar > More > Scroll to change the volume, off until you switch it on): turn the mouse wheel over the taskbar, 4% a notch. Windows' own volume bar shows as you do.
- **Everything in the Picture layout can be hidden:** right-click the clock, the date or the song at the bottom left to hide that part everywhere, or only that corner.

### Better

- **"Hide it until needed" works on every screen.** It only hid the taskbar on your main screen before. Now each screen's taskbar hides by itself, comes up when you touch that screen's edge, and big windows there get its room too.
- **A taskbar that hides is see-through now:** with "Hide it until needed" on, most taskbar looks show only their buttons, and Glass its panel. It used to bring a strip of your wallpaper with it, over Home and over other windows. Blurred and Frosted are a plain see-through tint while the taskbar hides. Solid, the look duskscape. starts with, stays a solid bar, and Normal keeps a plain colour with the Solid style or over a video or slideshow. Right-click anywhere along that edge, also beside the buttons, for the taskbar's menu (Minimise all windows).
- **Moving backgrounds use much less processor time:** duskscape. sleeps until the next frame is due, where it used to check the clock over and over, and each screen gets frames at its own speed, so a slower second screen no longer gets ones it cannot show. The Glass taskbar keeps the pictures its blur is made from, too. Everything looks the same.
- **Video backgrounds are lighter:** each frame stays on the graphics card, about half the work per frame and less memory. They look the same.
- **4K video backgrounds use about half the graphics memory** on a smaller screen, and far less of the graphics card: duskscape. makes one copy of the video at your screen's size (about 15 seconds, once, never during a game; at most 1 GB for all copies, in `data\smaller`). Your own file is never touched.
- **The Music page is much lighter:** while the album cover hides your background, the background rests and goes on where it stopped when you leave. The music rings do less too, most of all while the music is paused.
- **Much clearer ASCII letters:** faces, hands and clothes can be made out now, even in a dark picture. Outlines are thicker and run through the letters, letters have bolder strokes, small things like eyes keep their own colour, and dark skin and clothes are brighter and no longer turn blue. Black stays black. It takes no more memory or graphics card work than before.
- **Sharper, calmer ASCII letters over a video:** they read every pixel of it now, so eyes and mouths are clearer and moving parts flicker less.
- **Windows' own search flashes less when you press the Windows key:** now and then Windows passes duskscape. by and opens its own search first. duskscape. now closes it at the first look instead of the fourth, and sets its key listener up again at once, so the presses after it are caught.
- **Safer updates:** before an update replaces anything, setup saves a copy of your settings and apps list in data\before-update.
- **Animations are on in full from the start,** also where Windows' own "Animation effects" is switched off. A choice you made yourself stays.
- **An added clock, date or text has a box that fits its words.** Drag a corner to make the words bigger or smaller. A wide time is no longer cut off.
- **Less RAM the longer it runs:** duskscape. kept up to 2000 laid-out lines of text, each with its own copy of the "…" sign. Now it keeps the few hundred it can use, and they share one. A moving GIF also needs about a third less RAM at full screen size, and a song's cover is let go once its glow is made.
- **Less RAM and CPU:** duskscape. no longer uses the graphics card driver's own helper threads (about 45 fewer). With the music rings moving that took about a fifth off its CPU use, and about 4 MB off its RAM. Everything looks the same.
- **Much less graphics memory** with the Empty layout, with parts hidden in Edit look, and while searching Settings: about 80 MB less.
- **Less graphics memory while nothing moves:** 10 seconds after the last change, a screen hands its own frame back (about 8 MB each at 1920x1080). Windows keeps showing the picture, and the next frame is made again at once.
- **Less graphics memory under other windows:** a covered screen also hands back the music rings' picture, and in a full-screen game its icons and covers too. They are made again when you come back to it.
- **Covered screens really rest:** with a moving background, a screen hidden under other windows still asked to be drawn about 20 times a second, for nothing. Now it stops until you can see it again.
- **The System page's lists of running programs are much lighter:** with "Close frozen apps" switched on, or "What's using memory" open, duskscape. started a Windows helper every 5 seconds, about half a second of CPU time and 85 MB of RAM each time. Now it reads the list itself in about a hundredth of a second, with no extra program.
- **Moving ink and rain are lighter:** the ink takes about a quarter less graphics card work, its bubbles about a third less and the rain about a fifth less, with the same picture.
- **Backgrounds never draw more frames than your screen can show,** whatever "Frames per second" says: the extra ones were work for nothing.
- **A little less CPU while something moves:** duskscape. checked what the other windows were doing on every drawn frame. Now it checks when Windows says something changed, and about twice a second otherwise.
- **Less work while Valorant is open:** duskscape. checked every window about 7 times a second for as long as the game was open, even in the background. Now it does so about twice a second.
- **A hiding taskbar does less at rest:** with "Hide it until needed" on, duskscape. looked at the mouse 25 times a second all day. Now it does only while the mouse moves, and about 7 times a second when it lies still.
- **Your Start menu's app list is no longer read every 10 minutes:** each time, that started a Windows helper. Now Windows says when an app was added or removed, and the list is read then (and every 6 hours to be safe), so new apps show up in search sooner.
- **Fewer needless redraws:** dragging a slider draws Home about half as often, and moving over one monitor's taskbar no longer redraws the others. A taskbar or screen that is hidden, as under a game, waits until it is back.

### Fixed

- With a hiding taskbar, a maximised program that draws its own title bar (Malwarebytes) counted as a full-screen game, so the taskbar did not come up over it.
- Switching Shuffle favourites on changed the layout at once, and with it how bright the background of Settings was. Now the first new look comes when you next come back to duskscape. or go to Home (with "Every 25 min", once 25 minutes have passed), and shuffling never changes that brightness.
- Using a preset saved before the vibrancy sliders existed set your vibrancy back to normal. Now it leaves it alone.
- While you dragged a slider, Home faded from the album cover's colour to your plain colour and back at every step.

## 1.0.3 (2026-12-27)

- **New taskbar look "Glass"** (Settings > Taskbar > Taskbar look): a floating glass bar with round ends and your background blurred behind it. The app icons are white, or keep their own colours with the switch right under Taskbar look, there is a start button on the left that opens search and your app list, and the song sits next to it with a round cover (point at it for the play buttons). It works on all four sides and in every size.
- **Three moving pixel art themes** (Settings > Themes): Pixel City (a rooftop in the rain), Night Train (hills sliding past the window) and Sky Islands. All three are original drawings, with a pixel clock; everything else stays in the clean font so it is easy to read.
- **Pixel art backgrounds stay sharp:** Settings > Background > Fit > Pixel art shows a small pixel picture or GIF with hard edges instead of blurring it.
- **New font "Duskscape Pixel"** in Edit look's font list, for the clock or anything else.
- **Home brightness:** right-click the background on Home and drag the slider, darker or brighter. It works on every background, ASCII letters, videos and pictures too, and changes only the Home page and your other monitors. The middle is the normal brightness.
- **More vivid ASCII letters, and a vibrancy slider:** the letters' colours are stronger from the start (greys and whites stay as they are). With ASCII letters on, right-click the background on Home and drag "Colour vibrancy", softer or much stronger. It is saved with presets and themes.
- **Colour vibrancy for every background:** the slider is there for pictures, videos and GIFs too, not only ASCII letters. Right-click the background on Home. Letters keep their own amount.
- **Brightness and vibrancy change every monitor,** and you can right-click any monitor's background to reach them. Brightness used to change only the main screen.
- **Steadier page changes:** if the PC stalls for a moment in the middle of a page change, the animation now carries on from where it was instead of freezing and jumping to the end. duskscape. also no longer tidies its memory right before one, and the taskbars redraw less.
- **ASCII on the Music page:** with ASCII letters on, right-click that page's background to turn them off or on just there. It was only in Settings.
- **Your own background keeps its own colours:** the album cover's colour no longer glows over the right side of a picture, video or GIF you chose.
- Fixed: on the full screen Music page your wallpaper showed faintly through the album cover's colours, and came back for a moment when you skipped a song.
- **Edge and Picture layouts, the song panel at the top:** smaller buttons, a volume slider with a mute button, and a queue button (with "Show what's up next" on) that lists the songs coming up.
- **A manual:** `MANUAL.md`, linked at the top of the GitHub page, lists the controls, right-click menus and keys.
- **Edit look's panel starts at the top right** and grows downwards. If you dragged it somewhere, it moves up by itself when it gets taller, so it never runs off the bottom of the screen.
- **Taskbar sizes are smaller:** what was Small is now Medium, and new copies start with it. Small is a new, thinner one, Large is as tall as Windows' usual taskbar, and the oversized one is gone. A size you already picked stays as big as it was, only its name changes (the oversized one becomes Large).
- **The duskscape. name on the taskbar is off from the start** (bottom left). Turn it on in Settings > Taskbar, or right-click an empty part of the taskbar. A copy you already use stays as it was. Search is still the top-left button on Home, or just start typing there.
- **Less graphics memory:** what is no longer needed (pictures of the last song, theme or page) is handed back to Windows once a minute. It used to be kept until you closed duskscape. A screen fully covered by other windows gives its own memory back too. A second screen that is covered no longer draws its moving background. ASCII letters need a quarter of the memory they did, too. Everything looks the same.
- **An easier first setup:** five short pages in place of one long list. New people pick a look, a layout, the music player and if the background follows the song, and the taskbar with or without the duskscape. name. Every pick shows on the screen behind it straight away. The usual apps, games and folders are picked for them, with "Change" to see the list.
- **"Find my apps and games again" in Settings now shows only that list,** so it can't change your look or your taskbar.
- **duskscape. tells you when a new version is out, on from the start.** It asks GitHub for the version number once a day and never downloads or installs anything. Turn it off in the first setup, with the x on the notice, or in Settings > General. A copy you already use keeps the choice it has.
- **Fixed, in the new things above and a few close to them:**
  - The first setup no longer keeps duskscape.'s own starting look as "your old look": going back to it weeks later wiped everything changed since.
  - The first setup says so when the look you picked keeps games or folders off the main screen, and "Open when I sign in" is kept if you go back and skip the rest.
  - Glass taskbar: sharper icons, a clock that fits its box on a Small bar at the side, and no "Show the duskscape. name" line that did nothing.
  - Pixel art fit: square, tall and very big pictures now show properly, and carry on sharp behind the taskbar. The fit no longer stays on for the next theme's photo.
  - Using a moving theme again while it is playing works, instead of "is the disk full?".
  - Brightness and vibrancy sliders: a touchpad moves them in normal steps, not straight to the end, and opening "Show more options" while holding one no longer changes the brightness.
  - A theme or preset with ASCII letters no longer borrows the last one's vibrancy, and Slate and Night Snow no longer borrow Album Glow's cover settings.
  - The taskbar shows the right part of the background after it slides back in, after a monitor is plugged in or out, and when the background changes behind a full-size window.
- **26 older bugs fixed,** all of them already in 1.0.2:
  - Up next no longer skips songs when a remix or live version of the playing song is later in the queue.
  - Switching the taskbar on or off right after plugging in or unplugging a monitor could crash duskscape. or leave the new monitor empty.
  - The Focus layout and karaoke no longer redraw the whole screen nonstop for a record or bars they don't show.
  - Edit look: dragging a part is smooth instead of sticky, Undo no longer mixes the look before a theme, preset or reset into the new one, and Chinese, Japanese and Korean text can be typed there.
  - The duplicate finder keeps the last copy of a file when the others were deleted somewhere else, and says it couldn't finish when it can't read your drives.
  - Saving a backup over an old one no longer ruins the old one if the drive is full or gets unplugged.
  - "Find my apps and games again" brings back an app, game or folder you hid, if you tick it.
  - A picture that came with a theme no longer follows you into later themes through a preset.
  - The Recycle Bin card shows what is in the bin now, not what was there on your last visit.
  - Search: nudging the mouse no longer changes what Enter opens, and "Run as administrator" is only offered where it works.
  - Settings and Tweaks: the wheel and clicks work before you move the mouse, dragging the volume or song position no longer freezes, and opening Settings closes a closer look or scan left on top.
  - Settings says why "Date under the clock" or a widget choice does nothing where it can't show.
  - Home: no empty dark box with the Music part off and no apps, and readable Output and Mic names on narrow, zoomed screens.
  - Raindrops on a second monitor are no longer cut off at the taskbar.
  - Lyrics: none at wrong times for players that don't report a song's length, and in karaoke the highlight follows the mouse when the lines move.
  - If another account or program is using duskscape.'s port, it says so instead of doing nothing.

## 1.0.2 (2026-12-27)

- **New layout "Edge"** (Settings > Layout > Edge): panels grow out of the screen's edges. The song pill at the top opens into the player under the mouse, your apps are in a slim panel on the right side, and search rises from the bottom.
- **New layout "Picture"** (Settings > Layout > Picture): only your background, with a small clock and the song in the corner, and the page dots at the top right. Move the mouse to the top or the right side of the screen and the panels slide in.
- **Three new themes with pictures:** Great Wave, Last Light and Aurora. The pictures are free to use; their sources are in gallery/PICTURES.md.
- **The taskbar can go on any side of the screen:** bottom, top, left or right, in Settings > Taskbar > Side of the screen. At the left or right it is a slim strip of icons with a small time and the music buttons.
- **Taskbar sizes:** Small, Medium or Large in Settings > Taskbar > Size. "Like Windows" keeps it as tall as Windows' own, as before. Your windows make room for the size you pick.
- **Rain on the glass:** Settings > Background > Particles > Rain. Drops land on the screen like on a window, and now and then one runs down and leaves a wet trail. It works over any background, and loud parts of a song bring more drops. The Rainy Window theme uses it.
- **ASCII letters:** Settings > Background > Effects > ASCII letters draws your background (picture, video, GIF, rings or ink) in small letters in its own colours, whatever song is playing. Pick Still or Flicker, and set how big the letters are. "ASCII on the Music page" turns them off for that page only.
- **Speed slider for videos and GIFs:** Settings > Background, from a quarter of the speed to four times it, live while you drag. It was five fixed steps behind "More".
- **Video backgrounds use far less RAM:** a short, calm loop (a GIF saved as a video, say) is read once and kept in a few MB, and Windows' video player is closed. Longer videos no longer keep a stock of frames ready. With ASCII letters on, a video is read at half size, which is all the letters can show.
- Fixed: a saved look came back without its background video or GIF when that file had been moved or deleted, and nothing said so. A preset keeps its own copy now, and says when an older one has lost its video.
- Fixed: page changes that were laggy only sometimes. With more than 60 MB in use, duskscape. handed its memory back to Windows every minute and had to fetch it again on the next page change. Now only a real spike is handed back, once, and never during a page change.
- Fixed: a looping video skipped over its last frame, a small hitch at every turn.
- Fixed: the Windows key opened Windows' own search while Task Manager, or a game running as administrator, was in front. duskscape.'s search comes up there too now. Valorant and League of Legends still keep the key to themselves.
- **Less graphics memory with two monitors:** the same picture or video is now kept once for all monitors instead of once for each, and rain on the glass needs one copy of the screen instead of two.
- **Clearer music rings:** they flow slowly between beats and push out hard on the real drum hits. In loud songs they used to move all the time, so the beat was hard to see. Songs without drums move as before.
- The "Edge" and "Picture" layouts have your apps on the right side instead of the bottom, so the taskbar can't cover them any more (with your taskbar on the right, they go to the left side). Edge's icons are smaller too.
- Right-clicking a taskbar icon (to end a task, say) no longer brings the little window picture up as well.
- Presets save at once: the button says so, one click makes one preset, and its small picture follows a few seconds later. Deleting one takes two clicks, however quick. A preset also brings back your Visualizer, Vinyl record and ring choices now.
- Fixed: "Up next" sometimes had no album cover. If the lookup failed once, it stayed empty until the next song; now it tries again.
- Fixed: a Clear taskbar was not fully clear. It kept a tint of the theme's colour, and with the Edge and Picture layouts it showed as a lighter strip on Settings and the other pages.
- Fixed: a see-through taskbar over a video of another shape than the screen, over Neon's shards, and on a second monitor set to Plain, now matches the screen above it.
- Fixed: after a crash on a zoomed screen (125% or more), the space kept free for the taskbar could be put back wrong.
- Fixed: many app icons on a small screen no longer fall off the end of a centred taskbar.
- Settings that do nothing in the Edge and Picture layouts now say so.
- In the "Edge" and "Picture" layouts the page dots are at the top right on every page, so they don't jump when you change page.
- Fixed: Game Mode can now be switched off from the Tweaks page, instead of the switch jumping back on.
- Fixed: "Check my PC" on the Tweaks page no longer gets stuck on "Checking..." when what it found is already switched on.
- Fixed: "Remove built-in apps" now says when the list couldn't be read and tries again when you reopen it, instead of showing "Looking..." forever.
- Fixed: the taskbar no longer keeps the last theme's colour when you switch from Great Wave, Last Light or Aurora to another theme.
- Fixed: Neon Night no longer keeps the blurrier album cover background from Album Glow.
- Fixed: on battery with "Pause" chosen, the music rings now take the new song's colour, or the new ring style's colours, straight away.
- Fixed: on battery with "Pause" chosen, the moving ink now follows a new Ink colours choice and the album cover's colour.
- Fixed: the moving ink no longer jumps to a different picture when you plug the charger in after starting on battery.
- Fixed: with the cover glitch switched on, the main screen no longer skips frames on big beats after the screen's resolution or zoom changes or the graphics card resets.
- Fixed: the taskbar shows the right time and song straight away when the screens come back on, instead of up to a minute later.
- Fixed: after the screen's refresh rate changes, moving backgrounds, the spinning record and the music rings follow the new rate within a few seconds, without a restart.
- Fixed: a to-do list placed on another monitor now shows the ✕ that removes a task, instead of an invisible one you could click by accident.
- Fixed: a long to-do list placed on another monitor can now be scrolled with the mouse wheel.
- Fixed: things placed on another monitor no longer sit in the wrong place or size for up to a minute after starting or moving duskscape. to a monitor of another size.
- Fixed: app and music buttons placed on another monitor work right after you close Edit look, instead of up to a minute later.
- Fixed: a visualizer on another monitor could now and then freeze that monitor's background after its resolution changed.
- Fixed: a to-do list with more than five tasks can now be scrolled on the Music, Games and System pages too, not only on Home.
- Fixed: a colour picked in Edit look now goes to the thing you opened the colour window for, even if you clicked something else in the meantime.
- Fixed: "Bring forward" and "Send back" in Edit look no longer need extra clicks that seem to do nothing when you have added things on several pages.
- Fixed: with the Empty layout, "Whole part" in Edit look's Add list now shows only on Home, the only page where it does anything.
- Fixed: "Maximise" no longer stretches small fixed-size windows over the whole screen; they are centred at their own size instead.
- Fixed: in the Picture layout with a hiding taskbar at the top, the top panels now open when you move the mouse to the top of the screen and back off the taskbar.
- Fixed: in the Picture layout, no dark smudge stays in the bottom left corner when the clock, date and song are all hidden.
- Fixed: in the Edge layout, the song player closes again after you drag the progress bar and let go outside it.
- Fixed: the time bar no longer jumps when you pause or resume right after skipping to another spot in the song.
- Fixed: double-clicking "What's using it" or "View storage" no longer opens the card and shuts it again at once.
- Fixed: double-clicking a folder in "What's using C:" goes into that folder only, not one further.
- Fixed: the Memory list left open no longer keeps checking your programs every 5 seconds while duskscape. is covered or you are in a game.
- Fixed: apps ticked in the first setup are no longer left out if a program is installed or removed while the setup is open.
- Fixed: "duskscape. settings" and "Add things" in the background's right-click menu now bring the main screen forward, so they no longer open hidden behind other windows or when picked on a second monitor.
- Fixed: "New folder" on the background now says so when the folder can't be made.
- Fixed: messages about Recycle and Show in the scan results are now drawn on top of the results, so you can read them.
- Fixed: a file you already deleted in Explorer now leaves the scan results when you press Recycle, instead of being blamed on an open file.
- Fixed: small files in the scan results show their size in KB instead of "0 MB".
- Fixed: "Open file location" on a game stored on a sleeping drive no longer holds up the music, settings and app launches until the drive wakes.
- Fixed: in the Stage and Headline layouts, a long list of games or apps now goes onto more lines instead of running off the edge of the screen.
- Fixed: Output and Mic can still be clicked in Stage and Headline after you hide the clock card or the music player.
- Fixed: after resizing the Home widgets in Edit look, clicks on your to-do list and in its typing box land where they should.
- Fixed: hiding the music player or the clock card no longer leaves an invisible album cover that still reacts to clicks.
- Fixed: searching Settings for "theme" shows the ready-made themes with their pictures, and your own presets too.
- Fixed: text left in the Tweaks search box no longer shows up as a search when you open Settings.
- Fixed: searching for "Pinned apps" with duskscape.'s taskbar off now says it needs the taskbar, instead of opening an empty page.
- Fixed: opening "Hide the taskbar on some pages" from Settings' search now opens the Taskbar page with its More part unfolded, so the setting is there.
- Fixed: searching for "Hide the taskbar on some pages" now says what is in its way instead of "Nothing found."
- Fixed: a screenshot started from search no longer has duskscape.'s own "Starting the snipping tool" message in the picture.
- Fixed: the Clipboard tab in search always opens with the newest text picked, so Enter can't copy an old one you can't see.
- Fixed: search no longer offers "Run as administrator" for .msi and .ps1 files, where Windows can't do it and nothing opened.
- Fixed: apps whose name starts with an accented letter now sit under the right letter in the A-Z list, instead of splitting it with a # heading.
- Fixed: opening the taskbar's size setting from search now shows that setting. It is called "Taskbar size" now.
- Fixed: the privacy note that comes with duskscape. now also says that Lyrics looks songs up online, on LRCLIB.
- Fixed: a backup with very large background pictures can always be restored; a picture that does not fit is left out and you are told.
- Fixed: adding the Bold file of a font no longer deletes the Regular one you added before.
- Fixed: a good picture saved with the wrong file ending (a WEBP named .jpg, for example) can now be added in Edit look, as a background and as a layer.
- Fixed: "Start with Windows" now shows off if duskscape. was disabled in Task Manager, and switching it on really makes it start again.
- Fixed: "Start with Windows" now also works when your user folder's name has letters from another alphabet.
- Fixed: with Up next set to an icon, the Music page now always has its queue button, not only after the queue was opened once from Home.
- Fixed: picking a song from the queue no longer makes Up next disappear for a while when Windows spells the song's name a little differently.
- Fixed: the clock's panel now shows your current notifications even while a game or video fills another monitor.
- Fixed: clicking the clock or the "^" button again now closes its panel instead of closing and reopening it.
- Fixed: after switching the sound output or microphone, the volume and mute shown are the new device's right away, so the mouse wheel no longer puts the old device's level on it.
- Fixed: muting a program in the volume mixer now silences all of its sounds, even when some were muted already.
- Fixed: when more programs make sound than fit on the screen, the volume mixer can now be scrolled with the mouse wheel over a program's name.
- Fixed: the Games page now updates "Jump back in", the last played time and the playtime when you come back from a game.
- Fixed: "Remove from games" no longer shows for installed Steam games, where it only deleted the cover you chose and the Home tile while the game stayed on the page.
- Fixed: Game mode no longer mistakes a full-screen video in a Store app such as Media Player for a game, and profiles made for Store games are now followed.
- Fixed: duskscape. no longer keeps every game's cover ready in memory all the time, only the first screenful, which saves memory with a big game library.
- Fixed: middle click, "Close active window" and "End task" on a taskbar icon now act on the window you used last, not a random one, when none of that app's windows is in front.
- Fixed: Discord and similar apps pinned in Windows no longer show twice on the taskbar, once as a pin and once as an open app.
- Fixed: apps like Discord that you pinned from duskscape.'s own taskbar keep working after they update, and a dead pin can be pinned again.
- Fixed: some programs' icons in the "^" panel could ignore a click or a right-click.
- Fixed: on a small or scaled screen, the song title on the taskbar now makes room before the last open apps are cut off.
- Fixed: in the Neon style, the pink shard at the bottom left of another monitor no longer breaks where it meets the taskbar.
- Fixed: a taskbar that hides itself no longer slides across the monitor next to it; on that side it now just disappears and comes back.
- Fixed: with Animations off, song lyrics now keep up with the singing instead of moving only once a second.
- Fixed: long Chinese and Japanese lyric lines now wrap onto new rows and fill in letter by letter instead of running off the screen.
- Fixed: lyrics timed by syllable no longer show a gap in the middle of a word.
- Fixed: a song could stay on "No lyrics", or use another version's timing, when Windows was slow to report its length after a skip.
- Fixed: in the Focus layout, the old lyric line no longer flashes back just before the singing starts again after a long break.
- Fixed: Arabic and Hebrew lyrics now show their words in the right order, from right to left.
- **Lyrics and karaoke.** Turn on Lyrics in Settings > Music, then the microphone by the music buttons: every line beside the cover, filling in word by word. Click a line to jump there. The song's name is looked up on LRCLIB, so it is off until you turn it on.
- **Afterglow, a new theme:** black, with a soft light round the screen's edge, and the cover alone in the middle. A bar of light goes slowly round the cover, faster when the song gets loud or hits a beat, slower when it is quiet, and the Music page shows the cover much bigger in this look. With Lyrics on, the words pop in as they are sung.
- New layout "Focus": just the clock, the cover (or the words) and the music buttons.
- **The moving ink runs with the song:** it slows down in the quiet parts, speeds up in the loud ones and gets a push on every beat. With nothing playing it moves as it always did.
- New background "Edge light", and a switch that makes the cover glitch on big beats. Both can be used with any theme.
- **A calmer Tweaks page.** It works like Settings now: a short list, click a group to open it. The stronger tweaks are under More in each group, and "Details" shows while the mouse is on a tweak.
- **Right-click the background** for one menu: New folder, Display settings, Personalize, Open in Terminal, duskscape.'s settings and Close duskscape. "Show more options" opens everything Windows' own menu has (View, Sort by, Paste, New, and what other programs add) in one click, in duskscape.'s look.
- **Save as preset:** Settings > Themes keeps your look as a picture you can click to get back. Resetting or trying other themes never touches it; only Delete does.
- Maximised windows fill the screen up to the bar, whichever side it is on. Windows' own setup is put back when duskscape. closes.

## 1.0.1 (2026-12-26)

- **Moving ink, a new background.** Two kinds: ink in water, and pools of ink with bubbles. Off until you pick it in Settings > Background > Moving ink.
- Ink colours: silver and gold, the colours of the album cover, or colours that slowly change.
- The circle of sound bars can stand on top of the ink, the taskbar carries it on, and themes can include it.
- **One Settings page.** Customize and the Settings tab in search are now one short list. Click a name to open it; the rarer options are under More.
- Everything about the taskbar is in one place: Settings > Taskbar.
- Options that can't do anything yet stay hidden until they can. Searching still finds every one.
- Frames per second: type any number from 5 to 360, next to the usual choices.
- Shorter, plainer words all over Settings.
- The ready-made themes use dots to switch pages.
- The ready-made themes all use one clean font now, and their preview pictures show it.

## 1.0.0 (2026-12-26)

- First release.

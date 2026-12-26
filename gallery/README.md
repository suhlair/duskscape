# duskscape. theme gallery

Themes for duskscape., the Windows desktop replacement. A theme is one plain file (`.duskscapetheme`) that changes colours, layout, looks, and can carry a wallpaper, a background video or GIF, and pictures.

## Install a theme
1. Download the `.duskscapetheme` file from the gallery page.
2. In duskscape.: Customize > Themes > Import. Or double-click the file once "Open theme files with duskscape." is switched on.

## Submit a theme
1. Fork this repository.
2. Add a folder `themes/<short-name>/` (a-z, 0-9 and `-`, up to 40 characters) with:
   - `theme.duskscapetheme` (any name ending in `.duskscapetheme`)
   - `screenshot.png` or `screenshot.jpg` (2 MB at most)
3. Open a pull request. A check runs by itself and tells you what to fix. The owner looks at it and merges it.

## Rules
- Data only: just the theme file and its screenshot, nothing else in the folder.
- Sizes: whole file 64 MB, wallpaper 8 MB, background video/GIF 30 MB, up to 20 pictures of 8 MB each, preview shot 2 MB.
- No fonts. Font files are not allowed.
- Your own work, or work you may share. Nothing offensive.

Test before you submit: `node tools/check.js themes/<short-name>`

## Why this is safe
- A theme is only settings. duskscape. checks every field itself and refuses anything it does not know. No field can open a program, a link or a script.
- Pictures and videos are only drawn by Windows' own readers. They never run.
- Before a theme is published, the gallery re-saves every picture and video fresh (metadata and extra bytes are dropped).
- Never run an `.exe` someone calls a theme. A real theme is never an `.exe`.

## The placeholder
`themes/example/screenshot.png` is a tiny placeholder. Replace it with a real screenshot.

## For the owner
1. Create a new public GitHub repository and copy the contents of this `gallery` folder into its root (including `.github`).
2. Copy `bin\duskscape.exe` to `tools\duskscape.exe` so the check can run duskscape.'s own `--check-theme` and commit it there. The checks run on GitHub's machines and fail without it: only duskscape. itself can tell whether a theme's colours, layouts and names make sense. Copy it again whenever duskscape. can put something new in a theme, or the gallery refuses those themes.
3. Settings > Pages > Source: "GitHub Actions".
4. Approving = merging a pull request into `main`. The publish workflow then cleans every theme with ffmpeg and rebuilds the site.
5. Settings > Branches: require the `check` workflow to pass before merging.

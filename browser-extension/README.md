# Murmur bridge (Chrome, Edge, Brave)

Sends what YouTube, YouTube Music, Crunchyroll, Netflix and Prime Video are playing (the last three are off until you tick them in the options) to the app on this computer, so it can show it on Discord.

## Install (developer mode)

1. Download `murmur-browser-extension.zip` from [Releases](https://github.com/ElZestia/murmur/releases/latest) and unzip it. If you cloned the repository, use this `browser-extension` folder instead.
2. Open `chrome://extensions` (or `edge://extensions`, `brave://extensions`).
3. Turn on **Developer mode**.
4. Click **Load unpacked** and choose the folder.
5. Open the extension's **Details → Extension options**.
6. In the app, open **Settings → Sources**, press **Details** next to Browser extension and copy the token.
7. Paste it into the options page and press **Save**.

The app must be running. Keep the port 47831 free on this computer.

## Adding a site

Each site's reading code is one file in `sites/`. It defines `SITE` (see the top of `content.js`). Add the file, a `content_scripts` entry in `manifest.json` that loads it before `content.js`, and the site's host in `SOURCE_PREF` in `background.js`. In the app, add a file for the site in `src/sources/browser/sites/` and name it in that folder's `mod.rs`.

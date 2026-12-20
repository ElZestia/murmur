# Murmur bridge (Chrome, Edge, Brave)

Sends what YouTube, YouTube Music, Crunchyroll, Netflix and Prime Video are playing (the last three are off until you tick them in the options) to the app on this computer, so it can show it on Discord.

## Install (developer mode)

1. Open `chrome://extensions` (or `edge://extensions`, `brave://extensions`).
2. Turn on **Developer mode**.
3. Click **Load unpacked** and choose this `browser-extension` folder.
4. Open the extension's **Details → Extension options**.
5. In the app, open **Settings** and copy the token under **YouTube in the browser**.
6. Paste it into the options page and press **Save**.

The app must be running. Keep the port 47831 free on this computer.

## Adding a site

Each site's reading code is one file in `sites/`. It defines `SITE` (see the top of `content.js`). Add the file, a `content_scripts` entry in `manifest.json` that loads it before `content.js`, and the site's host in `SOURCE_PREF` in `background.js`.

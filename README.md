<p align="center"><img src="design/logo/kit/murmur-symbol-app-icon.svg" width="120" alt="Murmur logo"></p>

# Murmur

A custom Discord Rich Presence app. Show what you're playing, or a status you write yourself, on your Discord profile, quietly.

Murmur lives in your menu bar or tray. It can follow what you play (desktop player, or YouTube, YouTube Music, Crunchyroll, Netflix and Prime Video in your browser) and turn it into a Rich Presence card. Or you can write your own card from scratch: any activity type, any text, images, buttons and a timer.

<p align="center"><img src="docs/screenshots/main.png" width="300" alt="Murmur main window showing a track"></p>

<p align="center"><img src="docs/screenshots/settings.png" width="620" alt="Murmur settings with the What friends see preview"></p>

## Features

**Now playing**
- Reads your desktop player and, through a small extension, your browser.
- Appears when something plays, clears when it stops. Paused tracks can stay or clear.
- Covers and song links come from Apple's public iTunes search.

**Custom statuses**
- Write your own card: activity type (Playing, Listening to, Watching, Competing in), two text lines, large and small images with hover text, up to two buttons.
- Add a timer: counting up from when you turned it on or from a set time, or counting down to one.
- Save up to 50 statuses, switch between them in one click, and share them as text.
- Show a custom status instead of what's playing, or only when nothing plays.

**You stay in control**
- Choose the three lines, the prefixes ("by", "on"), the progress bar, a song link, a play button and one custom button.
- Turn each player and site on or off.
- Use your own Discord application ID, so your card shows your app's name and icon.
- A live "What friends see" preview in Settings shows the card before anyone else does.

**Local first**
- No account and no service of ours. Playback is read on your computer and sent only to your own Discord.
- The browser bridge only accepts reports that carry a token the app issued.
- It starts as a normal desktop app on every platform. No terminal window.

## Platforms

| Platform | Desktop player | Browser extension | Tray |
|---|---|---|---|
| macOS | Apple Music today | yes | menu bar |
| Windows | Apple Music today (system media session) | yes | system tray |
| Linux | not yet | yes | not yet (closing the window quits) |

Custom statuses work everywhere. Desktop players are added one at a time. Linux support is new and has only been built through CI, not tested by hand.

## Install

Download the installer for your system from the [Releases](../../releases) page: macOS `.dmg`, Windows installer, Linux `.deb`.

The builds are not signed yet, so macOS (Gatekeeper) and Windows (SmartScreen) show a warning the first time. On macOS, allow Murmur to control Music when asked.

## Use

1. Open Murmur and keep Discord running on the same computer.
2. Turn on **Show on Discord**, from the window or the tray menu.
3. Play something, or pick a custom status.

### Browser extension (Chrome, Edge, Brave)

1. Download `murmur-browser-extension.zip` from Releases and unzip it.
2. Open `chrome://extensions` and turn on **Developer mode**.
3. **Load unpacked** and choose the unzipped folder.
4. Copy the token from Murmur's **Settings → YouTube in the browser**, paste it into the extension's options, and press **Save**.

Murmur must be running, and port `47831` must be free. Crunchyroll, Netflix and Prime Video are off until you tick them in the extension options. More in [browser-extension/README.md](browser-extension/README.md).

## Build from source

Needs a current stable Rust (edition 2024, Rust 1.85 or newer).

```sh
cargo run --release
cargo test
```

On Linux, install `libssl-dev libgtk-3-dev libxdo-dev libayatana-appindicator3-dev` first. To make installers:

```sh
cargo install cargo-packager --locked
cargo packager --release   # output in dist/
```

Pushing a `v*` tag builds installers for macOS, Windows and Linux (`.github/workflows/release.yml`).

## Good to know

- Discord limits how long status text can be. Covers can be missing when the public search has none.
- A browser source is only as good as the page it reads.
- The logo and its guide are in `design/logo/`.

## License

[MIT](LICENSE). The bundled Schibsted Grotesk font is under the SIL Open Font License (`assets/fonts/OFL.txt`).

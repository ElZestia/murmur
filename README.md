<p align="center"><img src="design/logo/kit/murmur-symbol-app-icon.svg" width="120" alt="Murmur logo"></p>

<h1 align="center">Murmur</h1>

<p align="center">
  A quiet, customizable Discord Rich Presence app.<br>
  Show what you’re listening to, watching or playing — or any status you write yourself.
</p>

<p align="center">
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-blue.svg"></a>
  <a href="../../releases"><img alt="Latest release" src="https://img.shields.io/github/v/release/ElZestia/murmur?include_prereleases"></a>
</p>

<p align="center"><img src="docs/screenshots/main.png" width="300" alt="Murmur’s main window showing the current track"></p>

---

## Contents

- [Overview](#overview)
- [Features](#features)
- [Supported platforms](#supported-platforms)
- [Installation](#installation)
- [Getting started](#getting-started)
- [Browser extension](#browser-extension)
- [Dota 2](#dota-2)
- [Privacy and security](#privacy-and-security)
- [Building from source](#building-from-source)
- [Project layout](#project-layout)
- [Contributing](#contributing)
- [Known limitations](#known-limitations)
- [License](#license)

## Overview

Murmur lives in your menu bar or system tray and turns what you’re doing into a Discord Rich Presence card. It can follow your desktop music player; YouTube, YouTube Music, Crunchyroll, Netflix and Prime Video in your browser; and live Dota 2 matches. You can also write a card from scratch: any activity type, any text, images, buttons and a timer.

Everything runs on your computer. There is no account and no server of ours; what Murmur reads is sent only to your own Discord client.

<p align="center"><img src="docs/screenshots/settings.png" width="620" alt="Murmur’s settings window with the “What friends see” preview"></p>

## Features

### Now playing

- Reads your desktop player and, through a small extension, your browser.
- Shows a card when something plays and clears it when playback stops. Paused tracks can stay or clear.
- Fetches covers and song links from Apple’s public iTunes Search API.

### Dota 2 matches

- Shows your hero, level, kills/deaths/assists and the running match clock.
- Uses Valve’s Game State Integration, so nothing touches the game’s memory. See [Dota 2](#dota-2).

### Custom statuses

- Choose the activity type (*Playing*, *Listening to*, *Watching* or *Competing in*), two text lines, large and small images with hover text, and up to two buttons.
- Add a timer that counts up from when you turned the status on or from a set time, or counts down to one.
- Save up to 50 statuses, switch between them in one click, and share them as text.
- Show a custom status instead of what’s playing, or only when nothing plays.

### Control

- Choose the three lines, the prefixes (“by”, “on”), the progress bar, a song link, a play button and one custom button.
- Turn each player and site on or off.
- Use your own Discord application ID, so the card carries your app’s name and icon.
- Check the card in the live **What friends see** preview before anyone else does.

## Supported platforms

| Platform | Desktop player | Browser extension | Dota 2 | Tray |
| :-- | :-- | :--: | :--: | :-- |
| macOS | Apple Music | ✓ | ✓ | Menu bar |
| Windows | Apple Music (system media session) | ✓ | ✓ | System tray |
| Linux | Not yet | ✓ | ✓ | Not yet; closing the window quits |

Custom statuses work everywhere. Desktop players are added one at a time. Linux support is new and has been built in CI only, not tested by hand.

## Installation

Download the installer for your system from the [Releases](../../releases) page: a `.dmg` for macOS, an installer for Windows or a `.deb` for Linux.

The builds are not signed yet, so macOS (Gatekeeper) and Windows (SmartScreen) show a warning the first time you open Murmur. On macOS, allow Murmur to control Music when asked.

## Getting started

1. Open Murmur and keep Discord running on the same computer.
2. Turn on **Show on Discord**, from the window or the tray menu.
3. Play something, start a Dota 2 match, or pick a custom status.

## Browser extension

Supported in Chrome, Edge and Brave.

1. Download `murmur-browser-extension.zip` from [Releases](../../releases) and unzip it.
2. Open `chrome://extensions` and turn on **Developer mode**.
3. Choose **Load unpacked** and select the unzipped folder.
4. In Murmur, open **Settings → YouTube in the browser** and copy the token. Paste it into the extension’s options and press **Save**.

Murmur must be running, and port `47831` must be free. Crunchyroll, Netflix and Prime Video stay off until you tick them in the extension’s options. More detail is in [browser-extension/README.md](browser-extension/README.md).

## Dota 2

Murmur reads your match through Dota 2’s Game State Integration. The game sends small JSON reports to a local address, and Murmur turns them into a card.

**What the card shows**

| Stage | Card |
| :-- | :-- |
| Hero selection | Dota 2 · Picking a hero |
| Before the horn | Dota 2 · Getting ready (or your hero, once picked) |
| In progress | Your hero · Lvl 12 · 3/1/5, with the hero portrait and a running match clock |
| Paused | The same card, with the clock stopped |
| After the match | Your hero · Won or Lost |

**Setup**

1. Start Murmur once. It writes `gamestate_integration_murmur.cfg` into the `game/dota/cfg/gamestate_integration` folder of your Dota 2 installation.
2. Restart Dota 2. The game reads the file only at launch.
3. Start a match. The **Logs** window shows `Dota reports: …` when the first report arrives.

Murmur looks in the default Steam library. If Dota 2 is installed elsewhere, copy the file there by hand; the log shows the exact file name and folder.

**Details**

- Reports go to `127.0.0.1:47832` and carry the same token as the browser extension. Reports with a different token are ignored.
- Dota reports only your own hero. Teammates and enemies are not available, and replays send nothing.
- If no report arrives for 20 seconds, the card clears.
- While a match runs, its card takes priority over music and custom statuses.

## Privacy and security

- Murmur has no account and runs no service. Playback and match data stay on your computer and go only to your Discord client.
- The browser bridge and the Dota receiver listen on `127.0.0.1` only, and accept only reports that carry the token Murmur issued.
- The only outside requests are covers and song links from Apple’s public iTunes Search API, and Discord’s public application lookup.

## Building from source

Requires a current stable Rust toolchain (edition 2024, Rust 1.85 or newer).

```sh
cargo run --release
cargo test
```

On Linux, install the system libraries first:

```sh
sudo apt install libssl-dev libgtk-3-dev libxdo-dev libayatana-appindicator3-dev
```

To build installers:

```sh
cargo install cargo-packager --locked
cargo packager --release   # output in dist/
```

Pushing a `v*` tag builds installers for macOS, Windows and Linux through [`.github/workflows/release.yml`](.github/workflows/release.yml). To run the Linux job locally, use `scripts/ci-linux.sh`.

## Project layout

| Path | Purpose |
| :-- | :-- |
| `src/presence.rs` | Builds the Discord card; shared by Discord and the Settings preview |
| `src/discord.rs` | Discord IPC: card to activity, text limits, change detection |
| `src/link.rs` | The Discord connection, the profile and what is on show |
| `src/source.rs` | Reads the desktop player, one implementation per OS |
| `src/browser.rs` | Receives reports from the browser extension |
| `src/dota.rs` | Receives Dota 2 Game State Integration reports and builds the match card |
| `src/cover.rs` | Cover and song link lookup through the iTunes Search API |
| `src/manual.rs` | Custom statuses: saving, timers and sharing as text |
| `src/ui_main.rs`, `src/ui_settings.rs` | The main and Settings windows |
| `browser-extension/` | The Chromium extension |
| `design/logo/` | The logo and its guide |

## Contributing

Issues and pull requests are welcome.

- Run `cargo test` before opening a pull request.
- Keep changes small and focused, and add a test for new logic.
- Match the surrounding code: comments explain *why*, and known shortcuts are marked `shortcut:` with the point at which to revisit them.
- Open an issue before starting a large change, such as a new desktop player or platform.

## Known limitations

- Discord limits status text to 2–128 characters per line.
- Covers can be missing when the public search has none.
- A browser source is only as good as the page it reads.
- Dota 2 needs a restart once after the cfg file is first written.

## License

Released under the [MIT License](LICENSE). The bundled Schibsted Grotesk font is under the SIL Open Font License; see [`assets/fonts/OFL.txt`](assets/fonts/OFL.txt).

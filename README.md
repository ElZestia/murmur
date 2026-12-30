<p align="center"><img src="design/logo/kit/murmur-symbol-app-icon.svg" width="120" alt="Murmur logo"></p>

<h1 align="center">Murmur</h1>

<p align="center">
  A quiet, customizable Discord Rich Presence app for macOS, Windows and Linux.<br>
  Show what you’re listening to, watching or playing, or any status you write yourself.
</p>

<p align="center">
  <a href="https://github.com/ElZestia/murmur/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/ElZestia/murmur"></a>
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-blue.svg"></a>
  <a href="https://github.com/ElZestia/murmur/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/ElZestia/murmur/total"></a>
</p>

<p align="center"><img src="docs/screenshots/main.png" width="300" alt="Murmur’s main window showing the current track"></p>

## Features

- **Automatic status.** Murmur picks up music, video and games, and clears the card when you stop.
- **Custom statuses.** Write your own with text, images, buttons and a timer, then save them and switch in one click.
- **Your layout.** Choose what each line says, and give any source its own settings.
- **Live preview.** See the card as your friends will before you share it.
- **Private by design.** There is no account and no Murmur server.

<p align="center"><img src="docs/screenshots/settings.png" width="620" alt="Murmur’s settings window with the “What friends see” preview"></p>

## Supported apps

| App | Type | Works on | Needs |
| :-- | :-- | :-- | :-- |
| Apple Music | Desktop app | macOS, Windows | Nothing extra |
| YouTube | Website | macOS, Windows, Linux | [Browser extension](#browser-extension) |
| YouTube Music | Website | macOS, Windows, Linux | [Browser extension](#browser-extension) |
| Crunchyroll | Website | macOS, Windows, Linux | [Browser extension](#browser-extension) |
| Netflix | Website | macOS, Windows, Linux | [Browser extension](#browser-extension) |
| Prime Video | Website | macOS, Windows, Linux | [Browser extension](#browser-extension) |
| Dota 2 | Game | macOS, Windows, Linux | Setup in **Settings → Sources** |

For anything else, write a custom status.

> [!NOTE]
> Development currently focuses on Windows and macOS. Linux builds are available but have not been well tested, so expect rough edges. There is no desktop player support or tray icon on Linux yet.

## Install

Download the latest version from [Releases](https://github.com/ElZestia/murmur/releases/latest):

| System | File |
| :-- | :-- |
| macOS (Apple silicon) | `.dmg` |
| Windows (x64) | `-setup.exe` |
| Windows (x64), no install | `-portable.exe` (from the next release) |
| Linux (Debian, Ubuntu; x64), not well tested | `.deb` |

The portable version is a single file. Put it in a folder you can write to and open it. It keeps its settings beside it in `murmur-settings.json`, so to update, put the new file in the same folder. Quit any other copy of Murmur first.

The builds are not signed yet, so macOS and Windows warn you the first time you open Murmur.

### Browser extension

You need this only for the websites listed above. It works in Chrome, Edge and Brave.

1. Download [`murmur-browser-extension.zip`](https://github.com/ElZestia/murmur/releases/latest/download/murmur-browser-extension.zip) and unzip it into a folder you will keep.
2. Open `chrome://extensions`, `edge://extensions` or `brave://extensions`, and turn on **Developer mode**.
3. Press **Load unpacked** and choose the unzipped folder.
4. In Murmur, open **Settings → Sources**, press **Details** next to Browser extension and copy the token.
5. On the extension’s card in the browser, open **Details → Extension options**. Paste the token and press **Save**.

YouTube and YouTube Music are on from the start. To use Crunchyroll, Netflix or Prime Video, tick them in the extension’s options.

## Usage

1. Open Murmur with the Discord desktop app running.
2. Turn on **Show on Discord**.
3. Play something, or pick a custom status.

Choose what Murmur follows in **Settings → Sources**. Sources that need setup have a **Details** page there.

## Privacy

Murmur sends your status to the Discord app on your computer. It also makes a few requests of its own:

- Song titles and artists go to Apple’s iTunes Search API to find covers and links.
- Artwork is downloaded from the service that hosts it.
- App and profile details, such as icons and avatars, come from Discord.

The browser extension and games report to Murmur over `127.0.0.1` only, and each report must carry a token that Murmur created.

## Build from source

You need the current stable [Rust](https://rustup.rs) toolchain. On Debian or Ubuntu, install these libraries first:

```sh
sudo apt install libssl-dev libgtk-3-dev libxdo-dev libayatana-appindicator3-dev
```

Then:

```sh
git clone https://github.com/ElZestia/murmur.git
cd murmur
cargo run --release
```

To build an installer into `dist/`:

```sh
cargo install cargo-packager --locked
cargo packager --release
```

## Contributing

Bug reports, ideas and pull requests are welcome in [Issues](https://github.com/ElZestia/murmur/issues). Please open an issue before starting a large change, such as a new source or platform.

Before opening a pull request, run `cargo test` and add a test for new logic. [AGENTS.md](AGENTS.md) covers the code conventions, commit style and known pitfalls.

## License

[MIT](LICENSE). The bundled Schibsted Grotesk font is under the [SIL Open Font License](assets/fonts/OFL.txt).

Murmur is not affiliated with Discord.

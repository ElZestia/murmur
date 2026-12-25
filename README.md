<p align="center"><img src="design/logo/kit/murmur-symbol-app-icon.svg" width="120" alt="Murmur logo"></p>

<h1 align="center">Murmur</h1>

<p align="center">
  A quiet, customizable Discord Rich Presence app for macOS, Windows and Linux.<br>
  Show what you’re listening to, watching or playing, or any status you write yourself.
</p>

<p align="center">
  <a href="https://github.com/ElZestia/murmur/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/ElZestia/murmur"></a>
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-blue.svg"></a>
</p>

<p align="center"><img src="docs/screenshots/main.png" width="300" alt="Murmur’s main window showing the current track"></p>

## Features

- **Automatic status.** Murmur picks up music, video and games, and clears the card when you stop.
- **Custom statuses.** Write your own with text, images, buttons and a timer, then save them and switch in one click.
- **Your layout.** Choose what each line says, and give any source its own settings.
- **Live preview.** See the card as your friends will before you share it.
- **Private by design.** There is no account and no Murmur server.

<p align="center"><img src="docs/screenshots/settings.png" width="620" alt="Murmur’s settings window with the “What friends see” preview"></p>

## Install

Download the latest version from [Releases](https://github.com/ElZestia/murmur/releases/latest):

| System | File |
| :-- | :-- |
| macOS (Apple silicon) | `.dmg` |
| Windows (x64) | `-setup.exe` |
| Linux (Debian, Ubuntu; x64) | `.deb` |

The builds are not signed yet, so macOS and Windows warn you the first time you open Murmur.

Linux support is new: custom statuses and the browser extension are available, but there is no desktop player support or tray icon yet.

## Usage

1. Open Murmur with the Discord desktop app running.
2. Turn on **Show on Discord**.
3. Play something, or pick a custom status.

Choose what Murmur follows in **Settings → Sources**. Sources that need setup have a **Details** page there. To show what plays in your browser, install the [browser extension](browser-extension/README.md).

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

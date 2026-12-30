# Kosmik Suite

**One app for your whole stream.** One window, one tray icon, one set of settings.

| Section | What it does |
| --- | --- |
| **Stream** | One chat for Twitch, Kick and YouTube, title and category for all of them at once, activity, polls, timers, and the overlays and docks for OBS: chat, alerts, goals, now playing, break screens and more, in nine styles. Works through Streamer.bot. |
| **Layouts** | Moves your OBS sources to the layout you saved for the game you open. |
| **Voice** | Shows who is in your Discord call and who is talking, as an OBS overlay. |
| **Programs** | Opens your stream programs when OBS opens, checks everything before you go live, and watches the stream while it runs. |

It replaces Kosmik Voice, Kosmik Layouts, Kosmik Stagehand and Kosmik Control. Every section can be turned off in **Settings**. If one of them fails, it starts again by itself and the others keep going.

In Spanish and English, with three looks (Studio, Daylight, Pixel).

## What you need

- Windows 10 or 11.
- OBS 28 or newer, with **Tools → WebSocket Server Settings → Enable WebSocket server** ticked.
- Streamer.bot for the Stream section, and the Discord desktop app for Voice.

## Install

Download **`Kosmik-Suite_…_x64-setup.exe`** from the [latest release](https://github.com/kosmik-code/kosmik-suite/releases/latest) and run it. No admin rights needed. Windows may say *"Windows protected your PC"*, because the installer isn't signed yet: press **More info → Run anyway**.

After that it finds new versions by itself and offers them in **Settings**.

## Coming from the separate programs

1. Install Kosmik Suite and open it. Don't do it while you're live: it won't move anything while OBS is streaming or recording.
2. It shows what it found. Press **Move everything here**.

It then closes the old programs, copies their settings, and takes them out of Windows' startup list. The old settings folders are only read, so you can go back by quitting Kosmik Suite and opening the old programs again.

The addresses are the same as before, so OBS sources, docks and Stream Deck keys keep working:

| | Address |
| --- | --- |
| Voice | `http://127.0.0.1:7429` |
| Layouts | `http://127.0.0.1:7430` |
| Programs | `http://127.0.0.1:7431` |
| Stream | `http://127.0.0.1:7450` |
| The window itself | `http://127.0.0.1:7428` |

Two things don't come along:

- What each page remembered in your browser: panel sizes, hidden "first steps", look and language. You choose the look and language once, for everything.
- Discord changes its login key each time it is used. If you go back to the old Kosmik Voice later, it may ask you to connect to Discord again.

Once a few streams have gone well, uninstall the old programs from Windows. Leave "delete the application data" unticked if you want to keep their settings.

## One set of settings

- **OBS connection**: one connection for every section. Automatic reads the port and password from OBS itself; manual is for OBS on another PC.
- **Hotkeys**: all of them in one list, so the same keys can't be used twice.
- **Sections**: turn off what you don't use. Its settings stay.
- **Start with Windows**: one entry for everything.
- **Updates**: one for everything, installed when you say so. An update never installs while OBS is streaming or recording; if OBS is open but can't be asked, it checks with you first.

Everything is kept in `%APPDATA%\Kosmik Suite`, one folder per section. Bringing the old settings in again puts what you have in a `backup-…` folder first.

## Good to know

- Closing the window leaves the suite running in the tray. After five minutes hidden the window is unloaded, unless you have unsaved changes in it.
- Only pages on this PC can talk to the suite, and only its own window can change its settings.
- The Streamer.bot password is kept in Windows Credential Manager. The Discord login and a manually typed OBS password are kept in the settings folder.

## Run from source

Needs [Rust](https://rustup.rs) and the WebView2 runtime (already part of Windows 11).

```sh
cargo run -p kosmik-suite
cargo test --workspace
```

See [docs/developing.md](docs/developing.md) for how it is put together and how to run a second copy without touching your real settings.

## License

[MIT](LICENSE)

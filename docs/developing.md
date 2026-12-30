# Developing

## How it is put together

```
app/               the desktop program: window, tray, hotkeys, updates, moving the old settings in
  public/          the window's own page: the rail, the settings, and a frame per section
crates/core/       shared by every part: the OBS connection, hotkeys, files, log, and the three looks (ui/)
crates/control/    Stream      port 7450
crates/layouts/    Layouts     port 7430
crates/voice/      Voice       port 7429
crates/stagehand/  Programs    port 7431
```

- Each part is a library with its own web server and page. `app/src/parts.rs` runs each one on threads of its own, asks it for `/health` every 5 seconds, and starts it again if it stops answering.
- There is one OBS connection (`core::link`), and one list of hotkeys (`core::hotkeys`, saved as `part.action`). The parts are given both.
- The window (port 7428) shows the parts' pages in frames. A page notices it is inside the window and leaves out its brand, look and language. It must ask questions with `KosmikUI.ask()`: browsers block `confirm()` in a frame from another address.
- The parts' addresses are used by people's OBS scenes, docks and Stream Deck keys. Don't change them.

## A second copy that touches nothing

Set these before running it. With its own data folder it never closes the old programs, never changes what starts with Windows, and can run next to the real one.

| Variable | |
| --- | --- |
| `KOSMIK_DATA_DIR` | Its own settings folder. |
| `KOSMIK_PORT` | First port; the parts take the next four. `0` picks free ones. |
| `KOSMIK_OBS_URL`, `KOSMIK_OBS_PASSWORD` | Which OBS. **Set it to `ws://127.0.0.1:1` to stay away from the real one**, or Layouts will move its sources. |
| `KOSMIK_BOT_URL` | Which Streamer.bot. |
| `KOSMIK_DISCORD_PIPE` | Which Discord pipe, for example `\\.\pipe\none`. |
| `KOSMIK_OLD_DIR` | Where the old programs' folders are looked for, instead of `%APPDATA%`. |
| `KOSMIK_PUBLIC_DIR` | The window's page from disk instead of the built-in one. |
| `KOSMIK_UPDATE_URL` | Where updates are looked for. |

`--headless` runs it without a window or tray. The log is `kosmik-suite.log` in the settings folder.

## Tests

```sh
cargo test --workspace
cargo build -p kosmik-suite      # the Voice page tests start it
node --test crates/stagehand/tests/*.mjs crates/control/tests/*.mjs crates/voice/test/*.test.js
node crates/voice/scripts/check-themes.mjs   # optional, needs Microsoft Edge
```

## Release

1. Raise `version` in `Cargo.toml`, commit, then `git tag v1.2.3 && git push origin v1.2.3`.
2. The workflow tests, builds and signs the installer, and publishes the release.

It needs the repository secret `TAURI_SIGNING_PRIVATE_KEY`. Installed apps look for updates in this repository's releases, which only works once the repository is public.

A local installer without the signing key:

```sh
cd app
npx @tauri-apps/cli@2 build --config '{"bundle":{"createUpdaterArtifacts":false}}'
```

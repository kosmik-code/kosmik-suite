# Kosmik Suite

**One window for your whole stream: chat and titles for Twitch, Kick and YouTube, OBS overlays, a layout per game, your Discord call and your stream programs.**

[Download for Windows](https://github.com/kosmik-code/kosmik-suite/releases/latest) · [Website](https://kosmik-code.github.io/) · [First setup](#first-setup) · [Moving from the separate programs](#moving-from-the-separate-programs)

Kosmik Suite is a free, open-source Windows app for streamers. Reply across channels, put a viewer’s question on screen and move your camera out of the way when you switch games. It doesn’t send your video anywhere. Keep using your usual setup for that.

![The Live tab combines Twitch, Kick and YouTube chat beside stream title and category controls, recent activity and live tools.](docs/live.png)

Explore [Stream](#stream), [Layouts](#layouts), [Voice](#voice) and [Programs](#programs). Turn off any section in **Settings → Sections** without losing its settings. The app comes in English and Spanish, with three looks for the window — Studio, Daylight and Pixel.

## Install

You’ll need **Windows 10 or 11** and [OBS Studio](https://obsproject.com/) 28 or newer. For **Stream**, use [Streamer.bot](https://streamer.bot/). For **Voice**, use the [Discord desktop app](https://discord.com/download).

1. Open the [latest release](https://github.com/kosmik-code/kosmik-suite/releases/latest) and download `Kosmik-Suite_…_x64-setup.exe` under **Assets**.
2. Run the installer. It installs for your Windows account without admin rights. The installer isn’t code-signed, so SmartScreen may say “Windows protected your PC.” If you downloaded it from the release above, choose **More info → Run anyway**.
3. Open Kosmik Suite. If it finds an older Kosmik program, [move your settings](#moving-from-the-separate-programs) before setting up from scratch.

## First setup

Do this before going live. Skip the sections you won’t use.

1. **Connect OBS.** In OBS, open **Tools → WebSocket Server Settings** and tick **Enable WebSocket server**. In Kosmik Suite, leave **Settings → OBS connection** on **Automatic**. All four sections share the port and password read from OBS. For OBS on another PC, choose **Manual** and enter the details from **Show Connect Info**. Overlay addresses are local, so run OBS and Kosmik Suite on the same PC for overlays.
2. **Connect your chats.** Sign in to the channels you use in Streamer.bot. Open **Servers/Clients → WebSocket Server → Start**. Keep the server on `127.0.0.1`. In Kosmik Suite, check **Stream → Setup → Connections**. If Streamer.bot asks for a password, enter it under **Address and password**.
3. **Enable replies, moderation and title changes.** In **Stream → Setup**, choose **Copy the code**. In Streamer.bot, open **Actions** and create an action named `Kosmik Control` with no triggers. If you already have `Kosmik Control v1`, reuse it. Add or open **Execute C# Code**, replace all the code and press **Save and Compile**. Back in **Setup**, press **Check again**. Look for **Installed and up to date**.
4. **Connect Discord for Voice.** Open Discord on your desktop. Follow **Voice → Connect to Discord** to create your own Discord application. Expand the steps below if you need help.
5. **Put an overlay in OBS.** Go to **Stream → Overlays → Add to OBS**. Choose a scene, tick the overlays you want and press **Add**. Drag the sources into place in OBS. For **Voice**, select the scene you want on the OBS Program output, click **Save changes** in Voice, then **Add it to OBS**. It appears in that scene straight away.

<details>
<summary>Discord application setup</summary>

1. Sign in to the [Discord Developer Portal](https://discord.com/developers/applications). Choose **New Application**, give it a name, accept the terms and click **Create**.
2. Open **OAuth2**. Copy the **Client ID** into Voice. Click **Reset Secret** and paste the new **Client Secret** into Voice. Keep it off stream.
3. Under **Redirects**, click **Add Redirect**, enter exactly `http://127.0.0.1` and click **Save Changes**.
4. In Voice, click **Save and connect**. In Discord, click **Authorize**. No bot joins your call.

</details>

## Stream

- **Chat** combines all three platforms. Search messages, highlight a word or use **To answer** to catch up. Reply to one chat or send to several. Choose **Show on stream** to feature a question while you answer it.
- **Activity** tracks follows, subs, raids and tips. Mark people you’ve thanked, replay an alert or pause alerts during a busy stretch.
- **Stream info** lets you save presets for each game. Share a title or write a different one per channel. Check the proposed changes before updating. With Layouts on, switching games can suggest a preset.
- In **Tools**, run a poll across all three chats, start a countdown or count wins. Press **Moment** to save a timestamp locally, with a Twitch marker and optional clip when available. If OBS’s replay buffer is on, the moment saves the replay too. A tool tells you when viewers can’t see its overlay, and can add it to the scene on stream.
- The **Live** page warns you when an extra OBS output that usually streams, such as a vertical one, isn’t running.

**Kick** can’t show its current title here or confirm an update. Check your channel after sending. For **YouTube**, create or schedule the stream in YouTube Studio first. If several are ready, choose one under **YouTube stream**. YouTube titles can’t contain `<` or `>`. You can time out or ban a YouTube chatter, but you can’t delete an individual YouTube message from here.

Prefer to stay in OBS? Copy a dock address from **Stream → Setup → OBS docks** into **Docks → Custom Browser Docks** in OBS. Choose **Live and stream info** or **Stream info only**.

### Overlays

Each of the 20 overlays is a separate transparent browser source. Changes in the editor appear in OBS right away.

![The overlay editor shows the overlay list on the left, a preview in the middle and appearance controls on the right.](docs/overlays.png)

| Group | Overlays |
| --- | --- |
| Chat | Chat, Voice, Featured message, Chat poll, Emote rain |
| Support | Alerts, Goals, Latest names |
| Music | Now playing |
| Stream | Topic, Counters, Countdown, Stream title, Time live, Clock, Viewers, Links |
| Screens | Starting, break and ending · Credits · Camera frame |

Each overlay has its own design:

- **Start from a style.** Pick one of nine, then change colors, gradients, borders, shadows, text outlines, spacing and animation.
- **Change any piece.** Click a name, a number or an icon in the preview to give it its own font, size, color and weight, or to hide it. 18 fonts are included, and you can use any font installed on your PC.
- **Save it as a theme.** Use it on other overlays, or export it as a file to share.
- **Duplicate an overlay.** Give each scene its own chat, or raids a different alert. Every copy has its own design, options and OBS source.
- **Write your own CSS** for anything else. **Undo** takes back any change made in the editor.

Pick English, Spanish or both for each overlay. You can delay chat to give moderators time to act, show only one platform, show profile pictures, or ignore people such as bots. **Clock** can show the time alone, next to your links or taking turns with them. **Now playing** reads Spotify from Windows. If you enable other players and browsers, anything playing on the PC could appear on stream.

![Side-by-side overlay previews show how different styles change the colors, lettering and frames.](docs/styles.png)

### Speech

Have the chat and the follows, subs, raids and tips of all three platforms read aloud. It starts switched off, in **Stream → Speech**.

- **Pick a voice:** any voice installed in Windows, or a voice server of yours that answers like OpenAI’s speech API, such as Kokoro. A backup voice takes over when the first one fails or the chat runs ahead.
- **Choose what is read:** platforms, everybody or only subs and mods, every message or only `!say`, and who and which words to leave out. Links and emotes aren’t read. If a message is deleted or its author is banned, the voice stops.
- **Give viewers their own voices**, chosen by you or drawn from a list. A channel points reward can change them.
- **Hear it through OBS.** **Add to OBS** creates a source with its own volume in the mixer, which can also show who is speaking. Put it in every scene where it should be heard. Where it’s missing, the sound comes out of the PC instead.
- **Mute** and **Skip** are in the Live page, the docks and **Settings → Hotkeys**.

**Coming from Speaker.bot?** Add it under **Programs**, enter your voice server if you use one, then press **Bring my settings from Speaker.bot**. Close Speaker.bot and turn Speech on: it answers on the same port, so your Streamer.bot actions keep working. Announcement phrases and paid cloud voices don’t come along.

### Discord announcement

When you go live, **Stream → Discord** posts a card in your server with your title, game, viewers, a picture of the stream and a **Watch** button per platform. It keeps the card up to date, and when you finish it says how it went, with a random Twitch clip of the stream, or deletes it.

1. In Discord, open the channel’s settings and go to **Integrations → Webhooks → New Webhook → Copy Webhook URL**. Anyone with that address can post in the channel, so keep it off stream.
2. Paste it in **Stream → Discord** and connect it.
3. Write your own first line, choose who to notify and press **Send a test**. Tests notify nobody, and you can delete them from there.
4. Press **Announce every stream**. It waits a minute by default, and the **Live** page lets you post it sooner or skip it.

Private and unlisted YouTube streams are left out. The stream picture comes from OBS.

Clips are only taken from Twitch. If the video is too big for your Discord server, the card shows a picture of the clip with a button to watch it.

Clips, Twitch profile pictures, your own picture and the covers of newer games need the latest code in Streamer.bot. If **Stream → Setup** says there is a newer one, copy it again as in [step 3](#first-setup).

## Layouts

Arrange your camera, chat and alerts in OBS. Save a layout for when no game is open. Then launch a game, check that OBS captures it and save a second layout with the game’s program.

Layouts remembers source positions and capture targets. If several games are open, the last one you launched wins. Alt-tabbing won’t move your sources. Lock a layout to keep it on screen.

Choose a **Scene when no game is open**, such as a chatting scene. OBS moves there when you close your game and comes back when you open another. If you change scenes yourself, it stays where you put it.

![Layouts shows the active game and layout alongside saved layouts and their assigned games.](docs/layouts.png)

## Voice

Show everyone in your Discord call or just the person talking. Use Discord avatars or choose separate pictures for talking, idle, muted and deafened states. Try a sample call in the editor, or use **Demo** to arrange the overlay in OBS while nobody’s online.

![The Voice editor previews Discord participants and shows controls for their appearance and placement.](docs/voice.png)

## Programs

Pick a profile for streaming or recording. When OBS opens, Programs starts the apps in that profile in order. It can wait for each one to be ready and open your dashboard afterward. Choose what closes when OBS exits. Programs waits 30 seconds first, so restarting OBS leaves them open. Change the wait under **Settings**.

Use **Pre-flight** to check OBS, Discord, disk space, internet and your programs. While live, watch the scene on air, bitrate and dropped frames. Restart an app from **Status** if it stops responding.

![The Programs status board lists stream apps with their running status and individual controls.](docs/programs.png)

## Hotkeys, startup and updates

- **Settings → Hotkeys** works in games and with a Stream Deck’s **Hotkey** action. Lock a layout, hide Voice or open OBS and your programs. **Save a moment** does the same as the **Moment** button, and two more mute or skip the voice. They need Stream turned on, and you choose the keys. The suite checks for duplicate shortcuts.
- **Start with Windows** helps overlays and docks load when OBS opens. Closing the window leaves the suite in the tray. After five minutes hidden, the window unloads unless it has unsaved changes. If a section stops responding, the suite tries to restart it independently.
- **Settings → Updates** shows new versions automatically. Choose **Install and restart** when ready. The suite blocks installation when it detects streaming or recording. If OBS is open but doesn’t answer, only confirm once you’ve checked that both have stopped.

## Moving from the separate programs

Stop streaming and recording first. The suite blocks the move if it detects either and asks you to confirm if OBS is open but doesn’t answer.

Open Kosmik Suite, review what it found from Kosmik Voice, Layouts, Stagehand and Control, then choose **Move everything here**. The suite closes the old programs, copies their settings and removes their Windows startup entries. Overlays may briefly disappear.

Your OBS sources, docks and Stream Deck keys keep their addresses.

| Section | Local address |
| --- | --- |
| Voice | `http://127.0.0.1:7429` |
| Layouts | `http://127.0.0.1:7430` |
| Programs (Stagehand) | `http://127.0.0.1:7431` |
| Stream (Control) | `http://127.0.0.1:7450` |
| Suite window | `http://127.0.0.1:7428` |

Browser preferences such as panel sizes and dismissed first steps stay behind. Choose the look and language once for the suite. Programs drops entries that would launch the old Kosmik apps.

The original settings folders stay intact. To go back, quit the suite and open the old apps. Voice may ask you to reconnect because Discord refreshes its login credentials. To import again, use **Settings → Old programs → Bring the old settings in again**. The suite keeps replaced settings in a `backup-…` folder.

After a few successful streams, you can uninstall the old apps. Leave “delete the application data” unticked to keep their settings.

## Privacy

The window, docks and overlays are served on this PC. Settings live in `%APPDATA%\Kosmik Suite`, with a folder per section. Treat that folder and its backups as private. They can contain Discord credentials and a manually entered OBS password. The Streamer.bot password and the address of your Discord webhook are stored in Windows Credential Manager.

- Stream sends your messages, moderation requests and channel changes through Streamer.bot. Chat and overlays can fetch images such as emotes from their providers.
- The Discord announcement sends its card, and a picture of what OBS is showing if you leave that on, to the webhook you set.
- Speech sends the words it reads to your voice server, if you set one. Windows voices stay on this PC.
- Voice reads call activity from Discord on your desktop. It sends login requests to Discord and can load avatars from Discord.
- Updates check GitHub releases. The Programs internet check tests connections to `twitch.tv` and `1.1.1.1`. Profiles can also open web pages you choose.

## Troubleshooting

| If you see this | Try this |
| --- | --- |
| Chat works but you can’t send | In **Stream → Setup**, check the action. Keep only one enabled copy and run **Save and Compile** again in Streamer.bot. |
| An overlay is blank | Some sources wait for an event. While offline and not recording, try **Show examples in OBS** in Stream or **Demo** in Voice. |
| Discord reports `Missing redirect_uri` | Check the redirect in **OAuth2** and click **Save Changes**. |
| A section says its port is busy | Quit the old app from its tray icon, then press **Try again**. |

For more detail, press **Win + R**, paste `%APPDATA%\Kosmik Suite` and open `kosmik-suite.log`. The logs of the six starts before it are kept beside it. Review them for private information before sharing excerpts.

## Run from source

On Windows, install [Rust](https://rustup.rs/) and the [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/). From the repository root, run

```sh
cargo run -p kosmik-suite
cargo test --workspace
```

For a second copy with separate settings and no connection to your live OBS setup, follow the [development guide](docs/developing.md) first.

## License

[MIT](LICENSE) · [Support Kosmik on Ko-fi](https://ko-fi.com/kosmikgg)

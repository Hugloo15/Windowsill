# Windowsill

Widgets on your Windows 11 desktop, a Mac-style island at the top of your screen, and a dock. Built with [Tauri](https://tauri.app) and Rust, with plain HTML, CSS and JavaScript for the pages.

## What it does

- **Island:** music with synced lyrics, Discord calls, notifications, volume per app, a focus timer, to-dos, and a shelf for files and pictures. It can stay visible over borderless games, where clicks go straight through it, and it hides during fullscreen video.
- **Widgets:** clock, music, messages, habits, to-do, photos, weather, moon, countdown, water, focus timer, PC stats, sound mixer, agenda, clipboard and quick notes. Drag them anywhere.
- **Dock:** your pinned and open apps. Optional, and it can hide the Windows taskbar.
- **Looks:** six wallpapers, or colours taken from your own wallpaper. That includes Wallpaper Engine and Lively. The Windows taskbar can match.

## Install it

1. Download the zip from the [latest release](https://github.com/Hugloo15/Windowsill/releases/latest).
2. Unzip it somewhere permanent, such as Documents, and keep everything in the folder together.
3. Open `Windowsill.exe`. Its icon appears next to the clock; click it for the settings.

The app isn't signed, so Windows may show "Windows protected your PC". Choose **More info**, then **Run anyway**. It's made for Windows 11 (64-bit) and uses Microsoft's WebView2, which is part of Windows 11.

**Updating:** put the new `Windowsill.exe` in a folder called `update` next to the current one, then quit and reopen Windowsill.

## Build it

From Linux, with Rust 1.92 or newer and mingw-w64:

```sh
rustup target add x86_64-pc-windows-gnu
scripts/pack.sh
```

The result is in `dist/Windowsill`. Building on Windows itself should work with `cargo build --release`, but hasn't been tried yet.

`Windowsill.exe --selftest` tries the Windows parts without opening a window and writes the result to `%TEMP%\selftest.txt`.

## How it's put together

| Where | What |
| --- | --- |
| `src/app.rs` | Settings, windows, and everything the pages and Windows tell each other |
| `src/win.rs` | Calls to Windows: windows, icons, taskbar, clipboard, colours |
| `src/feeds.rs` | Music, volume per app, PC stats, notifications |
| `src/discord.rs` | Discord calls, through Discord's local connection |
| `src/net.rs` | Lyrics, weather and calendars |
| `src/dropper.rs` | Catches files and pictures dragged to the island or dock |
| `ui/` | The pages: widgets, island, dock and settings |
| `package/` | Files that go along with the finished app |

## Privacy

Settings and the log stay on your PC, in `%LOCALAPPDATA%\Windowsill`. The Discord sign-in and calendar links are encrypted for your Windows account. Copied text stays in memory only, and copies that a password manager marks as private are skipped.

It goes online for lyrics ([lrclib.net](https://lrclib.net), which gets the song's title and artist), weather ([Open-Meteo](https://open-meteo.com), which gets your city), your own calendar links, Discord sign-in and profile pictures, and pictures you drag in from a web page.

## Made by others

- Icons: [Lucide](https://lucide.dev), ISC License
- Calendar reading: [ical.js](https://github.com/kewisch/ical.js), MPL 2.0
- Fonts: Figtree, Inter, Nunito, Outfit, Space Grotesk, Fraunces and JetBrains Mono, SIL Open Font License 1.1. See `ui/fonts/LICENSES.txt`.

The full texts are in `licenses/`.

Not connected to Apple, Discord, Microsoft or Windrobe.

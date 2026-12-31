# <img src="crates/shell/res/logo.svg" width="36" height="36" align="absmiddle" alt=""> Glide Island: privacy policy

In force since 28 December 2026. [На русском](docs/ru/PRIVACY.md).

## Who made it

- **Glide Island** is an amateur modification of Smooth. Author of the modification: **[Kraucifer](https://github.com/Kraucifer)**.
- **Smooth** is the original program. Its author: **[fursonek](https://github.com/fursonek)**, repository [fursonek/smooth](https://github.com/fursonek/smooth).
- The modification is unofficial, and the author of Smooth is not responsible for it. Both are under the [GNU GPL v3](LICENSE).

## In short

- The author of the modification receives no data about you.
- There are no accounts, no telemetry, no analytics, no ads, and no servers of its own.
- Settings and history stay on your computer.
- The program contacts third-party services directly, and only for functions that are switched on.

## What is kept on your computer

Everything is in the folder `%LOCALAPPDATA%\Glide Island`. If you had the program under its earlier name, the folder is still `%LOCALAPPDATA%\Smooth`.

| Data | File |
|---|---|
| Settings, town, IQAir key, GitHub user name, calendar addresses | `config.toml` |
| To-dos with reminders, and your own events | `todos.json`, `events.json` |
| Notes, their pictures, names of lists and folders | `notes.json`, folder `notes`, `lists.json` |
| History of what you copied: texts and pictures | `stash.json`, folder `stash` |
| Screen time by program | `screen.json` |
| Time in games | `games.json` |
| The last 30 searches of Start | `searches.json` |
| Timer, stopwatch, alarm, screenshot settings | `timer.json`, `stopwatch.json`, `alarm.json`, `snip.json` |
| Last known charge of devices | `batteries.txt` |
| Copies of calendars, Claude limits | folder `calendars`, `claude.json` |
| Crash reports, if there were any | `crash.txt` and similar |

The files are not encrypted: whoever can use your Windows account can read them, the IQAir key, the notes and the copied texts included.
Login codes are not written to the disk unless you switch that on under *Settings → Privacy*.
What password managers mark as private is not kept. The history can be switched off under *Settings → Privacy*.

## What the program reads

This is read on your computer and sent nowhere:

- programs pinned to Windows Start, the list of installed programs and running processes;
- Windows notifications, also to find login codes in them;
- the clipboard;
- the lists of recent files that Windows keeps for each program, to show them in its menu;
- files of Claude Code, Codex and T3 Code on your computer, to show AI limits and names of tasks;
- Razer Synapse logs and wireless devices (HID and Bluetooth), to show their charge. A device is only asked about its charge, its settings are not changed;
- the "Like" button in the window of Spotify or Yandex Music, while the panel with the player is open. It is pressed only when you press the heart; the program does not ask for your account in these services;
- files of game launchers (Steam, Epic, Xbox, GOG, EA, Ubisoft, Battle.net, Riot, Rockstar), to show games and covers;
- the screen: for screenshots, text recognition, the magnifier and the "honest" glass.

## What goes online

Every service sees your IP address, as any website does, and has rules of its own.

| Function | Where | What is sent |
|---|---|---|
| New versions | GitHub, the repository of the modification | Name and version of the program. Not asked when both switches for updates under *Settings → About* are off |
| Weather | [Open-Meteo](https://open-meteo.com) | The town you look for, then its coordinates |
| Air quality | [IQAir](https://www.iqair.com) | Your key and the coordinates of the town |
| What is in the air (PM2.5, ozone and others) | [Open-Meteo](https://open-meteo.com) | The coordinates of the town |
| Rain map | [Windy](https://www.windy.com) | Coordinates of the town, to two decimals |
| Map of stations | [IQAir](https://www.iqair.com) | Coordinates of the town, to two decimals |
| Song lyrics, off until you switch them on in the player | [LRCLIB](https://lrclib.net) | Title, artist and length of the song, while the panel with the player is open |
| Maps | [Yandex Maps](https://yandex.com/maps) or Google Maps | Coordinates of the town, to two decimals, and what you look for |
| GitHub activity | GitHub | The user name you entered |
| Calendars and AI limits | Addresses you added | An ordinary request |
| Charge of an Elgato Key Light Mini | The lamp itself on your home network, not the internet | A question about its charge every 10 minutes. Only if Elgato's program is installed |
| Web search | The engine you chose | What you typed, in your browser |
| Search by picture | Yandex or Google | The chosen part of the screenshot with your marks, only when you press the button |

Text in screenshots is recognised on your computer.

**Websites in a window of the program** (maps, signing in to IQAir) open in Microsoft Edge WebView2, InPrivate. The temporary folder of the window is deleted when it closes.
The program neither reads nor keeps passwords. While you connect an IQAir key, it waits up to 15 minutes for it on the clipboard.
Copied text that looks like such a key is checked with a request to IQAir, everything else is skipped.

## Deleting your data

- Single entries or the whole clipboard history can be deleted in the program itself.
- The history of searches is cleared from its list or under *Settings → Search*; it can be switched off there too.
- To delete everything, quit the program and delete the data folder. *Settings → Privacy* opens it.
- When you uninstall the program through Windows, it asks whether to delete this data too.

## Changes and contact

If the policy changes, a new version will appear in this file with its date.
Questions about the modification: [Kraucifer](https://github.com/Kraucifer) on GitHub. Questions about the original: [fursonek/smooth](https://github.com/fursonek/smooth).

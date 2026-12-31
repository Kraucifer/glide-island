<p align="center"><img src="docs/media/glide-island.webp" width="100%" alt="Glide Island: the sign of the program, islands that join, stand at any edge and hide, colours, signs, search and screenshots"></p>
<h1 align="center"><img src="crates/shell/res/logo.svg" width="36" height="36" align="absmiddle" alt=""> Glide Island</h1>
<p align="center">A living bar for Windows 11: glass islands, one that changes with what is going on, and the everyday tools behind them.</p>
<p align="center"><a href="https://github.com/Kraucifer/glide-island/releases/latest/download/glide-island.exe"><img src="docs/media/download-en.svg" width="420" alt="Download glide-island.exe"></a></p>
<p align="center"><sub>The program has no digital signature, so Windows will warn about it when you first open it.<br>Press “More info”, then “Run anyway”.<br><a href="#system-requirements">System requirements</a></sub></p>
<p align="center"><b>English</b> · <a href="docs/ru/README.md">Русский</a> · <a href="docs/FEATURES.md">Everything it does, with pictures</a> · Films: <a href="docs/media/short-en.mp4">short</a>, <a href="docs/media/tour-en.mp4">the whole tour</a>, <a href="docs/media/snip-film-en.mp4">screenshots</a></p>

> [!NOTE]
> **Glide Island is an unofficial modification of [Smooth](https://github.com/fursonek/smooth) by [fursonek](https://github.com/fursonek).**
> The glass, the motion, the work with Windows and the architecture are the original author's, and all thanks go there.
> The modification is made by [Kraucifer](https://github.com/Kraucifer). It is free, it collects nothing, and it keeps the licence of the original, GNU GPL v3.
> Compared with the original: [COMPARISON.md](COMPARISON.md). Every change: [PATCHES.md](PATCHES.md). Privacy: [PRIVACY.md](PRIVACY.md).

Glide Island takes the place of the taskbar, the Start menu, Alt+Tab, the quick settings and the snipping tool. It is one native program in
Rust, drawn by the compositor Windows itself uses. No browser engine in the interface, no service in the background, no account.

## What it does

### One island for everything

<img src="docs/media/island-en.webp" width="100%" alt="The island shows music, a message and a timer, then opens into the home panel">

The island in the middle shows what matters now: music with a live wave, a timer or an alarm, the next event, a message, a sign-in code to copy, a
microphone in use. A click opens the home panel with the player, timers, to-dos, notifications and what you copied.

### Join, move and take apart

<img src="docs/media/groups-en.webp" width="100%" alt="One island is dropped onto another, the group is moved by its dots, and one is taken out again">

Drop one island onto another and they are one. The group moves by the dots at its left end: a line shows its place, and the others wait until it is let go.
Any of them comes out again with the mouse.

### Any edge, and out of sight

<img src="docs/media/edges-en.webp" width="100%" alt="Islands go to the left, the right and the top edge, hide, and come back when the edge is touched">

Islands stand at any edge of any screen, upright at the sides. Every edge can hide: touch it with the pointer, and its islands come back.

### Your colours, your shape

<img src="docs/media/looks-en.webp" width="100%" alt="The same panels in violet, coral, mint and a light theme">

Dark and light, any accent, shadows, three densities. Separate islands, a dock or a
full strip, at any edge of any screen. Up to four looks can be kept as profiles.

<img src="docs/media/shape-en.webp" width="100%" alt="Sliders change the corners of a panel, how clear its glass is, how its edge bends the background, frost and light">

Corners from 4 to 36 pixels, or as round as they get. The glass has sliders for transparency, refraction, depth, dispersion, frost, the highlight and the angle
of the light.

### Signs and icons

<img src="docs/media/signs-en.webp" width="100%" alt="Three signs for Start, their colours, and an app that gets another icon">

Three signs for the Start button, each with its movements, in any colour. Any app on the bar can have an icon of its own.

### Start and search

<img src="docs/media/start-en.webp" width="100%" alt="Start opens, timer 10 is typed, and the timer appears on the island">

Programs, folders of pins, files, settings, sums, the web, and short commands such as `timer 10` or `alarm 7:30`. A right click on the Start
button opens a terminal as administrator, the control panel and the software of the graphics card.

### Groups in Start

<img src="docs/media/bento-en.webp" width="100%" alt="A group is added in Start, named, given a colour, and programs are dragged into it">

Press the pencil, add a group, name it, choose its colour and drag programs into it.

### Notes and reminders

<img src="docs/media/notes-en.webp" width="100%" alt="Reminders by days and a note with a checklist">

Notes with checklists and pictures, reminders that understand "tomorrow 15:00", and islands of their own for both.

### Clipboard

<img src="docs/media/clips-en.webp" width="100%" alt="The history of what was copied">

Texts, pictures and files with a search and pins. Sign-in codes are not written to the disk.

### A task manager of its own

<img src="docs/media/tasks-en.webp" width="100%" alt="The panel with processor, memory, disk and network, and a program from the list that is pinned on top">

Processor, memory, disks and network with graphs, what loads them, running and background programs apart, search, and ending a task in two clicks.
A click on a program pins it on top, so that it stays in sight.

### Shake the mouse

<img src="docs/media/magnifier-en.webp" width="100%" alt="The mouse is shaken: first the pointer grows, then a round magnifier opens around it">

The pointer grows, as on a Mac, or a magnifier opens around it. Which of them, you choose in the settings.

### Screenshots with an editor

<img src="docs/media/snip-en.webp" width="100%" alt="A part of the screen is chosen, and marks are drawn on it in the editor">

<kbd>Win</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd>: brush, marker, line, arrow, shapes, text, numbers, a brush that blurs, layers and undo. Text is recognised on
your computer: point at it in the picture, drag over it and copy. A part of the picture can be searched for in Google or Yandex.
[The film about screenshots](docs/media/snip-film-en.mp4).

### Cleaning

<img src="docs/media/clean-en.webp" width="100%" alt="The cleaning page says how much can be freed, and Clean is pressed">

Browser caches, temporary files, shader caches and crash reports. What loses something, such as cookies and the recycle bin, is off and asks twice.

### Weather, air and batteries

<img src="docs/media/widgets-en.webp" width="100%" alt="A large weather panel and the charge of three devices">

A forecast with wind, pressure and sun, air quality, a rain map, and the charge of wireless devices on the bar.

### And also

- **Games** from Steam, Epic, Xbox, GOG, EA, Ubisoft, Battle.net, Riot and Rockstar, with covers, size and time played.
- **Alt+Tab** with live windows and a filter.
- **Shut down, restart or open a program** when a timer, an alarm or a reminder comes to its end.
- **Calendar** with to-dos and `.ics` calendars, a clock, a calculator, a colour picker.
- **Keyboard layouts**: an island, a hint on <kbd>Win</kbd>+<kbd>Space</kbd>, search among the languages.
- **AI limits** of Claude and Codex, GitHub activity, screen time.
- **Windows of its own**: a panel can be pulled off the bar and left anywhere on any screen.
- **Shortcuts of your own** for panels and actions.

## Battery of wireless devices

| Maker | Devices |
|---|---|
| ASUS ROG / TUF | Azoth, Chakram, Claymore II, Delta II, Falchion, Gladius II / III, Harpe Ace, Keris, Pelta, Pugio II, Scope II 96, Scope RX TKL, Spatha X, Strix Carry, Strix Impact II / III, TUF M4 |
| AULA, MCHOSE, Redragon | 2.4G receivers |
| Corsair | Dark Core, Darkstar, HS70, HS80 Max, Harpoon, Ironclaw, K57, K70, K100 Air, M55, M65, M75, Nightsabre, Sabre, Scimitar, Virtuoso, Void |
| Elgato | Key Light Mini |
| HyperX | Cloud II, Cloud III S, Cloud Alpha, Cloud Alpha 2, Cloud Flight |
| LAMZU, Pulsar, ATK, VXE, Kysona, G-Wolves, Hitscan | 2.4G receivers |
| Logitech | Lightspeed, Unifying, Bolt: G305, G502, G703, G903, G Pro, MX Master, MX Anywhere, MX Keys, G915; G533, G535, G733, G935, G Pro X |
| Razer | Atheris, Basilisk, BlackShark V3, BlackWidow, Cobra, DeathAdder, DeathStalker, Lancehead, Mamba, Naga, Orochi, Pro Click, Viper |
| SteelSeries | Arctis 1 / 7 / 9 / Pro, Arctis Nova 3 / 5 / 7 / Pro, GameBuds; Aerox 3 / 5 / 9, Prime, Rival 3 / 650 |
| Xbox and compatible gamepads | through Windows, in four steps |
| Anything else over Bluetooth | if Windows shows its charge, so does the island |

No setting of a device is ever changed: it is only asked about its charge. Most of these protocols were written from open projects and **have not been
tried on the devices themselves**. If yours is silent or shows nonsense, open an issue with its exact name.

## Keys

| Keys | |
|---|---|
| <kbd>Win</kbd> | Start and search |
| <kbd>Win</kbd>+<kbd>1</kbd>…<kbd>9</kbd> | that app on the bar; with <kbd>Shift</kbd> a new window |
| <kbd>Win</kbd>+<kbd>A</kbd> | quick settings |
| <kbd>Win</kbd>+<kbd>B</kbd> | icons of programs in the background |
| <kbd>Win</kbd>+<kbd>N</kbd> | notifications |
| <kbd>Win</kbd>+<kbd>V</kbd> | what you copied |
| <kbd>Win</kbd>+<kbd>Shift</kbd>+<kbd>S</kbd>, <kbd>PrtScn</kbd> | screenshot |
| <kbd>Win</kbd>+<kbd>Space</kbd> | keyboard layout |
| <kbd>Win</kbd>+<kbd>Alt</kbd>+<kbd>K</kbd> | microphone on or off |
| <kbd>Win</kbd>+<kbd>Ctrl</kbd>+<kbd>V</kbd> | where the sound goes |
| <kbd>Win</kbd>+<kbd>Alt</kbd>+letter | <kbd>S</kbd> Start, <kbd>N</kbd> home panel, <kbd>P</kbd> resources, <kbd>C</kbd> calendar, <kbd>W</kbd> weather, <kbd>J</kbd> games, <kbd>L</kbd> layouts, <kbd>I</kbd> settings, <kbd>X</kbd> hide or show the bar |
| <kbd>Alt</kbd>+<kbd>Tab</kbd> | windows |

Most of these can be handed back to Windows in the settings. *Settings → Shortcuts* changes the last ones and adds others.

## System requirements

| | Needed | Better |
|---|---|---|
| System | Windows 11, 64-bit | the newest update of Windows 11 |
| Processor | any that runs Windows 11, x64 | |
| Memory | about 200 MB free | |
| Graphics card | any that runs Windows 11 | a separate one for *Bend what is really behind* |
| Disk | 10 MB, and some more for what you copy and note | |
| Internet | not needed | for weather, maps, covers and updates |

The figure for memory was measured on one computer. Administrator rights are not needed. **Windows 10** and ARM64 have not been tried.

**Liquid glass and the graphics card.** Liquid glass asks more of the card than plain glass; *No effects* in *Settings → Appearance* turns it off.
*Bend what is really behind* asks the most: it copies the screen all the time. It is off until you turn it on, and is not for weak or overclocked cards.
From version 1.77 on, if the driver fails or the card falls behind, the program turns it off by itself, and it stays off if the last session ended in a freeze. This lowers the
risk but cannot cure a driver or an unstable overclock.

## Getting it

The program is under [Releases](https://github.com/Kraucifer/glide-island/releases/latest): one file, `glide-island.exe`. It is not signed, so Windows may warn
about it. To build it yourself, get [Rust](https://rustup.rs) and the Visual Studio C++ build tools, then

```
cargo build --release
target\release\glide-island.exe --try
```

| Command | |
|---|---|
| `glide-island.exe --try` | beside the Windows taskbar: nothing is hidden, no keys are taken |
| `glide-island.exe` | in place of the taskbar |
| `glide-island.exe --install` | copies it to your programs, with a shortcut |
| `glide-island.exe --quit` | ends it and brings the taskbar back |
| `glide-island.exe --restore` | brings the taskbar back if anything went wrong |
| `glide-island.exe --uninstall` | removes the installed copy |

**Your taskbar always comes back.** Its state is written down before it is hidden, and a second tiny process restores it if the program ends in
any way. No system file is touched and no administrator rights are needed.

**What the number means.** 1.77 is the first release, made in 77 rounds of changes on top of Smooth 0.5.0.

## Files and sizes

| | |
|---|---|
| The program | `glide-island.exe`, one file, about 10 MB |
| Settings and data | `%LOCALAPPDATA%\Glide Island`, or `Smooth` if that folder is already there |

| In the data folder | |
|---|---|
| `config.toml` | all settings; can be edited by hand |
| `config.before-reset.toml` | the settings before the last reset |
| `todos.json`, `events.json`, `calendars` | to-dos, your events, copies of calendars |
| `stash.json`, `stash` | what you copied: texts and pictures |
| `screen.json`, `games.json` | screen time, time in games |
| `notes.json` | notes |
| `timer.json`, `alarm.json`, `snip.json` | timer, alarm, the tools of the screenshot editor |
| `batteries.txt`, `claude.json` | the last known charge, limits of Claude |
| `crash.txt` | written only after a crash |

| In this repository | |
|---|---|
| `crates/core` | logic without Windows: settings, search, languages |
| `crates/platform` | Windows: windows, sound, devices, files |
| `crates/compose`, `motion`, `shapes` | drawing, springs, colours and outlines |
| `crates/shell` | the program itself: bar, panels, settings |
| `docs` | design notes, videos, the Russian texts |
| `film` | the videos, drawn by code |

**Languages.** English, Russian, Ukrainian, Polish, Spanish, German, French, Portuguese, Italian, Turkish, Uzbek, Czech, Hungarian,
Vietnamese, Japanese, Korean, simplified and traditional Chinese. The translations were made with AI and not checked by native speakers.

## Privacy

No telemetry, no account, no server of its own. The network is used only for functions that need it, and [PRIVACY.md](PRIVACY.md) lists every one.
The same text opens from *Settings → Privacy*, in Russian if the program is in Russian and in English otherwise.

## Known limits

- It has run on one computer and one build of Windows, 26300.
- Laptop battery and brightness, touch screens and ARM64 have not been tried.
- Virtual desktops and Win+Tab stay with Windows.
- While a program that runs as administrator is in front, Windows keeps its keys from normal programs.

## Limits from anywhere

*Settings → AI limits → Something else* takes the path of a JSON file or an `https://` address:

```json
{
  "name": "Budget",
  "windows": [{ "label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200 }]
}
```

`used` is a percentage unless there is an `of`. `resets_at` is a date or Unix seconds, `minutes` is how long the limit runs; both may be left out. For
several accounts, give a list of these, or `{"accounts": [...]}`.

## Changing it

[docs/DESIGN.md](docs/DESIGN.md) explains how it works, [CONTRIBUTING.md](CONTRIBUTING.md) how to build and check it. Both come from Smooth. `film/tour`
draws the videos above.

## Thanks

- **[fursonek](https://github.com/fursonek)** for [Smooth](https://github.com/fursonek/smooth), without which there would be nothing here.
  The [original README](https://github.com/fursonek/smooth#readme) describes the program this one grew from.
- For what they found out about devices: [Solaar](https://github.com/pwr-Solaar/Solaar), [HeadsetControl](https://github.com/Sapd/HeadsetControl),
  [rivalcfg](https://github.com/flozz/rivalcfg), [G-Helper](https://github.com/seerge/g-helper), [OpenRazer](https://github.com/openrazer/openrazer),
  [ckb-next](https://github.com/ckb-next/ckb-next), [OpenLinkHub](https://github.com/jurkovic-nikola/OpenLinkHub), python-elgato and BatteryHub.
- [Open-Meteo](https://open-meteo.com) for the weather (CC BY 4.0) and [IQAir](https://www.iqair.com) for the air quality.
- The code of the modification and its translations were written with Claude Code by Anthropic.

## Licence

[GNU GPL version 3](LICENSE), as the original. The crates `motion`, `shapes` and `compose` can also be used under MIT or Apache 2.0.

Glide Island is not affiliated with Microsoft or with the makers of the devices and services named here. Their names belong to them.

# How Glide Island differs from Smooth

[Русская версия](docs/ru/COMPARISON.md)

As of **28 December 2026**: Glide Island and the latest version of the original, [Smooth 0.6.0](https://github.com/fursonek/smooth/releases/tag/v0.6.0).
Glide Island is made from Smooth 0.5.0, so some of what is new in 0.6.0 is not in it yet. That is listed below as well.

## In short

**Smooth** is a light shell: a bar, Start, Alt+Tab, quick settings and the pill in the middle.

**Glide Island** is the same base with tools added and more freedom in how it looks:

- **tools** the original does not have: a task manager, a screenshot editor that reads text, a magnifier, cleaning, a library of games;
- **a look** that can be changed as a whole: glass, shadows, rounding, density, profiles;
- **places**: islands at any edge of any screen, and any panel can be pulled off and left as a window of its own.

The price is that it is larger and younger: its file is 7.1 MB instead of 4.2 MB, and it has been tried on one computer only.

**Which one to take.** Smooth, if you want a light bar that many people have tried. Glide Island, if you want the tools and the fine tuning.

## What the original does not have

| | Smooth 0.6.0 | Glide Island |
|---|---|---|
| Task manager | Islands with the load in percent | A panel with graphs, the list of processes, search, and ending a task in two clicks |
| Screenshots | The Snipping Tool of Windows, the picture goes to the pill | Its own tool: brush, marker, line, arrow, shapes, text, numbers, blur, layers, undo |
| Text in a screenshot | No | Read on the computer, chosen with the mouse right in the picture |
| Search by picture | No | Google and Yandex |
| Magnifier when the mouse is shaken | No | Yes, or a larger pointer, as on a Mac |
| Cleaning | No | Caches, temporary files, crash reports |
| Battery of wireless devices | Those on Bluetooth, in quick settings | An island and a panel, also for devices with a USB receiver: Logitech, SteelSeries, ASUS ROG, Razer, Corsair, HyperX, Elgato and others |
| Games | Steam games in search | Nine launchers, covers, sizes, time played |
| Air quality and maps | No | IQAir, a rain map, Yandex Maps and Google Maps |
| Alarm | No | Yes, with an island of its own |
| Something at a set time | No | A timer, an alarm or a reminder can shut down or restart the computer, or open a program. A minute is left to cancel |
| Notes and reminders | To-dos in the calendar | A window with notes and with reminders at a time |
| Calculator and colour picker on the bar | Sums in search, the picker in quick settings | The same, and islands of their own |

## What is different

| | Smooth 0.6.0 | Glide Island |
|---|---|---|
| Place of the bar | Bottom or top | Any edge of any screen, and each can hide |
| Kind of bar | Islands | Islands, a dock or a full strip |
| Panels | Grow out of an island or float by the bar | Open as windows, can be pulled off and put anywhere. Growing out of an island is a switch |
| Glass | Live, from the wallpaper or solid, with a slider for the tint | Refraction, depth, light, frost, presets and your own variants |
| Rounding, shadows, density | Cannot be changed | Five steps of rounding, a slider, presets of shadows, three densities |
| Profiles of the look | No | Up to four |
| Start | Pinned programs and search | Also folders, tiles or a list, size and place of the window, a menu with a terminal as administrator |
| Keyboard layout | The language of the keyboard in the status row | An island of its own or beside the clock, a hint on Win+Space |
| Notifications | In the pill | Above the island, on it, in the corner, or off |
| Shortcuts | On, or handed back to Windows | Any action on any keys |
| Web search | Google, DuckDuckGo, Bing, Brave | The same and Yandex |
| Languages | 16, all complete | 18, all complete |

## What Glide Island does not have yet

New in Smooth 0.6.0 and not brought over:

- Win and Alt+Tab over full-screen games, Ctrl+Esc for Start;
- limits of Claude from the Claude app: here Claude Code is needed;
- pictures of minimized windows in Alt+Tab;
- a ready download with a checksum and a proof of its build: Glide Island still has to be built by yourself;
- some of the fixes of 0.6.0.

Brought over from 0.6.0: seven languages, typing Chinese, Japanese and Korean right inside the field, WPA3 networks, "Show desktop", login codes that are not written to the disk, Win+N, clearing the clipboard list, looking for Wi-Fi networks again, opening the player from its cover, live wallpapers while a
panel is open, the sound of notifications.

## In numbers

| | Smooth 0.6.0 | Glide Island |
|---|---|---|
| Program file | 4.2 MB | 7.1 MB |
| Licence | GNU GPL v3 | GNU GPL v3 |
| Telemetry and account | None | None |
| Who has tried it | More than fifty contributors, see the changes of 0.6.0 | One computer |
| Updates | From inside, from the repository of Smooth | From inside, from the repository of Glide Island. There are no releases yet |

The size of Smooth is the one in its README; the two were not measured side by side on one computer.

Everything that is changed in the code and the interface: [PATCHES.md](PATCHES.md).

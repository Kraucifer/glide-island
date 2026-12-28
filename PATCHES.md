# Glide Island: what is changed

[Русская версия, подробнее](docs/ru/PATCHES.md)

Glide Island is an amateur modification of [Smooth](https://github.com/fursonek/smooth) by [fursonek](https://github.com/fursonek). It is based on version
0.5.0, commit `54532c4` of the original. All changes were made in December 2026 by [Kraucifer](https://github.com/Kraucifer). Which files are changed is
in the history of git: the first commit of the modification lies on top of the history of the original.

What is not listed here works as in the original and is described in its [README](https://github.com/fursonek/smooth#readme).

## Name

- The program is called Glide Island everywhere, and its file `glide-island.exe`. An existing data folder `%LOCALAPPDATA%\Smooth` is still used; otherwise
  `%LOCALAPPDATA%\Glide Island` is made.
- New versions are looked for in the repository of the modification.
- *Settings → About* names both authors. *Settings → Privacy* lists every request to the network and opens the policy, in Russian or in English.
- The names of crates, window classes and the `SMOOTH_*` variables are as before.

## Languages

- Russian, Ukrainian, Spanish, German, French, Portuguese, Italian, Turkish and Uzbek, next to English and Polish.
- Seven more from Smooth 0.6.0 (Czech, Hungarian, Vietnamese, Japanese, Korean, two Chinese); texts of the modification are in English there.
- The translations were made with AI and not checked by native speakers.

## Bar

- New islands: weather, air quality, keyboard layout, resources, battery of devices, cleaning, games, calculator, screenshot, last copied text.
- Islands go to any edge and any screen, and can hide there. Separate islands, a dock or a full strip.
- App icons scroll with the wheel; four ways of scrolling, five of answering the pointer.
- An app cannot get lost: "Move to …" puts it under the "…" button at the end of the row.
- Timer and alarm live on the island next to the music and can be pulled out into islands of their own.
- Keyboard layout: an island, or beside the network and the clock; a hint on Win+Space.
- An icon by the Windows clock switches between the Windows taskbar and Glide Island.

## Start

- Shows what is pinned in the Start of Windows, with folders, tiles or a list, and "All apps" by letters. The window can be resized and placed.
- The Start button has its own icon in several styles, and a menu with terminals as administrator, Windows settings and graphics software.
- The list of apps no longer waits for `Export-StartLayout`, which could hang and doubled pinned apps.

## Look

- Liquid glass with presets, sliders and slots, and a mode that refracts the real screen.
- Profiles, three densities, five steps of rounding, shadows, colours of windows.
- Panels open as windows of their own by default. The dynamic island of the original is a switch.
- Any panel can be pulled off the bar, put anywhere on any screen and snapped to an edge.
- Notifications on the island, in a window in the corner, or not at all.

## Panels

- Resources: a small task manager with graphs, search, pinned programs, and ending a task in two clicks.
- Games of nine launchers with covers, sizes and time played.
- Weather with a large view, air quality by IQAir (with your own key), rain map, Yandex or Google maps in a private window.
- Battery of devices: ASUS ROG and TUF, Corsair, Elgato Key Light Mini, HyperX, Logitech, Razer, SteelSeries, 2.4G receivers and gamepads, all others
  through Bluetooth. The list is in *Settings → Devices battery* and in the [README](README.md#battery-of-wireless-devices).
- Home panel with a column for notifications, clipboard with buttons on every row, wheels for the time of timers and alarms.
- Limits of Claude are also read from `~/.claude.json`, and a limit that has run out shows at once.

## New tools

- A screenshot tool with an editor: brush, marker, line, arrow, shapes, text, numbers, blur, layers, undo, text recognition on the computer, search by
  picture. In its window, text can be chosen right in the picture with the mouse.
- Shaking the mouse opens a magnifier, or makes the pointer larger.
- Cleaning of temporary files, caches and crash reports. Cookies and the recycle bin are off and ask twice.
- Shortcuts of your own.

## Settings

- An ordinary window that moves, resizes and remembers its place, with a tree of sections and a search.
- "Reset" asks first, can be undone, and keeps the earlier settings in `config.before-reset.toml`.

## Only partly tested

The modification has run on one computer. Not tried: launchers other than Steam and GOG, and the battery of all makes except the Razer BlackShark V3, a
mouse with a Compx chip and an AULA keyboard. The rest is written from open projects.

## Thanks and licence

The list of thanks is in the [README](README.md#thanks). As the original, the modification is under the [GNU GPL version 3](LICENSE). The crates
`motion`, `shapes` and `compose` stay under MIT or Apache 2.0.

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
- Seven more from Smooth 0.6.0: Czech, Hungarian, Vietnamese, Japanese, Korean, two Chinese. The texts of the modification are translated too.
- Input methods for Chinese, Japanese and Korean write right inside the fields.
- The translations were made with AI and not checked by native speakers.

## Bar

- New islands: weather, air quality, keyboard layout, resources, battery of devices, cleaning, games, calculator, screenshot, last copied text.
- Islands go to any edge and any screen, and can hide there. Separate islands, a dock or a full strip.
- App icons scroll with the wheel; four ways of scrolling, five of answering the pointer.
- Islands go into one another: drop one onto the middle of another. The menu takes them apart again.
- The island of apps is made longer by its ends; small islands hide when there is no room.
- The menu of a program shows its recent files and its own actions, as the taskbar of Windows does.
- The clipboard island shows what was copied or only an icon, and is not there while nothing is copied.
- Maps have an island. Notifications missed during music are counted beside it.
- An app cannot get lost: "Move to …" puts it under the "…" button at the end of the row.
- Timer and alarm live on the island next to the music and can be pulled out into islands of their own.
- Keyboard layout: an island, or beside the network and the clock; a hint on Win+Space.
- An icon by the Windows clock switches between the Windows taskbar and Glide Island.
- The row of programs grows to 16 icons, up to the next island; or the icons shrink. Programs are pulled out of "…" onto the bar.
- Dividers between icons: hold a dragged icon still away from its place, or use its menu.
- Pinned tray icons are dragged along the bar, onto it and off it, and may stand beside the network. The microphone sign can be hidden.
- Islands snap to the ends, the middle and the quarters of an edge, and to each other.
- Programs started from the bar open on the screen where they were clicked.
- A group of islands moves as a whole by the dots at its left end, which come under the pointer. While an island or a group is carried the others
  stand still, and a line shows where it will go. Any island comes out of a group with the mouse or with "Detach" in its menu.
- The date and the time are an island of their own. The date can stand under the time, as in Windows, and the bell beside the clock.
- Notes and lists can have islands of their own.
- Previews also show windows that are minimised.

## Start

- Shows what is pinned in the Start of Windows, with folders, tiles or a list, and "All apps" by letters. The window can be resized and placed.
- Pinned programs can be put into coloured groups.
- The Start button has three signs made of mountains, islands and water. Each moves when it appears, under the pointer and on a click, and turns into another
  shape while Start is open. Glass, a gradient or one colour; the accent of the theme or a colour of its own.
  Its menu has terminals as administrator, Windows settings and graphics software.
- The list of apps no longer waits for `Export-StartLayout`, which could hang and doubled pinned apps.
- The sign can have a background, light and a shadow.

## Look

- Liquid glass with presets, sliders and slots, and a mode that refracts the real screen.
- Profiles, three densities, five steps of rounding, shadows, colours of windows.
- Panels open as windows of their own by default. The dynamic island of the original is a switch.
- Any panel can be pulled off the bar, put anywhere on any screen and snapped to an edge.
- Seven ways for panels to appear.
- Notifications on the island, in a window in the corner, or not at all.

## Panels

- Resources: a small task manager with graphs, search, pinned programs, and ending a task in two clicks.
- Games of nine launchers with covers, sizes and time played.
- Weather with a large view, air quality by IQAir (with your own key), rain map, Yandex or Google maps in a private window.
- Battery of devices: ASUS ROG and TUF, Corsair, Elgato Key Light Mini, HyperX, Logitech, Razer, SteelSeries, 2.4G receivers and gamepads, all others
  through Bluetooth. The list is in *Settings → Devices battery* and in the [README](README.md#battery-of-wireless-devices).
- Home panel with a column for notifications, clipboard with buttons on every row, wheels for the time of timers and alarms.
- What happens at the end of a timer, an alarm or a reminder: only a message, a restart, a shutdown, or a program that opens. Before a shutdown or a
  restart there is a countdown of a minute that a click cancels. If the time passed while the computer slept, there is only a message.
- A window with notes and reminders. "Call the bank tomorrow 15:00" or "tea in 20 min" sets the time by itself.
  Reminders repeat, have steps, flags, lists and tags, and can be put off right in the message. Notes have headings, bold and other looks, checklists,
  pictures and folders, and can be pinned.
- The player on the home panel has the volume of the program that plays, shuffle, repeat, a like in Spotify and Yandex Music, and lyrics. The lyrics
  are off until they are switched on.
- A stopwatch beside the timer and the alarm.
- Buttons at the top of the home panel: notes, maps, "Show desktop". Each can be switched off.
- Notifications and login codes come above the island and no longer push the bar about. They can also go on the island, to the corner, or be off.
- An island can be hidden from its menu, with five seconds to undo. "…" and the settings bring it back.
- Islands stick to the edge between two screens. Start does not jump when the icons grow under the pointer.
- The logo in the home panel follows the sign chosen for Start.
- The search of Start is narrowed to apps, files, folders, documents, pictures, videos or music, with the mouse or Ctrl+Tab.
- The alarm is set with wheels or on a line of the next 24 hours, as chosen under *Settings → Home panel*.
- Start keeps the last searches; the list can be cleared or switched off.
- The card of a game says when it was started last; sorted by that, the covers say it too.
- The last row of Alt+Tab is centred (taken from Smooth).
- Login codes are not written to the disk; a switch under *Settings → Privacy*.
- Networks with WPA3.
- Notifications are read only when something new was written, without making Windows write its list anew (taken from Smooth 0.7.1). A file of the
  program that has not changed is not written again.
- Limits of Claude are also read from `~/.claude.json`, and a limit that has run out shows at once.

## New tools

- A screenshot tool with an editor: brush, marker, line, arrow, shapes, text, numbers, blur, layers, undo, text recognition on the computer, search by
  picture. Text can be chosen right in the picture with the mouse, in its window and in the frame on the screen.
  Only the Move tool chooses text, and it is the one in hand at first; the others draw over it.
  Open menus stay in the picture; for those that close, there is a delay of 3 or 5 seconds in the menu of its island.
- Shaking the mouse opens a magnifier, or makes the pointer larger.
- Cleaning of temporary files, caches and crash reports. Cookies and the recycle bin are off and ask twice.
- Shortcuts of your own.

## Settings

- An ordinary window that moves, resizes and remembers its place, with a tree of sections and a search.
- The settings show their sections as a list or as tiles.
- Pointing at a row shows a small picture of the screen now and after a click. Can be switched off.
- A setup wizard of five steps, skippable and always there under *Settings → General*. Its small screen shows every choice, and moving an island,
  its menu and tearing off a window are tried on the bar itself.
- "Reset" asks first, can be undone, and keeps the earlier settings in `config.before-reset.toml`.
- A category opened from its tile lists its sections on the left, each opened by itself.
- Profiles can be saved to a file and opened from one. Accounts and keys are not in it.
- Updates have two switches: install a new version while nobody is at the computer, and tell about it at most once in three days.
- Liquid glass warns about the graphics card. Glass that bends the real background turns itself off when the driver fails, the card falls behind or the
  last session ended in a freeze.

## Only partly tested

The modification has run on one computer. Not tried: launchers other than Steam and GOG, and the battery of all makes except the Razer BlackShark V3, a
mouse with a Compx chip and an AULA keyboard. The rest is written from open projects.

## Thanks and licence

The list of thanks is in the [README](README.md#thanks). As the original, the modification is under the [GNU GPL version 3](LICENSE). The crates
`motion`, `shapes` and `compose` stay under MIT or Apache 2.0.

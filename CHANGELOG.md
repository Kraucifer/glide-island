# Changes

[По-русски](docs/ru/CHANGELOG.md)

What is under a version here becomes the text of its release, and what the program shows before it updates and after. So it is written for
those who use Smooth: what they will notice, in plain words.

## 1.92.3

- The dynamic island uses the available width for the latest item. Long paths keep the filename in view, and the two lines are vertically centered.

## 1.92.2

- Right-click Start for Task Manager, Event Viewer, Windows tools and terminals. Logs includes local release notes, Windows update history and available crash reports.

## 1.92.1

- Context menus now have switches on the right. Click anywhere on the row to toggle.
- Settings search shows nested paths and recognises common Russian synonyms.

## 1.92

### New
- Set up, in the menu of an island: a small window beside it with only what belongs to that island.
- Ready looks: Calm, Lively and Lightweight set the glass, the shadow, the corners and the motion at once. Mine brings your own look back. They are in the setup wizard too.
- A mark beside each setting that was changed; a click on it puts the setting back.

### Better
- The settings have 7 pages instead of 16. What is changed often is in view, the rest is under More settings. The search says where each setting is now.
- Motion is one choice: Gentle, Lively or Quick. Each part can still be set under More settings.

## 1.91

### New

- **No more doubles.** Settings → Notifications → “Without the banners of Windows”: a notification is shown only by Glide Island. Calls and alarms keep
  the banner of Windows with its buttons. When Glide Island ends, everything is as it was.
- **The latest in the pill.** Settings → Islands: with nothing else going on the pill shows the last notification or copied text instead of a greeting.

### Better

- The pill no longer goes empty on a bar full of islands.

## 1.90

### Better

- Tray icons on the bar light up under the pointer with a round and much clearer highlight, and the dots that move
  several of them come at once.

## 1.89

### Better

- The stopwatch no longer runs at the first click: it unfolds at zero, with a button to start it.

## 1.88

### Better

- The times most often wanted are no longer in a window of their own: they unfold on the home panel, right above the wheels.

## 1.87

### Better

- Timer, alarm and stopwatch have names on the home panel, and icons of their own: the alarm is no longer a bell. A click opens the times most often
  wanted, from a minute to an hour; for the alarm these are hours of the morning. Any other time is there too.

## 1.86

### Better

- Several background icons on one island move together: take the dots at its left end. They and a single icon can go to another screen.
- The date under the time looks as in Windows: two lines alike. Right-click the clock to switch it on or off.

## 1.85

### Better

- A background icon can stand at any edge of the screen. Drag it to the top, the bottom or a side: a line shows where it goes.

## 1.84

### New

- A program can be pinned to the bar from Explorer: right-click it → Show more options → Pin to the bar. It can be switched off in Settings →
  General. What you pin to Start in that menu is in Start here too.

### Better

- Background icons move one by one. Drag one into any island and the others stay where they are; let it go beside the islands and it gets an
  island of its own.

## 1.83

### New

- The list of notifications can be by the clock, as in Windows. Drag its heading "Notifications" from the home panel to the clock: the bell there
  opens it, and new notifications come there too. Drag it back the same way, or choose the place in Settings → Notifications.

### Better

- The home panel fits the notifications: one or two are among the rest, three and more get a column at the side, and without any the panel is narrow.

## 1.82

### Better

- Pinned background icons no longer disappear from the bar when it is crowded: now the row of programs and the player give way.

## 1.81

### New

- An icon from the background can be dragged into any island. It hangs on the pointer, and the island under it lights up.
- Right click on Start → Tools has the rest of the Windows list: Device Manager, disks, Event Viewer, Terminal, Run and others.

### Better

- A right click on such an icon opens the program's own menu at once, with "Pin to the bar" or "Unpin from the bar" over it. It is the same on the bar
  and in quick settings.

## 1.80

### Better

- Text in a screenshot is selected by letters: take two or three of them, not the whole word. With Shift it goes by whole words.

## 1.79

### New

- After an update the program shows what has changed in it. The list needs no internet, and can be opened again: Settings → About → See what is new.
- Profiles can be saved to a file and opened from one, for another computer or a friend: Settings → Appearance → Profiles. Accounts and keys are not in it.

## 1.78

### Better

- The clipboard island "With text" shows its icon beside the text, as the other islands do.

## 1.77

Glide Island: Smooth 0.5.0 and 77 rounds of changes. All of them are in [PATCHES.md](PATCHES.md).

### New

- Two switches for updates: install a new version while nobody is at the computer, and tell about it at most once in 3 days.
- Liquid glass warns about the load on the graphics card. Bending the real background turns itself off when the graphics driver fails, the card falls
  behind or the last session ended in a freeze.

### Fixed

- The program starts on a clean Windows 11: it no longer needs the Visual C++ runtime.

## 0.5.0

### New

- Icons of programs in the background can be pinned to the bar. Choose "Pin icons" in quick settings, or go to Settings → Bar → Tray
  icons.
- With a bar on every screen, each can show only the apps that have a window there. It is "Open apps" under Settings → Bar.
- Panels can float beside the bar, so nothing on it moves when they open. Turn on "Floating panels" under Settings → Bar.
- The preview of a player has buttons for previous, pause and next, and they reach that player and no other.
- The volume of each app is one click away: the arrow next to the volume in quick settings.
- The size of the app icons on the bar can be chosen, from 16 to 32 pixels.
- A middle click can close an app instead of opening a new window. There is a switch for it under Settings → Bar.
- The disk island can show how busy the disk is instead of the free space.
- The accent can be the one of Windows. That also follows programs with moving wallpapers when they set it.
- The brightness of a screen that shows HDR can be changed.

### Better

- Search finds files on all disks when Windows is set to index them.
- New programs show up in Start within seconds, and uninstalled ones leave it.
- A click on a notification opens what it is about when the program says where that is.
- The bar steps aside for more games, not only those from Steam.
- Another tab or another page of the settings changes only what is new, and the rest no longer blinks. Changing a colour or a size no
  longer takes you back to the top of the page.
- Icons in the notification area are sharp.
- A picture of the wallpaper stands in for the glass on Windows 10, and the icons there are no longer empty boxes. Smooth is still made
  for Windows 11.

### Fixed

- SourceTree and other programs that show their progress on the taskbar no longer crash at their start.
- Menus of icons in the background stay open, and the bar no longer covers their last entries.
- Pinned profiles of Chrome and Brave have their own icon, open, and keep their windows to themselves.
- The bar comes back over maximized windows that draw their own title bar.
- Programs that dim the screen or draw on it no longer make the bar go away.
- Alt+Tab goes to the previous window even when the pointer lies over another one.
- Turning off the bar on other screens no longer crashes Smooth when the settings are open on one of them.
- A laptop beside a bigger screen has its brightness back, and a screen that cannot be dimmed no longer dims another one.
- Events made in other time zones show at the right time. Events on weekdays stay away from the weekend, and those that give their length
  have one.
- "timer 1.5h" runs for an hour and a half, not for fifteen hours.
- A screenshot flies into the pill once, not twice.
- The preview of a colour stays in sight while you pick it.

Most of this was made by people who joined in since the last version. Thank you @yanexx01, @W4L0KI, @marotherwise, @ardakrt, @till-tus,
@AetherLapse, @usopp-sama, @VitorAf0nso, @desmonub, @juminai, @MihCWats, @samu-el, @Kukzze, @yrCodem, @uqruu8, @arex6240,
@Jnyananjan, @dlndaii, @n3vzery, @electr0x0 and everyone who wrote down what went wrong!

## 0.4.1

### Fixed

- Maximized windows end where the bar begins. The space for the bar was not kept before, so it covered their edge.
- Pinned programs like Steam and Proton VPN have their icon back, and open with a click.
- Icons of programs in the background stay in the list. Some of them, Proton VPN for one, were gone after a moment.
- Windows of programs that run as administrator come back when you click them on the bar.
- Pins keep the order they have on the Windows taskbar, also when some of the programs are open already.
- Smooth no longer closes right after its start on some versions of Windows when there are a few notifications.
- The bar no longer waits for the Windows taskbar to answer. That could make it hang, most of all on older versions of Windows 11.
- Events that repeat every month show all their dates, and "the second Tuesday" or "the last working day" are understood.

### Better

- Win+B goes to the icons of programs in the background. The arrow keys move between them, and Shift+F10 or the menu key opens their
  menu.

Most of this comes from people who found the cause or sent the fix. Thank you @sakazux, @sh-ayu, @pyrosensei, @pabloescobar-reborn,
@sivasaiboggu and @MortezaFp!

## 0.4.0

### New

- Win+V opens what you copied: texts, links, colours, files, and pictures large enough to see. Type to search, and Enter puts it
  right where you were typing. What you need often can be kept for good.
- A screenshot flies into the pill and waits there for a few seconds. Drag it into a chat or a folder, or point at it for a closer
  look and draw on it. It goes away by itself and stays in the list. If you would rather not see it, there is a switch under
  *Settings → Notifications*.
- Everything in the list can be dragged out into any program.

### Better

- The bar no longer comes out over a game or a video in full screen when the pointer gets to the edge of the screen.

## 0.3.1

### Better

- A program started from Start, from search or from the bar has the keyboard at once. Before, you often had to click into it first,
  most of all with browsers.

## 0.3.0

### New

- The menu of an app in Start and in search opens the location of its file, and uninstalls it after a question. Apps from the Store
  also have a way to their settings there.
- The menu of an app on the bar opens the location of its file too.

### Better

- Menus over a panel are frosted, so that the text under them no longer shines through.

## 0.2.0

The first version to download, and the first that can replace itself with the next one.

### New

- Smooth looks for new versions. The pill says when there is one, a click shows what is new, and one more click brings it. If the
  new version does not start, the old one takes its place again.
- Windows can be moved by dragging their preview out of the bar, also to another screen.
- The agents of T3 Code can speak up in the pill when they need an answer. It is off until you switch it on under Notifications.
- Apps found by searching can be pinned to Start.

### Better

- Alt+Tab lays windows out wider than tall, so two or three of them are next to each other.
- A bar that hides comes back faster, and spreads out from where the pointer is.
- AI limits take less room: small rings on the bar, everything else after a click.

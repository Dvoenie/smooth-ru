<p align="center"><img src="docs/images/banner.webp" width="100%" alt="The bar over three wallpapers: its glass takes their colours while the pill shows music, a message and the volume"></p>
<h1 align="center">Smooth RU</h1>

[**Скачать smooth.exe для Windows 11 x64**](https://github.com/Dvoenie/smooth-ru/releases/latest/download/smooth.exe) · [Все версии](https://github.com/Dvoenie/smooth-ru/releases)

Smooth RU основан на [basarersek/smooth v0.6.1](https://github.com/basarersek/smooth/tree/v0.6.1) и сохраняет возможности обычной версии Smooth. История основной ветки и лицензия GPL-3.0 сохранены.

- **Новое в 0.6.4.** При перетаскивании папка следует за курсором, а соседние значки плавно освобождают место. [Все изменения](CHANGELOG.md#064).
- **В 0.6.3.** Папки в «Пуске» можно перетаскивать мышью. Новый значок молнии рядом с настройками Smooth открывает BAT-файлы Zapret. [Все изменения](CHANGELOG.md#063).
- **Zapret.** При первом нажатии на молнию выберите свой BAT-файл для запуска. Правой кнопкой можно добавить или заменить файл, а также убрать его из списка. Если сохранено несколько файлов, левая кнопка открывает меню выбора. Сценарии Zapret в комплект не входят.
- **Язык.** На русской Windows интерфейс включается автоматически. Вручную выберите Settings → General → Language → Русский.
- **Папки.** В «Пуске» нажмите правой кнопкой на приложение и выберите «Переместить в папку…». Введите имя и нажмите Enter или выберите готовую папку. Через меню папки можно переименовать её или разгруппировать приложения.
- **Предпросмотр.** Наведите мышь на приложение на панели задач или в трее. Если Smooth может сопоставить значок с окнами, появятся миниатюры. Для переключения нажмите на окно, для перелистывания используйте колёсико или стрелки. Вкладки внутри окна браузера не перечисляются.
- **Обновления.** Начиная с 0.5.14, Smooth RU получает новые версии из [Dvoenie/smooth-ru](https://github.com/Dvoenie/smooth-ru/releases). Для перехода с 0.5.13 завершите Smooth и один раз замените старый EXE новым. Автообновление настраивается в разделе «Настройки → О приложении».

## About Smooth RU

Smooth RU builds on [basarersek/smooth](https://github.com/basarersek/smooth) and adds a Russian interface, Start folders and extended window previews. The upstream feature guide follows.

**This is a modified version of [Smooth by fursonek](https://github.com/fursonek/smooth), a taskbar for Windows 11.** The
original text follows [further down](#the-original-smooth).

## What this fork adds

| Addition | Where to find it |
|---|---|
| [Charge of wireless devices](#charge-of-wireless-devices) | quick settings, or an island you switch on under *Settings → Bar* |
| [Instant file search](#instant-file-search) | Start, just type. *Settings → Start and search → Find files* |
| [Storage map](#storage-map) | type `storage` in Start, or *Free up space* in the disk widget |
| [Mute for one app](#mute-for-one-app) | quick settings, *Sound* |
| [Weather where you are](#weather-where-you-are) | *Settings → Weather and accounts*. Your location is off by default |
| [Liquid Glass look](#liquid-glass-look) | *Settings → Appearance → Background → Liquid*. Off by default |
| [Tabs that blend](#tabs-that-blend) | home panel |
| [Lists that close up](#lists-that-close-up) | home panel |
| [Badges on app icons](#badges-on-app-icons) | apps on the bar |
| [Date styles](#date-styles) | *Settings → General → Date* |
| [Smooth scrolling](#smooth-scrolling) | *Settings → Scrolling*. Off by default |
| [Player with volume](#player-with-volume) | home panel |
| [Clear button](#clear-button) | home panel, beside the tabs |
| [Calendar travel](#calendar-travel) | home panel, a click on the month |
| [Reminders and alarms](#reminders-and-alarms) | bell in the calendar, *Settings → Notifications* |
| [To-dos for agents](#to-dos-for-agents) | *Settings → Privacy*. Off by default |
| [Shut down timer](#shut-down-timer) | power menu, search, or an island you switch on under *Settings → Bar* |
| [Silent updates](#silent-updates) | *Settings → About*. On by default |
| [More to adjust](#more-to-adjust) | *Settings → Appearance*, and the end of every settings page |
| [Smaller changes](#smaller-changes) | always on |

It also has [everything the original added](#new-from-the-original) up to its version 0.6.0.

**[Download smooth.exe](https://github.com/Dvoenie/smooth-ru/releases/latest)**, or see [how to build it](#building-this-fork).

The pictures below are drawn by the program itself with made up data.

### Charge of wireless devices

Smooth shows how full your headphones, gamepads, mice and keyboards are, whatever their brand, without the program of the maker.
It says so once when one of them runs low.

![The charge of made up headphones, a gamepad, a mouse and keyboards, in dark and in light](docs/images/fork-charge.webp)

- It knows devices of many brands, and all those that report their charge to Windows.
- It only asks, and only devices it knows. It never changes anything on them.
- A few devices do not tell their level. The AJAZZ AK820 Pro tells it only over Bluetooth, not over its receiver.

### Instant file search

Start finds files and folders while you type, on every built in drive. Smooth keeps its own list of names for this. It needs no
other program and no administrator rights.

- **What you can type:** several words in any order, `"exact words"`, and `*.png`. A word may also be the name of a folder above.
- **Order:** your own files come before what programs brought along.
- **First time:** Smooth reads each drive once. After that it follows what changes.

![Start with made up results for garden *.png](docs/images/fork-search.webp)

Measured on one computer with 3 million files and folders on two drives:

| | |
|---|---|
| First reading, SSD with 2.5 million | 10 to 20 seconds |
| First reading, hard disk with 0.5 million | 2.5 to 9 minutes, in the background |
| First answer, 13 test searches | 2 to 50 ms, one of them 130 ms |
| The list on the disk | 150 MB |

The list holds names, sizes and dates, never what is inside a file. It stays on your computer in `%LOCALAPPDATA%\Smooth\index`.
Switch *Find files* off and it is deleted. USB sticks and network drives are not searched.

### Storage map

The map shows what fills a drive: the bigger the block, the bigger the file or folder. Every main folder has its own colour.

- Click a folder to go in. The path at the top leads back.
- Click a file, or right click anything, to open it, show it in its folder or move it to the recycle bin.
- Smooth always asks before it moves something there. Windows and other folders that must stay are locked.
- Arrow keys, <kbd>Enter</kbd>, <kbd>Backspace</kbd> and <kbd>Delete</kbd> work too.

![The storage map with a made up drive](docs/images/fork-storage.webp)

### Mute for one app

Every app in *Sound* has its own mute button beside its slider. The slider stays where it was, so the app comes back as loud as
before.

![The apps in the Sound panel, one of them is muted, in dark and in light](docs/images/fork-sound.webp)

### Weather where you are

- The search for a town finds districts and villages too, and big places come first.
- *Use my location* takes the place Windows knows. It is off by default, and Windows asks you if you have not allowed location yet.
- While Windows gives no place, the town you chose stays.

What goes where is listed under [Privacy](#privacy).

### Liquid Glass look

A look modelled on Apple's dark and light interface. The glass is clear and live. It shows the app windows behind it, bends
them in a sharp band along its edge with a thin fringe of colour, and blurs them only in the middle, where the text is. A
hairline of light runs around it. It is off by default.

![The same panel in dark and in light glass, two app windows shine through it and bend at its edge](docs/images/fork-glass.webp)

The panels are captured from the running program and laid over the two made up windows that were behind them.

The glass also moves like a liquid. A panel grows out of a drop, stretches a little, swings back once and settles. It gives way
when you press it, and the mark on the chosen tab stretches on its way. Dark and light fade into each other.

![Animation: a panel grows out of a drop, in dark and in light glass](docs/images/fork-morph.webp)

This one is captured from the running program too, over a made up picture, and slowed down.

![Home panel with the Liquid look, dark on the left and light on the right](docs/images/fork-look.webp)

This one is drawn without windows behind it.

The glass keeps up with a 165 Hz screen, where one frame lasts 6.06 ms. Opening and closing the home panel over a browser and
other real windows, measured on one computer with a Radeon RX 9070 XT:

| | Original, wallpaper glass | Liquid in 0.5.1 | Liquid now |
|---|---|---|---|
| Late frames | 0 %, once 5 % | 21 to 89 % | 0 to 1 %, twice up to 5 % |
| Slowest frame | 6 to 9 ms, twice about 20 ms | 22 to 35 ms | 7 to 12 ms, twice up to 39 ms |
| Windows graphics process, share of one processor core | 21 to 28 %, once 60 % | 71 to 102 % | 47 to 66 % |

The slow frame that was traced came in the first opening after the start of the program. The numbers published with 0.5.1 were better than
that because they were measured over one simple test window. While something moves behind the glass, the picture in it changes
about 20 times per second.

The picture behind the glass is taken only where the glass is. With a moving picture behind an always visible bar, the Windows
graphics process takes about 28 % of one core more than with plain glass. In 0.5.2 it was 62 %.

### Tabs that blend

Stash, To do and Notifications blend into each other in place. The panel is not built again. The same happens when you
open the month. It takes about 250 ms.

![Animation: the list changes from Stash to To do to Notifications](docs/images/fork-tabs.webp)

The animation is put together from still pictures. It is not a recording.

### Lists that close up

A notification you dismiss slides out and fades, and the ones below move up. The button that clears the list sends them out
one after another. The same happens in Stash and To do. It follows the speed you choose under *Settings → Appearance*.

![Animation: one notification is dismissed, then all of them are cleared](docs/images/fork-dismiss.webp)

This one is recorded from the running program in slow motion, with made up notifications, and plays at normal speed.

### Badges on app icons

Some apps, such as Discord, put a red circle on their taskbar icon. Smooth now shows it on the icon in the bar. This needs
*Replace the taskbar*, which is on by default. It does not work with `--try`.

![Apps on the bar, one icon has a red badge](docs/images/fork-badge.webp)

### Date styles

Choose between the weekday (`Fri 25`), day first (`25/12/26`) and month first (`12/25/26`). The weekday is the default.

![The three date styles on the bar](docs/images/fork-dates.webp)

### Smooth scrolling

Pages glide when you turn the mouse wheel. It is off by default. When you switch it on, it works in Chrome, Edge, Brave
and Firefox. You can add other programs, or choose *All except these* to have it everywhere but in the programs you list.

You can set the speed, the glide, the boost for quick turns and the soft start, for all programs or for one alone.

![The Scrolling page in the settings](docs/images/fork-scroll.webp)

Without it, one notch of the wheel is one jump of 120 units. With it, a notch becomes many small steps, one for each frame
of the screen. At 165 Hz that is a step every 6.06 ms.

![Chart: one notch of the wheel over time, with and without smooth scrolling](docs/images/fork-scroll-steps.webp)

The curve is calculated from the formula in [`scroll.rs`](crates/core/src/scroll.rs) with the usual settings. It is not a
measurement. A notch also goes a little further than without it. The *Speed* slider changes that. While nothing scrolls,
it was measured at 0.000 % of one processor core.

- Chrome, Edge and Brave have smooth scrolling of their own. Switch it off at `chrome://flags`, or pages glide twice.
- Programs that run as administrator keep the normal wheel.
- It does not run with `--try`, or while a game is in full screen and *Step aside for games* is on.

### Player with volume

A volume slider and a mute button sit beside the skip buttons. They change only the app that plays. If Windows lists no
volume for that app, they change the volume of the computer.

The card takes up to three colours from the album cover. You can switch this off with *Settings → Appearance → Colour from
the album cover*.

![The player with two made up album covers, each gives the card other colours](docs/images/fork-player.webp)

### Clear button

The button to clear a list is always in view, beside the tabs.

- **Stash:** clears everything except pinned items.
- **To do:** clears only what is done.
- **Notifications:** clears all.

![The clear button beside the tabs, for Stash and for To do](docs/images/fork-clear.webp)

### Calendar travel

Click the month title to pick a month. Click the year to pick a year. The arrows go further.

![Choosing a month on the left and a year on the right](docs/images/fork-calendar.webp)

### Reminders and alarms

**Position:** notifications, codes, reminders and screenshots can show up in the bar, or on a small card at the top or bottom
of the screen, on the left, in the middle or on the right. Choose it under *Settings → Notifications*.

**Reminders** come 10 minutes before an event with a time. Change this under *Settings → Notifications*, or switch it off.
Each entry you add yourself has a bell to give it a reminder of its own.

**Alarms** open with the bell above the calendar. Type `7:30 weekdays gym` to add one. When it rings, the pill has buttons
to snooze it for 10 minutes and to stop it. There is also an island for the bar.

Alarms and reminders work only while Smooth runs. They do not wake the computer.

![Alarms, the reminder of an entry, and an alarm that rings in the pill](docs/images/fork-alarms.webp)

### To-dos for agents

Agents that speak MCP can use your to-do list. This is off by default. Switch on *Let agents use my to-dos* under
*Settings → Privacy*, then press *Copy setup* and paste the text into the settings of your agent. It looks like this, with the
path of your own copy:

```json
{"mcpServers":{"smooth":{"command":"C:\\path\\to\\smooth.exe","args":["--mcp"]}}}
```

- **They can:** read the list, add entries, tick entries off and open them again.
- **They cannot:** delete entries or change their text.

Smooth must run for changes. Reading works without it. When you switch it off, it counts at once, also for agents that are
already connected.

### Shut down timer

Shut down, restart or sleep after a while or at a time. Type `1h 30m` or `23:30`. One minute before, the pill warns you and
has a button to cancel.

Open it from the power menu with *Shut down later…*, type `shut down 30` in the search, or put its island on the bar.

![The shut down timer and the warning in the pill](docs/images/fork-shutdown.webp)

### Silent updates

New versions of this fork install themselves while you are away from the PC. The bar is gone for a second or two, then the
new version runs with your settings and a running timer.

- **When:** nobody has touched the PC for three minutes, no game or full screen window is in front, no alarm rings and no
  shut down timer runs.
- **Safety:** the file must match the sum that GitHub keeps for it, and it must start. If the new version ends right after its start,
  the old one comes back and does not try that version again.
- **Your choice:** switch *Automatic updates* off, and nothing is fetched until you press *Check for updates*.

![The page About with the button to check for updates and the switch for automatic updates](docs/images/fork-updates.webp)

### More to adjust

With the *Liquid* background, *Settings → Appearance* has sliders for the blur, the bend of the edge, its colour fringe and how
far the glass stretches when it moves. The middle of each slider is the usual look. *Tint* goes down to nothing: the glass is
clear then, and text and icons turn white over dark windows and dark over bright ones.

A settings page you have changed ends with *Reset this page*. *Settings → About* can reset all of them. Your name, pins,
calendars and accounts stay, and *Undo* brings the old settings back until you change something else or leave the page.

![The page Appearance with the sliders for tint, blur, edge and colour fringe, in dark and in light](docs/images/fork-adjust.webp)

### Smaller changes

- A new logo.
- A new bar starts simple: apps, the song, and the clock with network and sound at the right end. More can be added under
  *Settings → Bar*.
- Start searches only your PC. *Settings → Start and search → Search the web* adds a search engine.
- A new bar hides while you do not use it. Touch the edge of the screen and it is back. *Settings → Bar → Hide by itself* keeps it
  there, or lets it leave only for windows that reach it.
- Maximised windows fill the whole screen. For a bar that never hides, *Keep space for the bar* makes them end above it.
- Solid, Live and Wallpaper are neutral grey, and the accent starts as blue.
- AI usage shows every service in its own colour, and red when a limit is nearly used up. *Settings → AI limits → Colours* turns this off.
- *Settings → Appearance* has the switch for the Transparency effects of Windows, which the glass needs.
- White icons can be seen on a light bar, and black ones on a dark one.
- The power panel shows the modes only for a plan that uses them. Windows ignores them in plans such as High performance.
- The live pictures of an app's windows move, fade and close together with their card.
- The tile for night light switches it directly.
- On the tile for dark mode the sun turns into a moon, and back.
- The language is chosen from a drop down list.
- The settings window can be dragged by its top.
- Popups of other programs that wait while something fills the screen show up, because Windows no longer takes Smooth for a
  program in full screen.
- Settings and *Storage* stay open until you close them with the X or <kbd>Esc</kbd>.
- Empty lists say so in one line.
- The box with the limits of coding assistants fits all accounts without scrolling, and the bar shows them as one circle.

![The new logo](docs/images/fork-logo.svg)

### New from the original

These were made by the original project and its contributors, and are part of this version too.

Sixteen languages. Additions of this fork still show in English in the new ones.

![The list of languages, and the home panel in Turkish and in German](docs/images/fork-languages.webp)

Icons of programs in the background can be pinned to the bar.

![The list of icons to show on the bar, in dark and in light](docs/images/fork-pins.webp)

The volume of each app is one click away in quick settings.

![Quick settings with the volume mixer open, in dark and in light](docs/images/fork-mixer.webp)

The preview of a player has buttons.

![The preview of a player with previous, pause and next, in dark and in light](docs/images/fork-preview.webp)

More options for the bar, floating panels among them.

![The page Bar in the settings](docs/images/fork-bar-options.webp)

### Building this fork

1. Get [Rust](https://rustup.rs), version 1.90 or newer, and the Visual Studio C++ build tools.
2. Download the source of [this fork](https://github.com/Dvoenie/smooth-ru).
3. Run `cargo build --release` in its folder.
4. The program is `target\release\smooth.exe`. Start it with `--try` first. That puts it beside the Windows taskbar.

Updates come from the [releases of this fork](https://github.com/Dvoenie/smooth-ru/releases), not from the original.

## The original Smooth

The text from here on is by the original project. Where it differs from the part above, the part above is right for this fork.

<p align="center">A shell for Windows 11: a floating bar of glass islands, and one pill that grows into whatever you need.</p>

![Dark theme: quick settings, home panel and Start above the bar](docs/images/dark.jpg)

Smooth takes the place of the taskbar, the Start menu, Alt+Tab and the quick settings. It is one native program
written in Rust, drawn by the compositor that Windows itself uses. No browser engine, no background service, no account.

> **State: 0.6, early.** It runs, and it is careful with your taskbar, but it is young, so expect
> rough edges. `smooth --try` starts it next to the normal taskbar and changes nothing.

## What it does

**The bar** has one island per thing: apps, date and weather, memory, processor, disks, network, AI plan limits, GitHub
activity, screen time, wallpaper. Drag islands and apps to reorder them. Icons grow under the pointer, windows show live
previews that can be dragged to where the window should go, a program that wants you turns amber. It appears on every
screen, at the bottom or at the top, and always in the middle, whatever is on it. It can hide by itself, always or only
while a window reaches it: touch the edge of the screen and it comes out from under the pointer, spreading to both
sides.

Hover over a player on the bar to play, pause or skip tracks from its window preview. Smooth shows the controls the
player offers to Windows when it can match the app to a single media session. Turn off *Settings → Home panel → Music*
to hide these controls.

**It answers to the touch.** Icons give way when pressed and hop when they open something, until its window is there. Buttons
light up from the point of the click, islands rise to meet the pointer. There is a calm style without the bounces, and
three speeds.

**The pill** in the middle shows what matters now: the music with a live sound wave, a running timer, the next event, a
notification, a volume change, a microphone or camera in use, a login code to copy. Click it and it becomes the home panel:

- player with seeking, timer and focus mode;
- stash: the last things you copied, and files you dropped on the pill, ready to be dragged out again into any program;
- to-do list, notifications, calendar. “Dentist at 3 pm tomorrow” is enough to add an event. The pencil or F2 renames a to-do.

**What you copied** opens with <kbd>Win</kbd>+<kbd>V</kbd>: texts, links, colours, files, and pictures you can actually see.
Type to search, arrows to choose, and <kbd>Enter</kbd> puts it right where you were typing. What you use often can be kept for good.

**A screenshot** flies into the pill and waits there for a few seconds. Drag it straight into a chat or a folder, or point at it for a
closer look and draw on it. If you do nothing, it goes away by itself, and is in the list if you need it later.

![The clipboard list and a screenshot in the pill](docs/images/clipboard.jpg)

**Start and search** open with the Windows key: apps, Steam games, settings, files, sums, a few words with a meaning
of their own (`timer 10`, `yt lo-fi`, `gh rust`), and the web. A right click on an app pins it, runs it as administrator, shows where
its file is, or uninstalls it.

**Alt+Tab** shows live windows. Type to filter, press a number to jump, Delete or a middle click to close.

**AI plan limits** of all your accounts are one small mark on the bar, a ring for each that empties as the plan is used,
quiet until little is left. A click shows how much of every limit is left, when it starts over, and whether it will last at
this pace. The numbers come from what other programs keep on your computer: [T3 Code](https://github.com/pingdotgg/t3code)
(every account you use in it), the Claude app, Claude Code, Codex, or [any file or address of your own](#limits-from-anywhere).

**Agents.** If you let several of them work in T3 Code, the pill can tell you when one is done, has a question or needs your
permission, and a click opens that thread. Off until you switch it on under *Notifications*.

**Quick settings** hold Wi-Fi, Bluetooth, sound output, a volume for every app, brightness (external monitors too), power
mode, colour picker, night light, and the icons other programs keep in the notification area.

![Light theme: weather, home panel and Start](docs/images/light.jpg)

Colours follow the wallpaper. There is a dark and a light theme, keyboard control everywhere, names and values for screen readers,
and no movement when Windows is told to show no animations.

**Languages:** English, Čeština, Deutsch, Español, Français, Italiano, Magyar, Polski, Português, Tiếng Việt, Türkçe, Русский, 日本語,
简体中文, 繁體中文 and 한국어. Smooth follows the display language of Windows, or the one you choose under *Settings → General*. A better word
or another language is [a small change](CONTRIBUTING.md#languages).

| Keys | |
|---|---|
| <kbd>Win</kbd> or <kbd>Ctrl</kbd>+<kbd>Esc</kbd> | Start and search |
| <kbd>Win</kbd>+<kbd>1</kbd>…<kbd>9</kbd> | that app on the bar; with <kbd>Shift</kbd> a new window |
| <kbd>Win</kbd>+<kbd>A</kbd> | quick settings |
| <kbd>Win</kbd>+<kbd>N</kbd> | notifications in the home panel |
| <kbd>Win</kbd>+<kbd>Ctrl</kbd>+<kbd>V</kbd> | volume of each app, and where the sound goes |
| <kbd>Win</kbd>+<kbd>B</kbd> | focus the first notification-area icon in quick settings. Use the arrows to choose one and <kbd>Shift</kbd>+<kbd>F10</kbd> or the Menu key to open its menu |
| <kbd>Win</kbd>+<kbd>V</kbd> | what you copied; <kbd>Ctrl</kbd>+<kbd>Enter</kbd> copies it without pasting, <kbd>Ctrl</kbd>+<kbd>P</kbd> keeps it, <kbd>Ctrl</kbd>+<kbd>Tab</kbd> shows only pictures, texts or files |
| <kbd>Alt</kbd>+<kbd>Tab</kbd> | windows |
| middle click on an app | new window by default. Turn on *Settings → Bar → Apps → Middle-click to close an app* to close all its windows instead |
| drag a window's preview | move the window there, also to another screen; <kbd>Esc</kbd> puts it back |
| right click | menu; <kbd>Shift</kbd>+right click on a notification-area icon to pin it, unpin it or end its program |

Each of these can be handed back to Windows in the settings.

Turn on *Settings → Bar → Floating panels* to open Start, search, quick settings and other panels above the bar without moving its icons.
If the bar is at the top, panels open below it. Turn the switch off to let the islands expand again.

To show the bar on the main monitor alone, turn off *Settings → Bar → On every screen*. With a bar on every screen, *Open apps* below it chooses
whether each shows all open apps or only those with a window on that screen.

Turn on *Settings → Bar → Islands → Show desktop* for a button in the corner that works like <kbd>Win</kbd>+<kbd>D</kbd>.
Click it to show the desktop and click again to bring your windows back. Drag it along the bar to move it.

To keep a notification-area icon on the bar, open quick settings and choose *Pin icons* beside *In the background*.
You can also use *Settings → Bar → Tray icons*. Pinned icons appear together while their apps are running.
Drag the group to move it. When space runs out, select the count to see the rest in quick settings.

## Your taskbar always comes back

Replacing a part of the system is only acceptable if it can never leave you without one.

- What the taskbar was like is written down **before** it is hidden.
- A second, tiny process waits for the first. When Smooth quits, crashes or is killed, even together with its process tree, that one
  puts the taskbar back. After a crash it also starts Smooth again, unless it had been running for less than a minute.
- No system file is touched, nothing is injected into other programs, no administrator rights are needed.
- If all else fails: `smooth --restore`.

## Getting it

Download `smooth.exe` from the [latest release of this fork](https://github.com/Dvoenie/smooth-ru/releases/latest). The original is
[here](https://github.com/fursonek/smooth/releases/latest). It is one file:

```
smooth.exe --try        beside the Windows taskbar, no keys taken
smooth.exe              the real thing
smooth.exe --install    copies it to your programs, with a shortcut
```

The file is not signed, so Windows may warn about it the first time. To build it yourself, get [Rust](https://rustup.rs) and the
Visual Studio C++ build tools, and run `cargo build --release`; the program is then in `target\release`.

`--quit` ends it, and `--uninstall` (or *Installed apps* in Windows) removes it, with everything it added elsewhere. Settings, to-dos and the rest live in
`%LOCALAPPDATA%\Smooth`; `config.toml` can be edited by hand. They are only deleted if you say so.

Needs Windows 11 on x64. So far it has run on one build of Windows, 26300.

**Updates** come from inside and install themselves. See [Silent updates](#silent-updates).

## What it costs

Release build, Ryzen 7 9800X3D, Radeon RX 7900 XTX, Windows 11 build 26300, December 2026:

| | |
|---|---|
| Program file | 4.2 MB, nothing beside it |
| From starting it to seeing the bar | 120–150 ms |
| Private memory, one 1080p screen | 25 MB; 36 MB after Start has shown its apps |
| Private memory, three screens | 37 MB |
| Processor while nothing is touched | 0.4–0.9 % of one core (of sixteen), with the memory, processor and disk islands on |
| The guard process | under 1 MB |

The interface sleeps between events, and the compositor moves things at the refresh rate of each screen without it. Processor
time at rest comes from reading the load for the islands every two seconds, and from the sound wave while music plays.

## Privacy

There is no telemetry and no account. One thing is on from the start, and can be switched off under *Settings → About*: a few times a
day Smooth asks GitHub whether there is a new version. GitHub sees what it sees of every visitor, an address and the name of the program. Everything
else talks to the network only once you switch it on:

| | |
|---|---|
| New versions | nothing about you or your computer, to [GitHub](https://github.com/Dvoenie/smooth-ru/releases) |
| Weather | what you type to find your town, then its coordinates, to [Open-Meteo](https://open-meteo.com). If it does not know the place, what you typed also goes to [Photon](https://photon.komoot.io) |
| Weather with *Use my location* | your position, rounded to about a kilometre, to Open-Meteo |
| GitHub activity | your public contributions page, once you enter a user name |
| Calendars | the `.ics` addresses you add |
| AI plan limits | the `https://` addresses you add, if any |

Login codes are found by looking at notifications on your computer, stay there, and are never written to the disk unless you
pin one. The clipboard list, pictures included, is a folder on your computer and nothing else. It can be switched off, and
leaves out what password managers mark as private. AI plan limits come from files T3 Code, the Claude app and Codex keep on
your computer and from the status line of Claude Code, which you can connect and disconnect in the settings; Smooth never
signs in anywhere for them. The pictures of people in notifications come from the list of notifications Windows keeps, which
is only read while the home panel, the pill or login codes need it.

## Limits from anywhere

*Settings → AI limits → Something else* takes the path of a JSON file or an `https://` address. Whatever can write this
can put a limit on the bar:

```json
{
  "name": "Budget",
  "windows": [{ "label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200 }]
}
```

`used` is a percentage unless there is an `of`. `resets_at` is a date or Unix seconds, `minutes` is how long the limit runs; both
may be left out. For several accounts, give a list of these, or `{"accounts": [...]}`. The file is read again every few minutes.

## Known limits

- Virtual desktops and Win+Tab stay with Windows.
- Casting has no public interface, so its tile opens the page Windows has for it. Night light has none either; its tile changes what the
  settings of Windows keep, and opens their page if that looks different from what it knows.
- While a program that runs as administrator is in front, Windows keeps its keys from normal programs, so the Windows key and
  Alt+Tab behave as usual there.
- Some parts have only been tested with made-up data, because the computer they were written on does not have the hardware:
  battery, laptop brightness, joining a Wi-Fi network.
- Not tried at all: touch screens, input method editors, games in exclusive full screen, ARM64.

## The code

| | |
|---|---|
| [`crates/motion`](crates/motion) | springs that can be interrupted at any moment |
| [`crates/shapes`](crates/shapes) | colours, palettes from a wallpaper, rectangles |
| [`crates/compose`](crates/compose) | glass, shadows, text and springs on the Windows compositor |
| [`crates/core`](crates/core) | everything decided without asking Windows; fully unit-tested |
| [`crates/platform`](crates/platform) | windows, sound, media, notifications, network, taskbar |
| [`crates/shell`](crates/shell) | the program |

[docs/DESIGN.md](docs/DESIGN.md) explains how it works and why. [CONTRIBUTING.md](CONTRIBUTING.md) says how to change it.
The film and the banner above are code too: see [`film`](film).

## Licence

Smooth is made by [fursonek](https://github.com/fursonek/smooth) and the people who helped there. This fork changes it and keeps the same
licence. The changes are listed under [Fork](CHANGELOG.md#fork) in the list of changes. Please report problems with this fork
[here](https://github.com/Dvoenie/smooth-ru), not to the original project.

The program is free software under the [GNU GPL, version 3](LICENSE). `motion`, `shapes` and `compose` can be used in anything, under
MIT or Apache 2.0. Weather data by [Open-Meteo](https://open-meteo.com), CC BY 4.0.
Places by [Photon](https://photon.komoot.io) with data of [OpenStreetMap](https://www.openstreetmap.org/copyright), ODbL.

Smooth is an independent project, not affiliated with or endorsed by Microsoft. Windows is a trademark of Microsoft.

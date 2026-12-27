# Changes

What is under a version here becomes the text of its release, and what the program shows before it updates. So it is written for
those who use Smooth: what they will notice, in plain words.

## 0.6.4

### Плавное перемещение папок в меню «Пуск»

- Зажмите папку левой кнопкой мыши и потяните. Папка следует за курсором, а соседние значки плавно освобождают место.
- Подсветка показывает, куда попадёт папка. Отпустите кнопку, и папка плавно займёт это место.
- Чтобы вернуть папку на исходное место, нажмите Esc или отпустите её за пределами сетки.
- Скорость движения зависит от настроек Smooth. Если в Windows отключены анимации, значки перемещаются сразу.

## 0.6.3

### Папки в меню «Пуск»

- Зажмите папку левой кнопкой мыши и перетащите её на новое место среди закреплённых приложений. Порядок сохранится после перезапуска Smooth.
- У края списка включается прокрутка. Чтобы отменить перенос, нажмите Esc или отпустите кнопку за пределами сетки.

### Быстрый запуск Zapret

- Нажмите на молнию рядом со значком Smooth и выберите свой BAT-файл. Он запустится сразу. В комплект Smooth RU сценарии Zapret не входят.
- Если сохранён один файл, следующий щелчок запустит его. Если файлов несколько, появится меню выбора. Для одноимённых файлов видны названия папок.
- Нажмите на молнию правой кнопкой, чтобы добавить, заменить или убрать файл из списка. Сами файлы остаются на диске.
- Если сохранённый файл переместили или удалили, при запуске Smooth предложит выбрать другой.

## 0.6.2

### Smooth RU для Windows 11 x64

- Включены изменения Smooth 0.6.0 и 0.6.1. Все новые настройки и команды переведены на русский язык. Доступно 16 языков интерфейса.
- В быстрых настройках и на панели можно посмотреть заряд беспроводных устройств. Для поддерживаемых моделей есть предупреждения о низком заряде.
- Значки трея можно закреплять на панели. Настраиваются размер значков приложений, плавающие панели, закрытие средней кнопкой мыши и список окон для каждого монитора.
- Добавлены кнопка «Показать рабочий стол», системный цвет Windows и индикатор активности диска.
- В предпросмотре окна плеера можно управлять музыкой. Сохранены перелистывание миниатюр и предпросмотр из трея.
- Win+N открывает уведомления, Win+Ctrl+V открывает микшер громкости, Ctrl+Esc открывает «Пуск». Время показа уведомлений можно задать до часа или оставить их до закрытия.
- Исправлены ошибки при работе с меню «Пуск» Windows, Wi-Fi, яркостью, календарями и полноэкранными играми. Коды входа больше не записываются на диск.

### Обновление Smooth RU

Папки «Пуска», кнопка настроек Smooth и канал обновлений Dvoenie/smooth-ru сохранены. В предыдущей версии Smooth RU откройте «Настройки → О приложении → Проверить обновления» или скачайте smooth.exe.

## 0.6.1

- Notifications stay as long as you like: under *Settings, Notifications, For how long* there is now *Custom…* for your own number of seconds, up to an hour, and *Always*, which keeps them until you close them.

## 0.6.0

This version brings in everything the [original](https://github.com/fursonek/smooth) has added up to its 0.6.0.

### New

- The charge of wireless headphones, gamepads, mice and keyboards: in quick settings, and as *Device charge* in the bar once you switch it on under *Settings, Bar, Islands*. Smooth says so once when one of them runs low. While one charges, light travels along its bar. It knows devices of many brands, and those that report their charge to Windows. A few keep it to themselves, and the AJAZZ AK820 Pro tells it only over Bluetooth, not over its receiver.
- Smooth speaks 16 languages, Turkish and German among them. It follows the language of Windows, or the one you choose under *Settings, General*. What only this version has still shows in English in the new ones.
- "Dentist tomorrow 3pm" and timers work in all of them, and in the languages of the keyboards you have installed.
- Icons of programs in the background can be pinned to the bar: *Pin icons* in quick settings.
- The size of the app icons can be chosen, from 16 to 32 pixels.
- A middle click on the bar can close an app instead of opening a new window. It is off until you switch it on under *Settings, Bar*.
- Panels can float beside the bar, so nothing on it moves when they open. *Floating panels* is off until you switch it on.
- A button in the corner can show the desktop. Turn on *Show desktop* under *Settings, Bar, Islands*.
- With a bar on every screen, each can show only the apps that have a window there.
- Win and Alt+Tab can open Smooth in full screen games too.
- Win+N opens the notifications, Win+Ctrl+V the volume of each app, and Ctrl+Esc opens Start.
- The preview of a player has buttons for previous, pause and next, and a click on the cover or title of a song opens its player.
- The volume of each app is one click away: the arrow next to the volume in quick settings.
- Alt+Tab shows a picture of minimized windows.
- The disk island can show how busy the disk is, and the accent can be the one of Windows.
- Your own events count down in the pill, not only those from calendar links.

### Better

- The bars of the player follow the music, also when it is quiet or plays on another output.
- Login codes are never written to the disk, and notifications are read only while something shows them.
- Panels leave the disks and the power settings alone until something shows them, so they open faster.
- Live wallpapers keep moving while a panel is open.
- Chinese, Japanese and Korean text is drawn inside the field while you compose it.

### Fixed

- The Start menu of Windows no longer opens together with ours on a busy PC or next to PowerToys.
- Programs that show their progress on the taskbar no longer crash at their start.
- The bar stays while the menu of an icon in the background is open.
- Notifications of Windows make their sound again.
- Smooth joins WPA3 and older WPA networks, and keeps a saved network when joining fails.
- The brightness of a laptop screen is right on battery and beside a bigger screen.
- Events that repeat once a quarter, every two weeks or on extra dates show on the right days, and those from other time zones at the right time.
- A price is no longer taken for a time, and a telephone number not for a login code.
- A last row in Alt+Tab that is not full stands in the middle.
- *Draw on it* opens the picture in newer versions of the Snipping Tool.
- Space on a button no longer types a space into the search field as well.

## 0.5.15

### Настройки Smooth в меню «Пуск»

- В нижнем ряду слева от шестерёнки Windows появилась кнопка с логотипом Smooth. Нажмите её, чтобы открыть раздел «Общие» в настройках Smooth.
- При наведении появляется подсказка «Настройки Smooth». Соседняя шестерёнка по-прежнему открывает параметры Windows.

### Установка

Для Windows 11 x64 скачайте smooth.exe. В Smooth RU 0.5.14 можно открыть «Настройки → О приложении → Проверить обновления».

## 0.5.14

### Smooth RU для Windows 11 x64

- Русский интерфейс, даты, команды таймера и будильника. Язык можно выбрать в Settings → General → Language → Русский.
- Папки в «Пуске». Нажмите правой кнопкой на приложение, выберите «Переместить в папку…» и введите имя или выберите существующую папку.
- Предпросмотр окон приложения при наведении на значок на панели задач или в трее. Большие группы можно листать колесом мыши или стрелками. Вкладки внутри одного окна браузера отдельно не отображаются.
- Встроенная проверка обновлений использует релизы Dvoenie/smooth-ru. Сохранена проверка размера и SHA-256 файла.

### Переход с 0.5.13

Один раз завершите работающую копию Smooth и замените её файл на smooth.exe из этого релиза. Предыдущая сборка проверяет обновления в basarersek/smooth и сама на новый канал не перейдёт. Настройки сохраняются.

## 0.5.13

### New

- Notifications have a *Position*: in the bar as before, or as a small card at the top or bottom of the screen, on the left, in the middle or on the right. Codes, reminders and screenshots go there too. It is under *Settings*, *Notifications*.
- Programs that work the screen with a mouse of their own can call the hidden bar and use it.
- A middle click in the Alt+Tab view closes that window and the view stays open for the next one.

## 0.5.12

### New

- To-dos can be renamed: press the pencil in the row, or point at it and press F2. Enter or a click elsewhere saves the new text, Esc keeps the old one.

## 0.5.11

### Better

- The *Tint* slider goes down to nothing. In its lowest third the white in light mode and the grey in dark mode fade out completely, so the glass shows what is behind it in its true colours. Text and icons take care of themselves there: they turn white over dark windows and dark over bright ones, also when one panel lies over both. From a third upwards everything looks as before.
- No more flash of colour at the edge of the screen when the pointer touches it while the bar is hidden. The bar simply comes out.

## 0.5.10

### Better

- A new bar hides by itself while you do not use it, and comes back when you touch the edge of the screen. *Settings, Bar, Hide by itself* changes that. A bar you have already set up stays as it is.

## 0.5.9

### New

- Weather can use the place Windows knows: switch on *Use my location* under *Weather and accounts*. It is off until you do, Windows asks you if you have not allowed location yet, and only a position rounded to about a kilometre goes to Open-Meteo.

### Better

- The search for a town finds districts too, such as Şehzadeler or Kadıköy, and big places stand above villages of the same name.
- Liquid Glass in light mode is as clear as in dark mode: windows behind it keep their shapes and colours instead of fading into milky white, and cards stand out over a white window too.
- Fog has a picture of its own in the weather instead of a white square.
- *AI usage* shows every service in its own colour, so Claude and Codex are easy to tell apart. Red still says that a limit is nearly used up.
- The sliders under *Scrolling* can be felt now. A hidden limit ate most of a higher speed, a shorter glide or a stronger boost, so pages went no further than before.
- The page *Scrolling* itself scrolls with the settings you are changing, so you can try them right there.
- *Reset* beside *How it feels* brings the usual feel back.
- Settings and *Storage* stay open while you click elsewhere, use the bar or start something from them. Only the X or Esc closes them.

## 0.5.8

### Better

- The map of *Storage* counts what files take on the disk, shows the apps of the Microsoft Store, and follows the page file of Windows while it grows. What is left is called *System data*, and it says what it is when you point at it.

## 0.5.7

### New

- Start finds files at once while you type, on every built-in drive. Smooth keeps its own list of names for this on your PC: it reads each drive once and then follows what changes. *Settings, Start and search, Find files* turns it off and deletes the list. Several words, `"exact words"` and `*.png` work, and all results can be scrolled.
- *Storage* shows what fills a drive as a map: the bigger the block, the bigger the file or folder. Click a folder to go in, open things, show them in their folder, or move them to the recycle bin after a question. Windows and other folders that must stay cannot be deleted there. *Free up space* opens it, and the arrow keys, Enter, Backspace and Delete work too.
- Every app in *Sound* has its own mute button. Its volume stays where it was.

### Better

- The backgrounds Live and Wallpaper did nothing while Transparency effects was off in Windows. They are only offered when they work now, and *Settings, Appearance* has the switch for Transparency effects right below.
- After a screenshot the pill says that it is copied.
- Solid, Live and Wallpaper are neutral grey now, dark and light. They took on the colour of the accent before.
- AI usage has colours: green while there is plenty left, orange above 60 percent used, red above 85. *Settings, AI limits, Colours* turns them off.
- A new bar starts simple: apps, the song, and the clock with network and sound at the right end. Disk, memory, processor and AI limits can be added in *Settings, Bar*. A bar you have already set up stays as it is.
- The accent is blue at the start and looks the same on every background. *Automatic* still follows the wallpaper.
- Maximised windows fill the whole screen at the start. *Settings, Bar, Keep space for the bar* makes them end above it.
- Start finds things on your PC only. *Settings, Start and search, Search the web* adds Google or another search engine.
- Codex shows its icon again in *Remaining Usage*. Its program is called ChatGPT now.
- White icons can be seen on a light bar, and black ones on a dark one.
- No more thin line across long lists when the size is not *Normal*.
- Without a name of your own, Smooth calls you User instead of the name of your Windows account.

## 0.5.6

### Better

- Everything bounces less: panels, icons and buttons swing over a little once and then rest. *Settings, Appearance, Stretch* still makes the glass more lively.

## 0.5.5

### Better

- The colour fringe of Liquid Glass is a soft rainbow now, and what lies behind the edge bends in one smooth curve. It was cut into small jagged pieces before.

## 0.5.4

### Fixed

- The wallpaper no longer flashes through Liquid Glass while you change its tint, blur, edge, accent or theme.

## 0.5.3

### New

- With the Liquid background you can set the blur, the bend and the colour of the edge, and how far the glass stretches, under
  Settings, Appearance.
- Every page of the settings can go back to how it was in the beginning, and About has a button for all of them. Undo brings your
  settings back.
- Agents can read your to-do list, add to it and tick entries off, if you let them. It is off until you switch it on under
  *Settings → Privacy*.

### Better

- Calmer motion: the song and the other islands glide when their content changes, and panels stretch less.
- Liquid Glass needs less power while something plays behind an always visible bar.

### Fixed

- With more than one screen, Liquid Glass rests when nothing moves behind it.

## 0.5.2

### Better

- Glass stretches and squashes when it opens, closes and is pressed, and then springs back.
- You can drag the settings window by its top.
- Liquid Glass opens smoothly with a browser and other large windows behind it. In 0.5.1 it could stutter there.

### Fixed

- Popups of other programs that wait while something fills the screen show up again, such as the message of a download manager
  that a download is complete. Windows took Smooth for a program in full screen.

## 0.5.1

### Better

- Liquid Glass is clear now, in light mode too. The windows behind it keep their colours, bend and fold at its edge with a thin
  fringe of colour, and only the middle is blurred so that text stays easy to read.
- Glass moves like a liquid. Panels and menus grow out of a drop, swell when you press them, and the mark on the chosen tab
  stretches on its way.
- Dark and light fade into each other, and the sun on that tile turns into a moon.
- The tile for night light in Quick settings switches it on and off directly, and shows whether it is on.

## 0.5.0

What this modified version adds to 0.4.1 of the [original](https://github.com/fursonek/smooth).

### New

- A Liquid Glass look, dark and light. It shows the windows behind it, blurred, and bends them at its edge. Switch it on with *Settings → Appearance →
  Background → Liquid*.
- Smooth scrolling for the mouse wheel, under *Settings → Scrolling*. It is off until you switch it on. You choose the programs
  and how it feels.
- The red circle that apps such as Discord put on their taskbar icon shows on the bar.
- The date can be `Fri 25`, `25/12/26` or `12/25/26`.
- The player has a volume slider and a mute button for the app that plays.
- Reminders before events, 10 minutes unless you change it. A bell on each of your own entries sets another time.
- Alarms. Type `7:30 weekdays gym`, and snooze or stop them in the pill. They ring only while Smooth runs.
- A timer to shut down, restart or sleep. The pill warns one minute before, and you can cancel.
- Click the month in the calendar to go to any month, and the year to go to any year.
- Smooth updates itself while you are away from the PC. You can switch this off in *Settings → About* and check for updates there yourself.
- A new logo.

### Better

- Stash, To do and Notifications blend into each other, and so does the month when you open it.
- Notifications, to-dos and things from the Stash slide out when you remove them, and the rest of the list moves up.
- The player takes up to three colours from the album cover.
- The button to clear Stash, To do or Notifications is always in view. Pinned items and open to-dos stay.
- The limits of coding assistants are one circle on the bar. Their box has one title and fits without scrolling.
- The language is chosen from a drop down list.
- Empty lists say so in one line.
- Updates come from the releases of this fork.
- The power modes are shown only when the plan uses them. Windows ignores them in plans such as High performance.

### Fixed

- The pictures of an app's windows stayed behind when the card moved on to the next app.
- The fixes the original received after 0.4.1 are included.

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

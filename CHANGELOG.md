# Changes

What is under a version here becomes the text of its release, and what the program shows before it updates. So it is written for
those who use Smooth: what they will notice, in plain words.

## 0.14.2

### Что нового после Smooth RU 0.6.4

- Перенесены изменения оригинального Smooth до 0.14.1 включительно. В этом выпуске доступна сборка для Windows x64.
- Файлы, папки и текст можно отправлять по локальной сети на другой компьютер с Smooth или устройство с LocalSend. Включите «Настройки → Телефон → Отправить файлы». Для незнакомых устройств требуется подтверждение.
- Панель можно поставить сбоку, объединить её элементы в один блок или настроить отдельно для каждого монитора. Добавлены виртуальные рабочие столы, индикатор нагрузки на видеокарту и значки уведомлений на приложениях.
- Появились живые обои, анимация сворачивания окон, поиск с фильтрами и отдельное окно быстрого запуска. Улучшены сенсорное управление и работа панели после выхода из сна.

### Особенности Smooth RU

- Папки из 0.6.4 переносятся автоматически. Чтобы создать папку, перетащите приложение на другое или выберите «Новая папка» в контекстном меню закреплённого приложения.
- Сохранены плавное перемещение папок, прокрутка у края сетки, миниатюры окон из трея и перелистывание колёсиком.
- Молния рядом со значком Smooth по-прежнему запускает выбранные BAT-файлы Zapret. Правой кнопкой можно изменить список. Сами сценарии в комплект не входят.
- Обновлены русские переводы. Остались русские команды для будильников и таймеров. Обновления поступают из Dvoenie/smooth-ru.

## 0.14.1

### New

- **Send files to your other PCs.** Drag files or folders onto the new island *Send files*, drop them on the name of the other PC, and they arrive there in *Downloads*. Copied text goes the same way. Both PCs need Smooth and the same network. There is no account and no server between them, and the way is encrypted. Switch it on under *Settings, Phone, Send files*.
- The other PC asks first, in the pill. A device you trust sends without a question.
- Phones, Macs and Linux PCs can take part with the free app LocalSend. Smooth itself does not need it. Your Android phone still works with KDE Connect as before.

### Fixed

- After the screen was off or locked, the bar could stay narrow, with everything on it squeezed together. It gets its full width back when the screen wakes up.
- Opening a file or folder from a message now opens exactly that one, never a program with the same name beside it.
- A shortcut that arrives or is downloaded shows a plain icon in the message, so your PC does not fetch one from a place the shortcut names.
- Loading a settings file keeps your own name for *Send files* and the devices you trust.

## 0.13.1

### Better

- The quick settings no longer repeat the charge of your mouse, headphones and other devices when *Device charge* is already on the bar. Without that island they still show it.

## 0.13.0

### New

- 22 more languages, 38 in all: Bengali, Bulgarian, Catalan, Croatian, Danish, Dutch, Estonian, Finnish, Greek, Hindi, Indonesian, Kazakh, Latvian, Lithuanian, Norwegian, Romanian, Serbian, Slovak, Slovenian, Swedish, Thai and Ukrainian. Smooth takes the language of Windows, or choose one under *Settings, General*. If a word sounds wrong in yours, please open an issue.

### Better

- Some texts, such as those of the alarms and the recycle bin, still showed in English in most languages. They are translated now.
- Long descriptions in the settings go on in a second line instead of being cut off.

### Fixed

- Text you send from your phone with *Send clipboard* arrives on the PC, ready to paste and in the stash. So do text and links you share from the phone. Before, only files came through.
- Timers in Bengali and Thai understand the word for hour.

## 0.12.0

### New

- The whole bar can be one piece. Choose *All in one* under *Settings, Bar, Merge islands*. You can still drag everything into the order you like, and the bar opens up only where a panel comes out. Right click it to put the whole bar on the left, in the middle or on the right.
- Right click an island to put it on the left, in the middle or on the right. This takes the place of the choice under *Settings, Islands*.
- *Stash*, *To do* and the other lists of the home panel can be hidden: right click their tab. *Settings, Home panel* brings them back.
- The bar can stand upright at the left or the right edge of the screen.
- Apps on the bar show badges, such as unread messages, and the progress of a copy or download. Drop files on an app to open them with it.
- New islands: your virtual desktops and the graphics card. Both are off at first, see *Settings, Islands*.
- Start has folders: drop one pinned app on another.
- The bar and its panels work with a finger.

### Better

- A click on the app in front minimises its window, also when the app has several. The next click brings the same window back. Before, it went on to the next window. The Windows key with a number still does that, and resting on the icon shows all windows.
- The music card is narrower while there are no lyrics.

### Fixed

- Smooth works on Windows 10 now. Before, the taskbar went away and no bar came.
- If Smooth ever cannot draw its bar, it gives the taskbar back after a few seconds and tells you why.
- In Alt+Tab with 3D cards the mouse wheel turns the cards wherever the pointer is. Before, it could move the page underneath.

## 0.11.1

### Fixed

- Smooth no longer stops with "Entry Point Not Found" when it is started on Windows 10. It is still made for Windows 11, so some things may look different there.

## 0.11.0

### New

- Wallpapers: seven still ones and sixteen that move, drawn by Smooth. Choose one under *Settings, Wallpaper*. *None* brings your own picture back.
- The live wallpapers can follow the mouse and the music. Switch on *React to the mouse* and *React to music* on the same page, where you also set the frame rate. They rest while windows or a game cover them, and on battery unless you switch on *Move on battery*.
- Islands can be on the left, in the middle or on the right of the bar. Drag them there, or choose under *Settings, Islands*. *As in Windows* under *Settings, Bar* puts Start and the apps on the left and the clock on the right, and *Lock the layout* keeps everything in its place.
- With several screens, each can have its own bar: none at all, hidden in its own way, or with fewer islands. Choose the screen at the top of *Settings, Bar* and *Settings, Islands*.
- *Settings, Bar* sets how far the bar is from the edge, puts a strip of glass behind it, and can leave a thin line where it hides.
- Quick settings have a page of their own, *Settings, Quick settings*, to choose the tiles and their order. New tiles are the dark mode of Windows, *Battery saver* and *Mute microphones*. VPN and airplane mode are now switched right there.
- The Bluetooth list in quick settings shows how full headphones, mice, keyboards and controllers are, and connects headphones and speakers.
- The language of the keyboard stands beside the clock as soon as you have more than one. A click lists them all. *Settings, Islands, Keyboard language* changes that, and *Name it in the pill* there takes the place of the old switch under *Notifications*.
- The clock can show seconds and other dates, and you choose the symbols beside it, under *Settings, Islands*.
- Drag a file onto an app on the bar and wait: its window comes forward, so that you can drop the file there.
- Pointing at a preview can show the window whole. Switch on *Peek at windows* under *Settings, Apps and windows*. Windows that stay out of the taskbar can be shown there too.
- Settings can be saved in a file and loaded from one, under *Settings, Privacy*.
- The pill can show every new song for a moment. Switch it on under *Settings, Home panel, Music*.
- Music can have an island of its own, with the cover, the title and moving waves. A click opens a card in the colours of the cover, with the player and, if you switch them on, large lyrics that follow the song. Click a line to jump there, if the player allows it. Choose its place under *Settings, Islands, Music*. The pill and the home panel then leave the music to it.
- YouTube Shorts, Instagram Reels and TikTok: with *Smooth scrolling* on, one turn of the wheel is one video, slow or fast. Keep turning and the videos go on one at a time. Open comments on the right scroll as usual. Made for Chrome, Edge, Brave and browsers like them, not for Firefox or sites installed as apps. For this, Smooth reads the address bar of the browser while you turn the wheel over it. The address stays on your computer and is not saved.
- Right click an island and choose *Hide from the bar*. *What is on the bar* in the same menu brings it back.
- Hibernate is in the power menu where Windows offers it, and Shift with Restart opens the recovery options.
- There is a version for ARM processors, `smooth-arm64.exe`, and *Settings, General, Install Smooth* puts Smooth among your apps.

### Better

- Search forgives one wrong letter, takes names without their accents, and puts first what you chose for the same letters before. It also finds programs that are only on your desktop, and tools of Windows such as Device Manager.
- Dragging windows of Smooth, cards and sliders keeps step with the refresh rate of the screen.
- Alt+Tab lists windows by when you last used them.
- The card of the music island also shows lyrics that have no times, as plain text, and says so when a song has none.
- The size is a slider from 70 to 150 %, under *Settings, General*.
- Events and to-dos understand dates such as "Dentist 5 January", in every language.
- The settings have new pages: *Islands*, *Apps and windows* and *Quick settings*. What was under *Bar* before is partly there now.

### Fixed

- Smooth could keep one core of the processor busy all the time after windows had been minimised. It rests again.
- Smooth no longer keeps Windows writing to the disk while there are notifications.
- Settings, to-dos and the clipboard list are no longer lost when another program holds their file.
- The Windows key opens our Start also over a game or a program that runs as administrator.
- Smooth starts on a fresh Windows, without anything else to install.

## 0.10.0

- New launcher: one field in the middle of the screen for apps, files, settings and sums. Alt+Space opens it. `> ipconfig` runs a command in a terminal, Ctrl+Enter runs it as administrator, and the up arrow brings back earlier ones. Names and paths such as `regedit` or `%appdata%` open too. Under *Settings, Shortcuts, Launcher* you can switch it off or take Ctrl+Space, which programs that need it themselves keep. The shortcut is off in games.
- With several monitors, dragging a widget on one bar no longer moves the same widget on the others.

## 0.9.0

- New widget for the bar with two buttons: one mutes every microphone, one mutes the sound. A muted one is red and crossed out. Add it under *Settings, Bar, Islands*, *Microphone and sound*.
- The file search in Start can sort and narrow down: by date, size, type, folder and drive. Type `type:picture changed:week sort:new`, `size:>1gb` or `in:Documents not:backup`, with or without other words. *Settings, Start and search, Filter buttons* adds buttons for it under the search field.
- Islands of the bar can share one capsule: drop one onto another to join them, and drag it out to separate it. Switch it on under *Settings, Bar, Merge islands*.
- Smooth can show the language of the keyboard for a moment when you switch it, with Win and Space or any other shortcut. Switch it on under *Settings, Notifications*.
- Alarms can be named and renamed. Click an alarm and type its name above the days.
- All pages of the settings scroll smoothly, not only the page *Scrolling*. It follows the switch *Scroll smoothly*.

## 0.8.1

- The limits of Claude are right again. Once *Claude Code* is chosen under *Settings, AI limits*, Smooth asks it for them every ten minutes, and again when you open the panel. That uses nothing of your plan. Before, the numbers could be hours old.
- A session of Claude is no longer shown as full only because the last known number is old.

## 0.8.0

### New

- Windows can be drawn into the bar like a genie when you minimise them, and come out of it again when you open them. Choose *Genie* under *Settings, Appearance, Motion, Minimise effect*, with a speed of its own. Off until you do. A click on the bar also plays it for a window that is open behind another.
- A gear on the bar opens the settings and closes them again. Turn on *Settings* under *Settings, Bar, Islands*.
- Devices can be left out of the device charge: click the crossed out eye beside one. *Show again* under *Settings, Bar, Islands* brings it back.
- A click on a notification of Claude opens the session it is about.
- The 3D cards of Alt+Tab have a thin outline around the chosen window, and slide on a little when you move through them.

### Better

- Panels open and close more smoothly with the *Liquid* background, because the glass is blurred once for all of them.
- Sliders in the settings follow the mouse without a stutter. *Tint*, *Blur*, *Edge*, *Colour fringe*, *Stretch* and the icon size show their effect when you pause or let go.
- The speeds are plain sliders with their value in percent, and the waits show their milliseconds. They no longer stick at certain places.

### Fixed

- The bar no longer closes and opens over and over while *Keep space for the bar* is on.
- The bar no longer stops taking clicks now and then.
- An app that Windows knows by two shortcuts, as some browsers do, no longer gets two icons on the bar.
- Window previews no longer show a strip of the invisible border.

## 0.7.0

### New

- Spaces keep the windows you have open as a set and bring them back in their places, on every screen. Save one under *Settings, Spaces*, and open it with Alt and its number, by typing its name in Start, or from the bar once you switch on *Spaces* under *Settings, Bar, Islands*. A space can also arrange its windows in halves, thirds, quarters or one large and two small. It opens the apps, not the files that were in them.
- Smooth can open your apps again after a restart, in their old places. *Settings, Spaces, Open apps again after a restart* has *Ask* and *Always*. It is off until you choose one, and unsaved work does not come back.
- Windows can be arranged side by side: with Alt+0 on the screen you are on, or by themselves whenever one opens or closes. Both are off until you switch them on under *Settings, Spaces, Tiling*, where you also choose the layout, the gap, the screens and the apps to leave out.
- Six tools: a stopwatch with laps, a calculator, notes with checklists, notebooks and reminders, habits, subscriptions with their cost per month, and mail. Put them in the home panel under *Settings, Home panel, Tools*, or on the bar under *Settings, Bar, Islands*. They are off until you do.
- Your mail in one list: read it, mark it as read or unread, and get told when something new comes. Add a mailbox under *Settings, Weather and accounts, Mail* with an app password, which Windows keeps. You cannot write, answer or delete there, and Outlook.com and Microsoft 365 do not work. Login codes that come by mail are offered like all others.
- Your Android phone can join in, through the free app KDE Connect: its notifications with replies and buttons, files both ways, its charge, and who is calling, with a button that silences it. Off until you switch it on under *Settings, Phone*.
- A call on this computer can show in the pill, with the app, the time and a button that mutes the microphone in Windows. Off until you switch on *Show calls* under *Settings, Notifications*, where you also choose the apps.
- Lyrics move along with the song in the home panel. They come from lrclib.net, which gets the title, artist, album and length of the song. Off until you switch them on under *Settings, Home panel*.
- The player has four looks: *Classic* as before, *Waves*, *Picture* and *Compact*, under *Settings, Home panel, Player*.
- Alt+Tab can show the windows as *3D cards*, under *Settings, Appearance, Look of Alt+Tab*. The card under the pointer lifts, a click switches to it, a middle click closes it, and the wheel turns the cards. You can also pull them with the mouse and let them run on. *Pull* sets how far they go, and all the way left turns that off.
- Speed is a slider now, from relaxed to at once. Alt+Tab, panels, menus, the bar, notifications and previews can each have a speed of their own, and you choose how long Alt+Tab, the bar and the previews wait. All of it is under *Settings, Appearance, Motion*.
- You choose the tiles in quick settings: *Settings, Bar, Quick settings, Tiles*. New ones are the hotspot, VPN, airplane mode and recording the screen. The hotspot is switched right there, the others open what Windows has for them.
- The settings have a search. Type a word at the top left, and click what you find to go straight to it.
- Turn the wheel over an app on the bar to change the volume of that app alone, or over the volume in quick settings to change that of the computer.
- A right click on an empty spot of the desktop can open a menu of Smooth. Off until you switch it on under *Settings, Appearance, Desktop*.
- Three mouse pointers in the colours of your theme, up to three times as large, under *Settings, Appearance, Mouse pointer*. The one of Windows comes back as soon as you switch them off or Smooth ends.

### Better

- Alt+Tab opens sooner.
- Brightness, volume and the sliders in the settings show their value.
- When a window closes in Alt+Tab or in a preview, the view keeps its size while you are in it.

### Fixed

- Islands on the bar can be moved while a panel is open, and the pill can be moved too.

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

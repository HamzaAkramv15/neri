[English](ICONS.md) · Русский

# Линейные значки

Линейный набор значков — собственный набор Neri: около 160 значков, нарисованных для этого проекта как компактные векторные данные, штрих 1,5 px на 16 px, скруглённые концы и углы. Его использует вид Orbit; вид `hybrid` оставляет пиксельные значки, они остаются отдельным стилем. Ничего из другого набора значков сюда не скопировано. Данные — `shell/px/src/lineicons.txt` (около 12 КБ, одна строка на значок), код рисования — `shell/px/src/vicon.rs`.

## Настройка стиля

`iconStyle` — `""` (по виду: линейные у Orbit и нейтрального, пиксельные у остальных), `line` или `pixel`; такая же кнопка есть в настройках → вид и в настройках → бар. `normal`, прежнее имя гладких векторных значков, читается как `line`. Значок, которого нет в линейном наборе, рисуется пиксельным, так что нехватка линейного значка не оставляет дыру.

## Центровка и аудит

Каждый значок сдвигается целыми пикселями так, чтобы его чернила стояли посередине поля при том размере, в каком он рисуется (штрихи привязываются к пикселям для каждого значка и размера, и при 18 или 20 px это раньше уводило значок на пиксель). Полпикселя остаётся: нечётная ширина в чётном поле лучше не получится. Несколько значков центруются по весу, а не по рамке (треугольник «играть», указатель, динамик с меньшим числом волн, планка памяти, полоса «свернуть в заголовок»); их смещения лежат в таблице `vicon::OPTICAL`, рядом с каждым причина. Прямые штрихи стоят по центрам пикселей (x.5), у точек два радиуса (0,9 и 1,2). `cargo run --release -p neri-px --example icon_audit` рисует каждый значок при 14, 16, 18, 20, 22, 24, 28, 32 и 48 px и печатает нарушителей; `... -- sheet OUT.png РАЗМЕР УВЕЛИЧЕНИЕ [имена]` пишет увеличенную сетку для просмотра.

## Виды значков бара

Модули бара рисуют те же значки в девяти видах (`barIconStyle` для всего бара, `barIconStyles` для отдельного модуля; настройки → бар → вид показывают каждый вид на значках самого бара): `line` (штрих 1,5 px), `bold` (2 px), `filled` (сплошные фигуры, открытые штрихи прорезают их), `capsule` (малый линейный значок в кольце), `badge` (значок вырезан из сплошного круга), `tile` (вырезан из скруглённого квадрата), `tinted` (средний штрих, свой цвет у каждого вида значка на тёмных плашках), `dot` (значок поменьше с точкой состояния в углу) и `pixel` (битмапы 7×7). Уровни (палочки Wi-Fi, волны звука, заряд батареи) видны в каждом виде. Каждый вид рисуется цветом, который выбрал модуль, так что порог 3:1 для значков остаётся. Значок за значком: `barIconStyles` выбирает вид одного значка, так что Wi-Fi может быть из одного вида, а Bluetooth из другого; настройки → бар → вид показывают каждый значок в каждом виде, а «сохранить как мой набор» хранит смесь JSON-файлом в `~/.config/neri/iconpacks` (отправь другу или положи чужой в папку). `iconStyle` по-прежнему отвечает за панели и служит бару, пока вид не выбран.

## Как рисуется значок

Каждая строка данных — `name,alias,alias ops`, операции разделены `;`. Сетка — 16 единиц; штрихи ставятся по центру на `x.5`, поэтому на 16 px линия — один плотный ряд пикселей и мягкая четверть с каждой стороны.

- `l x y x y ...`: открытая ломаная (штрих, круглые концы и углы).
- `g x y x y ...`: замкнутый контур многоугольника.
- `c cx cy r`: кольцо; `d cx cy r`: залитая точка.
- `a cx cy r a0 a1`: дуга в градусах по часовой стрелке от трёх часов.
- `r x y w h rad`: контур скруглённого прямоугольника; `f x y w h rad`: залитый скруглённый прямоугольник.

Растр считается по расстоянию до фигур, поэтому края гладкие на любом размере. Координата, кратная 0,5, привязывается к сетке пикселей нужного размера (к центру пикселя, а с 19 px, когда штрих в два пикселя, — к границе пикселя); любая другая координата остаётся где есть. Штрих — 1,5 единицы из 16 и не тоньше 1,2 px, поэтому у значков в 12 px линия остаётся. Всё считается в пикселях устройства, поэтому дробный масштаб (1,25, 1,5) даёт чёткий значок в 15, 17 или 21 px, а не растянутый. Внутри квадрата у значка запас в полединицы.

## Как пользоваться

`Canvas::icon_px(name, x, y, size, colour)` рисует любой размер в px; `Canvas::icon(name, x, y, cell, colour)` значит то же, что раньше (значок из клеток 7 x 7, `7 * cell` px). В линейном стиле оба сначала спрашивают линейный набор и при отсутствии берут пиксельный значок. Цвета берутся из ролей: `Roles::icon()` (второй цвет текста, спокойные значки), `Roles::icon_active()` (акцент) и `Roles::icon_ink(colour)` поднимают любой цвет до 3:1 на обоих фонах. Роли и так дают тексту 10:1, второму тексту 5:1 и акценту 4,6:1, поэтому значок цветом роли всегда выше порога 3:1 на светлых, тёмных и пёстрых обоях (подложка под значками сохраняется, см. `Theme::scrim_for`).

## Значки

- **Управление, стрелки и файлы:** `plus`; `min`, `minus`; `close`, `x`; `check`; `max`; `restore`; `menu`; `dots`, `overflow`; `drag`, `drag-handle`; `search`; `gear`, `settings`; `left`, `chevron-left`; `right`, `chevron-right`; `up`, `chevron-up`; `down`, `chevron-down`; `arrow-left`; `arrow-right`; `arrow-up`; `arrow-down`; `arrow`; `external`; `send`; `stop`; `copy`; `trash`; `pin`; `star`; `eye`; `eye-off`; `edit`, `pen`; `refresh`; `file`; `folder`; `image`; `clipboard`; `link`; `code`; `braces`.
- **Окна и инструменты:** `float`; `tile`; `top`; `shade`; `window`; `screen`, `monitor`; `sticky`; `term`; `rect`; `fit`; `full`; `crop`; `one`; `zoomin`; `zoomout`; `rotl`; `rotr`; `fliph`; `redo`; `save`; `slides`; `keys`, `keyboard`; `cursor`; `mosaic`; `marker`; `count`; `text`; `calc`; `qr`; `grid`; `layout`, `panel`.
- **Состояние, система и погода:** `power`; `reboot`, `restart`; `moon`, `sleep`; `exit`, `logout`; `lock`; `unlock`; `user`; `bolt`, `zap`, `run`; `leaf`; `drop`; `sun`; `brightness`; `coffee`; `clock`; `cal`, `calendar`; `timer`, `pomodoro`; `alarm`; `about`, `info`; `warning`; `error`; `success`; `chart`, `activity`; `gauge`; `bars`.
- **Сеть, звук и медиа:** `wifi`; `wifi-off`; `bt`, `bluetooth`; `net`; `lan`; `cloud`; `cloudsun`; `rain`; `snow`; `storm`; `fog`; `speaker`, `volume-high`; `volume-mid`; `volume-low`; `mute`, `volume-mute`; `mic`; `mic-off`; `bell`; `bell-off`, `bellx`, `dnd`; `music`; `play`; `pause`; `next`; `prev`; `shuffle`; `repeat`; `lyrics`; `equaliser`, `equalizer`; `cover`, `disc`; `play-disc`; `camera`; `video`.
- **Железо, программы и остальное:** `cpu`; `gpu`, `chip`; `ram`; `temp`, `thermometer`; `disk`; `network`, `globe`; `notes`; `tasks`; `mouse-pointer`; `translate`; `palette`; `wallpaper`; `home`; `heart`; `history`; `download`; `upload`; `filter`; `tag`; `shield`; `key`; `usb`; `print`; `battery`; `battery-charging`; `minus-circle`; `plus-circle`; `flag`; `bookmark`; `mail`; `chat`; `phone`; `target`; `sliders`; `sparkle`.

У каждого пиксельного значка теперь есть линейный, поэтому список имён, которые падают на пиксели, пуст (`PIXEL_ONLY` в `vicon.rs`; тест проверяет его и находит каждое имя значка, которое просит исходный код). Имя, которого нет ни в одной таблице, ничего не рисует.

## Состояния и движение

Значок можно рисовать в состоянии: `St { level, swing }` (`vicon::coverage_st`, `Canvas::icon_st`). `level` (0..1) показывает волны громкости `speaker` / `volume-mid`, полоски `wifi` (точка остаётся) и заливку `battery`; `swing` поворачивает значок вокруг верхней точки, в градусах (колокольчик). Оболочка двигает их только через общий модуль движения: `Motion::level` плавно меняет уровень за быстрый токен (140 мс, out-cubic), `Motion::ring` даёт затухающее качание колокольчика (540 мс, ключи 14, -11, 8, -5, 2, 0 градусов); при «уменьшить движение» оба равны 0 мс и подчиняются настройке скорости (`shell/src/iconmotion.rs` хранит состояние каждого значка). Значок громкости в панели плавно меняет волны при смене громкости, колокольчик звенит при новом уведомлении. Увеличение при наведении и нажатии у кнопок со значками — `Motion::button_scale` (1,08 и 0,88), как у всех кнопок.

## Центровка

Все значки ставит один помощник: `vicon::centre(outer, inner)` (лишний пиксель при нечётной разнице уходит вправо и вниз). Им пользуются `Canvas::icon_in`, `Canvas::icon_st` и кольцевые кнопки панели, поэтому значок стоит в одном и том же целом пикселе в кольце, плитке и строке списка. Чернила значка лежат по центру сетки 16 (проверено в 16, 20, 24 и 32 px; `shade` и `volume-low` — два намеренных исключения).

## Поверхности

| Поверхность | Значки |
| --- | --- |
| Панель | clock, cal, wifi, wifi-off, lan, bt, speaker, volume-mid, volume-low, mute, mic, mic-off, bell, bell-off, battery, battery-charging, chevron-right, overflow, keys, brightness |
| Пункт управления | wifi, bt, mic, bell-off, brightness, speaker, mute, moon, coffee, gear, chevron-right, home, cal, activity, power, sleep, reboot, timer, lock, logout |
| Боковая панель настроек | grid (обзор), activity (система), palette (оформление), layout (панель), play-disc (плеер), bell, keys, screen (экраны), mouse-pointer, wallpaper, braces (виджеты), zap (анимации), translate (язык), about, gear |
| Уведомления | bell, bell-off, close, check, image, chat, mail, download, warning, error, success, info |
| Лаунчер | search, calc, term, folder, file, clipboard, window, gear, power, link, star, history |
| Буфер обмена | clipboard, image, text, trash, search, copy, pin, eye, close, filter |
| Меню питания | lock, sleep, reboot, power, logout, user |
| Виджеты | cpu, gpu, ram, temp, disk, network, timer, notes, tasks, sun, cloud, rain, cal, music, bars, download, upload, battery, clock |
| Док и окна | close, min, max, restore, float, tile, pin, plus, menu, dots, term, folder |
| Медиа | prev, play, pause, next, shuffle, repeat, lyrics, equaliser, cover, speaker, music |

Таблицу держит верной тест `every_surface_has_its_glyphs`. `neri-shell shot icons:scales` рисует 48 основных значков в 14 и 16 px так, как их делают масштабы 1,0, 1,25, 1,5 и 2,0 (14, 18, 21, 28 и 16, 20, 24, 32 физических px), один к одному, для сравнений с увеличением 4x в `compare/icons/`.

## Картинка и тесты

`neri-shell shot icons:line` и `neri-shell shot icons:line-light` рисуют каждый значок в 22, 16, 14 и 12 px, полосу размеров и линейный стиль рядом с пиксельным в цветах ролей. Тесты — в `vicon.rs` (границы геометрии, размеры от 12 до 44 в том числе дробные, толщина штриха, каждое имя находится) и `tokens.rs` (порог 3:1 у `icon_ink`).

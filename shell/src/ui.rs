// Действия панелей шелла. Сам немедленный UI (кнопки, поля, зоны) — общий, в neri-px:
// им же рисуют файловый менеджер и диалоги.

pub use neri_px::ui::{Cur, Field, Tone};

pub type Ui<'a, 'b> = neri_px::ui::Ui<'a, 'b, Act>;
pub type Zone = neri_px::ui::Zone<Act>;

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// глушит клики (фон панели)
    Block,
    CloseModal,
    // бар
    Launcher,
    Power,
    Settings,
    Ws(u64),
    Task(u64),
    Tray(String),
    Mode,
    Kb,
    Popup(&'static str),
    // лаунчер
    LRun(usize),
    LBack,
    /// the clipboard window: an operation (clipui.rs OP_*) and a row
    Clip(u8, usize),
    /// the Games hub: an operation (gamehub.rs OP_*) and a game or a row
    Hub(u8, usize),
    // питание
    PowerDo(usize),
    // настройки
    STab(&'static str),
    /// первая настройка (welcome.rs): шаг, назад/дальше, язык, стиль, модуль, установка, niri, чужая программа
    WStep(usize),
    WBack,
    WNext,
    WLang(&'static str),
    WPlain(bool),
    WMod(usize),
    WInstall,
    WNiri(&'static str),
    WOther(usize),
    /// «все настройки» шага: номер вкладки, u8::MAX — обратно к шагу
    WMore(u8),
    /// выбор на странице мастера: что именно, см. wizpages::set
    WSet(&'static str),
    /// вопрос при закрытии мастера: 0 — продолжить, 1 — закрыть и вернуться позже, 2 — больше не показывать
    WLeave(u8),
    /// настройки → вид: набор значков / курсоров по номеру карточки (iconsets.rs)
    SIconSet(usize),
    SCursorSet(usize),
    /// колесо над содержимым вкладки и над списком вкладок
    SScroll,
    SSideScroll,
    SPreset(usize),
    SBool(&'static str),
    /// красная точка записи экрана в баре: остановить запись
    RecordStop,
    /// окно настроек: отменить последнее изменение
    SettingsUndo,
    /// регулятор железа (hw.rs): провайдер и элемент — следующее значение по кругу
    HwCycle(&'static str, &'static str),
    /// настройки → цвет → программы: красить ли эту программу (config::THEME_APPS)
    SThemeApp(&'static str),
    /// свой шаблон, изменённый руками, — перезаписать (#27)
    STplForce(usize),
    /// свой шаблон: включить или выключить (#31, templatesOff)
    STplToggle(usize),
    /// готовый шаблон из каталога (catalog.rs) — в свои
    STplAdd(usize),
    SSlider(&'static str, f32, f32, i32),
    SCycle(&'static str),
    /// настройки → шрифты: открыть список всех семейств системы для этого поля
    SFontOpen(&'static str),
    /// выбрать семейство из списка (номер в отфильтрованном списке, см. fonttab::choices)
    SFontPick(usize),
    /// назад из списка шрифтов
    SFontClose,
    /// место на схеме экрана: бар (bar_pos), карточки уведомлений (notif_pos), OSD (osd_pos) — сразу значение
    SPlace(&'static str, &'static str),
    /// настройки → анимации: группа (config::ANIM_GROUPS) и что в ней менять (animtab.rs)
    SAnim(u8, u8),
    /// число в пикселях (config::NUMS): на шаг вниз (-1) или вверх (+1); колесо — тоже
    SNum(&'static str, i32),
    /// вкладка «обновления»: выбрать, куда откатиться («prev» — прошлая сборка, иначе версия)
    UpdSel(String),
    /// шторка для трансляций: опустить / поднять
    Curtain,
    /// вкладка «обои» (wall.rs)
    SWall(&'static str),
    /// выбор обоев (walls.rs): клетка, колесо над сеткой, другая папка, другой файл, назад
    WallPick(usize),
    /// the deck's colour roles: a swatch of the picture, which role, swap, undo, reset, the filter by colour (wallroles.rs)
    WallRole(crate::wallroles::RoleAct),
    /// колода обоев: следующий режим палитры
    WallMode,
    /// колода обоев: карта вперёд (примерка на столе)
    WallFront(usize),
    CheatScroll,
    GalleryScroll,
    /// the confirm card (ask.rs): the destructive button, the safe button (and a click outside the card)
    AskYes,
    AskNo,
    WallsDir,
    WallsFile,
    WallsBack,
    /// модуль бара во вкладке «бар»: тащить (сторона, индекс), новый, убрать
    SModDrag(usize, usize),
    SModNew(String),
    /// щелчок по модулю-скрипту: его команда
    Plug(String),
    NightToggle,
    CaffeineToggle,
    /// плитка панели управления (control.rs): левый щелчок — её действие с ожиданием результата, правый — её настройки
    Tile(&'static str),
    /// the Orbits / List switch of the Bluetooth and Wi-Fi drop-downs (Orbit look)
    PopView(bool),
    ReplySend,
    SModDel(usize, usize),
    /// свои темы: применить, удалить (themetab.rs)
    STheme(usize),
    SThemeDel(usize),
    SWidgetAdd(&'static str),
    /// дизайны бара (barlib.rs): применить / сохранить текущий как новый / копия / изменить (записать текущий вид) / убрать / вернуть прежний
    SBarDesign(usize),
    SBarSave,
    SBarRename(usize),
    SBarDup(usize),
    SBarUpdate(usize),
    SBarDel(usize),
    SBarBack,
    /// выемка бара: открыть или закрыть карточку (при открытии по щелчку) и выбрать вкладку
    NotchToggle,
    NotchTab(usize),
    /// модуль бара тянут мышью в режиме «свободно»
    BarFree(&'static str),
    /// добавить виджет вида с выбранным дизайном (встроенный дизайн из галереи)
    SWidgetAddD(&'static str, &'static str),
    /// свой дизайн из библиотеки (widgetlib.rs): добавить на стол / убрать
    SDesignAdd(usize),
    SDesignDel(usize),
    /// стиль подложек виджетов (widgetpanel::STYLES)
    SPanelStyle(&'static str),
    /// отделка виджетов (widgetpanel::LOOKS)
    SPanelLook(&'static str),
    /// применить раскладку виджетов номер N из `layouts::all()`
    SLayout(usize),
    /// сохранить текущие виджеты как свою раскладку
    SLayoutSave,
    /// вернуть виджеты и вид, как были до последней раскладки
    SLayoutRestore,
    /// готовый скрипт виджетом: кладёт его в папку скриптов (если нет) и добавляет виджет «скрипт» с ним
    SWidgetAddScript(&'static str),
    /// запись автозапуска по номеру в списке startup::entries
    SStartup(usize),
    SWidgetDel(u32),
    /// the games page: start, next preset, next card for the game at this place of the list
    GamePlay(usize),
    GamePreset(usize),
    GameCard(usize),
    /// open or close the settings of the game at this place of the list
    GameOpen(usize),
    /// the next value of one setting (its key) of the open game
    GameSet(&'static str),
    SWidgetOpt(u32, &'static str),
    /// move a widget by (dx, dy) px from the settings page
    SWidgetNudge(u32, i32, i32),
    SWidgetSel(u32),
    SEdit,
    SResetPos,
    /// страница «изменённое»: вернуть заводское значение одного ключа файла настроек
    SResetKey(String),
    SField(&'static str),
    // меню
    Menu(usize),
    MenuBack,
    // всплывашки
    CalMonth(i32),
    VolSlider,
    /// панель управления (control.rs): вертикальные ползунки громкости и яркости
    CtlVol,
    CtlBright,
    /// the Control Center's horizontal brightness slider (Orbit look)
    CtlBrightH,
    /// пустое место бара: ПКМ — панель управления
    BarBg,
    /// запереть экран сейчас (плитка панели)
    LockNow,
    /// настройки → бар: плитка панели управления вкл-выкл
    SCtlTile(&'static str),
    VolMute,
    Sink(String),
    /// разъём выхода (выход, разъём): колонки или наушники одной карты
    SinkPort(String, String),
    /// микрофон по умолчанию (всплывашка звука, #10)
    Source(String),
    MicSlider,
    MicMute,
    AppVol(u32),
    AppMute(u32),
    MediaPlay,
    /// перемешивание вкл/выкл (BN3)
    MediaShuffle,
    /// повтор по кругу: нет → список → трек
    MediaLoop,
    MediaNext,
    MediaPrev,
    /// перемотка по полосе позиции (тянуть; сама перемотка — при отпускании)
    MediaSeek,
    /// вид всплывашки музыки — следующий (#13)
    MediaView,
    /// шапка всплывашки музыки: другой плеер (#24)
    MediaPlayer,
    Wifi(bool),
    WifiNet(String),
    WifiRescan,
    NetEditor,
    /// Settings > network: one action of netx.rs (saved networks, airplane mode, hotspot, VPN, metered)
    Net(crate::netx::NetOp),
    /// ask «forget this network?» (its uuid), and take the question back
    NetForgetAsk(String),
    /// the Privacy page: switch one permission of a script (the script's name, "net" / "sys" / "read:PATH" / "write:PATH")
    ScriptGrant(String, String),
    /// the History page: undo this journal entry
    JournalUndo(u64),
    BtPower(bool),
    BtDev(String),
    /// телефон (KDE Connect): позвонить, сопрячь; id устройства
    PhoneRing(String),
    PhonePair(String),
    BtScan,
    /// забыть сопряжённое устройство (#36)
    BtForget(String),
    /// настройки → bluetooth: все устройства (#36)
    BtSettings,
    /// закрыть всплывашку и открыть вкладку настроек (панель управления → «настроить бар»)
    OpenTab(&'static str),
    /// остановить трансляцию PipeWire (сеанс niri)
    CastStop(u64),
    /// щелчком по окну спрятать его программу из трансляций (или вернуть)
    CastPick,
    /// полный менеджер bluetooth (blueman или bluetoothctl в терминале)
    BtManager,
    Dnd,
    NotifClear,
    NotifDel(u32),
    /// история уведомлений: развернуть или свернуть группу программы / убрать группу целиком
    NotifGroup(String),
    NotifGroupDel(String),
    NotifAction(u32, String),
    /// the inline reply field of a toast card (a click puts the keyboard on it) and its send button
    NotifReplyField(u32),
    NotifReplySend(u32),
    NotifClick(u32),
    /// the island pill, clicked: drops its card or folds it (notifDropOn = click)
    PillExpand,
    /// the island's hover buttons: remind later (10 min) and dismiss
    NotifSnooze(u32),
    /// the tiny arrow on a history row: show or hide the whole message
    NotifDetail(u32),
    /// unfold or fold the cards behind the newest ones in a long stack of toasts
    NotifMore,
    /// заглушить программу этой записи (из центра)
    NotifMute(u32),
    /// copy the title and text of this card to the clipboard
    NotifCopy(u32),
    NotifDismiss(u32),
    Pavu,
    /// open Neri Monitor on a page (`--page`): processes, cpu, memory, sensors, overview ...
    SysMon(&'static str),
    // заголовки окон
    TDrag(u64),
    /// запись окна на панели задач (desk/taskbar.rs)
    TbWin(u64),
    /// закреплённая программа дока на панели задач: номер в `dock::items`
    TbPin(usize),
    /// кнопка запуска на панели задач: левая — список всех программ, правая — поиск (desk/taskbar.rs)
    TbStart,
    /// меню «пуск»: программа (id .desktop; правая кнопка закрепляет в доке), вкладка «все программы», кнопка питания, прокрутка списка (desk/start.rs)
    StartApp(String),
    StartAll(bool),
    /// список «все программы»: по алфавиту или по разделам
    StartOrder,
    StartPow(&'static str),
    StartScroll,
    /// область у правого края панели задач: всплывашка (tray, control, cal), «показать стол» (desk/tray.rs)
    TbPop(&'static str),
    TbShow,
    /// значок рабочего стола (индекс в порядке показа), пустое место стола, «создать папку стола» (desk/icons.rs)
    DIco(usize),
    DIcoBg,
    DIcoMake,
    /// карточка Alt+Tab шелла и вкладка вида (desk/switcher.rs)
    SwPick(usize),
    SwMode(bool),
    /// строка списка окон над записью панели задач: вперёд, закрыть (desk/tbhover.rs)
    TbPick(u64),
    TbCloseWin(u64),
    TMin(u64),
    TMax(u64),
    /// клетка раскладки в плашке над «развернуть»: окно, раскладка, зона (desk/flyout.rs)
    FlyPick(u64, u8, u8),
    TClose(u64),
    /// угол плавающего окна на «столе»: тянуть — размер
    TSize(u64),
    /// заголовок окна настроек: тянуть — окно едет
    MDrag,
    // виджеты
    WDrag(u32),
    /// ручка размера виджета в режиме расстановки
    /// ручка размера: виджет и стороны (1 — левая, 2 — правая, 4 — верхняя, 8 — нижняя)
    WResize(u32, u8),
    WMenu(u32),
    EditDone,
    /// включить режим правки стола (плитка «правка» панели управления)
    EditStart,
    DockItem(usize),
    DockLauncher,
    /// фон дока: правый щелчок — «настроить это» (CU3)
    DockBg,
    DockTrash,
    DockPin(String, i32),
    LockField,
    /// the round arrow of the Orbit lock field: the same as Enter
    LockSubmit,
    /// the eye in the Orbit lock field: show or hide what is typed
    LockPeek,
    Prof(String),
    Disp(&'static str),
    DispSel(usize),
    DispDrag(usize),
    // клавиши (keys.rs)
    KeyCat(&'static str),
    KeyRec(String),
    KeyReset(String),
    KeyDel(usize),
    KeyAdd,
    /// the keys page: open the launcher to pick an application for a new shortcut
    KeyAddApp,
    /// the keys page: show or hide the form of a custom command
    KeyAddCmd,
    /// the grouped view: fold or unfold a group
    KeyFold(&'static str),
    KeyScroll,
    /// the colour picker: a part of it (drag parts are in `is_drag`), and the buttons of a colour field
    CPick(neri_px::colourpick::Part),
    CPickOpen(&'static str),
    CPickReset(&'static str),
    /// the eyedropper layer was clicked
    EyePick,
}

impl Act {
    /// ключ настройки, которую строка меняет (для отметки «не заводская» и сброса правым щелчком)
    pub fn setting_key(&self) -> Option<&'static str> {
        match self {
            Act::SBool(k) | Act::SCycle(k) | Act::SSlider(k, ..) | Act::SPlace(k, _) => Some(k),
            _ => None,
        }
    }

    pub fn is_drag(&self) -> bool {
        use neri_px::colourpick::Part;
        matches!(self, Act::CPick(Part::Square | Part::Hue | Part::Alpha | Part::Chan(_))) || matches!(self, Act::DIco(_) | Act::SSlider(..) | Act::VolSlider | Act::CtlVol | Act::CtlBright | Act::CtlBrightH | Act::MicSlider | Act::AppVol(_) | Act::MediaSeek | Act::TDrag(_) | Act::TSize(_) | Act::MDrag | Act::WDrag(_) | Act::BarFree(_) | Act::WResize(..) | Act::DispDrag(_) | Act::DockItem(_) | Act::SModDrag(..) | Act::SModNew(_))
    }
}

impl neri_px::ui::Action for Act {
    fn block() -> Self {
        Act::Block
    }
}

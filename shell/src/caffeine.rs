// Кофе: пока включён, экран не гаснет и не запирается по бездействию, а система не засыпает сама.
// Две половины: шелл не выполняет свои «простой → запереть / погасить экран» (wayland.rs, Idled), а у
// logind берётся блокировка «idle:sleep» (Inhibit … "block"): она не даёт ему самому усыпить машину
// по таймеру и держится, пока жива нить. Выключили (или вышло время) — нить отпускает блокировку,
// и шелл заводит таймеры простоя заново. Крышка ноутбука по-прежнему усыпляет и запирает: кофе —
// про простой, не про закрытый ноутбук в сумке. Включается из бара, плиткой панели управления,
// `neri caffeine on|off|toggle|N` (N минут). Включённое рукой переживает перезапуск шелла (state/caffeine.json): «пока не
// выключу» значит пока не выключишь, а не пока шелл не перезапустят; срок с остатком тоже. «Само» (полный экран) не помнится.
// i18n: inline pairs

use crate::app::{App, SKind};
use std::sync::mpsc;
use std::time::{Duration, Instant};
use zbus::blocking::Proxy;

#[derive(Default)]
pub struct Caffeine {
    pub on: bool,
    /// когда выключится сам (None — когда выключат)
    pub until: Option<Instant>,
    /// включено само (окно на весь экран), а не рукой: само же и выключится
    pub auto: bool,
    /// пока этот отправитель жив — нить держит блокировку logind; убрали — она отпускает
    hold: Option<mpsc::Sender<()>>,
    /// сохранённое состояние уже поднято после старта шелла
    restored: bool,
}

impl Caffeine {
    /// сколько осталось, мин (округлением вверх); None — без срока
    pub fn left_min(&self) -> Option<u64> {
        self.until.map(|t| t.saturating_duration_since(Instant::now()).as_secs().div_ceil(60))
    }
}

/// нить, что держит у logind блокировку простоя и сна, пока не придёт сигнал или не уйдёт отправитель
fn hold() -> mpsc::Sender<()> {
    let (tx, rx) = mpsc::channel::<()>();
    let _ = std::thread::Builder::new().name("caffeine".into()).spawn(move || {
        let fd = crate::net::system().and_then(|c| {
            let p = Proxy::new(&c, "org.freedesktop.login1", "/org/freedesktop/login1", "org.freedesktop.login1.Manager").ok()?;
            let m = p.call_method("Inhibit", &("idle:sleep", "Neri", crate::i18n::tr("кофе: не гасить экран и не засыпать"), "block")).ok()?;
            m.body().deserialize::<zbus::zvariant::OwnedFd>().ok()
        });
        // Err — отправитель ушёл (выключили или шелл завершился): отпускаем
        let _ = rx.recv();
        drop(fd);
    });
    tx
}

/// «30», «30m», «2h», «1h30m»-не-надо: минуты числом, с «m» или часы с «h»; 0 и мусор — None
#[derive(Debug, PartialEq)]
pub enum AutoStep {
    Start,
    Stop,
    Nothing,
}

/// решение автоматики: включить, выключить или оставить. `setting` — включена ли она, `full` — окно на весь экран,
/// `on` — кофе сейчас горит, `auto` — оно горит по её решению
pub fn auto_step(setting: bool, full: bool, on: bool, auto: bool) -> AutoStep {
    match (setting, full, on, auto) {
        // выключили автоматику, пока она держала кофе
        (false, _, true, true) => AutoStep::Stop,
        (false, ..) => AutoStep::Nothing,
        (true, true, false, _) => AutoStep::Start,
        // ушли с полного экрана — гасим только то, что включили сами
        (true, false, true, true) => AutoStep::Stop,
        _ => AutoStep::Nothing,
    }
}

/// файл с тем, что включено рукой: {"until": unix-секунды или null}; нет файла — кофе выключено
fn state_path() -> std::path::PathBuf {
    neri_px::paths::state_dir().join("caffeine.json")
}

/// что записать: None — ничего не помнить (выключено или включено само)
pub fn encode(on: bool, auto: bool, until_unix: Option<u64>) -> Option<String> {
    (on && !auto).then(|| serde_json::json!({ "until": until_unix }).to_string())
}

/// из файла — сколько минут осталось: Some(0) — без срока, Some(n) — ещё n минут, None — кофе не поднимать
/// (файла нет, мусор или срок уже вышел)
pub fn decode(text: &str, now: u64) -> Option<u32> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    match v.get("until")? {
        serde_json::Value::Null => Some(0),
        u => {
            let left = u.as_u64()?.checked_sub(now).filter(|s| *s > 0)?;
            Some(left.div_ceil(60).clamp(1, 24 * 60) as u32)
        }
    }
}

/// сроки правой кнопки, минуты; 0 — без срока
pub const PRESETS: [u32; 5] = [30, 60, 120, 240, 0];

/// что включить следующим: выключено — первый срок; идёт срок — ближайший больше остатка; без срока — выключить (None)
pub fn next_preset(on: bool, left: Option<u64>) -> Option<u32> {
    if !on {
        return Some(PRESETS[0]);
    }
    let left = left?;
    PRESETS.iter().copied().find(|&p| p != 0 && p as u64 > left).or(Some(0))
}

/// «30 мин» / «2 ч»
fn fmt_span(m: u32) -> String {
    if m >= 60 && m.is_multiple_of(60) { format!("{}h", m / 60) } else { format!("{m}m") }
}

pub fn parse_minutes(s: &str) -> Option<u32> {
    let s = s.trim();
    let (num, mult) = match s.strip_suffix('h') {
        Some(n) => (n, 60),
        None => (s.strip_suffix('m').unwrap_or(s), 1),
    };
    num.parse::<u32>().ok().filter(|n| *n > 0).map(|n| (n * mult).min(24 * 60))
}

impl App {
    /// включить (minutes = 0 — без срока) или выключить
    pub fn caffeine_set(&mut self, on: bool, minutes: u32) {
        let c = &mut self.st.caffeine;
        // любое включение и выключение рукой снимает «само»; автоматика ставит его после
        c.auto = false;
        if on {
            if c.hold.is_none() {
                c.hold = Some(hold());
            }
            c.on = true;
            c.until = (minutes > 0).then(|| Instant::now() + Duration::from_secs(minutes as u64 * 60));
        } else if c.on {
            c.on = false;
            c.until = None;
            c.hold = None;
            // простой считался заново с последнего движения: заводим таймеры сначала
            self.setup_idle();
        }
        self.caffeine_save();
        self.dirty(&SKind::Bar);
        self.dirty(&SKind::Popup);
    }

    /// запомнить включённое рукой (и срок), забыть выключенное
    fn caffeine_save(&self) {
        let c = &self.st.caffeine;
        let until = c.until.map(|t| neri_px::time::unix_now() + t.saturating_duration_since(Instant::now()).as_secs());
        match encode(c.on, c.auto, until) {
            Some(t) => {
                let _ = crate::config::write_state(&state_path(), &t, "the caffeine state");
            }
            None => {
                crate::config::rm_file(state_path());
            }
        }
    }

    /// после запуска шелла: кофе, включённое рукой до перезапуска, горит снова (и со своим остатком срока)
    fn caffeine_restore(&mut self) {
        let Ok(text) = std::fs::read_to_string(state_path()) else { return };
        match decode(&text, neri_px::time::unix_now()) {
            Some(m) => self.caffeine_set(true, m),
            None => {
                crate::config::rm_file(state_path());
            }
        }
    }

    /// клик по значку: выключить, а включить — на срок из настроек (0 — без срока)
    pub fn caffeine_toggle(&mut self) {
        let (on, minutes) = (!self.st.caffeine.on, self.st.set.num("caffeine_minutes").max(0) as u32);
        self.caffeine_set(on, minutes);
    }

    /// правая кнопка на чашке: следующий срок из набора (потом «пока не выключу», потом выкл.)
    pub fn caffeine_preset(&mut self) {
        let left = self.st.caffeine.left_min();
        let on = self.st.caffeine.on;
        match next_preset(on, left) {
            Some(m) => {
                self.caffeine_set(true, m);
                let say = if m == 0 { "кофе включён, пока не выключишь".to_string() } else { crate::tf!("кофе включён на {}", "caffeine on for {}", "café ligado por {}", fmt_span(m)) };
                self.toast_note("кофе", &say);
            }
            None => self.caffeine_set(false, 0),
        }
    }

    /// `neri caffeine on|off|toggle|N`
    pub fn caffeine_cmd(&mut self, arg: &str) {
        match arg.trim() {
            "on" => self.caffeine_set(true, 0),
            "off" => self.caffeine_set(false, 0),
            "toggle" => self.caffeine_toggle(),
            n => {
                if let Some(m) = parse_minutes(n) {
                    self.caffeine_set(true, m);
                }
            }
        }
    }

    /// раз в тик: вышел срок — выключить
    /// «кофе само»: пока окно на весь экран (видео, доклад), экран не гаснет; ушло — выключается. Включённое рукой
    /// не трогает, выключенное рукой посреди видео не включает заново до следующего полного экрана
    pub fn caffeine_auto(&mut self) {
        let c = &self.st.caffeine;
        match auto_step(self.st.set.caffeine_auto, self.st.game.fullscreen, c.on, c.auto) {
            AutoStep::Start => {
                self.caffeine_set(true, 0);
                self.st.caffeine.auto = true;
            }
            AutoStep::Stop => self.caffeine_set(false, 0),
            AutoStep::Nothing => {}
        }
    }

    pub fn caffeine_tick(&mut self) {
        if !self.st.caffeine.restored {
            self.st.caffeine.restored = true;
            self.caffeine_restore();
        }
        self.caffeine_auto();
        if self.st.caffeine.until.is_some_and(|t| Instant::now() >= t) {
            self.caffeine_set(false, 0);
            let q = self.quip_for(crate::personality::Event::CaffeineEnded);
            self.toast_note_plus("кофе", "кофе выключен: срок вышел", q);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn right_click_presets_walk_up_then_unlimited_then_off() {
        use super::next_preset as n;
        assert_eq!(n(false, None), Some(30));
        assert_eq!(n(true, Some(25)), Some(30));
        assert_eq!(n(true, Some(30)), Some(60));
        assert_eq!(n(true, Some(59)), Some(60));
        assert_eq!(n(true, Some(200)), Some(240));
        assert_eq!(n(true, Some(240)), Some(0));
        assert_eq!(n(true, None), None);
    }

    #[test]
    fn open_ended_coffee_is_remembered_and_comes_back_without_a_deadline() {
        use super::{decode, encode};
        let t = encode(true, false, None).unwrap();
        assert_eq!(decode(&t, 1_000_000), Some(0), "until you say");
        assert_eq!(encode(false, false, None), None, "off is forgotten");
        assert_eq!(encode(true, true, None), None, "coffee the shell started itself is not remembered");
    }

    #[test]
    fn a_deadline_comes_back_with_what_is_left_and_not_after_it_passed() {
        use super::{decode, encode};
        let t = encode(true, false, Some(1_000_000 + 600)).unwrap();
        assert_eq!(decode(&t, 1_000_000), Some(10));
        assert_eq!(decode(&t, 1_000_000 + 541), Some(1), "a minute and a bit left rounds up");
        assert_eq!(decode(&t, 1_000_000 + 600), None, "ran out");
        assert_eq!(decode(&t, 1_000_000 + 9_999), None);
        assert_eq!(decode("garbage", 5), None);
        assert_eq!(decode("{}", 5), None);
    }

    #[test]
    fn minutes_are_parsed() {
        assert_eq!(super::parse_minutes("30"), Some(30));
        assert_eq!(super::parse_minutes("45m"), Some(45));
        assert_eq!(super::parse_minutes("2h"), Some(120));
        assert_eq!(super::parse_minutes(" 15 "), Some(15));
        // потолок — сутки, ноль и мусор — не срок
        assert_eq!(super::parse_minutes("99h"), Some(1440));
        assert_eq!(super::parse_minutes("0"), None);
        assert_eq!(super::parse_minutes("soon"), None);
        assert_eq!(super::parse_minutes("-5"), None);
    }
}

#[cfg(test)]
mod auto_tests {
    use super::{auto_step, AutoStep::*};

    #[test]
    fn it_starts_on_fullscreen_and_stops_when_it_leaves() {
        assert_eq!(auto_step(true, true, false, false), Start);
        assert_eq!(auto_step(true, false, true, true), Stop);
        assert_eq!(auto_step(true, true, true, true), Nothing, "already holding");
    }

    #[test]
    fn coffee_you_switched_on_yourself_is_never_touched() {
        assert_eq!(auto_step(true, false, true, false), Nothing, "left fullscreen, but the coffee is yours");
        assert_eq!(auto_step(true, true, true, false), Nothing);
    }

    #[test]
    fn turning_the_option_off_lets_go_of_what_it_held() {
        assert_eq!(auto_step(false, true, true, true), Stop);
        assert_eq!(auto_step(false, true, true, false), Nothing, "manual coffee stays");
        assert_eq!(auto_step(false, true, false, false), Nothing);
    }
}


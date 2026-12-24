// Settings -> sound: the sound page that was missing (the bar popup had it, Settings did not). The output with its volume and mute, the output
// device and the connector (speakers or headphones), the microphone with its level and mute, the input device, and every program that is making
// sound with its own volume and mute. Data and actions are the popup's (`st.audio`, audio.rs, Act::Vol*, Act::Sink*): one source of truth.
// i18n: pairs

use crate::app::State;
use crate::font::PX;
use crate::gfx::R;
use crate::popups::{pick, sink_ports};
use crate::settings::title;
use crate::ui::{Act, Tone, Ui};

pub fn tab(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let a = &st.audio;
    let mut y = title(ui, b.x, b.y, b.w, "выход");
    if !a.ready {
        ui.wrap(PX, R::new(b.x, y, b.w, 60), "звуковой сервер не отвечает: звук ведёт pipewire или pulseaudio (systemctl --user enable --now pipewire pipewire-pulse)", t.text_faint, 3);
        return;
    }
    ui.button(R::new(b.x, y + 18, 26, 22), "", if a.muted { "mute" } else { "speaker" }, Tone::Ghost, a.muted, true, Act::VolMute);
    let v = if a.muted { "тишина".to_string() } else { format!("{:.0}%", a.volume * 100.0) };
    ui.slider(R::new(b.x + 34, y, b.w - 34, 40), "громкость", a.volume.min(1.0) as f32, &v, 20, Act::VolSlider);
    y += 50;
    y = devices_in(ui, st, b, y, "выход", (&a.sinks, &a.sink), Act::Sink);
    if let Some(s) = sink_ports(st) {
        let rows: Vec<(&str, String)> = s.ports.iter().map(|p| (p.name.as_str(), p.desc.clone())).collect();
        y = pick_in(ui, st, b, y, "разъём", (&rows, &s.port), |p| Act::SinkPort(s.name.clone(), p));
    }
    y = title(ui, b.x, y + 8, b.w, "микрофон");
    ui.button(R::new(b.x, y + 18, 26, 22), "", if a.mic_muted { "mute" } else { "mic" }, Tone::Ghost, a.mic_muted, true, Act::MicMute);
    let mv = if a.mic_muted { "выкл".to_string() } else { format!("{:.0}%", a.mic * 100.0) };
    ui.slider(R::new(b.x + 34, y, b.w - 34, 40), "микрофон", a.mic.min(1.0) as f32, &mv, 20, Act::MicSlider);
    y += 54;
    y = devices_in(ui, st, b, y, "вход", (&a.sources, &a.source), Act::Source);
    if !a.streams.is_empty() {
        y = title(ui, b.x, y + 8, b.w, "программы");
        for s in a.streams.iter().take(10) {
            let icon = crate::icons::icon_for(&st.apps, &s.icon.to_lowercase());
            ui.app_icon(&icon, b.x + 4, y + 20, 16, if s.muted { 0.4 } else { 1.0 });
            let label = if s.title.is_empty() || s.title == s.app { s.app.clone() } else { format!("{} — {}", s.app, s.title) };
            let v = if s.muted { "тихо".to_string() } else { format!("{:.0}%", s.vol * 100.0) };
            ui.slider(R::new(b.x + 34, y, b.w - 34 - 30, 40), &label, s.vol.min(1.0) as f32, &v, 20, Act::AppVol(s.idx));
            ui.ghost(R::new(b.right() - 24, y + 18, 24, 22), if s.muted { "mute" } else { "speaker" }, Act::AppMute(s.idx));
            y += 46;
        }
    }
    y += 10;
    ui.button(R::new(b.x, y, 260, 30), "микшер pavucontrol", "speaker", Tone::Plain, false, true, Act::Pavu);
}

/// the lists of this page: radio cards in the flat looks, the popup's rows in the others
fn pick_in(ui: &mut Ui, st: &State, b: R, y: i32, title: &str, (rows, cur): (&[(&str, String)], &str), act: impl Fn(String) -> Act) -> i32 {
    if crate::settings::flat() {
        let rows: Vec<(String, String)> = rows.iter().map(|(n, l)| (n.to_string(), l.clone())).collect();
        return crate::setcard::radio_list(ui, (b.x, y, b.w), title, &rows, cur, act);
    }
    pick(ui, st, b, y, title, (rows, cur), act)
}

fn devices_in(ui: &mut Ui, st: &State, b: R, y: i32, title: &str, (list, cur): (&[crate::audio::Dev], &str), act: fn(String) -> Act) -> i32 {
    let rows: Vec<(&str, String)> = list.iter().map(|d| (d.name.as_str(), crate::audio::label(&st.set, d))).collect();
    pick_in(ui, st, b, y, title, (&rows, cur), act)
}

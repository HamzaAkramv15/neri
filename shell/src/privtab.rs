// Settings -> privacy: what leaves this computer, and what each script may do. The first part names every network use of Neri with where it
// goes and a switch; the second is the consent screen of the script sandbox (ADR 0009): a script that says what it needs in its header
// (`# neri-needs: ...`) runs in the sandbox and gets exactly the permissions switched on here; a script written before the sandbox has no
// header and is listed as unrestricted.
// i18n: pairs

use crate::app::State;
use crate::font::PX;
use crate::gfx::R;
use crate::settings::title;
use crate::ui::{Act, Ui};

pub fn tab(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let half = (b.w - 20) / 2;
    let x2 = b.x + half + 20;
    let mut y = title(ui, b.x, b.y, b.w, "что уходит в сеть");
    ui.toggle(R::new(b.x, y, half, 40), "проверка обновлений", "github.com: только метки выпусков", st.set.update_check, Act::SBool("update_check"));
    ui.toggle(R::new(x2, y, half, 40), "тексты песен из интернета", "lrclib.net: исполнитель и название", st.set.lyrics_net, Act::SBool("lyrics_net"));
    y += 46;
    ui.toggle(R::new(b.x, y, half, 40), "обложки по ссылкам плеера", "адрес даёт сам плеер", st.set.media_art_net, Act::SBool("media_art_net"));
    y += 46;
    ui.wrap(PX, R::new(b.x, y, b.w, 60), "погода ходит в сеть только пока включён виджет погоды; больше ничего Neri не отправляет, и без твоего слова — ничего", t.text_dim, 3);
    y += 64;
    y = title(ui, b.x, y, b.w, "скрипты и что им можно");
    let names = crate::plugins::scripts();
    if names.is_empty() {
        ui.text_in(PX, R::new(b.x, y, b.w, 20), "своих скриптов нет", t.text_faint);
        return;
    }
    let texts: Vec<(String, Option<String>)> = names.into_iter().filter_map(|n| std::fs::read(crate::plugins::dir().join(&n)).ok().map(|b| (n, String::from_utf8(b).ok()))).collect();
    if texts.iter().any(|(_, t)| t.as_deref().is_none_or(|t| !crate::sandbox::has_header(t))) {
        ui.wrap(PX, R::new(b.x, y, b.w, 40), "скрипты без заголовка neri-needs (или не текстовые) песочница не держит: у них нет ограничений", t.text_dim, 2);
        y += 44;
    }
    for (name, text) in texts {
        ui.text_in(PX, R::new(b.x, y, b.w / 2, 22), &name, t.text);
        let Some(text) = text.filter(|t| crate::sandbox::has_header(t)) else {
            ui.text_right(PX, R::new(b.x, y, b.w, 22), "без ограничений: написан до песочницы", t.text_faint);
            y += 26;
            continue;
        };
        let rows = crate::sandbox::rows(&crate::sandbox::declared(&text), &crate::sandbox::granted_for(&name, &text));
        if rows.is_empty() {
            ui.text_right(PX, R::new(b.x, y, b.w, 22), "в песочнице, ничего не просит", t.text_dim);
            y += 26;
            continue;
        }
        ui.text_right(PX, R::new(b.x, y, b.w, 22), "в песочнице", t.text_dim);
        y += 26;
        for (what, on) in rows {
            let label = match what.as_str() {
                "net" => crate::i18n::tr("сеть").to_string(),
                "sys" => crate::i18n::tr("датчики и устройства (/sys)").to_string(),
                w => w.to_string(),
            };
            ui.toggle(R::new(b.x + 20, y, b.w - 20, 34), &label, "", on, Act::ScriptGrant(name.clone(), what.clone()));
            y += 38;
        }
    }
}

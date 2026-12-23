// Settings -> history: the journal of changes (ADR 0012) as a page: what was changed or done, when, by whom, how reversible it is, and an undo
// button on every change that can be undone from here. The "Changes" sheet of the Settings plan starts here.
// i18n: pairs

use crate::app::State;
use crate::font::PX;
use crate::gfx::R;
use crate::settings::title;
use crate::txlog::{Class, State as EntryState};
use crate::ui::{Act, Tone, Ui};

pub fn tab(ui: &mut Ui, _st: &State, b: R) {
    let t = ui.t;
    let mut y = title(ui, b.x, b.y, b.w, "что менялось и что делали");
    let entries = crate::txlog::default().entries();
    if entries.is_empty() {
        neri_px::states::empty_state::<Act>(ui, R::new(b.x, y, b.w, 120), "clock", "пока пусто", "сюда пишутся изменения, о которых можно пожалеть", None);
        return;
    }
    for e in entries.iter().rev().take(40) {
        let tm = neri_px::time::local_tm(e.at as i64);
        let when = format!("{:02}-{:02} {:02}:{:02}", tm.mon, tm.day, tm.hour, tm.min);
        let undoable = e.state == EntryState::Done && e.class != Class::Never && e.undo.get("kind").and_then(|k| k.as_str()) == Some("settings");
        let faded = matches!(e.state, EntryState::Undone | EntryState::Aborted);
        let ink = if faded { t.text_faint } else { t.text };
        ui.text_in(PX, R::new(b.x, y, 110, 24), &when, t.text_dim);
        ui.text_in(PX, R::new(b.x + 116, y, b.w - 116 - 120, 24), &e.what, ink);
        let note = match (e.state, e.class) {
            (EntryState::Undone, _) => crate::i18n::tr("отменено"),
            (EntryState::Aborted, _) => crate::i18n::tr("прервано"),
            (_, Class::Never) => crate::i18n::tr("нельзя отменить"),
            (_, Class::Partly) => crate::i18n::tr("отменяется частично"),
            _ => "",
        };
        if undoable {
            ui.button(R::new(b.right() - 108, y, 108, 24), "отменить", "back", Tone::Plain, false, true, Act::JournalUndo(e.id));
        } else {
            ui.text_right(PX, R::new(b.x, y, b.w, 24), note, t.text_faint);
        }
        y += 28;
    }
}

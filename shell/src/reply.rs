// Ответ прямо из уведомления (возможность «inline-reply» org.freedesktop.Notifications): у
// мессенджера, что её предлагает (Telegram Desktop, некоторые Matrix- и почтовые клиенты), на
// карточке кнопка «ответить»; она открывает это окошко, Enter отправляет текст сигналом
// NotificationReplied. Текст не попадает ни на диск, ни в буфер обмена.
// i18n: inline pairs

use crate::app::{App, Modal, SKind, State};
use crate::font::PX;
use crate::gfx::R;
use crate::ui::{Act, Field, Tone, Ui};
use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym};
use smithay_client_toolkit::shell::WaylandSurface;

pub const SIZE: (i32, i32) = (460, 150);

/// the Orbit window is taller: the round field and the buttons need their own rows
const ORBIT_H: i32 = 172;

/// the size of the window for the look in use
pub fn size(set: &crate::config::Settings) -> (i32, i32) {
    crate::orbitkit::win_size(set, if set.look_id() == neri_px::look::LookId::Orbit { (SIZE.0, ORBIT_H) } else { SIZE })
}

/// кому отвечаем: уведомление, программа и заголовок (над полем)
#[derive(Default)]
pub struct Reply {
    pub id: u32,
    pub app: String,
    pub summary: String,
    pub field: Field,
}

/// the Orbit window: glass plate, header with the app, the notification's title, the round field and two buttons
fn draw_orbit(ui: &mut Ui, st: &State, w: i32, h: i32) {
    use crate::orbitkit as ok;
    let tk = ok::tok(ui, st);
    let r = &st.reply;
    let fr = ok::window(ui, st, w, h);
    let pad = 16;
    let y = ok::window_head(ui, st, fr, "send", &crate::tf!("ответ · {}", "reply · {}", "responder · {}", r.app), "", true);
    ui.text_in(ok::small(), R::new(fr.x + pad, y, fr.w - 2 * pad, 18), &r.summary, tk.roles.text_sub);
    crate::popkit::search(ui, st, R::new(fr.x + pad, y + 24, fr.w - 2 * pad, 34), &r.field, "напиши ответ… Enter — отправить", "", Act::Block);
    let bw = 112;
    let by = fr.bottom() - pad - 28;
    ui.button(R::new(fr.right() - pad - bw, by, bw, 28), "отправить", "send", Tone::Primary, false, !r.field.text.trim().is_empty(), Act::ReplySend);
    ui.button(R::new(fr.right() - pad - 2 * bw - 8, by, bw, 28), "отмена", "close", Tone::Plain, false, true, Act::CloseModal);
}

pub fn draw(ui: &mut Ui, st: &State, w: i32, h: i32) {
    if crate::orbitkit::on(st) {
        return draw_orbit(ui, st, w, h);
    }
    let t = ui.t;
    let r = &st.reply;
    let fr = R::new(0, 0, w - 8, h - 8);
    ui.frame(fr, true);
    ui.header(R::new(1, 1, fr.w - 2, 30), "send", &crate::tf!("ответ · {}", "reply · {}", "responder · {}", r.app), "");
    ui.ghost(R::new(fr.right() - 28, 5, 24, 22), "close", Act::CloseModal);
    // о чём ответ: заголовок уведомления, как прислали (не переводится)
    ui.cv.text_in(ui.f, PX, R::new(14, 40, fr.w - 28, 20), &r.summary, t.text_dim);
    ui.field(R::new(14, 64, fr.w - 28, 30), &r.field, "напиши ответ… Enter — отправить", true, false, Act::Block);
    let bw = 120;
    ui.button(R::new(fr.right() - 14 - bw, 104, bw, 26), "отправить", "send", Tone::Primary, false, !r.field.text.trim().is_empty(), Act::ReplySend);
    ui.button(R::new(fr.right() - 22 - 2 * bw, 104, bw, 26), "отмена", "close", Tone::Plain, false, true, Act::CloseModal);
}

/// how a toast surface takes the keyboard: never, except while its reply field is open (the compositor then gives it the keyboard on a click
/// in the field, and takes it back when the person goes elsewhere); a surface that asked for more would steal the focus of what they are typing in
pub fn kb_mode(replying: bool) -> smithay_client_toolkit::shell::wlr_layer::KeyboardInteractivity {
    use smithay_client_toolkit::shell::wlr_layer::KeyboardInteractivity as K;
    if replying { K::OnDemand } else { K::None }
}

impl App {
    /// the toast surfaces take or give back the keyboard to match the reply field
    pub(crate) fn notif_kb(&mut self) {
        let mode = kb_mode(self.st.notifs.replying.is_some());
        for id in self.find(&SKind::Notifs) {
            if let Some(s) = self.surfs.get_mut(&id) {
                s.layer.set_keyboard_interactivity(mode);
                s.layer.commit();
            }
        }
    }

    /// "reply" on a toast card: the field opens inside the card and the surface asks for the keyboard (on demand, only now)
    pub fn reply_inline_open(&mut self, id: u32) {
        let (app, summary) = self.st.notifs.get(id).map(|n| (n.app.clone(), n.summary.clone())).unwrap_or_default();
        self.st.reply = Reply { id, app, summary, field: Field::default() };
        self.st.notifs.replying = Some(id);
        self.st.notifs.reply_focus = false;
        self.notif_kb();
        self.sync_notifs();
        self.dirty(&SKind::Notifs);
    }

    /// Escape, the keyboard going elsewhere, or the card going away: the field closes and the surface gives the keyboard back
    pub fn reply_inline_close(&mut self) {
        if self.st.notifs.replying.take().is_none() {
            return;
        }
        self.st.notifs.reply_focus = false;
        self.st.reply.field.wipe();
        self.notif_kb();
        self.sync_notifs();
        self.dirty(&SKind::Notifs);
    }

    pub fn reply_inline_send(&mut self) {
        let text = self.st.reply.field.text.trim().to_string();
        let Some(id) = self.st.notifs.replying else { return };
        if text.is_empty() {
            return;
        }
        crate::dbus::notif_replied(id, &text);
        self.st.reply.field.wipe();
        self.st.notifs.remove(id, false);
        crate::dbus::notif_closed(id, 2);
        self.reply_inline_close();
    }

    /// a key while the keyboard is on a toast surface: it is the reply field's
    pub fn notif_key(&mut self, e: &KeyEvent) {
        match e.keysym {
            Keysym::Escape => self.reply_inline_close(),
            Keysym::Return | Keysym::KP_Enter => self.reply_inline_send(),
            _ => {
                let mods = self.mods;
                App::edit_field(&mut self.st.reply.field, e, &mods);
            }
        }
        self.dirty(&SKind::Notifs);
    }

    /// «ответить» на карточке: окно ответа на это уведомление
    pub fn reply_open(&mut self, id: u32) {
        let (app, summary) = self.st.notifs.get(id).map(|n| (n.app.clone(), n.summary.clone())).unwrap_or_default();
        self.st.reply = Reply { id, app, summary, field: Field::default() };
        self.toggle_modal(Modal::Reply, false);
    }

    pub fn reply_send(&mut self) {
        let text = self.st.reply.field.text.trim().to_string();
        if text.is_empty() {
            return;
        }
        let id = self.st.reply.id;
        crate::dbus::notif_replied(id, &text);
        self.st.reply.field.wipe();
        self.st.notifs.remove(id, false);
        crate::dbus::notif_closed(id, 2);
        self.sync_notifs();
        self.close_modal();
    }

    pub fn reply_key(&mut self, e: &KeyEvent) {
        match e.keysym {
            Keysym::Escape => self.close_modal(),
            Keysym::Return | Keysym::KP_Enter => self.reply_send(),
            _ => {
                let mods = self.mods;
                App::edit_field(&mut self.st.reply.field, e, &mods);
            }
        }
        self.dirty(&SKind::Modal);
    }
}

#[cfg(test)]
mod tests {
    use super::kb_mode;
    use smithay_client_toolkit::shell::wlr_layer::KeyboardInteractivity as K;

    #[test]
    fn a_toast_surface_asks_for_the_keyboard_only_while_its_reply_field_is_open() {
        assert_eq!(kb_mode(false), K::None, "the default: never steals the focus");
        assert_eq!(kb_mode(true), K::OnDemand, "on demand, not exclusive: the compositor decides on a click");
    }
}

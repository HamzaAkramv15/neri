// The confirm card of the shell (neri_px::states::confirm_card) as a thing a window can open: "are you sure?" for a click that destroys
// or restarts something. One question at a time, drawn over the window that asked it, the safe button focused, Enter and Esc and Tab from
// the keyboard (the state machine is neri_px::states::Confirm, tested in the px crate). Replaces the old "click twice within five seconds".

use crate::app::{App, SKind, State};
use crate::gfx::R;
use crate::ui::{Act, Ui};
use neri_px::states::{Ask, Confirm, Key, Verdict};
use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym};

/// an open question: the words (Russian source; the card translates them as it draws), what happens on yes, where the focus is
#[derive(Clone, Debug)]
pub struct AskReq {
    pub icon: &'static str,
    pub title: String,
    pub consequence: String,
    pub danger: String,
    pub safe: String,
    pub yes: Act,
    pub conf: Confirm,
}

impl AskReq {
    pub fn new(icon: &'static str, title: impl Into<String>, consequence: impl Into<String>, danger: &str, safe: &str, yes: Act) -> AskReq {
        AskReq { icon, title: title.into(), consequence: consequence.into(), danger: danger.into(), safe: safe.into(), yes, conf: Confirm::default() }
    }
}

/// the card over the window; draw it last so its zones win over everything under it
pub fn overlay(ui: &mut Ui, st: &State, w: i32, h: i32) {
    let Some(q) = &st.ask else { return };
    let words = Ask { icon: q.icon, title: &q.title, consequence: &q.consequence, danger: &q.danger, safe: &q.safe };
    neri_px::states::confirm_overlay(ui, R::new(0, 0, w, h), &words, q.conf.focus, Act::AskYes, Act::AskNo);
}

fn key_of(k: Keysym) -> Option<Key> {
    match k {
        Keysym::Return | Keysym::KP_Enter => Some(Key::Enter),
        Keysym::Escape => Some(Key::Esc),
        Keysym::Tab | Keysym::ISO_Left_Tab => Some(Key::Tab),
        Keysym::Left | Keysym::Up => Some(Key::Left),
        Keysym::Right | Keysym::Down => Some(Key::Right),
        _ => None,
    }
}

impl App {
    /// open a question (a window shows it over itself)
    pub fn ask_open(&mut self, q: AskReq) {
        self.st.ask = Some(q);
        self.dirty(&SKind::Modal);
    }

    /// a key while a question is open: true when it was taken (every key is: nothing leaks to the window under the card)
    pub fn ask_key(&mut self, e: &KeyEvent) -> bool {
        let Some(q) = self.st.ask.as_mut() else { return false };
        if let Some(k) = key_of(e.keysym) {
            let v = q.conf.key(k);
            self.ask_verdict(v);
        }
        self.dirty(&SKind::Modal);
        true
    }

    /// a click on one of the two buttons or outside the card
    pub fn ask_click(&mut self, a: &Act) -> bool {
        match a {
            Act::AskYes => self.ask_verdict(Verdict::Accept),
            Act::AskNo => self.ask_verdict(Verdict::Cancel),
            _ => return false,
        }
        self.dirty(&SKind::Modal);
        true
    }

    fn ask_verdict(&mut self, v: Verdict) {
        match v {
            Verdict::Pending => {}
            Verdict::Cancel => self.st.ask = None,
            Verdict::Accept => {
                if let Some(q) = self.st.ask.take() {
                    self.settings_click(&q.yes);
                }
            }
        }
    }
}

// The keys of the Games window as pure functions: which key means what in which pane, where the cursor goes next, how a list follows it.
// gamehub.rs only applies the answers, so the whole map is tested here without a window.

use smithay_client_toolkit::seat::keyboard::Keysym;

/// the part of the window that has the keyboard
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pane {
    Rail,
    #[default]
    Shelf,
    Drawer,
    Search,
}

/// a key, as far as this window cares
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Esc,
    Enter,
    Space,
    Tab,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    F1,
    Char(char),
    Other,
}

impl Key {
    pub fn of(k: Keysym) -> Key {
        match k {
            Keysym::Escape => Key::Esc,
            Keysym::Return | Keysym::KP_Enter => Key::Enter,
            Keysym::space => Key::Space,
            Keysym::Tab | Keysym::ISO_Left_Tab => Key::Tab,
            Keysym::Left => Key::Left,
            Keysym::Right => Key::Right,
            Keysym::Up => Key::Up,
            Keysym::Down => Key::Down,
            Keysym::Home => Key::Home,
            Keysym::End => Key::End,
            Keysym::Page_Up => Key::PageUp,
            Keysym::Page_Down => Key::PageDown,
            Keysym::F1 | Keysym::F11 => Key::F1,
            _ => match k.key_char() {
                Some(c) if !c.is_control() => Key::Char(c.to_ascii_lowercase()),
                _ => Key::Other,
            },
        }
    }
}

/// what the window is showing while a key is pressed
#[derive(Clone, Copy, Debug)]
pub struct Ctx {
    pub focus: Pane,
    pub couch: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd {
    /// one step back: close the text, leave the search, the couch, the drawer, the page, then the window
    Back,
    /// go to the search field
    Search,
    /// open the profile of the chosen game and move into it
    Profile,
    /// the performance page, or back to the games
    Perf,
    Couch,
    /// the next (+1) or previous (-1) pane
    Pane(i8),
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    /// Enter in the pane: plays a game, opens a rail row, changes a profile row
    Activate,
    /// start the chosen game, wherever the keys are
    Play,
    /// the key belongs to the search field
    Type,
    Nothing,
}

/// the map. `shift` and `ctrl` are the modifiers held
pub fn map(key: Key, shift: bool, ctrl: bool, cx: Ctx) -> Cmd {
    if cx.couch {
        return match key {
            Key::Esc => Cmd::Back,
            Key::Left => Cmd::Left,
            Key::Right => Cmd::Right,
            Key::Home => Cmd::Home,
            Key::End => Cmd::End,
            Key::Enter | Key::Space => Cmd::Play,
            Key::F1 => Cmd::Couch,
            Key::Char('p') if !ctrl => Cmd::Profile,
            _ => Cmd::Nothing,
        };
    }
    if cx.focus == Pane::Search {
        return match key {
            Key::Esc => Cmd::Back,
            Key::Enter | Key::Down => Cmd::Pane(1),
            Key::Tab => Cmd::Pane(if shift { -1 } else { 1 }),
            Key::F1 => Cmd::Couch,
            _ => Cmd::Type,
        };
    }
    match key {
        Key::Esc => Cmd::Back,
        Key::Tab => Cmd::Pane(if shift { -1 } else { 1 }),
        Key::Enter if ctrl => Cmd::Play,
        Key::Enter | Key::Space => Cmd::Activate,
        Key::Left => Cmd::Left,
        Key::Right => Cmd::Right,
        Key::Up => Cmd::Up,
        Key::Down => Cmd::Down,
        Key::Home => Cmd::Home,
        Key::End => Cmd::End,
        Key::PageUp => Cmd::PageUp,
        Key::PageDown => Cmd::PageDown,
        Key::F1 => Cmd::Couch,
        Key::Char('/') => Cmd::Search,
        Key::Char('f') if ctrl => Cmd::Search,
        Key::Char('p') if !ctrl => Cmd::Profile,
        Key::Char('f') => Cmd::Perf,
        Key::Char('c') if !ctrl => Cmd::Couch,
        _ => Cmd::Nothing,
    }
}

/// the panes Tab goes through on this page, in the order they stand on the screen
pub fn panes(perf: bool, drawer: bool) -> Vec<Pane> {
    let mut v = vec![Pane::Rail];
    if !perf {
        v.push(Pane::Shelf);
        if drawer {
            v.push(Pane::Drawer);
        }
    }
    v
}

/// the pane after `from` (dir 1) or before it (dir -1); from a pane that is not in the ring (the search) the shelf, or the rail when there is none
pub fn next_pane(from: Pane, dir: i8, perf: bool, drawer: bool) -> Pane {
    let ring = panes(perf, drawer);
    match ring.iter().position(|p| *p == from) {
        Some(i) => ring[(i as i64 + dir as i64).rem_euclid(ring.len() as i64) as usize],
        None => {
            if dir > 0 {
                ring.get(1).copied().unwrap_or(Pane::Rail)
            } else {
                Pane::Rail
            }
        }
    }
}

/// the next row (delta +1 / -1) of a list that has dead rows: the enabled one after `cur`, or `cur` itself at the end
pub fn step_enabled(cur: usize, delta: i32, enabled: &[bool]) -> usize {
    let mut i = cur as i32;
    loop {
        i += delta;
        if i < 0 || i >= enabled.len() as i32 {
            return cur;
        }
        if enabled[i as usize] {
            return i as usize;
        }
    }
}

/// the scroll that keeps the span [top, top + h) inside a view of `view` px that is scrolled by `scroll` (it moves as little as it can)
pub fn follow(top: i32, h: i32, view: i32, scroll: i32) -> i32 {
    if top < scroll {
        top
    } else if top + h > scroll + view {
        (top + h - view).max(0)
    } else {
        scroll
    }
}

/// the game in the next row or column of a grid of `cols`: `pos` is the place in the shown list, `len` its length. A step past an end stays
pub fn grid_step(pos: usize, len: usize, cols: usize, dx: i32, dy: i32) -> usize {
    if len == 0 {
        return 0;
    }
    let cols = cols.max(1) as i32;
    let p = pos as i32;
    let n = if dy != 0 {
        // a step down from the last row lands on the last game when the row below is shorter
        let q = p + dy * cols;
        if q < 0 {
            p
        } else {
            q.min(len as i32 - 1)
        }
    } else {
        p + dx
    };
    n.clamp(0, len as i32 - 1) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cx(focus: Pane) -> Ctx {
        Ctx { focus, couch: false }
    }

    #[test]
    fn the_keys_of_the_shelf() {
        let c = cx(Pane::Shelf);
        assert_eq!(map(Key::Down, false, false, c), Cmd::Down);
        assert_eq!(map(Key::Enter, false, false, c), Cmd::Activate);
        assert_eq!(map(Key::Char('/'), false, false, c), Cmd::Search);
        assert_eq!(map(Key::Char('p'), false, false, c), Cmd::Profile);
        assert_eq!(map(Key::Char('f'), false, false, c), Cmd::Perf);
        assert_eq!(map(Key::Esc, false, false, c), Cmd::Back);
        assert_eq!(map(Key::Tab, false, false, c), Cmd::Pane(1));
        assert_eq!(map(Key::Tab, true, false, c), Cmd::Pane(-1));
        assert_eq!(map(Key::Enter, false, true, c), Cmd::Play);
        assert_eq!(map(Key::Char('f'), false, true, c), Cmd::Search);
        assert_eq!(map(Key::Char('x'), false, false, c), Cmd::Nothing);
    }

    #[test]
    fn the_search_takes_every_key_but_the_ones_that_leave_it() {
        let c = cx(Pane::Search);
        for k in [Key::Char('p'), Key::Char('f'), Key::Char('/'), Key::Left, Key::Space, Key::Home] {
            assert_eq!(map(k, false, false, c), Cmd::Type, "{k:?}");
        }
        assert_eq!(map(Key::Esc, false, false, c), Cmd::Back);
        assert_eq!(map(Key::Enter, false, false, c), Cmd::Pane(1));
        assert_eq!(map(Key::Down, false, false, c), Cmd::Pane(1));
        assert_eq!(map(Key::Tab, true, false, c), Cmd::Pane(-1));
    }

    #[test]
    fn the_couch_has_its_own_few_keys() {
        let c = Ctx { couch: true, ..cx(Pane::Shelf) };
        assert_eq!(map(Key::Left, false, false, c), Cmd::Left);
        assert_eq!(map(Key::Enter, false, false, c), Cmd::Play);
        assert_eq!(map(Key::Char('p'), false, false, c), Cmd::Profile);
        assert_eq!(map(Key::Esc, false, false, c), Cmd::Back);
        assert_eq!(map(Key::Char('/'), false, false, c), Cmd::Nothing);
        assert_eq!(map(Key::Up, false, false, c), Cmd::Nothing);
    }

    #[test]
    fn tab_goes_round_the_panes_that_are_there() {
        assert_eq!(next_pane(Pane::Rail, 1, false, true), Pane::Shelf);
        assert_eq!(next_pane(Pane::Shelf, 1, false, true), Pane::Drawer);
        assert_eq!(next_pane(Pane::Drawer, 1, false, true), Pane::Rail);
        assert_eq!(next_pane(Pane::Rail, -1, false, true), Pane::Drawer);
        // no drawer: the shelf and the rail
        assert_eq!(next_pane(Pane::Shelf, 1, false, false), Pane::Rail);
        // the performance page has the rail only
        assert_eq!(next_pane(Pane::Rail, 1, true, true), Pane::Rail);
        // from the search: forward to the shelf, back to the rail
        assert_eq!(next_pane(Pane::Search, 1, false, true), Pane::Shelf);
        assert_eq!(next_pane(Pane::Search, -1, false, true), Pane::Rail);
    }

    #[test]
    fn a_list_steps_over_dead_rows_and_stops_at_its_ends() {
        let en = [true, true, false, false, true];
        assert_eq!(step_enabled(1, 1, &en), 4);
        assert_eq!(step_enabled(4, -1, &en), 1);
        assert_eq!(step_enabled(4, 1, &en), 4);
        assert_eq!(step_enabled(0, -1, &en), 0);
    }

    #[test]
    fn the_view_follows_the_cursor_by_the_least_it_can() {
        assert_eq!(follow(100, 50, 300, 0), 0);
        assert_eq!(follow(400, 50, 300, 0), 150);
        assert_eq!(follow(20, 50, 300, 100), 20);
        assert_eq!(follow(0, 50, 300, 100), 0);
        assert_eq!(follow(0, 50, 20, 0), 30);
    }

    #[test]
    fn the_grid_steps_by_one_or_by_a_row() {
        // 7 games, 3 columns: rows of 3, 3 and 1
        assert_eq!(grid_step(0, 7, 3, 1, 0), 1);
        assert_eq!(grid_step(0, 7, 3, -1, 0), 0);
        assert_eq!(grid_step(1, 7, 3, 0, 1), 4);
        assert_eq!(grid_step(4, 7, 3, 0, 1), 6);
        assert_eq!(grid_step(6, 7, 3, 1, 0), 6);
        assert_eq!(grid_step(1, 7, 3, 0, -1), 1);
        assert_eq!(grid_step(4, 7, 3, 0, -1), 1);
        assert_eq!(grid_step(0, 0, 3, 1, 0), 0);
    }
}

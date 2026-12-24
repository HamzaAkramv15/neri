// Курсор по результатам только с клавиатуры: стрелки, Tab — следующая группа, Alt+1..9 — строка по номеру.
// Заголовки групп — строки для рисования, но курсор на них не встаёт.

use super::{Group, Hit, Results};

pub enum Row<'a> {
    Header(Group),
    /// index — номер строки без заголовков; alt — её Alt+цифра (1..9)
    Hit { hit: &'a Hit, index: usize, alt: Option<u8> },
}

#[derive(Default, Debug)]
pub struct Nav {
    pub cur: usize,
}

impl Nav {
    /// все строки сверху вниз, с заголовками
    pub fn rows<'a>(&self, r: &'a Results) -> Vec<Row<'a>> {
        let mut out = vec![];
        let mut i = 0;
        for (g, hits) in &r.groups {
            out.push(Row::Header(*g));
            for h in hits {
                out.push(Row::Hit { hit: h, index: i, alt: (i < 9).then_some(i as u8 + 1) });
                i += 1;
            }
        }
        out
    }

    pub fn clamp(&mut self, r: &Results) {
        self.cur = self.cur.min(r.total().saturating_sub(1));
    }

    pub fn down(&mut self, r: &Results) {
        let n = r.total();
        if n > 0 {
            self.cur = (self.cur + 1) % n;
        }
    }

    pub fn up(&mut self, r: &Results) {
        let n = r.total();
        if n > 0 {
            self.cur = (self.cur + n - 1) % n;
        }
    }

    /// первая строка следующей группы; с последней — по кругу в первую
    pub fn next_group(&mut self, r: &Results) {
        let mut start = 0;
        for (_, hits) in &r.groups {
            let end = start + hits.len();
            if self.cur < end {
                self.cur = if end >= r.total() { 0 } else { end };
                return;
            }
            start = end;
        }
    }

    pub fn prev_group(&mut self, r: &Results) {
        let mut start = 0;
        let mut starts = vec![];
        for (_, hits) in &r.groups {
            starts.push(start);
            start += hits.len();
        }
        let Some(&here) = starts.iter().rev().find(|&&s| s <= self.cur) else { return };
        self.cur = if here == self.cur { starts.iter().rev().find(|&&s| s < here).copied().unwrap_or(*starts.last().unwrap_or(&0)) } else { here };
    }

    /// Alt+1..9: номер строки; None — такой нет
    pub fn alt_digit(&mut self, r: &Results, digit: u8) -> Option<usize> {
        let i = (digit as usize).checked_sub(1)?;
        (digit <= 9 && i < r.total()).then(|| {
            self.cur = i;
            i
        })
    }

    pub fn current<'a>(&self, r: &'a Results) -> Option<&'a Hit> {
        r.flat().get(self.cur).copied()
    }
}

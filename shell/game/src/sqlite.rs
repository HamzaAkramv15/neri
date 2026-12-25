// A small read-only reader of SQLite files, enough for Lutris's library (pga.db): the tables of the file, their column names, their rows. It reads
// the file as bytes and walks the table B-trees as the file format document describes (https://www.sqlite.org/fileformat2.html): the header,
// the pages, varints, the record format, overflow pages. It never opens the file for writing and never runs SQL. A file it does not understand
// (another text encoding, a damaged page, a journal in the way) gives None, which the library shows as "not found", never a wrong game.
// Not read: a database in WAL mode whose newest rows are still in the -wal file (they appear after Lutris checkpoints).

#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    Null,
    Int(i64),
    Real(f64),
    Text(String),
    Blob(Vec<u8>),
}

impl Val {
    pub fn text(&self) -> Option<&str> {
        if let Val::Text(s) = self { Some(s) } else { None }
    }
    pub fn int(&self) -> Option<i64> {
        match self {
            Val::Int(i) => Some(*i),
            Val::Real(r) => Some(*r as i64),
            _ => None,
        }
    }
    pub fn real(&self) -> Option<f64> {
        match self {
            Val::Int(i) => Some(*i as f64),
            Val::Real(r) => Some(*r),
            _ => None,
        }
    }
}

pub struct Db {
    b: Vec<u8>,
    ps: usize,
    usable: usize,
}

fn be(b: &[u8], at: usize, n: usize) -> Option<u64> {
    let s = b.get(at..at + n)?;
    Some(s.iter().fold(0u64, |a, &x| (a << 8) | x as u64))
}

/// a varint: (value, bytes used)
fn varint(b: &[u8], at: usize) -> Option<(u64, usize)> {
    let mut v = 0u64;
    for i in 0..9 {
        let c = *b.get(at + i)?;
        if i == 8 {
            return Some(((v << 8) | c as u64, 9));
        }
        v = (v << 7) | (c & 0x7f) as u64;
        if c & 0x80 == 0 {
            return Some((v, i + 1));
        }
    }
    None
}

impl Db {
    pub fn open(path: &std::path::Path) -> Option<Db> {
        let len = std::fs::metadata(path).ok()?.len();
        if len > 256 * 1024 * 1024 {
            return None;
        }
        Db::from_bytes(std::fs::read(path).ok()?)
    }

    pub fn from_bytes(b: Vec<u8>) -> Option<Db> {
        if b.get(..16)? != b"SQLite format 3\0" {
            return None;
        }
        let ps = match be(&b, 16, 2)? {
            1 => 65536,
            n if n >= 512 && n.is_power_of_two() => n as usize,
            _ => return None,
        };
        // 1 is UTF-8; UTF-16 files are not read
        if be(&b, 56, 4)? != 1 {
            return None;
        }
        let usable = ps - *b.get(20)? as usize;
        Some(Db { b, ps, usable })
    }

    fn page(&self, n: usize) -> Option<&[u8]> {
        let s = n.checked_sub(1)?.checked_mul(self.ps)?;
        self.b.get(s..s + self.ps)
    }

    /// every row of the table b-tree at `root`: (rowid, values)
    fn rows_at(&self, root: usize) -> Option<Vec<(i64, Vec<Val>)>> {
        let mut out = vec![];
        let mut stack = vec![(root, 0usize)];
        let mut seen = 0;
        while let Some((n, depth)) = stack.pop() {
            seen += 1;
            if depth > 24 || seen > 400_000 {
                return None;
            }
            let pg = self.page(n)?;
            let h = if n == 1 { 100 } else { 0 };
            let kind = *pg.get(h)?;
            let cells = be(pg, h + 3, 2)? as usize;
            match kind {
                0x0d => {
                    for i in 0..cells {
                        let at = be(pg, h + 8 + 2 * i, 2)? as usize;
                        let (psz, a) = varint(pg, at)?;
                        let (rowid, b) = varint(pg, at + a)?;
                        let payload = self.payload(pg, at + a + b, psz as usize)?;
                        out.push((rowid as i64, record(&payload)?));
                    }
                }
                0x05 => {
                    let mut kids = vec![];
                    for i in 0..cells {
                        let at = be(pg, h + 12 + 2 * i, 2)? as usize;
                        kids.push(be(pg, at, 4)? as usize);
                    }
                    kids.push(be(pg, h + 8, 4)? as usize);
                    // pushed reversed so the rows come out in key order
                    for k in kids.into_iter().rev() {
                        stack.push((k, depth + 1));
                    }
                }
                _ => return None,
            }
        }
        Some(out)
    }

    /// a cell's payload, joined from its overflow pages when it does not fit
    fn payload(&self, pg: &[u8], at: usize, total: usize) -> Option<Vec<u8>> {
        let u = self.usable;
        let max_local = u.checked_sub(35)?;
        if total <= max_local {
            return Some(pg.get(at..at + total)?.to_vec());
        }
        let min_local = (u - 12) * 32 / 255 - 23;
        let k = min_local + (total - min_local) % (u - 4);
        let local = if k <= max_local { k } else { min_local };
        let mut v = pg.get(at..at + local)?.to_vec();
        let mut next = be(pg, at + local, 4)? as usize;
        let mut hops = 0;
        while v.len() < total && next != 0 {
            hops += 1;
            if hops > 100_000 {
                return None;
            }
            let op = self.page(next)?;
            next = be(op, 0, 4)? as usize;
            let take = (total - v.len()).min(u - 4);
            v.extend_from_slice(op.get(4..4 + take)?);
        }
        (v.len() == total).then_some(v)
    }

    /// the column names and rows of a table; an INTEGER PRIMARY KEY column that is stored as NULL gets the row's id
    pub fn table(&self, name: &str) -> Option<(Vec<String>, Vec<Vec<Val>>)> {
        let master = self.rows_at(1)?;
        let m = master.iter().find(|(_, r)| r.first().and_then(Val::text) == Some("table") && r.get(1).and_then(Val::text) == Some(name))?;
        let root = m.1.get(3)?.int()? as usize;
        let cols = columns(m.1.get(4)?.text()?);
        let rows = self.rows_at(root)?;
        let rows = rows
            .into_iter()
            .map(|(id, mut r)| {
                if r.first() == Some(&Val::Null) {
                    r[0] = Val::Int(id);
                }
                r
            })
            .collect();
        Some((cols, rows))
    }
}

fn record(p: &[u8]) -> Option<Vec<Val>> {
    let (hl, a) = varint(p, 0)?;
    let hl = hl as usize;
    let mut types = vec![];
    let mut i = a;
    while i < hl {
        let (t, n) = varint(p, i)?;
        types.push(t);
        i += n;
    }
    let mut at = hl;
    let mut out = vec![];
    for t in types {
        let len = match t {
            0 | 8 | 9 => 0,
            1 => 1,
            2 => 2,
            3 => 3,
            4 => 4,
            5 => 6,
            6 | 7 => 8,
            n if n >= 12 => ((n - 12) / 2) as usize,
            _ => return None,
        };
        let s = p.get(at..at + len)?;
        at += len;
        out.push(match t {
            0 => Val::Null,
            8 => Val::Int(0),
            9 => Val::Int(1),
            1..=6 => {
                let mut v = s.iter().fold(0i64, |a, &x| (a << 8) | x as i64);
                let bits = len * 8;
                if bits < 64 && (v >> (bits - 1)) & 1 == 1 {
                    v -= 1i64 << bits;
                }
                Val::Int(v)
            }
            7 => Val::Real(f64::from_bits(s.iter().fold(0u64, |a, &x| (a << 8) | x as u64))),
            n if n % 2 == 0 => Val::Blob(s.to_vec()),
            _ => Val::Text(String::from_utf8_lossy(s).to_string()),
        });
    }
    Some(out)
}

/// the column names out of a CREATE TABLE statement
fn columns(sql: &str) -> Vec<String> {
    let (Some(a), Some(b)) = (sql.find('('), sql.rfind(')')) else { return vec![] };
    let body = &sql[a + 1..b];
    let (mut parts, mut depth, mut cur) = (vec![], 0, String::new());
    for c in body.chars() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(std::mem::take(&mut cur));
                continue;
            }
            _ => {}
        }
        cur.push(c);
    }
    parts.push(cur);
    parts
        .iter()
        .filter_map(|p| {
            let w = p.split_whitespace().next()?;
            let up = w.to_uppercase();
            (!["PRIMARY", "UNIQUE", "FOREIGN", "CONSTRAINT", "CHECK"].contains(&up.as_str())).then(|| w.trim_matches(|c| c == '"' || c == '`' || c == '[' || c == ']' || c == '\'').to_string())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn varints_and_signed_integers_are_read() {
        assert_eq!(varint(&[0x05], 0), Some((5, 1)));
        assert_eq!(varint(&[0x81, 0x00], 0), Some((128, 2)));
        assert_eq!(varint(&[0xff; 9], 0).map(|x| x.1), Some(9));
        // a one-byte -2 and a two-byte -300 in a record: header (3 bytes), types 1 and 2, then the bytes
        let r = record(&[3, 1, 2, 0xfe, 0xfe, 0xd4]).unwrap();
        assert_eq!(r, vec![Val::Int(-2), Val::Int(-300)]);
        assert_eq!(record(&[4, 0, 8, 17, b'h', b'i']).unwrap(), vec![Val::Null, Val::Int(0), Val::Text("hi".into())]);
    }

    #[test]
    fn column_names_skip_constraints_and_nested_commas() {
        let c = columns("CREATE TABLE games (id INTEGER PRIMARY KEY, name TEXT, \"slug\" TEXT DEFAULT (1,2), UNIQUE (id, name))");
        assert_eq!(c, ["id", "name", "slug"]);
    }

    #[test]
    fn what_is_not_sqlite_is_nothing() {
        assert!(Db::from_bytes(b"not a database at all, just text".to_vec()).is_none());
        assert!(Db::from_bytes(vec![0; 10]).is_none());
        let mut h = b"SQLite format 3\0".to_vec();
        h.extend_from_slice(&[0x10, 0x00]);
        h.resize(100, 0);
        assert!(Db::from_bytes(h).is_none(), "UTF-16 or a zero encoding field is refused");
    }
}

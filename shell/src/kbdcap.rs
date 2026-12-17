// A light screen capture for the adaptive keyboard (kbdcolor.rs): wlr-screencopy in this process, on its own connection, instead of starting `grim`
// for every look (measured: grim costs ~55 ms of CPU a run, 3.5 % of a core at two looks a second).
//
//   * damage-driven: `copy_with_damage` is answered only when the screen has changed since the last look, so a screen that stays the same costs
//     nothing at all (no polling, no wake-ups beyond a poll() with a timeout);
//   * the capture buffer (8 MB at 1080p) is made for one look and given back at once: nothing stays resident between looks;
//   * only ~5000 pixels are read (a grid of cells, 3 x 3 samples each), the rest of the buffer is never touched by this process.
//
// It reads the screen and keeps nothing: the picture lives for the length of one call. It needs the compositor's `zwlr_screencopy_manager_v1`
// (niri and the other wlroots-style compositors have it); without it the caller falls back to `grim`.

use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::{wl_buffer, wl_output, wl_registry, wl_shm, wl_shm_pool};
use wayland_client::{Connection, Dispatch, EventQueue, QueueHandle, WEnum};
use wayland_protocols_wlr::screencopy::v1::client::zwlr_screencopy_frame_v1::{self, ZwlrScreencopyFrameV1};
use wayland_protocols_wlr::screencopy::v1::client::zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1;

/// the pixel layouts of a capture this code understands (the shm formats a compositor offers for an output)
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fmt {
    /// bytes B G R (A): wl_shm Argb8888 / Xrgb8888
    Bgr,
    /// bytes R G B (A): Abgr8888 / Xbgr8888
    Rgb,
    /// 10 bits a channel, red high: Xrgb2101010 / Argb2101010
    Rgb10,
    /// 10 bits a channel, blue high: Xbgr2101010 / Abgr2101010
    Bgr10,
}

impl Fmt {
    fn of(f: wl_shm::Format) -> Option<Fmt> {
        use wl_shm::Format as F;
        match f {
            F::Argb8888 | F::Xrgb8888 => Some(Fmt::Bgr),
            F::Abgr8888 | F::Xbgr8888 => Some(Fmt::Rgb),
            F::Xrgb2101010 | F::Argb2101010 => Some(Fmt::Rgb10),
            F::Xbgr2101010 | F::Abgr2101010 => Some(Fmt::Bgr10),
            _ => None,
        }
    }

    /// the pixel at byte offset `o` of `data`, as red, green, blue bytes
    fn rgb(self, data: &[u8], o: usize) -> [u8; 3] {
        match self {
            Fmt::Bgr => [data[o + 2], data[o + 1], data[o]],
            Fmt::Rgb => [data[o], data[o + 1], data[o + 2]],
            Fmt::Rgb10 | Fmt::Bgr10 => {
                let v = u32::from_le_bytes([data[o], data[o + 1], data[o + 2], data[o + 3]]);
                let (lo, mid, hi) = (((v & 0x3ff) >> 2) as u8, (((v >> 10) & 0x3ff) >> 2) as u8, (((v >> 20) & 0x3ff) >> 2) as u8);
                if self == Fmt::Rgb10 { [hi, mid, lo] } else { [lo, mid, hi] }
            }
        }
    }
}

/// how a capture is laid out in memory
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    pub stride: usize,
    pub w: usize,
    pub h: usize,
    pub fmt: Fmt,
    /// the rows are stored bottom to top
    pub y_invert: bool,
}

/// a grid of `cols` x `rows` cells over the picture: each cell is the mean of 3 x 3 samples inside it, as packed red, green, blue bytes. Only those
/// pixels are read
pub fn downsample(data: &[u8], shape: Shape, cols: usize, rows: usize) -> Vec<u8> {
    let Shape { stride, w, h, fmt, y_invert } = shape;
    let mut out = Vec::with_capacity(cols * rows * 3);
    for cy in 0..rows {
        for cx in 0..cols {
            let mut sum = [0u32; 3];
            for sy in 0..3 {
                for sx in 0..3 {
                    // the middle of each ninth of the cell
                    let x = ((cx * 6 + sx * 2 + 1) * w / (cols * 6)).min(w - 1);
                    let y = ((cy * 6 + sy * 2 + 1) * h / (rows * 6)).min(h - 1);
                    let y = if y_invert { h - 1 - y } else { y };
                    let o = y * stride + x * 4;
                    if o + 4 <= data.len() {
                        let p = fmt.rgb(data, o);
                        sum[0] += p[0] as u32;
                        sum[1] += p[1] as u32;
                        sum[2] += p[2] as u32;
                    }
                }
            }
            out.extend([(sum[0] / 9) as u8, (sum[1] / 9) as u8, (sum[2] / 9) as u8]);
        }
    }
    out
}

/// one look
pub struct Frame {
    pub cols: usize,
    /// packed red, green, blue bytes, `cols` per row
    pub rgb: Vec<u8>,
    /// how much of the screen changed since the last look, 0..1 (1 when the compositor does not say)
    pub damage: f32,
}

pub enum Got {
    Frame(Frame),
    /// nothing changed during the wait (a screen that stays the same costs nothing)
    Quiet,
    /// the caller asked to stop waiting (`stop` said so)
    Stopped,
}

#[derive(Default)]
struct St {
    outputs: Vec<(wl_output::WlOutput, String)>,
    shm: Option<wl_shm::WlShm>,
    // the frame in progress
    buf: Option<(Fmt, u32, u32, u32)>,
    buffer_done: bool,
    ready: bool,
    failed: bool,
    y_invert: bool,
    damage: Vec<(u32, u32, u32, u32)>,
    version: u32,
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for St {
    fn event(_: &mut Self, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<wl_output::WlOutput, usize> for St {
    fn event(st: &mut Self, _: &wl_output::WlOutput, ev: wl_output::Event, idx: &usize, _: &Connection, _: &QueueHandle<Self>) {
        if let wl_output::Event::Name { name } = ev {
            if let Some(o) = st.outputs.get_mut(*idx) {
                o.1 = name;
            }
        }
    }
}

impl Dispatch<wl_shm::WlShm, ()> for St {
    fn event(_: &mut Self, _: &wl_shm::WlShm, _: wl_shm::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<wl_shm_pool::WlShmPool, ()> for St {
    fn event(_: &mut Self, _: &wl_shm_pool::WlShmPool, _: wl_shm_pool::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<wl_buffer::WlBuffer, ()> for St {
    fn event(_: &mut Self, _: &wl_buffer::WlBuffer, _: wl_buffer::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<ZwlrScreencopyManagerV1, ()> for St {
    fn event(_: &mut Self, _: &ZwlrScreencopyManagerV1, _: <ZwlrScreencopyManagerV1 as wayland_client::Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<ZwlrScreencopyFrameV1, ()> for St {
    fn event(st: &mut Self, _: &ZwlrScreencopyFrameV1, ev: zwlr_screencopy_frame_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        use zwlr_screencopy_frame_v1::Event as E;
        match ev {
            E::Buffer { format, width, height, stride } => {
                if let WEnum::Value(f) = format {
                    if let Some(fmt) = Fmt::of(f) {
                        // the first format we understand wins (the compositor lists them in its own order of preference)
                        if st.buf.is_none() {
                            st.buf = Some((fmt, width, height, stride));
                        }
                    }
                }
                // version 1 and 2 compositors send no BufferDone: the Buffer event is the whole offer
                if st.version < 3 {
                    st.buffer_done = true;
                }
            }
            E::BufferDone => st.buffer_done = true,
            E::Flags { flags: WEnum::Value(f) } => st.y_invert = f.contains(zwlr_screencopy_frame_v1::Flags::YInvert),
            E::Damage { x, y, width, height } => st.damage.push((x, y, width, height)),
            E::Ready { .. } => st.ready = true,
            E::Failed => st.failed = true,
            _ => {}
        }
    }
}

/// what to look at and how
#[derive(Clone, Copy)]
pub struct Look<'a> {
    /// the output's name ("" or an unknown name: the first one)
    pub output: &'a str,
    /// the grid is this many columns wide
    pub cols: usize,
    /// answer only when the screen has changed (up to `wait_ms`); without it, at once
    pub damage: bool,
    pub wait_ms: u32,
    /// only this part of the output, in its logical pixels (x, y, width, height): the compositor has less to copy
    pub region: Option<(i32, i32, i32, i32)>,
}

pub struct Capturer {
    conn: Connection,
    queue: EventQueue<St>,
    qh: QueueHandle<St>,
    st: St,
    manager: ZwlrScreencopyManagerV1,
}

impl Capturer {
    /// a connection of its own to the compositor; Err says what is missing (the caller then falls back to `grim`)
    pub fn new() -> Result<Capturer, String> {
        let conn = Connection::connect_to_env().map_err(|e| format!("no Wayland connection: {e}"))?;
        let (globals, mut queue) = registry_queue_init::<St>(&conn).map_err(|e| format!("registry: {e}"))?;
        let qh = queue.handle();
        let manager = globals.bind::<ZwlrScreencopyManagerV1, _, _>(&qh, 1..=3, ()).map_err(|_| "the compositor has no wlr-screencopy".to_string())?;
        let version = globals.contents().with_list(|l| l.iter().find(|g| g.interface == "zwlr_screencopy_manager_v1").map(|g| g.version).unwrap_or(1));
        let mut st = St { version, ..Default::default() };
        st.shm = globals.bind::<wl_shm::WlShm, _, _>(&qh, 1..=1, ()).ok();
        let outs: Vec<(u32, u32)> = globals.contents().with_list(|l| l.iter().filter(|g| g.interface == "wl_output").map(|g| (g.name, g.version)).collect());
        for (i, (name, ver)) in outs.into_iter().enumerate() {
            let o = globals.registry().bind::<wl_output::WlOutput, _, _>(name, ver.min(4), &qh, i);
            st.outputs.push((o, String::new()));
        }
        // the output names arrive as events: one round trip
        queue.roundtrip(&mut st).map_err(|e| format!("round trip: {e}"))?;
        if st.shm.is_none() {
            return Err("the compositor has no wl_shm".into());
        }
        Ok(Capturer { conn, queue, qh, st, manager })
    }

    /// handle whatever has arrived, waiting up to `ms` for more
    fn pump(&mut self, ms: i32) -> Result<(), String> {
        self.queue.dispatch_pending(&mut self.st).map_err(|e| e.to_string())?;
        self.conn.flush().map_err(|e| e.to_string())?;
        if let Some(guard) = self.conn.prepare_read() {
            let mut p = libc::pollfd { fd: guard.connection_fd().as_raw_fd(), events: libc::POLLIN, revents: 0 };
            // SAFETY: `p` is one valid pollfd for a descriptor the connection owns for the length of this call
            let r = unsafe { libc::poll(&mut p, 1, ms) };
            if r > 0 {
                guard.read().map_err(|e| e.to_string())?;
            }
        }
        self.queue.dispatch_pending(&mut self.st).map_err(|e| e.to_string())?;
        Ok(())
    }

    /// one look as described by `look`; `stop` is asked while waiting, so a wait for a change is cut short within a quarter of a second
    pub fn grab(&mut self, look: &Look, stop: &dyn Fn() -> bool) -> Result<Got, String> {
        let Look { output, cols, damage, wait_ms, region } = *look;
        let out = self.st.outputs.iter().find(|(_, n)| n == output).or_else(|| self.st.outputs.first()).map(|(o, _)| o.clone()).ok_or("no output")?;
        self.st.buf = None;
        self.st.buffer_done = false;
        self.st.ready = false;
        self.st.failed = false;
        self.st.y_invert = false;
        self.st.damage.clear();
        let frame = match region {
            Some((x, y, w, h)) => self.manager.capture_output_region(0, &out, x, y, w, h, &self.qh, ()),
            None => self.manager.capture_output(0, &out, &self.qh, ()),
        };
        let end = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while !self.st.buffer_done && !self.st.failed {
            if std::time::Instant::now() > end {
                frame.destroy();
                return Err("the compositor did not offer a buffer".into());
            }
            self.pump(100)?;
        }
        let Some((fmt, w, h, stride)) = self.st.buf.filter(|_| !self.st.failed) else {
            frame.destroy();
            return Err("the compositor offered no pixel format this code reads".into());
        };
        let size = stride as usize * h as usize;
        // SAFETY: memfd_create with a valid NUL-terminated name and flags; the result is checked
        let raw = unsafe { libc::memfd_create(c"neri-keyboard-look".as_ptr(), libc::MFD_CLOEXEC) };
        if raw < 0 {
            frame.destroy();
            return Err("memfd_create failed".into());
        }
        // SAFETY: `raw` is a fresh descriptor nobody else owns
        let fd = unsafe { OwnedFd::from_raw_fd(raw) };
        // SAFETY: ftruncate on the descriptor we own to the size of the picture
        if unsafe { libc::ftruncate(fd.as_raw_fd(), size as libc::off_t) } != 0 {
            frame.destroy();
            return Err("ftruncate failed".into());
        }
        let pool = self.st.shm.as_ref().ok_or("no wl_shm")?.create_pool(std::os::fd::AsFd::as_fd(&fd), size as i32, &self.qh, ());
        // the buffer is made in the format the compositor offered
        let wl_fmt = match fmt {
            Fmt::Bgr => wl_shm::Format::Xrgb8888,
            Fmt::Rgb => wl_shm::Format::Xbgr8888,
            Fmt::Rgb10 => wl_shm::Format::Xrgb2101010,
            Fmt::Bgr10 => wl_shm::Format::Xbgr2101010,
        };
        let buffer = pool.create_buffer(0, w as i32, h as i32, stride as i32, wl_fmt, &self.qh, ());
        if damage && self.st.version >= 2 {
            frame.copy_with_damage(&buffer);
        } else {
            frame.copy(&buffer);
        }
        let started = std::time::Instant::now();
        let mut result = Got::Quiet;
        loop {
            if let Err(e) = self.pump(250) {
                frame.destroy();
                buffer.destroy();
                pool.destroy();
                return Err(e);
            }
            if self.st.ready {
                result = Got::Frame(Frame { cols: 0, rgb: vec![], damage: 1.0 });
                break;
            }
            if self.st.failed {
                frame.destroy();
                buffer.destroy();
                pool.destroy();
                return Err("the compositor could not copy the screen".into());
            }
            if stop() {
                result = Got::Stopped;
                break;
            }
            if started.elapsed() > std::time::Duration::from_millis(wait_ms as u64) {
                break;
            }
        }
        let mut got = result;
        if let Got::Frame(f) = &mut got {
            let (cols, rows) = (cols.max(1), ((cols.max(1) * h as usize + w as usize / 2) / w.max(1) as usize).max(1));
            // SAFETY: a read-only shared mapping of `size` bytes of the memfd we own; it is unmapped below, before the descriptor is closed, and
            // the compositor is done writing (Ready arrived)
            let map = unsafe { libc::mmap(std::ptr::null_mut(), size, libc::PROT_READ, libc::MAP_SHARED, fd.as_raw_fd(), 0) };
            if map == libc::MAP_FAILED {
                frame.destroy();
                buffer.destroy();
                pool.destroy();
                return Err("mmap failed".into());
            }
            // SAFETY: `map` points at `size` readable bytes for as long as it is mapped (until munmap just below); nothing writes it any more
            let data = unsafe { std::slice::from_raw_parts(map as *const u8, size) };
            f.rgb = downsample(data, Shape { stride: stride as usize, w: w as usize, h: h as usize, fmt, y_invert: self.st.y_invert }, cols, rows);
            f.cols = cols;
            let area: u64 = self.st.damage.iter().map(|d| d.2 as u64 * d.3 as u64).sum();
            f.damage = if self.st.damage.is_empty() { 1.0 } else { (area as f32 / (w as f32 * h as f32)).min(1.0) };
            // SAFETY: unmapping exactly what was mapped above; `data` is not used after this
            unsafe { libc::munmap(map, size) };
        }
        // the frame, the buffer and the pool go back to the compositor and the memfd closes: nothing stays resident
        frame.destroy();
        buffer.destroy();
        pool.destroy();
        let _ = self.conn.flush();
        Ok(got)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// a 12 x 6 picture, 4 bytes a pixel: left half one colour, right half another
    fn picture(fmt: Fmt) -> Vec<u8> {
        let (l, r) = ([200u8, 30, 20], [20u8, 40, 220]);
        let mut d = vec![];
        for _ in 0..6 {
            for x in 0..12 {
                let c = if x < 6 { l } else { r };
                match fmt {
                    Fmt::Bgr => d.extend([c[2], c[1], c[0], 255]),
                    Fmt::Rgb => d.extend([c[0], c[1], c[2], 255]),
                    Fmt::Rgb10 => d.extend((((c[0] as u32) << 2) << 20 | ((c[1] as u32) << 2) << 10 | ((c[2] as u32) << 2)).to_le_bytes()),
                    Fmt::Bgr10 => d.extend((((c[2] as u32) << 2) << 20 | ((c[1] as u32) << 2) << 10 | ((c[0] as u32) << 2)).to_le_bytes()),
                }
            }
        }
        d
    }

    #[test]
    fn every_pixel_layout_gives_the_same_colours() {
        for fmt in [Fmt::Bgr, Fmt::Rgb, Fmt::Rgb10, Fmt::Bgr10] {
            let g = downsample(&picture(fmt), Shape { stride: 12 * 4, w: 12, h: 6, fmt, y_invert: false }, 2, 1);
            assert_eq!(g.len(), 6, "{fmt:?}");
            // red-ish on the left, blue-ish on the right (10-bit loses the two low bits)
            assert!(g[0] > 190 && g[2] < 30, "{fmt:?} left {:?}", &g[0..3]);
            assert!(g[5] > 210 && g[3] < 30, "{fmt:?} right {:?}", &g[3..6]);
        }
    }

    #[test]
    fn a_stride_wider_than_the_row_is_respected() {
        // rows padded to 64 bytes: reading with stride 48 would mix rows; with 64 it is exact
        let mut d = vec![];
        for _ in 0..4 {
            for _ in 0..12 {
                d.extend([10u8, 20, 30, 255]);
            }
            d.extend([0u8; 16]);
        }
        let g = downsample(&d, Shape { stride: 64, w: 12, h: 4, fmt: Fmt::Bgr, y_invert: false }, 2, 1);
        assert!(g.iter().all(|v| [30, 20, 10].contains(v)), "{g:?}");
    }

    #[test]
    fn a_picture_stored_upside_down_is_turned_back() {
        // top half red, bottom half blue, stored inverted: with y_invert the top of the result is the bottom of the buffer
        let mut d = vec![];
        for y in 0..6 {
            for _ in 0..4 {
                d.extend(if y < 3 { [0u8, 0, 255, 255] } else { [255u8, 0, 0, 255] });
            }
        }
        let g = downsample(&d, Shape { stride: 16, w: 4, h: 6, fmt: Fmt::Bgr, y_invert: true }, 1, 2);
        // row 0 of the result comes from the buffer's last rows: blue (B=255 stored as the first byte is blue in BGR)
        assert!(g[2] > 200 && g[0] < 50, "top row after inversion: {:?}", &g[0..3]);
        assert!(g[3] > 200 && g[5] < 50, "bottom row after inversion: {:?}", &g[3..6]);
    }

    #[test]
    fn a_short_buffer_does_not_panic() {
        let g = downsample(&[1, 2, 3, 4], Shape { stride: 4, w: 12, h: 6, fmt: Fmt::Bgr, y_invert: false }, 4, 2);
        assert_eq!(g.len(), 4 * 2 * 3);
    }

    /// the compositor's cost of a look, for the full output and for a small region (run by hand against a nested niri; the caller measures niri's
    /// CPU around it): NERI_BENCH=full|region NERI_BENCH_N=200
    #[test]
    #[ignore]
    fn bench_looks() {
        let mut c = Capturer::new().expect("capturer");
        let n: usize = std::env::var("NERI_BENCH_N").ok().and_then(|v| v.parse().ok()).unwrap_or(200);
        let region = match std::env::var("NERI_BENCH").as_deref() {
            Ok("region") => Some((100, 100, 96, 54)),
            Ok("strip") => Some((0, 300, 1280, 60)),
            _ => None,
        };
        // "wait": N seconds of looks that wait for damage (what the sampler does on a screen that stays the same)
        if std::env::var("NERI_BENCH").as_deref() == Ok("wait") {
            let end = std::time::Instant::now() + std::time::Duration::from_secs(n as u64);
            let (mut frames, mut quiet) = (0, 0);
            while std::time::Instant::now() < end {
                match c.grab(&Look { output: "", cols: 96, damage: true, wait_ms: 1500, region: None }, &|| false) {
                    Ok(Got::Frame(_)) => frames += 1,
                    _ => quiet += 1,
                }
            }
            eprintln!("BENCH wait: {frames} frames, {quiet} quiet in {n} s");
            return;
        }
        let t = std::time::Instant::now();
        for _ in 0..n {
            let look = Look { output: "", cols: 96, damage: false, wait_ms: 1500, region };
            assert!(matches!(c.grab(&look, &|| false), Ok(Got::Frame(_))));
        }
        eprintln!("BENCH {:?}: {n} looks in {:.0} ms ({:.1} ms each)", std::env::var("NERI_BENCH"), t.elapsed().as_secs_f64() * 1000.0, t.elapsed().as_secs_f64() * 1000.0 / n as f64);
    }
}

//! Screen capture with the Windows GDI: screen grabs, window list for the hover highlight,
//! scrolling capture, GIF video recording and the global hotkey.

use crate::util::gif_frame_limit;
use image::RgbaImage;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const MAX_CAPTURE_BYTES: usize = 512 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScreenRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

#[derive(Clone, Debug)]
pub struct WinInfo {
    /// Rectangle relative to the grabbed monitor's origin.
    pub rect: [i32; 4],
}

pub struct Grab {
    pub img: RgbaImage,
    pub origin: ScreenRect,
    pub windows: Vec<WinInfo>,
}

fn hwnd(v: isize) -> HWND {
    HWND(v as *mut core::ffi::c_void)
}

pub fn cursor_pos() -> (i32, i32) {
    let mut p = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    (p.x, p.y)
}

/// The monitor the mouse pointer is on.
pub fn monitor_at_cursor() -> ScreenRect {
    let (x, y) = cursor_pos();
    monitor_at(x, y)
}

pub fn monitor_at(x: i32, y: i32) -> ScreenRect {
    unsafe {
        let mon = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(mon, &mut mi).as_bool() {
            let r = mi.rcMonitor;
            return ScreenRect {
                x: r.left,
                y: r.top,
                w: r.right - r.left,
                h: r.bottom - r.top,
            };
        }
        ScreenRect {
            x: 0,
            y: 0,
            w: GetSystemMetrics(SM_CXSCREEN),
            h: GetSystemMetrics(SM_CYSCREEN),
        }
    }
}

/// All monitors together (virtual screen).
pub fn virtual_screen() -> ScreenRect {
    unsafe {
        ScreenRect {
            x: GetSystemMetrics(SM_XVIRTUALSCREEN),
            y: GetSystemMetrics(SM_YVIRTUALSCREEN),
            w: GetSystemMetrics(SM_CXVIRTUALSCREEN),
            h: GetSystemMetrics(SM_CYVIRTUALSCREEN),
        }
    }
}

/// Copies a rectangle of the screen (physical pixels), optionally with the mouse pointer.
pub fn grab_rect(r: ScreenRect, with_cursor: bool) -> RgbaImage {
    let (w, h) = (r.w.max(1), r.h.max(1));
    let len = w as usize * h as usize * 4;
    let mut buf = Vec::<u8>::new();
    if len > MAX_CAPTURE_BYTES || buf.try_reserve_exact(len).is_err() {
        return RgbaImage::new(0, 0);
    }
    buf.resize(len, 0);
    unsafe {
        let screen = GetDC(HWND::default());
        if screen.is_invalid() {
            return RgbaImage::new(0, 0);
        }
        let mem = CreateCompatibleDC(screen);
        let bmp = CreateCompatibleBitmap(screen, w, h);
        let old = SelectObject(mem, bmp);
        let copied = !mem.is_invalid()
            && !bmp.is_invalid()
            && !old.is_invalid()
            && BitBlt(
                mem,
                0,
                0,
                w,
                h,
                screen,
                r.x,
                r.y,
                ROP_CODE(SRCCOPY.0 | CAPTUREBLT.0),
            )
            .is_ok();
        if copied && with_cursor {
            draw_cursor(mem, r.x, r.y);
        }
        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        // GetDIBits needs the bitmap to be deselected before reading it.
        SelectObject(mem, old);
        let complete = copied
            && GetDIBits(
                mem,
                bmp,
                0,
                h as u32,
                Some(buf.as_mut_ptr() as *mut _),
                &mut bmi,
                DIB_RGB_COLORS,
            ) == h;
        let _ = DeleteObject(bmp);
        let _ = DeleteDC(mem);
        ReleaseDC(HWND::default(), screen);
        if !complete {
            return RgbaImage::new(0, 0);
        }
    }
    for px in buf.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
        px[3] = 255;
    }
    RgbaImage::from_raw(w as u32, h as u32, buf).unwrap_or_else(|| RgbaImage::new(1, 1))
}

unsafe fn draw_cursor(dc: HDC, ox: i32, oy: i32) {
    let mut ci = CURSORINFO {
        cbSize: std::mem::size_of::<CURSORINFO>() as u32,
        ..Default::default()
    };
    if GetCursorInfo(&mut ci).is_err() || ci.flags.0 & CURSOR_SHOWING.0 == 0 {
        return;
    }
    let icon = HICON(ci.hCursor.0);
    let mut ii = ICONINFO::default();
    let (mut hx, mut hy) = (0, 0);
    if GetIconInfo(icon, &mut ii).is_ok() {
        hx = ii.xHotspot as i32;
        hy = ii.yHotspot as i32;
        if !ii.hbmMask.is_invalid() {
            let _ = DeleteObject(ii.hbmMask);
        }
        if !ii.hbmColor.is_invalid() {
            let _ = DeleteObject(ii.hbmColor);
        }
    }
    let _ = DrawIconEx(
        dc,
        ci.ptScreenPos.x - ox - hx,
        ci.ptScreenPos.y - oy - hy,
        icon,
        0,
        0,
        0,
        HBRUSH::default(),
        DI_NORMAL,
    );
}

struct EnumCtx {
    list: Vec<RECT>,
    own_pid: u32,
}

unsafe extern "system" fn enum_cb(h: HWND, lp: LPARAM) -> BOOL {
    let ctx = &mut *(lp.0 as *mut EnumCtx);
    if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() {
        return TRUE;
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(h, Some(&mut pid));
    if pid == ctx.own_pid {
        return TRUE;
    }
    // Explorer's desktop and wallpaper hosts can cover an entire monitor,
    // but neither is a window the user chose to capture.
    let mut name = [0; 32];
    let n = GetClassNameW(h, &mut name) as usize;
    if h == GetShellWindow() || name[..n].iter().copied().eq("WorkerW".encode_utf16()) {
        return TRUE;
    }
    let mut cloaked = 0u32;
    let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut _ as *mut _, 4);
    if cloaked != 0 {
        return TRUE;
    }
    let mut r = RECT::default();
    if DwmGetWindowAttribute(
        h,
        DWMWA_EXTENDED_FRAME_BOUNDS,
        &mut r as *mut _ as *mut _,
        std::mem::size_of::<RECT>() as u32,
    )
    .is_err()
    {
        let _ = GetWindowRect(h, &mut r);
    }
    if r.right - r.left < 8 || r.bottom - r.top < 8 {
        return TRUE;
    }
    ctx.list.push(r);
    TRUE
}

/// Visible top-level windows, topmost first, as rectangles relative to `origin`.
pub fn list_windows(origin: ScreenRect) -> Vec<WinInfo> {
    let mut ctx = EnumCtx {
        list: Vec::new(),
        own_pid: std::process::id(),
    };
    unsafe {
        let _ = EnumWindows(Some(enum_cb), LPARAM(&mut ctx as *mut _ as isize));
    }
    ctx.list
        .into_iter()
        .map(|r| WinInfo {
            rect: [
                r.left - origin.x,
                r.top - origin.y,
                r.right - origin.x,
                r.bottom - origin.y,
            ],
        })
        .collect()
}

pub fn hide_window(h: isize) {
    if h != 0 {
        unsafe {
            let _ = ShowWindow(hwnd(h), SW_HIDE);
        }
    }
}
/// The UI must be drawable again for eframe to process the captured pixels.
/// A selection may still follow, so this worker never claims keyboard focus.
pub fn wake_window(h: isize) {
    if h != 0 {
        unsafe {
            let window = hwnd(h);
            let mode = if IsIconic(window).as_bool() {
                SW_SHOWNOACTIVATE
            } else {
                SW_SHOWNA
            };
            let _ = ShowWindowAsync(window, mode);
        }
    }
}

/// Called once on the window thread after the selection has been dismissed.
pub fn activate_editor(h: isize) -> bool {
    if h == 0 {
        return false;
    }
    unsafe {
        let window = hwnd(h);
        if IsIconic(window).as_bool() {
            let _ = ShowWindow(window, SW_RESTORE);
        } else if !IsWindowVisible(window).as_bool() {
            let _ = ShowWindow(window, SW_SHOW);
        }
        if GetForegroundWindow() != window {
            let _ = SetForegroundWindow(window);
        }
        // A restored window can be active on this UI thread without having a
        // keyboard target, especially for full-screen captures without an overlay.
        if GetActiveWindow() != window {
            let _ = SetActiveWindow(window);
        }
        let _ = SetFocus(window);
        GetForegroundWindow() == window
    }
}
/// Keeps a window out of screenshots and recordings (used for the recording bar).
pub fn exclude_from_capture(h: isize, exclude: bool) {
    if h != 0 {
        unsafe {
            let _ = SetWindowDisplayAffinity(
                hwnd(h),
                if exclude {
                    WDA_EXCLUDEFROMCAPTURE
                } else {
                    WDA_NONE
                },
            );
        }
    }
}

/// Grabs the monitor under the mouse (or all monitors) after hiding our window.
pub fn grab_screen(all_monitors: bool, with_cursor: bool) -> Grab {
    let origin = if all_monitors {
        virtual_screen()
    } else {
        monitor_at_cursor()
    };
    let img = grab_rect(origin, with_cursor);
    let windows = list_windows(origin);
    Grab {
        img,
        origin,
        windows,
    }
}

// ------------------------------------------------------------------ scrolling capture

fn wheel(notches: i32) {
    let input = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: 0,
                dy: 0,
                mouseData: (notches * 120) as u32,
                dwFlags: MOUSEEVENTF_WHEEL,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    unsafe {
        SendInput(&[input], std::mem::size_of::<INPUT>() as i32);
    }
}

fn row_sig(img: &RgbaImage, y: u32) -> u64 {
    let w = img.width();
    let mut h: u64 = 1469598103934665603;
    let step = (w / 64).max(1);
    // Ignore a scrollbar on wide selections, but never skip every sample
    // when the user selected only a narrow column.
    let mut x = if w > 20 { 2 } else { 0 };
    let end = if w > 40 { w - 18 } else { w };
    while x < end {
        let p = img.get_pixel(x, y).0;
        h = (h ^ (p[0] as u64 | (p[1] as u64) << 8 | (p[2] as u64) << 16))
            .wrapping_mul(1099511628211);
        x += step;
    }
    h
}

/// Finds how many rows the content moved up between two grabs (ignores fixed header/footer).
fn find_shift(prev: &[u64], cur: &[u64], top: usize, bottom: usize) -> Option<usize> {
    let h = prev.len();
    let (lo, hi) = (top, h.saturating_sub(bottom));
    if hi <= lo + 8 {
        return None;
    }
    for dy in 1..(hi - lo) {
        let mut total = 0;
        let mut miss = 0;
        let mut matched = None;
        let mut varied = false;
        let mut r = lo;
        while r + dy < hi {
            total += 1;
            if prev[r + dy] != cur[r] {
                miss += 1;
                if miss * 50 > (hi - lo) {
                    break;
                }
            } else {
                varied |= *matched.get_or_insert(cur[r]) != cur[r];
            }
            r += 1;
        }
        // A featureless margin alone cannot establish the offset.
        if varied && total >= 8 && miss * 50 <= total {
            return Some(dy);
        }
    }
    None
}

/// Scrolling capture: scrolls the window under the rectangle with the mouse wheel and
/// stitches the screens together until the content stops moving.
pub fn scroll_capture(r: ScreenRect, cancel: Arc<AtomicBool>) -> RgbaImage {
    if unsafe { SetCursorPos(r.x + r.w / 2, r.y + r.h / 2) }.is_err() {
        return RgbaImage::new(0, 0);
    }
    std::thread::sleep(Duration::from_millis(250));
    stitch_scroll(grab_rect(r, false), || {
        let (x, y) = cursor_pos();
        if cancel.load(Ordering::Relaxed) || x < r.x || y < r.y || x >= r.x + r.w || y >= r.y + r.h
        {
            return None;
        }
        wheel(-3);
        std::thread::sleep(Duration::from_millis(420));
        Some(grab_rect(r, false))
    })
}

fn stitch_scroll(first: RgbaImage, mut next: impl FnMut() -> Option<RgbaImage>) -> RgbaImage {
    if first.width() == 0 || first.height() == 0 {
        return first;
    }
    let h = first.height() as usize;
    let w = first.width();
    let mut prev_sigs: Vec<u64> = (0..h as u32).map(|y| row_sig(&first, y)).collect();
    let stride = w as usize * 4;
    let mut pixels = first.into_raw();
    let mut header = 0usize;
    let mut footer = 0usize;
    let mut total_h = h;
    for i in 0..80 {
        let Some(cur) = next() else { break };
        if cur.dimensions() != (w, h as u32) {
            return RgbaImage::new(0, 0);
        }
        let sigs: Vec<u64> = (0..h as u32).map(|y| row_sig(&cur, y)).collect();
        if sigs == prev_sigs {
            break;
        }
        if i == 0 {
            // fixed parts: identical rows at the top and bottom
            header = sigs
                .iter()
                .zip(prev_sigs.iter())
                .take_while(|(a, b)| a == b)
                .count()
                .min(h / 3);
            footer = sigs
                .iter()
                .rev()
                .zip(prev_sigs.iter().rev())
                .take_while(|(a, b)| a == b)
                .count()
                .min(h / 3);
        }
        let Some(dy) = find_shift(&prev_sigs, &sigs, header, footer) else {
            break;
        };
        if total_h + dy > 32_000 || (total_h + dy) * stride > MAX_CAPTURE_BYTES {
            break;
        }
        // Replace the previous fixed footer with the new strip and current
        // footer. Keeping one buffer avoids duplicating the full stitched page.
        if pixels.try_reserve_exact(dy * stride).is_err() {
            return RgbaImage::new(0, 0);
        }
        pixels.truncate((total_h - footer) * stride);
        pixels.extend_from_slice(&cur.as_raw()[(h - footer - dy) * stride..]);
        total_h += dy;
        prev_sigs = sigs;
    }
    RgbaImage::from_raw(w, total_h as u32, pixels).unwrap_or_default()
}

#[cfg(test)]
mod scrolling_tests {
    use super::*;

    fn page(width: u32, height: u32, offset: u32) -> RgbaImage {
        RgbaImage::from_fn(width, height, |x, y| {
            let row = if y < 4 {
                250
            } else if y >= height - 3 {
                251
            } else {
                (offset + y) as u8
            };
            image::Rgba([row, x as u8, 0, 255])
        })
    }

    #[test]
    fn scroll_keeps_one_header_and_footer_and_stops_at_repeated_page() {
        for width in [4, 17, 20, 40, 350] {
            let mut offsets = [10, 22, 32, 32, 42].into_iter();
            let img = stitch_scroll(page(width, 48, 0), || {
                offsets.next().map(|offset| page(width, 48, offset))
            });
            assert_eq!(img, page(width, 80, 0));
            assert_eq!(offsets.next(), Some(42));
        }
    }

    #[test]
    fn blank_margins_do_not_prove_a_scroll_overlap() {
        let mut a = [1; 32];
        let mut b = [2; 32];
        a[22..].fill(0);
        b[..10].fill(0);
        assert_eq!(find_shift(&a, &b, 0, 0), None);
    }
}

// ------------------------------------------------------------------ GIF video recording

type Frames = Vec<(RgbaImage, u16)>;

pub struct Recording {
    pub frames: Frames,
    pub path: Option<PathBuf>,
    pub warning: Option<String>,
}

enum Control {
    Pause,
    Resume(Duration),
    Stop(Duration),
    Cancel,
}

pub struct Recorder {
    control: Sender<Control>,
    pub frames: Arc<AtomicUsize>,
    pub limit: usize,
    started: Instant,
    paused_at: Option<Instant>,
    paused_total: Duration,
    pub done: Receiver<Result<Option<Recording>, String>>,
}

impl Recorder {
    pub fn elapsed(&self) -> Duration {
        let now = self.paused_at.unwrap_or_else(Instant::now);
        now.duration_since(self.started)
            .saturating_sub(self.paused_total)
    }

    pub fn paused(&self) -> bool {
        self.paused_at.is_some()
    }

    pub fn toggle_pause(&mut self) {
        let command = if let Some(t) = self.paused_at.take() {
            self.paused_total += t.elapsed();
            Control::Resume(self.paused_total)
        } else {
            self.paused_at = Some(Instant::now());
            Control::Pause
        };
        let _ = self.control.send(command);
    }

    pub fn finish(&self, discard: bool) {
        let command = if discard {
            Control::Cancel
        } else {
            Control::Stop(self.elapsed())
        };
        let _ = self.control.send(command);
    }
}

fn frame_size(rect: ScreenRect, max_width: u32) -> (u32, u32) {
    let source_width = rect.w.max(1) as u32;
    let width = source_width.min(max_width.clamp(320, 3840));
    let height = ((rect.h.max(1) as u64 * width as u64) / source_width as u64).max(1) as u32;
    (width, height)
}

fn frame_delay(elapsed: Duration, encoded: &mut Duration) -> u16 {
    // Round the timeline, carrying fractions of a hundredth across frames.
    // Rounding each 30 fps interval independently would shorten the GIF by 10%.
    let remaining = elapsed.saturating_sub(*encoded);
    let delay = ((remaining.as_millis() + 5) / 10).clamp(2, u16::MAX as u128) as u16;
    *encoded += Duration::from_millis(u64::from(delay) * 10);
    delay
}

fn finish_recording(frames: Frames, path: Option<PathBuf>, limited: bool) -> Recording {
    let mut notes = Vec::new();
    if limited {
        notes.push("Aufnahme am Speicherlimit gestoppt".to_owned());
    }
    let Some(path) = path else {
        return Recording {
            frames,
            path: None,
            warning: notes.pop(),
        };
    };
    // Hand ownership to the shared encoder without duplicating whole frames.
    let shared: Vec<_> = frames
        .into_iter()
        .map(|(img, delay)| (Arc::new(img), delay))
        .collect();
    let result = (|| {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        if path.exists() {
            return Err("Diese Datei existiert bereits".to_owned());
        }
        crate::util::save_gif(&shared, &path)
    })();
    let path = match result {
        Ok(()) => Some(path),
        Err(error) => {
            notes.push(format!(
                "Speichern fehlgeschlagen ({error}). Bitte im Editor speichern."
            ));
            None
        }
    };
    let frames = shared
        .into_iter()
        .map(|(img, delay)| (Arc::unwrap_or_clone(img), delay))
        .collect();
    Recording {
        frames,
        path,
        warning: (!notes.is_empty()).then(|| notes.join(". ")),
    }
}

/// Frames stay in memory until a stop command. A closed control channel acts as
/// cancel, even if the frame budget was reached just before the UI disappeared.
pub fn start_gif(
    rect: ScreenRect,
    fps: u32,
    path: Option<PathBuf>,
    cursor: bool,
    max_width: u32,
) -> Recorder {
    record_with(rect, fps, path, max_width, move || grab_rect(rect, cursor))
}

fn record_with(
    rect: ScreenRect,
    fps: u32,
    path: Option<PathBuf>,
    max_width: u32,
    mut next_image: impl FnMut() -> RgbaImage + Send + 'static,
) -> Recorder {
    let (control, commands) = mpsc::channel();
    let (done_tx, done) = mpsc::channel();
    let frames = Arc::new(AtomicUsize::new(0));
    let count = frames.clone();
    let started = Instant::now();
    let (w, h) = frame_size(rect, max_width);
    let limit = gif_frame_limit((w, h));
    std::thread::spawn(move || {
        let result = (|| -> Result<Option<Recording>, String> {
            if rect.w <= 0
                || rect.h <= 0
                || rect.w as i64 * rect.h as i64 > 32 * 1024 * 1024
                || limit < 1
            {
                return Err(
                    "Bereich zu groß für ein GIF. Bitte einen kleineren Bereich wählen.".into(),
                );
            }
            let interval = Duration::from_secs_f64(1.0 / fps.clamp(2, 30) as f64);
            let mut next = started;
            let mut last_time = Duration::ZERO;
            let mut encoded = Duration::ZERO;
            let mut paused = false;
            let mut paused_total = Duration::ZERO;
            let mut images: Frames = Vec::new();
            loop {
                // Leave the worker idle when paused or full. A user cancellation
                // still wins until the recording bar confirms the stop.
                let command = if paused || images.len() >= limit {
                    commands.recv().unwrap_or(Control::Cancel)
                } else {
                    match commands.recv_timeout(next.saturating_duration_since(Instant::now())) {
                        Ok(cmd) => cmd,
                        Err(mpsc::RecvTimeoutError::Disconnected) => Control::Cancel,
                        Err(mpsc::RecvTimeoutError::Timeout) => {
                            let now = Instant::now();
                            let time = now.duration_since(started).saturating_sub(paused_total);
                            let mut img = next_image();
                            if img.dimensions() != (rect.w as u32, rect.h as u32) {
                                // The source may disappear mid-recording. Recover only the
                                // complete frames, and never write a partial clip automatically.
                                if commands
                                    .try_iter()
                                    .any(|cmd| matches!(cmd, Control::Cancel))
                                {
                                    return Ok(None);
                                }
                                if let Some((_, delay)) = images.last_mut() {
                                    *delay = frame_delay(time, &mut encoded);
                                    return Ok(Some(Recording {
                                        frames: images,
                                        path: None,
                                        warning: Some(
                                            "Bildschirmaufnahme unterbrochen. Bisherige Bilder im Editor geöffnet. Bitte das GIF speichern.".into()
                                        ),
                                    }));
                                }
                                return Err("Bildschirm konnte nicht aufgenommen werden".into());
                            }
                            if img.dimensions() != (w, h) {
                                img = image::imageops::resize(
                                    &img,
                                    w,
                                    h,
                                    image::imageops::FilterType::Triangle,
                                );
                            }
                            next = (next + interval).max(now);
                            if let Some((prev, delay)) = images.last_mut() {
                                let elapsed = time.saturating_sub(last_time);
                                // Static screens need only one frame, until the
                                // longest representable GIF delay is reached.
                                if *prev == img && elapsed < Duration::from_secs(650) {
                                    continue;
                                }
                                *delay = frame_delay(time, &mut encoded);
                            }
                            // The delay becomes known at the next change or on stop.
                            images.push((img, 0));
                            count.store(images.len(), Ordering::Relaxed);
                            last_time = time;
                            continue;
                        }
                    }
                };
                match command {
                    Control::Pause => paused = true,
                    Control::Resume(total) => {
                        paused = false;
                        paused_total = total;
                        next = Instant::now();
                    }
                    Control::Cancel => return Ok(None),
                    Control::Stop(duration) => {
                        let (_, delay) = images.last_mut().ok_or("Keine Bilder aufgenommen")?;
                        *delay = frame_delay(duration, &mut encoded);
                        let limited = images.len() >= limit;
                        return Ok(Some(finish_recording(images, path, limited)));
                    }
                }
            }
        })();
        let _ = done_tx.send(result);
    });
    Recorder {
        control,
        frames,
        limit,
        started,
        paused_at: None,
        paused_total: Duration::ZERO,
        done,
    }
}

#[cfg(test)]
mod recording_tests {
    use super::*;

    #[test]
    fn memory_budget_uses_scaled_frame_dimensions() {
        let source = ScreenRect {
            w: 3840,
            h: 2160,
            ..Default::default()
        };
        let size = frame_size(source, 1280);
        assert_eq!(size, (1280, 720));
        assert_eq!(gif_frame_limit(size), 145);
        let mut encoded = Duration::ZERO;
        assert_eq!(frame_delay(Duration::from_millis(100), &mut encoded), 10);
        assert_eq!(frame_delay(Duration::from_millis(100), &mut encoded), 2);
    }

    #[test]
    fn gif_timeline_keeps_ten_seconds_at_every_supported_frame_rate() {
        for fps in 2..=30 {
            let mut encoded = Duration::ZERO;
            let mut ticks = 0u32;
            for frame in 1..=fps * 10 {
                let elapsed = Duration::from_secs_f64(f64::from(frame) / f64::from(fps));
                let delay = frame_delay(elapsed, &mut encoded);
                assert!(delay >= 2);
                ticks += u32::from(delay);
            }
            assert_eq!(ticks, 1000, "{fps} fps");
        }
    }

    #[test]
    fn private_recording_keeps_frames_and_reports_the_limit() {
        let frames = vec![(RgbaImage::new(8, 8), 10)];
        let result = finish_recording(frames, None, true);
        assert_eq!(result.frames.len(), 1);
        assert!(result.path.is_none());
        assert!(result.warning.is_some());
    }

    #[test]
    fn interrupted_recording_preserves_only_completed_frames_unless_discarded() {
        let rect = ScreenRect {
            w: 12,
            h: 10,
            ..Default::default()
        };
        let dir = crate::util::test_dir("record-interrupted");
        let path = dir.join("video.gif");
        let timeout = Duration::from_secs(3);
        for discard in [false, true] {
            let (started, wait) = mpsc::channel();
            let (release, resume) = mpsc::channel();
            let mut index = 0;
            let recorder = record_with(rect, 30, Some(path.clone()), 1280, move || {
                index += 1;
                if index == 3 {
                    started.send(()).unwrap();
                    resume.recv_timeout(timeout).unwrap();
                    RgbaImage::default()
                } else {
                    RgbaImage::from_pixel(12, 10, image::Rgba([index, 0, 0, 255]))
                }
            });
            wait.recv_timeout(timeout).unwrap();
            if discard {
                recorder.finish(true);
            }
            release.send(()).unwrap();
            let result = recorder.done.recv_timeout(timeout).unwrap().unwrap();
            assert!(!path.exists());
            assert_eq!(result.is_none(), discard);
            if let Some(clip) = result {
                assert!(clip.path.is_none() && clip.warning.is_some());
                assert_eq!(clip.frames.len(), 2);
                assert!(clip.frames.iter().all(|(_, delay)| *delay >= 2));
            }
        }
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn synthetic_capture_respects_stop_and_discard() {
        let rect = ScreenRect {
            w: 12,
            h: 10,
            ..Default::default()
        };
        let timeout = Duration::from_secs(3);
        for discard in [false, true] {
            let (ready, wait) = mpsc::channel();
            let mut recorder = record_with(rect, 10, None, 1280, move || {
                ready.send(()).unwrap();
                RgbaImage::from_pixel(12, 10, image::Rgba([1, 2, 3, 255]))
            });
            wait.recv_timeout(timeout).unwrap();
            recorder.toggle_pause();
            assert!(recorder.paused());
            recorder.toggle_pause();
            assert!(!recorder.paused());
            recorder.finish(discard);
            let saved = recorder.done.recv_timeout(timeout).unwrap().unwrap();
            assert_eq!(saved.is_none(), discard);
            if let Some(recording) = saved {
                assert!(recording.path.is_none());
                assert_eq!(recording.frames.len(), 1);
                assert_eq!(recording.frames[0].0.dimensions(), (12, 10));
            }
        }
    }
}

// ------------------------------------------------------------------ global hotkey

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Hotkey {
    PrintScreen,
    CtrlPrint,
    ShiftPrint,
    CtrlShiftC,
    None,
}
impl Hotkey {
    pub fn all() -> &'static [Hotkey] {
        &[
            Hotkey::PrintScreen,
            Hotkey::CtrlPrint,
            Hotkey::ShiftPrint,
            Hotkey::CtrlShiftC,
            Hotkey::None,
        ]
    }
    pub fn label(&self) -> &'static str {
        match self {
            Hotkey::PrintScreen => "Druck",
            Hotkey::CtrlPrint => "Strg+Druck",
            Hotkey::ShiftPrint => "Umschalt+Druck",
            Hotkey::CtrlShiftC => "Strg+Umschalt+C",
            Hotkey::None => "Keines",
        }
    }
    fn code(&self) -> Option<(HOT_KEY_MODIFIERS, u32)> {
        match self {
            Hotkey::PrintScreen => Some((MOD_NOREPEAT, VK_SNAPSHOT.0 as u32)),
            Hotkey::CtrlPrint => Some((MOD_NOREPEAT | MOD_CONTROL, VK_SNAPSHOT.0 as u32)),
            Hotkey::ShiftPrint => Some((MOD_NOREPEAT | MOD_SHIFT, VK_SNAPSHOT.0 as u32)),
            Hotkey::CtrlShiftC => Some((MOD_NOREPEAT | MOD_CONTROL | MOD_SHIFT, 'C' as u32)),
            Hotkey::None => None,
        }
    }
}

pub enum HotkeyEvent {
    Pressed,
    Registered(bool),
}

/// Runs the hotkey listener on its own thread. Send a new Hotkey to change it.
pub fn hotkey_thread(
    initial: Hotkey,
    events: Sender<HotkeyEvent>,
    wake: egui::Context,
) -> Sender<Hotkey> {
    let (tx, rx) = mpsc::channel::<Hotkey>();
    std::thread::spawn(move || unsafe {
        let mut current = initial;
        let register = |hk: Hotkey| -> bool {
            match hk.code() {
                Some((m, vk)) => RegisterHotKey(HWND::default(), 1, m, vk).is_ok(),
                None => true,
            }
        };
        let ok = register(current);
        let _ = events.send(HotkeyEvent::Registered(ok));
        loop {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, HWND::default(), 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_HOTKEY {
                    let _ = events.send(HotkeyEvent::Pressed);
                    wake.request_repaint_of(egui::ViewportId::ROOT);
                }
            }
            match rx.try_recv() {
                Ok(hk) => {
                    let _ = UnregisterHotKey(HWND::default(), 1);
                    current = hk;
                    let ok = register(current);
                    let _ = events.send(HotkeyEvent::Registered(ok));
                    wake.request_repaint_of(egui::ViewportId::ROOT);
                }
                Err(mpsc::TryRecvError::Disconnected) => break,
                Err(_) => {}
            }
            std::thread::sleep(Duration::from_millis(30));
        }
    });
    tx
}

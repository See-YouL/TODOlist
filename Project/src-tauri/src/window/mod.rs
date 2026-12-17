use serde::Serialize;
use std::sync::{Mutex, OnceLock};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use windows_sys::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow},
    System::RemoteDesktop::{
        NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification, WTSUnRegisterSessionNotification,
    },
    UI::{
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

const PBT_APMPOWERSTATUSCHANGE_EVT: usize = 0x000A;
const PBT_APMRESUMESUSPEND_EVT: usize = 0x0007;
const PBT_APMRESUMEAUTOMATIC_EVT: usize = 0x0012;
const WTS_SESSION_UNLOCK_EVT: usize = 0x0008;

static APP: OnceLock<AppHandle> = OnceLock::new();

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
enum Edge {
    Top,
    Left,
    Right,
}

#[derive(Clone, Copy, Default, Serialize)]
struct Dock {
    edge: Option<Edge>,
    expanded: bool,
    locked: bool,
    #[serde(skip)]
    offset: f64,
    #[serde(skip)]
    floating: (f64, f64),
    #[serde(skip)]
    gesture: Option<Gesture>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Bounds {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

impl From<RECT> for Bounds {
    fn from(r: RECT) -> Self {
        Self {
            x: r.left,
            y: r.top,
            w: r.right - r.left,
            h: r.bottom - r.top,
        }
    }
}

fn nearest(work: Bounds, rect: Bounds) -> Option<Edge> {
    [
        (Edge::Top, rect.y - work.y),
        (Edge::Left, rect.x - work.x),
        (Edge::Right, work.x + work.w - rect.x - rect.w),
    ]
    .into_iter()
    .min_by_key(|(_, d)| d.abs())
    .filter(|(_, d)| d.abs() <= 16)
    .map(|(edge, _)| edge)
}

impl Dock {
    fn safe_floating(self) -> (f64, f64) {
        let w = if self.floating.0 >= 280. {
            self.floating.0
        } else {
            360.
        };
        let h = if self.floating.1 >= 320. {
            self.floating.1
        } else {
            480.
        };
        (w, h)
    }

    fn target(self, work: Bounds, scale: f64) -> Bounds {
        let px = |v: f64| (v * scale).round() as i32;
        let top = self.edge == Some(Edge::Top);
        let floating = self.safe_floating();
        let (bw, bh) = if top {
            (360_f64.min(floating.0.max(280.)), 34.)
        } else {
            (46., 180.)
        };
        let (w, h) = if self.expanded { floating } else { (bw, bh) };
        let (w, h) = (px(w).min(work.w), px(h).min(work.h));
        let offset = px(self.offset);
        let x = match self.edge {
            Some(Edge::Right) => work.w - w,
            Some(Edge::Top) => offset.clamp(0, (work.w - w).max(0)),
            _ => 0,
        };
        let y = if top {
            0
        } else {
            offset.clamp(0, (work.h - h).max(0))
        };
        Bounds {
            x: work.x + x,
            y: work.y + y,
            w,
            h,
        }
    }

    fn hover(&mut self, inside: bool) {
        self.expanded = self.edge.is_some() && (inside || self.locked);
    }
}

fn geometry(hwnd: HWND) -> Result<(Bounds, Bounds), String> {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let mut rect = RECT::default();
    // Both rectangles use the same virtual desktop physical coordinates.
    unsafe {
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        if GetMonitorInfoW(monitor, &mut info) == 0 || GetWindowRect(hwnd, &mut rect) == 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
    }
    Ok((info.rcWork.into(), rect.into()))
}

fn place(hwnd: HWND, r: Bounds) -> Result<(), String> {
    // Commit size and position together without activating the window on hover.
    if unsafe {
        SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            r.x,
            r.y,
            r.w,
            r.h,
            SWP_NOZORDER | SWP_NOACTIVATE,
        )
    } == 0
    {
        return Err(std::io::Error::last_os_error().to_string());
    }
    Ok(())
}

#[derive(Clone, Copy, serde::Deserialize)]
pub struct Start {
    // Local CSS coordinates of the press. Zero on both axes means move.
    x: f64,
    y: f64,
    horizontal: i32,
    vertical: i32,
}

#[derive(Clone, Copy)]
struct Gesture {
    start: Start,
    rect: Bounds,
    scale: f64,
}

impl Gesture {
    fn moving(self) -> bool {
        self.start.horizontal == 0 && self.start.vertical == 0
    }

    fn bounds(self, cursor: POINT, scale: f64, work: Bounds) -> Bounds {
        let s = self.start;
        let r = self.rect;
        let px = |v: f64| (v * scale).round() as i32;
        if self.moving() {
            return Bounds {
                x: cursor.x - px(s.x),
                y: cursor.y - px(s.y),
                w: px(r.w as f64 / self.scale),
                h: px(r.h as f64 / self.scale),
            };
        }
        // Always resize from the original rectangle, keeping the opposite edge fixed.
        let axis = |origin: i32, length: i32, delta: i32, dir: i32, min: i32, lo: i32, hi: i32| {
            let end = origin + length;
            match dir {
                -1 => {
                    let pos = (origin + delta).max(lo).min(end - min);
                    (pos, end - pos)
                }
                1 => (origin, (length + delta).min(hi - origin).max(min)),
                _ => (origin, length),
            }
        };
        let dx = cursor.x - r.x - (s.x * self.scale).round() as i32;
        let dy = cursor.y - r.y - (s.y * self.scale).round() as i32;
        let (x, w) = axis(
            r.x,
            r.w,
            dx,
            s.horizontal,
            px(280.),
            work.x,
            work.x + work.w,
        );
        let (y, h) = axis(r.y, r.h, dy, s.vertical, px(320.), work.y, work.y + work.h);
        Bounds { x, y, w, h }
    }
}

impl Bounds {
    fn intersects(self, other: Bounds) -> bool {
        self.x < other.x + other.w
            && self.x + self.w > other.x
            && self.y < other.y + other.h
            && self.y + self.h > other.y
    }

    fn fit(self, work: Bounds) -> Self {
        let w = self.w.min(work.w).max(1);
        let h = self.h.min(work.h).max(1);
        Self {
            x: self.x.clamp(work.x, (work.x + work.w - w).max(work.x)),
            y: self.y.clamp(work.y, (work.y + work.h - h).max(work.y)),
            w,
            h,
        }
    }

    /// Recover a floating window after monitor unplug, DPI change, or resolution shrink.
    fn recover_floating(self, work: Bounds, scale: f64, fallback: (f64, f64)) -> Self {
        let min_w = (280. * scale).round() as i32;
        let min_h = (320. * scale).round() as i32;
        let base_w = if self.w > 0 {
            self.w
        } else {
            (fallback.0.max(280.) * scale).round() as i32
        };
        let base_h = if self.h > 0 {
            self.h
        } else {
            (fallback.1.max(320.) * scale).round() as i32
        };
        let w = base_w.max(min_w.min(work.w)).min(work.w);
        let h = base_h.max(min_h.min(work.h)).min(work.h);

        if !self.intersects(work) {
            // Window was orphaned on an unplugged monitor: center it cleanly on the nearest valid work area.
            Self {
                x: work.x + (work.w - w) / 2,
                y: work.y + (work.h - h) / 2,
                w,
                h,
            }
        } else {
            Self {
                x: self.x,
                y: self.y,
                w,
                h,
            }
            .fit(work)
        }
    }
}

impl Dock {
    fn finish(&mut self, moving: bool, work: Bounds, rect: Bounds, scale: f64) -> Bounds {
        let rect = rect.fit(work);
        if self.edge.is_none() || self.expanded {
            self.floating = (rect.w as f64 / scale, rect.h as f64 / scale);
        }
        if moving {
            self.edge = nearest(work, rect);
            self.expanded = self.edge.is_some() && self.locked;
        } else if self.edge.is_some() {
            // Pulling the attached edge away detaches the panel. Other grips keep it docked.
            let attached = match self.edge {
                Some(Edge::Top) => rect.y == work.y,
                Some(Edge::Left) => rect.x == work.x,
                Some(Edge::Right) => rect.x + rect.w == work.x + work.w,
                None => false,
            };
            if !attached {
                self.edge = None;
                self.expanded = false;
            }
        }
        if let Some(edge) = self.edge {
            self.offset = (if edge == Edge::Top {
                rect.x - work.x
            } else {
                rect.y - work.y
            }) as f64
                / scale;
            self.target(work, scale)
        } else {
            Bounds {
                w: (self.floating.0 * scale).round() as i32,
                h: (self.floating.1 * scale).round() as i32,
                ..rect
            }
            .fit(work)
        }
    }
}

fn update(
    window: &WebviewWindow,
    action: &str,
    value: bool,
    start: Option<Start>,
    delta: Option<[f64; 2]>,
) -> Result<Dock, String> {
    let state = window.state::<Mutex<Dock>>();
    let mut current = state.lock().map_err(|e| e.to_string())?;
    let mut next = *current;
    let hwnd = window.hwnd().map_err(|e| e.to_string())?.0;
    let (work, rect) = geometry(hwnd)?;
    let scale = window.scale_factor().map_err(|e| e.to_string())?;
    let target = match action {
        "begin" => {
            let start = start.ok_or("缺少拖动起点")?;
            let gesture = Gesture { start, rect, scale };
            if !gesture.moving() && next.edge.is_some() && !next.expanded {
                return Ok(next);
            }
            next.gesture = Some(gesture);
            rect
        }
        "step" | "end" | "cancel" => {
            let Some(gesture) = next.gesture else {
                return Ok(next);
            };
            if action != "step" {
                current.gesture = None;
                next.gesture = None;
            }
            if action == "cancel" {
                gesture.rect
            } else {
                // Use the event snapshot, not the cursor position after IPC latency.
                let [dx, dy] = delta.ok_or("缺少指针位移")?;
                let mut point = POINT {
                    x: gesture.rect.x + ((gesture.start.x + dx) * gesture.scale).round() as i32,
                    y: gesture.rect.y + ((gesture.start.y + dy) * gesture.scale).round() as i32,
                };
                // CSS desktop coordinates can jump when crossing a DPI boundary.
                if gesture.moving()
                    && scale != gesture.scale
                    && unsafe { GetCursorPos(&mut point) } == 0
                {
                    return Err(std::io::Error::last_os_error().to_string());
                }
                let bounds = gesture.bounds(point, scale, work);
                if action == "step" {
                    bounds
                } else {
                    // Resolve the final monitor even for a quick release between frames.
                    if bounds != rect {
                        place(hwnd, bounds)?;
                    }
                    let (work, actual) = geometry(hwnd)?;
                    let scale = window.scale_factor().map_err(|e| e.to_string())?;
                    let target = next.finish(gesture.moving(), work, actual, scale);
                    if actual != target {
                        place(hwnd, target)?;
                    }
                    *current = next;
                    return Ok(next);
                }
            }
        }
        "layout" => {
            if next.gesture.is_some() {
                return Ok(next);
            }
            if next.edge.is_none() {
                let recovered = rect.recover_floating(work, scale, next.safe_floating());
                next.floating = (recovered.w as f64 / scale, recovered.h as f64 / scale);
                recovered
            } else {
                next.target(work, scale)
            }
        }
        "collapse" => {
            if next.gesture.is_some() || next.edge.is_none() {
                return Ok(next);
            }
            next.locked = false;
            next.expanded = false;
            next.target(work, scale)
        }
        _ => {
            if action == "lock" {
                next.locked = value;
            }
            if next.gesture.is_some() || next.edge.is_none() {
                *current = next;
                return Ok(next);
            }
            match action {
                "hover" => next.hover(value),
                "lock" if value => next.hover(true),
                _ => {}
            }
            next.target(work, scale)
        }
    };
    if target != rect {
        place(hwnd, target)?;
    }
    *current = next;
    Ok(next)
}

#[tauri::command]
pub fn window_dock(
    window: WebviewWindow,
    action: String,
    value: bool,
    start: Option<Start>,
    delta: Option<[f64; 2]>,
) -> Result<impl Serialize, String> {
    update(&window, &action, value, start, delta)
}

#[tauri::command]
pub fn window_set_lock_expanded(
    window: WebviewWindow,
    locked: bool,
) -> Result<impl Serialize, String> {
    update(&window, "lock", locked, None, None)
}

pub fn reset_center(app: &AppHandle) -> Result<(), String> {
    let window = app.get_webview_window("main").ok_or("找不到主窗口")?;
    let state = window.state::<Mutex<Dock>>();
    let mut current = state.lock().map_err(|e| e.to_string())?;
    let hwnd = window.hwnd().map_err(|e| e.to_string())?.0;
    let (work, _) = geometry(hwnd)?;
    let scale = window.scale_factor().map_err(|e| e.to_string())?;

    let (fw, fh) = if current.floating.0 >= 280. && current.floating.1 >= 320. {
        current.floating
    } else {
        (360., 480.)
    };
    let w = (fw * scale).round().min(work.w as f64) as i32;
    let h = (fh * scale).round().min(work.h as f64) as i32;
    let target = Bounds {
        x: work.x + (work.w - w) / 2,
        y: work.y + (work.h - h) / 2,
        w,
        h,
    };

    place(hwnd, target)?;
    current.edge = None;
    current.expanded = false;
    current.gesture = None;
    current.floating = (fw, fh);
    drop(current);

    let _ = window.show();
    let _ = window.unminimize();
    let _ = window.set_focus();
    let _ = app.emit("dock-change", "layout");
    Ok(())
}

pub fn expand_for_focus(app: &AppHandle) -> Result<(), String> {
    let window = app.get_webview_window("main").ok_or("找不到主窗口")?;
    let state = window.state::<Mutex<Dock>>();
    let mut current = state.lock().map_err(|e| e.to_string())?;
    if current.edge.is_some() {
        let hwnd = window.hwnd().map_err(|e| e.to_string())?.0;
        let (work, rect) = geometry(hwnd)?;
        let scale = window.scale_factor().map_err(|e| e.to_string())?;
        let mut next = *current;
        next.locked = true;
        next.expanded = true;
        let target = next.target(work, scale);
        if target != rect {
            place(hwnd, target)?;
        }
        *current = next;
        drop(current);
        let _ = app.emit("dock-change", "layout");
    }
    Ok(())
}

unsafe extern "system" fn hook(
    hwnd: HWND,
    msg: u32,
    w: usize,
    l: isize,
    id: usize,
    _: usize,
) -> isize {
    let mut wake_reminder = false;
    let action = match msg {
        WM_DISPLAYCHANGE | WM_DPICHANGED | WM_SETTINGCHANGE => Some("layout"),
        WM_POWERBROADCAST => {
            if matches!(
                w,
                PBT_APMRESUMEAUTOMATIC_EVT
                    | PBT_APMRESUMESUSPEND_EVT
                    | PBT_APMPOWERSTATUSCHANGE_EVT
            ) {
                wake_reminder = true;
            }
            None
        }
        WM_TIMECHANGE => {
            wake_reminder = true;
            None
        }
        WM_WTSSESSION_CHANGE => {
            if w == WTS_SESSION_UNLOCK_EVT {
                wake_reminder = true;
            }
            None
        }
        WM_NCDESTROY => {
            unsafe {
                WTSUnRegisterSessionNotification(hwnd);
                RemoveWindowSubclass(hwnd, Some(hook), id);
            };
            None
        }
        _ => None,
    };
    let result = unsafe { DefSubclassProc(hwnd, msg, w, l) };
    if wake_reminder {
        crate::reminder::notify_system_wake();
    }
    if let (Some(app), Some(action)) = (APP.get(), action) {
        let _ = app.emit("dock-change", action);
    }
    result
}

pub fn install(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let window = app.get_webview_window("main").ok_or("找不到主窗口")?;
    app.manage(Mutex::new(Dock {
        floating: (360., 480.),
        ..Default::default()
    }));
    let _ = APP.set(app.clone());
    let hwnd = window.hwnd()?.0;
    if unsafe { SetWindowSubclass(hwnd, Some(hook), 1, 0) } == 0 {
        return Err("无法监听窗口拖动".into());
    }
    unsafe {
        let _ = WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const WORK: Bounds = Bounds {
        x: -1920,
        y: 40,
        w: 1920,
        h: 1040,
    };
    #[test]
    fn native_work_area_and_bar_bounds() {
        // A hidden borderless Win32 window exercises actual monitor and sizing APIs.
        use std::ptr::null_mut;
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                windows_sys::w!("STATIC"),
                std::ptr::null(),
                WS_POPUP,
                100,
                100,
                360,
                480,
                null_mut(),
                null_mut(),
                null_mut(),
                std::ptr::null(),
            )
        };
        assert!(!hwnd.is_null());
        let (work, _) = geometry(hwnd).unwrap();
        assert!(work.w > 0 && work.h > 0);
        for edge in [Edge::Left, Edge::Right, Edge::Top] {
            let dock = Dock {
                edge: Some(edge),
                offset: 60.,
                ..Default::default()
            };
            let target = dock.target(work, 1.);
            place(hwnd, target).unwrap();
            assert_eq!(geometry(hwnd).unwrap().1, target);
        }
        unsafe {
            DestroyWindow(hwnd);
        }
    }

    #[test]
    fn resize_all_grips_preserves_opposite_edges_and_minimum() {
        let rect = Bounds {
            x: -1400,
            y: 200,
            w: 600,
            h: 720,
        };
        for horizontal in -1..=1 {
            for vertical in -1..=1 {
                if horizontal == 0 && vertical == 0 {
                    continue;
                }
                let start = Start {
                    x: if horizontal == 1 { 396. } else { 4. },
                    y: if vertical == 1 { 476. } else { 4. },
                    horizontal,
                    vertical,
                };
                let g = Gesture {
                    start,
                    rect,
                    scale: 1.5,
                };
                let resize = |delta: i32| {
                    g.bounds(
                        POINT {
                            x: rect.x + (start.x * 1.5) as i32 + horizontal * delta,
                            y: rect.y + (start.y * 1.5) as i32 + vertical * delta,
                        },
                        1.5,
                        WORK,
                    )
                };
                let larger = resize(60);
                assert_eq!(larger.w, rect.w + horizontal.abs() * 60);
                assert_eq!(larger.h, rect.h + vertical.abs() * 60);
                assert_eq!(larger.x, rect.x + horizontal.min(0) * 60);
                assert_eq!(larger.y, rect.y + vertical.min(0) * 60);
                let small = resize(-900);
                assert_eq!(small.w, if horizontal == 0 { 600 } else { 420 });
                assert_eq!(small.h, if vertical == 0 { 720 } else { 480 });
            }
        }
    }

    #[test]
    fn resized_panel_survives_collapse_and_undock() {
        let mut dock = Dock::default();
        let panel = Bounds {
            x: -1400,
            y: 10,
            w: 370,
            h: 560,
        };
        let bar = dock.finish(true, WORK, panel, 1.25);
        assert_eq!(bar.y, WORK.y);
        assert_eq!(bar.w, 370);
        dock.hover(true);
        assert_eq!(dock.target(WORK, 1.25), panel.fit(WORK));
        let resized = Bounds {
            w: 510,
            h: 600,
            ..panel.fit(WORK)
        };
        assert_eq!(dock.finish(false, WORK, resized, 1.25), resized);
        dock.hover(false);
        let bar = dock.target(WORK, 1.25);
        assert_eq!(bar.h, 43);
        dock.hover(true);
        assert_eq!(dock.target(WORK, 1.25), resized);
        dock.hover(false);
        let free = dock.finish(true, WORK, Bounds { y: 180, ..bar }, 1.25);
        assert_eq!(dock.edge, None);
        assert_eq!((free.w, free.h), (510, 600));
        assert_eq!(
            dock.finish(false, WORK, Bounds { x: WORK.x, ..free }, 1.25)
                .w,
            510
        );
        assert_eq!(dock.edge, None);
    }

    #[test]
    fn physical_threshold_and_corner() {
        let mut r = Bounds {
            x: -1904,
            y: 57,
            w: 360,
            h: 480,
        };
        assert_eq!(nearest(WORK, r), Some(Edge::Left));
        r.x += 1;
        assert_eq!(nearest(WORK, r), None);
        r.y = 56;
        assert_eq!(nearest(WORK, r), Some(Edge::Top));
        r.x = -360;
        assert_eq!(nearest(WORK, r), Some(Edge::Right));
    }
    #[test]
    fn scales_and_clamps_on_negative_monitor() {
        for scale in [1., 1.25, 1.5] {
            for edge in [Edge::Left, Edge::Right, Edge::Top] {
                let mut d = Dock {
                    edge: Some(edge),
                    offset: 2000.,
                    floating: (360., 480.),
                    ..Default::default()
                };
                let bar = d.target(WORK, scale);
                assert_eq!(
                    bar.w,
                    (if edge == Edge::Top {
                        360.0 * scale
                    } else {
                        46.0 * scale
                    })
                    .round() as i32
                );
                d.hover(true);
                let panel = d.target(WORK, scale);
                assert!(
                    panel.x >= WORK.x
                        && panel.y >= WORK.y
                        && panel.x + panel.w <= 0
                        && panel.y + panel.h <= 1080
                );
                assert!(
                    panel.x <= bar.x
                        && panel.y <= bar.y
                        && panel.x + panel.w >= bar.x + bar.w
                        && panel.y + panel.h >= bar.y + bar.h
                );
                d.locked = true;
                d.hover(false);
                assert!(d.expanded);
                d.locked = false;
                d.hover(false);
                assert_eq!(d.target(WORK, scale), bar);
            }
        }
    }

    #[test]
    fn floating_recovers_when_monitor_unplugged_or_resolution_shrinks() {
        let primary = Bounds {
            x: 0,
            y: 0,
            w: 1920,
            h: 1040,
        };

        // 1. Orphaned floating window from an unplugged left secondary monitor -> centered in primary work area.
        let orphaned = Bounds {
            x: -1500,
            y: 120,
            w: 360,
            h: 480,
        };
        let centered = orphaned.recover_floating(primary, 1.0, (360., 480.));
        assert_eq!(centered.x, (1920 - 360) / 2);
        assert_eq!(centered.y, (1040 - 480) / 2);
        assert_eq!((centered.w, centered.h), (360, 480));

        // 2. Resolution shrinks so floating window overflows right/bottom -> clamped inside shrunk work area.
        let small_screen = Bounds {
            x: 0,
            y: 0,
            w: 1024,
            h: 560,
        };
        let overflowing = Bounds {
            x: 820,
            y: 300,
            w: 500,
            h: 640,
        };
        let clamped = overflowing.recover_floating(small_screen, 1.0, (360., 480.));
        assert!(clamped.x >= small_screen.x);
        assert!(clamped.y >= small_screen.y);
        assert!(clamped.x + clamped.w <= small_screen.x + small_screen.w);
        assert!(clamped.y + clamped.h <= small_screen.y + small_screen.h);
        assert_eq!(clamped.h, 560);

        // 3. Docked window when resolution shrinks stays strictly inside work area.
        let mut docked = Dock {
            edge: Some(Edge::Right),
            expanded: true,
            offset: 900.,
            floating: (500., 700.),
            ..Default::default()
        };
        let panel = docked.target(small_screen, 1.0);
        assert_eq!(panel.x + panel.w, small_screen.w);
        assert!(panel.y >= small_screen.y && panel.y + panel.h <= small_screen.h);
        docked.expanded = false;
        let bar = docked.target(small_screen, 1.0);
        assert_eq!(bar.x + bar.w, small_screen.w);
        assert!(bar.y >= small_screen.y && bar.y + bar.h <= small_screen.h);
    }
}

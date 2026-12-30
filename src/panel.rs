use super::*;
use std::cell::RefCell;
#[path = "art.rs"]
mod art;
use art::*;

const WIDTH: i32 = 356;
const HEADER: i32 = 48;
const HEIGHT: i32 = 302;
const FULL_HEIGHT: i32 = 614;
const LEFT: i32 = 26;
const RIGHT: i32 = 330;
const STYLE: u32 = 0x00ce0000; // WS_OVERLAPPEDWINDOW without WS_MAXIMIZEBOX
const EX_STYLE: u32 = 0x00040000;
const FRAME: usize = 1;
const LIGHTS: usize = 2;
const THEME: usize = 3;

#[derive(Clone, Copy)]
struct Motion {
    start: Instant,
    from: f32,
    target: f32,
    seconds: f32,
}
impl Motion {
    fn fixed(value: f32) -> Self {
        Self {
            start: Instant::now(),
            from: value,
            target: value,
            seconds: 0.,
        }
    }
    fn progress(self, now: Instant) -> f32 {
        if self.seconds == 0. {
            return 1.;
        }
        let t = (now.saturating_duration_since(self.start).as_secs_f32() / self.seconds).min(1.);
        t * t * (3. - 2. * t)
    }
    fn value(self, now: Instant) -> f32 {
        self.from + (self.target - self.from) * self.progress(now)
    }
    fn change(&mut self, target: f32, seconds: f32, now: Instant) {
        if self.target != target {
            *self = Self {
                start: now,
                from: self.value(now),
                target,
                seconds,
            };
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Control {
    Pause,
    Clear,
    More,
    Snow,
    Melt,
    Behind,
    Wind,
    Fullscreen,
    Autostart,
    Dynamic,
}
const CONTROLS: [Control; 10] = [
    Control::Pause,
    Control::Clear,
    Control::More,
    Control::Snow,
    Control::Melt,
    Control::Behind,
    Control::Wind,
    Control::Fullscreen,
    Control::Autostart,
    Control::Dynamic,
];

fn hit(x: i32, y: i32, expanded: bool) -> Option<Control> {
    use Control::*;
    if !(14..=342).contains(&x) {
        return None;
    }
    match y {
        95..=135 => Some(Snow),
        163..=208 => Some(Behind),
        216..=254 if (24..172).contains(&x) => Some(Pause),
        216..=254 if (184..332).contains(&x) => Some(Clear),
        258..=297 => Some(More),
        326..=362 if expanded => Some(Melt),
        387..=428 if expanded => Some(Wind),
        429..=474 if expanded => Some(Fullscreen),
        475..=518 if expanded => Some(Autostart),
        519..=562 if expanded => Some(Dynamic),
        _ => None,
    }
}

struct Panel {
    settings: Settings,
    paused: bool,
    scale: f32,
    origin: Rect,
    limit: i32,
    frame_height: i32,
    extra_height: i32,
    height: Motion,
    last_resize_frame: Instant,
    palette: Palette,
    target: Palette,
    theme: Motion,
    hover: [Motion; CONTROLS.len()],
    switches: [Motion; 5],
    thumbs: [Motion; 2],
    labels: [Option<LabelFade>; 2],
    drag: Option<(usize, i32)>,
    pressed: Option<Control>,
    hovered: Option<Control>,
    lights_start: Instant,
    surface: Option<Canvas>,
    face: [u16; 32],
    text_cache: RefCell<HashMap<(&'static str, i32, i32), TextMask>>,
}

impl Panel {
    fn new(scale: f32, origin: Rect, limit: i32, settings: Settings) -> Self {
        let theme = system_palette();
        let switches = [
            settings.behind_windows,
            settings.wind,
            settings.auto_pause,
            autostart_enabled(),
            settings.dynamic_snow,
        ];
        Self {
            settings,
            paused: false,
            scale,
            origin,
            limit,
            frame_height: 0,
            extra_height: 0,
            height: Motion::fixed(HEIGHT as f32),
            last_resize_frame: Instant::now(),
            palette: theme,
            target: theme,
            theme: Motion::fixed(1.),
            hover: [Motion::fixed(0.); CONTROLS.len()],
            switches: switches.map(|v| Motion::fixed(v as u8 as f32)),
            thumbs: [settings.intensity, settings.melt_speed].map(|v| Motion::fixed(thumb(v))),
            labels: [None; 2],
            drag: None,
            pressed: None,
            hovered: None,
            lights_start: Instant::now(),
            surface: None,
            face: system_face(),
            text_cache: RefCell::new(HashMap::new()),
        }
    }
    fn px(&self, value: f32) -> i32 {
        (value * self.scale).round() as i32
    }
    fn palette(&self, now: Instant) -> Palette {
        self.palette.blend(self.target, self.theme.progress(now))
    }
    fn change_theme(&mut self, target: Palette, now: Instant) {
        if self.target == target {
            return;
        }
        self.palette = self.palette(now);
        self.target = target;
        self.theme = Motion::fixed(0.);
        self.theme.change(1., 0.28, now);
    }
    fn advance_resize(&mut self, now: Instant) {
        if self.height.progress(self.last_resize_frame) < 1. {
            let elapsed = now.saturating_duration_since(self.last_resize_frame);
            self.height.start += elapsed.saturating_sub(std::time::Duration::from_millis(22));
        }
        self.last_resize_frame = now;
    }
    fn bounds(&self, now: Instant) -> Rect {
        let size = self.height.value(now);
        let offset = self.frame_height + self.extra_height;
        let full = self.px(FULL_HEIGHT as f32) + offset;
        let shift = (self.limit - full - self.origin.top).min(0);
        let t = (size - HEIGHT as f32) / (FULL_HEIGHT - HEIGHT) as f32;
        let top = self.origin.top + (shift as f32 * t).round() as i32;
        Rect {
            top,
            bottom: top + self.px(size) + offset,
            ..self.origin
        }
    }
    fn content_height(&self) -> i32 {
        // Paint, hit testing and the lights timer must use the same resize frame.
        self.px(self.height.value(self.last_resize_frame) - HEADER as f32)
    }
    fn content_offset(&self, client: Rect) -> Point {
        // Keep the garland directly below the native title bar at every window height.
        Point {
            x: (client.width() - self.px(WIDTH as f32)) / 2,
            y: 0,
        }
    }
    fn client_point(&self, client: Rect, x: i32, y: i32) -> Point {
        let offset = self.content_offset(client);
        Point {
            x: ((x - offset.x) as f32 / self.scale).round() as i32,
            y: ((y - offset.y) as f32 / self.scale).round() as i32 + HEADER,
        }
    }
    fn hover(&mut self, over: Option<Control>, now: Instant) {
        self.hovered = over;
        for control in CONTROLS {
            let value = if self.pressed == Some(control) {
                -1.
            } else if over == Some(control) {
                1.
            } else {
                0.
            };
            self.hover[control as usize].change(value, if value < 0. { 0.07 } else { 0.13 }, now);
        }
    }
    fn slider_value(&mut self, index: usize, value: u32, dragging: bool, now: Instant) {
        let old = if index == 0 {
            &mut self.settings.intensity
        } else {
            &mut self.settings.melt_speed
        };
        if label(index, *old) != label(index, value) && self.labels[index].is_none() {
            self.labels[index] = Some(LabelFade {
                previous: label(index, *old),
                start: now,
            });
        }
        *old = value;
        if dragging {
            self.thumbs[index] = Motion::fixed(thumb(value));
        } else {
            self.thumbs[index].change(thumb(value), 0.18, now);
        }
    }
    fn click(&mut self, control: Control, x: i32, now: Instant) {
        use Control::*;
        match control {
            More => {
                let next = if self.height.target == HEIGHT as f32 {
                    FULL_HEIGHT
                } else {
                    HEIGHT
                };
                self.height.change(next as f32, 0.32, now);
                self.last_resize_frame = now;
            }
            Snow | Melt => {
                let index = usize::from(control == Melt);
                self.drag = Some((index, x));
                self.slider_value(index, slider_value(x), false, now);
            }
            Pause | Clear => {
                self.pressed = Some(control);
                if control == Pause {
                    self.paused = !self.paused;
                }
            }
            Behind | Wind | Fullscreen | Autostart | Dynamic => {
                let index = match control {
                    Behind => 0,
                    Wind => 1,
                    Fullscreen => 2,
                    Dynamic => 4,
                    _ => 3,
                };
                let on = self.switches[index].target == 0.;
                match control {
                    Behind => self.settings.behind_windows = on,
                    Wind => self.settings.wind = on,
                    Fullscreen => self.settings.auto_pause = on,
                    Dynamic => self.settings.dynamic_snow = on,
                    _ => {}
                }
                self.switches[index].change(on as u8 as f32, 0.18, now);
            }
        }
    }
    fn moving(&mut self, now: Instant) -> bool {
        for label in &mut self.labels {
            if label
                .is_some_and(|fade| now.saturating_duration_since(fade.start).as_secs_f32() >= 0.16)
            {
                *label = None;
            }
        }
        self.labels.iter().any(Option::is_some)
            || self
                .hover
                .iter()
                .chain(&self.switches)
                .chain(&self.thumbs)
                .chain([&self.theme, &self.height])
                .any(|v| v.progress(now) < 1.)
    }

    unsafe fn paint(&mut self, dc: Handle, client: Rect, dirty: Rect, now: Instant) {
        let offset = self.content_offset(client);
        let width = self.px(WIDTH as f32);
        let header = self.px(HEADER as f32);
        let mut canvas = match self.surface.take().or_else(|| {
            Canvas::with_bounds(Rect {
                left: 0,
                top: 0,
                right: width,
                bottom: self.px(FULL_HEIGHT as f32),
            })
        }) {
            Some(surface) => surface,
            None => return,
        };
        canvas.bounds.bottom = header + self.content_height();
        let strip = self.px(71.) - header;
        let lights_only =
            dirty.bottom > 0 && dirty.top >= offset.y && dirty.bottom <= offset.y + strip;
        let height = if lights_only {
            self.garland(&mut canvas, now, self.palette(now));
            strip
        } else {
            self.draw(&mut canvas, now);
            if offset.x != 0 || client.height() > canvas.bounds.height() - header {
                let brush = CreateSolidBrush(self.palette(now).background.swap_bytes() >> 8);
                FillRect(dc, &client, brush);
                DeleteObject(brush);
            }
            canvas.bounds.height() - header
        };
        BitBlt(
            dc, offset.x, offset.y, width, height, canvas.dc, 0, header, 0x00cc0020,
        );
        self.surface = Some(canvas);
    }
}

#[cfg(test)]
#[path = "panel_tests.rs"]
mod tests;

struct Window {
    id: Handle,
    host: Handle,
    panel: Panel,
    resizing: bool,
    animating: bool,
    last_saved: Settings,
    warned: bool,
}
thread_local! {
    static WINDOW: RefCell<Option<Window>> = const { RefCell::new(None) };
}

fn window<T>(id: Handle, operation: impl FnOnce(&mut Window) -> T) -> Option<T> {
    WINDOW.with(|state| {
        state
            .try_borrow_mut()
            .ok()?
            .as_mut()
            .filter(|w| w.id == id)
            .map(operation)
    })
}

pub fn current() -> Handle {
    WINDOW.with_borrow(|state| state.as_ref().map_or(0, |w| w.id))
}

fn frame_size(dpi: u32, scale: f32, height: i32) -> Rect {
    let mut r = Rect {
        left: 0,
        top: 0,
        right: (WIDTH as f32 * scale).round() as i32,
        bottom: ((height - HEADER) as f32 * scale).round() as i32,
    };
    unsafe {
        AdjustWindowRectExForDpi(&mut r, STYLE, 0, EX_STYLE, dpi);
    }
    r
}

fn work_area(id: Handle) -> Option<Rect> {
    let mut info = Monitor {
        size: size_of::<Monitor>() as u32,
        bounds: Rect::default(),
        work: Rect::default(),
        flags: 0,
    };
    (unsafe { GetMonitorInfoW(MonitorFromWindow(id, 2), &mut info) } != 0).then_some(info.work)
}

unsafe fn update_title(h: Handle, palette: Palette) {
    let dark = i32::from(palette == DARK);
    DwmSetWindowAttribute(h, 20, ptr::addr_of!(dark).cast_mut().cast(), 4);
}

unsafe fn activate(h: Handle) {
    if IsIconic(h) != 0 {
        ShowWindow(h, 9);
    }
    if SetForegroundWindow(h) == 0 {
        SetWindowPos(h, -1, 0, 0, 0, 0, 0x13);
        SetWindowPos(h, -2, 0, 0, 0, 0, 0x13);
    }
}

pub unsafe fn open(host: Handle, settings: Settings, paused: bool) -> bool {
    let existing = current();
    if existing != 0 {
        activate(existing);
        return true;
    }
    let saved = placement_path().and_then(|path| Placement::load(&path));
    let mut point = Point::default();
    GetCursorPos(&mut point);
    if let Some(p) = saved {
        point.x = p.bounds.left;
        point.y = p.bounds.top;
    }
    let instance = GetModuleHandleW(ptr::null());
    let name = wide("SnowySettings");
    let class = Class {
        style: 0,
        proc: procedure,
        extra: [0; 2],
        instance,
        icon: LoadIconW(instance, 1),
        cursor: LoadCursorW(0, 32512),
        brush: 0,
        menu: ptr::null(),
        name: name.as_ptr(),
    };
    if RegisterClassW(&class) == 0 && GetLastError() != 1410 {
        return false;
    }
    let h = CreateWindowExW(
        EX_STYLE,
        name.as_ptr(),
        wide("Снежные окна").as_ptr(),
        STYLE,
        point.x,
        point.y,
        1,
        1,
        0,
        0,
        instance,
        ptr::null_mut(),
    );
    if h == 0 {
        return false;
    }
    let Some(work) = work_area(h) else {
        DestroyWindow(h);
        return false;
    };
    let dpi = GetDpiForWindow(h).max(96);
    let scale = (dpi as f32 / 96.)
        .min((work.height() - 48) as f32 / (FULL_HEIGHT - HEADER) as f32)
        .min((work.width() - 24) as f32 / WIDTH as f32)
        .max(0.5);
    let height = if saved.is_some_and(|p| p.expanded) {
        FULL_HEIGHT
    } else {
        HEIGHT
    };
    let min = frame_size(dpi, scale, height);
    let x = work.left + (work.width() - min.width()) / 2;
    let y = work.top + (work.height() - min.height()) / 2;
    let placement = saved.unwrap_or(Placement {
        bounds: Rect {
            left: x,
            top: y,
            right: x + min.width(),
            bottom: y + min.height(),
        },
        expanded: false,
    });
    let bounds = placement.fit(work, min);
    SetWindowPos(
        h,
        0,
        bounds.left,
        bounds.top,
        bounds.width(),
        bounds.height(),
        0x14,
    );
    let mut panel = Panel::new(scale, bounds, work.bottom, settings);
    panel.paused = paused;
    panel.height = Motion::fixed(height as f32);
    panel.frame_height = min.height() - panel.px(height as f32);
    panel.extra_height = bounds.height() - min.height();
    update_title(h, panel.target);
    WINDOW.set(Some(Window {
        id: h,
        host,
        panel,
        resizing: false,
        animating: false,
        last_saved: settings,
        warned: false,
    }));
    SetTimer(h, LIGHTS, 33, 0);
    SetTimer(h, THEME, 350, 0);
    ShowWindow(h, 5);
    activate(h);
    true
}

unsafe fn sync_bounds(h: Handle) {
    if IsIconic(h) != 0 || IsZoomed(h) != 0 {
        return;
    }
    let mut bounds = Rect::default();
    let mut client = Rect::default();
    if GetWindowRect(h, &mut bounds) == 0 || GetClientRect(h, &mut client) == 0 {
        return;
    }
    let work = work_area(h);
    window(h, |w| {
        let p = &mut w.panel;
        p.origin = bounds;
        p.frame_height = bounds.height() - client.height() - p.px(HEADER as f32);
        p.extra_height = (client.height() - p.px(p.height.target - HEADER as f32)).max(0);
        p.height = Motion::fixed(p.height.target);
        if let Some(work) = work {
            p.limit = work.bottom;
        }
    });
}

unsafe fn store_position(h: Handle, p: &Panel) {
    let mut bounds = Rect::default();
    if IsIconic(h) != 0 || IsZoomed(h) != 0 {
        let mut placement = WindowPlacement {
            size: size_of::<WindowPlacement>() as u32,
            ..Default::default()
        };
        if GetWindowPlacement(h, &mut placement) == 0 {
            return;
        }
        bounds = placement.normal;
    } else if GetWindowRect(h, &mut bounds) == 0 {
        return;
    }
    if let Some(path) = placement_path() {
        let _ = Placement {
            bounds,
            expanded: p.height.target == FULL_HEIGHT as f32,
        }
        .save(&path);
    }
}

fn save(h: Handle) {
    let Some((settings, last_saved)) = window(h, |w| (w.panel.settings, w.last_saved)) else {
        return;
    };
    if settings == last_saved {
        return;
    }
    let result = Settings::path()
        .ok_or_else(|| std::io::Error::other("LOCALAPPDATA"))
        .and_then(|path| settings.save(&path));
    let warn = window(h, |w| {
        if result.is_ok() {
            w.last_saved = settings;
            w.warned = false;
            return false;
        }
        let show = !w.warned;
        w.warned = true;
        show
    });
    if let (Some(true), Err(error)) = (warn, result) {
        unsafe {
            MessageBoxW(
                h,
                wide(&format!("Не удалось сохранить настройки.\n{error}")).as_ptr(),
                wide("Снежные окна").as_ptr(),
                0x30,
            );
        }
    }
}

unsafe fn repaint(h: Handle, now: Instant) {
    let Some((bounds, active, resize, change_timer)) = window(h, |w| {
        let p = &mut w.panel;
        let resize = p.height.seconds > 0.;
        let bounds = p.bounds(p.last_resize_frame);
        let active = p.moving(now);
        if p.height.progress(p.last_resize_frame) >= 1. {
            p.height = Motion::fixed(p.height.target);
        }
        let change_timer = active != w.animating;
        w.animating = active;
        (bounds, active, resize, change_timer)
    }) else {
        return;
    };
    if resize && IsZoomed(h) == 0 && IsIconic(h) == 0 {
        let mut outer = Rect::default();
        if GetWindowRect(h, &mut outer) != 0 && bounds != outer {
            window(h, |w| w.resizing = true);
            SetWindowPos(
                h,
                0,
                bounds.left,
                bounds.top,
                bounds.width(),
                bounds.height(),
                0x14,
            );
            window(h, |w| w.resizing = false);
        }
    }
    if change_timer && active {
        SetTimer(h, FRAME, 12, 0);
    } else if change_timer {
        KillTimer(h, FRAME);
    }
    InvalidateRect(h, ptr::null(), 0);
}

unsafe fn input(h: Handle, msg: u32, wp: usize, lp: isize) {
    let now = Instant::now();
    let mut client = Rect::default();
    GetClientRect(h, &mut client);
    let Some((settings, paused, clear, capture, release, commit, autostart)) = window(h, |w| {
        let p = &mut w.panel;
        let point = p.client_point(client, lp as i16 as i32, (lp >> 16) as i16 as i32);
        let item = hit(
            point.x,
            point.y,
            p.height.target == FULL_HEIGHT as f32
                && point.y <= p.height.value(p.last_resize_frame) as i32,
        );
        let mut capture = false;
        let mut release = false;
        let mut commit = false;
        let mut clear = false;
        let mut autostart = None;
        match msg {
            0x201 => {
                let control = item?;
                p.click(control, point.x, now);
                clear = control == Control::Clear;
                capture = p.pressed.is_some() || p.drag.is_some();
                commit = matches!(
                    control,
                    Control::Behind | Control::Wind | Control::Fullscreen | Control::Dynamic
                );
                if control == Control::Autostart {
                    autostart = Some(p.switches[3].target != 0.);
                }
            }
            0x200 => {
                if let Some((index, start)) = p.drag {
                    if start != point.x {
                        p.slider_value(index, slider_value(point.x), true, now);
                    }
                } else if p.hovered == item {
                    return None;
                }
            }
            0x202 | 0x215 => {
                if let Some((index, start)) = p.drag.take() {
                    if msg == 0x202 && start != point.x {
                        p.slider_value(index, slider_value(point.x), true, now);
                    }
                    commit = true;
                }
                release = msg == 0x202 && (commit || p.pressed.is_some());
                p.pressed = None;
            }
            0x2a3 => {
                if p.drag.is_some() {
                    return None;
                }
            }
            0x100 if matches!(wp, 37 | 39) => {
                let direction = if wp == 37 { -1 } else { 1 };
                let value = (p.settings.intensity as i32 + direction).clamp(25, 200);
                p.slider_value(0, value as u32, true, now);
                commit = true;
            }
            _ => return None,
        }
        if msg != 0x100 {
            p.hover(
                if matches!(msg, 0x2a3 | 0x215) {
                    None
                } else {
                    item
                },
                now,
            );
        }
        Some((
            p.settings, p.paused, clear, capture, release, commit, autostart,
        ))
    })
    .flatten() else {
        return;
    };
    if capture {
        SetCapture(h);
    }
    if release {
        ReleaseCapture();
    }
    if msg == 0x200 {
        let mut event = MouseTracking {
            size: size_of::<MouseTracking>() as u32,
            flags: 2,
            hwnd: h,
            hover_time: 0,
        };
        TrackMouseEvent(&mut event);
    }
    if let Some(on) = autostart {
        if !set_autostart(on) {
            window(h, |w| {
                w.panel.switches[3].change((!on) as u8 as f32, 0.18, now)
            });
            MessageBoxW(
                h,
                wide("Не удалось изменить автозапуск.").as_ptr(),
                wide("Снежные окна").as_ptr(),
                0x30,
            );
        }
    }
    runtime::apply(settings, paused, clear);
    if commit {
        save(h);
    }
    repaint(h, now);
}

unsafe extern "system" fn procedure(h: Handle, msg: u32, wp: usize, lp: isize) -> isize {
    let now = Instant::now();
    match msg {
        0x112 if wp & 0xfff0 == 0xf030 => return 0, // SC_MAXIMIZE
        0xa3 if wp == 2 => return 0,                // Double-click on the title bar
        0x10 | 0x100 if msg == 0x10 || wp == 27 => {
            save(h);
            DestroyWindow(h);
        }
        2 => {
            let state = WINDOW.with_borrow_mut(|w| {
                if w.as_ref().is_some_and(|w| w.id == h) {
                    w.take()
                } else {
                    None
                }
            });
            if let Some(state) = state {
                store_position(h, &state.panel);
                PostMessageW(state.host, runtime::CLOSED, 0, 0);
            }
        }
        0x05 | 0x232 => {
            if window(h, |w| !w.resizing && w.panel.height.seconds == 0.).unwrap_or(false)
                && (msg == 0x232 || wp == 0)
            {
                sync_bounds(h);
            }
            InvalidateRect(h, ptr::null(), 0);
        }
        0x24 => {
            let dpi = GetDpiForWindow(h).max(96);
            let (scale, height) = window(h, |w| (w.panel.scale, w.panel.height.value(now) as i32))
                .unwrap_or((dpi as f32 / 96., HEIGHT));
            let min = frame_size(dpi, scale, height);
            let limits = &mut *(lp as *mut [Point; 5]);
            limits[3] = Point {
                x: min.width(),
                y: min.height(),
            };
        }
        0x02e0 => {
            let r = *(lp as *const Rect);
            window(h, |w| {
                w.panel.scale = (wp & 0xffff) as f32 / 96.;
                w.panel.surface = None;
                w.panel.text_cache.get_mut().clear();
                w.panel.height = Motion::fixed(w.panel.height.target);
            });
            SetWindowPos(h, 0, r.left, r.top, r.width(), r.height(), 0x14);
            sync_bounds(h);
        }
        0x0f | 0x318 => {
            let mut paint = Paint::default();
            let dc = if msg == 0x0f {
                BeginPaint(h, &mut paint)
            } else {
                wp as Handle
            };
            let mut client = Rect::default();
            GetClientRect(h, &mut client);
            window(h, |w| w.panel.paint(dc, client, paint.rect, now));
            if msg == 0x0f {
                EndPaint(h, &paint);
            }
        }
        0x113 if wp == FRAME => {
            window(h, |w| w.panel.advance_resize(now));
            repaint(h, now);
        }
        0x113 if wp == THEME => {
            let theme = system_palette();
            if window(h, |w| w.panel.target != theme) == Some(true) {
                update_title(h, theme);
                window(h, |w| w.panel.change_theme(theme, now));
                repaint(h, now);
            }
        }
        0x113 if wp == LIGHTS => {
            if IsIconic(h) == 0 {
                let mut client = Rect::default();
                GetClientRect(h, &mut client);
                if let Some(rect) = window(h, |w| {
                    let p = &w.panel;
                    let o = p.content_offset(client);
                    Rect {
                        left: o.x,
                        top: o.y,
                        right: o.x + p.px(WIDTH as f32),
                        bottom: o.y + p.px(71.) - p.px(HEADER as f32),
                    }
                }) {
                    InvalidateRect(h, &rect, 0);
                }
            }
        }
        0x100 | 0x200 | 0x201 | 0x202 | 0x215 | 0x2a3 => input(h, msg, wp, lp),
        _ => return DefWindowProcW(h, msg, wp, lp),
    }
    0
}

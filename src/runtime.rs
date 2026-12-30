use super::*;
use std::cell::RefCell;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::time::Duration;
const OPEN: u32 = 0x8003;
const TRAY: u32 = 0x8001;

pub const CLOSED: u32 = 0x8004;
const HOST: &str = "SnowyWindows.Controller";
const OVERLAY: &str = "SnowyWindows";

struct Instance(Handle);
impl Drop for Instance {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

struct Renderer {
    overlay: Handle,
    canvas: Canvas,
    scene_cache: HashMap<Handle, scene::Frame>,
    snow: Snow,
    cursor: Option<Point>,
    last: Instant,
    cadence: cadence::Cadence,
    settings: Settings,
    paused: bool,
    menu: bool,
}

enum Command {
    Settings(Settings, bool, bool),
    Menu(bool),
}

struct Desktop {
    settings: Settings,
    paused: bool,
    tray: Tray,
    taskbar_created: u32,
    renderer: Sender<Command>,
}

thread_local! {
    static DESKTOP: RefCell<Option<Desktop>> = const { RefCell::new(None) };
}

pub fn apply(settings: Settings, paused: bool, clear: bool) {
    DESKTOP.with_borrow_mut(|state| {
        if let Some(app) = state {
            if !clear && app.settings == settings && app.paused == paused {
                return;
            }
            app.settings = settings;
            app.paused = paused;
            let _ = app
                .renderer
                .send(Command::Settings(settings, paused, clear));
        }
    });
}

impl Renderer {
    fn receive(&mut self, commands: &Receiver<Command>) -> bool {
        loop {
            match commands.try_recv() {
                Ok(Command::Settings(settings, paused, clear)) => {
                    self.settings = settings;
                    self.paused = paused;
                    if clear {
                        self.snow = Snow::default();
                    }
                }
                Ok(Command::Menu(open)) => self.menu = open,
                Err(TryRecvError::Empty) => return true,
                Err(TryRecvError::Disconnected) => return false,
            }
        }
    }

    unsafe fn run(
        host: Handle,
        settings: Settings,
        commands: Receiver<Command>,
    ) -> Result<(), &'static str> {
        let canvas = Canvas::new().ok_or("Не удалось создать буфер изображения")?;
        let overlay = create_window(OVERLAY, 0x080800a8, overlay);
        if overlay == 0 {
            return Err("Не удалось создать окно снега");
        }
        let mut renderer = Self {
            overlay,
            canvas,
            settings,
            scene_cache: HashMap::new(),
            snow: Snow::default(),
            cursor: None,
            last: Instant::now(),
            cadence: cadence::Cadence::new(),
            paused: false,
            menu: false,
        };
        ShowWindow(overlay, 4);
        let mut message = Message::default();
        let result = loop {
            if !renderer.receive(&commands) {
                break Ok(());
            }
            if let Err(error) = renderer.frame() {
                break Err(error);
            }
            if PeekMessageW(&mut message, 0, 0, 0, 1) != 0 {
                if message.msg == 0x12 {
                    PostMessageW(host, 0x10, 0, 0);
                    break Ok(());
                }
                DispatchMessageW(&message);
            } else {
                renderer.cadence.wait();
            }
        };
        DestroyWindow(overlay);
        result
    }
    fn frame(&mut self) -> Result<(), &'static str> {
        let now = Instant::now();
        let elapsed = now.saturating_duration_since(self.last).as_secs_f32();
        if !self.cadence.due(now) {
            return Ok(());
        }
        let dt = elapsed.clamp(0.001, 0.08);
        self.last = now;
        let mut scene = Scene::capture(&mut self.scene_cache, now);
        let rect = self.canvas.bounds;
        unsafe {
            if rect.left != GetSystemMetrics(76)
                || rect.top != GetSystemMetrics(77)
                || rect.width() != GetSystemMetrics(78)
                || rect.height() != GetSystemMetrics(79)
            {
                self.canvas = Canvas::new().ok_or("Не удалось создать буфер изображения")?;
            }
        }
        let fullscreen =
            self.settings.auto_pause && scene.fullscreen(unsafe { GetForegroundWindow() });
        let running = !fullscreen && !self.paused;
        self.snow.wind = self.settings.wind;
        self.snow.dynamic = self.settings.dynamic_snow;
        self.snow.melt_speed = self.settings.melt_speed;
        self.snow.behind_windows = self.settings.behind_windows;
        let mut position = Point::default();
        if running {
            self.snow.snowfall(&scene, dt, self.settings.intensity);
            if !self.menu
                && unsafe { GetCursorPos(&mut position) } != 0
                && scene.visible(position.x, position.y)
            {
                if let Some(last) = self.cursor.as_ref() {
                    self.snow.sweep(&scene, last, &position, dt);
                }
                self.cursor = Some(position);
            } else {
                self.cursor = None;
            }
        } else {
            self.cursor = None;
        }
        self.snow.update(&scene, if running { dt } else { 0. });
        self.canvas.clear();
        if !fullscreen {
            scene.refresh_positions(&self.scene_cache);
            self.snow.draw(&mut self.canvas, &scene);
            // Retry once if the window moved during rasterization, without
            // advancing the simulation or waiting for the drag to finish.
            if scene.refresh_positions(&self.scene_cache) {
                self.canvas.clear();
                scene.refresh_positions(&self.scene_cache);
                self.snow.draw(&mut self.canvas, &scene);
            }
        }
        if !self.canvas.present(self.overlay) {
            return Err("Не удалось отобразить снег");
        }
        Ok(())
    }
}

unsafe fn tray_data(host: Handle) -> Tray {
    let instance = GetModuleHandleW(ptr::null());
    let mut icon = LoadImageW(
        instance,
        2,
        1,
        GetSystemMetrics(49),
        GetSystemMetrics(50),
        0x8000,
    );
    if icon == 0 {
        icon = LoadIconW(instance, 1);
    }
    let mut tray = Tray {
        size: size_of::<Tray>() as u32,
        hwnd: host,
        id: 1,
        flags: 7,
        message: TRAY,
        icon,
        tip: [0; 128],
        state: 0,
        state_mask: 0,
        info: [0; 256],
        version: 0,
        info_title: [0; 64],
        info_flags: 0,
        guid: [0; 16],
        balloon_icon: 0,
    };
    let title = wide("Снежные окна");
    tray.tip[..title.len()].copy_from_slice(&title);
    tray
}

fn ensure_icon() {
    DESKTOP.with_borrow(|state| {
        if let Some(app) = state {
            unsafe {
                if Shell_NotifyIconW(1, &app.tray) == 0 {
                    Shell_NotifyIconW(0, &app.tray);
                }
            }
        }
    });
}

unsafe fn close_menu() -> Handle {
    let menu = CreatePopupMenu();
    if menu != 0 && AppendMenuW(menu, 0, 1, wide("Закрыть").as_ptr()) == 0 {
        DestroyMenu(menu);
        return 0;
    }
    menu
}

#[test]
fn right_click_only_closes() {
    unsafe {
        let menu = close_menu();
        assert_eq!(GetMenuItemCount(menu), 1);
        assert_eq!(GetMenuItemID(menu, 0), 1);
        DestroyMenu(menu);
    }
}

unsafe fn context_menu(host: Handle) {
    let menu = close_menu();
    if menu == 0 {
        return;
    }
    let mut point = Point::default();
    GetCursorPos(&mut point);
    DESKTOP.with_borrow_mut(|app| {
        if let Some(app) = app {
            let _ = app.renderer.send(Command::Menu(true));
        }
    });
    SetForegroundWindow(host);
    let command = TrackPopupMenu(menu, 0x102, point.x, point.y, 0, host, ptr::null_mut());
    DestroyMenu(menu);
    DESKTOP.with_borrow_mut(|app| {
        if let Some(app) = app {
            let _ = app.renderer.send(Command::Menu(false));
        }
    });
    PostMessageW(host, 0, 0, 0);
    if command == 1 {
        PostMessageW(host, 0x10, 0, 0);
    }
}

unsafe extern "system" fn controller(h: Handle, msg: u32, wp: usize, lp: isize) -> isize {
    match msg {
        0x10 => PostQuitMessage(0),
        OPEN | TRAY if msg == OPEN || lp == 0x202 => {
            let data =
                DESKTOP.with_borrow(|state| state.as_ref().map(|app| (app.settings, app.paused)));
            if let Some((settings, paused)) = data {
                if !panel::open(h, settings, paused) {
                    MessageBoxW(
                        h,
                        wide("Не удалось открыть настройки.").as_ptr(),
                        wide("Снежные окна").as_ptr(),
                        0x30,
                    );
                }
            }
        }
        TRAY if lp == 0x205 => context_menu(h),
        CLOSED => {
            ensure_icon();
        }
        0x113 if wp == 2 => ensure_icon(),
        _ => {
            let restored = DESKTOP.with_borrow(|state| {
                state
                    .as_ref()
                    .is_some_and(|a| msg != 0 && a.taskbar_created == msg)
            });
            if restored {
                ensure_icon();
            } else {
                return DefWindowProcW(h, msg, wp, lp);
            }
        }
    }
    0
}

unsafe extern "system" fn overlay(h: Handle, msg: u32, wp: usize, lp: isize) -> isize {
    match msg {
        0x84 => -1,
        0x10 => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(h, msg, wp, lp),
    }
}

unsafe fn create_window(
    name: &str,
    style: u32,
    proc: unsafe extern "system" fn(Handle, u32, usize, isize) -> isize,
) -> Handle {
    let instance = GetModuleHandleW(ptr::null());
    let name = wide(name);
    let class = Class {
        style: 0,
        proc,
        extra: [0; 2],
        instance,
        icon: 0,
        cursor: 0,
        brush: 0,
        menu: ptr::null(),
        name: name.as_ptr(),
    };
    if RegisterClassW(&class) == 0 {
        return 0;
    }
    CreateWindowExW(
        style,
        name.as_ptr(),
        name.as_ptr(),
        0x80000000,
        0,
        0,
        0,
        0,
        0,
        0,
        instance,
        ptr::null_mut(),
    )
}

unsafe fn forward_launch() -> Result<(), &'static str> {
    let name = wide(HOST);
    let legacy = wide(OVERLAY);
    for _ in 0..50 {
        let mut id = FindWindowW(name.as_ptr(), name.as_ptr());
        if id == 0 {
            id = FindWindowW(legacy.as_ptr(), legacy.as_ptr());
        }
        let mut pid = 0;
        if id != 0 && GetWindowThreadProcessId(id, &mut pid) != 0 {
            AllowSetForegroundWindow(pid);
            if PostMessageW(id, OPEN, 0, 0) != 0 {
                return Ok(());
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Err("Не удалось открыть настройки работающего приложения")
}

pub fn run() -> Result<(), &'static str> {
    unsafe {
        let mutex = Instance(CreateMutexW(
            ptr::null_mut(),
            0,
            wide(r"Local\SnowyWindowsApp").as_ptr(),
        ));
        if mutex.0 == 0 {
            return Err("Не удалось запустить приложение");
        }
        let running = GetLastError() == 183;
        let autostart = std::env::args_os().any(|arg| arg == "--autostart");
        if running {
            return if autostart { Ok(()) } else { forward_launch() };
        }
        SetProcessDpiAwarenessContext(-4);
        let settings = Settings::path()
            .map(|path| Settings::load(&path))
            .unwrap_or_default();
        let host = create_window(HOST, 0x80, controller);
        if host == 0 {
            return Err("Не удалось создать служебное окно");
        }
        let (sender, receiver) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("snow-render".into())
            .spawn(move || {
                let result = Renderer::run(host, settings, receiver);
                if result.is_err() {
                    PostMessageW(host, 0x10, 0, 0);
                }
                result
            })
            .map_err(|_| "Не удалось запустить снегопад")?;
        DESKTOP.set(Some(Desktop {
            settings,
            paused: false,
            tray: tray_data(host),
            renderer: sender,
            taskbar_created: RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()),
        }));
        ensure_icon();
        let timers = SetTimer(host, 2, 5000, 0) != 0;
        let mut status = 0;
        if timers {
            if !autostart {
                PostMessageW(host, OPEN, 0, 0);
            }
            let mut message = Message::default();
            loop {
                status = GetMessageW(&mut message, 0, 0, 0);
                if status <= 0 {
                    break;
                }
                DispatchMessageW(&message);
            }
        }
        let panel = panel::current();
        if panel != 0 {
            DestroyWindow(panel);
        }
        let app = DESKTOP.take().unwrap();
        Shell_NotifyIconW(2, &app.tray);
        drop(app);
        let result = thread.join().map_err(|_| "Ошибка потока снегопада")?;
        DestroyWindow(host);
        if !timers || status < 0 {
            return Err("Ошибка обработки сообщений Windows");
        }
        result
    }
}

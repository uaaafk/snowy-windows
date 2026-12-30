use std::ffi::c_void;
pub type Handle = isize;
type Ptr = *mut c_void;
#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}
impl Rect {
    pub fn width(self) -> i32 {
        self.right - self.left
    }
    pub fn height(self) -> i32 {
        self.bottom - self.top
    }
    pub fn contains(self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}
#[repr(C)]
#[derive(Default)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}
#[repr(C)]
#[derive(Default)]
pub struct Paint {
    pub dc: Handle,
    pub erase: i32,
    pub rect: Rect,
    pub restore: i32,
    pub update: i32,
    pub reserved: [u8; 32],
}
#[repr(C)]
pub struct MouseTracking {
    pub size: u32,
    pub flags: u32,
    pub hwnd: Handle,
    pub hover_time: u32,
}
#[repr(C)]
pub struct Class {
    pub style: u32,
    pub proc: unsafe extern "system" fn(Handle, u32, usize, isize) -> isize,
    pub extra: [i32; 2],
    pub instance: Handle,
    pub icon: Handle,
    pub cursor: Handle,
    pub brush: Handle,
    pub menu: *const u16,
    pub name: *const u16,
}
#[repr(C)]
#[derive(Default)]
pub struct Message {
    pub hwnd: Handle,
    pub msg: u32,
    pub wp: usize,
    pub lp: isize,
    pub time: u32,
    pub point: Point,
    pub private: u32,
}
#[repr(C)]
pub struct Monitor {
    pub size: u32,
    pub bounds: Rect,
    pub work: Rect,
    pub flags: u32,
}
#[repr(C)]
pub struct Tray {
    pub size: u32,
    pub hwnd: Handle,
    pub id: u32,
    pub flags: u32,
    pub message: u32,
    pub icon: Handle,
    pub tip: [u16; 128],
    pub state: u32,
    pub state_mask: u32,
    pub info: [u16; 256],
    pub version: u32,
    pub info_title: [u16; 64],
    pub info_flags: u32,
    pub guid: [u8; 16],
    pub balloon_icon: Handle,
}
const _: () = assert!(
    std::mem::size_of::<Tray>()
        == if cfg!(target_pointer_width = "64") {
            976
        } else {
            956
        }
);
#[repr(C)]
pub struct Bitmap {
    pub size: u32,
    pub width: i32,
    pub height: i32,
    pub planes: u16,
    pub bits: u16,
    pub rest: [u32; 6],
}
#[link(name = "user32", kind = "raw-dylib")]
extern "system" {
    pub fn SystemParametersInfoW(action: u32, size: u32, data: Ptr, flags: u32) -> i32;
    pub fn SetProcessDpiAwarenessContext(context: Handle) -> i32;
    pub fn RegisterClassW(class: &Class) -> u16;
    pub fn RegisterWindowMessageW(name: *const u16) -> u32;
    pub fn CreateWindowExW(
        ex: u32,
        class: *const u16,
        title: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: Handle,
        menu: Handle,
        instance: Handle,
        param: Ptr,
    ) -> Handle;
    pub fn DefWindowProcW(hwnd: Handle, msg: u32, wp: usize, lp: isize) -> isize;
    pub fn DestroyWindow(hwnd: Handle) -> i32;
    pub fn PostQuitMessage(code: i32);
    pub fn SetTimer(hwnd: Handle, id: usize, interval: u32, callback: Handle) -> usize;
    pub fn KillTimer(hwnd: Handle, id: usize) -> i32;
    pub fn GetMessageW(msg: &mut Message, hwnd: Handle, min: u32, max: u32) -> i32;
    pub fn PeekMessageW(msg: &mut Message, hwnd: Handle, min: u32, max: u32, remove: u32) -> i32;
    pub fn MsgWaitForMultipleObjectsEx(
        count: u32,
        handles: *const Handle,
        timeout: u32,
        mask: u32,
        flags: u32,
    ) -> u32;
    pub fn DispatchMessageW(msg: &Message) -> isize;
    pub fn EnumDisplaySettingsW(device: *const u16, mode: u32, settings: Ptr) -> i32;
    pub fn GetSystemMetrics(index: i32) -> i32;
    pub fn EnumWindows(
        callback: unsafe extern "system" fn(Handle, isize) -> i32,
        data: isize,
    ) -> i32;
    pub fn EnumDisplayMonitors(
        dc: Handle,
        rect: Ptr,
        callback: unsafe extern "system" fn(Handle, Handle, *const Rect, isize) -> i32,
        data: isize,
    ) -> i32;
    pub fn GetMonitorInfoW(monitor: Handle, info: *mut Monitor) -> i32;
    pub fn GetForegroundWindow() -> Handle;
    pub fn GetWindowPlacement(hwnd: Handle, placement: *mut WindowPlacement) -> i32;
    pub fn GetWindowRect(hwnd: Handle, rect: &mut Rect) -> i32;
    pub fn GetClientRect(hwnd: Handle, rect: &mut Rect) -> i32;
    pub fn AdjustWindowRectExForDpi(
        rect: &mut Rect,
        style: u32,
        menu: i32,
        ex: u32,
        dpi: u32,
    ) -> i32;
    pub fn SetWindowPos(
        hwnd: Handle,
        after: Handle,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        flags: u32,
    ) -> i32;
    pub fn IsZoomed(hwnd: Handle) -> i32;
    pub fn BeginPaint(hwnd: Handle, paint: &mut Paint) -> Handle;
    pub fn EndPaint(hwnd: Handle, paint: &Paint) -> i32;
    pub fn InvalidateRect(hwnd: Handle, rect: *const Rect, erase: i32) -> i32;
    pub fn FillRect(dc: Handle, rect: &Rect, brush: Handle) -> i32;
    pub fn FindWindowW(class: *const u16, title: *const u16) -> Handle;
    pub fn PostMessageW(hwnd: Handle, message: u32, wp: usize, lp: isize) -> i32;
    pub fn GetClassNameW(hwnd: Handle, name: *mut u16, len: i32) -> i32;
    pub fn IsWindowVisible(hwnd: Handle) -> i32;
    pub fn IsIconic(hwnd: Handle) -> i32;
    pub fn GetWindowLongW(hwnd: Handle, index: i32) -> i32;
    pub fn UpdateLayeredWindow(
        hwnd: Handle,
        dc: Handle,
        pos: &Point,
        size: &Point,
        src: Handle,
        origin: &Point,
        key: u32,
        blend: &[u8; 4],
        flags: u32,
    ) -> i32;
    pub fn ShowWindow(hwnd: Handle, cmd: i32) -> i32;
    pub fn GetCursorPos(p: &mut Point) -> i32;
    pub fn TrackMouseEvent(event: *mut MouseTracking) -> i32;
    pub fn GetDpiForWindow(hwnd: Handle) -> u32;
    pub fn MonitorFromWindow(hwnd: Handle, flags: u32) -> Handle;
    pub fn SetCapture(hwnd: Handle) -> Handle;
    pub fn ReleaseCapture() -> i32;
    pub fn LoadCursorW(instance: Handle, name: usize) -> Handle;
    pub fn CreatePopupMenu() -> Handle;
    #[cfg(test)]
    pub fn GetMenuItemCount(menu: Handle) -> i32;
    #[cfg(test)]
    pub fn GetMenuItemID(menu: Handle, position: i32) -> u32;
    pub fn AppendMenuW(menu: Handle, flags: u32, id: usize, text: *const u16) -> i32;
    pub fn SetForegroundWindow(hwnd: Handle) -> i32;
    pub fn AllowSetForegroundWindow(process: u32) -> i32;
    pub fn GetWindowThreadProcessId(hwnd: Handle, process: &mut u32) -> u32;
    pub fn TrackPopupMenu(
        menu: Handle,
        flags: u32,
        x: i32,
        y: i32,
        reserved: i32,
        hwnd: Handle,
        rect: Ptr,
    ) -> u32;
    pub fn DestroyMenu(menu: Handle) -> i32;
    pub fn LoadIconW(instance: Handle, name: usize) -> Handle;
    pub fn LoadImageW(
        instance: Handle,
        name: usize,
        kind: u32,
        width: i32,
        height: i32,
        flags: u32,
    ) -> Handle;
    pub fn MessageBoxW(hwnd: Handle, text: *const u16, title: *const u16, flags: u32) -> i32;
}
#[link(name = "gdi32", kind = "raw-dylib")]
extern "system" {
    pub fn CreateCompatibleDC(dc: Handle) -> Handle;
    pub fn BitBlt(
        dc: Handle,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        src: Handle,
        sx: i32,
        sy: i32,
        flags: u32,
    ) -> i32;
    pub fn CreateSolidBrush(color: u32) -> Handle;
    pub fn GdiFlush() -> i32;
    pub fn SetBkMode(dc: Handle, mode: i32) -> i32;
    pub fn GetTextExtentPoint32W(dc: Handle, text: *const u16, count: i32, size: &mut Point)
        -> i32;
    pub fn SetTextColor(dc: Handle, color: u32) -> u32;
    pub fn TextOutW(dc: Handle, x: i32, y: i32, text: *const u16, count: i32) -> i32;
    pub fn CreateFontW(
        height: i32,
        width: i32,
        escape: i32,
        orientation: i32,
        weight: i32,
        italic: u32,
        underline: u32,
        strike: u32,
        charset: u32,
        precision: u32,
        clip: u32,
        quality: u32,
        pitch: u32,
        face: *const u16,
    ) -> Handle;
    pub fn CreateDIBSection(
        dc: Handle,
        info: &Bitmap,
        usage: u32,
        bits: &mut *mut u32,
        section: Handle,
        offset: u32,
    ) -> Handle;
    pub fn SelectObject(dc: Handle, obj: Handle) -> Handle;
    pub fn DeleteObject(obj: Handle) -> i32;
    pub fn DeleteDC(dc: Handle) -> i32;
}
#[link(name = "dwmapi", kind = "raw-dylib")]
extern "system" {
    pub fn DwmGetWindowAttribute(hwnd: Handle, attr: u32, data: Ptr, size: u32) -> i32;
    pub fn DwmSetWindowAttribute(hwnd: Handle, attr: u32, data: Ptr, size: u32) -> i32;
}
#[link(name = "shell32", kind = "raw-dylib")]
extern "system" {
    pub fn Shell_NotifyIconW(action: u32, data: &Tray) -> i32;
}
#[link(name = "kernel32", kind = "raw-dylib")]
extern "system" {
    pub fn GetModuleHandleW(name: *const u16) -> Handle;
    pub fn CreateMutexW(attrs: Ptr, owner: i32, name: *const u16) -> Handle;
    pub fn CloseHandle(obj: Handle) -> i32;
    pub fn CreateWaitableTimerExW(attrs: Ptr, name: *const u16, flags: u32, access: u32) -> Handle;
    pub fn SetWaitableTimer(
        timer: Handle,
        due: &i64,
        period: i32,
        callback: Ptr,
        arg: Ptr,
        resume: i32,
    ) -> i32;
    pub fn GetLastError() -> u32;
}
#[link(name = "advapi32", kind = "raw-dylib")]
extern "system" {
    pub fn RegGetValueW(
        key: Handle,
        subkey: *const u16,
        name: *const u16,
        flags: u32,
        kind: Ptr,
        data: Ptr,
        bytes: &mut u32,
    ) -> i32;
    pub fn RegSetKeyValueW(
        key: Handle,
        subkey: *const u16,
        name: *const u16,
        kind: u32,
        data: *const u16,
        bytes: u32,
    ) -> i32;
    pub fn RegDeleteKeyValueW(key: Handle, subkey: *const u16, name: *const u16) -> i32;
}

#[repr(C)]
#[derive(Default)]
pub struct WindowPlacement {
    pub size: u32,
    pub flags: u32,
    pub show: u32,
    pub min: Point,
    pub max: Point,
    pub normal: Rect,
}

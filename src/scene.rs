use super::*;
#[derive(Default)]
pub(crate) struct Scene {
    pub windows: Vec<(Handle, Rect)>,
    pub screens: Vec<Monitor>,
    pub bars: Vec<Rect>,
}

pub(crate) struct Frame {
    pub outer: Rect,
    pub visible: Rect,
    pub changed: Instant,
}

impl Frame {
    pub fn follow(&self, next: Rect) -> Rect {
        Rect {
            left: next.left + self.visible.left - self.outer.left,
            top: next.top + self.visible.top - self.outer.top,
            right: next.right + self.visible.right - self.outer.right,
            bottom: next.bottom + self.visible.bottom - self.outer.bottom,
        }
    }
}

unsafe extern "system" fn collect_monitor(
    id: Handle,
    _: Handle,
    _: *const Rect,
    data: isize,
) -> i32 {
    let mut info = Monitor {
        size: size_of::<Monitor>() as u32,
        bounds: Rect::default(),
        work: Rect::default(),
        flags: 0,
    };
    if GetMonitorInfoW(id, &mut info) != 0 {
        (*(data as *mut Scene)).screens.push(info);
    }
    1
}

unsafe extern "system" fn collect_window(id: Handle, data: isize) -> i32 {
    if IsWindowVisible(id) == 0 || IsIconic(id) != 0 {
        return 1;
    }
    let mut bounds = Rect::default();
    if GetWindowRect(id, &mut bounds) == 0 {
        return 1;
    }
    let mut class = [0u16; 128];
    let len = GetClassNameW(id, class.as_mut_ptr(), class.len() as i32);
    let name = String::from_utf16_lossy(&class[..len as usize]);
    let scene = &mut *(data as *mut Scene);
    if matches!(name.as_str(), "Shell_TrayWnd" | "Shell_SecondaryTrayWnd") {
        scene.bars.push(bounds);
        return 1;
    }
    if matches!(
        name.as_str(),
        "WorkerW"
            | "Progman"
            | "SnowyWindows"
            | "tooltips_class32"
            | "XamlExplorerHostIslandWindow"
    ) || GetWindowLongW(id, -20) & 0x80 != 0
        || bounds.width() < 100
        || bounds.height() < 60
    {
        return 1;
    }
    let mut cloaked = 0u32;
    DwmGetWindowAttribute(id, 14, ptr::addr_of_mut!(cloaked).cast(), 4);
    if cloaked == 0 {
        scene.windows.push((id, bounds));
    }
    1
}

impl Scene {
    pub fn capture(cache: &mut HashMap<Handle, Frame>, now: Instant) -> Self {
        let mut scene = Self::default();
        let data = ptr::addr_of_mut!(scene) as isize;
        unsafe {
            EnumDisplayMonitors(0, ptr::null_mut(), collect_monitor, data);
            EnumWindows(collect_window, data);
        }
        cache.retain(|id, _| scene.windows.iter().any(|(h, _)| h == id));
        for (id, rect) in &mut scene.windows {
            let outer = *rect;
            if let Some(frame) = cache.get_mut(id) {
                // DWM may still report the previous frame while dragging or resizing.
                if outer != frame.outer {
                    frame.visible = frame.follow(outer);
                    frame.outer = outer;
                    frame.changed = now;
                }
                if now.saturating_duration_since(frame.changed).as_millis() < 120 {
                    *rect = frame.visible;
                    continue;
                }
            }
            let mut visible = outer;
            if unsafe { DwmGetWindowAttribute(*id, 9, ptr::addr_of_mut!(visible).cast(), 16) } == 0
                && visible.width() > 0
                && visible.height() > 0
            {
                *rect = visible;
            }
            cache.insert(
                *id,
                Frame {
                    outer,
                    visible: *rect,
                    changed: now,
                },
            );
        }
        scene
    }

    // Recheck just the positions after simulation, while keeping the same
    // window order and frame insets for clipping, shadows and snow caps.
    pub fn refresh_positions(&mut self, cache: &HashMap<Handle, Frame>) -> bool {
        let mut moved = false;

        for (id, visible) in &mut self.windows {
            let frame = &cache[id];
            let mut outer = Rect::default();
            if unsafe { GetWindowRect(*id, &mut outer) } != 0
                && outer.width() == frame.outer.width()
                && outer.height() == frame.outer.height()
            {
                let latest = frame.follow(outer);
                moved |= latest != *visible;

                *visible = latest;
            }
        }
        moved
    }

    pub fn fullscreen(&self, active: Handle) -> bool {
        self.windows.iter().any(|(h, r)| {
            *h == active
                && self.screens.iter().any(|m| {
                    let b = m.bounds;
                    r.left <= b.left && r.right >= b.right && r.top <= b.top && r.bottom >= b.bottom
                })
        })
    }

    pub fn visible(&self, x: i32, y: i32) -> bool {
        self.screens.iter().any(|screen| screen.work.contains(x, y))
            && !self.bars.iter().any(|bar| bar.contains(x, y))
    }

    pub fn exposed(&self, layer: usize, x: i32, y: i32) -> bool {
        !self.windows[..layer].iter().any(|(_, r)| r.contains(x, y))
    }
}

use super::*;
use std::time::Duration;

#[repr(C)]
struct Display {
    monitor: Monitor,
    name: [u16; 32],
}

#[repr(C)]
struct Mode {
    device: [u16; 32],
    spec_version: u16,
    driver_version: u16,
    size: u16,
    extra: u16,
    fields: u32,
    display_fields: [u8; 108],
    frequency: u32,
    remaining: [u32; 8],
}
const _: () = assert!(size_of::<Mode>() == 220 && std::mem::offset_of!(Mode, frequency) == 184);

unsafe extern "system" fn read_display(id: Handle, _: Handle, _: *const Rect, data: isize) -> i32 {
    let mut display = Display {
        monitor: Monitor {
            size: size_of::<Display>() as u32,
            bounds: Rect::default(),
            work: Rect::default(),
            flags: 0,
        },
        name: [0; 32],
    };
    if GetMonitorInfoW(id, ptr::addr_of_mut!(display).cast()) != 0 {
        let mut mode: Mode = std::mem::zeroed();
        mode.size = size_of::<Mode>() as u16;
        if EnumDisplaySettingsW(
            display.name.as_ptr(),
            u32::MAX,
            ptr::addr_of_mut!(mode).cast(),
        ) != 0
            && mode.frequency > 1
        {
            let fastest = &mut *(data as *mut u32);
            *fastest = (*fastest).max(mode.frequency);
        }
    }
    1
}

fn interval() -> Duration {
    let mut hz = 0u32;
    unsafe {
        EnumDisplayMonitors(
            0,
            ptr::null_mut(),
            read_display,
            ptr::addr_of_mut!(hz) as isize,
        );
    }
    Duration::from_secs_f64(1.0 / if hz == 0 { 60.0 } else { hz as f64 })
}

pub struct Cadence {
    timer: Handle,
    period: Duration,
    next: Instant,
    check: Instant,
}

impl Cadence {
    pub fn new() -> Self {
        let timer = unsafe { CreateWaitableTimerExW(ptr::null_mut(), ptr::null(), 2, 0x100002) };
        Self {
            timer,
            period: interval(),
            next: Instant::now(),
            check: Instant::now() + Duration::from_secs(2),
        }
    }

    pub fn due(&mut self, now: Instant) -> bool {
        if now >= self.check {
            self.period = interval();
            self.check = now + Duration::from_secs(2);
        }
        if now < self.next {
            return false;
        }
        // Keep the original phase after a late frame, skipping missed deadlines.
        let late = now.duration_since(self.next);
        let remainder = late.as_nanos() % self.period.as_nanos();
        self.next = now + self.period - Duration::from_nanos(remainder as u64);
        true
    }

    pub fn wait(&self) {
        let timer = self.timer;
        let next = self.next;
        let remaining = next.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return;
        }
        let due = -(remaining.as_nanos().div_ceil(100) as i64);
        unsafe {
            let armed = timer != 0
                && SetWaitableTimer(timer, &due, 0, ptr::null_mut(), ptr::null_mut(), 0) != 0;
            let timeout = if armed {
                u32::MAX
            } else {
                remaining.as_micros().div_ceil(1000) as u32
            };
            MsgWaitForMultipleObjectsEx(armed as u32, &timer, timeout, 0x04ff, 4);
        }
    }
}
impl Drop for Cadence {
    fn drop(&mut self) {
        if self.timer != 0 {
            unsafe {
                CloseHandle(self.timer);
            }
        }
    }
}

#[test]
fn movement_events_share_the_display_rate() {
    let now = Instant::now();
    for hz in [60, 90, 144, 165, 240] {
        let mut clock = Cadence {
            timer: 0,
            period: Duration::from_secs_f64(1.0 / hz as f64),
            next: now,
            check: now + Duration::from_secs(2),
        };
        let frames = (0..1000)
            .filter(|ms| clock.due(now + Duration::from_millis(*ms)))
            .count();
        assert_eq!(frames, hz);
    }
}

use super::*;
const USER: Handle = 0x80000001u32 as i32 as Handle;
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_NAME: &str = "SnowyWindows";

fn autostart_command() -> Option<Vec<u16>> {
    use std::os::windows::ffi::OsStrExt;
    let path = std::env::current_exe().ok()?;
    let mut command = vec![b'"' as u16];
    command.extend(path.as_os_str().encode_wide());
    command.extend(wide("\" --autostart"));
    Some(command)
}

pub(crate) fn autostart_enabled() -> bool {
    let Some(command) = autostart_command() else {
        return false;
    };
    let mut value = vec![0u16; command.len()];
    let mut bytes = (value.len() * 2) as u32;
    let result = unsafe {
        RegGetValueW(
            USER,
            wide(RUN_KEY).as_ptr(),
            wide(RUN_NAME).as_ptr(),
            2,
            ptr::null_mut(),
            value.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    result == 0 && command == value
}

pub(crate) fn set_autostart(enabled: bool) -> bool {
    if !enabled && !autostart_enabled() {
        return true;
    }
    let key = wide(RUN_KEY);
    let name = wide(RUN_NAME);
    unsafe {
        if enabled {
            let Some(command) = autostart_command() else {
                return false;
            };
            RegSetKeyValueW(
                USER,
                key.as_ptr(),
                name.as_ptr(),
                1,
                command.as_ptr(),
                (command.len() * 2) as u32,
            ) == 0
        } else {
            matches!(RegDeleteKeyValueW(USER, key.as_ptr(), name.as_ptr()), 0 | 2)
        }
    }
}

const INTENSITY: std::ops::RangeInclusive<u32> = 25..=200;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Settings {
    pub(crate) behind_windows: bool,
    pub(crate) intensity: u32,
    pub(crate) melt_speed: u32,
    pub(crate) wind: bool,
    pub(crate) auto_pause: bool,
    pub(crate) dynamic_snow: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            behind_windows: false,
            intensity: 100,
            melt_speed: 100,
            wind: false,
            auto_pause: true,
            dynamic_snow: false,
        }
    }
}

impl Settings {
    pub(crate) fn path() -> Option<std::path::PathBuf> {
        config_path("settings.txt")
    }

    pub(crate) fn load(path: &std::path::Path) -> Self {
        let mut settings = Self::default();
        let Ok(text) = std::fs::read_to_string(path) else {
            return settings;
        };
        for (key, value) in text.lines().filter_map(|line| line.split_once('=')) {
            let value = value.trim();
            match key.trim() {
                "intensity" | "melt_speed" => {
                    let Ok(number) = value.parse::<u32>() else {
                        continue;
                    };
                    if !INTENSITY.contains(&number) {
                        continue;
                    }
                    if key.trim() == "intensity" {
                        settings.intensity = number;
                    } else {
                        settings.melt_speed = number;
                    }
                }
                "behind_windows" => {
                    settings.behind_windows = value.parse().unwrap_or(settings.behind_windows)
                }
                "auto_pause" => settings.auto_pause = value.parse().unwrap_or(settings.auto_pause),
                "dynamic_snow" => {
                    settings.dynamic_snow = value.parse().unwrap_or(settings.dynamic_snow)
                }
                "wind" => settings.wind = value.parse().unwrap_or(settings.wind),
                _ => {}
            }
        }
        settings
    }
}

fn config_path(name: &str) -> Option<std::path::PathBuf> {
    let dir = std::env::var_os("LOCALAPPDATA")?;
    if !std::path::Path::new(&dir).is_absolute() {
        return None;
    }
    Some(
        std::path::PathBuf::from(dir)
            .join("SnowyWindows")
            .join(name),
    )
}

impl Settings {
    pub(crate) fn save(self, path: &std::path::Path) -> std::io::Result<()> {
        save_text(
            path,
            format!(
                "intensity={}\nbehind_windows={}\nmelt_speed={}\nwind={}\nauto_pause={}\ndynamic_snow={}\n",
                self.intensity, self.behind_windows, self.melt_speed, self.wind, self.auto_pause, self.dynamic_snow
            ),
        )
    }
}

fn save_text(path: &std::path::Path, text: String) -> std::io::Result<()> {
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    let parent = path
        .parent()
        .ok_or_else(|| std::io::Error::other("Нет папки настроек"))?;
    for attempt in 0..3 {
        let result = std::fs::create_dir_all(parent)
            .and_then(|_| std::fs::write(&temp, &text))
            .and_then(|_| std::fs::rename(&temp, path));
        match result {
            Err(error) if attempt < 2 && matches!(error.raw_os_error(), Some(5 | 32 | 33)) => {
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
            result => {
                if result.is_err() {
                    let _ = std::fs::remove_file(&temp);
                }
                return result;
            }
        }
    }
    unreachable!()
}

#[derive(Clone, Copy)]
pub(crate) struct Placement {
    pub(crate) bounds: Rect,
    pub(crate) expanded: bool,
}

pub(crate) fn placement_path() -> Option<std::path::PathBuf> {
    config_path("window.txt")
}

impl Placement {
    pub(crate) fn load(path: &std::path::Path) -> Option<Self> {
        let text = std::fs::read_to_string(path).ok()?;
        let mut fields = text.split_whitespace();
        let mut number = || fields.next()?.parse::<i32>().ok();
        let left = number()?;
        let top = number()?;
        let width = number()?;
        let height = number()?;
        if !(1..=32768).contains(&width) || !(1..=32768).contains(&height) {
            return None;
        }
        let bounds = Rect {
            left,
            top,
            right: left.checked_add(width)?,
            bottom: top.checked_add(height)?,
        };
        Some(Self {
            bounds,
            expanded: number()? == 1,
        })
    }

    pub(crate) fn save(self, path: &std::path::Path) -> std::io::Result<()> {
        let r = self.bounds;
        save_text(
            path,
            format!(
                "{} {} {} {} {} 0",
                r.left,
                r.top,
                r.width(),
                r.height(),
                self.expanded as u8
            ),
        )
    }

    pub(crate) fn fit(self, work: Rect, minimum: Rect) -> Rect {
        let width = self.bounds.width().max(minimum.width()).min(work.width());
        let height = self
            .bounds
            .height()
            .max(minimum.height())
            .min(work.height());
        let left = self.bounds.left.clamp(work.left, work.right - width);
        let top = self.bounds.top.clamp(work.top, work.bottom - height);
        Rect {
            left,
            top,
            right: left + width,
            bottom: top + height,
        }
    }
}

#[test]
fn placement_keeps_visible_windows_and_recovers_disconnected_monitors() {
    let work = Rect {
        left: 0,
        top: 0,
        right: 1280,
        bottom: 720,
    };
    let minimum = Rect {
        left: 0,
        top: 0,
        right: 372,
        bottom: 293,
    };
    let mut saved = Placement {
        bounds: Rect {
            left: 200,
            top: 130,
            right: 720,
            bottom: 710,
        },
        expanded: true,
    };
    assert_eq!(saved.fit(work, minimum), saved.bounds);
    saved.bounds.left -= 1800;
    saved.bounds.right -= 1800;
    let restored = saved.fit(work, minimum);
    assert_eq!(restored.left, 0);
    assert_eq!(restored.width(), 520);
    assert_eq!(restored.height(), 580);
}

#[test]
fn settings_survive_restart() {
    let path = std::env::temp_dir()
        .join(format!("snowy-test-{}", std::process::id()))
        .join("settings.txt");
    let settings = Settings {
        behind_windows: true,
        intensity: 137,
        melt_speed: 73,
        wind: true,
        auto_pause: false,
        dynamic_snow: true,
    };
    settings.save(&path).unwrap();
    assert_eq!(Settings::load(&path), settings);
    Settings::default().save(&path).unwrap();
    assert_eq!(Settings::load(&path), Settings::default());
    std::fs::remove_file(&path).unwrap();
    std::fs::remove_dir(path.parent().unwrap()).unwrap();
}

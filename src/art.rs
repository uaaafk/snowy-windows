use super::*;
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Palette {
    pub(super) background: u32,
    text: u32,
    track: u32,
    accent: u32,
    label: u32,
    line: u32,
    inactive: u32,
}

pub(super) const LIGHT: Palette = Palette {
    background: 0xF8FAFE,
    text: 0x203854,
    track: 0xD5E1F0,
    accent: 0x2678DD,
    label: 0x145DB8,
    line: 0xDDE6F1,
    inactive: 0xA6B5C8,
};
pub(super) const DARK: Palette = Palette {
    background: 0x202329,
    text: 0xE1E8F2,
    track: 0x424B58,
    accent: 0x519AFF,
    label: 0x8BBEFF,
    line: 0x383F49,
    inactive: 0x596677,
};

pub(super) fn system_palette() -> Palette {
    let mut value = 1u32;
    let mut bytes = 4;
    let result = unsafe {
        RegGetValueW(
            0x80000001u32 as i32 as isize,
            wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize").as_ptr(),
            wide("AppsUseLightTheme").as_ptr(),
            0x10,
            ptr::null_mut(),
            ptr::addr_of_mut!(value).cast(),
            &mut bytes,
        )
    };
    if result == 0 && value == 0 {
        DARK
    } else {
        LIGHT
    }
}

#[repr(C)]
#[derive(Default)]
struct LogFont {
    metrics: [i32; 5],
    attributes: [u8; 8],
    face: [u16; 32],
}

#[repr(C)]
#[derive(Default)]
struct NonClientMetrics {
    size: u32,
    dimensions: [i32; 5],
    caption: LogFont,
    small_caption_size: [i32; 2],
    small_caption: LogFont,
    menu_size: [i32; 2],
    menu: LogFont,
    status: LogFont,
    message: LogFont,
    padded_border: i32,
}

pub(super) fn system_face() -> [u16; 32] {
    let mut metrics = NonClientMetrics {
        size: size_of::<NonClientMetrics>() as u32,
        ..Default::default()
    };
    if unsafe { SystemParametersInfoW(0x29, metrics.size, ptr::addr_of_mut!(metrics).cast(), 0) }
        != 0
    {
        return metrics.message.face;
    }
    let mut face = [0; 32];
    let fallback = wide("Segoe UI");
    face[..fallback.len()].copy_from_slice(&fallback);
    face
}

fn blend(from: u32, to: u32, amount: f32) -> u32 {
    let channel = |shift: u32| {
        let a = ((from >> shift) & 255) as f32;
        let b = ((to >> shift) & 255) as f32;
        (a + (b - a) * amount).round() as u32
    };
    channel(16) << 16 | channel(8) << 8 | channel(0)
}

impl Palette {
    pub(super) fn blend(self, target: Self, t: f32) -> Self {
        let mix = |a, b| blend(a, b, t);
        Self {
            background: mix(self.background, target.background),
            text: mix(self.text, target.text),
            track: mix(self.track, target.track),
            accent: mix(self.accent, target.accent),
            label: mix(self.label, target.label),
            line: mix(self.line, target.line),
            inactive: mix(self.inactive, target.inactive),
        }
    }
}

pub(super) fn slider_value(x: i32) -> u32 {
    25 + ((x - LEFT).clamp(0, RIGHT - LEFT) as f32 * 175.0 / (RIGHT - LEFT) as f32).round() as u32
}

pub(super) fn thumb(value: u32) -> f32 {
    LEFT as f32 + (value - 25) as f32 * (RIGHT - LEFT) as f32 / 175.0
}

pub(super) fn label(slider: usize, value: u32) -> &'static str {
    if slider == 1 {
        return match value {
            25..=74 => "Медленно",
            75..=124 => "Обычно",
            _ => "Быстро",
        };
    }
    match value {
        0..=37 => "Очень слабый",
        38..=74 => "Слабый",
        75..=124 => "Средний",
        125..=174 => "Сильный",
        _ => "Очень сильный",
    }
}

#[derive(Clone, Copy)]
pub(super) struct LabelFade {
    pub(super) previous: &'static str,
    pub(super) start: Instant,
}

pub(super) const TEXT_SCALE: i32 = 3;

pub(super) struct TextMask {
    pub(super) width: i32,
    pub(super) coverage: Vec<u8>,
}

impl TextMask {
    pub(super) unsafe fn render(face: &[u16; 32], value: &str, height: i32, weight: i32) -> Self {
        const SCALE: i32 = TEXT_SCALE;
        let empty = Self {
            width: 0,
            coverage: Vec::new(),
        };
        let Some(mut surface) = Canvas::with_bounds(Rect {
            left: 0,
            top: 0,
            right: height * 30,
            bottom: height * 2,
        }) else {
            return empty;
        };
        surface.clear();
        let font = CreateFontW(
            -height,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            1,
            0,
            0,
            4,
            0,
            face.as_ptr(),
        );
        if font == 0 {
            return empty;
        }
        let old = SelectObject(surface.dc, font);
        SetBkMode(surface.dc, 1);
        SetTextColor(surface.dc, 0xffffff);
        let chars = wide(value);
        let count = chars.len() as i32 - 1;
        let mut size = Point::default();
        GetTextExtentPoint32W(surface.dc, chars.as_ptr(), count, &mut size);
        TextOutW(surface.dc, 0, 0, chars.as_ptr(), count);
        GdiFlush();
        SelectObject(surface.dc, old);
        DeleteObject(font);
        let width = (size.x + SCALE - 1) / SCALE;
        let rows = (size.y + SCALE - 1) / SCALE;
        let stride = surface.bounds.width();
        if width * SCALE > stride || rows * SCALE > surface.bounds.height() {
            return empty;
        }
        let mut coverage = Vec::with_capacity((width * rows) as usize);
        for y in 0..rows {
            for x in 0..width {
                let mut total = 0;
                for dy in 0..SCALE {
                    for dx in 0..SCALE {
                        let offset = (y * SCALE + dy) * stride + x * SCALE + dx;
                        total += *surface.pixels.add(offset as usize) & 255;
                    }
                }
                let samples = (SCALE * SCALE) as u32;
                coverage.push(((total + samples / 2) / samples) as u8);
            }
        }
        Self { width, coverage }
    }
}

impl Panel {
    fn rect(
        &self,
        canvas: &mut Canvas,
        position: (f32, f32),
        size: (f32, f32),
        radius: f32,
        color: u32,
    ) {
        let (x, y) = position;
        let (w, h) = size;
        let left = x * self.scale;
        let top = y * self.scale;
        let right = (x + w) * self.scale;
        let bottom = (y + h) * self.scale;
        let radius = radius.min(w / 2.0).min(h / 2.0) * self.scale;
        for row in top.floor() as i32..bottom.ceil() as i32 {
            let cy = row as f32 + 0.5;
            let dy = (top + radius - cy).max(cy - bottom + radius).max(0.0);
            for col in left.floor() as i32..right.ceil() as i32 {
                let cx = col as f32 + 0.5;
                let dx = (left + radius - cx).max(cx - right + radius).max(0.0);
                let coverage = (radius + 0.5 - (dx * dx + dy * dy).sqrt())
                    .min(cx + 0.5 - left)
                    .min(right - cx + 0.5)
                    .min(cy + 0.5 - top)
                    .min(bottom - cy + 0.5)
                    .clamp(0.0, 1.0);
                if coverage > 0.0 {
                    let pixel =
                        ((coverage * 255.0).round() as u32) << 24 | blend(0, color, coverage);
                    canvas.pixel(canvas.bounds.left + col, canvas.bounds.top + row, pixel);
                }
            }
        }
    }

    unsafe fn text(
        &self,
        canvas: &mut Canvas,
        position: (f32, f32),
        font: (f32, i32),
        color: u32,
        value: &'static str,
        center: bool,
    ) {
        let (x, y) = position;
        let (size, weight) = font;
        let height = self.px(size * TEXT_SCALE as f32);
        let mut cache = self.text_cache.borrow_mut();
        let mask = cache
            .entry((value, height, weight))
            .or_insert_with(|| TextMask::render(&self.face, value, height, weight));
        let mut left = self.px(x);
        if center {
            left = (left - mask.width / 2).clamp(
                self.px(24.0),
                (self.px(332.0) - mask.width).max(self.px(24.0)),
            );
        }
        let top = self.px(y);
        for (i, &alpha) in mask.coverage.iter().enumerate() {
            if alpha == 0 {
                continue;
            }
            let col = left + i as i32 % mask.width;
            let row = top + i as i32 / mask.width;
            let pixel = (alpha as u32) << 24 | blend(0, color, alpha as f32 / 255.0);
            canvas.pixel(canvas.bounds.left + col, canvas.bounds.top + row, pixel);
        }
    }

    fn disc(&self, canvas: &mut Canvas, x: f32, y: f32, radius: f32, color: u32, border: f32) {
        let radius = radius * self.scale;
        let inner = radius - border * self.scale;
        let (cx, cy) = (x * self.scale, y * self.scale);
        let extent = (radius + 0.5).ceil() as i32;
        let (ix, iy) = (cx.round() as i32, cy.round() as i32);
        for row in iy - extent..iy + extent {
            for col in ix - extent..ix + extent {
                let distance = (col as f32 + 0.5 - cx).hypot(row as f32 + 0.5 - cy);
                let coverage = (radius + 0.5 - distance).clamp(0.0, 1.0);
                if coverage == 0.0 {
                    continue;
                }
                let fill = if border > 0.0 {
                    blend(color, 0xffffff, (inner + 0.5 - distance).clamp(0.0, 1.0))
                } else {
                    color
                };
                let pixel = ((coverage * 255.0).round() as u32) << 24 | blend(0, fill, coverage);
                canvas.pixel(canvas.bounds.left + col, canvas.bounds.top + row, pixel);
            }
        }
    }

    unsafe fn slider(&self, canvas: &mut Canvas, index: usize, value: u32, now: Instant) {
        let p = self.palette(now);
        let (control, track, heading) = if index == 0 {
            (Control::Snow, 115.0, "Интенсивность снегопада")
        } else {
            (Control::Melt, 344.0, "Скорость таяния")
        };
        let hover = self.hover[control as usize].value(now);
        let x = self.thumbs[index].value(now).round();
        self.text(
            canvas,
            (24.0, if index == 0 { 71.0 } else { 310.0 }),
            (15.0, 500),
            blend(p.text, p.label, hover),
            heading,
            false,
        );

        self.rect(
            canvas,
            (26.0, track - 3.0),
            (304.0, 6.0),
            3.0,
            blend(p.track, 0x4685bf, hover * 0.4),
        );
        self.rect(
            canvas,
            (26.0, track - 3.0),
            (x - 23.0, 6.0),
            3.0,
            blend(p.accent, 0x23c2ff, hover * 0.45),
        );
        let radius = 10.0 + hover * 2.0;
        self.disc(
            canvas,
            x,
            track,
            radius,
            blend(p.accent, 0x70d8ff, hover * 0.55),
            4.0,
        );
        let current = label(index, value);
        let mut color = blend(
            p.label,
            if self.target == LIGHT {
                0x0076A8
            } else {
                0x77E7FF
            },
            hover,
        );
        let mut shown = current;
        if let Some(fade) = self.labels[index] {
            let t = (now.duration_since(fade.start).as_secs_f32() / 0.16).min(1.0);
            if t < 0.5 {
                shown = fade.previous;
            }
            let a = (2.0 * t - 1.0).abs();
            color = blend(p.background, color, a * a * (3.0 - 2.0 * a));
        }
        self.text(canvas, (x, track + 15.0), (14.0, 600), color, shown, true);
    }

    unsafe fn switch(&self, canvas: &mut Canvas, index: usize, now: Instant) {
        let p = self.palette(now);
        let (control, y, title) = [
            (Control::Behind, 176.0, "Снежинки за окнами"),
            (Control::Wind, 396.0, "Лёгкий ветер"),
            (Control::Fullscreen, 440.0, "Пауза на полном экране"),
            (Control::Autostart, 484.0, "Запускать вместе с Windows"),
            (Control::Dynamic, 528.0, "Переменная интенсивность"),
        ][index];
        let hover = self.hover[control as usize].value(now);
        self.text(
            canvas,
            (24.0, y + 2.0),
            (15.0, 500),
            blend(p.text, p.label, hover),
            title,
            false,
        );

        let position = self.switches[index].value(now);
        let inactive = blend(p.inactive, 0x4685bf, hover * 0.4);
        let active = blend(p.accent, 0x23c2ff, hover * 0.45);
        self.rect(
            canvas,
            (288.0, y),
            (44.0, 24.0),
            12.0,
            blend(inactive, active, position),
        );
        let radius = 9.0 + 1.5 * hover;
        self.disc(
            canvas,
            300.0 + 20.0 * position,
            y + 12.0,
            radius,
            blend(0xffffff, 0xa4e5ff, hover),
            0.0,
        );
    }

    unsafe fn action(&self, canvas: &mut Canvas, item: Control, now: Instant) {
        let p = self.palette(now);
        let level = self.hover[item as usize].value(now);
        let light = self.target == LIGHT;
        let (center, base, fg, active, text) = if item == Control::Pause {
            (
                98.0,
                p.accent,
                if light { 0xffffff } else { 0x101d30 },
                if light { 0xd5f5ff } else { 0x003f61 },
                if self.paused {
                    "Продолжить"
                } else {
                    "Пауза"
                },
            )
        } else {
            (258.0, p.line, p.text, p.label, "Очистить снег")
        };
        let fill = if level < 0.0 {
            blend(base, 0x0a203d, -level * 0.24)
        } else {
            blend(
                base,
                if light && item == Control::Clear {
                    0xa1c4f0
                } else {
                    0xffffff
                },
                level * 0.16,
            )
        };
        let w = 74.0 + level * 2.5;
        let h = 19.0 + level * 1.5;
        self.rect(
            canvas,
            (center - w, 235.0 - h),
            (w * 2.0, h * 2.0),
            7.0,
            fill,
        );
        self.text(
            canvas,
            (center, 225.0),
            (14.0, 600),
            blend(fg, active, level.max(0.0)),
            text,
            true,
        );
    }

    pub(super) fn garland(&self, canvas: &mut Canvas, now: Instant, palette: Palette) {
        let dark = (LIGHT.background as f32 - palette.background as f32)
            / (LIGHT.background as f32 - DARK.background as f32);
        let wire = blend(0x506553, 0x829788, dark);
        let sag = |x: f32| {
            let t = 2.0 * x / WIDTH as f32 - 1.0;
            HEADER as f32 + 2.0 + 5.0 * (1.0 - t * t)
        };
        let scale = self.scale;
        let width = canvas.bounds.width() as usize;
        let pixels = unsafe {
            std::slice::from_raw_parts_mut(canvas.pixels, width * canvas.bounds.height() as usize)
        };
        pixels[width * self.px(HEADER as f32) as usize..width * self.px(71.0) as usize]
            .fill(0xff000000 | palette.background);
        for col in 0..canvas.bounds.width() {
            let y = sag((col as f32 + 0.5) / scale) * scale;
            for row in (y - scale).floor() as i32..=(y + scale).ceil() as i32 {
                let coverage = (0.5 + 0.48 * scale - (row as f32 + 0.5 - y).abs()).clamp(0.0, 1.0);
                canvas.pixel(
                    col,
                    row,
                    0xff000000 | blend(palette.background, wire, coverage),
                );
            }
        }
        let time = now
            .saturating_duration_since(self.lights_start)
            .as_secs_f32();
        let colors = [0xe54b39, 0xffae32, 0x32aa79, 0xffca52];
        for i in 0..13 {
            let x = 16.0 + i as f32 * 27.0;
            let y = sag(x);
            let color = colors[i % colors.len()];
            let pulse = (0.5 + 0.5 * (time * 3.0 - i as f32 * 0.9).cos()).powi(3);
            let glow = dark * (0.16 + pulse * 0.55);
            let bulb = blend(color, 0xfff6c0, 0.12 + pulse * 0.72);
            for row in self.px(y - 5.0)..self.px(y + 15.0) {
                for col in self.px(x - 10.0)..self.px(x + 10.0) {
                    let dx = (col as f32 + 0.5) / scale - x;
                    let dy = (row as f32 + 0.5) / scale - y - 6.0;
                    let halo = (1.0 - (dx * dx + dy * dy) / 100.0).max(0.0).powi(2);
                    let radius = (dx * dx + 0.55 * dy * dy).sqrt();
                    let glass = ((2.9 - radius) * scale + 0.5).clamp(0.0, 1.0);
                    let light = blend(color, bulb, (2.9 - radius).clamp(0.0, 1.0));
                    let pixel = &mut pixels[row as usize * width + col as usize];
                    let lit = blend(*pixel, color, glow * halo);
                    *pixel = 0xff000000 | blend(lit, light, glass);
                }
            }
            self.rect(canvas, (x - 1.8, y), (3.6, 2.8), 0.6, wire);
            self.rect(canvas, (x - 1.5, y + 4.0), (1.1, 2.0), 0.55, 0xfff9e9);
        }
    }

    pub(super) unsafe fn draw(&self, canvas: &mut Canvas, now: Instant) {
        let p = self.palette(now);
        let settings = self.settings;
        let count = (canvas.bounds.width() * canvas.bounds.height()) as usize;
        std::slice::from_raw_parts_mut(canvas.pixels, count).fill(0xff000000 | p.background);

        let height = canvas.bounds.height() as f32 / self.scale;
        self.garland(canvas, now, p);
        self.slider(canvas, 0, settings.intensity, now);
        self.rect(canvas, (24.0, 162.0), (308.0, 1.0), 0.5, p.line);
        self.switch(canvas, 0, now);
        self.action(canvas, Control::Pause, now);
        self.action(canvas, Control::Clear, now);
        let hover = self.hover[Control::More as usize].value(now);
        let more_color = blend(p.label, p.text, hover * 0.62);
        if hover > 0.0 {
            self.rect(
                canvas,
                (16.0, 258.0),
                (324.0, 38.0),
                7.0,
                blend(p.background, p.accent, hover * 0.12),
            );
        }
        self.text(
            canvas,
            (24.0, 266.0),
            (14.0, 600),
            more_color,
            "Дополнительно",
            false,
        );

        let half = (FULL_HEIGHT as f32 - height) * 6.0 / (FULL_HEIGHT - HEIGHT) as f32;
        self.rect(canvas, (310.0, 276.0), (14.0, 2.0), 1.0, more_color);
        if half > 0.0 {
            self.rect(
                canvas,
                (316.0, 277.0 - half),
                (2.0, 2.0 * half),
                1.0,
                more_color,
            );
        }
        if height > HEIGHT as f32 {
            self.rect(canvas, (24.0, 297.0), (308.0, 1.0), 0.5, p.line);
            self.slider(canvas, 1, settings.melt_speed, now);
            for index in 1..self.switches.len() {
                self.switch(canvas, index, now);
            }
            self.rect(canvas, (24.0, 567.0), (308.0, 1.0), 0.5, p.line);
            self.text(
                canvas,
                (178.0, 579.0),
                (13.0, 400),
                blend(p.text, p.background, 0.32),
                concat!("Версия ", env!("CARGO_PKG_VERSION")),
                true,
            );
        }
    }
}

use super::*;
impl Canvas {
    fn shadow_on_snow(&mut self, x: i32, first: i32, contour: &[(f32, f32)]) {
        const RADIUS: i32 = SHADOW_RADIUS;
        let center = x - first;
        let left = (center - RADIUS).max(0) as usize;
        let right = (center + RADIUS + 1).min(contour.len() as i32) as usize;
        let mut top = f32::INFINITY;
        let mut bottom = f32::NEG_INFINITY;
        for &(a, b) in &contour[left..right] {
            if b > a {
                top = top.min(a);
                bottom = bottom.max(b);
            }
        }
        let start = (top.floor() as i32)
            .saturating_sub(RADIUS)
            .max(self.bounds.top);
        let end = (bottom.ceil() as i32)
            .saturating_add(RADIUS)
            .min(self.bounds.bottom);
        for y in start..end {
            let offset = (y - self.bounds.top) * self.bounds.width() + x - self.bounds.left;
            let background = unsafe { *self.pixels.add(offset as usize) };
            let alpha = background >> 24;
            if alpha == 0 {
                continue;
            }
            // Use the nearest part of the silhouette, including the rounded ends.
            let mut shade = 0.0f32;
            let py = y as f32 + 0.5;
            for (i, &(a, b)) in contour[left..right].iter().enumerate() {
                if b <= a {
                    continue;
                }
                let dx = (left + i) as f32 - center as f32;
                let dy = py - py.clamp(a, b);
                let distance_squared = dx * dx + dy * dy;
                if distance_squared >= (RADIUS * RADIUS) as f32 {
                    continue;
                }
                let fade = 1.0 - distance_squared.sqrt() / RADIUS as f32;
                let strength = ((b - a) / 6.0).min(1.0);
                shade = shade.max(strength * fade * fade * 0.27);
            }
            if shade == 0.0 {
                continue;
            }
            let tint = |shift: u32, target: f32| {
                let value = ((background >> shift) & 255) as f32;
                (value + (target * alpha as f32 / 255.0 - value) * shade).round() as u32
            };
            let color =
                (alpha << 24) | (tint(16, 65.0) << 16) | (tint(8, 95.0) << 8) | tint(0, 140.0);
            unsafe {
                *self.pixels.add(offset as usize) = color;
            }
        }
    }
    fn sparkle(&mut self, scene: &Scene, index: usize, x: i32, top: f32, brightness: f32) {
        let y = top + 0.5;
        if !scene.visible(x, y as i32) || !scene.exposed(index, x, y as i32) {
            return;
        }
        let radius = 2.0 + 3.5 * brightness;
        for row in y.floor() as i32 - 6..=y.ceil() as i32 + 6 {
            for col in x - 6..=x + 6 {
                if !scene.visible(col, row) || !scene.exposed(index, col, row) {
                    continue;
                }
                let dx = (col - x).abs() as f32;
                let dy = (row as f32 + 0.5 - y).abs();
                let halo = (1.0 - dx.hypot(dy) / 6.0).max(0.0).powi(2);
                let ray = (1.0 - (dx.max(dy) / radius + dx.min(dy) * 0.65)).max(0.0);
                let alpha = brightness * (0.42 * halo + 0.58 * ray);
                if alpha > 0.0 {
                    let a = (alpha * 255.0).round() as u32;
                    let red = (a as f32 * (0.48 + 0.52 * (ray * 2.0).min(1.0))) as u32;
                    self.pixel(
                        col,
                        row,
                        (a << 24) | (red << 16) | (((a + red) / 2) << 8) | a,
                    );
                }
            }
        }
    }
    fn column(&mut self, s: &Scene, index: usize, x: i32, top: f32, bottom: f32) {
        if bottom <= top {
            return;
        }
        let height = bottom - top;
        for y in (top.floor() as i32).max(self.bounds.top)
            ..(bottom.ceil() as i32).min(self.bounds.bottom)
        {
            if !s.visible(x, y) || !s.exposed(index, x, y) {
                continue;
            }
            let coverage = (bottom.min(y as f32 + 1.0) - top.max(y as f32)).clamp(0.0, 1.0);
            let depth = y as f32 + 0.5 - top;
            let shade = (depth / height).clamp(0.0, 1.0).powi(3);
            self.pixel(x, y, snow_color(coverage, shade));
        }
    }
}
// Layered windows use premultiplied BGRA.
fn snow_color(coverage: f32, shade: f32) -> u32 {
    let channel = |value: f32| (coverage * value).round() as u32;
    (channel(255.0) << 24)
        | (channel(255.0 - 91.0 * shade) << 16)
        | (channel(255.0 - 59.0 * shade) << 8)
        | channel(255.0 - 29.0 * shade)
}

// Cubic B-spline through neighboring snow columns.
fn profile(offset: i32, sample: impl Fn(i32) -> f32) -> f32 {
    let i = offset.div_euclid(STEP);
    let t = (offset.rem_euclid(STEP) as f32 + 0.5) / STEP as f32;
    let u = 1.0 - t;
    (sample(i - 1) * u.powi(3)
        + sample(i) * (4.0 - 6.0 * t * t + 3.0 * t.powi(3))
        + sample(i + 1) * (4.0 - 6.0 * u * u + 3.0 * u.powi(3))
        + sample(i + 2) * t.powi(3))
        / 6.0
}

pub(super) struct Drift {
    pub(super) rect: Rect,
    pub(super) heights: Vec<f32>,
    pub(super) vx: f32,
    pub(super) vy: f32,
}

impl Drift {
    pub(super) fn height(&self, offset: i32) -> f32 {
        profile(offset, |i| {
            self.heights.get(i as usize).copied().unwrap_or(0.0)
        })
    }

    pub(super) fn cap(&self, offset: i32, distance: f32, snow: f32) -> (f32, f32) {
        let base = self.rect.top as f32 + 2.0;
        let height = self.height(offset);
        // Keep the scallops fixed in window coordinates as the snow settles.
        let x = offset as f32;
        let ripple =
            2.4 + 1.4 * (x * 0.061).sin() + 0.9 * (x * 0.137 + 1.2).sin() + 0.5 * (x * 0.24).cos();
        let lip = ripple * (height / 15.0).clamp(0.0, 1.0);
        let radius = (snow * 0.65).min(22.0);
        if radius < 0.5 || distance >= radius {
            return (base - height, base + lip);
        }
        // The outer half of the cap is an ellipse extending past the frame.
        let t = distance / radius;
        let reach = (1.0 - t.min(0.0).powi(2)).max(0.0).sqrt();
        let blend = 1.0 - t.clamp(0.0, 1.0);
        let thickness = height + (snow - height) * blend;
        let underside = base + radius * 0.4 * blend * blend;
        let center = underside - thickness * 0.5;
        let half = thickness * 0.5 * reach;
        (center - half, center + half + lip * (1.0 - blend))
    }
}
impl Chunk {
    pub(super) fn depth(&self) -> f32 {
        ((self.size - 1.5) / 4.0).clamp(0.0, 1.0)
    }

    pub(super) fn appearance(&self) -> (f32, f32) {
        if self.source.is_some() {
            return ((self.size.sqrt() * 0.85).clamp(1., 12.), 1.0);
        }
        let depth = self.depth();
        (0.75 + 2.1 * depth.powi(2), 0.52 + 0.48 * depth)
    }
}

pub(super) fn flake_speed(size: f32, variation: f32) -> f32 {
    55.0 + (size - 1.5) * 29.0 + variation * 16.0
}

pub(super) struct Shape {
    pub(super) rotation: (f32, f32),
    pub(super) angle: f32,
    pub(super) spin: f32,
    stretch: f32,
    lobe: f32,
    tilt: f32,
}

impl Shape {
    pub(super) fn new(seed: &mut u32, direction: f32) -> Self {
        let angle = Snow::random(seed) * std::f32::consts::TAU;
        Self {
            rotation: angle.sin_cos(),
            angle,
            spin: direction * (2.0 + 6.0 * Snow::random(seed)),
            stretch: 0.48 + Snow::random(seed) * 0.44,
            lobe: 0.22 + Snow::random(seed) * 0.32,
            tilt: Snow::random(seed) - 0.5,
        }
    }

    fn distance(&self, dx: f32, dy: f32, radius: f32) -> f32 {
        let (sin, cos) = self.rotation;
        let x = (dx * cos + dy * sin) / radius;
        let y = (dy * cos - dx * sin) / radius;
        let body = (x + 0.16).hypot(y / self.stretch) - 0.84;
        let bump = (x - 0.62).hypot(y - self.tilt) - self.lobe;
        let ridge = (x + 0.37).hypot(y + self.stretch * 0.65) - 0.36;
        // Blend the overlapping pieces without a sharp seam.
        let join = |a: f32, b: f32| {
            let overlap = (0.24 - (a - b).abs()).max(0.0);
            a.min(b) - overlap * overlap / 0.96
        };
        join(join(body, bump), ridge) * radius
    }
}

const SHADOW_RADIUS: i32 = 13;
impl Snow {
    // Each stretch of snow has its own clock. Drawing never advances the snowfall RNG.
    pub(super) fn sparkles(
        &self,
        c: &mut Canvas,
        s: &Scene,
        index: usize,
        id: u32,
        r: Rect,
        surface: impl Fn(i32) -> (f32, f32),
    ) {
        let sections = (r.width() + 699) / 700;
        for section in 0..sections {
            let mut seed = id.wrapping_add(section as u32).wrapping_mul(0x9e3779b9);
            let clock = self.time + Self::random(&mut seed) * 3.0;
            let period = 1.8 + Self::random(&mut seed) * 1.8;
            let age = clock % period;
            if age >= 1.0 {
                continue;
            }
            seed ^= (clock / period) as u32;
            let left = r.width() * section / sections;
            let right = r.width() * (section + 1) / sections;
            let x = r.left + left + (Self::random(&mut seed) * (right - left) as f32) as i32;
            let (top, bottom) = surface(x);
            if bottom - top >= 4.0 {
                c.sparkle(s, index, x, top, (age * std::f32::consts::PI).sin().powi(2));
            }
        }
    }
    pub(crate) fn draw(&self, c: &mut Canvas, s: &Scene) {
        c.clear();
        let mut contour = Vec::new();
        for (index, &(h, r)) in s.windows.iter().enumerate().rev() {
            let d = &self.drifts[&h];
            let left = d.height(4);
            let right = d.height(r.width() - 5);
            let start = r.left - (left * 0.65).min(22.0).ceil() as i32;
            let end = r.right + (right * 0.65).min(22.0).ceil() as i32;
            contour.clear();
            for x in start..end {
                let offset = x - r.left;
                let (distance, snow) = if offset < r.width() / 2 {
                    (offset as f32 + 0.5, left)
                } else {
                    ((r.right - x) as f32 - 0.5, right)
                };
                contour.push(d.cap(offset, distance, snow));
            }
            if index + 1 < s.windows.len() {
                for x in (start - SHADOW_RADIUS).max(c.bounds.left)
                    ..(end + SHADOW_RADIUS).min(c.bounds.right)
                {
                    c.shadow_on_snow(x, start, &contour);
                }
            }
            for x in start.max(c.bounds.left)..end.min(c.bounds.right) {
                let (top, bottom) = contour[(x - start) as usize];
                c.column(s, index, x, top, bottom);
            }
            self.sparkles(c, s, index, h as u32, r, |x| contour[(x - start) as usize]);
        }
        for m in &s.screens {
            let surface = |x| {
                let height = profile(x, |i| self.floor.get(&i).copied().unwrap_or(0.0))
                    .min((m.bounds.bottom - m.work.bottom) as f32 + FLOOR_LIMIT);
                (
                    m.bounds.bottom as f32 - height.min(m.bounds.height() as f32),
                    m.bounds.bottom as f32,
                )
            };
            for x in m.bounds.left..m.bounds.right {
                let (top, bottom) = surface(x);
                c.column(s, s.windows.len(), x, top, bottom);
            }
            self.sparkles(
                c,
                s,
                s.windows.len(),
                m.bounds.left as u32,
                m.bounds,
                surface,
            );
        }
        for p in &self.falling {
            let (radius, opacity) = p.appearance();
            let extent = if p.shape.is_some() {
                (radius * 1.4).ceil()
            } else {
                radius.ceil()
            } as i32;
            for x in p.x.floor() as i32 - extent..=p.x.floor() as i32 + extent {
                for y in p.y.floor() as i32 - extent..=p.y.floor() as i32 + extent {
                    let dx = x as f32 + 0.5 - p.x;
                    let dy = y as f32 + 0.5 - p.y;
                    let distance = match &p.shape {
                        Some(shape) => shape.distance(dx, dy, radius),
                        None => dx.hypot(dy) - radius,
                    };
                    let coverage = (0.5 - distance).clamp(0.0, 1.0) * opacity;
                    if coverage > 0.0
                        && s.visible(x, y)
                        && (!self.behind_windows
                            || p.source.is_some()
                            || s.exposed(s.windows.len(), x, y))
                    {
                        let shade = (dy / radius + 0.12).clamp(0.0, 1.0).powi(2);
                        c.pixel(x, y, snow_color(coverage, shade));
                    }
                }
            }
        }
    }
}

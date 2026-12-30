use super::*;
#[cfg(test)]
use scene::Frame;
#[path = "visual.rs"]
mod visual;
use visual::*;

const STEP: i32 = 4;
const WINDOW_LIMIT: f32 = 48.;
const FLOOR_LIMIT: f32 = 72.;

struct Chunk {
    source: Option<Handle>,
    shape: Option<Shape>,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    size: f32,
    gust: (f32, f32),
    swirl: f32,
}

pub(crate) struct Snow {
    drifts: HashMap<Handle, Drift>,
    floor: HashMap<i32, f32>,
    falling: Vec<Chunk>,
    time: f32,
    seed: u32,
    spawn_credit: f32,
    variation: f32,
    pub dynamic: bool,
    pub melt_speed: u32,
    pub wind: bool,
    pub behind_windows: bool,
}
impl Default for Snow {
    fn default() -> Self {
        Self {
            drifts: HashMap::new(),
            floor: HashMap::new(),
            falling: Vec::new(),
            time: 0.,
            seed: 0,
            spawn_credit: 0.,
            variation: 0.,
            dynamic: false,
            melt_speed: 100,
            wind: false,
            behind_windows: false,
        }
    }
}

fn accumulate(height: &mut f32, amount: f32, hidden: f32, limit: f32) {
    let depth = (*height - hidden).max(0.);
    let space = (limit - depth).max(0.);
    let gain = amount * (space / 12.).min(1.) / (1. + depth / 12.);
    *height += gain.min(space);
}

fn melt(height: &mut f32, seconds: f32, rate: f32) {
    *height = (*height - seconds * (0.025 + rate * *height)).max(0.);
}

struct Release {
    mass: f32,
    moment: f32,
}
impl Release {
    fn take(&mut self, height: &mut f32, x: f32, fraction: f32) {
        let removed = *height * fraction;
        *height -= removed;
        self.mass += removed;
        self.moment += removed * x;
    }
    fn emit(
        self,
        handle: Handle,
        top: i32,
        speed: (f32, f32),
        sign: f32,
        seed: &mut u32,
        particles: &mut Vec<Chunk>,
    ) {
        if self.mass > 0. {
            particles.push(Chunk {
                source: Some(handle),
                shape: Some(Shape::new(seed, sign)),
                x: self.moment / self.mass,
                y: top as f32 - 2.,
                vx: speed.0,
                vy: speed.1,
                size: self.mass,
                gust: (0., 0.),
                swirl: 0.,
            });
        }
    }
}
impl Chunk {
    fn advance(&mut self, dt: f32, clock: f32, wind: f32) {
        let sideways = if let Some(shape) = &mut self.shape {
            self.vy += 1050. * dt;
            self.vx *= (-1.5 * dt).exp();
            shape.angle += shape.spin * dt;
            shape.rotation = shape.angle.sin_cos();
            0.
        } else {
            wind + (8. + 14. * self.depth()) * (clock * 2. + self.size).sin()
        };
        self.x += dt * (self.vx + self.gust.0 + sideways);
        self.y += dt * (self.vy + self.gust.1);
        let decay = (-dt * 5.).exp();
        if self.swirl != 0. {
            // Rotate the gust, leaving the ordinary fall and ambient wind intact.
            let (sin, cos) = (self.swirl * (1. - decay) / 5.).sin_cos();
            let (x, y) = self.gust;
            self.gust = (x * cos - y * sin, x * sin + y * cos);
            self.swirl *= decay;
            if self.swirl.abs() < 0.01 {
                self.swirl = 0.;
            }
        }
        self.gust.0 *= decay;
        self.gust.1 *= decay;
    }
}

impl Snow {
    fn random(seed: &mut u32) -> f32 {
        *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (*seed >> 8) as f32 / 16777216.
    }
    pub fn snowfall(&mut self, scene: &Scene, dt: f32, intensity: u32) {
        let target = if self.dynamic { 1.0 } else { 0.0 };
        self.variation += (target - self.variation).clamp(-dt, dt);
        let phase = self.time * std::f32::consts::TAU;
        let wave = 0.25 * (phase / 30.0).sin() + 0.10 * (phase / 12.0).sin();
        let rate = intensity as f32 * (1.0 + self.variation * wave);
        for screen in &scene.screens {
            let rect = screen.bounds;
            self.spawn_credit += dt * rect.width() as f32 * rate * 0.00045;
            let count = self.spawn_credit as usize;
            self.spawn_credit -= count as f32;
            for _ in 0..count {
                let x = rect.left as f32 + Self::random(&mut self.seed) * rect.width() as f32;
                let vx = 32. * Self::random(&mut self.seed) - 16.;
                let size = 1.5 + 4. * Self::random(&mut self.seed);
                let vy = flake_speed(size, Self::random(&mut self.seed));
                self.falling.push(Chunk {
                    source: None,
                    shape: None,
                    x,
                    y: rect.top as f32 - 1.,
                    vx,
                    vy,
                    size,
                    gust: (0., 0.),
                    swirl: 0.,
                });
            }
        }
    }

    fn scatter(&mut self, a: &Point, b: &Point, dt: f32) {
        let dx = (b.x - a.x) as f32;
        let dy = (b.y - a.y) as f32;
        let length = dx.hypot(dy);
        if length == 0. || dt <= 0. {
            return;
        }
        let speed = (length / dt / 800.).min(1.);
        let impulse = 1. - (-length / 22.).exp();
        let push = 360. * speed * impulse;
        for flake in &mut self.falling {
            if flake.source.is_some() {
                continue;
            }
            let px = flake.x - a.x as f32;
            let py = flake.y - a.y as f32;
            let t = ((px * dx + py * dy) / (length * length)).clamp(0., 1.);
            let (rx, ry) = (px - dx * t, py - dy * t);
            let distance = rx.hypot(ry);
            if distance >= 46. {
                continue;
            }
            let influence = (1. - distance / 46.).powi(2);
            let force = push * influence;
            let (nx, ny) = if distance < 0.5 {
                let side = if flake.size < 3.5 { -1. } else { 1. };
                (-side * dy / length, side * dx / length)
            } else {
                (rx / distance, ry / distance)
            };
            flake.gust.0 = (flake.gust.0 + nx * force).clamp(-420., 420.);
            flake.gust.1 = (flake.gust.1 + ny * force).clamp(-300., 300.);
            let side = (nx * dy - ny * dx).signum();
            flake.swirl = (flake.swirl + side * 18. * speed * impulse * influence).clamp(-16., 16.);
        }
    }

    pub fn sweep(&mut self, scene: &Scene, a: &Point, b: &Point, dt: f32) {
        if dt <= 0. || (a.x == b.x && a.y == b.y) {
            return;
        }
        self.scatter(a, b, dt);
        let dx = (b.x - a.x) as f32;
        let dy = (b.y - a.y) as f32;
        for (index, &(id, r)) in scene.windows.iter().enumerate() {
            let Some(drift) = self.drifts.get_mut(&id) else {
                continue;
            };
            if a.y.min(b.y) > r.top + 6 || a.y.max(b.y) < r.top - WINDOW_LIMIT as i32 - 4 {
                continue;
            }
            let reach = 20 + WINDOW_LIMIT as i32;
            let first = ((a.x.min(b.x) - r.left - reach).max(0) / STEP) as usize;
            let last = (((a.x.max(b.x) - r.left + reach).max(0) / STEP + 1) as usize)
                .min(drift.heights.len());
            if first >= last {
                continue;
            }
            let original = drift.heights[first..last].to_vec();
            let mut touched = first;
            for (i, height) in drift.heights.iter_mut().enumerate().take(last).skip(first) {
                let x = r.left + i as i32 * STEP + STEP / 2;
                if *height == 0. || !scene.exposed(index, x, r.top - 1) {
                    continue;
                }
                let top = r.top as f32 - *height - 2.;
                let bottom = r.top as f32 + 6.;
                let (start, end) = if dy == 0. {
                    if !(top..=bottom).contains(&(a.y as f32)) {
                        continue;
                    }
                    (0., 1.)
                } else {
                    let t = (top - a.y as f32) / dy;
                    let u = (bottom - a.y as f32) / dy;
                    (t.min(u).max(0.), t.max(u).min(1.))
                };
                if start > end {
                    continue;
                }
                let near = a.x as f32 + dx * start;
                let far = a.x as f32 + dx * end;
                let distance = (x as f32 - (x as f32).clamp(near.min(far), near.max(far))).abs();
                let edge = ((distance - 7.) / 12.).clamp(0., 1.);
                if edge < 1. {
                    *height *= edge * edge * (3. - 2. * edge);
                    touched = i + 1;
                }
            }
            if touched == first {
                continue;
            }
            // Trim steep ridges from both sides without filling the cleared path.
            let stroke = &mut drift.heights[first..last];
            let exposed = |i: usize| {
                let x = r.left + (first + i) as i32 * STEP + STEP / 2;
                scene.exposed(index, x, r.top - 1)
            };
            for reverse in [false, true] {
                let mut limit = WINDOW_LIMIT;
                for n in 0..stroke.len() {
                    let i = if reverse { stroke.len() - 1 - n } else { n };
                    if limit < WINDOW_LIMIT && !exposed(i) {
                        limit = WINDOW_LIMIT;
                        continue;
                    }
                    stroke[i] = stroke[i].min(limit);
                    limit = if stroke[i] < original[i] {
                        stroke[i] + STEP as f32
                    } else {
                        WINDOW_LIMIT
                    };
                }
            }
            for (group, begin) in (0..stroke.len()).step_by(5).enumerate() {
                let mut release = Release {
                    mass: 0.,
                    moment: 0.,
                };
                for i in begin..(begin + 5).min(stroke.len()) {
                    let removed = original[i] - stroke[i];
                    let x = r.left + (first + i) as i32 * STEP + STEP / 2;
                    release.mass += removed;
                    release.moment += removed * x as f32;
                }
                let sign = if group % 2 == 0 { 1. } else { -1. };
                let speed = (
                    (dx / dt * 0.25).clamp(-360., 360.) + sign * 35.,
                    (dy / dt * 0.2).clamp(-150., 180.),
                );
                release.emit(id, r.top, speed, sign, &mut self.seed, &mut self.falling);
            }
        }
    }

    fn track(&mut self, scene: &Scene, dt: f32) {
        self.drifts
            .retain(|id, _| scene.windows.iter().any(|(h, _)| h == id));
        for (index, &(id, rect)) in scene.windows.iter().enumerate() {
            let cells = ((rect.width() + STEP - 1) / STEP) as usize;
            let drift = self.drifts.entry(id).or_insert_with(|| Drift {
                rect,
                heights: vec![0.; cells],
                vx: 0.,
                vy: 0.,
            });
            drift.heights.resize(cells, 0.);
            let old = drift.rect;
            drift.rect = rect;
            let dx = rect.left - old.left;
            let dy = rect.top - old.top;
            let velocity = if dt > 0. {
                (dx as f32 / dt, dy as f32 / dt)
            } else {
                (0., 0.)
            };
            let change = (velocity.0 - drift.vx).hypot(velocity.1 - drift.vy);
            (drift.vx, drift.vy) = velocity;
            if dt == 0. {
                continue;
            }
            for depth in &mut drift.heights {
                melt(depth, dt * self.melt_speed as f32 / 100., 0.002);
            }
            if dx.abs() + dy.abs() < 10
                || change <= 650.
                || old.width() != rect.width()
                || old.height() != rect.height()
            {
                continue;
            }
            let fraction = (change / 3000.).clamp(0.25, 0.85);
            let mut begin = 0;
            let mut sign = 1.;
            while begin < cells {
                let end = (begin + 5 + (Self::random(&mut self.seed) * 10.) as usize).min(cells);
                let mut release = Release {
                    mass: 0.,
                    moment: 0.,
                };
                for (i, height) in drift.heights.iter_mut().enumerate().take(end).skip(begin) {
                    let x = rect.left + i as i32 * STEP;
                    if *height > 2. && scene.exposed(index, x, rect.top - 1) {
                        release.take(height, (old.left + i as i32 * STEP) as f32, fraction);
                    }
                }
                if release.mass > 0. {
                    let speed = (
                        velocity.0.clamp(-1500., 1500.) * 0.28 + 90. * Self::random(&mut self.seed)
                            - 45.,
                        velocity.1.clamp(-900., 900.) * 0.25 - 140. * Self::random(&mut self.seed),
                    );
                    release.emit(id, old.top, speed, sign, &mut self.seed, &mut self.falling);
                    sign = -sign;
                }
                begin = end;
            }
        }
    }

    pub fn update(&mut self, scene: &Scene, dt: f32) {
        self.track(scene, dt);
        if dt <= 0. {
            return;
        }
        self.time += dt;
        let melt_time = dt * self.melt_speed as f32 / 100.;
        self.floor.retain(|_, depth| {
            melt(depth, melt_time, 0.007);
            *depth > 0.
        });
        let wind = if self.wind {
            48. * (self.time * 0.32).sin() * (self.time * 0.21).sin().powi(2)
        } else {
            0.
        };
        let bottom = scene
            .screens
            .iter()
            .map(|m| m.bounds.bottom)
            .max()
            .unwrap_or(0);
        self.falling.retain_mut(|particle| {
            let previous = particle.y;
            particle.advance(dt, self.time, wind);
            let x = particle.x.floor() as i32;
            let mut landing = None;
            for (index, &(id, r)) in scene.windows.iter().enumerate() {
                if particle.source == Some(id)
                    || x < r.left
                    || x >= r.right
                    || previous >= r.top as f32
                    || !scene.visible(x, r.top - 1)
                    || !scene.exposed(index, x, r.top - 1)
                {
                    continue;
                }
                let cell = (x - r.left) / STEP;
                let top = r.top as f32 - self.drifts[&id].heights[cell as usize];
                if particle.y >= top && landing.is_none_or(|(y, _, _)| top < y) {
                    landing = Some((top, id, cell));
                }
            }
            if let Some((_, id, cell)) = landing {
                let drift = self.drifts.get_mut(&id).unwrap();
                for k in -4i32..=4 {
                    if let Some(depth) = drift.heights.get_mut((cell + k) as usize) {
                        accumulate(
                            depth,
                            particle.size * (5 - k.abs()) as f32 / 25.,
                            0.,
                            WINDOW_LIMIT,
                        );
                    }
                }
                return false;
            }
            for monitor in &scene.screens {
                let r = monitor.bounds;
                if x < r.left
                    || x >= r.right
                    || previous >= r.bottom as f32
                    || particle.y < r.bottom as f32
                {
                    continue;
                }
                let hidden = (r.bottom - monitor.work.bottom) as f32;
                for k in -5i32..=5 {
                    let cell = x.div_euclid(STEP) + k;
                    accumulate(
                        self.floor.entry(cell).or_default(),
                        particle.size * (6 - k.abs()) as f32 / 36.,
                        hidden,
                        FLOOR_LIMIT,
                    );
                }
                return false;
            }
            particle.y < bottom as f32
        });
    }
}

#[cfg(test)]
#[path = "snow_tests.rs"]
mod tests;

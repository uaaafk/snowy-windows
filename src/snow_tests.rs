use super::*;
#[test]
fn dynamic_snow_changes_density_and_returns_to_slider_rate() {
    let bounds = Rect {
        right: 1000,
        bottom: 800,
        ..Rect::default()
    };
    let scene = Scene {
        screens: vec![Monitor {
            size: 40,
            bounds,
            work: bounds,
            flags: 1,
        }],
        ..Scene::default()
    };
    let mut snow = Snow {
        dynamic: true,
        ..Snow::default()
    };
    for (time, expected) in [(7.5, 1), (22.5, -1)] {
        snow.time = time;
        snow.falling.clear();
        snow.snowfall(&scene, 1.0, 100);
        assert_eq!((snow.falling.len() as i32 - 45).signum(), expected);
    }
    snow.dynamic = false;
    snow.falling.clear();
    snow.snowfall(&scene, 1.0, 100);
    assert_eq!(snow.falling.len(), 45);
}
#[test]
fn sparkle_follows_snow_and_fades_when_covered_or_removed() {
    let bounds = Rect {
        left: 0,
        top: 0,
        right: 200,
        bottom: 120,
    };
    let mut scene = Scene {
        windows: vec![],
        bars: vec![],
        screens: vec![Monitor {
            size: 40,
            bounds,
            work: bounds,
            flags: 1,
        }],
    };
    let mut canvas = Canvas::with_bounds(bounds).unwrap();
    let mut snow = Snow::default();
    let mut sample = |snow: &Snow, scene: &Scene, rect: Rect, depth: f32| {
        canvas.clear();
        snow.sparkles(&mut canvas, scene, scene.windows.len(), 1, rect, |_| {
            (rect.top as f32 - depth, rect.top as f32)
        });
        let pixels = unsafe { std::slice::from_raw_parts(canvas.pixels, 200 * 120) };
        pixels
            .iter()
            .enumerate()
            .max_by_key(|(_, p)| **p >> 24)
            .map(|(i, p)| (i, *p >> 24))
            .unwrap()
    };
    let rect = Rect {
        top: 50,
        right: 100,
        ..bounds
    };
    let peak = (0..400)
        .find_map(|step| {
            snow.time = step as f32 / 100.0;
            let hit = sample(&snow, &scene, rect, 12.0);
            (hit.1 > 245).then_some(hit)
        })
        .unwrap();
    let moved = Rect {
        left: 20,
        right: 120,
        top: 60,
        ..rect
    };
    assert_eq!(sample(&snow, &scene, moved, 12.0), (peak.0 + 2020, peak.1));
    assert_eq!(sample(&snow, &scene, rect, 0.0).1, 0);
    scene.windows.push((2, bounds));
    assert_eq!(sample(&snow, &scene, rect, 12.0).1, 0);
    scene.windows.clear();
    snow.time += 0.25;
    assert!(sample(&snow, &scene, rect, 12.0).1 < peak.1);
    snow.time += 0.5;
    assert_eq!(sample(&snow, &scene, rect, 12.0).1, 0);
}
#[test]
fn follows_vertical_drag_with_invisible_border() {
    let outer = Rect {
        left: 10,
        top: 60,
        right: 510,
        bottom: 400,
    };
    let frame = Frame {
        outer,
        visible: Rect { top: 68, ..outer },
        changed: Instant::now(),
    };
    for dy in [-45, 45] {
        let moved = Rect {
            top: outer.top + dy,
            bottom: outer.bottom + dy,
            ..outer
        };
        assert_eq!(frame.follow(moved).top, moved.top + 8);
    }
    let resized = Rect {
        top: 30,
        right: 650,
        bottom: 510,
        ..outer
    };
    let visible = frame.follow(resized);
    assert_eq!(visible.top, 38);
    assert_eq!(visible.right, 650);
    assert_eq!(visible.bottom, 510);
}
#[test]
fn accumulation_slows_with_visible_height() {
    for hidden in [0.0, 50.0] {
        let mut thin = hidden;
        let mut medium = hidden + 12.0;
        let mut thick = hidden + 36.0;
        accumulate(&mut thin, 4.0, hidden, WINDOW_LIMIT);
        accumulate(&mut medium, 4.0, hidden, WINDOW_LIMIT);
        accumulate(&mut thick, 4.0, hidden, WINDOW_LIMIT);
        assert_eq!(thin - hidden, 4.0);
        assert_eq!(medium - hidden, 14.0);
        assert_eq!(thick - hidden, 37.0);
    }
}

#[test]
fn piles_stay_bounded_after_repeated_snowfall_and_large_clumps() {
    for (hidden, limit) in [(0.0, WINDOW_LIMIT), (50.0, FLOOR_LIMIT)] {
        let mut height = 0.0;
        for _ in 0..1000 {
            accumulate(&mut height, 4.0, hidden, limit);
            assert!(height <= hidden + limit);
        }
        assert!(height > hidden + limit - 0.01);
        accumulate(&mut height, 1000.0, hidden, limit);
        assert_eq!(height, hidden + limit);
    }
}

#[test]
fn snow_melts_faster_on_the_floor() {
    let mut window = 20.0;
    let mut floor = 20.0;
    let mut slower_frames = 20.0;
    for _ in 0..500 {
        melt(&mut window, 0.02, 0.002);
        melt(&mut floor, 0.02, 0.007);
    }
    for _ in 0..200 {
        melt(&mut slower_frames, 0.05, 0.007);
    }
    assert!(floor < window && window < 20.0);
    assert!((floor - slower_frames).abs() < 0.001);
    let mut trace = 0.001;
    melt(&mut trace, 0.05, 0.002);
    assert_eq!(trace, 0.0);
}

#[test]
fn cursor_sweep_splits_flakes_on_both_sides() {
    let mut snow = Snow::default();
    for x in [90.0, 110.0, 200.0] {
        snow.falling.push(Chunk {
            x,
            y: 100.0,
            vx: 0.0,
            vy: 100.0,
            size: 2.0,
            source: None,
            shape: None,
            gust: (0.0, 0.0),
            swirl: 0.,
        });
    }
    let start = Point { x: 100, y: 0 };
    let end = Point { x: 100, y: 200 };
    snow.scatter(&start, &start, 0.02);
    assert!(snow.falling.iter().all(|p| p.gust == (0.0, 0.0)));
    snow.scatter(&start, &end, 0.02);
    assert!(snow.falling[0].gust.0 < 0.0 && snow.falling[1].gust.0 > 0.0);
    assert_eq!(snow.falling[2].gust, (0.0, 0.0));
    assert!(snow.falling[0].swirl * snow.falling[1].swirl < 0.);
    assert_eq!(snow.falling[2].swirl, 0.);
    let flake = &mut snow.falling[0];
    let initial = flake.gust;
    flake.advance(0.05, 0., 0.);
    assert!(flake.gust.1.abs() > 1.);
    assert!(flake.gust.0.hypot(flake.gust.1) < initial.0.hypot(initial.1));
    for _ in 0..100 {
        flake.advance(0.02, 0., 0.);
    }
    assert_eq!(flake.swirl, 0.);
    assert!(flake.gust.0.hypot(flake.gust.1) < 0.1);
}

#[test]
fn drawing_follows_a_window_moved_after_simulation() {
    let bounds = Rect {
        left: 0,
        top: 0,
        right: 400,
        bottom: 300,
    };
    let mut scene = Scene {
        windows: vec![(
            1,
            Rect {
                left: 20,
                top: 70,
                right: 170,
                bottom: 180,
            },
        )],
        screens: vec![Monitor {
            size: 40,
            bounds,
            work: bounds,
            flags: 1,
        }],
        bars: vec![],
    };
    let mut snow = Snow::default();
    snow.update(&scene, 0.01);
    snow.drifts.get_mut(&1).unwrap().heights.fill(12.);
    let mut canvas = Canvas::with_bounds(bounds).unwrap();
    for (left, top) in [(180, 130), (40, 45)] {
        scene.windows[0].1 = Rect {
            left,
            top,
            right: left + 150,
            bottom: top + 110,
        };
        canvas.clear();
        snow.draw(&mut canvas, &scene);
        let pixels = unsafe { std::slice::from_raw_parts(canvas.pixels, 400 * 300) };
        assert_ne!(pixels[((top - 4) * 400 + left + 75) as usize], 0);
        assert_eq!(pixels[66 * 400 + 95], 0);
        assert!(snow.falling.is_empty());
    }
}
#[test]
fn overlapping_windows_clip_only_covered_snow_pixels() {
    let bounds = Rect {
        left: 0,
        top: 0,
        right: 400,
        bottom: 300,
    };
    let front = Rect {
        left: 80,
        top: 103,
        right: 320,
        bottom: 280,
    };
    let back = Rect {
        left: 10,
        top: 100,
        right: 390,
        bottom: 250,
    };
    let scene = Scene {
        windows: vec![(1, front), (2, back)],
        bars: vec![],
        screens: vec![Monitor {
            size: 40,
            bounds,
            work: bounds,
            flags: 1,
        }],
    };
    let mut snow = Snow::default();
    snow.update(&scene, 0.02);
    snow.drifts.get_mut(&2).unwrap().heights.fill(25.0);
    let mut canvas = Canvas::with_bounds(bounds).unwrap();
    canvas.clear();
    snow.draw(&mut canvas, &scene);
    let pixels = unsafe { std::slice::from_raw_parts(canvas.pixels, 400 * 300) };
    assert!(pixels[90 * 400 + 80..90 * 400 + 320]
        .iter()
        .all(|p| *p != 0));
    assert_eq!(pixels[103 * 400 + 200], 0);
    let rear_color = pixels[101 * 400 + 200];
    let before_shadow = pixels[94 * 400 + 200];
    let beside_cap = pixels[101 * 400 + 72];
    let distant = pixels[80 * 400 + 200];
    snow.drifts.get_mut(&1).unwrap().heights.fill(8.0);
    canvas.clear();
    snow.draw(&mut canvas, &scene);
    let pixels = unsafe { std::slice::from_raw_parts(canvas.pixels, 400 * 300) };
    assert_ne!(pixels[101 * 400 + 200], rear_color);
    assert!(pixels[94 * 400 + 200] < before_shadow);
    assert!(pixels[101 * 400 + 72] < beside_cap);
    assert_eq!(pixels[80 * 400 + 200], distant);
    assert_eq!(pixels[94 * 400 + 200] >> 24, before_shadow >> 24);
    assert_ne!(pixels[104 * 400 + 200], 0);
}

#[test]
fn pause_freezes_snow_and_fullscreen_requires_monitor_coverage() {
    let bounds = Rect {
        left: 0,
        top: 0,
        right: 800,
        bottom: 600,
    };
    let work = Rect {
        bottom: 550,
        ..bounds
    };
    let mut scene = Scene {
        screens: vec![Monitor {
            size: 40,
            bounds,
            work,
            flags: 1,
        }],
        bars: vec![],
        windows: vec![(1, work)],
    };
    assert!(!scene.fullscreen(1));
    scene.windows[0].1 = bounds;
    assert!(scene.fullscreen(1));
    assert!(!scene.fullscreen(2));
    let mut snow = Snow::default();
    snow.update(&scene, 0.0);
    snow.drifts.get_mut(&1).unwrap().heights.fill(10.0);
    snow.floor.insert(100, 20.0);
    snow.snowfall(&scene, 0.1, 100);
    let start = snow.falling[0].y;
    snow.update(&scene, 0.0);
    assert_eq!(snow.falling[0].y, start);
    assert_eq!(snow.floor[&100], 20.0);
    assert_eq!(snow.drifts[&1].heights[0], 10.0);
    snow.melt_speed = 200;
    snow.update(&scene, 0.1);
    assert!(snow.floor[&100] < 20.0);
    assert!(snow.drifts[&1].heights[0] < 10.0);
}

#[test]
fn distant_flakes_are_smaller_slower_and_fainter() {
    let bounds = Rect {
        left: 0,
        top: 0,
        right: 800,
        bottom: 600,
    };
    let scene = Scene {
        screens: vec![Monitor {
            size: 40,
            bounds,
            work: bounds,
            flags: 1,
        }],
        windows: vec![],
        bars: vec![],
    };
    let mut snow = Snow::default();
    snow.snowfall(&scene, 1.0, 100);
    let far = snow
        .falling
        .iter()
        .min_by(|a, b| a.size.total_cmp(&b.size))
        .unwrap();
    let near = snow
        .falling
        .iter()
        .max_by(|a, b| a.size.total_cmp(&b.size))
        .unwrap();
    assert!(far.appearance().0 < near.appearance().0);
    assert!(far.appearance().1 < near.appearance().1);
    assert!(far.vy < near.vy);
}

#[test]
fn grazing_sweep_does_not_leave_a_row_of_spikes() {
    let rect = Rect {
        left: 0,
        top: 100,
        right: 400,
        bottom: 300,
    };
    let scene = Scene {
        windows: vec![(1, rect)],
        ..Scene::default()
    };
    let mut snow = Snow::default();
    snow.update(&scene, 0.);
    let heights = &mut snow.drifts.get_mut(&1).unwrap().heights;
    for (i, height) in heights.iter_mut().enumerate() {
        *height = if i % 2 == 0 { 20. } else { 12. };
    }
    for x in (40..360).step_by(32) {
        snow.sweep(
            &scene,
            &Point { x, y: 82 },
            &Point { x: x + 32, y: 82 },
            0.02,
        );
    }
    let heights = &snow.drifts[&1].heights;
    assert!(heights[12..88]
        .windows(2)
        .all(|pair| (pair[0] - pair[1]).abs() <= 4.));
    assert_eq!(heights[0], 20.);
}

#[test]
fn motion_and_taskbar() {
    let bounds = Rect {
        left: 0,
        top: 0,
        right: 800,
        bottom: 600,
    };
    let work = Rect {
        bottom: 550,
        ..bounds
    };
    let mut scene = Scene {
        screens: vec![Monitor {
            size: 40,
            bounds,
            work,
            flags: 1,
        }],
        bars: vec![Rect { top: 550, ..bounds }],
        windows: vec![(
            1,
            Rect {
                left: 100,
                top: 100,
                right: 500,
                bottom: 350,
            },
        )],
    };
    let mut snow = Snow::default();
    for _ in 0..300 {
        snow.update(&scene, 0.02);
    }
    assert!(snow.drifts[&1].heights.iter().all(|height| *height == 0.0));
    assert!(snow.floor.is_empty());
    for _ in 0..300 {
        snow.snowfall(&scene, 0.02, 100);
        snow.update(&scene, 0.02);
    }
    assert!(snow.drifts[&1].heights.iter().any(|height| *height > 2.0));
    snow.falling.clear();
    snow.floor.clear();
    scene.windows[0].1.left += 3;
    scene.windows[0].1.right += 3;
    snow.update(&scene, 0.02);
    assert!(snow.falling.is_empty());
    scene.windows[0].1.left += 35;
    scene.windows[0].1.right += 35;
    snow.update(&scene, 0.02);
    assert!(!snow.falling.is_empty());
    for _ in 0..100 {
        snow.update(&scene, 0.02)
    }
    assert!(snow.falling.is_empty());
    assert!(!snow.floor.is_empty());
    let mut canvas = Canvas::with_bounds(bounds).unwrap();
    snow.falling.push(Chunk {
        x: 300.0,
        y: 200.0,
        vx: 0.0,
        vy: 100.0,
        size: 4.0,
        source: None,
        shape: None,
        gust: (0.0, 0.0),
        swirl: 0.,
    });
    canvas.clear();
    snow.draw(&mut canvas, &scene);
    assert_ne!(unsafe { *canvas.pixels.add(200 * 800 + 300) }, 0);
    snow.behind_windows = true;
    canvas.clear();
    snow.draw(&mut canvas, &scene);
    assert_eq!(unsafe { *canvas.pixels.add(200 * 800 + 300) }, 0);
    snow.falling[0].x = 600.0;
    canvas.clear();
    snow.draw(&mut canvas, &scene);
    assert_ne!(unsafe { *canvas.pixels.add(200 * 800 + 600) }, 0);
    snow.falling.clear();
    snow.floor.insert(120, 90.);
    canvas.clear();
    snow.draw(&mut canvas, &scene);
    let pixels = unsafe { std::slice::from_raw_parts(canvas.pixels, 800 * 600) };
    assert_ne!(pixels[545 * 800 + 480], 0);
    // A window covering only the upper part of a floor pile clips just that part.
    let original = scene.windows[0].1;
    scene.windows[0].1.bottom = 540;
    canvas.clear();
    snow.draw(&mut canvas, &scene);
    let pixels = unsafe { std::slice::from_raw_parts(canvas.pixels, 800 * 600) };
    assert_eq!(pixels[535 * 800 + 480], 0);
    assert_ne!(pixels[545 * 800 + 480], 0);
    scene.windows[0].1.bottom = 600;
    canvas.clear();
    snow.draw(&mut canvas, &scene);
    let pixels = unsafe { std::slice::from_raw_parts(canvas.pixels, 800 * 600) };
    assert_eq!(pixels[545 * 800 + 480], 0);
    scene.windows[0].1 = original;
    canvas.clear();
    snow.draw(&mut canvas, &scene);
    let pixels = unsafe { std::slice::from_raw_parts(canvas.pixels, 800 * 600) };
    assert_ne!(pixels[545 * 800 + 480], 0);
    assert!(pixels[..550 * 800]
        .iter()
        .any(|pixel| (1..255).contains(&(pixel >> 24))));
    assert!(pixels[550 * 800..].iter().all(|p| *p == 0));
    let drift = snow.drifts.get_mut(&1).unwrap();
    drift.heights.fill(0.0);
    drift.heights[..4].fill(18.0);
    let edge = drift.rect.left as usize;
    canvas.clear();
    snow.draw(&mut canvas, &scene);
    let pixels = unsafe { std::slice::from_raw_parts(canvas.pixels, 800 * 600) };
    assert_ne!(pixels[96 * 800 + edge - 5], 0);
    assert_ne!(pixels[103 * 800 + edge - 2], 0);
    assert_eq!(pixels[96 * 800 + edge - 15], 0);
    assert_eq!(pixels[96 * 800 + edge + 401], 0);
    let drift = snow.drifts.get_mut(&1).unwrap();
    drift.heights.fill(25.0);
    let seam = |x| drift.cap(drift.rect.top, x, x as f32, 25.0).1;
    assert!((seam(80) - seam(120)).abs() > 1.0);
    scene.windows[0].1.top += 40;
    scene.windows[0].1.bottom += 40;
    snow.update(&scene, 0.02);
    assert!((2..=20).contains(&snow.falling.len()));
    assert!(snow
        .falling
        .windows(2)
        .any(|pair| pair[1].x - pair[0].x > 25.0));
    let first = snow.falling[0].shape.as_ref().unwrap();
    let second = snow.falling[1].shape.as_ref().unwrap();
    assert!(first.spin * second.spin < 0.0);
    let initial_rotation = first.rotation;
    snow.update(&scene, 0.02);
    assert_ne!(
        snow.falling[0].shape.as_ref().unwrap().rotation,
        initial_rotation
    );
    let detached: f32 = snow.falling.iter().map(|p| p.size).sum();
    let remaining: f32 = snow.drifts[&1].heights.iter().sum();
    let melted = 100.0 * 0.02 * (0.025 + 25.0 * 0.002) + 0.02 * (100.0 * 0.025 + remaining * 0.002);
    assert!((detached + remaining + melted - 2500.0).abs() < 0.01);
    for _ in 0..100 {
        snow.update(&scene, 0.02);
    }
    let heights = &snow.drifts[&1].heights;
    assert!(heights.iter().all(|h| *h < 25.0 && *h == heights[0]));
    let rect = scene.windows[0].1;
    let start = Point {
        x: rect.left + 60,
        y: rect.top - 8,
    };
    let end = Point {
        x: rect.left + 220,
        y: rect.top - 8,
    };
    snow.sweep(&scene, &start, &start, 0.02);
    assert!(snow.falling.is_empty());
    snow.sweep(&scene, &start, &end, 0.02);
    let heights = &snow.drifts[&1].heights;
    assert!(heights[16..54].iter().all(|h| *h == 0.0));
    assert!(heights[11] > heights[12] && heights[12] > heights[13]);
    assert!(heights[56] < heights[57] && heights[57] < heights[58]);
    assert!(heights[0] > 0.0 && heights[80] > 0.0);
    assert!(snow.falling.len() > 1);
}

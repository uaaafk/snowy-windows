use super::*;
#[test]
fn collapse_keeps_garland_at_fixed_client_offset() {
    let start = Instant::now();
    for scale in [1., 1.25, 1.5, 2.] {
        let mut panel = Panel::new(scale, Rect::default(), 1400, Settings::default());
        panel.height = Motion::fixed(FULL_HEIGHT as f32);
        panel.extra_height = 40;
        panel.click(Control::More, 0, start);
        for step in 0..=32 {
            let frame = start + std::time::Duration::from_millis(step * 10);
            panel.advance_resize(frame);
            let client = Rect {
                right: panel.px(WIDTH as f32),
                bottom: panel.bounds(frame).height() - panel.px(HEADER as f32),
                ..Rect::default()
            };
            assert_eq!(panel.content_offset(client).y, 0);
        }
    }
}
#[test]
fn resized_window_maps_pointer_to_top_aligned_controls() {
    for scale in [1.0, 1.25, 1.5, 2.0] {
        let mut panel = Panel::new(scale, Rect::default(), 1200, Settings::default());
        panel.height = Motion::fixed(FULL_HEIGHT as f32);
        let client = Rect {
            left: 0,
            top: 0,
            right: 1000,
            bottom: 1000,
        };
        let offset = panel.content_offset(client);
        assert_eq!(offset.y, 0);
        let point = panel.client_point(
            client,
            offset.x + panel.px(310.0),
            offset.y + panel.px(360.0),
        );
        assert!(hit(point.x, point.y, true) == Some(Control::Wind));
        let point = panel.client_point(
            client,
            offset.x + panel.px(156.0),
            offset.y + panel.px(67.0),
        );
        assert!(hit(point.x, point.y, true) == Some(Control::Snow));
    }
}

#[test]
fn restored_controls_and_labels() {
    assert!(hit(98, 235, false) == Some(Control::Pause));
    assert!(hit(178, 235, false).is_none());
    assert!(hit(258, 235, false) == Some(Control::Clear));
    assert!(hit(316, 275, false) == Some(Control::More));
    assert!(hit(327, 31, false).is_none());
    assert!(hit(155, 344, false).is_none());
    assert!(hit(155, 344, true) == Some(Control::Melt));
    assert!(hit(310, 408, true) == Some(Control::Wind));
    assert!(hit(310, 452, true) == Some(Control::Fullscreen));
    assert!(hit(310, 496, true) == Some(Control::Autostart));
    assert!(hit(310, 496, false).is_none());
    assert!(hit(310, 540, true) == Some(Control::Dynamic));
    assert!(hit(310, 540, false).is_none());
    assert!(hit(310, 563, true).is_none());
    assert_eq!([26, 156, 330].map(slider_value), [25, 100, 200]);
    assert_eq!(label(0, 100), "Средний");
    assert_eq!(label(1, 200), "Быстро");
}

#[test]
fn motion_reverses_smoothly() {
    let now = Instant::now();
    let mut motion = Motion::fixed(0.0);
    motion.change(1.0, 0.2, now);
    let middle = now + std::time::Duration::from_millis(100);
    assert_eq!(motion.value(middle), 0.5);
    motion.change(0.0, 0.2, middle);
    assert_eq!(motion.value(middle), 0.5);
    assert_eq!(
        motion.value(middle + std::time::Duration::from_millis(200)),
        0.0
    );
}

#[test]
fn controls_animate_independently_and_reverse_from_the_current_frame() {
    use std::time::Duration;
    let mut panel = Panel::new(1.0, Rect::default(), 600, Settings::default());
    let now = Instant::now();
    for control in CONTROLS {
        panel.hover(Some(control), now);
        let middle = now + Duration::from_millis(65);
        assert_eq!(panel.hover[control as usize].value(middle), 0.5);
        panel.hover(None, middle);
        assert_eq!(panel.hover[control as usize].value(middle), 0.5);
        assert_eq!(
            panel.hover[control as usize].value(middle + Duration::from_millis(130)),
            0.0
        );
        panel.hover = [Motion::fixed(0.0); CONTROLS.len()];
    }
    panel.click(Control::More, 0, now);
    let halfway = now + Duration::from_millis(160);
    assert_eq!(panel.bounds(halfway).height(), 458);
    panel.click(Control::More, 0, halfway);
    assert_eq!(panel.bounds(halfway).height(), 458);
    assert_eq!(
        panel.bounds(halfway + Duration::from_millis(320)).height(),
        HEIGHT
    );
    panel.click(Control::Wind, 0, now);
    panel.click(Control::Fullscreen, 0, now);
    panel.click(Control::Dynamic, 0, now);
    assert!(panel.settings.dynamic_snow);
    let middle = now + Duration::from_millis(90);
    assert_eq!(panel.switches[1].value(middle), 0.5);
    assert_eq!(panel.switches[2].value(middle), 0.5);
    panel.click(Control::Wind, 0, middle);
    assert_eq!(panel.switches[1].value(middle), 0.5);
    assert_eq!(
        panel.switches[2].value(middle + Duration::from_millis(90)),
        0.0
    );
    panel.palette = LIGHT;
    panel.target = LIGHT;
    panel.change_theme(DARK, now);
    let middle = now + Duration::from_millis(140);
    let mixed = panel.palette(middle);
    assert!(mixed != LIGHT && mixed != DARK);
    panel.change_theme(LIGHT, middle);
    assert!(panel.palette(middle) == mixed);
}

#[test]
fn delayed_resize_frame_does_not_skip_a_large_step() {
    use std::time::Duration;
    let mut panel = Panel::new(1.0, Rect::default(), 600, Settings::default());
    let start = Instant::now();
    panel.click(Control::More, 0, start);
    let late = start + Duration::from_millis(100);
    panel.advance_resize(late);
    assert!(panel.bounds(late).height() < HEIGHT + 5);
    let before = panel.bounds(late);
    panel.click(Control::More, 0, late);
    assert_eq!(panel.bounds(late), before);
}

#[test]
fn resize_moves_both_edges_together_near_taskbar() {
    use std::time::Duration;
    let origin = Rect {
        left: 0,
        top: 430,
        right: WIDTH,
        bottom: 732,
    };
    let mut panel = Panel::new(1.0, origin, 780, Settings::default());
    let now = Instant::now();
    panel.click(Control::More, 0, now);
    let mid = panel.bounds(now + Duration::from_millis(160));
    assert_eq!((mid.top, mid.bottom), (298, 756));
    let full = panel.bounds(now + Duration::from_millis(320));
    assert_eq!((full.top, full.bottom), (166, 780));
    panel.click(Control::More, 0, now + Duration::from_millis(320));
    assert_eq!(panel.bounds(now + Duration::from_millis(480)), mid);
    assert_eq!(panel.bounds(now + Duration::from_millis(640)), origin);
}

#[test]
fn system_text_is_smoothed_and_fits_at_common_dpi_scales() {
    let face = system_face();
    for scale in [1.0, 1.25, 1.5, 2.0] {
        for (text, size, weight, available) in [
            ("Снежные окна", 18, 600, 240),
            ("Интенсивность снегопада", 15, 500, 308),
            ("Пауза на полном экране", 15, 500, 254),
            ("Запускать вместе с Windows", 15, 500, 254),
            ("Переменная интенсивность", 15, 500, 254),
            ("Очистить снег", 14, 600, 140),
            ("Очень сильный", 14, 600, 304),
            ("Медленно", 14, 600, 304),
        ] {
            let height = (size as f32 * scale * TEXT_SCALE as f32).round() as i32;
            let mask = unsafe { TextMask::render(&face, text, height, weight) };
            assert!(mask.width > 0 && mask.width as f32 <= available as f32 * scale);
            assert!(mask.coverage.iter().any(|a| (1..255).contains(a)));
            assert!(mask.coverage.iter().any(|a| *a > 200));
        }
    }
}

#[test]
fn panel_is_opaque_in_both_themes() {
    let bounds = Rect {
        left: 0,
        top: 0,
        right: WIDTH,
        bottom: HEIGHT,
    };
    let mut panel = Panel::new(1.0, bounds, 600, Settings::default());
    let mut canvas = Canvas::with_bounds(bounds).unwrap();
    for palette in [LIGHT, DARK] {
        panel.target = palette;
        unsafe {
            panel.draw(&mut canvas, Instant::now());
            assert_eq!(
                *canvas.pixels.add(10 * WIDTH as usize + 180),
                0xff000000 | palette.background
            );
            assert_eq!(*canvas.pixels, 0xff000000 | palette.background);
            assert_eq!(*canvas.pixels.add(235 * WIDTH as usize + 40) >> 24, 255);
        }
    }
}

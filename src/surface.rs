use super::*;
pub(crate) struct Canvas {
    pub(crate) bounds: Rect,
    pub(crate) dc: Handle,
    bitmap: Handle,
    old: Handle,
    pub(crate) pixels: *mut u32,
}
impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}
impl Canvas {
    pub(crate) fn new() -> Option<Self> {
        unsafe {
            let left = GetSystemMetrics(76);
            let top = GetSystemMetrics(77);
            let width = GetSystemMetrics(78);
            let height = GetSystemMetrics(79);
            let bounds = Rect {
                left,
                top,
                right: left + width,
                bottom: top + height,
            };
            Self::with_bounds(bounds)
        }
    }
    pub(crate) fn with_bounds(bounds: Rect) -> Option<Self> {
        unsafe {
            let width = bounds.width();
            let height = bounds.height();
            if width <= 0 || height <= 0 || width.checked_mul(height).is_none() {
                return None;
            }
            let info = Bitmap {
                size: 40,
                width,
                height: -height,
                planes: 1,
                bits: 32,
                rest: [0; 6],
            };
            let dc = CreateCompatibleDC(0);
            if dc == 0 {
                return None;
            }
            let mut pixels = ptr::null_mut();
            let bitmap = CreateDIBSection(dc, &info, 0, &mut pixels, 0, 0);
            if bitmap == 0 || pixels.is_null() {
                DeleteDC(dc);
                return None;
            }
            let old = SelectObject(dc, bitmap);
            if old == 0 || old == -1 {
                DeleteObject(bitmap);
                DeleteDC(dc);
                return None;
            }
            Some(Self {
                bounds,
                dc,
                bitmap,
                old,
                pixels,
            })
        }
    }
    pub(crate) fn clear(&mut self) {
        unsafe {
            self.pixels
                .write_bytes(0, (self.bounds.width() * self.bounds.height()) as usize)
        }
    }
    pub(crate) fn pixel(&mut self, x: i32, y: i32, color: u32) {
        let r = self.bounds;
        if r.contains(x, y) {
            unsafe {
                let pixel = self
                    .pixels
                    .add(((y - r.top) * r.width() + x - r.left) as usize);
                let alpha = color >> 24;
                if alpha == 255 || *pixel == 0 {
                    *pixel = color;
                } else {
                    // Blend antialiased edges over the snow already behind them.
                    let background = *pixel;
                    let mut result = color;
                    for shift in [0, 8, 16, 24] {
                        let channel = (background >> shift) & 255;
                        result += ((channel * (255 - alpha) + 127) / 255) << shift;
                    }
                    *pixel = result;
                }
            }
        }
    }
    pub(crate) fn present(&self, h: Handle) -> bool {
        let r = self.bounds;
        unsafe {
            UpdateLayeredWindow(
                h,
                0,
                &Point {
                    x: r.left,
                    y: r.top,
                },
                &Point {
                    x: r.width(),
                    y: r.height(),
                },
                self.dc,
                &Point::default(),
                0,
                &[0, 0, 255, 1],
                2,
            ) != 0
        }
    }
}

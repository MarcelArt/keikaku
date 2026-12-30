//! Which part of the canvas is on screen: the arithmetic of panning and zooming.

use std::ops::RangeInclusive;

use gpui_kit::{Bounds, Point, point};

/// A canvas point `p` is painted at `pan + p * zoom`, measured from the window's corner.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Camera {
    pub pan: Point<f32>,
    pub zoom: f32,
}

impl Camera {
    pub const ZOOM: RangeInclusive<f32> = 0.1..=4.0;

    pub fn to_canvas(self, screen: Point<f32>) -> Point<f32> {
        (screen - self.pan) / self.zoom
    }

    pub fn to_screen(self, canvas: Point<f32>) -> Point<f32> {
        self.pan + canvas * self.zoom
    }

    /// Zooms so that the canvas point under `screen` stays where it is.
    pub fn zoom_at(self, screen: Point<f32>, factor: f32) -> Camera {
        self.zoom_to(screen, self.zoom * factor)
    }

    /// Like `zoom_at`, but to a given zoom.
    pub fn zoom_to(self, screen: Point<f32>, zoom: f32) -> Camera {
        let zoom = zoom.clamp(*Self::ZOOM.start(), *Self::ZOOM.end());
        Camera { pan: screen - self.to_canvas(screen) * zoom, zoom }
    }

    /// Shows all of `bounds` in the middle of `free`, at 100% at most.
    pub fn fit(bounds: Bounds<f32>, free: Bounds<f32>) -> Camera {
        let zoom = (free.size.width / bounds.size.width).min(free.size.height / bounds.size.height);
        let zoom = zoom.clamp(*Self::ZOOM.start(), 1.);
        Camera { pan: free.center() - bounds.center() * zoom, zoom }
    }
}

impl Default for Camera {
    fn default() -> Self {
        Self { pan: point(0., 0.), zoom: 1. }
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Bounds, Point, bounds, point, size};

    use super::Camera;

    fn assert_close(a: Point<f32>, b: Point<f32>) {
        assert!((a.x - b.x).abs() < 0.01 && (a.y - b.y).abs() < 0.01, "{a:?} is not {b:?}");
    }

    fn cameras() -> [Camera; 4] {
        [
            Camera::default(),
            Camera { pan: point(436., 54.), zoom: 0.1 },
            Camera { pan: point(-812.5, 1033.25), zoom: 0.73 },
            Camera { pan: point(-90., -2000.), zoom: 4. },
        ]
    }

    #[test]
    fn screen_and_canvas_are_inverse() {
        for camera in cameras() {
            for at in [point(0., 0.), point(120., -80.), point(-333.3, 951.7)] {
                assert_close(camera.to_canvas(camera.to_screen(at)), at);
            }
        }
        let camera = Camera { pan: point(10., 20.), zoom: 2. };
        assert_eq!(camera.to_screen(point(3., 4.)), point(16., 28.));
    }

    #[test]
    fn zooming_keeps_the_point_under_the_pointer() {
        let pointer = point(700., 420.);
        for camera in cameras() {
            // The last two go far beyond both limits.
            for factor in [2., 0.8, 1., 1000., 0.0001] {
                let zoomed = camera.zoom_at(pointer, factor);
                assert!(Camera::ZOOM.contains(&zoomed.zoom), "{zoomed:?}");
                assert_close(zoomed.to_screen(camera.to_canvas(pointer)), pointer);
            }
        }
        let doubled = Camera::default().zoom_at(pointer, 2.);
        assert_eq!(doubled, Camera { pan: point(-700., -420.), zoom: 2. });
        assert_eq!(doubled.zoom_to(pointer, 1.), Camera::default());
    }

    #[test]
    fn fits_everything_into_the_free_area() {
        let free = bounds(point(436., 54.), size(752., 688.));
        let on_screen = |area: Bounds<f32>| {
            let camera = Camera::fit(area, free);
            let shown = Bounds::from_corners(camera.to_screen(area.origin), camera.to_screen(area.bottom_right()));
            assert_close(shown.center(), free.center());
            (camera.zoom, shown)
        };
        let (zoom, wide) = on_screen(bounds(point(-200., 30.), size(1504., 100.)));
        assert_eq!(zoom, 0.5);
        assert_close(wide.origin, point(436., 398. - 25.));
        let (zoom, tall) = on_screen(bounds(point(10., -900.), size(300., 1376.)));
        assert_eq!(zoom, 0.5);
        assert_close(tall.bottom_right(), point(812. + 75., 742.));
        let (zoom, tiny) = on_screen(bounds(point(5000., 5000.), size(20., 10.)));
        assert_eq!((zoom, tiny.size), (1., size(20., 10.)));
    }
}

/// The corner grabbed while resizing a floating panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResizeCorner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl ResizeCorner {
    pub fn left(self) -> bool {
        matches!(self, Self::TopLeft | Self::BottomLeft)
    }

    pub fn top(self) -> bool {
        matches!(self, Self::TopLeft | Self::TopRight)
    }
}

/// Geometry policy for an aspect-preserving floating panel, in logical pixels.
#[derive(Clone, Copy, Debug)]
pub struct FloatingPanelLayout {
    pub aspect_ratio: f32,
    pub margin: f32,
    pub top_inset: f32,
    pub min_width: f32,
}

impl Default for FloatingPanelLayout {
    fn default() -> Self {
        Self {
            aspect_ratio: 1.0,
            margin: 0.0,
            top_inset: 0.0,
            min_width: 1.0,
        }
    }
}

impl FloatingPanelLayout {
    fn normalized(self) -> Self {
        let nonnegative = |n: f32| if n.is_finite() { n.max(0.0) } else { 0.0 };
        let margin = nonnegative(self.margin);
        Self {
            aspect_ratio: if self.aspect_ratio.is_finite() && self.aspect_ratio > 0.0 {
                self.aspect_ratio
            } else {
                1.0
            },
            margin,
            top_inset: nonnegative(self.top_inset).max(margin),
            min_width: nonnegative(self.min_width),
        }
    }
}

/// Bounds that stay inside their viewport while preserving a configurable aspect ratio.
#[derive(Clone, Copy, Debug)]
pub struct FloatingPanelBounds {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    layout: FloatingPanelLayout,
}

impl FloatingPanelBounds {
    /// Initially dock the panel at the lower right, shrinking it if necessary.
    pub fn new(
        viewport_width: f32,
        viewport_height: f32,
        width: f32,
        layout: FloatingPanelLayout,
    ) -> Self {
        let layout = layout.normalized();
        Self {
            x: viewport_width - width - layout.margin,
            y: viewport_height - width / layout.aspect_ratio - layout.margin,
            width,
            layout,
        }
        .constrained(viewport_width, viewport_height)
    }

    pub fn height(self) -> f32 {
        self.width / self.layout.aspect_ratio
    }

    fn limits(self, viewport_width: f32, viewport_height: f32) -> (f32, f32, f32, f32) {
        let extent = |n: f32| if n.is_finite() { n.max(0.0) } else { 0.0 };
        let (w, h) = (extent(viewport_width), extent(viewport_height));
        let left = self.layout.margin.min(w);
        let top = self.layout.top_inset.min(h);
        (
            left,
            top,
            (w - self.layout.margin).max(left),
            (h - self.layout.margin).max(top),
        )
    }

    pub fn constrained(mut self, viewport_width: f32, viewport_height: f32) -> Self {
        let (left, top, right, bottom) = self.limits(viewport_width, viewport_height);
        let max_width = (right - left).min((bottom - top) * self.layout.aspect_ratio);
        let finite = |n: f32, fallback| if n.is_finite() { n } else { fallback };
        self.width = finite(self.width, self.layout.min_width)
            .clamp(self.layout.min_width.min(max_width), max_width);
        self.x = finite(self.x, left).clamp(left, (right - self.width).max(left));
        self.y = finite(self.y, top).clamp(top, (bottom - self.height()).max(top));
        self
    }

    pub fn moved(self, dx: f32, dy: f32, viewport_width: f32, viewport_height: f32) -> Self {
        Self {
            x: self.x + dx,
            y: self.y + dy,
            ..self
        }
        .constrained(viewport_width, viewport_height)
    }

    pub fn resized(
        self,
        corner: ResizeCorner,
        dx: f32,
        dy: f32,
        viewport_width: f32,
        viewport_height: f32,
    ) -> Self {
        let initial = self.constrained(viewport_width, viewport_height);
        let (left, top, right_limit, bottom_limit) =
            initial.limits(viewport_width, viewport_height);
        let slope = 1.0 / initial.layout.aspect_ratio;
        let dx = if corner.left() { -dx } else { dx };
        let dy = if corner.top() { -dy } else { dy };
        // Project either pointer axis onto the panel's diagonal.
        let delta = (dx + dy * slope) / (1.0 + slope * slope);
        let right = initial.x + initial.width;
        let bottom = initial.y + initial.height();
        let max_width = (if corner.left() {
            right - left
        } else {
            right_limit - initial.x
        })
        .min(
            (if corner.top() {
                bottom - top
            } else {
                bottom_limit - initial.y
            }) / slope,
        )
        .max(0.0);
        let width =
            (initial.width + delta).clamp(initial.layout.min_width.min(max_width), max_width);
        Self {
            width,
            x: if corner.left() {
                right - width
            } else {
                initial.x
            },
            y: if corner.top() {
                bottom - width * slope
            } else {
                initial.y
            },
            ..initial
        }
        .constrained(viewport_width, viewport_height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const MARGIN: f32 = 16.0;
    const TOP: f32 = 56.0;
    const LAYOUT: FloatingPanelLayout = FloatingPanelLayout {
        aspect_ratio: 16.0 / 9.0,
        margin: MARGIN,
        top_inset: TOP,
        min_width: 240.0,
    };

    fn within(bounds: FloatingPanelBounds, width: f32, height: f32) {
        assert!(bounds.x >= MARGIN && bounds.y >= TOP);
        assert!(bounds.x + bounds.width <= width - MARGIN + 0.001);
        assert!(bounds.y + bounds.height() <= height - MARGIN + 0.001);
    }

    #[test]
    fn panel_drag_and_resize_remain_visible_and_preserve_aspect() {
        let initial = FloatingPanelBounds::new(1360.0, 860.0, 400.0, LAYOUT);
        within(initial, 1360.0, 860.0);
        let larger = initial.resized(ResizeCorner::TopLeft, -180.0, -100.0, 1360.0, 860.0);
        assert!(
            larger.width > initial.width,
            "A corner-docked player must still be resizable"
        );
        within(larger, 1360.0, 860.0);
        within(larger.moved(-5000.0, -5000.0, 1360.0, 860.0), 1360.0, 860.0);
        within(larger.moved(5000.0, 5000.0, 1360.0, 860.0), 1360.0, 860.0);
        let smaller = initial.resized(ResizeCorner::TopLeft, 5000.0, 5000.0, 1360.0, 860.0);
        assert_eq!(smaller.width, 240.0);
        assert!((smaller.width / smaller.height() - 16.0 / 9.0).abs() < 0.001);
        within(larger.constrained(980.0, 640.0), 980.0, 640.0);
    }

    #[test]
    fn resizing_each_corner_keeps_the_opposite_corner_fixed() {
        let initial = FloatingPanelBounds {
            x: 400.0,
            y: 300.0,
            width: 400.0,
            layout: LAYOUT,
        };
        for corner in [
            ResizeCorner::TopLeft,
            ResizeCorner::TopRight,
            ResizeCorner::BottomLeft,
            ResizeCorner::BottomRight,
        ] {
            let resized = initial.resized(
                corner,
                if corner.left() { -100.0 } else { 100.0 },
                if corner.top() { -60.0 } else { 60.0 },
                1360.0,
                860.0,
            );
            assert!(resized.width > initial.width);
            let opposite_x =
                |b: FloatingPanelBounds| if corner.left() { b.x + b.width } else { b.x };
            let opposite_y =
                |b: FloatingPanelBounds| if corner.top() { b.y + b.height() } else { b.y };
            assert!((opposite_x(initial) - opposite_x(resized)).abs() < 0.001);
            assert!((opposite_y(initial) - opposite_y(resized)).abs() < 0.001);
            within(resized, 1360.0, 860.0);
            within(
                initial.resized(corner, -5000.0, -5000.0, 1360.0, 860.0),
                1360.0,
                860.0,
            );
            within(
                initial.resized(corner, 5000.0, 5000.0, 1360.0, 860.0),
                1360.0,
                860.0,
            );
        }
    }

    #[test]
    fn remembered_size_fits_smaller_windows() {
        let wide = FloatingPanelBounds::new(1920.0, 1080.0, 900.0, LAYOUT);
        assert_eq!(wide.width, 900.0);
        let narrow = FloatingPanelBounds::new(800.0, 600.0, wide.width, LAYOUT);
        within(narrow, 800.0, 600.0);
        assert!(narrow.width < wide.width);
    }
    #[test]
    fn square_and_portrait_panels_fit_even_tiny_viewports() {
        for ratio in [1.0, 4.0 / 3.0, 3.0 / 4.0] {
            let layout = FloatingPanelLayout {
                aspect_ratio: ratio,
                ..LAYOUT
            };
            for (w, h) in [(640.0, 480.0), (20.0, 30.0), (0.0, 0.0)] {
                let panel = FloatingPanelBounds::new(w, h, 400.0, layout);
                assert!(panel.x >= 0.0 && panel.y >= 0.0);
                assert!(panel.x + panel.width <= w + 0.001);
                assert!(panel.y + panel.height() <= h + 0.001);
                if panel.width > 0.0 {
                    assert!((panel.width / panel.height() - ratio).abs() < 0.001);
                }
            }
        }
    }
}

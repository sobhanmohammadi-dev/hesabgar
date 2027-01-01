//! Layout helpers: viewport transforms and grid snapping.

use crate::model::{GRID_SIZE, MAX_ZOOM, MIN_ZOOM, Point, Size, WORLD_LIMIT};

/// World-to-screen camera for the mathematical workspace canvas.
///
/// Screen coordinates are relative to the canvas top-left corner. The pan
/// value is the world point shown at that corner, and zoom scales world units
/// to screen pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    pan: Point,
    zoom: f64,
}

impl Default for Viewport {
    fn default() -> Self {
        Self::new()
    }
}

impl Viewport {
    /// Creates a viewport with zero pan and zoom 1.0.
    pub const fn new() -> Self {
        Self {
            pan: Point::new(0.0, 0.0),
            zoom: 1.0,
        }
    }

    /// Returns the world point shown at the canvas top-left corner.
    pub const fn pan(&self) -> Point {
        self.pan
    }

    /// Returns the current zoom factor.
    pub const fn zoom(&self) -> f64 {
        self.zoom
    }

    /// Sets the pan directly, clamped to the world bounds.
    ///
    /// Non-finite input is ignored.
    pub fn set_pan(&mut self, pan: Point) {
        if !pan.is_finite() {
            return;
        }
        self.pan = Point::new(
            pan.x.clamp(-WORLD_LIMIT, WORLD_LIMIT),
            pan.y.clamp(-WORLD_LIMIT, WORLD_LIMIT),
        );
    }

    /// Sets the zoom directly, clamped to [`MIN_ZOOM`] and [`MAX_ZOOM`].
    ///
    /// Non-finite input is ignored.
    pub fn set_zoom(&mut self, zoom: f64) {
        if zoom.is_finite() {
            self.zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        }
    }

    /// Converts a world point to canvas screen coordinates.
    pub fn world_to_screen(&self, world: Point) -> Point {
        Point::new(
            (world.x - self.pan.x) * self.zoom,
            (world.y - self.pan.y) * self.zoom,
        )
    }

    /// Converts canvas screen coordinates to a world point.
    pub fn screen_to_world(&self, screen: Point) -> Point {
        Point::new(
            screen.x / self.zoom + self.pan.x,
            screen.y / self.zoom + self.pan.y,
        )
    }

    /// Pans the view by a screen-space drag delta.
    ///
    /// Positive deltas move the content in the same direction as the drag.
    pub fn pan_by_screen(&mut self, delta: Point) {
        if !delta.is_finite() {
            return;
        }
        self.set_pan(Point::new(
            self.pan.x - delta.x / self.zoom,
            self.pan.y - delta.y / self.zoom,
        ));
    }

    /// Zooms around a screen-space anchor while keeping its world point fixed.
    ///
    /// Non-finite anchors and non-positive or non-finite factors are ignored.
    pub fn zoom_at(&mut self, screen_anchor: Point, factor: f64) {
        if !screen_anchor.is_finite() || !factor.is_finite() || factor <= 0.0 {
            return;
        }
        let world_before = self.screen_to_world(screen_anchor);
        self.zoom = (self.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        let world_after_with_old_pan = self.screen_to_world(screen_anchor);
        self.set_pan(Point::new(
            self.pan.x + (world_before.x - world_after_with_old_pan.x),
            self.pan.y + (world_before.y - world_after_with_old_pan.y),
        ));
    }

    /// Resets pan and zoom to the initial view.
    pub fn reset(&mut self) {
        self.pan = Point::new(0.0, 0.0);
        self.zoom = 1.0;
    }

    /// Frames a world rectangle inside the canvas with a margin fraction.
    ///
    /// The rectangle is centered and scaled to fit while keeping the viewport
    /// zoom within [`MIN_ZOOM`] and [`MAX_ZOOM`]. The margin must be in
    /// `0.0..0.5`. Returns `false` and leaves the viewport unchanged for
    /// non-finite or non-positive sizes and invalid margins.
    pub fn focus_rect(
        &mut self,
        position: Point,
        size: Size,
        canvas_size: Size,
        margin: f64,
    ) -> bool {
        if !position.is_finite()
            || !size.is_finite()
            || !canvas_size.is_finite()
            || !margin.is_finite()
            || size.width <= 0.0
            || size.height <= 0.0
            || canvas_size.width <= 0.0
            || canvas_size.height <= 0.0
            || !(0.0..0.5).contains(&margin)
        {
            return false;
        }
        let available_width = canvas_size.width * (1.0 - 2.0 * margin);
        let available_height = canvas_size.height * (1.0 - 2.0 * margin);
        let zoom = (available_width / size.width)
            .min(available_height / size.height)
            .clamp(MIN_ZOOM, MAX_ZOOM);
        let center = Point::new(
            position.x + size.width / 2.0,
            position.y + size.height / 2.0,
        );
        self.zoom = zoom;
        self.set_pan(Point::new(
            center.x - canvas_size.width / (2.0 * zoom),
            center.y - canvas_size.height / (2.0 * zoom),
        ));
        true
    }
}

/// Snaps a world point to the nearest canvas grid intersection.
pub fn snap_to_grid(point: Point) -> Point {
    snap_point(point, GRID_SIZE)
}

/// Snaps a world point to the nearest multiple of `grid_size`.
///
/// Returns `point` unchanged when the point or grid size is non-finite, or
/// when `grid_size` is not positive.
pub fn snap_point(point: Point, grid_size: f64) -> Point {
    if !point.is_finite() || !grid_size.is_finite() || grid_size <= 0.0 {
        return point;
    }
    Point::new(
        (point.x / grid_size).round() * grid_size,
        (point.y / grid_size).round() * grid_size,
    )
}

//! Where the ••• button and its bubbles go on the screen. All in pixels.

use crate::clamp;

/// The button's size, and its distance from the edges of the page.
pub const BUTTON: (f64, f64) = (54.0, 30.0);
const EDGE: f64 = 16.0;
/// Room between the button and the bubbles.
const GAP: f64 = 14.0;

/// The size of the page that can be seen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub w: f64,
    pub h: f64,
}

/// The button's place as parts of the page (0 to 1), so it fits every window size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub x: f64,
    pub y: f64,
}

impl Default for Spot {
    fn default() -> Self {
        Spot { x: 0.5, y: 1.0 } // the middle of the bottom
    }
}

impl Spot {
    /// The button's top left corner.
    pub fn corner(self, view: View) -> (f64, f64) {
        (EDGE + self.x * (view.w - BUTTON.0 - 2.0 * EDGE), EDGE + self.y * (view.h - BUTTON.1 - 2.0 * EDGE))
    }
    /// The spot for a button dropped at this corner.
    pub fn at((x, y): (f64, f64), view: View) -> Spot {
        let part = |v: f64, room: f64| clamp((v - EDGE) / (room - 2.0 * EDGE).max(1.0), 0.0, 1.0);
        Spot { x: part(x, view.w - BUTTON.0), y: part(y, view.h - BUTTON.1) }
    }
}

/// Keeps the button on the page while it is dragged.
pub fn hold_inside(x: f64, y: f64, view: View) -> (f64, f64) {
    (clamp(x, 4.0, view.w - BUTTON.0 - 4.0), clamp(y, 4.0, view.h - BUTTON.1 - 4.0))
}

/// Where the tray of bubbles goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tray {
    pub left: f64,
    pub top: f64,
    /// The button's middle, seen from the tray: it grows out of there.
    pub origin: (f64, f64),
}

/// The tray opens below a button in the top half of the page, and above one in the bottom half.
pub fn tray(view: View, button: (f64, f64), (w, h): (f64, f64)) -> Tray {
    let middle = (button.0 + BUTTON.0 / 2.0, button.1 + BUTTON.1 / 2.0);
    let below = middle.1 < view.h / 2.0;
    let left = clamp(middle.0 - w / 2.0, 12.0, view.w - w - 12.0);
    let top = clamp(if below { button.1 + BUTTON.1 + GAP } else { button.1 - h - GAP }, 12.0, view.h - h - 12.0);
    Tray { left, top, origin: (middle.0 - left, middle.1 - top) }
}

#[cfg(test)]
mod tests {
    use super::*;
    const VIEW: View = View { w: 1000.0, h: 700.0 };

    #[test]
    fn the_button_starts_at_the_bottom_and_remembers_where_it_was_dropped() {
        assert_eq!(Spot::default().corner(VIEW), (473.0, 654.0));
        let dropped = Spot::at((100.0, 60.0), VIEW);
        let (x, y) = dropped.corner(VIEW);
        assert!((x - 100.0).abs() < 1e-9 && (y - 60.0).abs() < 1e-9);
        assert_eq!(Spot::at((-50.0, 5000.0), VIEW), Spot { x: 0.0, y: 1.0 });
        assert_eq!(hold_inside(-9.0, 9999.0, VIEW), (4.0, 666.0));
    }

    #[test]
    fn a_tiny_window_does_no_harm() {
        let tiny = View { w: 30.0, h: 20.0 };
        assert_eq!(hold_inside(50.0, 50.0, tiny), (4.0, 4.0));
        let s = Spot::at((50.0, 50.0), tiny);
        assert!((0.0..=1.0).contains(&s.x) && (0.0..=1.0).contains(&s.y));
    }

    #[test]
    fn the_tray_opens_towards_the_middle() {
        let low = tray(VIEW, (473.0, 654.0), (600.0, 200.0));
        assert_eq!((low.left, low.top, low.origin), (200.0, 440.0, (300.0, 229.0)));
        let high = tray(VIEW, (16.0, 16.0), (600.0, 200.0));
        assert_eq!((high.left, high.top, high.origin), (12.0, 60.0, (31.0, -29.0)));
        assert_eq!(tray(VIEW, (930.0, 654.0), (1200.0, 200.0)).left, 12.0, "wider than the page");
    }
}

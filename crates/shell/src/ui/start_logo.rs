//! Vector artwork shared by the bar and its live Start button selector.
use smooth_compose::Painter;
use smooth_core::color::{rgb, Palette};
use smooth_core::config::StartButton;
use smooth_core::{rect, Rect};

/// Round once in pixels. Rounding each edge separately produces uneven panes at 125% and 150%.
fn panes(r: Rect, scale: f32) -> [Rect; 4] {
    let span = r.w.min(r.h) * scale;
    let gap = (span / 24.0).round().max(1.0);
    let side = ((span * 0.88 - gap) / 2.0).round().max(1.0);
    let origin = |center: f32| (center * scale - side - gap / 2.0).round();
    let (x, y) = (origin(r.cx()), origin(r.cy()));
    let pane = |col: f32, row: f32| rect((x + col * (side + gap)) / scale, (y + row * (side + gap)) / scale, side / scale, side / scale);
    [pane(0.0, 0.0), pane(1.0, 0.0), pane(0.0, 1.0), pane(1.0, 1.0)]
}

/// Perspective makes the near panes taller and wider. Keep the middle bar horizontal.
fn tilted(width: f32, gap: f32) -> [Vec<(f32, f32)>; 4] {
    let top = |x: f32| (width - x) * 0.15;
    let middle = (width - gap) * 0.5;
    let split = (width - gap) * 0.42;
    let pane = |a, b, bottom| {
        let y = |v| if bottom { width - v } else { v };
        vec![(a, y(top(a))), (b, y(top(b))), (b, y(middle)), (a, y(middle))]
    };
    [pane(0.0, split, false), pane(split + gap, width, false), pane(0.0, split, true), pane(split + gap, width, true)]
}

pub(super) fn draw(p: &Painter, c: &Palette, style: StartButton, r: Rect) {
    if style == StartButton::Smooth {
        for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let s = r.h * 0.285;
            let q = rect(r.cx() + if dx < 0.0 { -s - 1.0 } else { 1.0 }, r.cy() + if dy < 0.0 { -s - 1.0 } else { 1.0 }, s, s);
            let ink = if (dx * dy > 0.0) != p.mirrored() { c.accent } else { c.accent.mix(c.text, 0.55) };
            p.fill(q, s * 0.38, ink);
        }
        return;
    }
    let tiles = panes(r, p.scale);
    if style == StartButton::Windows10 {
        let w = tiles[1].right() - tiles[0].x;
        let gap = tiles[1].x - tiles[0].right();
        let a = rect(tiles[0].x, tiles[0].y, w, w);
        p.contours(&tilted(w, gap), a, if c.edge.is_some() { c.text } else { c.accent });
        return;
    }
    // The light enters at the upper left even in a right-to-left settings page.
    let blues = [(0x51c9ff, 0x119ff2), (0x149bfa, 0x0875ee), (0x109ced, 0x047adf), (0x0874e5, 0x0654c6)];
    for (i, tile) in tiles.into_iter().enumerate() {
        if style == StartButton::Windows11 && c.edge.is_none() {
            let (top, bottom) = blues[i ^ usize::from(p.mirrored())];
            p.fill_gradient(tile, 0.0, &[(0.0, rgb(top)), (1.0, rgb(bottom))], false);
        } else {
            p.fill(tile, 0.0, c.text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_logo_is_centered_with_even_pixel_gaps_at_fractional_scales() {
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0, 4.0] {
            for size in [16.0, 20.0, 24.0, 26.0, 30.0, 32.0] {
                let r = rect(7.25, 20.5, size, size);
                let [a, b, c, d] = panes(r, scale);
                for t in [a, b, c, d] {
                    assert_eq!((t.w, t.h), (a.w, a.w));
                    for v in [t.x, t.y, t.w] {
                        assert!((v * scale - (v * scale).round()).abs() < 0.001);
                    }
                }
                assert!(((a.x + d.right()) * 0.5 - r.cx()).abs() * scale <= 0.501);
                assert!(((a.y + d.bottom()) * 0.5 - r.cy()).abs() * scale <= 0.501);
                let gap = b.x - a.right();
                assert!(gap * scale >= 0.999 && (gap - (c.y - a.bottom())).abs() < 0.001);
            }
        }
    }

    #[test]
    fn start_logo_perspective_keeps_its_four_panes_separate() {
        let [a, b, c, d] = tilted(24.0, 1.0);
        assert!(a[0].1 > a[1].1 && b[0].1 > b[1].1 && c[0].1 < c[1].1);
        assert!((b[0].0 - a[1].0 - 1.0).abs() < 0.001);
        assert_eq!(c[3].1 - a[3].1, 1.0);
        assert_eq!(d[1], (24.0, 24.0));
    }
}

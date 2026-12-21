//! Debug visuals for `--debug`: tracked window rectangles and the visible top
//! segments snow can settle on (AGENTS.md Phase 3 requirement).

use sim::{Scene, Sprite, SOLID_VARIANT};

/// Thin outline per window, thick line per visible top segment.
pub fn windows(scene: &Scene, out: &mut Vec<Sprite>) {
    for (index, win) in scene.windows().iter().enumerate() {
        let rect = win.rect;
        let (x, y) = (rect.left() as f32, rect.top() as f32);
        let (w, h) = (rect.width as f32, rect.height as f32);
        outline(out, x, y, w, h);
        // Visible top segments: where snow can actually land.
        for &(a, b) in scene.visible_segments(index) {
            out.push(Sprite {
                pos: [a as f32, y - 2.0],
                size: [(b - a) as f32, 2.0],
                alpha: 0.9,
                variant: SOLID_VARIANT,
            });
        }
    }
}

fn outline(out: &mut Vec<Sprite>, x: f32, y: f32, w: f32, h: f32) {
    const THICKNESS: f32 = 1.0;
    const ALPHA: f32 = 0.45;
    let mut line = |pos: [f32; 2], size: [f32; 2]| {
        out.push(Sprite {
            pos,
            size,
            alpha: ALPHA,
            variant: SOLID_VARIANT,
        })
    };
    line([x, y], [w, THICKNESS]);
    line([x, y + h - THICKNESS], [w, THICKNESS]);
    line([x, y], [THICKNESS, h]);
    line([x + w - THICKNESS, y], [THICKNESS, h]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::{RectI, WindowInfo};

    fn scene_with_window() -> Scene {
        let mut scene = Scene::new(800.0, 600.0, 1);
        scene.set_windows(&[
            WindowInfo {
                id: 1,
                rect: RectI::new(100, 100, 400, 300),
            },
            WindowInfo {
                id: 2,
                rect: RectI::new(200, 50, 100, 200),
            },
        ]);
        scene
    }

    #[test]
    fn draws_an_outline_and_segment_per_window() {
        let scene = scene_with_window();
        let mut out = Vec::new();
        windows(&scene, &mut out);
        // 4 outline edges per window + at least one segment line for the topmost.
        assert_eq!(out.iter().filter(|s| s.alpha == 0.45).count(), 8);
        assert!(out.iter().any(|s| s.alpha == 0.9 && s.size[1] == 2.0));
        assert!(out.iter().all(|s| s.variant == SOLID_VARIANT));
    }

    #[test]
    fn no_windows_no_sprites() {
        let scene = Scene::new(800.0, 600.0, 1);
        let mut out = Vec::new();
        windows(&scene, &mut out);
        assert!(out.is_empty());
    }
}

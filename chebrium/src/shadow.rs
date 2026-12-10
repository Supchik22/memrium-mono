//! The window's shadow under KWin (`org_kde_kwin_shadow`). A program that draws its own frame gets no shadow from KDE
//! unless it hands one over: eight pictures (four corners, four edges to be stretched) and how far each side reaches
//! past the window. On a desktop without the protocol (Memrium draws shadows itself) nothing happens.

use smithay_client_toolkit::shm::{
    slot::{Buffer, SlotPool},
    Shm,
};
use wayland_client::protocol::{wl_shm, wl_surface::WlSurface};
use wayland_client::{Proxy, QueueHandle};
use wayland_protocols_plasma::shadow::client::{org_kde_kwin_shadow::OrgKdeKwinShadow, org_kde_kwin_shadow_manager::OrgKdeKwinShadowManager};

/// How far the shadow fades out, how far it falls, and how dark it is at the window's edge.
const REACH: usize = 40;
const FALL: usize = 12;
const DARK: f32 = 0.42;

const LEFT: usize = REACH;
const RIGHT: usize = REACH;
const TOP: usize = REACH - FALL;
const BOTTOM: usize = REACH + FALL;

/// The shadow of a small window, cut into tiles: `[x, y, w, h]` in a picture of `width` alpha values per row. The order
/// is left, top-left, top, top-right, right, bottom-right, bottom, bottom-left.
struct Picture {
    width: usize,
    alpha: Vec<u8>,
    tiles: [[usize; 4]; 8],
}

/// Signed distance to a rounded rectangle (negative inside).
fn distance(p: [f32; 2], r: [f32; 4], radius: f32) -> f32 {
    let q = [(p[0] - r[0] - r[2] / 2.0).abs() - r[2] / 2.0 + radius, (p[1] - r[1] - r[3] / 2.0).abs() - r[3] / 2.0 + radius];
    q[0].max(0.0).hypot(q[1].max(0.0)) + q[0].max(q[1]).min(0.0) - radius
}

fn picture(radius: usize) -> Picture {
    // a corner tile holds everything that is not yet a straight edge
    let k = radius + REACH;
    let side = 2 * k + 1;
    let (width, height) = (LEFT + side + RIGHT, TOP + side + BOTTOM);
    let window = [LEFT as f32, TOP as f32, side as f32, side as f32];
    let fallen = [window[0], window[1] + FALL as f32, window[2], window[3]];
    let radius = radius as f32;
    let mut alpha = vec![0u8; width * height];
    for y in 0..height {
        for x in 0..width {
            let p = [x as f32 + 0.5, y as f32 + 0.5];
            let t = 1.0 - ((distance(p, fallen, radius) + REACH as f32 * 0.25) / (REACH as f32 * 1.25)).clamp(0.0, 1.0);
            // nothing under the window itself: it may be see-through
            let outside = (distance(p, window, radius) + 0.5).clamp(0.0, 1.0);
            alpha[y * width + x] = (DARK * t * t * t * outside * 255.0 + 0.5) as u8;
        }
    }
    let (mid_x, mid_y) = (LEFT + k, TOP + k);
    let tiles = [
        [0, mid_y, LEFT, 1],
        [0, 0, LEFT + k, TOP + k],
        [mid_x, 0, 1, TOP],
        [mid_x + 1, 0, k + RIGHT, TOP + k],
        [LEFT + side, mid_y, RIGHT, 1],
        [mid_x + 1, mid_y + 1, k + RIGHT, k + BOTTOM],
        [mid_x, TOP + side, 1, BOTTOM],
        [0, mid_y + 1, LEFT + k, k + BOTTOM],
    ];
    Picture { width, alpha, tiles }
}

pub struct WindowShadow {
    manager: OrgKdeKwinShadowManager,
    shown: Option<Shown>,
}

struct Shown {
    radius: usize,
    object: OrgKdeKwinShadow,
    // the compositor reads the tiles after the commit: they live as long as the shadow
    _pool: SlotPool,
    _tiles: Vec<Buffer>,
}

impl WindowShadow {
    pub fn new(manager: OrgKdeKwinShadowManager) -> WindowShadow {
        WindowShadow { manager, shown: None }
    }

    /// The same for another window.
    pub fn another(&self) -> WindowShadow {
        WindowShadow::new(self.manager.clone())
    }

    /// Give `surface` a shadow for corners of `radius`, or take it away (`None`). True when something was changed and
    /// the surface needs a commit.
    pub fn set<D>(&mut self, surface: &WlSurface, radius: Option<usize>, shm: &Shm, qh: &QueueHandle<D>) -> bool
    where
        D: wayland_client::Dispatch<OrgKdeKwinShadow, ()> + 'static,
    {
        if self.shown.as_ref().map(|s| s.radius) == radius {
            return false;
        }
        let new = radius.and_then(|r| self.build(surface, r, shm, qh));
        if new.is_none() {
            self.manager.unset(surface);
        }
        // the old object goes after the new one has taken its place
        if let Some(old) = std::mem::replace(&mut self.shown, new) {
            if old.object.version() >= 2 {
                old.object.destroy();
            }
        }
        true
    }

    fn build<D>(&self, surface: &WlSurface, radius: usize, shm: &Shm, qh: &QueueHandle<D>) -> Option<Shown>
    where
        D: wayland_client::Dispatch<OrgKdeKwinShadow, ()> + 'static,
    {
        let pic = picture(radius);
        let bytes: usize = pic.tiles.iter().map(|t| t[2] * t[3] * 4 + 64).sum();
        let mut pool = SlotPool::new(bytes, shm).ok()?;
        let mut tiles = Vec::with_capacity(8);
        for [x, y, w, h] in pic.tiles {
            let (buffer, px) = pool.create_buffer(w as i32, h as i32, w as i32 * 4, wl_shm::Format::Argb8888).ok()?;
            for row in 0..h {
                for col in 0..w {
                    let a = pic.alpha[(y + row) * pic.width + x + col];
                    // black, premultiplied: only the alpha is anything
                    let at = (row * w + col) * 4;
                    px[at..at + 4].copy_from_slice(&[0, 0, 0, a]);
                }
            }
            tiles.push(buffer);
        }
        let object = self.manager.create(surface, qh, ());
        object.attach_left(tiles[0].wl_buffer());
        object.attach_top_left(tiles[1].wl_buffer());
        object.attach_top(tiles[2].wl_buffer());
        object.attach_top_right(tiles[3].wl_buffer());
        object.attach_right(tiles[4].wl_buffer());
        object.attach_bottom_right(tiles[5].wl_buffer());
        object.attach_bottom(tiles[6].wl_buffer());
        object.attach_bottom_left(tiles[7].wl_buffer());
        object.set_left_offset(LEFT as f64);
        object.set_top_offset(TOP as f64);
        object.set_right_offset(RIGHT as f64);
        object.set_bottom_offset(BOTTOM as f64);
        object.commit();
        Some(Shown { radius, object, _pool: pool, _tiles: tiles })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shadow_is_outside_the_window_and_its_edges_join_the_corners() {
        let p = picture(16);
        let at = |x: usize, y: usize| p.alpha[y * p.width + x];
        let [x, y, w, h] = p.tiles[1];
        // faint at the far corner, nothing under the window
        assert_eq!(at(x, y), 0);
        assert_eq!(at(x + w - 1, y + h - 1), 0);
        // darker below the window than above it
        let [bx, by, _, _] = p.tiles[6];
        let [tx, ty, _, th] = p.tiles[2];
        assert!(at(bx, by) > at(tx, ty + th - 1));
        // where a corner meets the top edge, both are the same
        for row in 0..th {
            assert!(at(x + w - 1, y + row).abs_diff(at(tx, ty + row)) <= 1);
        }
    }
}

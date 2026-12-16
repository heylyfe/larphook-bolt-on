// SPDX-License-Identifier: GPL-3.0-or-later
//! Optic zoom for the camera FOV hook.
//!
//! GTA VI 1.0.2.1 has no verified `CWeaponInfo` zoom/FOV field. The real
//! visible path is the camera frame's vertical FOV at `+0x50`, which the game
//! copies each tick and applies to the render viewport. The camera hook
//! (`hooks::hook_camera_fov`) reads that FOV and narrows it while the game is
//! aiming (the game's own aimed FOV is below `AIM_FOV_MAX`) and an optic with
//! a zoom above 1.0 is fitted. The title's own camera frame is not written, so
//! the change does not compound and stock returns as soon as the optic is
//! removed or the mod is off.

use std::sync::atomic::{AtomicU32, Ordering};

/// The game's normal gameplay FOV is about 50 degrees vertical (third person
/// on foot) and 54 first person; aiming is about 35 and a scope about 20.
/// Values at or below this are treated as aimed. First-person vehicle FOV is
/// about 43, so it stays outside this range.
pub const AIM_FOV_MAX: f32 = 42.0;
/// Lowest FOV treated as an aimed view; smaller values are left alone.
pub const AIM_FOV_MIN: f32 = 5.0;
/// The zoomed FOV never goes below this many degrees.
pub const MIN_ZOOM_FOV: f32 = 6.0;
/// Largest optic zoom accepted from config.
pub const MAX_ZOOM: f32 = 8.0;

static ZOOM_BITS: AtomicU32 = AtomicU32::new(0x3F80_0000); // 1.0f32

/// Clamp an optic zoom to the safe range. Non-finite values become 1.0.
pub fn clamp_zoom(factor: f32) -> f32 {
    if factor.is_finite() {
        factor.clamp(1.0, MAX_ZOOM)
    } else {
        1.0
    }
}

/// Set the live optic zoom used by the camera hook. 1.0 leaves FOV unchanged.
pub fn set_zoom(factor: f32) {
    ZOOM_BITS.store(clamp_zoom(factor).to_bits(), Ordering::Release);
}

/// Current live optic zoom.
pub fn zoom() -> f32 {
    f32::from_bits(ZOOM_BITS.load(Ordering::Acquire))
}

/// Apply `zoom` to one camera frame FOV. Only an aimed FOV is narrowed; hip
/// FOV, cutscene FOV above `AIM_FOV_MAX`, invalid values and zoom <= 1.0 are
/// returned unchanged. The result is never wider than the input.
pub fn zoomed_fov(fov: f32, zoom: f32) -> f32 {
    let zoom = clamp_zoom(zoom);
    if zoom <= 1.0 || !fov.is_finite() || !(AIM_FOV_MIN..=AIM_FOV_MAX).contains(&fov) {
        return fov;
    }
    let target = (fov / zoom).max(MIN_ZOOM_FOV);
    if target < fov {
        target
    } else {
        fov
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aimed_fov_is_narrowed_by_the_optic_zoom() {
        assert!((zoomed_fov(35.0, 1.2) - 29.166_666).abs() < 0.001);
        assert!((zoomed_fov(35.0, 2.0) - 17.5).abs() < 0.001);
        assert!((zoomed_fov(35.0, 4.0) - 8.75).abs() < 0.001);
    }

    #[test]
    fn hip_and_vehicle_fov_are_left_alone() {
        assert_eq!(zoomed_fov(50.0, 4.0), 50.0);
        assert_eq!(zoomed_fov(43.0, 4.0), 43.0);
        assert_eq!(zoomed_fov(42.1, 4.0), 42.1);
    }

    #[test]
    fn zoom_never_widens_and_has_a_floor() {
        assert_eq!(zoomed_fov(35.0, 1.0), 35.0);
        assert_eq!(zoomed_fov(35.0, 0.5), 35.0);
        assert_eq!(zoomed_fov(35.0, f32::NAN), 35.0);
        assert_eq!(zoomed_fov(35.0, 100.0), MIN_ZOOM_FOV);
        assert_eq!(zoomed_fov(4.0, 4.0), 4.0);
        assert!(zoomed_fov(f32::NAN, 4.0).is_nan());
    }

    #[test]
    fn live_zoom_is_clamped_and_resets_to_one() {
        set_zoom(2.0);
        assert_eq!(zoom(), 2.0);
        set_zoom(100.0);
        assert_eq!(zoom(), MAX_ZOOM);
        set_zoom(f32::INFINITY);
        assert_eq!(zoom(), 1.0);
        set_zoom(1.0);
        assert_eq!(zoom(), 1.0);
    }
}

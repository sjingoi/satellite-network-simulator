use kiss3d::{camera::OrbitCamera3d, color::{BLUE, GREEN, LIME_GREEN, RED, YELLOW}, glamx::{Quat, Vec3}, scene::SceneNode3d, window::Window};
use std::{f64::consts::{PI, TAU}, path::Path, sync::atomic::{AtomicBool, AtomicU64, Ordering}};

use crate::{constellation::Constellation, orbits::Planet, topology::{Topology}};

const SCALE: f64 = 1e7;

// Simulation time in seconds, stored as f64 bits (0u64 == 0.0f64).
static TIME_ELAPSED: AtomicU64 = AtomicU64::new(0);

pub fn time_elapsed() -> f64 {
    f64::from_bits(TIME_ELAPSED.load(Ordering::Relaxed))
}

pub fn set_time_elapsed(t: f64) {
    TIME_ELAPSED.store(t.to_bits(), Ordering::Relaxed);
}

// Simulated seconds per wall-clock second, stored as f64 bits. ns-3 reads it on every
// sync and paces itself to match, so changing it (e.g. from a GUI) changes the speed.
// <= 0 pauses the simulation.
static TIME_SCALE: AtomicU64 = AtomicU64::new(0x3FF0_0000_0000_0000); // 1.0f64

pub fn time_scale() -> f64 {
    f64::from_bits(TIME_SCALE.load(Ordering::Relaxed))
}

pub fn set_time_scale(scale: f64) {
    TIME_SCALE.store(scale.to_bits(), Ordering::Relaxed);
}

// Set from another thread to make the render loop exit and close the window.
static STOP_REQUESTED: AtomicBool = AtomicBool::new(false);

pub fn request_stop() {
    STOP_REQUESTED.store(true, Ordering::Relaxed);
}

/// Time is driven externally through `set_time_elapsed` (ns-3 syncs it every pacer tick).
pub fn visualize(constellation: &Constellation<'_>, earth: &Planet, topology: &Topology) {
    kiss3d::pollster::block_on(visualize_async(constellation, earth, topology));
}

async fn visualize_async(constellation: &Constellation<'_>, earth: &Planet, topology: &Topology) {

    let ellipses = constellation.render_ellipses(SCALE);

    // Plot
    let mut window = Window::new("Orbit shape").await;
    window.set_ambient(1.0);
    // Start at an angle: with Z as the up axis, an eye directly on +Z would be
    // looking straight down the rotation axis (a degenerate view).
    
    let mut camera = OrbitCamera3d::new_with_frustum(PI as f32 / 4.0, 0.01, 1000.0, Vec3::new(20.0, -20.0, 15.0), Vec3::ZERO);
    // Make Z "up" so dragging left/right spins the view around the Z axis.
    camera.set_up_axis(Vec3::Z);
    let mut scene = SceneNode3d::empty();

    // kiss3d's sphere has its poles on Y, with the image's top row (north) at -Y.
    // Rotating -90° about X sends -Y to +Z, so north points up the Z axis.
    let earth_base_rot = Quat::from_axis_angle(Vec3::X, -std::f32::consts::FRAC_PI_2);
    let mut earth_sphere = scene.add_sphere((earth.radius / SCALE) as f32)
        .set_texture_from_file(Path::new("assets/EarthColorMap-4k.jpg"), "earth")
        .set_rotation(earth_base_rot);

    // Axis lines run from -AXIS_LEN to +AXIS_LEN; long enough to reach past the orbit.
    let axis_len: f32 = 150.0;
    let axes = [
        (Vec3::X, RED),
        (Vec3::Y, GREEN),
        (Vec3::Z, BLUE),
    ];

    STOP_REQUESTED.store(false, Ordering::Relaxed);

    while !STOP_REQUESTED.load(Ordering::Relaxed) && window.render_3d(&mut scene, &mut camera).await {
        // Lines only last one frame, so redraw every frame.
        for (dir, color) in axes {
            window.draw_line(-dir * axis_len, dir * axis_len, color, 0.5, false);
        }

        for ellipse in &ellipses {
            window.draw_polyline(ellipse);
        }

        for (start, end) in topology.links(&constellation, time_elapsed()) {
            let start = start / SCALE;
            let end = end / SCALE;
            window.draw_line(
                Vec3::new(start.x as f32, start.y as f32, start.z as f32),
                Vec3::new(end.x as f32, end.y as f32, end.z as f32),
                LIME_GREEN,
                0.5,
                false,
            );
        }

        window.draw_point(Vec3 { x: (1.2e7 / SCALE) as f32, y: 0.0, z: 0.0 }, RED, 8.0);

        for (_, sat_pos) in constellation.positions(time_elapsed()) {
            let sat_pos = sat_pos / SCALE;
            window.draw_point(Vec3::new(sat_pos.x as f32, sat_pos.y as f32, sat_pos.z as f32), YELLOW, 6.0);
        }

        // Spin about the world Z (polar) axis: one full turn per sidereal day.
        // Wrap in f64 before casting so the angle keeps f32 precision over long runs.
        let spin = (TAU * time_elapsed() / earth.sr_day).rem_euclid(TAU) as f32;
        earth_sphere.set_rotation(Quat::from_axis_angle(Vec3::Z, spin) * earth_base_rot);
    }
    
}

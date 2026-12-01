use glam::{DAffine3, DVec3};
use kiss3d::{camera::OrbitCamera3d, color::{BLUE, GRAY, GREEN, LIME_GREEN, RED, YELLOW}, glamx::{Quat, Vec3}, renderer::Polyline3d, scene::SceneNode3d, window::Window};
use std::{collections::{BTreeMap, HashMap, HashSet}, f64::consts::{PI, TAU}, path::Path, sync::{Mutex, atomic::{AtomicBool, AtomicU64, Ordering}}};

use crate::{constellation::{Address, Constellation, SatelliteGroup}, orbits::Planet, topology::Topology, utils::VecDVec3Ext};

const SCALE: f64 = 1e7; // Scale of the visualizer
const ORBIT_SAMPLES: u32 = 100; // Number of samples to use when drawing an orbit

// Simulation time in seconds. This value is set by the network simulator so that the visualizer represents the simulator state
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

// Directed links currently carrying a packet, with how many transmissions are in flight on each.
// Written by ns-3 through `set_link_active`/`set_link_inactive`, read by the render loop.
static ACTIVE_LINKS: Mutex<BTreeMap<(Address, Address), u32>> = Mutex::new(BTreeMap::new());

pub fn set_link_active(source: Address, destination: Address) {
    *ACTIVE_LINKS.lock().unwrap().entry((source, destination)).or_insert(0) += 1;
}

pub fn set_link_inactive(source: Address, destination: Address) {
    let mut links = ACTIVE_LINKS.lock().unwrap();
    if let Some(count) = links.get_mut(&(source, destination)) {
        *count -= 1;
        if *count == 0 {
            links.remove(&(source, destination));
        }
    }
}

fn active_links() -> HashSet<(Address, Address)> {
    ACTIVE_LINKS.lock().unwrap().keys().copied().collect()
}

// Set from another thread to make the render loop exit and close the window.
static STOP_REQUESTED: AtomicBool = AtomicBool::new(false);

pub fn request_stop() {
    STOP_REQUESTED.store(true, Ordering::Relaxed);
}

/// Something that can draw itself into the window. Called once per frame.
/// Lines and points only last one frame, so `render` must redraw everything each time.
pub trait Visual {
    fn render(&self, window: &mut Window, time_sec: f64);
}

fn to_render(p: DVec3) -> Vec3 {
    let p = p / SCALE;
    Vec3::new(p.x as f32, p.y as f32, p.z as f32)
}

struct Axes {
    len: f32,
}

impl Visual for Axes {
    fn render(&self, window: &mut Window, _time_sec: f64) {
        for (dir, color) in [(Vec3::X, RED), (Vec3::Y, GREEN), (Vec3::Z, BLUE)] {
            window.draw_line(-dir * self.len, dir * self.len, color, 0.5, false);
        }
        window.draw_point(to_render(DVec3::new(1.2e7, 0.0, 0.0)), RED, 8.0);
    }
}

/// The group's orbit ellipse and its satellites.
impl Visual for SatelliteGroup<'_> {
    fn render(&self, window: &mut Window, time_sec: f64) {
        let mut verts = self.orbit.params
            .generate_points(ORBIT_SAMPLES)
            .transform(DAffine3::from_scale(DVec3::splat(1.0 / SCALE)))
            .to_f32();
        verts.push(verts[0]);
        window.draw_polyline(
            &Polyline3d::new(verts)
                .with_color(GRAY)
                .with_width(0.25)
                .with_perspective(false),
        );

        for satellite in &self.satellites {
            window.draw_point(to_render(satellite.position(&self.orbit, time_sec)), YELLOW, 6.0);
        }
    }
}

impl Visual for Constellation<'_> {
    fn render(&self, window: &mut Window, time_sec: f64) {
        for group in &self.groups {
            group.render(window, time_sec);
        }
    }
}

/// The links of the topology in effect at the current time, drawn between the current
/// positions of the satellites they connect. `topologies[i]` covers `[i * interval, (i + 1) * interval)`.
struct Links<'a, 'p> {
    planet: &'a Planet,
    topologies: &'a [Topology],
    interval: f64,
    constellation: &'a Constellation<'p>,
}

impl Visual for Links<'_, '_> {
    fn render(&self, window: &mut Window, time_sec: f64) {
        // Past the last snapshot, keep showing the last one.
        let i = ((time_sec / self.interval) as usize).min(self.topologies.len() - 1);
        let positions: HashMap<_, _> = self.constellation.all_positions(self.planet, time_sec).collect();
        let active = active_links();

        // Every link is drawn; links carrying a packet (in either direction) are red.
        for (&from, neighbors) in &self.topologies[i].neighbors {
            for link in neighbors {
                if from < link.to {
                    let is_active = active.contains(&(from, link.to)) || active.contains(&(link.to, from));
                    let color = if is_active { RED } else { GRAY };
                    let width = if is_active {2.0} else {0.5};
                    window.draw_line(to_render(positions[&from]), to_render(positions[&link.to]), color, width, false);
                }
            }
        }
    }
}

/// Ground stations, drawn at their current position on the rotating planet.
struct Stations<'a, 'p> {
    planet: &'a Planet,
    constellation: &'a Constellation<'p>,
}

impl Visual for Stations<'_, '_> {
    fn render(&self, window: &mut Window, time_sec: f64) {
        for (_, position) in self.constellation.station_positions(self.planet, time_sec) {
            window.draw_point(to_render(position), RED, 10.0);
        }
    }
}

/// Time is driven externally through `set_time_elapsed` (ns-3 syncs it every pacer tick).
/// `topologies[i]` is the topology from `i * topology_interval` seconds onwards.
pub fn visualize(constellation: &Constellation<'_>, planet: &Planet, topologies: &[Topology], topology_interval: f64) {
    kiss3d::pollster::block_on(visualize_async(constellation, planet, topologies, topology_interval));
}

async fn visualize_async(constellation: &Constellation<'_>, planet: &Planet, topologies: &[Topology], topology_interval: f64) {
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
    let planet_base_rot = Quat::from_axis_angle(Vec3::X, -std::f32::consts::FRAC_PI_2);
    let mut planet_sphere = scene.add_sphere((planet.radius / SCALE) as f32)
        .set_texture_from_file(Path::new("assets/EarthColorMap-2k.jpg"), "earth")
        .set_rotation(planet_base_rot);

    let axes = Axes { len: 150.0 };
    let links = Links { planet, topologies, interval: topology_interval, constellation };
    let stations = Stations { planet, constellation };
    let visuals: [&dyn Visual; 4] = [&axes, &links, constellation, &stations];

    STOP_REQUESTED.store(false, Ordering::Relaxed);

    while !STOP_REQUESTED.load(Ordering::Relaxed) && window.render_3d(&mut scene, &mut camera).await {
        let time = time_elapsed();
        for visual in visuals {
            visual.render(&mut window, time);
        }

        // Spin about the world Z (polar) axis: one full turn per sidereal day.
        // Wrap in f64 before casting so the angle keeps f32 precision over long runs.
        let spin = (TAU * time / planet.sr_day).rem_euclid(TAU) as f32;
        planet_sphere.set_rotation(Quat::from_axis_angle(Vec3::Z, spin) * planet_base_rot);
    }
}

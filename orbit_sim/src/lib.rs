use crate::{constellation::{Address, Constellation}, 
    orbits::{Planet}
};

use std::sync::OnceLock;

mod orbits;
mod utils;
mod visualizer;
mod constellation;
mod topology;

pub const NUM_GROUPS: u8 = 32;
pub const NUM_SAT_PER_GROUP: u8 = 64;
const SPEED_OF_LIGHT: f64 = 299_792_458.0;

static EARTH: Planet = Planet {
    mass: 5.9722e24,
    radius: 6.371e6,
    sr_day: 8.6164091e4,
};

static CONSTELLATION: OnceLock<Constellation<'static>> = OnceLock::new();

fn constellation() -> &'static Constellation<'static> {
    CONSTELLATION.get_or_init(|| {
        Constellation::new(&EARTH, NUM_GROUPS, NUM_SAT_PER_GROUP)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn start_visualizer() {
    visualizer::visualize(constellation(), &EARTH);
}

#[unsafe(no_mangle)]
pub extern "C" fn set_visualizer_time(_time_s: f64) {
    // Its possible that we let NS3 control time for the simulator, and have it tell the visualizer
    // the current time. The visualizer will continue to run even without NS3 telling it the time by just
    // running the simulation the way it already does.
}

/// One-way latency (ms) of the direct link from `source` to `target` at `time_s` (seconds).
/// The two nodes must be neighbours.
#[unsafe(no_mangle)]
pub extern "C" fn sim_latency_ms(source: Address, target: Address, time_s: f64) -> f64 {
    let constellation = constellation();
    let (source_satellite, source_orbit) = constellation
        .get_satellite_and_orbit_by_address(source)
        .expect("source address not found in constellation");
    let (target_satellite, target_orbit) = constellation
        .get_satellite_and_orbit_by_address(target)
        .expect("target address not found in constellation");

    let source_position = source_satellite.position(source_orbit, time_s);
    let target_position = target_satellite.position(target_orbit, time_s);

    let distance_m = source_position.distance(target_position);
    distance_m / SPEED_OF_LIGHT * 1000.0
}

/// Packet loss of the direct link from `source` to `target` at `time_s` (seconds),
/// as a fraction from 0.0 (no loss) to 1.0 (all lost). The two nodes must be neighbours.
#[unsafe(no_mangle)]
pub extern "C" fn sim_packet_loss(_source: Address, _target: Address, _time_s: f64) -> f64 {
    0.0 // no loss
}

/// Returns the neighbour of `node` that a packet headed for `dest` should be forwarded to at `time_s` (seconds).
#[unsafe(no_mangle)]
pub extern "C" fn next_hop(_node: Address, _dest: Address, _time_s: f64) -> Address {
    // Forward to a random node
    let group = rand::random_range(0..NUM_GROUPS);
    let sat = rand::random_range(0..NUM_SAT_PER_GROUP);

    u32::from_be_bytes([0, 0, group, sat])
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn get_all_nodes(out: *mut Address, capacity: usize) -> usize {
    // Hardcoded stub: three nodes.
    const ADDRESSES: [Address; 3] = [
        u32::from_be_bytes([0, 0, 0, 0]),
        u32::from_be_bytes([0, 0, 0, 1]),
        u32::from_be_bytes([0, 0, 1, 0]),
    ];

    if !out.is_null() {
        let n = capacity.min(ADDRESSES.len());
        unsafe { std::ptr::copy_nonoverlapping(ADDRESSES.as_ptr(), out, n) };
    }

    ADDRESSES.len()
}

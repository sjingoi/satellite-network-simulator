use crate::{
    constellation::{Address, Constellation, Station},
    orbits::Planet,
};

use std::sync::OnceLock;

mod constellation;
mod orbits;
mod topology;
mod utils;
mod visualizer;

pub const NUM_GROUPS: u8 = 32;
pub const NUM_SAT_PER_GROUP: u8 = 64;
const C: f64 = 299_792_458.0;

static EARTH: Planet = Planet {
    mass: 5.9722e24,
    radius: 6.371e6,
    sr_day: 8.6164091e4,
};

static STATIONS: [Station; 4] = [
    // UTSC
    Station {
        address: 0x0001_0000,
        latitude: 43.784423,
        longtitude: -79.187419,
    },
    // Philippines
    Station {
        address: 0x0001_0001,
        latitude: 14.599512,
        longtitude: 120.984220,
    },
    // Romania
    Station {
        address: 0x0001_0002,
        latitude: 44.426767,
        longtitude: 26.102538,
    },
    // Sri Lanka
    Station {
        address: 0x0001_0003,
        latitude: 6.894070,
        longtitude: 79.902481,
    },
];

static CONSTELLATION: OnceLock<Constellation<'static>> = OnceLock::new();

fn constellation() -> &'static Constellation<'static> {
    CONSTELLATION.get_or_init(|| {
        Constellation::new(&EARTH, STATIONS.to_vec(), NUM_GROUPS, NUM_SAT_PER_GROUP)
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
    distance_m / C * 1000.0
}

/// Packet loss of the direct link from `source` to `target` at `time_s` (seconds),
/// as a fraction from 0.0 (no loss) to 1.0 (all lost). The two nodes must be neighbours.
#[unsafe(no_mangle)]
pub extern "C" fn sim_packet_loss(_source: Address, _target: Address, _time_s: f64) -> f64 {
    0.0 // no loss
}

/// Returns the neighbour of `node` that a packet headed for `dest` should be forwarded to at `time_s` (seconds).
#[unsafe(no_mangle)]
pub extern "C" fn next_hop(node: Address, dest: Address, _time_s: f64) -> Address {
    // Temporary static forwarding table for the topology:
    //
    //   1.0 ------- 0.0 -------- 0.1
    //
    // Entries are (node, dest) -> next hop.
    const A: Address = u32::from_be_bytes([67, 0, 1, 0]);
    const B: Address = u32::from_be_bytes([67, 0, 0, 0]);
    const C: Address = u32::from_be_bytes([67, 0, 0, 1]);
    const STATIC_TABLE: [(Address, Address, Address); 6] = [
        // node  dest   next hop
        (A, B, B),
        (A, C, B),
        (B, A, A),
        (B, C, C),
        (C, B, B),
        (C, A, B),
    ];

    STATIC_TABLE
        .iter()
        .find(|&&(n, d, _)| n == node && d == dest)
        .map(|&(_, _, hop)| hop)
        // No entry (e.g. dest == node, or unknown node): send straight to the destination.
        .unwrap_or(dest)
}

/// Prints the routing table of `node` at `time_s` (seconds) to stdout.
#[unsafe(no_mangle)]
pub extern "C" fn print_routing_table(_node: Address, _time_s: f64) {
    println!("Routing Table");
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn get_all_nodes(out: *mut Address, capacity: usize) -> usize {
    // Hardcoded stub: three nodes.
    const ADDRESSES: [Address; 3] = [
        u32::from_be_bytes([67, 0, 0, 0]),
        u32::from_be_bytes([67, 0, 0, 1]),
        u32::from_be_bytes([67, 0, 1, 0]),
    ];

    if !out.is_null() {
        let n = capacity.min(ADDRESSES.len());
        unsafe { std::ptr::copy_nonoverlapping(ADDRESSES.as_ptr(), out, n) };
    }

    ADDRESSES.len()
}

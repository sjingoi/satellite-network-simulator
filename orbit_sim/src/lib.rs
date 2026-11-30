use crate::{constellation::{Address, Constellation}, orbits::Planet, topology::{ForwardingTableCollection, Topology}, visualizer::{NUM_GROUPS, NUM_SAT_PER_GROUP}};

mod orbits;
mod utils;
mod visualizer;
mod constellation;
mod topology;

use std::sync::OnceLock;

static TOPO_OVER_TIME: OnceLock<Vec<Topology>> = OnceLock::new();
static FORWARD_TABLES_OVER_TIME: OnceLock<Vec<ForwardingTableCollection>> = OnceLock::new();
/// Time (s) between consecutive forwarding tables. Set once by `init`.
static FORWARDING_TABLE_INTERVAL: OnceLock<f64> = OnceLock::new();
static CONSTELLATION: OnceLock<Constellation<'static>> = OnceLock::new();

static EARTH: Planet = Planet {
        mass: 5.9722e24,
        radius: 6.371e6,
        sr_day: 8.6164091e4,
    };

#[unsafe(no_mangle)]
pub extern "C" fn init_sim(total_sim_time: f64, forwaring_table_interval: f64) {
    let forwaring_table_interval = *FORWARDING_TABLE_INTERVAL.get_or_init(|| forwaring_table_interval);
    let n_forward_tables = (total_sim_time / forwaring_table_interval) as u32 + 1;
    let constellation = CONSTELLATION.get_or_init(|| Constellation::new(&EARTH, NUM_GROUPS, NUM_SAT_PER_GROUP));

    // Construct topology
    let topo_over_time = TOPO_OVER_TIME.get_or_init(|| {
        (0..n_forward_tables)
            .map(|i| i as f64 * forwaring_table_interval)
            .map(|time| constellation.topology(time, 100_000.0, 400_000.0, 3))
            .collect()
    });

    // Construct forwarding tables from topology
    FORWARD_TABLES_OVER_TIME.get_or_init(|| {
        topo_over_time
            .iter()
            .map(|topo| topo.shortest_path_forwarding())
            .collect()
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn start_visualizer() {
    visualizer::visualize();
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
pub extern "C" fn sim_latency_ms(_source: Address, _target: Address, _time_s: f64) -> f64 {
    0.0 // 0ms
}

/// Packet loss of the direct link from `source` to `target` at `time_s` (seconds),
/// as a fraction from 0.0 (no loss) to 1.0 (all lost). The two nodes must be neighbours.
#[unsafe(no_mangle)]
pub extern "C" fn sim_packet_loss(_source: Address, _target: Address, _time_s: f64) -> f64 {
    0.0 // no loss
}

/// Returns the neighbour of `node` that a packet headed for `dest` should be forwarded to at `time_s` (seconds).
#[unsafe(no_mangle)]
pub extern "C" fn next_hop(node: Address, dest: Address, time_s: f64) -> Address {
    let time_interval = FORWARDING_TABLE_INTERVAL.get().expect("Init was not called before using lib function").clone();
    let f_table_i = (time_s / time_interval) as usize;
    
    let forward_tables_at_time = FORWARD_TABLES_OVER_TIME
        .get()
        .unwrap()
        .get(f_table_i)
        .expect("Time out of bounds");

    println!("Node: {node} dest: {dest} time: {time_s}");
    println!("{:#?}", forward_tables_at_time);
    let forward_table = forward_tables_at_time
        .get(&node)
        .expect("Could not find node in forwarding table");

    let next_hop = forward_table
        .get(&dest)
        .unwrap_or(&dest)
        .clone();

    next_hop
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

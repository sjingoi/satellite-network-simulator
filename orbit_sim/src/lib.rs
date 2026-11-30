use std::{process::exit, sync::{Mutex, OnceLock}, thread::{self, JoinHandle}};

use crate::{
    constellation::{Address, Constellation},
    orbits::Planet,
    topology::{ForwardingTableCollection, ForwardingTableExt, Topology}, 
};

mod orbits;
mod utils;
mod visualizer;
mod constellation;
mod topology;

const C: f64 = 299_792_458.0;

pub const NUM_GROUPS: u8 = 16;
pub const NUM_SAT_PER_GROUP: u8 = 32;
pub const MAX_RANGE_METRES: f64 = 1400_000.0;
pub const MIN_RANGE_METRES: f64 = 100_000.0;
const MAX_SAT_NEIGHBORS: usize = 4;

static CONSTELLATION: OnceLock<Constellation<'static>> = OnceLock::new();

static TOPO_OVER_TIME: OnceLock<Vec<Topology>> = OnceLock::new();
static FORWARD_TABLES_OVER_TIME: OnceLock<Vec<ForwardingTableCollection>> = OnceLock::new();
static FORWARDING_TABLE_INTERVAL: OnceLock<f64> = OnceLock::new();
static VISUALIZER_THREAD: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);

static EARTH: Planet = Planet {
    mass: 5.9722e24,
    radius: 6.371e6,
    sr_day: 8.6164091e4,
};

#[unsafe(no_mangle)]
pub extern "C" fn init_sim(total_sim_time: f64, forwaring_table_interval: f64) {
    let interval = *FORWARDING_TABLE_INTERVAL.get_or_init(|| forwaring_table_interval);
    let n_forward_tables = (total_sim_time / interval) as u32 + 1;
    let constellation = CONSTELLATION.get_or_init(|| Constellation::new(&EARTH, NUM_GROUPS, NUM_SAT_PER_GROUP));

    // Construct topology
    let topo_over_time = TOPO_OVER_TIME.get_or_init(|| {
        (0..n_forward_tables)
            .map(|i: u32| i as f64 * interval)
            .map(|time| {
                let topo = constellation.topology(time + interval / 2.0, MIN_RANGE_METRES, MAX_RANGE_METRES, MAX_SAT_NEIGHBORS);
                if !topo.all_nodes_reachable() {
                    println!("Topology has disconnected nodes.");
                    exit(-1);
                }
                topo
            })
            .collect()
    });

    // Construct forwarding tables from topology
    FORWARD_TABLES_OVER_TIME.get_or_init(|| {
        topo_over_time
            .iter()
            .enumerate()
            .map(|(i, topo)| {
                let t = i as f64 * forwaring_table_interval;
                println!("Calculating tables for time {t}");
                topo.shortest_path_forwarding()
            })
            .collect()
    });
}

#[unsafe(no_mangle)]
/// Starts the visualizer on its own thread and returns immediately.
/// Its time comes from `sync_visualizer_time`. Calling it again while the visualizer is already running does nothing.
pub extern "C" fn start_visualizer() {
    let constellation = CONSTELLATION
        .get()
        .expect("Init was not called before using lib function");
    let topologies = TOPO_OVER_TIME
        .get()
        .expect("Init was not called before using lib function");
    let topology_interval = *FORWARDING_TABLE_INTERVAL
        .get()
        .expect("Init was not called before using lib function");

    let mut handle = VISUALIZER_THREAD.lock().unwrap();
    if handle.is_none() {
        *handle = Some(
            thread::Builder::new()
                .name("visualizer".into())
                .spawn(move || visualizer::visualize(constellation, &EARTH, topologies, topology_interval))
                .expect("Failed to spawn visualizer thread"),
        );
    }
}

/// Closes the visualizer window and waits for its thread to finish.
/// Call before the program exits: letting the process exit while the window is
/// still rendering crashes during teardown. Does nothing if it isn't running.
#[unsafe(no_mangle)]
pub extern "C" fn stop_visualizer() {
    if let Some(handle) = VISUALIZER_THREAD.lock().unwrap().take() {
        visualizer::request_stop();
        let _ = handle.join();
    }
}

/// Sets the simulation time (seconds) shown by the visualizer and returns the current
/// time scale (simulated seconds per wall-clock second). ns-3 calls this every pacer
/// tick and paces itself to the returned value; <= 0 means paused.
#[unsafe(no_mangle)]
pub extern "C" fn sync_visualizer_time(time_s: f64) -> f64 {
    visualizer::set_time_elapsed(time_s);
    visualizer::time_scale()
}

/// Sets the time scale returned by `sync_visualizer_time`
/// (1.0 = real time, 10.0 = 10x faster, <= 0 = paused).
#[unsafe(no_mangle)]
pub extern "C" fn set_time_scale(scale: f64) {
    visualizer::set_time_scale(scale);
}

/// One-way latency (ms) of the direct link from `source` to `target` at `time_s` (seconds).
/// The two nodes must be neighbours.
#[unsafe(no_mangle)]
pub extern "C" fn sim_latency_ms(source: Address, target: Address, time_s: f64) -> f64 {
    let constellation = CONSTELLATION
        .get()
        .expect("Init was not called before using lib function");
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
pub extern "C" fn next_hop(node: Address, dest: Address, time_s: f64) -> Address {
    let time_interval = FORWARDING_TABLE_INTERVAL.get().expect("Init was not called before using lib function").clone();
    let f_table_i = (time_s / time_interval) as usize;
    
    let forward_tables_at_time = FORWARD_TABLES_OVER_TIME
        .get()
        .unwrap()
        .get(f_table_i)
        .expect("Time out of bounds");

    let forward_table = forward_tables_at_time
        .get(&node)
        .expect("Could not find node in forwarding table");
    // println!("Node: {node} Dest: {dest}");
    // forward_table.print();
    let next_hop = forward_table
        .get(&dest)
        .expect("Could not find entry in routing table for packet.")
        .clone();

    next_hop
}

/// Prints the routing table of `node` at `time_s` (seconds) to stdout.
#[unsafe(no_mangle)]
pub extern "C" fn print_routing_table(node: Address, time_s: f64) {
    let time_interval = *FORWARDING_TABLE_INTERVAL.get().expect("Init was not called before using lib function");
    let f_table_i = (time_s / time_interval) as usize;

    let forward_table = FORWARD_TABLES_OVER_TIME
        .get()
        .expect("Init was not called before using lib function")
        .get(f_table_i)
        .expect("Time out of bounds")
        .get(&node)
        .expect("Could not find node in forwarding table");

    println!(
        "Routing table for {} at t={:.3}s (table #{}, {} entries)",
        std::net::Ipv4Addr::from(node),
        time_s,
        f_table_i,
        forward_table.len()
    );
    forward_table.print();
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn get_all_nodes(out: *mut Address, capacity: usize) -> usize {
    let constellation = CONSTELLATION
        .get()
        .expect("Init was not called before using lib function");

    let mut count = 0;
    for (i, (_, satellite)) in constellation.satellites().enumerate() {
        if !out.is_null() && i < capacity {
            unsafe { out.add(i).write(satellite.address) };
        }
        count += 1;
    }

    count
}

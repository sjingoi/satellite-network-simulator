use std::{
    fs::{self, File},
    io::{BufRead, BufReader, BufWriter, Write},
    path::Path,
    process::exit,
    sync::{Mutex, OnceLock},
    thread::{self, JoinHandle},
};

use crate::{
    constellation::{Address, Constellation, ConstellationParams, Station},
    orbits::Planet,
    topology::{ForwardingTableCollection, ForwardingTableExt, TopoParams, Topology},
};

mod constellation;
mod orbits;
mod topology;
mod utils;
mod visualizer;

const C: f64 = 299_792_458.0;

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

#[unsafe(no_mangle)]
pub extern "C" fn init_sim(
    total_sim_time: f64,
    forwaring_table_interval: f64,
    constellation_params: ConstellationParams,
    topo_params: TopoParams,
) {
    let interval = *FORWARDING_TABLE_INTERVAL.get_or_init(|| forwaring_table_interval);
    let n_forward_tables = (total_sim_time / interval) as u32 + 1;
    let constellation = CONSTELLATION.get_or_init(|| Constellation::new(&EARTH, STATIONS.to_vec(), &constellation_params));

    // Construct topology
    let topo_over_time = TOPO_OVER_TIME.get_or_init(|| {
        (0..n_forward_tables)
            .map(|i: u32| i as f64 * interval)
            .map(|time| {
                let topo = constellation.topology(&EARTH, time + interval / 2.0, &topo_params);
                if !topo.all_nodes_reachable() {
                    println!("Topology has disconnected nodes.");
                }
                topo
            })
            .collect()
    });

    // Load forwarding tables from a previous run with the same parameters if one exists,
    // otherwise compute them from the topology and export them for next time.
    let path = Path::new(FORWARDING_TABLE_DIR).join(forwarding_table_file_name(
        total_sim_time,
        interval,
        &constellation_params,
        &topo_params,
    ));
    FORWARD_TABLES_OVER_TIME.get_or_init(|| {
        if path.exists() {
            match import_forwarding_tables(&path, interval, n_forward_tables as usize) {
                Ok(tables) => {
                    println!("Loaded forwarding tables from {}", path.display());
                    return tables;
                }
                Err(e) => eprintln!(
                    "Failed to load forwarding tables from {}: {e}. Recalculating.",
                    path.display()
                ),
            }
        }

        let tables: Vec<ForwardingTableCollection> = topo_over_time
            .iter()
            .enumerate()
            .map(|(i, topo)| {
                let t = i as f64 * interval;
                println!("Calculating tables for time {t}");
                topo.shortest_path_forwarding()
            })
            .collect();

        match export_forwarding_tables(&path, &tables, interval) {
            Ok(()) => println!("Wrote forwarding tables to {}", path.display()),
            Err(e) => eprintln!("Failed to write forwarding tables to {}: {e}", path.display()),
        }
        tables
    });
}

/// Directory (relative to the working directory) that forwarding table exports go into.
const FORWARDING_TABLE_DIR: &str = "forwarding_tables";

/// File name that uniquely identifies a forwarding table export by the parameters that produced it.
fn forwarding_table_file_name(
    total_sim_time: f64,
    interval: f64,
    c: &ConstellationParams,
    t: &TopoParams,
) -> String {
    format!(
        "ft_{}x{}_pe{}m_ap{}m_argp{}_inc{}_range{}-{}m_nb{}_sim{}s_int{}s.csv",
        c.num_groups,
        c.num_sat_per_group,
        c.perigee_alt,
        c.apogee_alt,
        c.arg_peri,
        c.inclication,
        t.min_range,
        t.max_range,
        t.max_neighbours,
        total_sim_time,
        interval,
    )
}

/// Reads forwarding tables written by `export_forwarding_tables`. Fails if the file is malformed
/// or doesn't contain exactly `n_tables` tables.
fn import_forwarding_tables(
    path: &Path,
    interval: f64,
    n_tables: usize,
) -> Result<Vec<ForwardingTableCollection>, Box<dyn std::error::Error>> {
    let mut tables = vec![ForwardingTableCollection::new(); n_tables];
    let parse_addr = |s: &str| s.parse::<std::net::Ipv4Addr>().map(Address::from);

    for (line_no, line) in BufReader::new(File::open(path)?).lines().enumerate().skip(1) {
        let line = line?;
        if line.is_empty() {
            continue;
        }
        let bad_line = || format!("malformed line {}: {line:?}", line_no + 1);
        let fields: Vec<&str> = line.split(',').collect();
        let [time, node, dest, hop] = fields[..] else {
            return Err(bad_line().into());
        };
        let i = (time.parse::<f64>()? / interval).round() as usize;
        tables
            .get_mut(i)
            .ok_or_else(|| format!("table time {time}s is out of range ({})", bad_line()))?
            .entry(parse_addr(node)?)
            .or_default()
            .insert(parse_addr(dest)?, parse_addr(hop)?);
    }

    if let Some(i) = tables.iter().position(|t| t.is_empty()) {
        return Err(format!("no entries for table at time {}s", i as f64 * interval).into());
    }
    Ok(tables)
}

/// Writes every forwarding table as CSV rows `time_s,node,dest,next_hop`, sorted by time, node, dest.
fn export_forwarding_tables(
    path: &Path,
    tables: &[ForwardingTableCollection],
    interval: f64,
) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let fmt_addr = |a: Address| std::net::Ipv4Addr::from(a);
    let mut out = BufWriter::new(File::create(path)?);
    writeln!(out, "time_s,node,dest,next_hop")?;
    for (i, collection) in tables.iter().enumerate() {
        let time = i as f64 * interval;
        let mut nodes: Vec<_> = collection.iter().collect();
        nodes.sort_unstable_by_key(|(node, _)| **node);
        for (node, table) in nodes {
            let mut entries: Vec<_> = table.iter().collect();
            entries.sort_unstable_by_key(|(dest, _)| **dest);
            for (dest, hop) in entries {
                writeln!(out, "{time},{},{},{}", fmt_addr(*node), fmt_addr(*dest), fmt_addr(*hop))?;
            }
        }
    }
    out.flush()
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
    let source_position = constellation
        .node_position(&EARTH, source, time_s)
        .expect("source address not found in constellation");
    let target_position = constellation
        .node_position(&EARTH, target, time_s)
        .expect("target address not found in constellation");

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
        .unwrap_or(&&u32::from_be_bytes([0, 255, 255, 255]))// Drop packet (send to 0.255.255.255) if there is no entry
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

    let addresses = constellation
        .satellites()
        .map(|(_, satellite)| satellite.address)
        .chain(constellation.stations.iter().map(|station| station.address));

    let mut count = 0;
    for (i, address) in addresses.enumerate() {
        if !out.is_null() && i < capacity {
            unsafe { out.add(i).write(address) };
        }
        count += 1;
    }

    count
}

#[unsafe(no_mangle)]
pub extern "C" fn set_link_active(source: Address, destination: Address) {
    visualizer::set_link_active(source, destination);
}

#[unsafe(no_mangle)]
pub extern "C" fn set_link_inactive(source: Address, destination: Address) {
    visualizer::set_link_inactive(source, destination);
}

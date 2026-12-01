use std::{
    cmp::{Ordering, Reverse},
    collections::{BinaryHeap, HashMap, HashSet},
};

use glam::DVec3;

use crate::{
    constellation::{Address, Constellation},
    orbits::Planet,
};

pub type ForwardingTable = HashMap<Address, Address>;

pub type ForwardingTableCollection = HashMap<Address, ForwardingTable>;

/// Extra methods for `ForwardingTable`. Needed because `ForwardingTable` is a
/// type alias for `HashMap`, which can't have inherent methods added to it.
pub trait ForwardingTableExt {
    /// Prints the table to stdout as `destination -> next hop`, sorted by destination.
    fn print(&self);
}

impl ForwardingTableExt for ForwardingTable {
    fn print(&self) {
        let fmt_addr = |a: Address| std::net::Ipv4Addr::from(a).to_string();

        let mut entries: Vec<(&Address, &Address)> = self.iter().collect();
        entries.sort_unstable_by_key(|(dest, _)| **dest);

        println!("{:<18} {:<18}", "Destination", "Next hop");
        for (dest, hop) in entries {
            println!("{:<18} {:<18}", fmt_addr(*dest), fmt_addr(*hop));
        }
    }
}

/// Path cost wrapped so it can live in a `BinaryHeap`. `f64` is only
/// `PartialOrd` (because of NaN), so ordering is defined via `total_cmp`.
#[derive(Clone, Copy)]
struct Cost(f64);

impl PartialEq for Cost {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Cost {}

impl PartialOrd for Cost {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Cost {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.total_cmp(&other.0)
    }
}

pub struct Link {
    pub to: Address,
    pub cost: f64, // e.g. distance in km, or propagation delay
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct TopoParams {
    /// Maximum link distance (metres).
    pub max_range: f64,
    /// Minimum link distance (metres).
    pub min_range: f64,
    /// Maximum number of links per satellite.
    pub max_neighbours: usize,
}

pub struct Topology {
    pub neighbors: HashMap<Address, Vec<Link>>,
}

impl Topology {
    pub fn links(
        &self,
        planet: &Planet,
        constellation: &Constellation<'_>,
        time_sec: f64,
    ) -> Vec<(DVec3, DVec3)> {
        let positions: HashMap<_, _> = constellation.all_positions(planet, time_sec).collect();

        let mut lines = Vec::new();
        for (&from, neighbors) in &self.neighbors {
            for link in neighbors {
                if from < link.to {
                    lines.push((positions[&from], positions[&link.to]));
                }
            }
        }
        lines
    }

    fn nodes(&self) -> HashSet<Address> {
        self.neighbors.keys().cloned().collect::<HashSet<Address>>()
    }

    /// Dijkstra from `source` using a binary heap.
    /// Returns, for every reachable destination, the first hop out of `source`.
    /// `source` maps to itself.
    fn forward_search(&self, source: Address) -> ForwardingTable {
        // Cheapest cost seen so far for each node (confirmed or not).
        let mut best: HashMap<Address, f64> = HashMap::from([(source, 0.0)]);
        let mut table = ForwardingTable::new();
        // Min-heap of (cost, node, first hop). `BinaryHeap` has no decrease-key,
        // so cheaper paths are pushed as new entries and stale ones are skipped.
        let mut heap = BinaryHeap::from([Reverse((Cost(0.0), source, source))]);

        while let Some(Reverse((Cost(cost), node, first_hop))) = heap.pop() {
            if table.contains_key(&node) {
                continue; // stale entry: already confirmed via a cheaper path
            }
            table.insert(node, first_hop);

            for link in &self.neighbors[&node] {
                let neighbor = link.to;
                if table.contains_key(&neighbor) {
                    continue;
                }
                let new_cost = cost + link.cost;
                // Neighbors of the source are reached directly; everything else
                // goes out the same first hop as the path to `node`.
                let hop = if node == source { neighbor } else { first_hop };

                if best.get(&neighbor).map_or(true, |&existing| new_cost < existing) {
                    best.insert(neighbor, new_cost);
                    heap.push(Reverse((Cost(new_cost), neighbor, hop)));
                }
            }
        }

        table
    }

    pub fn shortest_path_forwarding(&self) -> ForwardingTableCollection {
        self.nodes()
            .into_iter()
            .map(|node| {
                // println!("Calculating fwd table for node {i} / {size}");
                (node, self.forward_search(node))
            })
            .collect()
    }

    /// Links are bidirectional, so if one node can reach every other node,
    /// every node can reach every other node. DFS from an arbitrary start.
    pub fn all_nodes_reachable(&self) -> bool {
        let Some(&start) = self.neighbors.keys().next() else {
            return true;
        };

        let mut visited: HashSet<Address> = HashSet::from([start]);
        let mut stack = vec![start];
        while let Some(node) = stack.pop() {
            for link in &self.neighbors[&node] {
                if visited.insert(link.to) {
                    stack.push(link.to);
                }
            }
        }

        visited.len() == self.neighbors.len()
    }
}


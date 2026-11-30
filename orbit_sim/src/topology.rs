use std::collections::{HashMap, HashSet};

use glam::DVec3;

use crate::constellation::{Address, Constellation};

pub type ForwardingTable = HashMap<Address, Address>;

type ForwardSearchCollection = HashMap<Address, Link>;

pub type ForwardingTableCollection = HashMap<Address, ForwardingTable>;

/// Extra methods for `ForwardSearchCollection`. A trait is needed because
/// inherent `impl` blocks can't be written for a type alias of `HashMap`.
trait ForwardSearchCollectionExt {
    /// Returns the entry with the smallest link weight, or `None` if empty.
    fn min_weight_entry(&self) -> Option<(Address, &Link)>;

    /// Removes and returns the entry with the smallest link weight.
    fn pop_min_weight(&mut self) -> Option<(Address, Link)>;

    /// Returns the path cost from the search's source node to `dest`,
    /// or `None` if `dest` has no entry.
    fn cost(&self, dest: Address) -> Option<f64>;
}

impl ForwardSearchCollectionExt for ForwardSearchCollection {
    fn min_weight_entry(&self) -> Option<(Address, &Link)> {
        self.iter()
            .min_by(|(_, a), (_, b)| a.cost.total_cmp(&b.cost))
            .map(|(&dest, link)| (dest, link))
    }

    fn pop_min_weight(&mut self) -> Option<(Address, Link)> {
        let dest = self.min_weight_entry()?.0;
        self.remove_entry(&dest)
    }

    fn cost(&self, dest: Address) -> Option<f64> {
        self.get(&dest).map(|link| link.cost)
    }
}

pub struct Link {
    pub to: Address,
    pub cost: f64, // e.g. distance in km, or propagation delay
}

pub struct Topology {
    pub neighbors: HashMap<Address, Vec<Link>>,
}

impl Topology {
    pub fn links(&self, constellation: &Constellation<'_>, time_sec: f64) -> Vec<(DVec3, DVec3)> {
        let positions: HashMap<_, _> = constellation
            .groups
            .iter()
            .flat_map(|group| {
                group.satellites.iter().map(move |satellite| {
                    (satellite.address, satellite.position(&group.orbit, time_sec))
                })
            })
            .collect();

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


    fn forward_search(
        &self,
        source: Address,
        mut confirmed: ForwardSearchCollection,
        mut tentative: ForwardSearchCollection,
        next: Address,
    ) -> ForwardingTable {
        let cost_to_next = confirmed.cost(next).unwrap();
        let next_hop_to_next = confirmed[&next].to;

        for link in &self.neighbors[&next] {
            let neighbor = link.to;
            if confirmed.contains_key(&neighbor) {
                continue;
            }
            let cost = cost_to_next + link.cost;
            // Neighbors of the source are reached directly; everything else
            // goes out the same first hop as the path to `next`.
            let next_hop = if next == source { neighbor } else { next_hop_to_next };

            if tentative.cost(neighbor).map_or(true, |existing| cost < existing) {
                tentative.insert(neighbor, Link { to: next_hop, cost });
            }
        }

        // Confirm the cheapest tentative node and continue from it,
        // or stop when there is nothing left to explore.
        match tentative.pop_min_weight() {
            Some((dest, link)) => {
                confirmed.insert(dest, link);
                self.forward_search(source, confirmed, tentative, dest)
            }
            None => confirmed
                .into_iter()
                .map(|(dest, link)| (dest, link.to))
                .collect(),
        }
    }

    pub fn shortest_path_forwarding(&self) -> ForwardingTableCollection {
        self.nodes()
            .into_iter()
            .map(|node| {
                let confirmed = HashMap::from([(node, Link { to: node, cost: 0.0 })]);
                (node, self.forward_search(node, confirmed, HashMap::new(), node))
            })
            .collect()
    }
}

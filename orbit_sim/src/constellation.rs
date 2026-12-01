use std::{
    collections::HashMap, default, f64::consts::{PI, TAU},
};

use glam::DVec3;
use kiss3d::event::Key::A;

use crate::{
    orbits::{Epoch, Orbit, Planet},
    topology::{Link, TopoParams, Topology},
};

pub type Address = u32;

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct ConstellationParams {
    pub num_groups: u8,
    pub num_sat_per_group: u8,
    pub perigee_alt: f64,
    pub apogee_alt: f64,
    pub arg_peri: f64,    // radians
    pub inclication: f64, // radians
}

#[derive(Debug)]
pub struct Satellite {
    pub address: Address,
    pub epoch: Epoch,
}

impl Satellite {
    pub fn position(&self, orbit: &Orbit<'_>, time_sec: f64) -> DVec3 {
        let sec_per_orbit = orbit.period();
        let time_since_epoch_sec = time_sec - self.epoch.time_0;
        let orbits = time_since_epoch_sec / sec_per_orbit;
        let dist_since_epoch_rad = orbits * TAU;
        let dist_since_t0_rad = dist_since_epoch_rad + self.epoch.mean_anomaly;
        let mean_anomaly_pos = dist_since_t0_rad % TAU;
        orbit.params.position(mean_anomaly_pos)
    }
}

#[derive(Clone, Debug)]
pub struct Station {
    pub address: Address,
    pub latitude: f64,
    pub longtitude: f64,
}

impl Station {
    pub fn position(&self, planet: &Planet, time_sec: f64) -> DVec3 {
        let lat = self.latitude.to_radians();
        let long = self.longtitude.to_radians();
        let spin = (TAU * time_sec / planet.sr_day).rem_euclid(TAU);
        let angle = long + PI + spin;
        let (sin_lat, cos_lat) = lat.sin_cos();
        let (sin_angle, cos_angle) = angle.sin_cos();
        DVec3::new(cos_lat * cos_angle, cos_lat * sin_angle, sin_lat) * planet.radius
    }
}

#[derive(Debug)]
pub struct SatelliteGroup<'a> {
    pub orbit: Orbit<'a>,
    pub satellites: Vec<Satellite>,
}

#[derive(Debug)]
pub struct Constellation<'a> {
    pub groups: Vec<SatelliteGroup<'a>>,
    pub stations: Vec<Station>,
}

impl<'a> Constellation<'a> {
    pub fn new(planet: &'a Planet, stations: Vec<Station>, params: &ConstellationParams) -> Self {
        let groups = params.num_groups;
        let sats_per_group = params.num_sat_per_group;
        let groups = (0..groups)
            .map(|group| {
                let orbit = Orbit::new(
                    planet,
                    params.perigee_alt,
                    params.apogee_alt,
                    params.inclication,
                    TAU * group as f64 / groups as f64,
                    params.arg_peri,
                );
                let satellites = (0..sats_per_group)
                    .map(|i| Satellite {
                        address: u32::from_be_bytes([0, 0, group, i]),
                        epoch: Epoch::new(
                            i as f64 / sats_per_group as f64,
                            orbit.period() * TAU * group as f64 / (sats_per_group as f64).powi(2),
                        ),
                    })
                    .collect();
                SatelliteGroup { orbit, satellites }
            })
            .collect();

        Self { groups, stations }
    }

    pub fn get_satellite_and_orbit_by_address(
        &self,
        address: Address,
    ) -> Option<(&Satellite, &Orbit<'a>)> {
        self.groups.iter().find_map(|group| {
            group
                .satellites
                .iter()
                .find(|satellite| satellite.address == address)
                .map(|satellite| (satellite, &group.orbit))
        })
    }

    /// Position at `time_sec` of the satellite or ground station with `address`.
    pub fn node_position(&self, planet: &Planet, address: Address, time_sec: f64) -> Option<DVec3> {
        if let Some((satellite, orbit)) = self.get_satellite_and_orbit_by_address(address) {
            return Some(satellite.position(orbit, time_sec));
        }
        self.stations
            .iter()
            .find(|station| station.address == address)
            .map(|station| station.position(planet, time_sec))
    }

    /// Iterates over every satellite in the constellation, paired with the orbit it follows.
    pub fn satellites(&self) -> impl Iterator<Item = (&Orbit<'a>, &Satellite)> + '_ {
        self.groups.iter().flat_map(|group| {
            group.satellites.iter().map(move |satellite| (&group.orbit, satellite))
        })
    }

    /// Address and position of every satellite at `time_sec`.
    pub fn positions(&self, time_sec: f64) -> impl Iterator<Item = (Address, DVec3)> + '_ {
        self.satellites()
            .map(move |(orbit, satellite)| (satellite.address, satellite.position(orbit, time_sec)))
    }

    /// Address and position of every ground station at `time_sec`.
    pub fn station_positions<'s>(
        &'s self,
        planet: &'s Planet,
        time_sec: f64,
    ) -> impl Iterator<Item = (Address, DVec3)> + 's {
        self.stations
            .iter()
            .map(move |station| (station.address, station.position(planet, time_sec)))
    }

    /// Address and position of every node (satellites and ground stations) at `time_sec`.
    pub fn all_positions<'s>(
        &'s self,
        planet: &'s Planet,
        time_sec: f64,
    ) -> impl Iterator<Item = (Address, DVec3)> + 's {
        self.positions(time_sec).chain(self.station_positions(planet, time_sec))
    }

    pub fn topology(&self, planet: &Planet, time: f64, params: &TopoParams) -> Topology {
        let max_nbr = params.max_neighbours;
        let satellites: Vec<(Address, DVec3)> = self.positions(time).collect();
        let stations: Vec<(Address, DVec3)> = self.station_positions(planet, time).collect();
        let mut neighbors: HashMap<Address, Vec<Link>> = satellites
            .iter()
            .map(|(address, _)| (*address, Vec::new()))
            .collect();

        let min_range_sqr = params.min_range.powi(2);
        let max_range_sqr = params.max_range.powi(2);

        // Gather every in-range satellite pair, then link them shortest-first so each
        // satellite's limited neighbour slots go to its closest available peers.
        let mut candidates: Vec<(f64, Address, Address)> = Vec::new();
        for (i, &(a_addr, a_pos)) in satellites.iter().enumerate() {
            for &(b_addr, b_pos) in &satellites[i + 1..] {
                let dist_sqr = a_pos.distance_squared(b_pos);
                if min_range_sqr <= dist_sqr
                    && dist_sqr <= max_range_sqr
                    && !check_intersect(a_pos, b_pos, planet)
                {
                    candidates.push((dist_sqr, a_addr, b_addr));
                }
            }
        }
        candidates.sort_unstable_by(|x, y| x.0.total_cmp(&y.0));

        for (dist_sqr, a_addr, b_addr) in candidates {
            if neighbors[&a_addr].len() < max_nbr && neighbors[&b_addr].len() < max_nbr {
                let cost = dist_sqr.sqrt();
                neighbors.get_mut(&a_addr).unwrap().push(Link { to: b_addr, cost });
                neighbors.get_mut(&b_addr).unwrap().push(Link { to: a_addr, cost });
            }
        }

        for (stn_addr, stn_pos) in &stations {
            neighbors.entry(*stn_addr).or_default();
            let closest = satellites
                .iter()
                .filter(|(_, position)| stn_pos.dot(*position - *stn_pos) >= 0.0)
                .map(|(address, position)| (*address, stn_pos.distance_squared(*position)))
                .min_by(|a, b| a.1.total_cmp(&b.1));

            if let Some((sat_addr, dist_sqr)) = closest {
                let cost = dist_sqr.sqrt();
                neighbors.entry(*stn_addr).or_default().push(Link { to: sat_addr, cost });
                neighbors.get_mut(&sat_addr).unwrap().push(Link { to: *stn_addr, cost });
            }
        }

        Topology { neighbors }
    }
}

fn check_intersect(a: DVec3, b: DVec3, planet: &Planet) -> bool {
    let dir = b - a;
    let len_sqr = dir.length_squared();
    let rad_sqr = planet.radius.powi(2);

    if len_sqr == 0.0 {
        return a.length_squared() <= rad_sqr;
    }

    let t = (-a.dot(dir) / len_sqr).clamp(0.0, 1.0);
    let closest = a + dir * t;

    closest.length_squared() <= rad_sqr
}

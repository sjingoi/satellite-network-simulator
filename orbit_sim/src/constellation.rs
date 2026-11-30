use std::{
    collections::HashMap,
    f64::consts::{PI, TAU},
};

use glam::{DAffine3, DVec3};
use kiss3d::{color::GRAY, renderer::Polyline3d};

use crate::{
    orbits::{Epoch, Orbit, Planet},
    topology::{Link, Topology},
    utils::VecDVec3Ext,
};

const ORBIT_ALT_METRES: f64 = 400_000.0;
const ORBIT_INCL_RAD: f64 = 53.25 * PI / 180.0;
const ORBIT_SAMPLES: u32 = 100;

pub type Address = u32;

#[derive(Debug)]
pub struct Sattelite {
    pub address: Address,
    pub epoch: Epoch,
}

impl Sattelite {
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

#[derive(Debug)]
pub struct SatelliteGroup<'a> {
    pub orbit: Orbit<'a>,
    pub satellites: Vec<Sattelite>,
}

#[derive(Debug)]
pub struct Constellation<'a> {
    pub groups: Vec<SatelliteGroup<'a>>,
}

impl<'a> Constellation<'a> {
    pub fn new(planet: &'a Planet, groups: u8, sats_per_group: u8) -> Self {
        let groups = (0..groups)
            .map(|group| {
                let orbit = Orbit::new(
                    planet,
                    ORBIT_ALT_METRES,
                    ORBIT_ALT_METRES,
                    ORBIT_INCL_RAD,
                    TAU * group as f64 / groups as f64,
                    0.0,
                );
                let satellites = (0..sats_per_group)
                    .map(|i| Sattelite {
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

        Self { groups }
    }

    pub fn get_satellite_and_orbit_by_address(
        &self,
        address: Address,
    ) -> Option<(&Sattelite, &Orbit<'a>)> {
        self.groups.iter().find_map(|group| {
            group
                .satellites
                .iter()
                .find(|satellite| satellite.address == address)
                .map(|satellite| (satellite, &group.orbit))
        })
    }

    /// Iterates over every satellite in the constellation, paired with the orbit it follows.
    pub fn satellites(&self) -> impl Iterator<Item = (&Orbit<'a>, &Sattelite)> + '_ {
        self.groups.iter().flat_map(|group| {
            group.satellites.iter().map(move |satellite| (&group.orbit, satellite))
        })
    }

    /// Address and position of every satellite at `time_sec`.
    pub fn positions(&self, time_sec: f64) -> impl Iterator<Item = (Address, DVec3)> + '_ {
        self.satellites()
            .map(move |(orbit, satellite)| (satellite.address, satellite.position(orbit, time_sec)))
    }

    pub fn render_ellipses(&self, scale: f64) -> Vec<Polyline3d> {
        self.groups
            .iter()
            .map(|group| {
                let mut verts = group
                    .orbit
                    .params
                    .generate_points(ORBIT_SAMPLES)
                    .transform(DAffine3::from_scale(DVec3::splat(1.0 / scale)))
                    .to_f32();
                verts.push(verts[0]);

                Polyline3d::new(verts)
                    .with_color(GRAY)
                    .with_width(0.25)
                    .with_perspective(false)
            })
            .collect()
    }

    pub fn topology(&self, time: f64, min_range: f64, max_range: f64, max_nbr: usize) -> Topology {
        let satellites: Vec<(Address, DVec3)> = self.positions(time).collect();
        let mut neighbors: HashMap<Address, Vec<Link>> = satellites
            .iter()
            .map(|(address, _)| (*address, Vec::new()))
            .collect();

        let min_range_sqr = min_range.powi(2);
        let max_range_sqr = max_range.powi(2);

        for (i, &(id_a, position_a)) in satellites.iter().enumerate() {
            for &(id_b, position_b) in &satellites[i + 1..] {
                let dist_sqr = position_a.distance_squared(position_b);
                if min_range_sqr <= dist_sqr
                    && dist_sqr <= max_range_sqr
                    && neighbors[&id_a].len() < max_nbr
                    && neighbors[&id_b].len() < max_nbr
                {
                    let cost = dist_sqr.sqrt();
                    neighbors.get_mut(&id_a).unwrap().push(Link { to: id_b, cost });
                    neighbors.get_mut(&id_b).unwrap().push(Link { to: id_a, cost });
                }
            }
        }

        Topology { neighbors }
    }
}

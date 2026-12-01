#ifndef ORBIT_SIM_H
#define ORBIT_SIM_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef uint32_t Address32;

// Mirrors `ConstellationParams` in orbit_sim/src/constellation.rs.
typedef struct ConstellationParams {
    uint8_t num_groups;
    uint8_t num_sat_per_group;
    double perigee_alt; // metres above the planet's surface
    double apogee_alt;  // metres above the planet's surface
    double arg_peri;    // argument of periapsis (radians)
    double inclication; // orbital inclination (radians)
} ConstellationParams;

// Mirrors `TopoParams` in orbit_sim/src/topology.rs.
typedef struct TopoParams {
    double max_range;      // metres
    double min_range;      // metres
    size_t max_neighbours; // max links per satellite
} TopoParams;

// Initialize rust simulation
void init_sim(double total_sim_time, double forwaring_table_interval,
              ConstellationParams constellation_params, TopoParams topo_params);

// Opens the visualizer window on its own thread and returns immediately.
// Its time is driven by sync_visualizer_time().
void start_visualizer(void);

// Closes the visualizer window and waits for its thread to finish. Call this before
// the program exits; exiting while the window is still rendering crashes.
void stop_visualizer(void);

// Sets the simulation time (seconds) shown by the visualizer and returns the current
// time scale: simulated seconds per wall-clock second (1.0 = real time, <= 0 = paused).
// Call it regularly and pace the simulation to the returned value.
double sync_visualizer_time(double time_s);

// Sets the time scale returned by sync_visualizer_time() (e.g. from a GUI).
void set_time_scale(double scale);

// One-way latency (milliseconds) of the direct link from `source` to `target`
// at simulation time `time_s` (seconds). The two nodes must be neighbours.
double sim_latency_ms(Address32 source, Address32 target, double time_s);

// Packet loss of the direct link from `source` to `target` at simulation time
// `time_s` (seconds), as a fraction from 0.0 (no loss) to 1.0 (all packets lost).
// The two nodes must be neighbours.
double sim_packet_loss(Address32 source, Address32 target, double time_s);

// Routing decision: returns the neighbour of `node` that a packet headed for
// `dest` should be forwarded to at simulation time `time_s` (seconds).
Address32 next_hop(Address32 node, Address32 dest, double time_s);

// Prints the routing table of `node` at simulation time `time_s` (seconds) to stdout.
void print_routing_table(Address32 node, double time_s);

// Writes up to `capacity` node addresses into `out` and returns the total number of nodes.
// Pass out = NULL to query the count first:
//   size_t n = get_all_nodes(NULL, 0);
//   Address32 *addrs = malloc(n * sizeof(Address32));
//   get_all_nodes(addrs, n);
size_t get_all_nodes(Address32 *out, size_t capacity);

void set_link_active(Address32 source, Address32 destination);
void set_link_inactive(Address32 source, Address32 destination);

#ifdef __cplusplus
}
#endif

#endif // ORBIT_SIM_H

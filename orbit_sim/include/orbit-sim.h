#ifndef ORBIT_SIM_H
#define ORBIT_SIM_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef uint32_t Address32;

// Initialize rust simulation
void init_sim(double total_sim_time, double forwaring_table_interval);

// Opens the visualizer window. Blocks until the window is closed.
void start_visualizer(void);

// Sets the visualizer's simulation time (seconds).
void set_visualizer_time(double time_s);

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

#ifdef __cplusplus
}
#endif

#endif // ORBIT_SIM_H

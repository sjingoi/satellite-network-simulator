#ifndef APPS_H
#define APPS_H

#include <ns3/applications-module.h>
#include <ns3/core-module.h>
#include <ns3/network-module.h>
#include <orbit-sim.h>

#include <unordered_map>

using NodeMap = std::unordered_map<Address32, ns3::Ptr<ns3::Node>>;

// Parse a dotted-quad IPv4 string into an Address32.
Address32 stoa(const char *address);

// Ping `dst` from `src` every `interval`, between `start` and `stop`.
ns3::ApplicationContainer RunPing(ns3::Ptr<ns3::Node> src, Address32 dst, ns3::Time interval,
                                  ns3::Time start, ns3::Time stop);

// Run a single traceroute from `src` to `dst`, starting at `start` (stopped at `stop`).
ns3::ApplicationContainer RunTraceroute(ns3::Ptr<ns3::Node> src, Address32 dst, ns3::Time start,
                                        ns3::Time stop);

// Set up all network programs that run during the simulation.
void InstallApps(const NodeMap &node_by_addr, double sim_time_s);

#endif // APPS_H

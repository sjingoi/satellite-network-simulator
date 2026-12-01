#include <ns3/applications-module.h>
#include <ns3/core-module.h>
#include <ns3/internet-module.h>
#include <ns3/network-module.h>
#include <ns3/csma-module.h>
#include <ns3/internet-apps-module.h>
#include <orbit-sim.h>
#include <ns3/traffic-control-layer.h>

#include "ipv4-sat-routing.h"

#include <chrono>
#include <thread>
#include "sat-channel.h"
#include "sat-net-device.h"

#define MAX_NODES 2000 // Max number of satellites + ground stations we can pull in
#define TIME_SCALE 10.0 // How fast the simulator runs compared to real time (10.0 => 10x speed)
#define PACER_STEP_MS 5 // How often to pace ns3 to run in real time and update the visualizer time

using namespace ns3;

void InstallStack(Ptr<Node> node)
{
    node->AggregateObject(CreateObject<ArpL3Protocol>());
    Ptr<Ipv4L3Protocol> ipv4 = CreateObject<Ipv4L3Protocol>();
    node->AggregateObject(ipv4);
    node->AggregateObject(CreateObject<Icmpv4L4Protocol>());
    node->AggregateObject(CreateObject<TrafficControlLayer>());

    node->AggregateObject(CreateObject<UdpL4Protocol>());
    node->AggregateObject(CreateObject<TcpL4Protocol>());

    Ptr<Ipv4SatRouting> rt = CreateObject<Ipv4SatRouting>();
    ipv4->SetRoutingProtocol(rt);

    Ptr<ArpL3Protocol> arp = node->GetObject<ArpL3Protocol>();
    Ptr<TrafficControlLayer> tc = node->GetObject<TrafficControlLayer>();
    arp->SetTrafficControl(tc);
}

// ===== Pacer -- lets the simulation run at a custom speed proprtional to real time
struct PacerAnchor {
    std::chrono::steady_clock::time_point wall;
    double sim;
    double scale;
};
static PacerAnchor g_pacer;

static void ReanchorPacer(double scale)
{
    g_pacer = {std::chrono::steady_clock::now(), Simulator::Now().GetSeconds(), scale};
}

// If the simulator is running ahead of schedule, the pacer will sleep for a bit to let wall time catch up
void Pace(Time step)
{
    auto ahead = std::chrono::duration<double>((Simulator::Now().GetSeconds() - g_pacer.sim) / g_pacer.scale);
    std::this_thread::sleep_until(
        g_pacer.wall + std::chrono::duration_cast<std::chrono::steady_clock::duration>(ahead));

    double scale = sync_visualizer_time(Simulator::Now().GetSeconds());
    if (!(scale > 0)) {
        do {
            std::this_thread::sleep_for(std::chrono::milliseconds(20));
            scale = sync_visualizer_time(Simulator::Now().GetSeconds());
        } while (!(scale > 0));
        ReanchorPacer(scale);
    } else if (scale != g_pacer.scale) {
        ReanchorPacer(scale);
    }

    Simulator::Schedule(step, &Pace, step);
}

// Helper to easily convert satellite ip addresses to max addresses without an arp table
Mac48Address MacFromAddress32(Address32 addr)
{
    const uint8_t bytes[6] = {
        0,
        0,
        static_cast<uint8_t>(addr >> 24),
        static_cast<uint8_t>(addr >> 16),
        static_cast<uint8_t>(addr >> 8),
        static_cast<uint8_t>(addr),
    };
    Mac48Address mac;
    mac.CopyFrom(bytes);
    return mac;
}

// Convert "X.X.X.X" string to 32 bit number
Address32 stoa(const char *address) {
    return Ipv4Address(address).Get();
}

int main(int argc, char *argv[]) {
    // Simulation / routing
    double sim_time_s = 500.0;
    double ft_interval_s = 60.0;
    // Constellation shape (uint32_t so CommandLine parses them as numbers, not chars)
    uint32_t num_groups = 16;
    uint32_t num_sat_per_group = 32;
    uint32_t constellation_type = 0;
    double perigee_alt_m = 400000.0;
    double apogee_alt_m = 400000.0;
    // Inter-satellite link rules
    double max_range_m = 1400000.0;
    double min_range_m = 100000.0;
    uint32_t max_neighbours = 4;

    CommandLine cmd(__FILE__);
    cmd.AddValue("simTime", "Total simulation time (s)", sim_time_s);
    cmd.AddValue("ftInterval", "Interval between forwarding table recalculations (s)", ft_interval_s);
    cmd.AddValue("numGroups", "Number of orbital planes (max 255)", num_groups);
    cmd.AddValue("satsPerGroup", "Satellites per orbital plane (max 255)", num_sat_per_group);
    cmd.AddValue("constellationType", "Constellation type (max 255)", constellation_type);
    cmd.AddValue("perigee", "Perigee altitude above the surface (m)", perigee_alt_m);
    cmd.AddValue("apogee", "Apogee altitude above the surface (m)", apogee_alt_m);
    cmd.AddValue("maxRange", "Maximum inter-satellite link range (m)", max_range_m);
    cmd.AddValue("minRange", "Minimum inter-satellite link range (m)", min_range_m);
    cmd.AddValue("maxNeighbours", "Maximum links per satellite", max_neighbours);
    cmd.Parse(argc, argv);

    NS_ABORT_MSG_IF(num_groups == 0 || num_groups > 255, "numGroups must be in 1..255");
    NS_ABORT_MSG_IF(num_sat_per_group == 0 || num_sat_per_group > 255, "satsPerGroup must be in 1..255");
    NS_ABORT_MSG_IF(constellation_type > 255, "constellationType must be in 0..255");
    NS_ABORT_MSG_IF(perigee_alt_m > apogee_alt_m, "perigee must not exceed apogee");
    NS_ABORT_MSG_IF(min_range_m > max_range_m, "minRange must not exceed maxRange");
    NS_ABORT_MSG_IF(!(sim_time_s > 0) || !(ft_interval_s > 0), "simTime and ftInterval must be positive");
    NS_ABORT_MSG_IF(static_cast<uint64_t>(num_groups) * num_sat_per_group > MAX_NODES,
                    "numGroups * satsPerGroup exceeds MAX_NODES");

    ConstellationParams constellation_params = {
        .num_groups = static_cast<uint8_t>(num_groups),
        .num_sat_per_group = static_cast<uint8_t>(num_sat_per_group),
        .constellation_type = static_cast<uint8_t>(constellation_type),
        .perigee_alt = perigee_alt_m,
        .apogee_alt = apogee_alt_m,
    };
    TopoParams topo_params = {
        .max_range = max_range_m,
        .min_range = min_range_m,
        .max_neighbours = max_neighbours,
    };

    // Initialize the Rust simulator with the arguments that were passed in 
    init_sim(sim_time_s, ft_interval_s, constellation_params, topo_params);

    // Get all the nodes from the Rust simulator
    Address32 node_addresses[MAX_NODES];
    uint32_t num_nodes = get_all_nodes(node_addresses, MAX_NODES);
    
    Time::SetResolution(ns3::Time::US);
    
    
    NodeContainer nodes;
    nodes.Create(num_nodes);
    std::unordered_map<Address32, Ptr<Node>> node_by_addr; // Make it easy to reference a node based on it's ip address

    auto sat_channel = CreateObject<SatChannel>();
    // csma->SetAttribute("DataRate", StringValue("1Mbps"));
    // csma->SetAttribute("Delay", StringValue("50ms"));
    // csma.SetChannelAttribute("DataRate", StringValue("1Mbps"));
    // csma.SetChannelAttribute("Delay", StringValue("2ms"));
    // NetDeviceContainer devices = csma->Install(nodes);

    // InternetStackHelper network_stack;
    // network_stack.Install(nodes);

    // Add each node to the channel
    for (uint32_t i = 0; i < num_nodes; i++) {

        auto node = nodes.Get(i);
        auto node_addr = node_addresses[i];
        std::cout << "Node address: "<< node_addr << std::endl;
        node_by_addr[node_addr] = node;
        InstallStack(node);

        auto dev = CreateObject<SatNetDevice>();
        // auto queue = CreateObject<DropTailQueue<Packet>>();

        Ipv4InterfaceAddress iface_addr(
            Ipv4Address(node_addr),
            Ipv4Mask("255.255.255.255")
        );

        dev->SetAddress(SatChannel::MacFromAddress32(node_addresses[i]));
        // dev->SetQueue(queue);
        dev->Attach(sat_channel);
        
        node->AddDevice(dev);

        auto ipv4 = node->GetObject<Ipv4L3Protocol>();
        uint32_t if_idx = ipv4->AddInterface(dev);
        ipv4->AddAddress(if_idx, iface_addr);
        ipv4->SetUp(if_idx);
    }

    // ======= Run applications in the simulator

    PingHelper ping = PingHelper(Ipv4Address("0.1.0.2"));
    ping.SetAttribute("Count", UintegerValue(10));
    ping.SetAttribute("Interval", TimeValue(Seconds(30)));

    // auto node_to_ping = node_by_addr.at(node_addresses[0]);
    ApplicationContainer app = ping.Install(node_by_addr.at(stoa("0.1.0.1")));
    app.Start(Seconds(1.0));
    app.Stop(Seconds(350.0));

    // ======= End of simulator applications

    Simulator::Stop(Seconds(sim_time_s)); // Sets the max time the simualtor will run for
    set_time_scale(TIME_SCALE); // Set the time scale for the visualizer
    ReanchorPacer(TIME_SCALE); // This is incase we change the time scale in the future
    start_visualizer();
    Simulator::ScheduleNow(&Pace, MilliSeconds(PACER_STEP_MS * TIME_SCALE)); // Schedule the first pacer
    Simulator::Run(); // Blocks until the simulation is completes
    stop_visualizer();
    Simulator::Destroy();
    return 0;
}


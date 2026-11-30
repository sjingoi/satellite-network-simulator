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

#define MAX_NODES 2000
#define MAX_SIM_TIME_SECONDS 500
// Initial simulated seconds per wall-clock second: 1.0 = real time, 10.0 = 10x faster,
// 0.5 = half speed. Can be changed at runtime with set_time_scale().
#define TIME_SCALE 10.0
// How often (in simulated time) the pacer syncs with the wall clock. Events between
// two pacer ticks run back to back, so this is the timing granularity.
#define PACER_STEP_MS 5
#define FT_INTERVAL_S 60

// Constellation shape
#define NUM_GROUPS 16
#define NUM_SAT_PER_GROUP 32
#define CONSTELLATION_TYPE 0
#define PERIGEE_ALT_METRES 400000.0
#define APOGEE_ALT_METRES 400000.0
// Inter-satellite link rules
#define MAX_RANGE_METRES 1400000.0
#define MIN_RANGE_METRES 100000.0
#define MAX_SAT_NEIGHBORS 4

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

// Pacing state: wall-clock time `wall` corresponds to simulated time `sim`, and from
// there the simulation advances `scale` simulated seconds per wall-clock second.
// Re-anchored whenever the scale changes, so a speed change never makes time jump.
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

// Each tick: sleep until the wall clock catches up with the current simulated time,
// push that time to the visualizer, and adopt whatever time scale it hands back.
// If the simulation falls behind, the sleep returns immediately and it runs flat out.
void Pace(Time step)
{
    auto ahead = std::chrono::duration<double>((Simulator::Now().GetSeconds() - g_pacer.sim) / g_pacer.scale);
    std::this_thread::sleep_until(
        g_pacer.wall + std::chrono::duration_cast<std::chrono::steady_clock::duration>(ahead));

    double scale = sync_visualizer_time(Simulator::Now().GetSeconds());
    if (!(scale > 0)) {
        // Paused (also catches NaN): hold simulated time until the scale is positive again.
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

// 00:00:XX:XX:XX:XX, where XX:XX:XX:XX is the node's IPv4 address.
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

Address32 stoa(const char *address) {
    return Ipv4Address(address).Get();
}

int main() {
    ConstellationParams constellation_params = {
        .num_groups = NUM_GROUPS,
        .num_sat_per_group = NUM_SAT_PER_GROUP,
        .constellation_type = CONSTELLATION_TYPE,
        .perigee_alt = PERIGEE_ALT_METRES,
        .apogee_alt = APOGEE_ALT_METRES,
    };
    TopoParams topo_params = {
        .max_range = MAX_RANGE_METRES,
        .min_range = MIN_RANGE_METRES,
        .max_neighbours = MAX_SAT_NEIGHBORS,
    };
    init_sim(MAX_SIM_TIME_SECONDS, FT_INTERVAL_S, constellation_params, topo_params);
    Address32 node_addresses[MAX_NODES];
    std::unordered_map<Address32, Ptr<Node>> node_by_addr;
    
    Time::SetResolution(ns3::Time::US);
    
    uint32_t num_nodes = get_all_nodes(node_addresses, MAX_NODES);

    NodeContainer nodes;
    nodes.Create(num_nodes);

    auto csma = CreateObject<CsmaChannel>();
    csma->SetAttribute("DataRate", StringValue("1Mbps"));
    csma->SetAttribute("Delay", StringValue("5ms"));
    // csma.SetChannelAttribute("DataRate", StringValue("1Mbps"));
    // csma.SetChannelAttribute("Delay", StringValue("2ms"));
    // NetDeviceContainer devices = csma->Install(nodes);

    // InternetStackHelper network_stack;
    // network_stack.Install(nodes);


    for (uint32_t i = 0; i < num_nodes; i++) {

        auto node = nodes.Get(i);
        auto node_addr = node_addresses[i];
        node_by_addr[node_addr] = node;
        InstallStack(node);

        auto dev = CreateObject<CsmaNetDevice>();
        auto queue = CreateObject<DropTailQueue<Packet>>();

        Ipv4InterfaceAddress iface_addr(
            Ipv4Address(node_addr),
            Ipv4Mask("255.255.255.255")
        );

        dev->SetAddress(MacFromAddress32(node_addresses[i]));
        dev->SetQueue(queue);
        dev->Attach(csma);
        
        node->AddDevice(dev);

        auto ipv4 = node->GetObject<Ipv4L3Protocol>();
        uint32_t if_idx = ipv4->AddInterface(dev);
        ipv4->AddAddress(if_idx, iface_addr);
        ipv4->SetUp(if_idx);

        auto p = ipv4->GetRoutingProtocol();
        // auto s = ns3::DynamicCast<Ipv4StaticRouting>(p);
        // s->AddHostRouteTo(Ipv4Address("67.0.0.0"), if_idx);
        // s->AddHostRouteTo(Ipv4Address("67.0.0.1"), if_idx);
        // s->AddHostRouteTo(Ipv4Address("67.0.1.0"), if_idx);
    }

    // Ipv4AddressHelper address;
    // address.SetBase("10.1.1.0", "255.255.255.0");
    // Ipv4InterfaceContainer interfaces = address.Assign(devices);

    V4TraceRouteHelper traceroute(Ipv4Address("0.0.4.10"));
    traceroute.SetAttribute("Verbose", BooleanValue(true));
    traceroute.SetAttribute("MaxHop", UintegerValue(30));
    traceroute.SetAttribute("ProbeNum", UintegerValue(3));
    traceroute.SetAttribute("Timeout", TimeValue(Seconds(50)));

    std::cout << "Hello" << std::endl;

    ApplicationContainer app = traceroute.Install(node_by_addr[Ipv4Address("0.0.0.0").Get()]);
    app.Start(Seconds(1.0));
    app.Stop(Seconds(30.0));

    Ptr<OutputStreamWrapper> stream = Create<OutputStreamWrapper>(&std::cout);
    traceroute.PrintTraceRouteAt(node_by_addr[Ipv4Address("0.0.0.0").Get()], stream);

    // CsmaHelper().EnablePcap("my-sim", nodes.Get(0)->GetDevice(0), true);
    Simulator::Stop(Seconds(MAX_SIM_TIME_SECONDS));
    // Start the pacer and the visualizer right before Run() so both clocks begin together.
    set_time_scale(TIME_SCALE);
    ReanchorPacer(TIME_SCALE);
    start_visualizer();
    Simulator::ScheduleNow(&Pace, MilliSeconds(PACER_STEP_MS * TIME_SCALE));
    Simulator::Run();
    stop_visualizer();
    Simulator::Destroy();
    return 0;
}
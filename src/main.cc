#include <ns3/applications-module.h>
#include <ns3/core-module.h>
#include <ns3/internet-module.h>
#include <ns3/network-module.h>
#include <ns3/csma-module.h>
#include <ns3/internet-apps-module.h>
#include <orbit-sim.h>
#include <ns3/traffic-control-layer.h>

#include "ipv4-sat-routing.h"

#define MAX_NODES 2000
#define MAX_SIM_TIME_SECONDS 50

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
    start_visualizer();
    init_sim(MAX_SIM_TIME_SECONDS, 10);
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
    Simulator::Run();
    Simulator::Destroy();
    return 0;
}
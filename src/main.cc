#include <ns3/applications-module.h>
#include <ns3/core-module.h>
#include <ns3/internet-module.h>
#include <ns3/network-module.h>
#include <ns3/csma-module.h>
#include <ns3/internet-apps-module.h>
#include <orbit-sim.h>
#include <ns3/traffic-control-layer.h>

#include "ipv4-sat-routing.h"
#include "sat-channel.h"
#include "sat-net-device.h"

#define MAX_NODES 2000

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
    // start_visualizer();
    Address32 node_addresses[MAX_NODES];
    std::unordered_map<Address32, Ptr<Node>> node_by_addr;
    
    Time::SetResolution(ns3::Time::US);
    
    uint32_t num_nodes = get_all_nodes(node_addresses, MAX_NODES);

    NodeContainer nodes;
    nodes.Create(num_nodes);

    auto sat_channel = CreateObject<SatChannel>();
    // csma->SetAttribute("DataRate", StringValue("1Mbps"));
    // csma->SetAttribute("Delay", StringValue("50ms"));
    // csma.SetChannelAttribute("DataRate", StringValue("1Mbps"));
    // csma.SetChannelAttribute("Delay", StringValue("2ms"));
    // NetDeviceContainer devices = csma->Install(nodes);

    // InternetStackHelper network_stack;
    // network_stack.Install(nodes);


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

        dev->SetAddress(MacFromAddress32(node_addresses[i]));
        // dev->SetQueue(queue);
        dev->Attach(sat_channel);
        
        node->AddDevice(dev);

        auto ipv4 = node->GetObject<Ipv4L3Protocol>();
        uint32_t if_idx = ipv4->AddInterface(dev);
        ipv4->AddAddress(if_idx, iface_addr);
        ipv4->SetUp(if_idx);
        
        // auto p = ipv4->GetRoutingProtocol();
        // auto s = ns3::DynamicCast<Ipv4SatRouting>(p);
        // s->AddHostRouteTo(Ipv4Address("67.0.0.0"), if_idx);
        // s->AddHostRouteTo(Ipv4Address("67.0.0.1"), if_idx);
        // s->AddHostRouteTo(Ipv4Address("67.0.1.0"), if_idx);
    }


    // Ipv4AddressHelper address;
    // address.SetBase("10.1.1.0", "255.255.255.0");
    // Ipv4InterfaceContainer interfaces = address.Assign(devices);

    PingHelper ping = PingHelper(Ipv4Address("67.0.1.0"));
    ping.SetAttribute("Count", UintegerValue(1));
    ping.SetAttribute("Interval", TimeValue(Seconds(1)));

    // auto node_to_ping = node_by_addr.at(node_addresses[0]);
    ApplicationContainer app = ping.Install(node_by_addr.at(stoa("67.0.0.1")));
    app.Start(Seconds(1.0));
    app.Stop(Seconds(20.0));

    // CsmaHelper().EnablePcap("my-sim", nodes.Get(0)->GetDevice(0), true);
    // std::cout << "Latency: " << sim_latency_ms(0, 1, 0) << " ms" << std::endl; // just a quick check to see if latency stuff works
    Simulator::Run();
    Simulator::Destroy();
    return 0;
}


//
// Copyright (c) 2006 Georgia Tech Research Corporation
//
// SPDX-License-Identifier: GPL-2.0-only
//
// Author: George F. Riley<riley@ece.gatech.edu>
//         Gustavo Carneiro <gjc@inescporto.pt>

#include "ipv4-sat-routing.h"

#include <ns3/packet.h>
#include <ns3/node.h>
#include <ns3/core-module.h>

#include <orbit-sim.h>

#include <iostream>

namespace ns3
{

NS_OBJECT_ENSURE_REGISTERED(Ipv4SatRouting);

TypeId
Ipv4SatRouting::GetTypeId()
{
    static TypeId tid = TypeId("ns3::Ipv4SatRouting")
                            .SetParent<Ipv4RoutingProtocol>()
                            .SetGroupName("Internet")
                            .AddConstructor<Ipv4SatRouting>();
    return tid;
}

Ipv4SatRouting::Ipv4SatRouting() : m_ipv4(nullptr) {}
Ipv4SatRouting::~Ipv4SatRouting() {}

Ptr<Ipv4Route>
Ipv4SatRouting::RouteOutput(Ptr<Packet> p,
                               const Ipv4Header& header,
                               Ptr<NetDevice> oif,
                               Socket::SocketErrno& sockerr)
{
    // std::cout << "Ipv4SatRouting::RouteOutput called" << std::endl;
    NS_ASSERT(m_ipv4->GetNInterfaces() == 2); 
    NS_ASSERT(m_ipv4->GetNAddresses(1) == 1);

    // Add route output logic
    
    double_t time = Simulator::Now().GetSeconds();
    Address32 local_addr = m_ipv4->GetAddress(1, 0).GetAddress().Get();
    Address32 dest_addr = header.GetDestination().Get();

    Address32 next_hop_addr = next_hop(local_addr, dest_addr, time);

    Ptr<NetDevice> outputDevice = oif ? oif : m_ipv4->GetNetDevice(1);
    std::cout << "[RouteOutput] node " << Ipv4Address(local_addr)
              << " -> destination " << Ipv4Address(dest_addr)
              << ", next hop " << Ipv4Address(next_hop_addr)
              << ", device " << outputDevice->GetIfIndex()
              << ", t=" << time << " s\n";
    
    auto route = Create<Ipv4Route>();
    route->SetGateway(Ipv4Address(next_hop_addr));
    route->SetDestination(Ipv4Address(dest_addr));
    route->SetSource(Ipv4Address(local_addr));
    route->SetOutputDevice(outputDevice); // temp
    
    return route;
}

bool
Ipv4SatRouting::RouteInput(Ptr<const Packet> p,
                              const Ipv4Header& ipHeader,
                              Ptr<const NetDevice> idev,
                              const UnicastForwardCallback& ucb,
                              const MulticastForwardCallback& mcb,
                              const LocalDeliverCallback& lcb,
                              const ErrorCallback& ecb)
{
    // std::cout << "Ipv4SatRouting::RouteInput called" << std::endl;
    NS_ASSERT(m_ipv4->GetNInterfaces() == 2); 
    NS_ASSERT(m_ipv4->GetNAddresses(1) == 1);

    // Add route input logic

    double_t time = Simulator::Now().GetSeconds();
    Address32 loopback_addr = m_ipv4->GetAddress(0, 0).GetAddress().Get();
    Address32 local_addr = m_ipv4->GetAddress(1, 0).GetAddress().Get();
    Address32 dest_addr = ipHeader.GetDestination().Get();
    uint32_t iif = m_ipv4->GetInterfaceForDevice(idev);

    std::cout << "[RouteInput] node " << Ipv4Address(local_addr)
              << " received IPv4 packet " << ipHeader.GetSource()
              << " -> " << ipHeader.GetDestination()
              << " on interface " << iif << ", t=" << time << " s\n";

    if (dest_addr == local_addr || dest_addr == loopback_addr)
    {
        // This packet is destined for our node, deliver it locally
        std::cout << "[RouteInput] local delivery at " << Ipv4Address(local_addr) << '\n';
        if (lcb.IsNull()) {
            return false; // Drop packet if callback is invalid
        } else {
            lcb(p, ipHeader, iif);
            return true;
        }
    }  
    
    Address32 next_hop_addr = next_hop(local_addr, dest_addr, time);

    std::cout << "[RouteInput] forwarding at " << Ipv4Address(local_addr)
              << " toward " << Ipv4Address(dest_addr)
              << " via next hop " << Ipv4Address(next_hop_addr) << '\n';
    
    auto route = Create<Ipv4Route>();
    route->SetGateway(Ipv4Address(next_hop_addr));
    route->SetDestination(Ipv4Address(dest_addr));
    route->SetSource(Ipv4Address(local_addr));
    route->SetOutputDevice(m_ipv4->GetNetDevice(1)); // For now we only have one output device

    if (ucb.IsNull()) {
        return false; // Drop packet
    }

    ucb(route, p, ipHeader);
    return true;
}

void
Ipv4SatRouting::DoDispose()
{
    Ipv4RoutingProtocol::DoDispose();
}

void
Ipv4SatRouting::NotifyInterfaceUp(uint32_t i) {}

void
Ipv4SatRouting::NotifyInterfaceDown(uint32_t i) {}

void
Ipv4SatRouting::NotifyAddAddress(uint32_t interface, Ipv4InterfaceAddress address) {}

void
Ipv4SatRouting::NotifyRemoveAddress(uint32_t interface, Ipv4InterfaceAddress address) {}

void
Ipv4SatRouting::SetIpv4(Ptr<Ipv4> ipv4)
{
    // std::cout << "Ipv4SatRouting::SetIpv4 called" << std::endl;
    NS_ASSERT(!m_ipv4 && ipv4);
    // Note: SetIpv4 is called from SetRoutingProtocol, before any non-loopback
    // interfaces/addresses exist. Don't touch interface 1 here.
    m_ipv4 = ipv4;
    for (uint32_t i = 0; i < m_ipv4->GetNInterfaces(); i++)
    {
        if (m_ipv4->IsUp(i))
        {
            NotifyInterfaceUp(i);
        }
        else
        {
            NotifyInterfaceDown(i);
        }
    }
}

// Formatted like output of "route -n" command
void
Ipv4SatRouting::PrintRoutingTable(Ptr<OutputStreamWrapper> stream, Time::Unit unit) const
{
    // std::cout << "Ipv4SatRouting::PrintRoutingTable called" << std::endl;
    NS_ASSERT(m_ipv4->GetNInterfaces() == 2);
    NS_ASSERT(m_ipv4->GetNAddresses(1) == 1);

    double_t time = Simulator::Now().GetSeconds();
    Address32 local_addr = m_ipv4->GetAddress(1, 0).GetAddress().Get();

    // Flush any pending C++ output so it doesn't interleave with Rust's stdout.
    stream->GetStream()->flush();
    std::cout.flush();
    print_routing_table(local_addr, time);
}

} // namespace ns3

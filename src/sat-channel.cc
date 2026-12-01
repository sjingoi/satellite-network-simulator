#include "sat-channel.h"

#include "sat-net-device.h"

#include "ns3/mac48-address.h"
#include "ns3/node.h"
#include "ns3/packet.h"
#include "ns3/simulator.h"
#include "ns3/ipv4.h"
#include "ns3/ipv4-header.h"
#include "ns3/ipv4-l3-protocol.h"
#include "ns3/data-rate.h"

#include "orbit-sim.h"

#include <algorithm>
#include <iostream>

namespace ns3
{

NS_OBJECT_ENSURE_REGISTERED(SatChannel);

#define DATA_RATE "10Gbps"

TypeId
SatChannel::GetTypeId()
{
    static TypeId tid = TypeId("ns3::SatChannel")
                            .SetParent<Channel>()
                            .SetGroupName("Network")
                            .AddConstructor<SatChannel>();
    return tid;
}

SatChannel::SatChannel() = default;

SatChannel::~SatChannel() = default;

// 00:00:XX:XX:XX:XX, where XX:XX:XX:XX is the node's IPv4 address.
Mac48Address SatChannel::MacFromAddress32(Address32 addr)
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

Address32 
GetSatelliteAddr(Ptr<SatNetDevice> device)
{
    // Retrieves the ns-3 node, gets the Ipv4 object, and the assigned interface
    Ptr<Ipv4> ipv4 = device->GetNode()->GetObject<Ipv4>();
    int32_t interface = ipv4->GetInterfaceForDevice(device);
    if (interface < 0) {
        std::cout << "ERROR: " << ipv4 << "assigned interface not found";
    }
    return ipv4->GetAddress(interface, 0).GetLocal().Get();
}

bool
SatChannel::Attach(Ptr<SatNetDevice> device)
{
    if (!device || std::find(m_devices.begin(), m_devices.end(), device) != m_devices.end())
    {
        return false;
    }

    m_devices.push_back(device);
    return true;
}

bool
SatChannel::Transmit(Ptr<SatNetDevice> sender,
                     Ptr<Packet> packet,
                     const Address& source,
                     const Address& destination,
                     uint16_t protocolNumber)
{
    if (!sender || !packet || !sender->GetNode() ||
        std::find(m_devices.begin(), m_devices.end(), sender) == m_devices.end())
    {
        return false;
    }

    if (protocolNumber != Ipv4L3Protocol::PROT_NUMBER)
    {
        std::cout << "[SatChannel] unsupported protocol "
                  << protocolNumber << '\n';
        return false;
    }

    Ipv4Header ipHeader;
    if (packet->PeekHeader(ipHeader) == 0)
    {
        std::cout << "[SatChannel] could not read IPv4 header\n";
        return false;
    }

    const Address32 sourceIp = GetSatelliteAddr(sender);
    const Address32 destinationIp = ipHeader.GetDestination().Get();
    const double now = Simulator::Now().GetSeconds();

    const Address32 nextHopIp = next_hop(sourceIp, destinationIp, now);
    const Mac48Address nextHopMac = MacFromAddress32(nextHopIp);

    Ptr<SatNetDevice> receiver = nullptr;
    for (const auto& device : m_devices)
    {
        if (device != sender &&
            device->GetNode() &&
            device->GetAddress() == nextHopMac)
        {
            receiver = device;
            break;
        }
    }

    if (!receiver)
    {
        std::cout << "[SatChannel] no receiver for next hop "
                  << Ipv4Address(nextHopIp) << '\n';
        return false;
    }

    // The prog delay will be determined the latency, which is derived from sat distance
    const double propDelayMs = sim_latency_ms(sourceIp, nextHopIp, now);
    const Time delay = MicroSeconds(propDelayMs * 1000);
    DataRate dr(DATA_RATE);
    const Time txTime = dr.CalculateBytesTxTime(packet->GetSize());
    const Time totalDelay = delay + txTime;
    std::cout << "[SatChannel] scheduling delivery to node "
              << receiver->GetNode()->GetId()
              << ", next hop " << Ipv4Address(nextHopIp)
              << ", delay " << totalDelay << '\n';

    Simulator::ScheduleWithContext(
        receiver->GetNode()->GetId(),
        totalDelay,
        &SatNetDevice::ReceiveFromChannel,
        receiver,
        packet->Copy(),
        protocolNumber,
        source);

    // Highlight the link in the visualizer while the packet is on it.
    set_link_active(sourceIp, nextHopIp);
    Simulator::Schedule(totalDelay + Seconds(3), &set_link_inactive, sourceIp, nextHopIp);

    return true;
}

std::size_t
SatChannel::GetNDevices() const
{
    return m_devices.size();
}

Ptr<NetDevice>
SatChannel::GetDevice(std::size_t i) const
{
    return i < m_devices.size() ? m_devices[i] : nullptr;
}

} // namespace ns3

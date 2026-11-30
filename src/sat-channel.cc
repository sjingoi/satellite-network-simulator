#include "sat-channel.h"

#include "sat-net-device.h"

#include "ns3/mac48-address.h"
#include "ns3/node.h"
#include "ns3/packet.h"
#include "ns3/simulator.h"
#include "ns3/ipv4.h"

#include "orbit-sim.h"

#include <algorithm>
#include <iostream>

namespace ns3
{

NS_OBJECT_ENSURE_REGISTERED(SatChannel);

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

Address32 
GetSatelliteAddr(Ptr<SatNetDevice> device)
{
    // Retrieves the ns-3 node, gets the Ipv4 object, and the assigned interface
    Ptr<Ipv4> ipv4 = device->GetNode()->GetObject<Ipv4>();
    int32_t interface = ipv4->GetInterfaceForDevice(device);
    if (!interface) {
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

    bool broadcast = destination.IsInvalid();
    if (Mac48Address::IsMatchingType(destination))
    {
        broadcast = Mac48Address::ConvertFrom(destination).IsBroadcast();
    }

    std::vector<Ptr<SatNetDevice>> receivers;
    for (const auto& device : m_devices)
    {
        if (device == sender || !device->GetNode())
        {
            continue;
        }

        if (broadcast || device->GetAddress() == destination)
        {
            receivers.push_back(device);
        }
    }

    if (receivers.empty())
    {
        std::cout << "[SatChannel] no receiver for node " << sender->GetNode()->GetId()
                  << " destination " << destination << '\n';
        return false;
    }

    std::cout << "[SatChannel] node " << sender->GetNode()->GetId()
              << " transmits " << packet->GetSize() << " bytes, source " << source
              << ", destination " << destination << ", protocol " << protocolNumber
              << (broadcast ? " (broadcast)" : " (unicast)");
    Address32 sourceAddr = GetSatelliteAddr(sender);
    for (const auto& receiver : receivers)
    {
        Address32 destAddr = GetSatelliteAddr(receiver);
        double propDelay = sim_latency_ms(sourceAddr, destAddr, Simulator::Now().GetSeconds());
        Time delayInSec = Seconds(propDelay/1000.0);
        std::cout << "[SatChannel] scheduling delivery to node "
                  << receiver->GetNode()->GetId() << " Delay: " << 
                  delayInSec << '\n';
        Simulator::ScheduleWithContext(receiver->GetNode()->GetId(),
                                       delayInSec,
                                       &SatNetDevice::ReceiveFromChannel,
                                       receiver,
                                       packet->Copy(),
                                       protocolNumber,
                                       source);
    }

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

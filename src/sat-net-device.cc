#include "sat-net-device.h"

#include "sat-channel.h"

#include "ns3/arp-header.h"
#include "ns3/arp-l3-protocol.h"
#include "ns3/ipv4-l3-protocol.h"
#include "ns3/log.h"
#include "ns3/mac48-address.h"
#include "ns3/node.h"
#include "ns3/simulator.h"

#include <iostream>
#include <string>
#include "orbit-sim.h"

namespace ns3
{

NS_LOG_COMPONENT_DEFINE("SatNetDevice");
NS_OBJECT_ENSURE_REGISTERED(SatNetDevice);

TypeId
SatNetDevice::GetTypeId()
{
    static TypeId tid = TypeId("ns3::SatNetDevice")
                            .SetParent<NetDevice>()
                            .SetGroupName("Network")
                            .AddConstructor<SatNetDevice>();
    return tid;
}

SatNetDevice::SatNetDevice() = default;

SatNetDevice::~SatNetDevice() = default;

bool
SatNetDevice::Attach(Ptr<SatChannel> channel)
{
    if (!channel || m_channel || !channel->Attach(this))
    {
        return false;
    }

    m_channel = channel;
    for (const auto& callback : m_linkChangeCallbacks)
    {
        if (!callback.IsNull())
        {
            callback();
        }
    }
    return true;
}

void
SatNetDevice::ReceiveFromChannel(Ptr<Packet> packet,
                                uint16_t protocolNumber,
                                const Address& source)
{
    if (!m_receiveCallback.IsNull())
    {
        m_receiveCallback(this, packet, protocolNumber, source);
    }
}

void
SatNetDevice::SetIfIndex(uint32_t index)
{
    m_ifIndex = index;
}

uint32_t
SatNetDevice::GetIfIndex() const
{
    return m_ifIndex;
}

Ptr<Channel>
SatNetDevice::GetChannel() const
{
    return m_channel;
}

void
SatNetDevice::SetAddress(Address address)
{
    m_address = address;
}

Address
SatNetDevice::GetAddress() const
{
    return m_address;
}

bool
SatNetDevice::SetMtu(uint16_t mtu)
{
    if (mtu == 0)
    {
        return false;
    }
    m_mtu = mtu;
    return true;
}

uint16_t
SatNetDevice::GetMtu() const
{
    return m_mtu;
}

bool
SatNetDevice::IsLinkUp() const
{
    return m_channel != nullptr;
}

void
SatNetDevice::AddLinkChangeCallback(Callback<void> callback)
{
    m_linkChangeCallbacks.push_back(callback);
    if (IsLinkUp() && !callback.IsNull())
    {
        callback();
    }
}

bool
SatNetDevice::IsBroadcast() const
{
    return false;
}

Address
SatNetDevice::GetBroadcast() const
{
    return Mac48Address::GetBroadcast();
}

bool
SatNetDevice::IsMulticast() const
{
    return false;
}

Address
SatNetDevice::GetMulticast(Ipv4Address multicastGroup) const
{
    return Address();
}

Address
SatNetDevice::GetMulticast(Ipv6Address multicastGroup) const
{
    return Address();
}

bool
SatNetDevice::IsBridge() const
{
    return false;
}

bool
SatNetDevice::IsPointToPoint() const
{
    return true;
}

bool
SatNetDevice::Send(Ptr<Packet> packet, const Address& dest, uint16_t protocolNumber)
{
    return SendFrom(packet, m_address, dest, protocolNumber);
}

bool
SatNetDevice::SendFrom(Ptr<Packet> packet,
                       const Address& source,
                       const Address& dest,
                       uint16_t protocolNumber)
{
    if (!packet || packet->GetSize() > m_mtu || !m_channel || !IsLinkUp())
    {
        std::cout << "[SatNetDevice] send rejected";
        if (m_node)
        {
            std::cout << " on node " << m_node->GetId();
        }
        else
        {
            std::cout << " (unattached)";
        }
        std::cout << '\n';
        return false;
    }

    if (protocolNumber == ArpL3Protocol::PROT_NUMBER)
    {
        return ResolveNextHop(packet);
    }

    return m_channel->Transmit(this, packet, m_address, dest, protocolNumber);
}

// We will simulate a precomputed arp table using the IP -> MAC mapping
bool
SatNetDevice::ResolveNextHop(Ptr<Packet> packet)
{
    ArpHeader request;
    if (packet->PeekHeader(request) == 0 || !request.IsRequest())
    {
        return false;
    }

    const Ipv4Address nextHopIp = request.GetDestinationIpv4Address();
    const Mac48Address nextHopMac = SatChannel::MacFromAddress32(nextHopIp.Get());

    ArpHeader reply;
    reply.SetReply(nextHopMac,
                   nextHopIp,
                   request.GetSourceHardwareAddress(),
                   request.GetSourceIpv4Address());
    Ptr<Packet> replyPacket = Create<Packet>();
    replyPacket->AddHeader(reply);

    // Deliver asynchronously so we don't re-enter the ARP/traffic-control send path.
    Simulator::ScheduleNow(&SatNetDevice::ReceiveFromChannel,
                           Ptr<SatNetDevice>(this),
                           replyPacket,
                           ArpL3Protocol::PROT_NUMBER,
                           Address(nextHopMac));
    return true;
}

Ptr<Node>
SatNetDevice::GetNode() const
{
    return m_node;
}

void
SatNetDevice::SetNode(Ptr<Node> node)
{
    m_node = node;
}

bool
SatNetDevice::NeedsArp() const
{
    return true;
}

void
SatNetDevice::SetReceiveCallback(ReceiveCallback callback)
{
    m_receiveCallback = callback;
}

void
SatNetDevice::SetPromiscReceiveCallback(PromiscReceiveCallback callback)
{
    m_promiscReceiveCallback = callback;
}

bool
SatNetDevice::SupportsSendFrom() const
{
    return true;
}

} // namespace ns3

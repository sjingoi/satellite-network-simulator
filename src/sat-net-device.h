#ifndef SAT_NET_DEVICE_H
#define SAT_NET_DEVICE_H

#include "ns3/net-device.h"

#include <vector>

namespace ns3
{

class SatChannel;

/**
 * A minimal satellite network device. The methods currently provide only
 * placeholder behavior; satellite packet delivery is not implemented yet.
 */
class SatNetDevice : public NetDevice
{
  public:
    static TypeId GetTypeId();

    SatNetDevice();
    ~SatNetDevice() override;

    bool Attach(Ptr<SatChannel> channel);
    void ReceiveFromChannel(Ptr<Packet> packet,
                            uint16_t protocolNumber,
                            const Address& source);

    void SetIfIndex(uint32_t index) override;
    uint32_t GetIfIndex() const override;
    Ptr<Channel> GetChannel() const override;
    void SetAddress(Address address) override;
    Address GetAddress() const override;
    bool SetMtu(uint16_t mtu) override;
    uint16_t GetMtu() const override;
    bool IsLinkUp() const override;
    void AddLinkChangeCallback(Callback<void> callback) override;
    bool IsBroadcast() const override;
    Address GetBroadcast() const override;
    bool IsMulticast() const override;
    Address GetMulticast(Ipv4Address multicastGroup) const override;
    Address GetMulticast(Ipv6Address multicastGroup) const override;
    bool IsBridge() const override;
    bool IsPointToPoint() const override;
    bool Send(Ptr<Packet> packet, const Address& dest, uint16_t protocolNumber) override;
    bool SendFrom(Ptr<Packet> packet,
                  const Address& source,
                  const Address& dest,
                  uint16_t protocolNumber) override;
    Ptr<Node> GetNode() const override;
    void SetNode(Ptr<Node> node) override;
    bool NeedsArp() const override;
    void SetReceiveCallback(ReceiveCallback callback) override;
    void SetPromiscReceiveCallback(PromiscReceiveCallback callback) override;
    bool SupportsSendFrom() const override;

  private:
    uint32_t m_ifIndex{0};
    Address m_address;
    uint16_t m_mtu{1500};
    Ptr<Node> m_node;
    ReceiveCallback m_receiveCallback;
    PromiscReceiveCallback m_promiscReceiveCallback;
    Ptr<SatChannel> m_channel;
    std::vector<Callback<void>> m_linkChangeCallbacks;
};

} // namespace ns3

#endif // SAT_NET_DEVICE_H

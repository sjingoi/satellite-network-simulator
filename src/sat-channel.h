#ifndef SAT_CHANNEL_H
#define SAT_CHANNEL_H

#include "ns3/channel.h"
#include "ns3/nstime.h"
#include "ns3/address.h"

#include "ns3/mac48-address.h"
#include "orbit-sim.h"

#include <vector>

namespace ns3
{

class Packet;
class SatNetDevice;

/**
 * A minimal satellite channel for packet-level experiments.
 *
 * Devices attached to this channel can send to a matching destination address.
 * A broadcast destination is delivered to every other attached device. This
 * prototype does not model dynamic connectivity, rate limits, or packet loss.
 */
class SatChannel : public Channel
{
  public:
    static TypeId GetTypeId();

    SatChannel();
    ~SatChannel() override;

    bool Attach(Ptr<SatNetDevice> device);

    /** Send a packet from sender to the device matching destination. */
    bool Transmit(Ptr<SatNetDevice> sender,
                  Ptr<Packet> packet,
                  const Address& source,
                  const Address& destination,
                  uint16_t protocolNumber);


    std::size_t GetNDevices() const override;
    Ptr<NetDevice> GetDevice(std::size_t i) const override;
    static Mac48Address MacFromAddress32(Address32 addr);

  private:
    std::vector<Ptr<SatNetDevice>> m_devices;
};

} // namespace ns3

#endif // SAT_CHANNEL_H

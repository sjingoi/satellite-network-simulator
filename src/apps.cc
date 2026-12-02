#include "apps.h"

#include <ns3/internet-apps-module.h>
#include <ns3/internet-module.h>

#define UTSC "1.1.0.0"
#define MANILA "1.1.0.1"
#define ROMANIA "1.1.0.2"
#define SRI_LANKA "1.1.0.3"

using namespace ns3;

Address32 stoa(const char *address)
{
    return Ipv4Address(address).Get();
}

ApplicationContainer RunPing(Ptr<Node> src, Address32 dst, Time interval, Time start, Time stop)
{
    PingHelper ping{Ipv4Address(dst)};
    ping.SetAttribute("Interval", TimeValue(interval));
    ApplicationContainer app = ping.Install(src);
    app.Start(start);
    app.Stop(stop);
    return app;
}

ApplicationContainer RunTraceroute(Ptr<Node> src, Address32 dst, Time start, Time stop)
{
    V4TraceRouteHelper traceroute{Ipv4Address(dst)};
    traceroute.SetAttribute("Verbose", BooleanValue(true));
    traceroute.SetAttribute("ProbeNum", UintegerValue(1));
    traceroute.SetAttribute("MaxHop", UintegerValue(100));

    ApplicationContainer app = traceroute.Install(src);

    Ptr<OutputStreamWrapper> stream = Create<OutputStreamWrapper>(&std::cout);
    DynamicCast<V4TraceRoute>(app.Get(0))->Print(stream);

    app.Start(start);
    app.Stop(stop);
    return app;
}

void InstallApps(const NodeMap &node_by_addr, double sim_time_s)
{
    Time stop = Seconds(sim_time_s);

    RunPing(node_by_addr.at(stoa(MANILA)), stoa(ROMANIA), Seconds(2), Seconds(1), stop);

    // RunTraceroute(node_by_addr.at(stoa(SRI_LANKA)), stoa(UTSC), Seconds(2), stop);

    // Add more apps here
}

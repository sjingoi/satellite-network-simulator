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

    // MANILA ground station pings ROMANIA ground station
    RunPing(node_by_addr.at(stoa(MANILA)), stoa(ROMANIA), Seconds(30), Seconds(1.0), stop);
    
    // SRI_LANKA ground station pings MANILA ground station
    RunPing(node_by_addr.at(stoa(SRI_LANKA)), stoa(MANILA), Seconds(30), Seconds(11.0), stop);

    // Run traceroute between UTSC and SRI_LANKA 10 times every 100 seconds
    for (int i = 0; i < 10; i ++) {
        RunTraceroute(node_by_addr.at(stoa(UTSC)), stoa(SRI_LANKA), Seconds(5.0 + i * 100), stop);
    }

    // Add more apps here
}

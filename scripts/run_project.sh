#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"

LEO_DENSE=(
    # Simulation / routing
    --simTime=1000
    --timeScale=1.0
    --ftInterval=60
    # Constellation shape
    --numGroups=32
    --satsPerGroup=48
    --perigee=400000
    --apogee=400000
    --inclination=53.25
    # Inter-satellite link rules
    --maxRange=1400000
    --minRange=100000
    --maxNeighbours=4
)

LEO=(
    # Simulation / routing
    --simTime=1000
    --timeScale=1.0
    --ftInterval=60
    # Constellation shape
    --numGroups=16
    --satsPerGroup=32
    --perigee=600000
    --apogee=600000
    --inclination=53.25
    # Inter-satellite link rules
    --maxRange=1400000
    --minRange=100000
    --maxNeighbours=4
)

MEO=(
    # Simulation / routing
    --simTime=1000
    --timeScale=1.0
    --ftInterval=60
    # Constellation shape
    --numGroups=8
    --satsPerGroup=8
    --perigee=2000000
    --apogee=2000000
    --inclination=60.0
    # Inter-satellite link rules
    --maxRange=1560000000
    --minRange=100000
    --maxNeighbours=4
)

MOLNYA=(
    # Simulation / routing
    --simTime=1000000
    --timeScale=1.0
    --ftInterval=60
    # Constellation shape
    --numGroups=3
    --satsPerGroup=1
    --perigee=7379160
    --apogee=45746540
    --inclination=63.4
    --argPeri=270
    # Inter-satellite link rules
    --maxRange=999999999999
    --minRange=0
    --maxNeighbours=2
)

GEO=(
    # Simulation / routing
    --simTime=1000000
    --timeScale=1.0
    --ftInterval=60
    # Constellation shape
    --numGroups=1
    --satsPerGroup=3
    --perigee=35786000
    --apogee=35786000
    --inclination=0
    # Inter-satellite link rules
    --maxRange=80000000
    --minRange=0
    --maxNeighbours=2
)

"$ROOT/build/sim" "${MOLNYA[@]}" "$@"

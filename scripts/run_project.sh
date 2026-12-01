#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"

LEO=(
    # Simulation / routing
    --simTime=500
    --ftInterval=60
    # Constellation shape
    --numGroups=16
    --satsPerGroup=32
    --constellationType=0
    --perigee=600000
    --apogee=600000
    # Inter-satellite link rules
    --maxRange=1400000
    --minRange=100000
    --maxNeighbours=4
)

MEO=(
    # Simulation / routing
    --simTime=500
    --ftInterval=60
    # Constellation shape
    --numGroups=16
    --satsPerGroup=32
    --constellationType=0
    --perigee=10000000
    --apogee=10000000
    # Inter-satellite link rules
    --maxRange=1560000000
    --minRange=100000
    --maxNeighbours=4
)

"$ROOT/build/sim" "${LEO[@]}" "$@"

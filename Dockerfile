FROM rust:1.98.1-trixie AS build

RUN apt-get update && apt-get install -y --no-install-recommends \
    cmake ninja-build python3 pkg-config libxkbcommon-dev \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /opt/starnet
ARG BUILD_JOBS=2
ENV CMAKE_BUILD_PARALLEL_LEVEL=$BUILD_JOBS \
    CARGO_BUILD_JOBS=$BUILD_JOBS

COPY scripts/install_dependencies.sh scripts/
RUN bash scripts/install_dependencies.sh \
    -DCMAKE_INSTALL_LIBDIR=lib \
    -DNS3_ENABLED_MODULES=core,network,internet,point-to-point,csma,applications,internet-apps

COPY CMakeLists.txt ./
COPY src/ src/
COPY orbit_sim/ orbit_sim/
RUN cmake -S . -B build -G Ninja \
    -DCMAKE_BUILD_TYPE=Release \
    -DCMAKE_PREFIX_PATH=/opt/starnet/dependencies/ns3-install \
    && cmake --build build \
    && strip build/sim

FROM debian:trixie-slim

RUN apt-get update && apt-get install -y --no-install-recommends \
    tini libsqlite3-0 libstdc++6 libvulkan1 mesa-vulkan-drivers libegl1 libgl1 libgl1-mesa-dri \
    libx11-6 libxcursor1 libxi6 libxkbcommon-x11-0 libxrandr2 \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /opt/starnet
COPY --from=build /opt/starnet/build/sim build/sim
COPY --from=build /opt/starnet/dependencies/ns3-install/lib/*.so dependencies/ns3-install/lib/
COPY assets/ assets/
COPY scripts/run_project.sh scripts/

RUN mkdir forwarding_tables && chown 10001:10001 forwarding_tables
ENV XDG_CACHE_HOME=/tmp/starnet-cache
USER 10001:10001

ENTRYPOINT ["tini", "--", "bash", "scripts/run_project.sh"]
CMD ["--headless"]

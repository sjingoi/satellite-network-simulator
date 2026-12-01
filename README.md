# Satellite Network Simulator

Satellite network simulation built on **ns-3** (C++) with a **Rust** orbital visualizer.

## Docker

Build from the repository root:

```bash
docker build -t starnet-sim .
```

Run the default dense LEO preset without a display:

```bash
docker run --rm starnet-sim
```

To try a smaller run and keep the forwarding-table CSVs on the host:

```bash
mkdir -p forwarding_tables
docker run --rm \
  --user "$(id -u):$(id -g)" \
  --mount "type=bind,src=$PWD/forwarding_tables,dst=/opt/starnet/forwarding_tables" \
  starnet-sim --headless --numGroups=4 --satsPerGroup=8 --simTime=5 \
    --perigee=2000000 --apogee=2000000 --maxRange=15000000
```

Arguments after the image name replace Docker's default `--headless` argument.
Include it when customizing a run without a display. Use
`docker run --rm starnet-sim --PrintHelp` to list simulator options.

### Visualizer on Linux

On a Linux desktop with X11 or XWayland, use `xauth` on the host to pass a
display cookie to the container. The image includes Mesa software rendering,
so this command does not require passing through a GPU.

```bash
(
  mkdir -p forwarding_tables
  auth_file="$(mktemp)"
  trap 'rm -f "$auth_file"' EXIT
  xauth nlist "$DISPLAY" | sed 's/^..../ffff/' | xauth -f "$auth_file" nmerge -

  docker run --rm --user "$(id -u):$(id -g)" \
    --env DISPLAY --env XAUTHORITY=/tmp/starnet.xauth \
    --mount "type=bind,src=$PWD/forwarding_tables,dst=/opt/starnet/forwarding_tables" \
    --volume /tmp/.X11-unix:/tmp/.X11-unix:ro \
    --volume "$auth_file:/tmp/starnet.xauth:ro" \
    starnet-sim --numGroups=4 --satsPerGroup=8 --simTime=15 --timeScale=1 \
      --perigee=2000000 --apogee=2000000 --maxRange=15000000
)
```

## Dependencies

For a native build, install a C++20 compiler, CMake ≥ 3.22, Ninja, Git,
Python 3, Rust (Docker uses 1.98.1), and OpenGL/X11 dev libraries.

```bash
sudo apt install build-essential cmake ninja-build git python3 \
  libgl1-mesa-dev libx11-dev libxcursor-dev libxrandr-dev libxi-dev
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

Fetched automatically: ns-3 3.45, Corrosion 0.6.1, `glam`, `kiss3d`.

## Scripts

Run all scripts from the repository root.

### 1. Install dependencies

Clones and builds ns-3 into `dependencies/`. Only needed once.

```bash
bash scripts/install_dependencies.sh
```

### 2. Build

Compiles the C++ simulator and Rust library into `build/`.

```bash
bash scripts/build_project.sh
```

### 3. Run

Launches the simulator.

```bash
bash scripts/run_project.sh
```

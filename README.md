# Satellite Network Simulator

Satellite network simulation built on **ns-3** (C++) with a **Rust** orbital visualizer.

<img width="606" height="622" alt="Screenshot From 2026-12-01 04-18-05" src="https://github.com/user-attachments/assets/8e8af7aa-780b-4ca7-9389-75e14d9969a6" />

## Dependencies

Install yourself: C++20 compiler, CMake ≥ 3.22, GNU Make, Git, Python 3, Rust ≥ 1.85, OpenGL/X11 dev libraries.

```bash
sudo apt install build-essential cmake git python3 \
  libgl1-mesa-dev libx11-dev libxcursor-dev libxrandr-dev libxi-dev
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -y
export PATH="$HOME/.cargo/bin:$PATH"
```
<img width="606" alt="Screenshot From 2026-12-01 04-25-09" src="https://github.com/user-attachments/assets/94ae5d9f-ab9e-4804-91f3-236eb627bd91" /> 
  
Fetched automatically: ns-3 3.45, Corrosion 0.6.1, `glam`, `kiss3d`.

## Installation and Usage

Run all scripts from the repository root.

### 1. Install dependencies

Clones and builds ns-3 into `dependencies/`. Only needed once.

```bash
bash scripts/install_dependencies.sh
```

This may take a while so you can go on a nice walk or scroll reels in the meantime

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

### 4. Different Topologies

Create a or use an exsiting  list of command line arguments in `run_project.sh` to define a topology, then pass the command line aruments into the first arguments of the simulator:

```
"$ROOT/build/sim" "${NAME_OF_TOPOLOGY[@]}" "$@"
```

### 5. Install Apps

At the start of the program, the simulator will install NS3 apps onto any of the nodes. To add an app, modify the `InstallApps` function in `apps.cc`. The simulator must be recompiled as in step 2.

## Documentation

<img width="606" alt="image" src="https://github.com/user-attachments/assets/f703de96-8064-4a9a-ac99-5c8f85b03907" />

This project has 4 main components: ns3 packet simulator, orbit simulator, topology/routing, and the visualizer.

### Packet Simulator
The packet simulator uses ns-3 and has 3 main components: Ipv4SatRouting, SatChannel, and SatNetDevice.

#### Ipv4SatRouting

`Ipv4SatRouting` extends ns-3's IPv4 routing protocol interface. It asks the Rust orbital simulator for the next hop based on the local IPv4 address, final destination, and current positions derived from the simulation time.

#### SatNetDevice

`SatNetDevice` acts as the interface of a node. It provides the device address, accepts packets from the routing protocol, and passes transmissions to its attached `SatChannel`. We do not use ARP. Instead we derive the mac address from the IP address. We are okay with this because if we implemented an actual satellite network, we would pre-compute the arp table without needing the handshake, which behaves identically to our derived mac addresses.

#### SatChannel

`SatChannel` simulates the links between satellites. Although all satellites share the same `SatChannel`, they are only able to communicate with satellites they are actively connected to based on the network topology determined in the rust code. The propagation delay is calculated for each packet induvidually based on the phyical state of the satellites in the orbit simulator.

### Orbit Simulator

`orbits.rs` handles the fundumental calculations related to orbital mechanics. Most importantly, this module is able to determine positions of objects in orbit given time.

### Topology/Routing

#### Constellation Topology

As defined in `constellation.rs`, Each constellation is comprised of groups of satellites and ground stations. Each satellite can connect to a fixed number of other satellites, which are the links between satellites. We determine who connects to who at the start of the program by first precomputing the topology of the consteallation. This is done by iterating through all the satellites and choosing other satellites that are between a minimum and maximum distance. There are several ways we can decide which satellites to choose. Currently, we choose the closest satellties that are between this range.

#### Routing

Once the topology has been defined at each future point in the simulation, the forwarding tables for each satellites at each of these time intervals are calculated using the forward search algorithm, similar to what was covered in lecture.

### Visualizer

The visualizer gets the time as determined by the NS3 packet simulator, satellite positions based on the orbit simulator, and links from the topology. It then uses the kiss3d library to render everything.

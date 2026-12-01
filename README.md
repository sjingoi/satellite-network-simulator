# Satellite Network Simulator

Satellite network simulation built on **ns-3** (C++) with a **Rust** orbital visualizer.

## Dependencies

Install yourself: C++20 compiler, CMake ≥ 3.22, Ninja, Git, Python 3, Rust ≥ 1.85, OpenGL/X11 dev libraries.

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

## Documentation
This project has 2 main components: the orbital simulator + visualizer and the packet simulator.

### Packet Simulator
The packet simulator uses ns-3 and has 3 main components: Ipv4SatRouting, SatChannel, and SatNetDevice.

#### Ipv4SatRouting

`Ipv4SatRouting` implements ns-3's IPv4 routing protocol interface. For outgoing packets, it asks the orbital simulator for the next hop based on the local IPv4 address, final destination, and current simulation time. For incoming packets, it delivers packets addressed to the local node and forwards other packets using the same next-hop calculation. It currently assumes each node has a loopback interface and one satellite interface, with one IPv4 address on the satellite interface. Major functions include:
- `Ipv4SatRouting::RouteOutput` — selects the next hop for an outgoing IPv4 packet.
- `Ipv4SatRouting::RouteInput` — delivers packets addressed to the local node or forwards other packets to their next hop.

#### SatNetDevice

`SatNetDevice` is the ns-3 network device attached to each simulated node. It provides the device address, accepts packets from IPv4, and passes transmissions to its attached `SatChannel`. It reports point-to-point behavior. We have a deterministic way of deriving the Mac address from the IP address by taking the IP address `XX:XX:XX:XX` and turning it into a Mac address of `00:00:XX:XX:XX:XX`. Thus, this does not use ARP. On reception, it passes the packet to ns-3 through the device's receive callback.
- `SatNetDevice::Send` / `SendFrom` — pass outgoing packets to the attached channel.
- `SatNetDevice::ReceiveFromChannel` — passes a received packet up to ns-3 through the receive callback.

#### SatChannel

`SatChannel` connects the satellite devices. For a transmission, it reads the IPv4 destination from the packet, asks the orbital simulator to select the next hop, and delivers the packet only to the attached device whose address matches that next hop. Delivery is scheduled after the propagation delay reported by the orbital simulator plus the packet's transmission time at a fixed 10 Mbps data rate.
- `SatChannel::Transmit` — selects the next-hop device and schedules packet delivery after propagation and transmission delay.
- `SatChannel::Attach` — registers a device with the channel.



#### 
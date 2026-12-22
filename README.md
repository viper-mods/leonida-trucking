# Leonida Trucking (`viper_leonida_trucking`)

Native `#![no_std]` GTA VI trucking and freight delivery mod for the [VIper](https://github.com/viper-community/viper) framework.

## Features

- **8 Verified GTA VI 1.0.2.1 Leonida Freight Depots**:
  - **Chatfield Storage & Logistics** (Vice City Downtown)
  - **Frank's Freight** (Vice City Industrial / Port)
  - **VCIA Airport Cargo** (Vice City Intl Airport)
  - **Southside Storage** (Vice City Southside)
  - **Key Lento Supply Depot** (Leonida Keys)
  - **Grassrivers Freight Outpost** (Grassrivers)
  - **June Import & Export** (Port Gellhorn)
  - **A. C. Refinery & Warehouse** (Ambrosia)
- **3 Contract Tiers**:
  - **Short Haul** — local Vice City / neighboring depot runs
  - **Cross-County Freight** — medium-to-long interstate hauls
  - **High-Value Express** — long-distance high-value & tanker contracts with larger bonuses
- **Semi-Truck + Hitchable Trailer Support**:
  - Spawn a ready-to-drive semi-truck (`Cartright Hauler`, `MTL Packer`, or `'81 JoBuilt Phantom Custom`) with a matched hitchable cargo trailer (`trailers`, `freighttrailer`, `trailerfuel`, `trailerjetfuel`, `trailerbox`, `trailerlivestock`, `graintrailer`, `trailerwyman`).
  - Or bring your own semi-truck and auto-attach a contract trailer directly behind your rig.
  - Live detachment detection warns you if the trailer unhitches, marks it on the map, and lets you re-hitch in one click.
- **GPS Routing, Live HUD & Payouts**:
  - Automatic GPS waypoint + destination objective & delivery zone blips.
  - Live HUD showing destination, remaining distance, cargo integrity %, and hitch status.
  - Clean cash payouts with an **Intact Cargo Bonus**, configurable **Payout Multiplier** (`0.5x`–`3.0x`), and **5 Persistent Trucker Career Ranks** saved to `mods/leonida-trucking/store.txt`:
    1. *Rookie Driver* (0+ deliveries, +0% bonus)
    2. *Regional Hauler* (3+ deliveries, +5% bonus)
    3. *Highway Veteran* (8+ deliveries, +10% bonus)
    4. *Interstate Captain* (15+ deliveries, +15% bonus)
    5. *Leonida Freight Baron* (25+ deliveries, +25% bonus)
- **In-Game Mod Menu & VIper Launcher UI**:
  - Opens with your auto-assigned `F5`–`F12` Mod Menu key (configured in VIper Launcher -> **Key Bindings**).
  - Optional unbound quick hotkeys (`start_contract`, `cancel_contract`, `rehitch_trailer`).
  - Custom dark-mode configuration UI (`viper_leonida_trucking.ui.html`) inside VIper Launcher -> **Installed Mods**.

## Building & Testing

```sh
# Run unit tests on host
cargo test --target $(rustc -vV | awk '/host:/ {print $2}')

# Build Windows x64 VIper DLL
cargo build --release --locked
```

Output DLL: `target/x86_64-pc-windows-msvc/release/viper_leonida_trucking.dll`.

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).

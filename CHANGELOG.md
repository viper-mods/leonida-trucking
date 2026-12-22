# Changelog

## v0.1.1-beta.1

- **Fixed missing map blips**: Depot blips are now self-healing (re-checked every 2 seconds on the game tick instead of only once during `on_start` before `blip_mgr` initializes) and use `BlipType::OBJECTIVE` + `BlipType::BLUE` so all 8 freight depots render clearly on both the pause map and minimap.
- **Exact GTA VI 1.0.2.1 Depot Coordinates**: Replaced approximate coordinates with 8 exact in-game GTA VI 1.0.2.1 freight, logistics, warehouse, and refinery POI locations across Vice City, Leonida Keys, Grassrivers, Port Gellhorn, and Ambrosia (`Chatfield Storage & Logistics`, `Frank's Freight`, `VCIA Airport Cargo`, `Southside Storage`, `Key Lento Supply Depot`, `Grassrivers Freight Outpost`, `June Import & Export`, `A. C. Refinery & Warehouse`).
- **Startup Confirmation Toast**: Displays a one-time notification once the 8 depot blips are live on the map, showing your bound Mod Menu key.

## v0.1.0

- Initial release of **Leonida Trucking** (`viper_leonida_trucking.dll`) for GTA VI (VIper).
- 8 verified freight depots across Vice City, Leonida Keys, Grassrivers, Port Gellhorn, and Ambrosia with toggleable map blips and drive-in depot detection.
- 3 contract tiers (**Short Haul**, **Cross-County Freight**, **High-Value Express**) with distance-matched routes, verified GTA VI semi-trucks (`hauler`, `packer`, `phantom3`), and 8 hitchable trailer types (`trailers`, `freighttrailer`, `trailerfuel`, `trailerjetfuel`, `trailerbox`, `trailerlivestock`, `graintrailer`, `trailerwyman`).
- Automatic trailer hitching (`ATTACH_VEHICLE_TO_TRAILER`), detachment detection with flashing trailer blip, and one-click Re-Hitch.
- Automatic GPS routing (`set_waypoint`), live distance & trailer-health HUD, delivery zone detection, intact-cargo cash bonus, configurable payout multiplier (`0.5x`–`3.0x`), and 5 persistent trucker career ranks saved to `store.txt`.
- Standardized in-game Mod Menu (`m.mod_menu`), optional unbound hotkeys (`start_contract`, `cancel_contract`, `rehitch_trailer`), clean hot-reload `on_unload` cleanup, and custom VIper Launcher configuration UI (`viper_leonida_trucking.ui.html`).

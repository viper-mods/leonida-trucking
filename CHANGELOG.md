# Changelog

## v0.1.1

Promoted stable release incorporating all beta fixes verified in-game:
- **Self-Healing Map Blips & Exact GTA VI `1.0.2.1` Depots**: All 8 Leonida freight depots use `BlipType::OBJECTIVE` + `BlipType::BLUE` (auto-recreated on tick once the map loads and across save reloads) at exact in-game GTA VI `1.0.2.1` freight/logistics POI coordinates (`Chatfield Storage & Logistics`, `Frank's Freight`, `VCIA Airport Cargo`, `Southside Storage`, `Key Lento Highway Depot`, `Grassrivers Freight Outpost`, `June Import & Export`, `A. C. Refinery & Warehouse`), plus a startup confirmation toast showing your Mod Menu key.
- **Road-Node & Lane-Heading Rig Spawning**: Queries `PATH::GET_CLOSEST_VEHICLE_NODE_WITH_HEADING` + `ground_z`, cleans up previous Free Roam rigs and nearby ambient traffic, zeros velocity, and grounds both tractor and trailer via `VEHICLE::SET_VEHICLE_ON_GROUND_PROPERLY` so rigs never clip or flip.
- **Loaded Fifth-Wheel Semi-Trailers & Raised Landing Gear**: Uses the verified 12.37 m fifth-wheel semi-trailer (`trailers`, `0xFE29572E616C25AD`) across all tiers, automatically equips cargo/container custom items (`Vehicle::custom_items` / `add_custom_item`), and raises trailer landing gear (`VEHICLE::SET_TRAILER_LEGS_RAISED`) on hitch.
- **Road-Snapped Street Drop-Offs**: Snaps every contract's delivery drop-off, yellow objective blip, 30 m drop-off ring, and GPS route onto the open street outside the destination depot (plus a 65 m approach prompt).
- **Zero-Lag Real-Time Distance HUD**: Flushes `UI_MSG_QUEUE` (`clear_help_text`) before each changed distance/cargo update so km readouts stay accurate at highway speed.

## v0.1.1-beta.4

- **Loaded Cargo Semi-Trailers & Raised Landing Gear**: Automatically equips cargo/container custom items (`Vehicle::custom_items` / `add_custom_item`) onto spawned `trailers` rigs so they spawn loaded instead of an empty blue container-chassis skeleton, and raises trailer landing gear (`VEHICLE::SET_TRAILER_LEGS_RAISED`) on hitch.
- **Road-Snapped Street Drop-Offs**: Automatically snaps every contract's delivery drop-off point, yellow objective blip, radius ring, and GPS route to the nearest open road node outside the destination depot (both at dispatch and when approaching within 250 m), widens the drop-off zone to 30 m, and shows a clear approach prompt within 65 m so deliveries never get stuck behind closed garage doors.
- **Zero-Lag Real-Time Distance HUD**: Flushes `UI_MSG_QUEUE` (`clear_help_text`) before each HUD update and only redraws when the distance/cargo text changes, eliminating multi-second km readout lag at highway speed.

## v0.1.1-beta.3

- **100% Verified Fifth-Wheel Semi-Trailer Compatibility**: Verified every GTA VI `1.0.2.1` trailer bounding box in the live vehicle catalog and removed non-fifth-wheel models (`freighttrailer` 18.76 m railcar, `trailerfuel` 3.35 m portable skid, `trailerjetfuel` 5.04 m airport tug cart, `trailerwyman` 5.97 m kit-car trailer, `trailerlivestock` 7.39 m pickup trailer). All Short Haul, Cross-County, and High-Value Express contracts now spawn the genuine 12.37 m fifth-wheel semi-trailer (`trailers`, `0xFE29572E616C25AD`) with distinct cargo manifests and exact 10.5 m fifth-wheel alignment behind every semi-truck.

## v0.1.1-beta.2

- **Road-Node & Heading Aligned Rig Spawning**: Queries GTA VI's road network (`PATH::GET_CLOSEST_VEHICLE_NODE_WITH_HEADING`) + terrain `ground_z` before spawning any semi-truck + trailer so rigs always spawn on open roads aligned with the lane — never clipped into fences, canopies, or junkyards.
- **Anti-Flip Physics & Cleanup**: Automatically deletes any previous Free Roam rig before spawning a new one, clears ambient traffic within 22 m of the spawn pad, zeros spawn velocity, grounds both tractor and trailer via `VEHICLE::SET_VEHICLE_ON_GROUND_PROPERLY` (`h,b,i32,b->b`), and retries fifth-wheel hitching cleanly across frames.
- **Fixed Short Haul Cargo Hitching**: Removed non-fifth-wheel agricultural/utility trailers (`graintrailer`, `trailerbox`) so every Short Haul, Cross-County, and Express contract uses genuine fifth-wheel semi-trailers (`trailers`, `freighttrailer`, `trailerfuel`, `trailerlivestock`, `trailerjetfuel`, `trailerwyman`) that hitch reliably to all semi-trucks.
- **Moved Key Lento Depot Out of Junkyard**: Updated Key Lento Supply Depot from the cramped Pay 'n' Spray junkyard to the open highway `247 Gas - Key Lento` pad (`-2015.70, -5346.50, 7.00`).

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

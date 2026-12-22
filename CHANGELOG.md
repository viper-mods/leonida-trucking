# Changelog

## v0.1.0

- Initial release of **Leonida Trucking** (`viper_leonida_trucking.dll`) for GTA VI (VIper).
- 8 verified freight depots across Vice City, Leonida Keys, Grassrivers, Port Gellhorn, and Ambrosia with toggleable map blips and drive-in depot detection.
- 3 contract tiers (**Short Haul**, **Cross-County Freight**, **High-Value Express**) with distance-matched routes, verified GTA VI semi-trucks (`hauler`, `packer`, `phantom3`), and 8 hitchable trailer types (`trailers`, `freighttrailer`, `trailerfuel`, `trailerjetfuel`, `trailerbox`, `trailerlivestock`, `graintrailer`, `trailerwyman`).
- Automatic trailer hitching (`ATTACH_VEHICLE_TO_TRAILER`), detachment detection with flashing trailer blip, and one-click Re-Hitch.
- Automatic GPS routing (`set_waypoint`), live distance & trailer-health HUD, delivery zone detection, intact-cargo cash bonus, configurable payout multiplier (`0.5x`–`3.0x`), and 5 persistent trucker career ranks saved to `store.txt`.
- Standardized in-game Mod Menu (`m.mod_menu`), optional unbound hotkeys (`start_contract`, `cancel_contract`, `rehitch_trailer`), clean hot-reload `on_unload` cleanup, and custom VIper Launcher configuration UI (`viper_leonida_trucking.ui.html`).

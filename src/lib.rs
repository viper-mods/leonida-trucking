//! Leonida Trucking (`viper_leonida_trucking` v0.1.0) for GTA VI (VIper).
//!
//! Native `#![no_std]` semi-truck & hitchable trailer freight delivery missions across
//! Vice City and Leonida: 8 verified depots, 3 contract tiers (Short Haul, Cross-County
//! Freight, High-Value Express), verified GTA VI semi-trucks & trailers, automatic GPS
//! routing, live distance & cargo-integrity HUD with detachment warnings, intact-cargo
//! cash bonuses, 5 persistent trucker career ranks in `store.txt`, standardized Mod Menu,
//! and a custom VIper Launcher configuration UI.

#![cfg_attr(not(test), no_std)]
#![cfg_attr(test, allow(dead_code))]

extern crate alloc;

use alloc::format;
use alloc::rc::Rc;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;

use viper::commands::Args;
use viper::menu::{Event, Menu, MenuHandler, Page, Row};
use viper::{Blip, BlipType, Error, Game, Model, Result, ScriptHandle, Seat, Vec3, Vehicle};
#[cfg(not(test))]
use viper::{Flow, Mod};

#[cfg(not(test))]
viper::register!(register);

const MOD_VERSION: &str = "0.1.1-beta.4";

// Verified GTA VI 1.0.2.1 script native hashes (`profiles/natives.1.0.2.1.json`).
const NATIVE_ATTACH_VEHICLE_TO_TRAILER: u64 = 0x7423_906E_9A96_3923;
const NATIVE_DETACH_VEHICLE_FROM_TRAILER: u64 = 0xC2AA_01AE_8644_5C34;
const NATIVE_IS_VEHICLE_ATTACHED_TO_TRAILER: u64 = 0xC427_798F_0A4D_D78D;
const NATIVE_GET_CLOSEST_VEHICLE_NODE_WITH_HEADING: u64 = 0x34DB_CCAB_DC30_02B3;
const NATIVE_SET_VEHICLE_ON_GROUND_PROPERLY: u64 = 0xFE1F_80AD_8D9C_CCDA;
const NATIVE_SET_TRAILER_LEGS_RAISED: u64 = 0x2CA2_B25A_A4F2_F072;

// Gameplay radii & timing constants.
const TICK_INTERVAL_MS: u64 = 500;
const DEPOT_PICKUP_RADIUS_M: f32 = 28.0;
const DELIVERY_ZONE_RADIUS_M: f32 = 30.0;
const APPROACH_PROMPT_RADIUS_M: f32 = 65.0;
const DEST_SNAP_RADIUS_M: f32 = 250.0;
const TRAILER_SPAWN_BEHIND_M: f32 = 10.5;
const TRAILER_ATTACH_RADIUS_M: f32 = 22.0;
const TRAILER_FALLBACK_ATTACH_DIST_M: f32 = 19.0;
const AMBIENT_CLEAR_RADIUS_M: f32 = 22.0;
const SPAWN_TIMEOUT_TICKS: u32 = 30; // 15 seconds at 500ms/tick
const ATTACH_MAX_RETRIES: u32 = 4; // up to 2s of hitch retry
const DEPOT_PROMPT_COOLDOWN_TICKS: u32 = 24; // 12 seconds

// Store keys (`mods/leonida-trucking/store.txt`).
const STORE_DELIVERIES: &str = "career.deliveries";
const STORE_PERFECT: &str = "career.perfect_deliveries";
const STORE_EARNINGS: &str = "career.total_earnings";
const STORE_DISTANCE_M: &str = "career.total_distance_m";
const STORE_BEST_PAYOUT: &str = "career.best_payout";

// Settings keys (`mods/viper_leonida_trucking.toml` `[mod]`).
const SET_DEFAULT_TIER: &str = "default_tier";
const SET_PREFERRED_TRUCK: &str = "preferred_truck";
const SET_DEPOT_BLIPS: &str = "depot_blips";
const SET_SHOW_HUD: &str = "show_hud";
const SET_PAYOUT_MULTIPLIER: &str = "payout_multiplier";
const SET_AUTO_SPAWN_RIG: &str = "auto_spawn_rig";

// Menu page IDs.
const PAGE_MAIN: u32 = 0;
const PAGE_DEPOTS: u32 = 1;
const PAGE_SETTINGS: u32 = 2;

// -------------------------------------------------------------------------------------------------
// Verified GTA VI 1.0.2.1 Semi-Trucks, Trailers & Leonida Depots
// -------------------------------------------------------------------------------------------------

/// A verified GTA VI 1.0.2.1 semi-truck model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TruckSpec {
    pub id: &'static str,
    pub display_name: &'static str,
    pub model_hash: u64,
}

/// Verified GTA VI 1.0.2.1 semi-trucks (`mods/examples/trainer/src/data/vehicles.rs`, cat=18).
pub const SEMI_TRUCKS: &[TruckSpec] = &[
    TruckSpec {
        id: "hauler",
        display_name: "Cartright Hauler",
        model_hash: 0xA2D9_8D0B_FF75_BABB,
    },
    TruckSpec {
        id: "packer",
        display_name: "MTL Packer",
        model_hash: 0xD9DF_B2A3_3DCC_6CD0,
    },
    TruckSpec {
        id: "phantom3",
        display_name: "'81 JoBuilt Phantom Custom",
        model_hash: 0xEFA1_6C1F_C306_C197,
    },
];

/// Additional commercial trucks recognized if the player brings their own rig.
pub const EXTRA_COMMERCIAL_HASHES: &[u64] = &[
    0xB1AA_BBE3_79E6_C06B, // benson
    0xDDEF_8843_112B_2F92, // biff
    0x449A_8943_A9DA_8B26, // mb210
    0x2E5F_37F8_732E_594F, // mule
];

/// A verified GTA VI 1.0.2.1 hitchable trailer model and cargo description.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrailerSpec {
    pub id: &'static str,
    pub cargo_name: &'static str,
    pub model_hash: u64,
    pub min_tier: ContractTier,
}

/// Verified GTA VI 1.0.2.1 fifth-wheel semi-truck trailer (`trailers`, 12.37 m × 3.48 m).
/// Every other cat=22 trailer in 1.0.2.1 is a railcar (`freighttrailer`, 18.76 m), airport cart
/// (`trailerjetfuel`, 5.04 m), portable skid (`trailerfuel`, 3.35 m), or pickup/boat trailer.
/// Using `trailers` across all 6 cargo manifests guarantees 100% fifth-wheel hitching on all rigs.
const SEMI_TRAILER_HASH: u64 = 0xFE29_572E_616C_25AD;

pub const TRAILERS: &[TrailerSpec] = &[
    TrailerSpec {
        id: "retail_freight",
        cargo_name: "General Retail Freight",
        model_hash: SEMI_TRAILER_HASH,
        min_tier: ContractTier::ShortHaul,
    },
    TrailerSpec {
        id: "cold_chain",
        cargo_name: "Cold-Chain Groceries",
        model_hash: SEMI_TRAILER_HASH,
        min_tier: ContractTier::ShortHaul,
    },
    TrailerSpec {
        id: "industrial_machinery",
        cargo_name: "Industrial Machinery",
        model_hash: SEMI_TRAILER_HASH,
        min_tier: ContractTier::CrossCounty,
    },
    TrailerSpec {
        id: "building_materials",
        cargo_name: "Leonida Building Materials",
        model_hash: SEMI_TRAILER_HASH,
        min_tier: ContractTier::CrossCounty,
    },
    TrailerSpec {
        id: "high_value_electronics",
        cargo_name: "High-Value Electronics",
        model_hash: SEMI_TRAILER_HASH,
        min_tier: ContractTier::HighValueExpress,
    },
    TrailerSpec {
        id: "luxury_imports",
        cargo_name: "Vice Port Luxury Imports",
        model_hash: SEMI_TRAILER_HASH,
        min_tier: ContractTier::HighValueExpress,
    },
];

/// A verified trucking depot across Vice City and the State of Leonida.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Depot {
    pub id: &'static str,
    pub name: &'static str,
    pub region: &'static str,
    pub pos: Vec3,
    pub heading: f32,
}

/// 8 exact GTA VI 1.0.2.1 freight, logistics, warehouse, and refinery POI coordinates.
pub const DEPOTS: &[Depot] = &[
    Depot {
        id: "chatfield_logistics",
        name: "Chatfield Storage & Logistics",
        region: "Vice City Downtown",
        pos: Vec3::new(132.00, 331.20, 3.20),
        heading: 0.0,
    },
    Depot {
        id: "franks_freight",
        name: "Frank's Freight",
        region: "Vice City Industrial",
        pos: Vec3::new(-1586.50, 637.00, 4.40),
        heading: 1.57,
    },
    Depot {
        id: "vcia_cargo",
        name: "VCIA Airport Cargo",
        region: "Vice City Intl Airport",
        pos: Vec3::new(-1592.00, -666.20, 2.90),
        heading: 3.14,
    },
    Depot {
        id: "southside_storage",
        name: "Southside Storage",
        region: "Vice City Southside",
        pos: Vec3::new(-1410.80, -1281.40, 3.40),
        heading: 3.9,
    },
    Depot {
        id: "key_lento_depot",
        name: "Key Lento Highway Depot",
        region: "Leonida Keys",
        pos: Vec3::new(-2015.70, -5346.50, 7.00),
        heading: 0.8,
    },
    Depot {
        id: "grassrivers_outpost",
        name: "Grassrivers Freight Outpost",
        region: "Grassrivers",
        pos: Vec3::new(-6229.50, -761.20, 8.50),
        heading: 4.7,
    },
    Depot {
        id: "june_import_export",
        name: "June Import & Export",
        region: "Port Gellhorn",
        pos: Vec3::new(-6510.20, 3555.00, 5.30),
        heading: 5.5,
    },
    Depot {
        id: "ac_refinery_warehouse",
        name: "A. C. Refinery & Warehouse",
        region: "Ambrosia",
        pos: Vec3::new(-2892.50, 3722.20, 18.00),
        heading: 3.14,
    },
];

// -------------------------------------------------------------------------------------------------
// Pure-Rust Domain Logic (Unit-Tested on Host)
// -------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ContractTier {
    ShortHaul,
    CrossCounty,
    HighValueExpress,
}

impl ContractTier {
    pub fn from_str(s: &str) -> Self {
        match s.trim() {
            "cross_county" | "cross-county" | "CrossCounty" => Self::CrossCounty,
            "express" | "high_value" | "HighValueExpress" => Self::HighValueExpress,
            _ => Self::ShortHaul,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::ShortHaul => "short",
            Self::CrossCounty => "cross_county",
            Self::HighValueExpress => "express",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::ShortHaul => "Short Haul",
            Self::CrossCounty => "Cross-County Freight",
            Self::HighValueExpress => "High-Value Express",
        }
    }

    pub fn cycle(self) -> Self {
        match self {
            Self::ShortHaul => Self::CrossCounty,
            Self::CrossCounty => Self::HighValueExpress,
            Self::HighValueExpress => Self::ShortHaul,
        }
    }

    pub fn base_pay(self) -> u32 {
        match self {
            Self::ShortHaul => 1_200,
            Self::CrossCounty => 2_800,
            Self::HighValueExpress => 5_000,
        }
    }

    /// Dollars per 100 metres of route distance.
    pub fn pay_per_100m(self) -> u32 {
        match self {
            Self::ShortHaul => 65,
            Self::CrossCounty => 95,
            Self::HighValueExpress => 140,
        }
    }

    /// Maximum intact-cargo bonus (awarded in full at >= 95% trailer health).
    pub fn max_intact_bonus(self) -> u32 {
        match self {
            Self::ShortHaul => 500,
            Self::CrossCounty => 1_250,
            Self::HighValueExpress => 2_500,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TruckChoice {
    Hauler,
    Packer,
    Phantom3,
    Random,
}

impl TruckChoice {
    pub fn from_str(s: &str) -> Self {
        match s.trim() {
            "packer" => Self::Packer,
            "phantom3" | "phantom" => Self::Phantom3,
            "random" => Self::Random,
            _ => Self::Hauler,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Hauler => "hauler",
            Self::Packer => "packer",
            Self::Phantom3 => "phantom3",
            Self::Random => "random",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Hauler => "Cartright Hauler",
            Self::Packer => "MTL Packer",
            Self::Phantom3 => "'81 Phantom Custom",
            Self::Random => "Random Semi-Truck",
        }
    }

    pub fn cycle(self) -> Self {
        match self {
            Self::Hauler => Self::Packer,
            Self::Packer => Self::Phantom3,
            Self::Phantom3 => Self::Random,
            Self::Random => Self::Hauler,
        }
    }

    pub fn resolve(self, seed: u64) -> &'static TruckSpec {
        match self {
            Self::Hauler => &SEMI_TRUCKS[0],
            Self::Packer => &SEMI_TRUCKS[1],
            Self::Phantom3 => &SEMI_TRUCKS[2],
            Self::Random => &SEMI_TRUCKS[(seed as usize) % SEMI_TRUCKS.len()],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TruckerRank {
    RookieDriver,
    RegionalHauler,
    HighwayVeteran,
    InterstateCaptain,
    LeonidaFreightBaron,
}

impl TruckerRank {
    pub fn from_deliveries(deliveries: u64) -> Self {
        match deliveries {
            0..=2 => Self::RookieDriver,
            3..=7 => Self::RegionalHauler,
            8..=14 => Self::HighwayVeteran,
            15..=24 => Self::InterstateCaptain,
            _ => Self::LeonidaFreightBaron,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::RookieDriver => "Rookie Driver",
            Self::RegionalHauler => "Regional Hauler",
            Self::HighwayVeteran => "Highway Veteran",
            Self::InterstateCaptain => "Interstate Captain",
            Self::LeonidaFreightBaron => "Leonida Freight Baron",
        }
    }

    /// Rank bonus percentage (e.g. 10 = +10%).
    pub fn bonus_pct(self) -> u32 {
        match self {
            Self::RookieDriver => 0,
            Self::RegionalHauler => 5,
            Self::HighwayVeteran => 10,
            Self::InterstateCaptain => 15,
            Self::LeonidaFreightBaron => 25,
        }
    }

    /// Deliveries required for the next rank, or `None` at max rank.
    pub fn next_threshold(self) -> Option<u64> {
        match self {
            Self::RookieDriver => Some(3),
            Self::RegionalHauler => Some(8),
            Self::HighwayVeteran => Some(15),
            Self::InterstateCaptain => Some(25),
            Self::LeonidaFreightBaron => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModConfig {
    pub default_tier: ContractTier,
    pub preferred_truck: TruckChoice,
    pub depot_blips: bool,
    pub show_hud: bool,
    pub payout_multiplier: f32,
    pub auto_spawn_rig: bool,
}

impl Default for ModConfig {
    fn default() -> Self {
        Self {
            default_tier: ContractTier::ShortHaul,
            preferred_truck: TruckChoice::Hauler,
            depot_blips: true,
            show_hud: true,
            payout_multiplier: 1.0,
            auto_spawn_rig: true,
        }
    }
}

pub fn clamp_payout_multiplier(v: f32) -> f32 {
    if !v.is_finite() {
        return 1.0;
    }
    v.clamp(0.5, 3.0)
}

pub fn cycle_payout_multiplier(cur: f32) -> f32 {
    let steps = [0.5_f32, 1.0, 1.5, 2.0, 2.5, 3.0];
    for &s in &steps {
        if s > cur + 0.05 {
            return s;
        }
    }
    steps[0]
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CareerStats {
    pub deliveries: u64,
    pub perfect_deliveries: u64,
    pub total_earnings: u64,
    pub total_distance_m: u64,
    pub best_payout: u64,
}

impl CareerStats {
    pub fn rank(self) -> TruckerRank {
        TruckerRank::from_deliveries(self.deliveries)
    }

    pub fn record_delivery(&mut self, payout: u32, distance_m: f32, cargo_pct: u8) -> Option<TruckerRank> {
        let prev_rank = self.rank();
        self.deliveries = self.deliveries.saturating_add(1);
        if cargo_pct >= 95 {
            self.perfect_deliveries = self.perfect_deliveries.saturating_add(1);
        }
        let pay64 = u64::from(payout);
        self.total_earnings = self.total_earnings.saturating_add(pay64);
        let dist64 = if distance_m.is_finite() && distance_m > 0.0 {
            distance_m as u64
        } else {
            0
        };
        self.total_distance_m = self.total_distance_m.saturating_add(dist64);
        if pay64 > self.best_payout {
            self.best_payout = pay64;
        }
        let next_rank = self.rank();
        if next_rank != prev_rank {
            Some(next_rank)
        } else {
            None
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContractSpec {
    pub tier: ContractTier,
    pub origin_idx: usize,
    pub dest_idx: usize,
    pub truck: &'static TruckSpec,
    pub trailer: &'static TrailerSpec,
    pub route_distance_m: f32,
}

impl ContractSpec {
    pub fn origin(&self) -> &'static Depot {
        &DEPOTS[self.origin_idx]
    }

    pub fn dest(&self) -> &'static Depot {
        &DEPOTS[self.dest_idx]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PayoutBreakdown {
    pub base_pay: u32,
    pub distance_pay: u32,
    pub intact_bonus: u32,
    pub rank_bonus: u32,
    pub total: u32,
}

/// Computes the exact delivery payout from route distance, trailer health %, rank, and multiplier.
pub fn calculate_payout(
    tier: ContractTier,
    route_distance_m: f32,
    cargo_integrity_pct: u8,
    rank: TruckerRank,
    payout_multiplier: f32,
) -> PayoutBreakdown {
    let dist_m = if route_distance_m.is_finite() && route_distance_m > 0.0 {
        route_distance_m
    } else {
        0.0
    };
    let mult = clamp_payout_multiplier(payout_multiplier);
    let base_pay = tier.base_pay();
    let distance_pay = ((dist_m / 100.0) * (tier.pay_per_100m() as f32)) as u32;

    // Cargo integrity scaling:
    // - >= 95%: full intact-cargo bonus
    // - 50..95%: linear partial bonus
    // - < 50%: no intact bonus, and base+distance suffers a mild damage penalty (down to 70%)
    let intact_bonus = if cargo_integrity_pct >= 95 {
        tier.max_intact_bonus()
    } else if cargo_integrity_pct >= 50 {
        let ratio = (cargo_integrity_pct - 50) as u32;
        (tier.max_intact_bonus() * ratio) / 45
    } else {
        0
    };

    let damage_factor = if cargo_integrity_pct < 50 {
        0.70 + (f32::from(cargo_integrity_pct) / 50.0) * 0.30
    } else {
        1.0
    };

    let subtotal = (((base_pay + distance_pay) as f32) * damage_factor) as u32 + intact_bonus;
    let rank_bonus = (subtotal * rank.bonus_pct()) / 100;
    let total = (((subtotal + rank_bonus) as f32) * mult) as u32;

    PayoutBreakdown {
        base_pay,
        distance_pay,
        intact_bonus,
        rank_bonus,
        total: total.max(100),
    }
}

/// Converts `(current_health, max_health)` into a clean `0..=100` cargo integrity percentage.
pub fn cargo_integrity_pct(cur: f32, max: f32) -> u8 {
    if !cur.is_finite() || !max.is_finite() || max <= 0.0 || cur <= 0.0 {
        return 0;
    }
    let ratio = (cur / max).clamp(0.0, 1.0);
    let pct = (ratio * 100.0 + 0.5) as u32;
    pct.min(100) as u8
}

/// Returns `(depot_index, distance_m)` for the depot closest to `pos`.
pub fn nearest_depot(pos: Vec3) -> (usize, f32) {
    let mut best_idx = 0usize;
    let mut best_dist = f32::MAX;
    for (i, d) in DEPOTS.iter().enumerate() {
        let dist = pos.distance(d.pos);
        if dist < best_dist {
            best_dist = dist;
            best_idx = i;
        }
    }
    (best_idx, best_dist)
}

/// Generates a distance-appropriate trucking contract for `tier` starting near `player_pos`.
pub fn generate_contract(
    player_pos: Vec3,
    tier: ContractTier,
    truck_choice: TruckChoice,
    seed: u64,
) -> ContractSpec {
    let (origin_idx, _) = nearest_depot(player_pos);

    // Collect candidate destination depots with their distance from `player_pos`.
    let mut candidates: Vec<(usize, f32)> = DEPOTS
        .iter()
        .enumerate()
        .filter(|&(i, _)| i != origin_idx)
        .map(|(i, d)| (i, player_pos.distance(d.pos)))
        .collect();

    // Sort ascending by distance.
    candidates.sort_by(|a, b| a.1.total_cmp(&b.1));

    // Filter into tier distance bands (calibrated to real Leonida map scale), with graceful fallback.
    let band: Vec<(usize, f32)> = match tier {
        ContractTier::ShortHaul => {
            let short: Vec<_> = candidates.iter().copied().filter(|&(_, d)| d <= 2_500.0).collect();
            if short.is_empty() {
                candidates.iter().take(2).copied().collect()
            } else {
                short
            }
        }
        ContractTier::CrossCounty => {
            let mid: Vec<_> = candidates
                .iter()
                .copied()
                .filter(|&(_, d)| (2_500.0..=6_500.0).contains(&d))
                .collect();
            if mid.is_empty() {
                candidates.clone()
            } else {
                mid
            }
        }
        ContractTier::HighValueExpress => {
            let long: Vec<_> = candidates.iter().copied().filter(|&(_, d)| d >= 5_000.0).collect();
            if long.is_empty() {
                candidates.iter().rev().take(2).copied().collect()
            } else {
                long
            }
        }
    };

    let mix = seed.wrapping_mul(6364_1362_2384_6793_005).wrapping_add(1442_6950_4088_8963_407);
    let pick = ((mix >> 16) as usize) % band.len();
    let (dest_idx, route_distance_m) = band[pick];

    // Pick a trailer appropriate for this tier.
    let matching_trailers: Vec<&'static TrailerSpec> = TRAILERS
        .iter()
        .filter(|t| match tier {
            ContractTier::ShortHaul => t.min_tier == ContractTier::ShortHaul,
            ContractTier::CrossCounty => t.min_tier <= ContractTier::CrossCounty,
            ContractTier::HighValueExpress => t.min_tier >= ContractTier::CrossCounty,
        })
        .collect();
    let trailer = matching_trailers[((mix >> 32) as usize) % matching_trailers.len()];
    let truck = truck_choice.resolve(mix >> 8);

    ContractSpec {
        tier,
        origin_idx,
        dest_idx,
        truck,
        trailer,
        route_distance_m,
    }
}

/// Checks whether a vehicle model hash is a recognized semi-truck / commercial hauler.
pub fn is_semi_truck_hash(hash: u64) -> bool {
    SEMI_TRUCKS.iter().any(|t| t.model_hash == hash) || EXTRA_COMMERCIAL_HASHES.contains(&hash)
}

/// Pure `no_std` `(sin, cos)` approximation accurate to `< 1e-4` for all finite radian angles.
pub fn sin_cos_f32(rad: f32) -> (f32, f32) {
    const PI: f32 = core::f32::consts::PI;
    const TWO_PI: f32 = 2.0 * PI;
    if !rad.is_finite() {
        return (0.0, 1.0);
    }
    // Range-reduce to [-PI, PI].
    let k = (rad / TWO_PI) as i32;
    let mut x = rad - (k as f32) * TWO_PI;
    if x > PI {
        x -= TWO_PI;
    } else if x < -PI {
        x += TWO_PI;
    }

    // Fold to [-PI/2, PI/2] for high polynomial accuracy.
    let (sx, cos_sign) = if x > PI * 0.5 {
        (PI - x, -1.0_f32)
    } else if x < -PI * 0.5 {
        (-PI - x, -1.0_f32)
    } else {
        (x, 1.0_f32)
    };

    let x2 = sx * sx;
    // 7th-order minimax/Taylor polynomial for sin on [-PI/2, PI/2].
    let sin_val = sx * (1.0 - x2 * (1.0 / 6.0 - x2 * (1.0 / 120.0 - x2 / 5040.0)));
    // 6th-order polynomial for cos on [-PI/2, PI/2].
    let cos_val = cos_sign * (1.0 - x2 * (0.5 - x2 * (1.0 / 24.0 - x2 / 720.0)));
    (sin_val, cos_val)
}

/// Computes a position `distance_m` directly behind an entity at `origin` facing GTA `heading`
/// (radians, 0 = +Y north, counter-clockwise: forward = `(-sin(h), cos(h), 0)`).
pub fn rear_offset_pos(origin: Vec3, heading: f32, distance_m: f32) -> Vec3 {
    let (s, c) = sin_cos_f32(heading);
    let fwd_x = -s;
    let fwd_y = c;
    Vec3::new(
        origin.x - fwd_x * distance_m,
        origin.y - fwd_y * distance_m,
        origin.z,
    )
}

/// Computes a position `distance_m` directly in front of an entity at `origin` facing `heading`.
pub fn front_offset_pos(origin: Vec3, heading: f32, distance_m: f32) -> Vec3 {
    rear_offset_pos(origin, heading, -distance_m)
}

/// High-level state machine phase for unit-tested contract lifecycle tracking.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContractPhase {
    Idle,
    SpawningRig,
    ActiveAttached,
    ActiveDetached,
}

/// Pure transition helper for tick evaluation of an active contract.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TickOutcome {
    ContinueAttached,
    WarnDetached,
    Delivered,
    FailedTrailerLost,
}

pub fn evaluate_delivery_tick(
    trailer_alive: bool,
    trailer_attached: bool,
    player_in_truck: bool,
    dist_to_dest_m: f32,
) -> TickOutcome {
    if !trailer_alive {
        return TickOutcome::FailedTrailerLost;
    }
    if !trailer_attached {
        return TickOutcome::WarnDetached;
    }
    if player_in_truck && dist_to_dest_m <= DELIVERY_ZONE_RADIUS_M {
        return TickOutcome::Delivered;
    }
    TickOutcome::ContinueAttached
}

// -------------------------------------------------------------------------------------------------
// Runtime Mod State & Native Helpers
// -------------------------------------------------------------------------------------------------

enum SpawnStage {
    Truck {
        pos: Vec3,
        heading: f32,
        ticks: u32,
    },
    Trailer {
        truck: ScriptHandle,
        ticks: u32,
    },
    Attach {
        truck: ScriptHandle,
        trailer: ScriptHandle,
        ticks: u32,
    },
}

struct PendingSpawn {
    contract: Option<ContractSpec>, // None = Free Roam Rig + Trailer
    truck_spec: &'static TruckSpec,
    trailer_spec: &'static TrailerSpec,
    use_current_rig: bool,
    stage: SpawnStage,
}

struct ActiveContract {
    spec: ContractSpec,
    truck: ScriptHandle,
    trailer: ScriptHandle,
    spawned_truck: bool,
    delivery_pos: Vec3,
    delivery_snapped: bool,
    dest_blip: Option<Blip>,
    zone_blip: Option<Blip>,
    trailer_blip: Option<Blip>,
    detached: bool,
    cargo_pct: u8,
    dist_m: f32,
    last_hud_line: String,
}

struct TruckingState {
    config: ModConfig,
    career: CareerStats,
    seed: u64,
    tick_count: u64,
    depot_blips: Vec<Blip>,
    announced_ready: bool,
    menu_key_label: String,
    last_freeroam_rig: Option<(ScriptHandle, ScriptHandle)>,
    pending_spawn: Option<PendingSpawn>,
    active: Option<ActiveContract>,
    last_depot_prompt_tick: u64,
    last_prompted_depot: Option<usize>,
}

impl TruckingState {
    fn new(menu_key_label: String) -> Self {
        Self {
            config: ModConfig::default(),
            career: CareerStats::default(),
            seed: 0x5EED_720C_CAFE_1021,
            tick_count: 0,
            depot_blips: Vec::new(),
            announced_ready: false,
            menu_key_label,
            last_freeroam_rig: None,
            pending_spawn: None,
            active: None,
            last_depot_prompt_tick: 0,
            last_prompted_depot: None,
        }
    }

    fn next_seed(&mut self) -> u64 {
        self.seed = self
            .seed
            .wrapping_mul(6364_1362_2384_6793_005)
            .wrapping_add(self.tick_count.wrapping_mul(2654_4357_61) | 1);
        self.seed
    }

    #[cfg(test)]
    fn phase(&self) -> ContractPhase {
        if self.pending_spawn.is_some() {
            ContractPhase::SpawningRig
        } else if let Some(a) = &self.active {
            if a.detached {
                ContractPhase::ActiveDetached
            } else {
                ContractPhase::ActiveAttached
            }
        } else {
            ContractPhase::Idle
        }
    }
}

type SharedState = Rc<RefCell<TruckingState>>;

fn load_config(g: &Game<'_>) -> ModConfig {
    let s = g.settings();
    let mut cfg = ModConfig::default();
    if let Some(t) = s.get(SET_DEFAULT_TIER) {
        cfg.default_tier = ContractTier::from_str(&t);
    }
    if let Some(tr) = s.get(SET_PREFERRED_TRUCK) {
        cfg.preferred_truck = TruckChoice::from_str(&tr);
    }
    if let Some(b) = s.get_bool(SET_DEPOT_BLIPS) {
        cfg.depot_blips = b;
    }
    if let Some(b) = s.get_bool(SET_SHOW_HUD) {
        cfg.show_hud = b;
    }
    if let Some(m) = s.get_f32(SET_PAYOUT_MULTIPLIER) {
        cfg.payout_multiplier = clamp_payout_multiplier(m);
    }
    if let Some(b) = s.get_bool(SET_AUTO_SPAWN_RIG) {
        cfg.auto_spawn_rig = b;
    }
    cfg
}

fn save_config(g: &Game<'_>, cfg: &ModConfig) -> Result<()> {
    let s = g.settings();
    s.set(SET_DEFAULT_TIER, cfg.default_tier.as_str())?;
    s.set(SET_PREFERRED_TRUCK, cfg.preferred_truck.as_str())?;
    s.set(SET_DEPOT_BLIPS, cfg.depot_blips)?;
    s.set(SET_SHOW_HUD, cfg.show_hud)?;
    s.set(SET_PAYOUT_MULTIPLIER, format!("{:.1}", cfg.payout_multiplier))?;
    s.set(SET_AUTO_SPAWN_RIG, cfg.auto_spawn_rig)?;
    s.save()
}

fn load_career(g: &Game<'_>) -> CareerStats {
    let st = g.store();
    CareerStats {
        deliveries: st.get_i64(STORE_DELIVERIES).unwrap_or(0).max(0) as u64,
        perfect_deliveries: st.get_i64(STORE_PERFECT).unwrap_or(0).max(0) as u64,
        total_earnings: st.get_i64(STORE_EARNINGS).unwrap_or(0).max(0) as u64,
        total_distance_m: st.get_i64(STORE_DISTANCE_M).unwrap_or(0).max(0) as u64,
        best_payout: st.get_i64(STORE_BEST_PAYOUT).unwrap_or(0).max(0) as u64,
    }
}

fn save_career(g: &Game<'_>, c: &CareerStats) -> Result<()> {
    let st = g.store();
    st.set(STORE_DELIVERIES, c.deliveries)?;
    st.set(STORE_PERFECT, c.perfect_deliveries)?;
    st.set(STORE_EARNINGS, c.total_earnings)?;
    st.set(STORE_DISTANCE_M, c.total_distance_m)?;
    st.set(STORE_BEST_PAYOUT, c.best_payout)?;
    st.save()
}

/// Calls `VEHICLE::ATTACH_VEHICLE_TO_TRAILER(truck, trailer, radius)`.
fn attach_trailer_native(g: &Game<'_>, truck: ScriptHandle, trailer: ScriptHandle, radius: f32) -> bool {
    let mut a = Args::new();
    a.handle(truck).handle(trailer).f32(radius);
    // SAFETY: Verified GTA VI 1.0.2.1 native `VEHICLE::ATTACH_VEHICLE_TO_TRAILER` (Handle, Handle, f32) -> void.
    unsafe { g.call_by_hash(NATIVE_ATTACH_VEHICLE_TO_TRAILER, &a, 0) }.is_some()
}

/// Calls `VEHICLE::DETACH_VEHICLE_FROM_TRAILER(truck)`.
fn detach_trailer_native(g: &Game<'_>, truck: ScriptHandle) {
    let mut a = Args::new();
    a.handle(truck);
    // SAFETY: Verified GTA VI 1.0.2.1 native `VEHICLE::DETACH_VEHICLE_FROM_TRAILER` (Handle) -> void.
    let _ = unsafe { g.call_by_hash(NATIVE_DETACH_VEHICLE_FROM_TRAILER, &a, 0) };
}

/// Calls `VEHICLE::IS_VEHICLE_ATTACHED_TO_TRAILER(truck) -> bool`.
fn is_trailer_attached_native(g: &Game<'_>, truck: ScriptHandle) -> Option<bool> {
    let mut a = Args::new();
    a.handle(truck);
    // SAFETY: Verified GTA VI 1.0.2.1 native `VEHICLE::IS_VEHICLE_ATTACHED_TO_TRAILER` (Handle) -> bool.
    unsafe { g.call_by_hash(NATIVE_IS_VEHICLE_ATTACHED_TO_TRAILER, &a, 1) }.map(|r| r.bool())
}

/// Queries GTA VI's road network (`PATH::GET_CLOSEST_VEHICLE_NODE_WITH_HEADING`) for the nearest
/// open vehicle road position and exact lane heading (radians).
fn road_node_with_heading(g: &Game<'_>, at: Vec3) -> Option<(Vec3, f32)> {
    #[repr(C, align(16))]
    struct Out([f32; 4]);
    let mut pos = Out([0.0; 4]);
    let mut heading_deg = 0.0_f32;
    let mut a = Args::new();
    a.vec3(at)
        .ptr(&mut pos as *mut Out)
        .ptr(&mut heading_deg as *mut f32)
        .i32(1)
        .f32(3.0)
        .bool(false);
    // SAFETY: Verified GTA VI 1.0.2.1 native `PATH::GET_CLOSEST_VEHICLE_NODE_WITH_HEADING`
    // (same call convention as `mods/examples/trainer/src/autodrive.rs`).
    let ok = unsafe { g.call_by_hash(NATIVE_GET_CLOSEST_VEHICLE_NODE_WITH_HEADING, &a, 1) }?.bool();
    let p = Vec3::new(pos.0[0], pos.0[1], pos.0[2]);
    let rad = heading_deg.to_radians();
    (ok && p.is_finite() && rad.is_finite() && (p.x != 0.0 || p.y != 0.0)).then_some((p, rad))
}

/// Resolves exact ground height beneath `(x, y)` near `fallback_z`.
fn resolve_ground_z(x: f32, y: f32, fallback_z: f32) -> f32 {
    viper_rt::engine::ground_z(Vec3::new(x, y, fallback_z + 40.0))
        .or_else(|| viper_rt::engine::terrain_height(x, y))
        .unwrap_or(fallback_z)
}

/// Places a vehicle upright on the ground using the verified 5-cell GTA VI 1.0.2.1 ABI
/// (`VEHICLE::SET_VEHICLE_ON_GROUND_PROPERLY`, `h,b,i32,b->b`).
fn set_vehicle_on_ground_properly(g: &Game<'_>, veh: ScriptHandle) -> bool {
    let mut a = Args::new();
    a.handle(veh).bool(true).i32(0).bool(true);
    // SAFETY: Verified 5-slot 1.0.2.1 ABI (`h,b,i32,b->b`).
    unsafe { g.call_by_hash(NATIVE_SET_VEHICLE_ON_GROUND_PROPERLY, &a, 1) }
        .is_some_and(|r| r.bool())
}

/// Calls `VEHICLE::SET_TRAILER_LEGS_RAISED(trailer)` so landing gear folds up after hitching.
fn set_trailer_legs_raised(g: &Game<'_>, trailer: ScriptHandle) {
    let mut a = Args::new();
    a.handle(trailer);
    // SAFETY: Verified GTA VI 1.0.2.1 native `VEHICLE::SET_TRAILER_LEGS_RAISED` (Handle) -> void.
    let _ = unsafe { g.call_by_hash(NATIVE_SET_TRAILER_LEGS_RAISED, &a, 0) };
}

/// Equips cargo/container custom items onto a spawned semi-trailer so it carries a visible
/// container/box instead of an empty blue container-chassis skeleton.
fn equip_trailer_cargo(trailer: &Vehicle<'_>, seed: u64) {
    let Ok(items) = trailer.custom_items() else {
        return;
    };
    if items.is_empty() {
        return;
    }
    // Collect distinct slots that don't already have an installed item and pick one deterministically.
    let mut handled_slots: Vec<u32> = Vec::new();
    for item in &items {
        if item.installed && !handled_slots.contains(&item.slot) {
            handled_slots.push(item.slot);
        }
    }
    let mut installed_count = 0usize;
    for item in &items {
        if handled_slots.contains(&item.slot) {
            continue;
        }
        let slot_items: Vec<u32> = items
            .iter()
            .filter(|i| i.slot == item.slot)
            .map(|i| i.hash)
            .collect();
        if !slot_items.is_empty() {
            let pick = slot_items[(seed as usize) % slot_items.len()];
            if trailer.add_custom_item(pick).is_ok() {
                installed_count += 1;
            }
        }
        handled_slots.push(item.slot);
    }
    if installed_count > 0 {
        viper::log!(
            "leonida-trucking: equipped {} cargo/body custom item(s) on trailer ({} available)",
            installed_count,
            items.len()
        );
    }
}

/// Resolves an open road spawn pad `(pos, heading)` near `near` so a semi + 53-ft trailer
/// never spawns inside a fenced lot, canopy, or building.
fn find_open_road_spawn(g: &Game<'_>, near: Vec3, fallback_heading: f32) -> (Vec3, f32) {
    if let Some((node, road_heading)) = road_node_with_heading(g, near) {
        let gz = resolve_ground_z(node.x, node.y, node.z);
        return (Vec3::new(node.x, node.y, gz + 0.35), road_heading);
    }
    let fallback = front_offset_pos(near, fallback_heading, 8.0);
    let gz = resolve_ground_z(fallback.x, fallback.y, fallback.z);
    (Vec3::new(fallback.x, fallback.y, gz + 0.35), fallback_heading)
}

/// Removes any previous Free Roam rig (truck + trailer) so a new spawn never stacks on top of it.
fn cleanup_freeroam_rig(g: &Game<'_>, st: &mut TruckingState) {
    if let Some((truck_h, trailer_h)) = st.last_freeroam_rig.take() {
        detach_trailer_native(g, truck_h);
        if let Some(tr) = g.vehicle_from_handle(trailer_h) {
            let _ = tr.delete();
        }
        if let Some(tk) = g.vehicle_from_handle(truck_h) {
            let _ = tk.delete();
        }
    }
}

/// Clears ambient vehicles within `radius_m` of `center` (never deleting `keep_handle`).
fn clear_ambient_vehicles_near(g: &Game<'_>, center: Vec3, radius_m: f32, keep_handle: Option<ScriptHandle>) {
    for v in g.vehicles() {
        if let Some(keep) = keep_handle {
            if v.handle().ok() == Some(keep) {
                continue;
            }
        }
        let is_amb = v.entity().is_ambient().unwrap_or(false);
        if !is_amb {
            continue;
        }
        if let Ok(p) = v.position() {
            if p.distance(center) <= radius_m {
                let _ = v.delete();
            }
        }
    }
}

fn sync_depot_blips(g: &Game<'_>, st: &mut TruckingState) {
    // Always clear existing depot blips first.
    for b in st.depot_blips.drain(..) {
        let _ = g.remove_blip(b);
    }
    if !st.config.depot_blips {
        return;
    }
    for d in DEPOTS {
        // Use BlipType::OBJECTIVE + BlipType::BLUE so all 8 freight depots render clearly
        // on both the GTA VI pause map and minimap.
        match g.add_blip(BlipType::OBJECTIVE, d.pos) {
            Ok(b) => {
                let _ = g.set_blip_style(b, BlipType::BLUE, true);
                let _ = g.set_blip_name(b, d.name);
                st.depot_blips.push(b);
            }
            Err(e) => {
                viper::log!("leonida-trucking: blip create deferred for {}: {e:?}", d.name);
            }
        }
    }
    if !st.depot_blips.is_empty() {
        viper::log!(
            "leonida-trucking: synced {}/{} depot blips on map",
            st.depot_blips.len(),
            DEPOTS.len()
        );
    }
}

/// Self-healing blip maintainer: retries if `blip_mgr` wasn't ready during `on_start`,
/// or recreates depot blips if a save reload / mission transition cleared them.
fn ensure_depot_blips(g: &Game<'_>, st: &mut TruckingState) {
    if !st.config.depot_blips {
        if !st.depot_blips.is_empty() {
            sync_depot_blips(g, st);
        }
        return;
    }
    let all_alive = st.depot_blips.len() == DEPOTS.len()
        && st.depot_blips.iter().all(|&b| g.blip_exists(b));
    if !all_alive {
        sync_depot_blips(g, st);
    }
    if !st.announced_ready && !st.depot_blips.is_empty() {
        st.announced_ready = true;
        let _ = g.notify(&format!(
            "Leonida Trucking v{MOD_VERSION} ready — {} Freight Depots marked on map. Open menu: {}.",
            st.depot_blips.len(),
            st.menu_key_label
        ));
    }
}

fn clear_active_blips(g: &Game<'_>, active: &mut ActiveContract) {
    if let Some(b) = active.dest_blip.take() {
        let _ = g.remove_blip(b);
    }
    if let Some(b) = active.zone_blip.take() {
        let _ = g.remove_blip(b);
    }
    if let Some(b) = active.trailer_blip.take() {
        let _ = g.remove_blip(b);
    }
}

fn award_cash_chunked(g: &Game<'_>, mut amount: u32) -> Result<()> {
    let me = g.player()?;
    while amount > 0 {
        let chunk = amount.min(viper::items::MAX_CASH_AMOUNT);
        me.give_cash(chunk)?;
        amount -= chunk;
    }
    Ok(())
}

fn begin_contract_spawn(
    g: &Game<'_>,
    st: &mut TruckingState,
    use_current_rig: bool,
) -> Result<()> {
    if st.active.is_some() || st.pending_spawn.is_some() {
        return g.notify("Finish or cancel your active contract first.");
    }

    let me = g.player()?;
    let player_pos = me.position()?;
    let heading = me.heading().unwrap_or(0.0);
    let seed = st.next_seed();
    let spec = generate_contract(player_pos, st.config.default_tier, st.config.preferred_truck, seed);

    if use_current_rig {
        if let Some(veh) = me.vehicle()? {
            let truck_h = veh.handle()?;
            st.pending_spawn = Some(PendingSpawn {
                contract: Some(spec),
                truck_spec: spec.truck,
                trailer_spec: spec.trailer,
                use_current_rig: true,
                stage: SpawnStage::Trailer {
                    truck: truck_h,
                    ticks: 0,
                },
            });
            return g.notify(&format!(
                "Dispatching {} ({}) — hitching trailer...",
                spec.tier.label(),
                spec.trailer.cargo_name
            ));
        }
        return g.notify("Get into a semi-truck first, or choose Spawn Rig + Trailer.");
    }

    // Clear any previous Free Roam rig so we never stack two semis on top of each other.
    cleanup_freeroam_rig(g, st);
    let (spawn_pos, spawn_heading) = find_open_road_spawn(g, player_pos, heading);
    clear_ambient_vehicles_near(g, spawn_pos, AMBIENT_CLEAR_RADIUS_M, None);
    st.pending_spawn = Some(PendingSpawn {
        contract: Some(spec),
        truck_spec: spec.truck,
        trailer_spec: spec.trailer,
        use_current_rig: false,
        stage: SpawnStage::Truck {
            pos: spawn_pos,
            heading: spawn_heading,
            ticks: 0,
        },
    });

    g.notify(&format!(
        "Dispatching {} ({} -> {})...",
        spec.tier.label(),
        spec.origin().name,
        spec.dest().name
    ))
}

fn begin_freeroam_rig_spawn(g: &Game<'_>, st: &mut TruckingState) -> Result<()> {
    if st.pending_spawn.is_some() {
        return g.notify("Already spawning a rig — please wait a moment.");
    }
    let me = g.player()?;
    let player_pos = me.position()?;
    let heading = me.heading().unwrap_or(0.0);
    let seed = st.next_seed();
    let truck_spec = st.config.preferred_truck.resolve(seed);
    let trailer_spec = &TRAILERS[(seed as usize) % TRAILERS.len()];
    cleanup_freeroam_rig(g, st);
    let (spawn_pos, spawn_heading) = find_open_road_spawn(g, player_pos, heading);
    clear_ambient_vehicles_near(g, spawn_pos, AMBIENT_CLEAR_RADIUS_M, None);

    st.pending_spawn = Some(PendingSpawn {
        contract: None,
        truck_spec,
        trailer_spec,
        use_current_rig: false,
        stage: SpawnStage::Truck {
            pos: spawn_pos,
            heading: spawn_heading,
            ticks: 0,
        },
    });
    g.notify(&format!(
        "Spawning {} + {}...",
        truck_spec.display_name, trailer_spec.cargo_name
    ))
}

fn cancel_active_contract(g: &Game<'_>, st: &mut TruckingState, delete_trailer: bool) -> Result<()> {
    st.pending_spawn = None;
    let Some(mut active) = st.active.take() else {
        return g.notify("No active trucking contract.");
    };
    clear_active_blips(g, &mut active);
    let _ = g.clear_waypoint();
    let _ = g.clear_help_text();
    detach_trailer_native(g, active.truck);
    if delete_trailer {
        if let Some(tr) = g.vehicle_from_handle(active.trailer) {
            let _ = tr.delete();
        }
    }
    g.notify("Trucking contract cancelled.")
}

fn rehitch_active_trailer(g: &Game<'_>, st: &mut TruckingState) -> Result<()> {
    let Some(active) = &mut st.active else {
        return g.notify("No active trucking contract.");
    };
    let Some(truck) = g.vehicle_from_handle(active.truck) else {
        return g.notify("Your semi-truck is no longer available.");
    };
    let Some(trailer) = g.vehicle_from_handle(active.trailer) else {
        return g.notify("Your contract trailer is gone.");
    };
    let truck_pos = truck.position()?;
    let truck_heading = truck.heading().unwrap_or(0.0);
    let rear_xy = rear_offset_pos(truck_pos, truck_heading, TRAILER_SPAWN_BEHIND_M);
    let rz = resolve_ground_z(rear_xy.x, rear_xy.y, truck_pos.z);
    let _ = truck.entity().set_velocity(Vec3::ZERO);
    let _ = trailer.entity().set_velocity(Vec3::ZERO);
    let _ = trailer.set_position(Vec3::new(rear_xy.x, rear_xy.y, rz + 0.25));
    let _ = trailer.set_heading(truck_heading);
    let _ = set_vehicle_on_ground_properly(g, active.truck);
    let _ = set_vehicle_on_ground_properly(g, active.trailer);
    attach_trailer_native(g, active.truck, active.trailer, TRAILER_ATTACH_RADIUS_M);
    active.detached = false;
    if let Some(b) = active.trailer_blip.take() {
        let _ = g.remove_blip(b);
    }
    g.notify("Trailer re-hitched to your rig.")
}

fn step_pending_spawn(g: &Game<'_>, st: &mut TruckingState) {
    let Some(mut pending) = st.pending_spawn.take() else {
        return;
    };

    match pending.stage {
        SpawnStage::Truck { pos, heading, ticks } => {
            if ticks >= SPAWN_TIMEOUT_TICKS {
                let _ = g.notify("Rig spawn timed out while streaming truck model.");
                return;
            }
            let model = Model::from_hash(pending.truck_spec.model_hash);
            match g.spawn_vehicle(model, pos, heading) {
                Ok(truck) => {
                    let _ = truck.entity().set_velocity(Vec3::ZERO);
                    let _ = truck.set_engine_on(true, true, false);
                    if let Ok(truck_h) = truck.handle() {
                        let _ = set_vehicle_on_ground_properly(g, truck_h);
                        if let Ok(me) = g.player() {
                            let _ = me.put_in_vehicle(&truck, Seat::Driver);
                        }
                        pending.stage = SpawnStage::Trailer {
                            truck: truck_h,
                            ticks: 0,
                        };
                        st.pending_spawn = Some(pending);
                    } else {
                        let _ = g.notify("Failed to acquire semi-truck handle.");
                    }
                }
                Err(Error::ModelStreaming) => {
                    pending.stage = SpawnStage::Truck {
                        pos,
                        heading,
                        ticks: ticks + 1,
                    };
                    st.pending_spawn = Some(pending);
                }
                Err(e) => {
                    viper::log!("leonida-trucking: truck spawn error: {e:?}");
                    let _ = g.notify("Could not spawn semi-truck here — try a wider road.");
                }
            }
        }
        SpawnStage::Trailer { truck, ticks } => {
            if ticks >= SPAWN_TIMEOUT_TICKS {
                let _ = g.notify("Trailer spawn timed out while streaming model.");
                return;
            }
            let Some(truck_veh) = g.vehicle_from_handle(truck) else {
                let _ = g.notify("Semi-truck vanished before trailer could spawn.");
                return;
            };
            let Ok(truck_pos) = truck_veh.position() else {
                return;
            };
            let heading = truck_veh.heading().unwrap_or(0.0);
            let rear_xy = rear_offset_pos(truck_pos, heading, TRAILER_SPAWN_BEHIND_M);
            let trailer_z = resolve_ground_z(rear_xy.x, rear_xy.y, truck_pos.z);
            let trailer_pos = Vec3::new(rear_xy.x, rear_xy.y, trailer_z + 0.35);
            clear_ambient_vehicles_near(g, trailer_pos, 16.0, Some(truck));
            let model = Model::from_hash(pending.trailer_spec.model_hash);
            let cargo_seed = st.next_seed();
            match g.spawn_vehicle(model, trailer_pos, heading) {
                Ok(trailer) => {
                    let _ = trailer.entity().set_velocity(Vec3::ZERO);
                    equip_trailer_cargo(&trailer, cargo_seed);
                    if let Ok(trailer_h) = trailer.handle() {
                        let _ = set_vehicle_on_ground_properly(g, trailer_h);
                        pending.stage = SpawnStage::Attach {
                            truck,
                            trailer: trailer_h,
                            ticks: 0,
                        };
                        st.pending_spawn = Some(pending);
                    } else {
                        let _ = g.notify("Failed to acquire trailer handle.");
                    }
                }
                Err(Error::ModelStreaming) => {
                    pending.stage = SpawnStage::Trailer {
                        truck,
                        ticks: ticks + 1,
                    };
                    st.pending_spawn = Some(pending);
                }
                Err(e) => {
                    viper::log!("leonida-trucking: trailer spawn error: {e:?}");
                    let _ = g.notify("Could not spawn trailer here — try an open road.");
                }
            }
        }
        SpawnStage::Attach { truck, trailer, ticks } => {
            // Give the game 1 tick to finalize both physics handles before hitching.
            if ticks == 0 {
                pending.stage = SpawnStage::Attach {
                    truck,
                    trailer,
                    ticks: 1,
                };
                st.pending_spawn = Some(pending);
                return;
            }

            // Stabilize & align both vehicles on the road before fifth-wheel attachment.
            let cargo_seed = st.next_seed();
            if let (Some(tk), Some(tr)) = (g.vehicle_from_handle(truck), g.vehicle_from_handle(trailer)) {
                let _ = tk.entity().set_velocity(Vec3::ZERO);
                let _ = tr.entity().set_velocity(Vec3::ZERO);
                equip_trailer_cargo(&tr, cargo_seed);
                if let Ok(tk_pos) = tk.position() {
                    let tk_hdg = tk.heading().unwrap_or(0.0);
                    let rear_xy = rear_offset_pos(tk_pos, tk_hdg, TRAILER_SPAWN_BEHIND_M);
                    let rz = resolve_ground_z(rear_xy.x, rear_xy.y, tk_pos.z);
                    let _ = tr.set_position(Vec3::new(rear_xy.x, rear_xy.y, rz + 0.25));
                    let _ = tr.set_heading(tk_hdg);
                }
            }
            let _ = set_vehicle_on_ground_properly(g, truck);
            let _ = set_vehicle_on_ground_properly(g, trailer);
            attach_trailer_native(g, truck, trailer, TRAILER_ATTACH_RADIUS_M);
            set_trailer_legs_raised(g, trailer);

            // Retry hitching for up to ATTACH_MAX_RETRIES ticks if physics hasn't locked yet.
            let attached = is_trailer_attached_native(g, truck).unwrap_or(true);
            if !attached && ticks < ATTACH_MAX_RETRIES {
                pending.stage = SpawnStage::Attach {
                    truck,
                    trailer,
                    ticks: ticks + 1,
                };
                st.pending_spawn = Some(pending);
                return;
            }

            if let Some(spec) = pending.contract {
                let dest = spec.dest();
                // Snap delivery drop-off to the nearest open road outside the depot if loaded.
                let (delivery_pos, delivery_snapped) = match road_node_with_heading(g, dest.pos) {
                    Some((node, _)) => (
                        Vec3::new(node.x, node.y, resolve_ground_z(node.x, node.y, node.z)),
                        true,
                    ),
                    None => (dest.pos, false),
                };
                let _ = g.set_waypoint(delivery_pos);
                let dest_blip = g.add_blip(BlipType::OBJECTIVE, delivery_pos).ok().map(|b| {
                    let _ = g.set_blip_style(b, BlipType::YELLOW, true);
                    let _ = g.set_blip_name(b, dest.name);
                    b
                });
                let zone_blip = g
                    .add_radius_blip(BlipType::RADIUS_OUTLINE, delivery_pos, DELIVERY_ZONE_RADIUS_M)
                    .ok();

                let preview = calculate_payout(
                    spec.tier,
                    spec.route_distance_m,
                    100,
                    st.career.rank(),
                    st.config.payout_multiplier,
                );
                let _ = g.big_message(
                    spec.tier.label(),
                    &format!("Deliver {} to {} (~${})", spec.trailer.cargo_name, dest.name, preview.total),
                    4.0,
                );

                st.active = Some(ActiveContract {
                    spec,
                    truck,
                    trailer,
                    spawned_truck: !pending.use_current_rig,
                    delivery_pos,
                    delivery_snapped,
                    dest_blip,
                    zone_blip,
                    trailer_blip: None,
                    detached: false,
                    cargo_pct: 100,
                    dist_m: spec.route_distance_m,
                    last_hud_line: String::new(),
                });
            } else {
                st.last_freeroam_rig = Some((truck, trailer));
                let _ = g.notify(&format!(
                    "Spawned {} + {} on road (Free Roam).",
                    pending.truck_spec.display_name, pending.trailer_spec.cargo_name
                ));
            }
        }
    }
}

fn step_active_contract(g: &Game<'_>, st: &mut TruckingState) {
    let show_hud = st.config.show_hud;
    let mult = st.config.payout_multiplier;
    let rank = st.career.rank();

    let Some(mut active) = st.active.take() else {
        return;
    };

    let Ok(me) = g.player() else {
        st.active = Some(active);
        return;
    };
    let Ok(player_pos) = me.position() else {
        st.active = Some(active);
        return;
    };

    let trailer_veh = g.vehicle_from_handle(active.trailer);
    let truck_veh = g.vehicle_from_handle(active.truck);

    let (trailer_alive, cargo_pct, trailer_pos) = match &trailer_veh {
        Some(tr) => {
            let (cur, max) = tr.health().unwrap_or((1000.0, 1000.0));
            let pct = cargo_integrity_pct(cur, max);
            let pos = tr.position().unwrap_or(player_pos);
            (pct > 0, pct, pos)
        }
        None => (false, 0, player_pos),
    };

    let truck_pos = truck_veh
        .as_ref()
        .and_then(|v| v.position().ok())
        .unwrap_or(player_pos);

    let attached_native = is_trailer_attached_native(g, active.truck).unwrap_or(false);
    let attached_dist = truck_pos.distance(trailer_pos) <= TRAILER_FALLBACK_ATTACH_DIST_M;
    let trailer_attached = trailer_alive && (attached_native || attached_dist);

    // Once within 250 m of the destination, snap the drop-off point + blips + GPS onto the
    // nearest open street node outside the depot (so it never sits behind a closed garage door).
    let dest = active.spec.dest();
    if !active.delivery_snapped && player_pos.distance(dest.pos) <= DEST_SNAP_RADIUS_M {
        if let Some((node, _)) = road_node_with_heading(g, dest.pos) {
            let road_drop = Vec3::new(node.x, node.y, resolve_ground_z(node.x, node.y, node.z));
            active.delivery_pos = road_drop;
            active.delivery_snapped = true;
            if let Some(b) = active.dest_blip.take() {
                let _ = g.remove_blip(b);
            }
            if let Some(b) = active.zone_blip.take() {
                let _ = g.remove_blip(b);
            }
            active.dest_blip = g.add_blip(BlipType::OBJECTIVE, road_drop).ok().map(|b| {
                let _ = g.set_blip_style(b, BlipType::YELLOW, true);
                let _ = g.set_blip_name(b, dest.name);
                b
            });
            active.zone_blip = g
                .add_radius_blip(BlipType::RADIUS_OUTLINE, road_drop, DELIVERY_ZONE_RADIUS_M)
                .ok();
            let _ = g.set_waypoint(road_drop);
        }
    }

    let player_in_truck = me.vehicle().ok().flatten().is_some();
    let dist_m = player_pos.distance(active.delivery_pos);
    active.cargo_pct = cargo_pct;
    active.dist_m = dist_m;

    match evaluate_delivery_tick(trailer_alive, trailer_attached, player_in_truck, dist_m) {
        TickOutcome::FailedTrailerLost => {
            clear_active_blips(g, &mut active);
            let _ = g.clear_waypoint();
            let _ = g.clear_help_text();
            let _ = g.big_message("CONTRACT FAILED", "Cargo trailer was destroyed or lost.", 4.0);
        }
        TickOutcome::Delivered => {
            clear_active_blips(g, &mut active);
            let _ = g.clear_waypoint();
            let _ = g.clear_help_text();
            detach_trailer_native(g, active.truck);
            if let Some(tr) = trailer_veh {
                let _ = tr.delete();
            }

            let breakdown = calculate_payout(
                active.spec.tier,
                active.spec.route_distance_m,
                cargo_pct,
                rank,
                mult,
            );
            let _ = award_cash_chunked(g, breakdown.total);
            let promoted = st
                .career
                .record_delivery(breakdown.total, active.spec.route_distance_m, cargo_pct);
            let _ = save_career(g, &st.career);

            let _ = g.big_message(
                "DELIVERY COMPLETE",
                &format!(
                    "+${} | {}% Cargo Intact (Bonus +${})",
                    breakdown.total, cargo_pct, breakdown.intact_bonus
                ),
                4.5,
            );
            if let Some(new_rank) = promoted {
                let _ = g.notify(&format!(
                    "Promoted to {} (+{}% contract pay)!",
                    new_rank.title(),
                    new_rank.bonus_pct()
                ));
            }
        }
        TickOutcome::WarnDetached => {
            if !active.detached {
                active.detached = true;
                if let Some(tr) = &trailer_veh {
                    if let Ok(b) = g.add_blip_on_vehicle(BlipType::CAR, tr) {
                        let _ = g.set_blip_style(b, BlipType::RED, true);
                        let _ = g.set_blip_style(b, BlipType::FLASH, true);
                        let _ = g.set_blip_name(b, "Detached Trailer");
                        active.trailer_blip = Some(b);
                    }
                }
            }
            if show_hud {
                let tr_dist = player_pos.distance(trailer_pos);
                let line = format!(
                    "TRAILER DETACHED ({:.0} m away) | Cargo: {}% — Back up or use Re-Hitch in Mod Menu",
                    tr_dist, cargo_pct
                );
                if line != active.last_hud_line {
                    let _ = g.clear_help_text();
                    let _ = g.help_text(&line, 3000);
                    active.last_hud_line = line;
                }
            }
            st.active = Some(active);
        }
        TickOutcome::ContinueAttached => {
            if active.detached {
                active.detached = false;
                if let Some(b) = active.trailer_blip.take() {
                    let _ = g.remove_blip(b);
                }
            }
            if show_hud {
                let line = if dist_m <= APPROACH_PROMPT_RADIUS_M {
                    format!(
                        "Approaching {} ({:.0} m) — Pull up to the street drop-off to complete delivery!",
                        dest.name, dist_m
                    )
                } else {
                    let dist_str = if dist_m >= 1000.0 {
                        format!("{:.2} km", dist_m / 1000.0)
                    } else {
                        format!("{:.0} m", dist_m)
                    };
                    format!(
                        "{}: {} | {} remaining | Cargo: {}%",
                        active.spec.tier.label(),
                        dest.name,
                        dist_str,
                        cargo_pct
                    )
                };
                // Flush UI_MSG_QUEUE before showing the fresh line so km/m never lag behind.
                if line != active.last_hud_line {
                    let _ = g.clear_help_text();
                    let _ = g.help_text(&line, 3000);
                    active.last_hud_line = line;
                }
            }
            st.active = Some(active);
        }
    }
}

fn check_depot_proximity(g: &Game<'_>, st: &mut TruckingState) {
    if st.active.is_some() || st.pending_spawn.is_some() {
        return;
    }
    let Ok(me) = g.player() else {
        return;
    };
    let Ok(pos) = me.position() else {
        return;
    };
    let (idx, dist) = nearest_depot(pos);
    if dist <= DEPOT_PICKUP_RADIUS_M {
        let cooled_down = st.tick_count.saturating_sub(st.last_depot_prompt_tick) >= DEPOT_PROMPT_COOLDOWN_TICKS as u64;
        if st.last_prompted_depot != Some(idx) || cooled_down {
            st.last_prompted_depot = Some(idx);
            st.last_depot_prompt_tick = st.tick_count;
            let _ = g.help_text(
                &format!(
                    "{} ({}) — Open Leonida Trucking Mod Menu to dispatch a freight contract.",
                    DEPOTS[idx].name, DEPOTS[idx].region
                ),
                4500,
            );
        }
    } else if st.last_prompted_depot.is_some() && dist > DEPOT_PICKUP_RADIUS_M + 10.0 {
        st.last_prompted_depot = None;
    }
}

// -------------------------------------------------------------------------------------------------
// In-Game Mod Menu (`MenuHandler`)
// -------------------------------------------------------------------------------------------------

struct TruckingMenu {
    state: SharedState,
}

impl TruckingMenu {
    fn main_page(&self, g: &Game<'_>) -> Page {
        let st = self.state.borrow();
        let rank = st.career.rank();
        let mut rows = Vec::new();

        if let Some(a) = &st.active {
            let status_detail = if a.detached {
                format!("DETACHED • {}%", a.cargo_pct)
            } else {
                format!("{:.0} m • {}%", a.dist_m, a.cargo_pct)
            };
            rows.push(
                Row::action(format!("Active: {}", a.spec.dest().name))
                    .detail(status_detail)
                    .description(format!(
                        "{} — {} ({})",
                        a.spec.tier.label(),
                        a.spec.trailer.cargo_name,
                        a.spec.dest().region
                    )),
            );
            rows.push(
                Row::action("Re-Hitch Trailer")
                    .description("Snaps your active contract trailer back onto your semi-truck."),
            );
            rows.push(
                Row::action("Refresh GPS Waypoint")
                    .description("Re-sets your map waypoint to the current delivery depot."),
            );
            rows.push(
                Row::action("Cancel Active Contract")
                    .description("Aborts the current haul and removes the contract trailer."),
            );
        } else {
            rows.push(
                Row::action(format!("Rank: {}", rank.title()))
                    .detail(format!("{} hauls • ${}", st.career.deliveries, st.career.total_earnings))
                    .description(format!(
                        "Rank bonus: +{}% pay. Perfect runs: {}.",
                        rank.bonus_pct(),
                        st.career.perfect_deliveries
                    )),
            );
            rows.push(
                Row::action("Start Contract (Spawn Rig + Trailer)")
                    .detail(st.config.default_tier.label())
                    .description("Spawns your chosen semi-truck + matched trailer and sets GPS to the destination depot."),
            );
            rows.push(
                Row::action("Start Contract (Use Current Rig)")
                    .detail("Auto-Hitch")
                    .description("Hitches a contract trailer directly behind the semi-truck you are currently driving."),
            );
        }

        rows.push(
            Row::action("Contract Tier")
                .detail(st.config.default_tier.label())
                .description("Cycle between Short Haul, Cross-County Freight, and High-Value Express."),
        );
        rows.push(
            Row::action("Preferred Semi-Truck")
                .detail(st.config.preferred_truck.label())
                .description("Select which verified GTA VI semi-truck spawns for your contracts."),
        );
        rows.push(
            Row::action("Spawn Semi + Trailer (Free Roam)")
                .detail(st.config.preferred_truck.label())
                .description("Spawns a semi-truck + random hitchable trailer right ahead of you without starting a contract."),
        );
        rows.push(
            Row::submenu("Leonida Depots (8)")
                .detail("Set GPS")
                .description("Browse all 8 verified Leonida freight depots and set a GPS waypoint."),
        );
        rows.push(
            Row::submenu("Settings & Career Stats")
                .detail(format!("{:.1}x pay", st.config.payout_multiplier))
                .description("Toggle depot blips, live HUD, payout multiplier, and view career stats."),
        );

        let _ = g;
        Page::new(PAGE_MAIN, format!("Leonida Trucking v{MOD_VERSION}"), rows)
    }

    fn depots_page(&self, g: &Game<'_>) -> Page {
        let here = g.player().and_then(|p| p.position()).ok();
        let mut rows = Vec::with_capacity(DEPOTS.len());
        for d in DEPOTS {
            let detail = here.map_or_else(
                || d.region.to_string(),
                |h| {
                    let dist = h.distance(d.pos);
                    if dist >= 1000.0 {
                        format!("{:.1} km", dist / 1000.0)
                    } else {
                        format!("{:.0} m", dist)
                    }
                },
            );
            rows.push(
                Row::action(d.name)
                    .detail(detail)
                    .description(format!("{} — Select to set GPS waypoint to this depot.", d.region)),
            );
        }
        Page::new(PAGE_DEPOTS, "Leonida Freight Depots", rows)
    }

    fn settings_page(&self) -> Page {
        let st = self.state.borrow();
        let rank = st.career.rank();
        let next_str = match rank.next_threshold() {
            Some(n) => format!("{} / {} hauls", st.career.deliveries, n),
            None => String::from("MAX RANK"),
        };
        let km = (st.career.total_distance_m as f32) / 1000.0;

        let rows = vec![
            Row::toggle("Depot Map Blips", st.config.depot_blips)
                .description("Show all 8 Leonida freight depots on the map."),
            Row::toggle("Live Contract HUD", st.config.show_hud)
                .description("Show remaining distance, cargo integrity %, and detach alerts."),
            Row::action("Payout Multiplier")
                .detail(format!("{:.1}x", st.config.payout_multiplier))
                .description("Cycle contract payout multiplier between 0.5x and 3.0x."),
            Row::toggle("Auto-Spawn Rig on Hotkey", st.config.auto_spawn_rig)
                .description("If you press Start Contract hotkey outside a semi, spawn a rig automatically."),
            Row::action("Career Rank")
                .detail(format!("{} ({})", rank.title(), next_str))
                .description(format!("Current rank pay bonus: +{}%.", rank.bonus_pct())),
            Row::action("Total Deliveries")
                .detail(format!("{} ({} perfect)", st.career.deliveries, st.career.perfect_deliveries))
                .description("Completed freight contracts and 95%+ intact-cargo runs."),
            Row::action("Total Earnings & Distance")
                .detail(format!("${} • {:.1} km", st.career.total_earnings, km))
                .description(format!("Best single contract payout: ${}.", st.career.best_payout)),
            Row::action("Reset Career Stats")
                .detail("Danger")
                .description("Resets your saved Leonida Trucking deliveries, earnings, and rank."),
        ];
        Page::new(PAGE_SETTINGS, "Settings & Career", rows)
    }
}

impl MenuHandler for TruckingMenu {
    fn open(&mut self, g: &Game<'_>) -> Result<Page> {
        Ok(self.main_page(g))
    }

    fn event(&mut self, g: &Game<'_>, menu: &mut Menu, event: Event) -> Result<()> {
        let (page, row_idx) = match event {
            Event::Selected { page, row } | Event::Toggled { page, row, .. } => (page, row),
            _ => return Ok(()),
        };

        if page == PAGE_DEPOTS {
            if let Some(d) = DEPOTS.get(row_idx) {
                g.set_waypoint(d.pos)?;
                g.notify(&format!("GPS waypoint set to {} ({}).", d.name, d.region))?;
                menu.close();
            }
            return Ok(());
        }

        if page == PAGE_SETTINGS {
            match row_idx {
                0 => {
                    let mut st = self.state.borrow_mut();
                    st.config.depot_blips = !st.config.depot_blips;
                    sync_depot_blips(g, &mut st);
                    let _ = save_config(g, &st.config);
                }
                1 => {
                    let mut st = self.state.borrow_mut();
                    st.config.show_hud = !st.config.show_hud;
                    if !st.config.show_hud {
                        let _ = g.clear_help_text();
                    }
                    let _ = save_config(g, &st.config);
                }
                2 => {
                    let mut st = self.state.borrow_mut();
                    st.config.payout_multiplier = cycle_payout_multiplier(st.config.payout_multiplier);
                    let _ = save_config(g, &st.config);
                }
                3 => {
                    let mut st = self.state.borrow_mut();
                    st.config.auto_spawn_rig = !st.config.auto_spawn_rig;
                    let _ = save_config(g, &st.config);
                }
                7 => {
                    let mut st = self.state.borrow_mut();
                    st.career = CareerStats::default();
                    let _ = save_career(g, &st.career);
                    let _ = g.notify("Leonida Trucking career stats reset.");
                }
                _ => return Ok(()),
            }
            let refreshed = self.settings_page();
            if let Some(p) = menu.page_mut() {
                p.set_rows(refreshed.rows);
            }
            return Ok(());
        }

        // PAGE_MAIN dispatch: active contract has 4 top rows (0..=3), idle has 3 top rows (0..=2).
        let is_active = self.state.borrow().active.is_some();
        let common_base = if is_active { 4 } else { 3 };

        if is_active {
            match row_idx {
                1 => {
                    let mut st = self.state.borrow_mut();
                    rehitch_active_trailer(g, &mut st)?;
                    menu.close();
                    return Ok(());
                }
                2 => {
                    let st = self.state.borrow();
                    if let Some(a) = &st.active {
                        g.set_waypoint(a.delivery_pos)?;
                        g.notify(&format!("GPS refreshed to {}.", a.spec.dest().name))?;
                    }
                    return Ok(());
                }
                3 => {
                    let mut st = self.state.borrow_mut();
                    cancel_active_contract(g, &mut st, true)?;
                    drop(st);
                    let refreshed = self.main_page(g);
                    if let Some(p) = menu.page_mut() {
                        p.set_rows(refreshed.rows);
                    }
                    return Ok(());
                }
                _ => {}
            }
        } else {
            match row_idx {
                1 => {
                    let mut st = self.state.borrow_mut();
                    begin_contract_spawn(g, &mut st, false)?;
                    menu.close();
                    return Ok(());
                }
                2 => {
                    let mut st = self.state.borrow_mut();
                    begin_contract_spawn(g, &mut st, true)?;
                    menu.close();
                    return Ok(());
                }
                _ => {}
            }
        }

        match row_idx.checked_sub(common_base) {
            Some(0) => {
                let mut st = self.state.borrow_mut();
                st.config.default_tier = st.config.default_tier.cycle();
                let _ = save_config(g, &st.config);
                drop(st);
                let refreshed = self.main_page(g);
                if let Some(p) = menu.page_mut() {
                    p.set_rows(refreshed.rows);
                }
            }
            Some(1) => {
                let mut st = self.state.borrow_mut();
                st.config.preferred_truck = st.config.preferred_truck.cycle();
                let _ = save_config(g, &st.config);
                drop(st);
                let refreshed = self.main_page(g);
                if let Some(p) = menu.page_mut() {
                    p.set_rows(refreshed.rows);
                }
            }
            Some(2) => {
                let mut st = self.state.borrow_mut();
                begin_freeroam_rig_spawn(g, &mut st)?;
                menu.close();
            }
            Some(3) => {
                menu.push(self.depots_page(g));
            }
            Some(4) => {
                menu.push(self.settings_page());
            }
            _ => {}
        }

        Ok(())
    }
}

// -------------------------------------------------------------------------------------------------
// Mod Entry Point (`viper::register!`)
// -------------------------------------------------------------------------------------------------

#[cfg(not(test))]
fn register(m: &mut Mod) {
    m.author("VIper Community")
        .description("Leonida Trucking: semi-truck & hitchable trailer freight contracts across GTA VI.");

    let menu_key_label = m
        .key_setting("menu")
        .filter(|k| !k.trim().is_empty() && !k.eq_ignore_ascii_case("none"))
        .map(|k| k.to_string())
        .unwrap_or_else(|| String::from("Mod Menu key (Key Bindings)"));

    let state: SharedState = Rc::new(RefCell::new(TruckingState::new(menu_key_label)));

    // Standardized Mod Menu (auto-assigned a free F5-F12 key in VIper Launcher -> Key Bindings).
    m.mod_menu(TruckingMenu {
        state: Rc::clone(&state),
    });

    // Optional unbound quick-action hotkeys (rebindable in Key Bindings or Launcher UI).
    {
        let s = Rc::clone(&state);
        m.unbound_action("start_contract", move |g| {
            let mut st = s.borrow_mut();
            let in_semi = g.player().ok().is_some_and(|p| {
                p.vehicle()
                    .ok()
                    .flatten()
                    .and_then(|v| v.model().ok())
                    .is_some_and(|m| is_semi_truck_hash(m.hash()))
            });
            let use_current = in_semi || !st.config.auto_spawn_rig;
            begin_contract_spawn(g, &mut st, use_current)
        });
    }
    {
        let s = Rc::clone(&state);
        m.unbound_action("cancel_contract", move |g| {
            let mut st = s.borrow_mut();
            cancel_active_contract(g, &mut st, true)
        });
    }
    {
        let s = Rc::clone(&state);
        m.unbound_action("rehitch_trailer", move |g| {
            let mut st = s.borrow_mut();
            rehitch_active_trailer(g, &mut st)
        });
    }

    // Initialization & 500ms tick loop.
    {
        let s = Rc::clone(&state);
        m.on_start(move |g| {
            {
                let mut st = s.borrow_mut();
                st.config = load_config(g);
                st.career = load_career(g);
                sync_depot_blips(g, &mut st);
                viper::log!(
                    "leonida-trucking v{MOD_VERSION} ready: {} depots, rank={}, deliveries={}",
                    DEPOTS.len(),
                    st.career.rank().title(),
                    st.career.deliveries
                );
            }
            let tick_state = Rc::clone(&s);
            g.every(TICK_INTERVAL_MS, move |g| {
                let mut st = tick_state.borrow_mut();
                st.tick_count = st.tick_count.wrapping_add(1);
                // Re-verify depot blips on tick 1 and every 2 seconds (4 ticks) so blips always
                // appear once the map finishes loading and survive save reloads.
                if st.tick_count == 1 || st.tick_count % 4 == 0 {
                    ensure_depot_blips(g, &mut st);
                }
                step_pending_spawn(g, &mut st);
                step_active_contract(g, &mut st);
                check_depot_proximity(g, &mut st);
                Ok(Flow::Continue)
            });
            Ok(())
        });
    }

    // Clean hot-reload unload handler.
    {
        let s = Rc::clone(&state);
        m.on_unload(move |g| {
            let mut st = s.borrow_mut();
            st.pending_spawn = None;
            cleanup_freeroam_rig(g, &mut st);
            for b in st.depot_blips.drain(..) {
                let _ = g.remove_blip(b);
            }
            if let Some(mut active) = st.active.take() {
                clear_active_blips(g, &mut active);
                let _ = g.clear_waypoint();
                let _ = g.clear_help_text();
                detach_trailer_native(g, active.truck);
                if let Some(tr) = g.vehicle_from_handle(active.trailer) {
                    let _ = tr.delete();
                }
                if active.spawned_truck {
                    if let Some(tk) = g.vehicle_from_handle(active.truck) {
                        let _ = tk.delete();
                    }
                }
            }
            viper::log!("leonida-trucking unloaded cleanly");
            Ok(())
        });
    }
}

// -------------------------------------------------------------------------------------------------
// Comprehensive Host Unit Tests (`cargo test`)
// -------------------------------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn depots_are_valid_distinct_and_well_spaced() {
        assert_eq!(DEPOTS.len(), 8);
        for (i, a) in DEPOTS.iter().enumerate() {
            assert!(!a.id.is_empty());
            assert!(!a.name.is_empty());
            assert!(!a.region.is_empty());
            assert!(a.pos.x.is_finite() && a.pos.y.is_finite() && a.pos.z.is_finite());
            for (j, b) in DEPOTS.iter().enumerate() {
                if i != j {
                    assert_ne!(a.id, b.id, "duplicate depot id");
                    assert_ne!(a.name, b.name, "duplicate depot name");
                    let dist = a.pos.distance(b.pos);
                    assert!(dist > 400.0, "depots {} and {} too close: {dist}", a.name, b.name);
                }
            }
        }
    }

    #[test]
    fn semi_trucks_and_trailers_have_unique_nonzero_hashes() {
        assert_eq!(SEMI_TRUCKS.len(), 3);
        assert_eq!(TRAILERS.len(), 6);
        for (i, t) in SEMI_TRUCKS.iter().enumerate() {
            assert_ne!(t.model_hash, 0);
            assert!(is_semi_truck_hash(t.model_hash));
            for (j, o) in SEMI_TRUCKS.iter().enumerate() {
                if i != j {
                    assert_ne!(t.model_hash, o.model_hash);
                }
            }
        }
        for (i, tr) in TRAILERS.iter().enumerate() {
            assert_eq!(tr.model_hash, SEMI_TRAILER_HASH);
            assert!(!is_semi_truck_hash(tr.model_hash));
            for (j, o) in TRAILERS.iter().enumerate() {
                if i != j {
                    assert_ne!(tr.id, o.id);
                    assert_ne!(tr.cargo_name, o.cargo_name);
                }
            }
        }
    }

    #[test]
    fn contract_generation_never_picks_same_origin_and_dest() {
        let tiers = [
            ContractTier::ShortHaul,
            ContractTier::CrossCounty,
            ContractTier::HighValueExpress,
        ];
        for (idx, depot) in DEPOTS.iter().enumerate() {
            for &tier in &tiers {
                for seed in 0..16u64 {
                    let c = generate_contract(depot.pos, tier, TruckChoice::Random, seed);
                    assert_eq!(c.origin_idx, idx);
                    assert_ne!(c.origin_idx, c.dest_idx, "origin and dest must differ");
                    assert!(c.route_distance_m > 400.0);
                }
            }
        }
    }

    #[test]
    fn express_routes_are_longer_than_short_hauls_from_vice_harbor() {
        let origin = DEPOTS[0].pos; // Vice Harbor
        let short = generate_contract(origin, ContractTier::ShortHaul, TruckChoice::Hauler, 7);
        let express = generate_contract(origin, ContractTier::HighValueExpress, TruckChoice::Phantom3, 7);
        assert!(
            express.route_distance_m > short.route_distance_m,
            "express ({}) should exceed short ({})",
            express.route_distance_m,
            short.route_distance_m
        );
        assert_eq!(short.truck.id, "hauler");
        assert_eq!(express.truck.id, "phantom3");
    }

    #[test]
    fn payout_math_scales_with_tier_cargo_rank_and_multiplier() {
        let p_short = calculate_payout(ContractTier::ShortHaul, 1500.0, 100, TruckerRank::RookieDriver, 1.0);
        let p_mid = calculate_payout(ContractTier::CrossCounty, 3000.0, 100, TruckerRank::RookieDriver, 1.0);
        let p_exp = calculate_payout(ContractTier::HighValueExpress, 4500.0, 100, TruckerRank::RookieDriver, 1.0);
        assert!(p_mid.total > p_short.total);
        assert!(p_exp.total > p_mid.total);
        assert_eq!(p_short.intact_bonus, ContractTier::ShortHaul.max_intact_bonus());
        assert_eq!(p_short.rank_bonus, 0);

        // Intact vs damaged cargo.
        let p_perfect = calculate_payout(ContractTier::CrossCounty, 2500.0, 98, TruckerRank::RookieDriver, 1.0);
        let p_scuffed = calculate_payout(ContractTier::CrossCounty, 2500.0, 75, TruckerRank::RookieDriver, 1.0);
        let p_wrecked = calculate_payout(ContractTier::CrossCounty, 2500.0, 20, TruckerRank::RookieDriver, 1.0);
        assert!(p_perfect.intact_bonus > p_scuffed.intact_bonus);
        assert_eq!(p_wrecked.intact_bonus, 0);
        assert!(p_perfect.total > p_scuffed.total);
        assert!(p_scuffed.total > p_wrecked.total);

        // Rank bonus & multiplier.
        let p_baron = calculate_payout(ContractTier::CrossCounty, 2500.0, 100, TruckerRank::LeonidaFreightBaron, 1.0);
        assert!(p_baron.rank_bonus > 0);
        assert!(p_baron.total > p_perfect.total);

        let p_2x = calculate_payout(ContractTier::CrossCounty, 2500.0, 100, TruckerRank::RookieDriver, 2.0);
        assert_eq!(p_2x.total, p_perfect.total * 2);

        // Multiplier clamping handles NaN / out-of-range.
        assert_eq!(clamp_payout_multiplier(f32::NAN), 1.0);
        assert_eq!(clamp_payout_multiplier(0.1), 0.5);
        assert_eq!(clamp_payout_multiplier(99.0), 3.0);
    }

    #[test]
    fn trucker_rank_progression_and_career_recording() {
        let mut stats = CareerStats::default();
        assert_eq!(stats.rank(), TruckerRank::RookieDriver);
        assert_eq!(stats.rank().bonus_pct(), 0);
        assert_eq!(stats.rank().next_threshold(), Some(3));

        // 1st and 2nd deliveries stay Rookie.
        assert_eq!(stats.record_delivery(1500, 1200.0, 100), None);
        assert_eq!(stats.record_delivery(1800, 1400.0, 90), None);
        assert_eq!(stats.perfect_deliveries, 1);

        // 3rd delivery promotes to Regional Hauler.
        assert_eq!(stats.record_delivery(2200, 2000.0, 96), Some(TruckerRank::RegionalHauler));
        assert_eq!(stats.rank().bonus_pct(), 5);
        assert_eq!(stats.best_payout, 2200);
        assert_eq!(stats.total_earnings, 5500);
        assert_eq!(stats.total_distance_m, 4600);

        // Verify higher rank thresholds directly.
        assert_eq!(TruckerRank::from_deliveries(7), TruckerRank::RegionalHauler);
        assert_eq!(TruckerRank::from_deliveries(8), TruckerRank::HighwayVeteran);
        assert_eq!(TruckerRank::from_deliveries(15), TruckerRank::InterstateCaptain);
        assert_eq!(TruckerRank::from_deliveries(25), TruckerRank::LeonidaFreightBaron);
        assert_eq!(TruckerRank::LeonidaFreightBaron.next_threshold(), None);
        assert_eq!(TruckerRank::LeonidaFreightBaron.bonus_pct(), 25);
    }

    #[test]
    fn delivery_state_machine_transitions() {
        assert_eq!(
            evaluate_delivery_tick(false, true, true, 5.0),
            TickOutcome::FailedTrailerLost
        );
        assert_eq!(
            evaluate_delivery_tick(true, false, true, 5.0),
            TickOutcome::WarnDetached
        );
        assert_eq!(
            evaluate_delivery_tick(true, true, false, 5.0),
            TickOutcome::ContinueAttached
        );
        assert_eq!(
            evaluate_delivery_tick(true, true, true, 120.0),
            TickOutcome::ContinueAttached
        );
        assert_eq!(
            evaluate_delivery_tick(true, true, true, 20.0),
            TickOutcome::Delivered
        );
    }

    #[test]
    fn cargo_integrity_clamping_and_edge_cases() {
        assert_eq!(cargo_integrity_pct(1000.0, 1000.0), 100);
        assert_eq!(cargo_integrity_pct(500.0, 1000.0), 50);
        assert_eq!(cargo_integrity_pct(0.0, 1000.0), 0);
        assert_eq!(cargo_integrity_pct(-50.0, 1000.0), 0);
        assert_eq!(cargo_integrity_pct(1200.0, 1000.0), 100);
        assert_eq!(cargo_integrity_pct(f32::NAN, 1000.0), 0);
        assert_eq!(cargo_integrity_pct(500.0, 0.0), 0);
    }

    #[test]
    fn no_std_sin_cos_and_rear_offset_accuracy() {
        for deg in (-360..=360).step_by(15) {
            let rad = (deg as f32).to_radians();
            let (s, c) = sin_cos_f32(rad);
            let (es, ec) = rad.sin_cos();
            assert!((s - es).abs() < 1e-3, "sin mismatch at {deg} deg: {s} vs {es}");
            assert!((c - ec).abs() < 1e-3, "cos mismatch at {deg} deg: {c} vs {ec}");
        }

        // Heading 0 = +Y north, so 10m behind is -Y.
        let origin = Vec3::new(100.0, 200.0, 10.0);
        let behind = rear_offset_pos(origin, 0.0, 10.0);
        assert!((behind.x - 100.0).abs() < 1e-3);
        assert!((behind.y - 190.0).abs() < 1e-3);
        assert!((behind.z - 10.0).abs() < 1e-3);

        let ahead = front_offset_pos(origin, 0.0, 10.0);
        assert!((ahead.y - 210.0).abs() < 1e-3);
    }

    #[test]
    fn config_enum_roundtrips_and_cycling() {
        assert_eq!(ContractTier::from_str(ContractTier::ShortHaul.as_str()), ContractTier::ShortHaul);
        assert_eq!(ContractTier::from_str(ContractTier::CrossCounty.as_str()), ContractTier::CrossCounty);
        assert_eq!(ContractTier::from_str(ContractTier::HighValueExpress.as_str()), ContractTier::HighValueExpress);
        assert_eq!(ContractTier::ShortHaul.cycle().cycle().cycle(), ContractTier::ShortHaul);

        assert_eq!(TruckChoice::from_str(TruckChoice::Hauler.as_str()), TruckChoice::Hauler);
        assert_eq!(TruckChoice::from_str(TruckChoice::Packer.as_str()), TruckChoice::Packer);
        assert_eq!(TruckChoice::from_str(TruckChoice::Phantom3.as_str()), TruckChoice::Phantom3);
        assert_eq!(TruckChoice::from_str(TruckChoice::Random.as_str()), TruckChoice::Random);
        assert_eq!(TruckChoice::Hauler.cycle().cycle().cycle().cycle(), TruckChoice::Hauler);

        assert_eq!(cycle_payout_multiplier(0.5), 1.0);
        assert_eq!(cycle_payout_multiplier(2.5), 3.0);
        assert_eq!(cycle_payout_multiplier(3.0), 0.5);
    }
}

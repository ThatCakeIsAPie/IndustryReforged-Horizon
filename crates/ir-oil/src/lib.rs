//! Age 3 Subsurface Oil Reservoirs, Cubic Earth Mega-Basins, Coal Liquefaction, Pumpjacks,
//! Pressurized Oil Pipelines, 3-Stream Distillation Refinery, and 3-Tier Prospecting for
//! **Industry Reforged**.

pub mod refinery;
pub mod reservoir;

pub use refinery::{
    CoalLiquefactionUnit, DistillationRefinery, OilPipeline, ProspectingTier, Pumpjack,
    run_prospecting_scan,
};
pub use reservoir::{
    EARTH_MEGA_BASINS, EarthMegaBasin, OilReservoirMap, ReservoirSample, chunk_to_earth_lat_lon,
    earth_lat_lon_to_chunk, find_earth_mega_basin,
};

#[cfg(test)]
mod tests {
    use super::*;
    use ir_core::{BlockPos, FluidStack, ItemStack, MachineId, fluids, items};

    #[test]
    fn cubic_earth_mega_basins_yield_10x_to_20x_richness_and_orbital_survey_finds_all() {
        let map = OilReservoirMap::new(42, true);
        let permian = map.sample_lat_lon(31.8, -102.3);
        assert_eq!(permian.basin_name.as_deref(), Some("Permian Basin (Texas)"));
        assert!(permian.richness >= 10.0 && permian.richness <= 20.0);

        let global = run_prospecting_scan(
            ProspectingTier::OrbitalSurveySatellite,
            BlockPos::ZERO,
            &map,
        );
        assert_eq!(global.len(), EARTH_MEGA_BASINS.len());
        assert_eq!(global[0].basin_name.as_deref(), Some("Persian Gulf"));

        let radar_hits =
            run_prospecting_scan(ProspectingTier::RadarSurveyTower, BlockPos::ZERO, &map);
        assert!(
            !radar_hits.is_empty(),
            "1 km Radar Survey Tower should always find starter oil pockets"
        );
    }

    #[test]
    fn coal_liquefaction_pipeline_and_3_stream_refinery_produce_all_three_streams() {
        let mut liq = CoalLiquefactionUnit::new(MachineId(1), BlockPos::ZERO);
        liq.coal_inv.insert(ItemStack::new(items::coal(), 8));
        liq.steam_tank
            .insert(&FluidStack::new(fluids::steam(), 2_000));
        for _ in 0..40 {
            liq.tick(1.0);
        }
        assert_eq!(liq.oil_tank.amount_mb(), 1_000);

        // Pipe synthetic crude oil to the 3-stream refinery.
        let mut pipe = OilPipeline::new(1, 200);
        let mut refinery = DistillationRefinery::new(MachineId(2), BlockPos::new(200, 64, 0));
        for _ in 0..4 {
            pipe.transfer(&mut liq.oil_tank, &mut refinery.crude_in, true);
        }
        assert_eq!(refinery.crude_in.amount_mb(), 1_000);

        for _ in 0..40 {
            refinery.tick(1.0);
        }
        // Stream 1: Rubber & Plastic
        assert_eq!(refinery.solids_out.count_of(&items::rubber()), 2);
        assert_eq!(refinery.solids_out.count_of(&items::plastic_sheet()), 2);
        // Stream 2: Refined Fuel
        assert_eq!(refinery.refined_fuel_out.amount_mb(), 500);
        // Stream 3: Sulfur & Sulfuric Acid
        assert_eq!(refinery.solids_out.count_of(&items::sulfur()), 1);
        assert_eq!(refinery.sulfuric_acid_out.amount_mb(), 250);
    }

    #[test]
    fn pumpjack_extracts_and_depletes_chunk_reservoir() {
        let mut map = OilReservoirMap::new(7, true);
        let (cx, cz) = earth_lat_lon_to_chunk(26.5, 50.5); // Persian Gulf
        let mut jack = Pumpjack::new(MachineId(3), BlockPos::new(cx * 16, 64, cz * 16));
        let before = map.sample_chunk(cx, cz).remaining_reserves_mb;
        let pumped = jack.tick(1.0, &mut map);
        let after = map.sample_chunk(cx, cz).remaining_reserves_mb;
        assert!(pumped > 0);
        assert_eq!(before - after, pumped as u64);
        assert_eq!(jack.output_tank.amount_mb(), pumped);
    }
}

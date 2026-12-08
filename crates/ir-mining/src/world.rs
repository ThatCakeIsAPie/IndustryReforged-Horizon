use ir_core::{BlockPos, ItemStack};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// Classification of a world block inspected by a quarry or deep bore drill.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum BlockSample {
    Air,
    Mineable { hardness: f32, drops: Vec<ItemStack> },
    Bedrock,
    Lava,
    Unloaded,
}

/// Abstract world interface implemented by Horizon's `mod/` adapter (via `fake-players`,
/// `breaking-as-a-player`, and `chunk-areas`) and mocked in headless tests.
pub trait MiningWorldView {
    fn sample_block(&self, pos: BlockPos) -> BlockSample;
    fn place_gantry_frame(&mut self, pos: BlockPos) -> bool;
    fn break_block(&mut self, pos: BlockPos) -> Vec<ItemStack>;
}

/// Deterministic in-memory world mock for fast headless quarry & strip drill tests.
#[derive(Debug, Clone, Default)]
pub struct MemoryMiningWorld {
    pub blocks: HashMap<BlockPos, BlockSample>,
    pub placed_frames: HashSet<BlockPos>,
    pub broken_positions: Vec<BlockPos>,
}

impl MemoryMiningWorld {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_block(&mut self, pos: BlockPos, sample: BlockSample) {
        self.blocks.insert(pos, sample);
    }

    pub fn fill_box(
        &mut self,
        min_x: i32,
        max_x: i32,
        min_y: i32,
        max_y: i32,
        min_z: i32,
        max_z: i32,
        sample: BlockSample,
    ) {
        for y in min_y..=max_y {
            for z in min_z..=max_z {
                for x in min_x..=max_x {
                    self.blocks.insert(BlockPos::new(x, y, z), sample.clone());
                }
            }
        }
    }
}

impl MiningWorldView for MemoryMiningWorld {
    fn sample_block(&self, pos: BlockPos) -> BlockSample {
        self.blocks.get(&pos).cloned().unwrap_or(BlockSample::Air)
    }

    fn place_gantry_frame(&mut self, pos: BlockPos) -> bool {
        self.placed_frames.insert(pos);
        true
    }

    fn break_block(&mut self, pos: BlockPos) -> Vec<ItemStack> {
        let Some(sample) = self.blocks.get(&pos).cloned() else {
            return Vec::new();
        };
        match sample {
            BlockSample::Mineable { drops, .. } => {
                self.blocks.insert(pos, BlockSample::Air);
                self.broken_positions.push(pos);
                drops
            }
            _ => Vec::new(),
        }
    }
}

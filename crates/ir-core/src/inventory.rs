use crate::ids::{FluidId, ItemId};
use serde::{Deserialize, Serialize};

/// An immutable or stackable item quantity used across conveyors, machines, and quarries.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ItemStack {
    pub item: ItemId,
    pub count: u32,
}

impl ItemStack {
    pub fn new(item: ItemId, count: u32) -> Self {
        Self { item, count }
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }
}

/// A quantity of fluid in millibuckets (mB), matching standard 1000 mB = 1 bucket convention.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FluidStack {
    pub fluid: FluidId,
    pub amount_mb: u32,
}

impl FluidStack {
    pub fn new(fluid: FluidId, amount_mb: u32) -> Self {
        Self { fluid, amount_mb }
    }

    pub fn is_empty(&self) -> bool {
        self.amount_mb == 0
    }
}

/// Fixed-slot inventory abstraction mirroring Horizon's sided `ITEMS` `ResourceHandler`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Inventory {
    slots: Vec<Option<ItemStack>>,
    max_stack_size: u32,
}

impl Inventory {
    pub fn new(slot_count: usize, max_stack_size: u32) -> Self {
        Self {
            slots: vec![None; slot_count],
            max_stack_size: max_stack_size.max(1),
        }
    }

    pub fn slot_count(&self) -> usize {
        self.slots.len()
    }

    pub fn max_stack_size(&self) -> u32 {
        self.max_stack_size
    }

    pub fn total_capacity(&self) -> u32 {
        (self.slots.len() as u32).saturating_mul(self.max_stack_size)
    }

    pub fn total_items(&self) -> u32 {
        self.slots
            .iter()
            .filter_map(|s| s.as_ref().map(|stack| stack.count))
            .sum()
    }

    /// Returns the fill fraction in `0.0..=1.0`, used by Level Sensors.
    pub fn fill_ratio(&self) -> f32 {
        let cap = self.total_capacity();
        if cap == 0 {
            return 1.0;
        }
        (self.total_items() as f32 / cap as f32).clamp(0.0, 1.0)
    }

    pub fn is_empty(&self) -> bool {
        self.total_items() == 0
    }

    pub fn is_full(&self) -> bool {
        self.slots.iter().all(|slot| match slot {
            Some(stack) => stack.count >= self.max_stack_size,
            None => false,
        })
    }

    pub fn slots(&self) -> &[Option<ItemStack>] {
        &self.slots
    }

    pub fn count_of(&self, item: &ItemId) -> u32 {
        self.slots
            .iter()
            .filter_map(|s| s.as_ref())
            .filter(|s| &s.item == item)
            .map(|s| s.count)
            .sum()
    }

    /// Checks whether at least `stack.count` of `stack.item` can fit without modifying state.
    pub fn can_insert(&self, stack: &ItemStack) -> bool {
        if stack.count == 0 {
            return true;
        }
        let mut remaining = stack.count;
        for slot in &self.slots {
            match slot {
                Some(existing) if existing.item == stack.item => {
                    let room = self.max_stack_size.saturating_sub(existing.count);
                    remaining = remaining.saturating_sub(room);
                }
                None => {
                    remaining = remaining.saturating_sub(self.max_stack_size);
                }
                _ => {}
            }
            if remaining == 0 {
                return true;
            }
        }
        false
    }

    /// Inserts as many items from `stack` as fit and returns any leftover `ItemStack`.
    pub fn insert(&mut self, stack: ItemStack) -> Option<ItemStack> {
        if stack.count == 0 {
            return None;
        }
        let mut remaining = stack.count;

        // First fill existing matching stacks.
        for slot in &mut self.slots {
            if let Some(existing) = slot
                && existing.item == stack.item
            {
                let room = self.max_stack_size.saturating_sub(existing.count);
                let added = remaining.min(room);
                existing.count += added;
                remaining -= added;
                if remaining == 0 {
                    return None;
                }
            }
        }

        // Then fill empty slots.
        for slot in &mut self.slots {
            if slot.is_none() {
                let added = remaining.min(self.max_stack_size);
                *slot = Some(ItemStack::new(stack.item.clone(), added));
                remaining -= added;
                if remaining == 0 {
                    return None;
                }
            }
        }

        Some(ItemStack::new(stack.item, remaining))
    }

    /// Extracts up to `max_count` of `item` and returns the extracted count.
    pub fn extract_item(&mut self, item: &ItemId, max_count: u32) -> u32 {
        if max_count == 0 {
            return 0;
        }
        let mut remaining = max_count;
        for slot in &mut self.slots {
            if let Some(existing) = slot
                && &existing.item == item
            {
                let take = remaining.min(existing.count);
                existing.count -= take;
                remaining -= take;
                if existing.count == 0 {
                    *slot = None;
                }
                if remaining == 0 {
                    break;
                }
            }
        }
        max_count - remaining
    }

    /// Extracts up to `max_count` from the first non-empty slot.
    pub fn extract_any(&mut self, max_count: u32) -> Option<ItemStack> {
        if max_count == 0 {
            return None;
        }
        for slot in &mut self.slots {
            if let Some(existing) = slot {
                let take = max_count.min(existing.count);
                let item = existing.item.clone();
                existing.count -= take;
                if existing.count == 0 {
                    *slot = None;
                }
                return Some(ItemStack::new(item, take));
            }
        }
        None
    }
}

/// Simple single-fluid tank abstraction mirroring Horizon's sided `FLUIDS` capability.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FluidTank {
    capacity_mb: u32,
    contents: Option<FluidStack>,
}

impl FluidTank {
    pub fn new(capacity_mb: u32) -> Self {
        Self {
            capacity_mb,
            contents: None,
        }
    }

    pub fn capacity_mb(&self) -> u32 {
        self.capacity_mb
    }

    pub fn amount_mb(&self) -> u32 {
        self.contents.as_ref().map_or(0, |f| f.amount_mb)
    }

    pub fn fluid(&self) -> Option<&FluidId> {
        self.contents.as_ref().map(|f| &f.fluid)
    }

    pub fn contents(&self) -> Option<&FluidStack> {
        self.contents.as_ref()
    }

    pub fn fill_ratio(&self) -> f32 {
        if self.capacity_mb == 0 {
            return 1.0;
        }
        (self.amount_mb() as f32 / self.capacity_mb as f32).clamp(0.0, 1.0)
    }

    /// Inserts fluid and returns the amount accepted in mB.
    pub fn insert(&mut self, stack: &FluidStack) -> u32 {
        if stack.amount_mb == 0 {
            return 0;
        }
        match &mut self.contents {
            Some(existing) if existing.fluid == stack.fluid => {
                let room = self.capacity_mb.saturating_sub(existing.amount_mb);
                let added = stack.amount_mb.min(room);
                existing.amount_mb += added;
                added
            }
            Some(_) => 0,
            None => {
                let added = stack.amount_mb.min(self.capacity_mb);
                if added > 0 {
                    self.contents = Some(FluidStack::new(stack.fluid.clone(), added));
                }
                added
            }
        }
    }

    /// Extracts up to `amount_mb` of `fluid` (or any fluid if `None`), returning the extracted stack.
    pub fn extract(&mut self, fluid: Option<&FluidId>, amount_mb: u32) -> Option<FluidStack> {
        if amount_mb == 0 {
            return None;
        }
        let existing = self.contents.as_mut()?;
        if let Some(expected) = fluid
            && &existing.fluid != expected
        {
            return None;
        }
        let taken = amount_mb.min(existing.amount_mb);
        let id = existing.fluid.clone();
        existing.amount_mb -= taken;
        if existing.amount_mb == 0 {
            self.contents = None;
        }
        Some(FluidStack::new(id, taken))
    }
}

use crate::ids::{BlockPos, MachineId};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// Spare part required to service a worn industrial machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MaintenancePart {
    Lubricant,
    CarbonBrushes,
    SteelBearing,
    CopperCoil,
    FuseCartridge,
}

/// Graceful degradation state computed from a machine's wear counter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MaintenanceStatus {
    /// `0..75%` wear (or `maintenance_enabled == false`): 100% nominal speed.
    Nominal,
    /// `75..100%` wear: runs at 85% speed, emits sparks/squeaks, and files a ticket.
    Degraded,
    /// `100%` wear: pauses safely until serviced (never explodes).
    NeedsMaintenance,
}

/// Zero-overhead machine wear model (`0..=10_000`), incremented only on recipe cycle completion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct WearState {
    pub wear: u16,
}

impl WearState {
    pub const MAX_WEAR: u16 = 10_000;
    pub const DEGRADED_THRESHOLD: u16 = 7_500;
    pub const DEGRADED_SPEED_MULTIPLIER: f32 = 0.85;

    pub const fn new() -> Self {
        Self { wear: 0 }
    }

    pub const fn with_wear(wear: u16) -> Self {
        Self {
            wear: if wear > Self::MAX_WEAR {
                Self::MAX_WEAR
            } else {
                wear
            },
        }
    }

    /// Increment wear when a recipe/work cycle completes. Never called while idle.
    #[inline]
    pub fn record_cycle(&mut self, wear_delta: u16) {
        self.wear = self.wear.saturating_add(wear_delta).min(Self::MAX_WEAR);
    }

    /// Returns wear as a normalized fraction in `0.0..=1.0`.
    #[inline]
    pub fn fraction(&self) -> f32 {
        self.wear as f32 / Self::MAX_WEAR as f32
    }

    /// Returns the maintenance status taking `config.maintenance_enabled` into account.
    #[inline]
    pub fn status(&self, maintenance_enabled: bool) -> MaintenanceStatus {
        if !maintenance_enabled {
            return MaintenanceStatus::Nominal;
        }
        if self.wear >= Self::MAX_WEAR {
            MaintenanceStatus::NeedsMaintenance
        } else if self.wear >= Self::DEGRADED_THRESHOLD {
            MaintenanceStatus::Degraded
        } else {
            MaintenanceStatus::Nominal
        }
    }

    /// Speed multiplier applied to machine progress (`1.0`, `0.85`, or `0.0`).
    #[inline]
    pub fn speed_multiplier(&self, maintenance_enabled: bool) -> f32 {
        match self.status(maintenance_enabled) {
            MaintenanceStatus::Nominal => 1.0,
            MaintenanceStatus::Degraded => Self::DEGRADED_SPEED_MULTIPLIER,
            MaintenanceStatus::NeedsMaintenance => 0.0,
        }
    }

    /// Resets wear back to 0 when serviced by a player wrench, MineColonies NPC, or repair drone.
    #[inline]
    pub fn service(&mut self) {
        self.wear = 0;
    }
}

/// Ticket posted into [`MaintenanceQueue`] when a machine reaches `>= 75%` wear.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MaintenanceTicket {
    pub machine_id: MachineId,
    pub pos: BlockPos,
    pub machine_kind: String,
    pub required_part: MaintenancePart,
    /// `true` once wear reaches 100% and the machine is paused.
    pub urgent: bool,
    pub created_tick: u64,
}

/// World-level maintenance work queue shared by:
/// 1. Player Engineer's Wrench,
/// 2. Future MineColonies Mechanic / Electrician NPCs,
/// 3. Age 3/4 Roboport Repair Drones.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MaintenanceQueue {
    tickets: VecDeque<MaintenanceTicket>,
}

impl MaintenanceQueue {
    pub fn new() -> Self {
        Self {
            tickets: VecDeque::new(),
        }
    }

    /// Enqueues a ticket for `machine_id`, or upgrades an existing ticket's urgency in-place.
    pub fn enqueue_or_update(&mut self, ticket: MaintenanceTicket) {
        if let Some(existing) = self
            .tickets
            .iter_mut()
            .find(|t| t.machine_id == ticket.machine_id)
        {
            existing.urgent |= ticket.urgent;
            existing.pos = ticket.pos;
            existing.required_part = ticket.required_part;
            return;
        }
        self.tickets.push_back(ticket);
    }

    /// Removes and returns the highest-priority ticket (urgent tickets first, then FIFO).
    pub fn claim_next(&mut self) -> Option<MaintenanceTicket> {
        if let Some(idx) = self.tickets.iter().position(|t| t.urgent) {
            self.tickets.remove(idx)
        } else {
            self.tickets.pop_front()
        }
    }

    /// Resolves any open ticket for `machine_id` (e.g., player serviced it manually).
    pub fn resolve(&mut self, machine_id: MachineId) -> bool {
        if let Some(idx) = self.tickets.iter().position(|t| t.machine_id == machine_id) {
            self.tickets.remove(idx);
            true
        } else {
            false
        }
    }

    pub fn contains(&self, machine_id: MachineId) -> bool {
        self.tickets.iter().any(|t| t.machine_id == machine_id)
    }

    pub fn pending(&self) -> &VecDeque<MaintenanceTicket> {
        &self.tickets
    }

    pub fn len(&self) -> usize {
        self.tickets.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tickets.is_empty()
    }
}

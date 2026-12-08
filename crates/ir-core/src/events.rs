use crate::ids::{BlockPos, EdgeId};
use serde::{Deserialize, Serialize};

/// Why a circuit breaker tripped open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TripReason {
    /// Sustained current above the breaker's trip rating (inverse-time curve).
    Overload,
    /// Extreme fault current or direct short.
    ShortCircuit,
    /// Two out-of-phase AC islands were tied together without a Synchroscope.
    OutOfPhaseSync,
    /// Unarrested thunderstorm lightning transient.
    LightningSurge,
    /// Generator under-frequency protection (`< 52.0 Hz`).
    UnderFrequency,
}

/// Emitted whenever a Circuit Breaker or Breaker Panel circuit trips open.
///
/// Consumed by sound/visual effects, Level Sensors, and future MineColonies Electricians.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BreakerTrippedEvent {
    pub pos: BlockPos,
    pub circuit_index: u8,
    pub rated_amps: f32,
    pub measured_amps: f32,
    pub reason: TripReason,
    pub tick: u64,
}

/// Emitted when an unprotected wire edge exceeds ignition temperature (`>= 300 °C`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WireFireEvent {
    pub edge_id: EdgeId,
    pub temperature_c: f32,
    pub tick: u64,
}

/// Electrical shock hazard profile for touching an uninsulated or damaged conductor.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ShockHazard {
    pub voltage_v: f32,
    pub hearts_damage: f32,
    pub knockback: f32,
    pub brief_stun: bool,
    pub sets_fire: bool,
    pub instant_vaporize: bool,
    pub arc_jump_radius_blocks: f32,
}

/// Simple event queue collecting grid events emitted during a tick.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GridEventLog {
    pub breaker_trips: Vec<BreakerTrippedEvent>,
    pub wire_fires: Vec<WireFireEvent>,
}

impl GridEventLog {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push_breaker_trip(&mut self, event: BreakerTrippedEvent) {
        self.breaker_trips.push(event);
    }

    pub fn push_wire_fire(&mut self, event: WireFireEvent) {
        self.wire_fires.push(event);
    }

    pub fn clear(&mut self) {
        self.breaker_trips.clear();
        self.wire_fires.clear();
    }
}

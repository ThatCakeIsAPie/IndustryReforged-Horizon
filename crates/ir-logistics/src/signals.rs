use ir_core::{BlockPos, FluidTank, Inventory, SignalChannel};
use ir_grid::MotorControllerState;
use serde::{Deserialize, Serialize};

/// Threshold rule evaluated by a [`LevelSensor`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SensorCondition {
    Empty,
    BelowPercent(u8),
    AtOrAbovePercent(u8),
    Full,
    BreakerTripped,
}

/// Clips onto any machine, chest, tank, or breaker panel and drives a PLC [`SignalChannel`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LevelSensor {
    pub pos: BlockPos,
    pub channel: SignalChannel,
    pub condition: SensorCondition,
    pub inverted: bool,
}

impl LevelSensor {
    pub fn new(pos: BlockPos, channel: SignalChannel, condition: SensorCondition) -> Self {
        Self {
            pos,
            channel,
            condition,
            inverted: false,
        }
    }

    pub fn evaluate_fill_ratio(&self, fill_ratio: f32) -> bool {
        let pct = (fill_ratio.clamp(0.0, 1.0) * 100.0 + 1e-4) as f32;
        let raw = match self.condition {
            SensorCondition::Empty => fill_ratio <= 1e-5,
            SensorCondition::BelowPercent(threshold) => pct < threshold as f32,
            SensorCondition::AtOrAbovePercent(threshold) => pct >= threshold as f32,
            SensorCondition::Full => fill_ratio >= 1.0 - 1e-5,
            SensorCondition::BreakerTripped => false,
        };
        if self.inverted { !raw } else { raw }
    }

    pub fn evaluate_inventory(&self, inv: &Inventory) -> bool {
        self.evaluate_fill_ratio(inv.fill_ratio())
    }

    pub fn evaluate_tank(&self, tank: &FluidTank) -> bool {
        self.evaluate_fill_ratio(tank.fill_ratio())
    }

    pub fn evaluate_breaker(&self, tripped: bool) -> bool {
        let raw = matches!(self.condition, SensorCondition::BreakerTripped) && tripped;
        if self.inverted { !raw } else { raw }
    }
}

/// 16-channel PLC signal wire bus linking Level Sensors to Motor Controllers and relays.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignalBus {
    channels: [bool; 16],
}

impl SignalBus {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.channels = [false; 16];
    }

    /// Logical-OR writes onto `channel` (matching wired PLC / Redstone bus behavior).
    pub fn emit(&mut self, channel: SignalChannel, active: bool) {
        let idx = (channel.0 & 0x0F) as usize;
        self.channels[idx] |= active;
    }

    pub fn read(&self, channel: SignalChannel) -> bool {
        self.channels[(channel.0 & 0x0F) as usize]
    }

    /// Classic Industry Reforged factory loop: wires a "stop" signal channel from a Level Sensor
    /// into a [`MotorControllerState`]'s `plc_enabled` pin (`stop == true => plc_enabled = false`).
    pub fn drive_vfd_stop_pin(
        &self,
        stop_channel: SignalChannel,
        vfd: &mut MotorControllerState,
    ) {
        vfd.plc_enabled = !self.read(stop_channel);
    }
}

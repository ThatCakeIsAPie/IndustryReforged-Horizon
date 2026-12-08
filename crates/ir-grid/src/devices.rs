use crate::physics::{AMBIENT_TEMP_C, CurrentMode, NOMINAL_FREQUENCY_HZ, VoltageTier};
use serde::{Deserialize, Serialize};

/// Category of electrical load determining AC/DC compatibility and voltage-sag behavior.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LoadCategory {
    /// Electric Furnace, Arc Furnace, Lamps — works equally well on AC or DC.
    Resistive,
    /// Conveyor Motor, Crusher, Washer, Quarry, Pump — runs smoothly on 60 Hz AC;
    /// voltage sag or frequency droop slows unprotected motors proportionally.
    InductiveMotor,
    /// Hall-Heroult Electrolysis Cell, Battery Charger, Assembler, Roboport —
    /// requires DC; raw AC causes stuttering (20%–35% speed) and waste heat.
    ElectrochemicalDc,
}

/// Mechanical or steam-driven AC generator outputting nominal `60.0 Hz` AC.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AlternatorState {
    pub nominal_voltage_v: f32,
    pub max_power_w: f32,
    pub frequency_hz: f32,
    pub phase_rad: f32,
    pub enabled: bool,
    /// Set to `true` if grid frequency drops below `52.0 Hz` (under-frequency protection).
    pub tripped_under_frequency: bool,
    /// Current power being dispatched into the grid (W).
    pub output_power_w: f32,
}

impl AlternatorState {
    pub fn new(tier: VoltageTier, max_power_w: f32) -> Self {
        Self {
            nominal_voltage_v: tier.nominal_voltage_v(),
            max_power_w,
            frequency_hz: NOMINAL_FREQUENCY_HZ,
            phase_rad: 0.0,
            enabled: true,
            tripped_under_frequency: false,
            output_power_w: 0.0,
        }
    }

    pub fn is_active(&self) -> bool {
        self.enabled && !self.tripped_under_frequency && self.max_power_w > 0.0
    }

    pub fn reset_trip(&mut self) {
        self.tripped_under_frequency = false;
    }
}

/// DC Solar Panel source.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SolarPanelState {
    pub nominal_voltage_v: f32,
    pub max_power_w: f32,
    /// Sunlight factor in `0.0..=1.0`.
    pub sunlight: f32,
    pub output_power_w: f32,
}

impl SolarPanelState {
    pub fn new(tier: VoltageTier, max_power_w: f32) -> Self {
        Self {
            nominal_voltage_v: tier.nominal_voltage_v(),
            max_power_w,
            sunlight: 1.0,
            output_power_w: 0.0,
        }
    }

    pub fn available_power_w(&self) -> f32 {
        self.max_power_w * self.sunlight.clamp(0.0, 1.0)
    }
}

/// DC Industrial Battery Bank capable of discharging into or charging from a DC island.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BatteryBankState {
    pub nominal_voltage_v: f32,
    pub stored_wh: f32,
    pub capacity_wh: f32,
    pub max_discharge_w: f32,
    pub max_charge_w: f32,
    pub discharging_w: f32,
}

impl BatteryBankState {
    pub fn new(tier: VoltageTier, capacity_wh: f32, initial_wh: f32, max_rate_w: f32) -> Self {
        Self {
            nominal_voltage_v: tier.nominal_voltage_v(),
            stored_wh: initial_wh.clamp(0.0, capacity_wh),
            capacity_wh,
            max_discharge_w: max_rate_w,
            max_charge_w: max_rate_w,
            discharging_w: 0.0,
        }
    }

    /// Available discharge power for one tick (`1/20` s = `1/72_000` hour).
    pub fn available_discharge_w(&self) -> f32 {
        if self.stored_wh <= 0.0 {
            return 0.0;
        }
        let max_energy_w = self.stored_wh * 72_000.0;
        self.max_discharge_w.min(max_energy_w)
    }

    pub fn consume_tick_power(&mut self, watts: f32) {
        let used = watts.max(0.0);
        self.discharging_w = used;
        let wh_used = used / 72_000.0;
        self.stored_wh = (self.stored_wh - wh_used).max(0.0);
    }
}

/// Single circuit inside a wall-mounted Breaker Panel or inline Circuit Breaker.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BreakerCircuit {
    pub rated_amps: f32,
    pub closed: bool,
    pub tripped: bool,
    /// Inverse-time thermal trip integrator (`>= TRIP_THRESHOLD` trips the breaker).
    pub trip_accumulator: f32,
    pub measured_amps: f32,
}

impl BreakerCircuit {
    /// Tuned so a `1.5x` sustained overload trips cleanly in 15 ticks (within the 10–20 tick window),
    /// while brief 5-tick startup surges do not nuisance-trip.
    pub const TRIP_THRESHOLD: f32 = 7.5;

    pub fn new(rated_amps: f32) -> Self {
        Self {
            rated_amps: rated_amps.max(1.0),
            closed: true,
            tripped: false,
            trip_accumulator: 0.0,
            measured_amps: 0.0,
        }
    }

    pub fn is_conducting(&self) -> bool {
        self.closed && !self.tripped
    }

    pub fn reset(&mut self) {
        self.tripped = false;
        self.closed = true;
        self.trip_accumulator = 0.0;
    }
}

/// Wall-mounted Breaker Panel (1–8 independent circuits) or inline single Circuit Breaker.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BreakerPanelState {
    pub circuits: Vec<BreakerCircuit>,
    /// Index of the primary inline circuit when used as an inline feeder breaker.
    pub active_circuit: usize,
}

impl BreakerPanelState {
    pub fn single(rated_amps: f32) -> Self {
        Self {
            circuits: vec![BreakerCircuit::new(rated_amps)],
            active_circuit: 0,
        }
    }

    pub fn panel(circuit_ratings: &[f32]) -> Self {
        assert!(!circuit_ratings.is_empty(), "Breaker panel requires at least 1 circuit");
        Self {
            circuits: circuit_ratings
                .iter()
                .map(|&amps| BreakerCircuit::new(amps))
                .collect(),
            active_circuit: 0,
        }
    }

    pub fn primary_circuit(&self) -> &BreakerCircuit {
        &self.circuits[self.active_circuit]
    }

    pub fn primary_circuit_mut(&mut self) -> &mut BreakerCircuit {
        &mut self.circuits[self.active_circuit]
    }

    pub fn is_conducting(&self) -> bool {
        self.primary_circuit().is_conducting()
    }
}

/// Manual Lockout/Tagout blade Disconnect Switch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisconnectSwitchState {
    pub closed: bool,
    pub locked_out: bool,
}

impl DisconnectSwitchState {
    pub fn new(closed: bool) -> Self {
        Self {
            closed,
            locked_out: false,
        }
    }
}

/// Grounded Lightning Arrester that shunts thunderstorm surge transients safely to earth.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LightningArresterState {
    /// Must be grounded to an earth/copper rod to function.
    pub grounded: bool,
    pub clamp_voltage_v: f32,
    pub shunt_count: u32,
    pub last_shunt_tick: Option<u64>,
}

impl LightningArresterState {
    pub fn new(tier: VoltageTier, grounded: bool) -> Self {
        Self {
            grounded,
            clamp_voltage_v: tier.nominal_voltage_v() * 1.25,
            shunt_count: 0,
            last_shunt_tick: None,
        }
    }
}

/// Terminal state of an industrial machine wired to the grid.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MachineLoadState {
    pub category: LoadCategory,
    pub nominal_voltage_v: f32,
    pub requested_power_w: f32,
    /// Optional external sag override or measured terminal voltage.
    pub terminal_voltage_v: f32,
    pub terminal_mode: CurrentMode,
    pub supplied_power_w: f32,
    /// Effective operational speed/efficiency in `0.0..=1.5`.
    pub effective_speed: f32,
    /// True when an `ElectrochemicalDc` load is fed raw AC.
    pub wrong_mode_stuttering: bool,
    /// Internal waste heat temperature (°C) caused by wrong current mode.
    pub waste_heat_c: f32,
}

impl MachineLoadState {
    pub fn new(category: LoadCategory, tier: VoltageTier, requested_power_w: f32) -> Self {
        Self {
            category,
            nominal_voltage_v: tier.nominal_voltage_v(),
            requested_power_w,
            terminal_voltage_v: 0.0,
            terminal_mode: CurrentMode::Unpowered,
            supplied_power_w: 0.0,
            effective_speed: 0.0,
            wrong_mode_stuttering: false,
            waste_heat_c: AMBIENT_TEMP_C,
        }
    }
}

/// AC-only Step-Up / Step-Down Transformer bridging a primary island and a secondary island.
///
/// Feeding DC causes core saturation: `0 V` secondary output and rapid core heating every tick.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TransformerState {
    pub primary_voltage_v: f32,
    pub secondary_voltage_v: f32,
    pub max_power_w: f32,
    pub efficiency: f32,
    pub core_temp_c: f32,
    pub dc_saturated: bool,
    pub output_voltage_v: f32,
    pub throughput_power_w: f32,
}

impl TransformerState {
    pub fn new(primary: VoltageTier, secondary: VoltageTier, max_power_w: f32) -> Self {
        Self {
            primary_voltage_v: primary.nominal_voltage_v(),
            secondary_voltage_v: secondary.nominal_voltage_v(),
            max_power_w,
            efficiency: 0.98,
            core_temp_c: AMBIENT_TEMP_C,
            dc_saturated: false,
            output_voltage_v: 0.0,
            throughput_power_w: 0.0,
        }
    }

    pub fn ratio(&self) -> f32 {
        if self.primary_voltage_v <= 0.0 {
            0.0
        } else {
            self.secondary_voltage_v / self.primary_voltage_v
        }
    }
}

/// `AC -> DC` Rectifier bridging an AC supply island to a DC load island.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RectifierState {
    pub max_power_w: f32,
    pub efficiency: f32,
    pub output_voltage_v: f32,
    pub throughput_power_w: f32,
}

impl RectifierState {
    pub fn new(max_power_w: f32) -> Self {
        Self {
            max_power_w,
            efficiency: 0.96,
            output_voltage_v: 0.0,
            throughput_power_w: 0.0,
        }
    }
}

/// `DC -> AC` Inverter auto-synchronizing to `60.0 Hz` AC so Solar/Batteries can drive Transformers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InverterState {
    pub max_power_w: f32,
    pub efficiency: f32,
    pub target_frequency_hz: f32,
    pub target_phase_rad: f32,
    pub output_voltage_v: f32,
    pub throughput_power_w: f32,
}

impl InverterState {
    pub fn new(max_power_w: f32) -> Self {
        Self {
            max_power_w,
            efficiency: 0.95,
            target_frequency_hz: NOMINAL_FREQUENCY_HZ,
            target_phase_rad: 0.0,
            output_voltage_v: 0.0,
            throughput_power_w: 0.0,
        }
    }
}

/// Variable Frequency Drive / Voltage Regulator protecting AC motors and conveyors from voltage sags.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MotorControllerState {
    pub nominal_voltage_v: f32,
    pub max_power_w: f32,
    /// Capacitor energy buffer in Joules used to ride through voltage/frequency sags.
    pub buffer_j: f32,
    pub max_buffer_j: f32,
    /// Operator speed dial (`0.25..=1.50`).
    pub speed_dial: f32,
    /// PLC enable pin controlled by Level Sensors / Signal Wires.
    pub plc_enabled: bool,
    pub regulated_voltage_v: f32,
    pub regulated_speed: f32,
    pub throughput_power_w: f32,
}

impl MotorControllerState {
    pub fn new(tier: VoltageTier, max_power_w: f32) -> Self {
        let max_buffer_j = max_power_w * 5.0; // 5 seconds of ride-through buffer
        Self {
            nominal_voltage_v: tier.nominal_voltage_v(),
            max_power_w,
            buffer_j: max_buffer_j,
            max_buffer_j,
            speed_dial: 1.0,
            plc_enabled: true,
            regulated_voltage_v: 0.0,
            regulated_speed: 0.0,
            throughput_power_w: 0.0,
        }
    }

    pub fn set_speed_dial(&mut self, speed: f32) {
        self.speed_dial = speed.clamp(0.25, 1.50);
    }
}

/// Multi-generator AC Synchroscope that matches phase & frequency before tying two grids.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SynchroscopeState {
    pub closed: bool,
    pub auto_sync: bool,
    pub synchronized: bool,
    pub phase_diff_rad: f32,
    pub freq_diff_hz: f32,
}

impl SynchroscopeState {
    pub fn new(auto_sync: bool) -> Self {
        Self {
            closed: false,
            auto_sync,
            synchronized: false,
            phase_diff_rad: 0.0,
            freq_diff_hz: 0.0,
        }
    }
}

/// Node device kinds present in the collapsed electrical graph.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum NodeDevice {
    Junction,
    Alternator(AlternatorState),
    SolarPanel(SolarPanelState),
    BatteryBank(BatteryBankState),
    BreakerPanel(BreakerPanelState),
    DisconnectSwitch(DisconnectSwitchState),
    LightningArrester(LightningArresterState),
    MachineLoad(MachineLoadState),
}

/// Two-port power conversion / tie bridges linking a primary node to a secondary node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum BridgeKind {
    Transformer(TransformerState),
    Rectifier(RectifierState),
    Inverter(InverterState),
    MotorController(MotorControllerState),
    Synchroscope(SynchroscopeState),
}

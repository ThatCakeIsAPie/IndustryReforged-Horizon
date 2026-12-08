//! Client-side Engineer's Goggles HUD telemetry and Ponder storyboard cache.

use ir_ponder::{PonderStoryboard, all_storyboards};
use mod_api::DrawContext;
use std::sync::{Mutex, OnceLock};

static PONDER_CACHE: OnceLock<Vec<PonderStoryboard>> = OnceLock::new();

pub fn storyboards() -> &'static [PonderStoryboard] {
    PONDER_CACHE.get_or_init(all_storyboards)
}

/// Live client-side telemetry snapshot rendered by Engineer's Goggles in `render_gui_post`.
#[derive(Debug, Clone, Default)]
pub struct HudTelemetry {
    pub visible: bool,
    pub header: String,
    pub electrical_line: String,
    pub status_line: String,
    pub alert_line: Option<String>,
}

static HUD_STATE: OnceLock<Mutex<HudTelemetry>> = OnceLock::new();

pub fn hud_state() -> &'static Mutex<HudTelemetry> {
    HUD_STATE.get_or_init(|| Mutex::new(HudTelemetry::default()))
}

pub fn update_hud_snapshot(
    islands: usize,
    total_gen_w: f32,
    total_demand_w: f32,
    freq_hz: f32,
    active_quarries: usize,
    pending_maint: usize,
    alert: Option<String>,
) {
    if let Ok(mut hud) = hud_state().lock() {
        hud.visible = islands > 0 || active_quarries > 0 || alert.is_some();
        hud.header = "Industry Reforged • Goggles HUD".to_string();
        hud.electrical_line = format!(
            "Grid: {islands} isl | {:.1} Hz | Gen {:.1} kW / Load {:.1} kW",
            freq_hz,
            total_gen_w / 1000.0,
            total_demand_w / 1000.0
        );
        hud.status_line = format!("Quarries: {active_quarries} | Maintenance: {pending_maint}");
        hud.alert_line = alert;
    }
}

/// Formats a single-line Engineer's Goggles reading for an electrical component.
pub fn format_goggles_hud(
    title: &str,
    volts: f32,
    amps: f32,
    watts: f32,
    hz: Option<f32>,
    wire_temp_c: f32,
) -> String {
    let mode = match hz {
        Some(f) => format!("AC {f:.1} Hz"),
        None => "DC".to_string(),
    };
    format!("{title} | {volts:.0} V {mode} | {amps:.1} A ({watts:.0} W) | Wire {wire_temp_c:.0}°C")
}

/// Renders the live industrial telemetry panel on screen when active.
pub fn draw_goggles_hud(draw: &mut dyn DrawContext) {
    let Ok(hud) = hud_state().lock() else {
        return;
    };
    if !hud.visible {
        return;
    }

    let x = 8.0_f32;
    let y = 8.0_f32;
    let line_h = 11.0_f32;
    let lines = if hud.alert_line.is_some() { 4 } else { 3 };
    let mut max_w = draw
        .text_width(&hud.header)
        .max(draw.text_width(&hud.electrical_line))
        .max(draw.text_width(&hud.status_line));
    if let Some(alert) = &hud.alert_line {
        max_w = max_w.max(draw.text_width(alert));
    }

    let w = (max_w + 16.0).max(180.0);
    let h = lines as f32 * line_h + 12.0;

    // Translucent dark industrial panel with gold accent left stripe.
    draw.fill([x, y, w, h], 0xB810141A);
    draw.fill([x, y, 2.5, h], 0xFFF0B429);

    draw.text(&hud.header, [x + 8.0, y + 5.0], 0xFFF0B429, true);
    draw.text(
        &hud.electrical_line,
        [x + 8.0, y + 5.0 + line_h],
        0xFFE6EDF3,
        true,
    );
    draw.text(
        &hud.status_line,
        [x + 8.0, y + 5.0 + line_h * 2.0],
        0xFF8BE9FD,
        true,
    );
    if let Some(alert) = &hud.alert_line {
        draw.text(alert, [x + 8.0, y + 5.0 + line_h * 3.0], 0xFFFF5555, true);
    }
}

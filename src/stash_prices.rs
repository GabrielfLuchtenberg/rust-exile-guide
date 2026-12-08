mod layout;
mod platform;

use std::{collections::HashSet, path::PathBuf, time::Duration};

use eframe::egui::{self, Align2, Color32, FontId, Rect, Stroke, StrokeKind, Vec2, pos2, vec2};
use serde::{Deserialize, Serialize};

use crate::prices::{Currency, PriceLoader, Prices, Status};

use self::{
    layout::{Layouts, Placed},
    platform::Platform,
};

const COPPER: Color32 = Color32::from_rgb(226, 180, 127);
const GOLD: Color32 = Color32::from_rgb(239, 217, 114);
const PANEL: Color32 = Color32::from_rgba_premultiplied(18, 15, 12, 235);

#[derive(Deserialize, Serialize)]
#[serde(default)]
struct Settings {
    enabled: bool,
    tab: String,
    league: String,
    currency: Currency,
    minimum: f64,
    offset: [i32; 2],
    folders: HashSet<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: true,
            tab: "currency1".into(),
            league: String::new(),
            currency: Currency::Exalted,
            minimum: 1.0,
            offset: [0, 0],
            folders: HashSet::new(),
        }
    }
}

pub struct StashPrices {
    layouts: Layouts,
    settings: Settings,
    platform: Platform,
    demo_prices: Prices,
    live_preview: bool,
    held: bool,
    mouse_down: bool,
}

impl StashPrices {
    pub fn new() -> Self {
        let layouts = Layouts::bundled();
        let mut settings: Settings = settings_path()
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        if !layouts.tabs.contains_key(&settings.tab) {
            settings.tab = layouts.tabs.first().expect("bundled stash tabs").0.clone();
        }
        settings.minimum = settings.minimum.clamp(0.0, 100_000.0);
        settings.offset = settings.offset.map(|axis| axis.clamp(-40, 40));
        let demo_prices = Prices::demo(layouts.tabs.values().flat_map(|tab| {
            layouts
                .place(tab, 1080.0, false, [0, 0])
                .slots
                .into_iter()
                .map(|slot| slot.id)
        }));
        Self {
            layouts,
            settings,
            platform: Platform::new(),
            demo_prices,
            live_preview: false,
            held: false,
            mouse_down: false,
        }
    }

    pub fn overlay(&mut self, ctx: &egui::Context, loader: &mut PriceLoader) {
        if !self.settings.enabled {
            self.held = false;
            return;
        }
        let frame = self.platform.held_game();
        ctx.request_repaint_after(Duration::from_millis(if frame.is_some() { 16 } else { 75 }));
        let Some(frame) = frame else {
            self.held = false;
            return;
        };
        if self.held && frame.mouse_down && !self.mouse_down {
            let pointer = pos2(
                frame.pointer[0] - frame.origin[0],
                frame.pointer[1] - frame.origin[1],
            );
            if let Some(button) = placed(&self.layouts, &self.settings, frame.size[1])
                .buttons
                .into_iter()
                .find(|button| {
                    cell_rect(button.origin, button.size, 1.0, egui::Pos2::ZERO).contains(pointer)
                })
            {
                self.settings.tab = button.id.into();
                self.save();
            }
        }
        self.held = true;
        self.mouse_down = frame.mouse_down;

        let tab = &self.layouts.tabs[&self.settings.tab];
        let status = loader.prices(self.settings.league.trim(), &tab.types);
        let scale = frame.scale.max(0.1);
        let bounds = Vec2::from(frame.size) / scale;
        ctx.show_viewport_immediate(
            egui::ViewportId::from_hash_of("stash-prices"),
            egui::ViewportBuilder::default()
                .with_title("Stash prices overlay")
                .with_decorations(false)
                .with_transparent(true)
                .with_resizable(false)
                .with_active(false)
                .with_taskbar(false)
                .with_mouse_passthrough(true)
                .with_always_on_top()
                .with_position(pos2(frame.origin[0] / scale, frame.origin[1] / scale))
                .with_inner_size(bounds),
            |ui, class| {
                if class == egui::ViewportClass::EmbeddedWindow {
                    return;
                }
                #[cfg(target_os = "macos")]
                platform::show_in_fullscreen_space();
                let painter = ui.painter();
                let layout = placed(&self.layouts, &self.settings, frame.size[1]);
                let prices = match status {
                    Status::Ready(prices) => Some(prices),
                    _ => None,
                };
                let area = Rect::from_min_size(egui::Pos2::ZERO, bounds);
                let tags = paint_slots(
                    painter,
                    &layout,
                    &self.settings,
                    prices,
                    area.min,
                    1.0 / scale,
                    false,
                );
                let title = tab_name(&self.settings.tab);
                let message = message(status, tags);
                badge(
                    painter,
                    area.center_top() + vec2(0.0, 6.0),
                    &title,
                    Align2::CENTER_TOP,
                    14.0,
                    false,
                );
                if let Some(message) = message {
                    badge(
                        painter,
                        area.center_top() + vec2(0.0, 32.0),
                        message,
                        Align2::CENTER_TOP,
                        12.0,
                        false,
                    );
                }
            },
        );
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, loader: &mut PriceLoader) {
        ui.heading("Stash prices");
        ui.label(
            "Hold F7 with Path of Exile 2 focused to show prices over the selected special tab.",
        );
        #[cfg(target_os = "macos")]
        ui.label("Use fullscreen or borderless fullscreen. Allow Accessibility and Input Monitoring for Rust Exile Guide in System Settings.");
        #[cfg(target_os = "linux")]
        ui.label("The in-game overlay requires an X11 session.");
        ui.add_space(8.0);
        let mut changed = ui
            .checkbox(&mut self.settings.enabled, "Enable in-game overlay")
            .changed();
        egui::Grid::new("stash-settings")
            .num_columns(2)
            .spacing([14.0, 8.0])
            .show(ui, |ui| {
                ui.label("Stash tab");
                egui::ComboBox::from_id_salt("stash-tab")
                    .selected_text(tab_name(&self.settings.tab))
                    .show_ui(ui, |ui| {
                        for id in self.layouts.tabs.keys() {
                            changed |= ui
                                .selectable_value(&mut self.settings.tab, id.clone(), tab_name(id))
                                .changed();
                        }
                    });
                ui.end_row();
                ui.label("Stash folder");
                let mut in_folder = self.settings.folders.contains(&self.settings.tab);
                if ui
                    .checkbox(&mut in_folder, "This tab is inside a folder")
                    .changed()
                {
                    if in_folder {
                        self.settings.folders.insert(self.settings.tab.clone());
                    } else {
                        self.settings.folders.remove(&self.settings.tab);
                    }
                    changed = true;
                }
                ui.end_row();
                ui.label("League");
                let response = ui.add(
                    egui::TextEdit::singleline(&mut self.settings.league).hint_text("Automatic"),
                );
                changed |= response.lost_focus();
                ui.end_row();
                ui.label("Minimum price");
                ui.horizontal(|ui| {
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut self.settings.minimum).range(0.0..=100_000.0),
                        )
                        .changed();
                    changed |= ui
                        .selectable_value(&mut self.settings.currency, Currency::Exalted, "Exalted")
                        .changed();
                    changed |= ui
                        .selectable_value(&mut self.settings.currency, Currency::Chaos, "Chaos")
                        .changed();
                });
                ui.end_row();
                ui.label("Position adjustment");
                ui.horizontal(|ui| {
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut self.settings.offset[0])
                                .range(-40..=40)
                                .prefix("X "),
                        )
                        .changed();
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut self.settings.offset[1])
                                .range(-40..=40)
                                .prefix("Y "),
                        )
                        .changed();
                    if ui.button("Reset").clicked() {
                        self.settings.offset = [0, 0];
                        changed = true;
                    }
                });
                ui.end_row();
            });
        if changed {
            self.save();
        }

        ui.separator();
        ui.horizontal(|ui| {
            ui.heading("Slot preview");
            ui.checkbox(&mut self.live_preview, "Use live prices");
        });
        let area_size = ui
            .available_size()
            .min(vec2(960.0, 540.0))
            .max(vec2(1.0, 1.0));
        let scale = (area_size.x / 850.0).min(area_size.y / 1080.0);
        let (area, _) = ui.allocate_exact_size(vec2(850.0, 1080.0) * scale, egui::Sense::hover());
        let painter = ui.painter_at(area);
        painter.rect_filled(area, 5.0, Color32::from_rgb(13, 17, 22));
        let layout = placed(&self.layouts, &self.settings, 1080.0);
        if self.live_preview {
            let tab = &self.layouts.tabs[&self.settings.tab];
            let status = loader.prices(self.settings.league.trim(), &tab.types);
            let prices = match status {
                Status::Ready(prices) => Some(prices),
                _ => None,
            };
            let tags = paint_slots(
                &painter,
                &layout,
                &self.settings,
                prices,
                area.min,
                scale,
                true,
            );
            if let Some(message) = message(status, tags) {
                painter.text(
                    area.center_top() + vec2(0.0, 10.0),
                    Align2::CENTER_TOP,
                    message,
                    FontId::proportional(13.0),
                    COPPER,
                );
            }
        } else {
            paint_slots(
                &painter,
                &layout,
                &self.settings,
                Some(&self.demo_prices),
                area.min,
                scale,
                true,
            );
            painter.text(
                area.center_top() + vec2(0.0, 10.0),
                Align2::CENTER_TOP,
                "Sample prices",
                FontId::proportional(13.0),
                COPPER,
            );
        }
    }

    pub fn league(&self) -> &str {
        &self.settings.league
    }

    pub fn set_league(&mut self, league: String) {
        if league != self.settings.league {
            self.settings.league = league;
            self.save();
        }
    }

    fn save(&self) {
        if let Some(path) = settings_path()
            && let Some(parent) = path.parent()
            && let Ok(bytes) = serde_json::to_vec_pretty(&self.settings)
            && let Err(error) =
                std::fs::create_dir_all(parent).and_then(|()| std::fs::write(&path, bytes))
        {
            eprintln!("Could not save stash settings: {error}");
        }
    }
}

fn settings_path() -> Option<PathBuf> {
    Some(
        crate::platform_config_dir()?
            .join("rust-exile-guide")
            .join("stash-prices.json"),
    )
}

fn placed<'a>(layouts: &'a Layouts, settings: &Settings, height: f32) -> Placed<'a> {
    layouts.place(
        &layouts.tabs[&settings.tab],
        height,
        settings.folders.contains(&settings.tab),
        settings.offset,
    )
}

fn tab_name(id: &str) -> String {
    match id {
        "currency1" => "Currency".into(),
        "runes1" => "Runes 1".into(),
        "runes2" => "Runes 2".into(),
        "soulcores" => "Soul Cores".into(),
        _ => {
            let mut letters = id.chars();
            letters.next().map_or_else(String::new, |first| {
                format!("{}{}", first.to_ascii_uppercase(), letters.as_str())
            })
        }
    }
}

fn cell_rect(origin: [f32; 2], size: f32, scale: f32, offset: egui::Pos2) -> Rect {
    Rect::from_min_size(
        offset + Vec2::from(origin) * scale,
        Vec2::splat(size * scale),
    )
}

fn paint_slots(
    painter: &egui::Painter,
    layout: &Placed<'_>,
    settings: &Settings,
    prices: Option<&Prices>,
    origin: egui::Pos2,
    scale: f32,
    outlines: bool,
) -> usize {
    if outlines {
        for slot in &layout.slots {
            painter.rect_stroke(
                cell_rect(slot.origin, slot.size, scale, origin),
                3.0,
                Stroke::new(1.0_f32, Color32::from_gray(61)),
                StrokeKind::Inside,
            );
        }
    }
    let Some(prices) = prices else { return 0 };
    let mut shown: Vec<_> = layout
        .slots
        .iter()
        .filter_map(|slot| {
            let value = prices.value(slot.id)?;
            prices
                .passes_minimum(value, settings.currency, settings.minimum)
                .then_some((slot, value))
        })
        .collect();
    shown.sort_by(|(_, a), (_, b)| b.total_cmp(a));
    let best: HashSet<_> = shown.iter().take(3).map(|(slot, _)| slot.id).collect();
    for (slot, value) in &shown {
        let rect = cell_rect(slot.origin, slot.size, scale, origin);
        badge(
            painter,
            rect.right_bottom(),
            &prices.label(*value, settings.currency),
            Align2::RIGHT_BOTTOM,
            (rect.width() * 0.28).clamp(5.0, 13.0),
            best.contains(slot.id),
        );
    }
    shown.len()
}

fn badge(
    painter: &egui::Painter,
    position: egui::Pos2,
    text: &str,
    align: Align2,
    size: f32,
    best: bool,
) {
    let color = if best { GOLD } else { COPPER };
    let galley = painter.layout_no_wrap(text.to_owned(), FontId::proportional(size), color);
    let rect = align.anchor_size(position, galley.size() + vec2(6.0, 2.0));
    painter.rect(
        rect,
        3.0,
        PANEL,
        Stroke::new(1.0_f32, color.gamma_multiply(0.65)),
        StrokeKind::Inside,
    );
    painter.galley(rect.min + vec2(3.0, 1.0), galley, color);
}

fn message(status: &Status, count: usize) -> Option<&'static str> {
    match status {
        Status::Loading => Some("Loading poe.ninja prices…"),
        Status::Offline => Some("No poe.ninja prices available. Check the league and connection."),
        Status::Ready(_) if count == 0 => Some("No prices meet the minimum for this tab."),
        Status::Ready(_) => None,
    }
}

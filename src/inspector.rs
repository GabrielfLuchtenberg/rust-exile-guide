use crate::{economy::Economy, prices::PriceLoader};
use eframe::egui::{self, Color32, FontId, RichText, TextFormat};
use rust_exile_guide::{
    item_lang::{ItemLanguage, is_pt_item_text},
    item_parser::{ItemMod, ModKind, ModPart, ParsedItem, parse_item},
};

const MUTED: Color32 = Color32::from_rgb(151, 164, 179);
const BRASS: Color32 = Color32::from_rgb(220, 184, 116);

#[derive(Default, PartialEq)]
enum Page {
    #[default]
    Inspector,
    StashPrices,
    Economy,
    Profit,
}

pub struct Inspector {
    language: Option<(ItemLanguage, Option<String>)>,
    input: String,
    item: Option<ParsedItem>,
    portuguese: bool,
    stash_prices: crate::stash_prices::StashPrices,
    page: Page,
    price_loader: PriceLoader,
    economy: Economy,
}

impl Inspector {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut style = (*cc.egui_ctx.global_style()).clone();
        style.visuals = egui::Visuals::dark();
        style.visuals.panel_fill = Color32::from_rgb(22, 28, 36);
        style.visuals.extreme_bg_color = Color32::from_rgb(15, 20, 27);
        style.visuals.override_text_color = Some(Color32::from_rgb(229, 234, 240));
        style.visuals.selection.bg_fill = Color32::from_rgb(89, 75, 45);
        style.visuals.selection.stroke.color = BRASS;
        style.spacing.item_spacing = egui::vec2(10.0, 8.0);
        style.spacing.button_padding = egui::vec2(12.0, 7.0);
        cc.egui_ctx.set_global_style(style);
        let mut app = Self {
            language: None,
            input: crate::SAMPLE.into(),
            item: None,
            portuguese: false,
            stash_prices: crate::stash_prices::StashPrices::new(),
            page: Page::default(),
            price_loader: PriceLoader::new(cc.egui_ctx.clone()),
            economy: Economy::default(),
        };
        app.parse();
        app
    }

    fn parse(&mut self) {
        self.portuguese = is_pt_item_text(&self.input);
        self.item = if self.portuguese {
            let (language, _) = self.language.get_or_insert_with(crate::load_language);
            parse_item(&language.translate_item_text(&self.input))
        } else {
            parse_item(&self.input)
        };
    }

    fn input_panel(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("ITEM TEXT").small().strong().color(MUTED));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("Clear").clicked() {
                    self.input.clear();
                    self.parse();
                }
                if ui.small_button("Load demo").clicked() {
                    self.input = crate::SAMPLE.into();
                    self.parse();
                }
            });
        });
        ui.add_space(6.0);
        let mut changed = false;
        egui::ScrollArea::vertical()
            .id_salt("input-scroll")
            .max_height((ui.available_height() - 30.0).max(60.0))
            .show(ui, |ui| {
                changed = ui
                    .add(
                        egui::TextEdit::multiline(&mut self.input)
                            .id_salt("item-input")
                            .font(egui::TextStyle::Monospace)
                            .desired_width(f32::INFINITY)
                            .desired_rows(30)
                            .hint_text("Paste copied item text here…"),
                    )
                    .changed();
            });
        if changed {
            self.parse();
        }
        ui.add_space(5.0);
        ui.label(
            RichText::new("English / Português · updates as you type")
                .small()
                .color(MUTED),
        );
    }

    fn results_panel(&self, ui: &mut egui::Ui) {
        ui.label(RichText::new("INSPECTION").small().strong().color(MUTED));
        ui.add_space(12.0);
        egui::ScrollArea::vertical().id_salt("results-scroll").show(ui, |ui| {
            if self.portuguese
                && let Some((_, Some(status))) = &self.language
            {
                egui::Frame::new()
                    .fill(Color32::from_rgb(55, 44, 29))
                    .inner_margin(10)
                    .show(ui, |ui| {
                        ui.label(RichText::new("Trade data unavailable. Some modifiers may stay in Portuguese.").small().color(BRASS))
                            .on_hover_text(status);
                    });
                ui.add_space(10.0);
            }
            let Some(item) = &self.item else {
                ui.add_space(24.0);
                let empty = self.input.trim().is_empty();
                ui.heading(if empty { "Ready for an item" } else { "Item not recognized" });
                ui.label(RichText::new(if empty { "Paste item text from the game to inspect its properties and modifiers." } else { "Copy the full item, including Item Class and Rarity. English and Portuguese are supported." }).color(MUTED));
                return;
            };
            let rarity_color = match item.rarity.as_str() { "Rare" => BRASS, "Unique" => Color32::from_rgb(223, 153, 99), "Magic" => Color32::from_rgb(151, 175, 236), _ => Color32::LIGHT_GRAY };
            ui.label(RichText::new(&item.rarity).small().color(rarity_color));
            ui.label(RichText::new(&item.name).size(26.0).strong().color(rarity_color));
            if !item.base.is_empty() && item.base != item.name { ui.label(RichText::new(&item.base).size(16.0).color(MUTED)); }
            ui.add_space(12.0);
            egui::Grid::new("properties").num_columns(2).spacing([22.0, 7.0]).show(ui, |ui| {
                property(ui, "Class", &item.item_class);
                if let Some(value) = item.item_level { property(ui, "Item level", &value.to_string()); }
                if let Some(value) = item.quality { property(ui, "Quality", &format!("{value}%")); }
                if let Some(value) = item.level_req { property(ui, "Required level", &value.to_string()); }
                for attr in &item.attrs { property(ui, &format!("Required {}", attr.label), &attr.value); }
                for prop in &item.properties { property(ui, &prop.label, &prop.value); }
                if let Some(sockets) = &item.sockets { property(ui, "Sockets", sockets); }
            });
            let flags: Vec<_> = [(item.twice_corrupted, "Twice corrupted"), (item.corrupted && !item.twice_corrupted, "Corrupted"), (item.unidentified, "Unidentified"), (item.mirrored, "Mirrored"), (item.sanctified, "Sanctified"), (item.foil, "Foil")].into_iter().filter_map(|(active, label)| active.then_some(label)).collect();
            if !flags.is_empty() { ui.add_space(10.0); ui.label(RichText::new(flags.join(" · ")).color(Color32::from_rgb(226, 153, 137))); }
            for (kind, title) in [(ModKind::Implicit, "Implicit"), (ModKind::Enchant, "Enchantments"), (ModKind::Rune, "Runes"), (ModKind::Prefix, "Prefixes"), (ModKind::Suffix, "Suffixes"), (ModKind::Unique, "Unique modifiers"), (ModKind::Desecrated, "Desecrated"), (ModKind::Explicit, "Explicit modifiers")] {
                let mods: Vec<_> = item.mods.iter().filter(|modifier| modifier.kind == kind).collect();
                if mods.is_empty() { continue; }
                ui.add_space(16.0);
                ui.separator();
                ui.label(RichText::new(title).strong().color(BRASS));
                for modifier in mods { modifier_ui(ui, modifier); }
            }
            if item.mods.is_empty() { ui.add_space(16.0); ui.label(RichText::new("No modifiers found").color(MUTED)); }
            ui.add_space(16.0);
        });
    }
}

fn property(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.label(RichText::new(label).color(MUTED));
    ui.label(value);
    ui.end_row();
}

fn modifier_ui(ui: &mut egui::Ui, modifier: &ItemMod) {
    egui::Frame::new()
        .fill(Color32::from_rgb(30, 38, 48))
        .inner_margin(12)
        .corner_radius(5)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if modifier.name.is_some()
                || modifier.tier.is_some()
                || modifier.origin.flatten().is_some()
            {
                ui.horizontal_wrapped(|ui| {
                    if let Some(name) = &modifier.name {
                        ui.label(RichText::new(name).small().color(MUTED));
                    }
                    if let Some(tier) = modifier.tier {
                        ui.label(RichText::new(format!("Tier {tier}")).small().color(MUTED));
                    }
                    if let Some(Some(origin)) = modifier.origin {
                        ui.label(RichText::new(format!("{origin:?}")).small().color(BRASS));
                    }
                });
            }
            for line in &modifier.lines {
                let mut job = egui::text::LayoutJob::default();
                for part in line {
                    let (text, color, size) = match part {
                        ModPart::Text { text } => {
                            (text.clone(), Color32::from_rgb(225, 231, 237), 14.0)
                        }
                        ModPart::Range {
                            shown, min, max, ..
                        } => (format!("{shown} ({min}–{max})"), BRASS, 14.0),
                    };
                    job.append(
                        &text,
                        0.0,
                        TextFormat {
                            font_id: FontId::proportional(size),
                            color,
                            ..Default::default()
                        },
                    );
                }
                ui.label(job);
            }
            if let Some(roll) = modifier.roll.filter(|roll| roll.is_finite()) {
                ui.add_space(3.0);
                ui.add(
                    egui::ProgressBar::new(roll.clamp(0.0, 1.0) as f32)
                        .desired_height(5.0)
                        .fill(BRASS),
                );
                ui.label(
                    RichText::new(format!("{:.0}% roll", roll * 100.0))
                        .small()
                        .color(MUTED),
                );
            }
        });
}

impl eframe::App for Inspector {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.stash_prices.overlay(ui.ctx(), &mut self.price_loader);
        if self.page == Page::Inspector
            && ui.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter))
        {
            self.parse();
        }
        egui::Panel::top("toolbar")
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(29, 36, 45))
                    .inner_margin(egui::Margin::symmetric(18, 12)),
            )
            .show_inside(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("EXILE").size(17.0).strong().color(BRASS));
                    ui.selectable_value(&mut self.page, Page::Inspector, "Item Inspector");
                    ui.selectable_value(&mut self.page, Page::StashPrices, "Stash prices");
                    ui.selectable_value(&mut self.page, Page::Economy, "Economy");
                    ui.selectable_value(&mut self.page, Page::Profit, "Profit Calculator");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.page == Page::Inspector
                            && ui
                                .button("Inspect")
                                .on_hover_text("Inspect item · Ctrl/Cmd+Enter")
                                .clicked()
                        {
                            self.parse();
                        }
                    });
                });
            });
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(22, 28, 36))
                    .inner_margin(18),
            )
            .show_inside(ui, |ui| {
                match self.page {
                    Page::StashPrices => {
                        self.stash_prices.ui(ui, &mut self.price_loader);
                        return;
                    }
                    Page::Economy => {
                        let mut league = self.stash_prices.league().to_owned();
                        egui::ScrollArea::both()
                            .id_salt("economy-page")
                            .show(ui, |ui| {
                                self.economy.ui(ui, &mut self.price_loader, &mut league);
                            });
                        self.stash_prices.set_league(league);
                        return;
                    }
                    Page::Profit => {
                        ui.heading("Profit Calculator");
                        ui.label("Coming soon");
                        ui.label("Add up the value of what you farmed and compare strategies.");
                        return;
                    }
                    Page::Inspector => {}
                }
                if ui.available_width() >= 660.0 {
                    ui.columns(2, |columns| {
                        self.input_panel(&mut columns[0]);
                        self.results_panel(&mut columns[1]);
                    });
                } else {
                    let height = (ui.available_height() * 0.40).max(110.0);
                    ui.allocate_ui(egui::vec2(ui.available_width(), height), |ui| {
                        self.input_panel(ui)
                    });
                    ui.add_space(8.0);
                    ui.separator();
                    self.results_panel(ui);
                }
            });
    }
}

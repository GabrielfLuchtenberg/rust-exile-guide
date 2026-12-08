use std::{cmp::Ordering, fs, path::PathBuf};

use eframe::egui::{self, Color32, Stroke};
use serde::{Deserialize, Serialize};

use crate::prices::{MarketRow, PriceLoader, Prices, Status, format_value};

const KINDS: [(&str, &str, &str); 13] = [
    ("Currency", "Currency", "currency"),
    ("Fragments", "Fragments", "fragments"),
    ("Runes", "Runes", "runes"),
    ("SoulCores", "Soul cores", "soul-cores"),
    ("Essences", "Essences", "essences"),
    ("Idols", "Idols", "idols"),
    ("UncutGems", "Uncut gems", "uncut-gems"),
    (
        "LineageSupportGems",
        "Lineage support gems",
        "lineage-support-gems",
    ),
    ("Abyss", "Abyss", "abyssal-bones"),
    ("Ritual", "Ritual", "ritual"),
    ("Expedition", "Expedition", "expedition"),
    ("Delirium", "Delirium", "delirium"),
    ("Breach", "Breach", "breach"),
];

#[derive(Serialize, Deserialize)]
struct Favorite {
    kind: String,
    id: String,
    name: String,
}

#[derive(Clone, Copy, PartialEq)]
enum Sort {
    Name,
    Divine,
    Exalted,
    Change,
}

pub struct Economy {
    league_input: String,
    committed_league: String,
    category: String,
    search: String,
    favorites: Vec<Favorite>,
    favorite_error: Option<String>,
    sort: Sort,
    descending: bool,
    selected: Option<(String, String)>,
    converter: bool,
    from: String,
    to: String,
    amount: f64,
}

impl Default for Economy {
    fn default() -> Self {
        let favorites: Vec<Favorite> = favorite_path()
            .and_then(|path| fs::read(path).ok())
            .and_then(|data| serde_json::from_slice(&data).ok())
            .unwrap_or_default();
        Self {
            league_input: String::new(),
            committed_league: String::new(),
            category: if favorites.is_empty() {
                "Currency"
            } else {
                "Favorites"
            }
            .into(),
            search: String::new(),
            favorites,
            favorite_error: None,
            sort: Sort::Divine,
            descending: true,
            selected: None,
            converter: false,
            from: "divine".into(),
            to: "exalted".into(),
            amount: 1.0,
        }
    }
}

impl Economy {
    pub fn ui(&mut self, ui: &mut egui::Ui, loader: &mut PriceLoader, league: &mut String) {
        if self.committed_league != *league {
            self.league_input.clone_from(league);
            self.committed_league.clone_from(league);
            self.selected = None;
        }
        ui.heading("Economy");
        let mut refresh = false;
        ui.horizontal_wrapped(|ui| {
            ui.label("League");
            let response = ui.add(
                egui::TextEdit::singleline(&mut self.league_input)
                    .hint_text("Automatic")
                    .desired_width(160.0),
            );
            let enter =
                response.has_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            let apply = ui.button("Apply").clicked();
            if response.lost_focus() || enter || apply {
                let next = self.league_input.trim().to_owned();
                self.select_league(league, &next);
            }
            refresh = ui.button("Refresh").clicked();
            ui.selectable_value(&mut self.converter, false, "Market");
            ui.selectable_value(&mut self.converter, true, "Converter");
        });
        if !self.converter {
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("economy-category")
                    .selected_text(category_label(&self.category))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.category,
                            "Favorites".into(),
                            format!("Favorites ({})", self.favorites.len()),
                        );
                        for (id, label, _) in KINDS {
                            ui.selectable_value(&mut self.category, id.into(), label);
                        }
                    });
                ui.add(
                    egui::TextEdit::singleline(&mut self.search)
                        .hint_text("Search all categories")
                        .desired_width(260.0),
                );
                if ui.button("Clear").clicked() {
                    self.search.clear();
                }
            });
        }
        let types = self.required_types();
        if refresh {
            loader.refresh(league, &types);
        }
        match loader.prices(league, &types) {
            Status::Loading => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Loading market prices…");
                });
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(100));
            }
            Status::Offline => {
                ui.colored_label(
                    Color32::LIGHT_RED,
                    "Market prices unavailable. Check your connection and refresh.",
                );
            }
            Status::Ready(prices) => {
                egui::ComboBox::from_id_salt("economy-league")
                    .selected_text(prices.league())
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(league.is_empty(), "Automatic")
                            .clicked()
                        {
                            self.select_league(league, "");
                        }
                        for name in prices.leagues() {
                            if ui.selectable_label(league == name, name).clicked() {
                                self.select_league(league, name);
                            }
                        }
                    });
                self.quotes(ui, prices);
                ui.separator();
                if self.converter {
                    self.converter_ui(ui, prices);
                } else {
                    self.market(ui, prices);
                }
            }
        }
        if let Some(error) = &self.favorite_error {
            ui.colored_label(Color32::LIGHT_RED, error);
        }
        ui.small("Prices provided by poe.ninja. Values are estimates.");
    }

    fn select_league(&mut self, league: &mut String, next: &str) {
        if league != next {
            self.league_input = next.to_owned();
            self.committed_league.clone_from(&self.league_input);
            league.clone_from(&self.league_input);
            self.selected = None;
        }
    }

    fn required_types(&self) -> Vec<String> {
        let mut types = vec!["Currency".to_owned()];
        if !self.converter {
            if !self.search.trim().is_empty() {
                types.extend(KINDS.iter().map(|(id, _, _)| (*id).to_owned()));
            } else if self.category == "Favorites" {
                types.extend(self.favorites.iter().map(|f| f.kind.clone()));
            } else {
                types.push(self.category.clone());
            }
        }
        types.sort();
        types.dedup();
        types
    }

    fn quotes(&self, ui: &mut egui::Ui, prices: &Prices) {
        ui.horizontal_wrapped(|ui| {
            if let Some(rate) = prices.rate("exalted").filter(|r| r.is_finite() && *r > 0.0) {
                ui.label(format!("1 Divine = {} Exalted", format_value(rate)));
                if let Some(chaos) = prices
                    .rows()
                    .find(|r| r.kind == "Currency" && r.id == "chaos")
                    .and_then(|r| r.div)
                {
                    ui.label(format!("1 Chaos = {} Exalted", format_value(chaos * rate)));
                }
            }
            if let Some(mirror) = prices
                .rows()
                .find(|r| r.kind == "Currency" && r.id.starts_with("mirror"))
                .and_then(|r| r.div)
            {
                ui.label(format!("1 Mirror = {} Divine", format_value(mirror)));
            }
        });
    }

    fn converter_ui(&mut self, ui: &mut egui::Ui, prices: &Prices) {
        let currencies: Vec<_> = prices
            .rows()
            .filter(|r| r.kind == "Currency" && r.div.is_some())
            .collect();
        ui.heading("Currency converter");
        ui.add(
            egui::DragValue::new(&mut self.amount)
                .range(0.0..=1e15)
                .speed(1.0),
        );
        currency_choice(ui, "convert-from", &mut self.from, &currencies);
        if ui.button("Swap currencies").clicked() {
            std::mem::swap(&mut self.from, &mut self.to);
        }
        currency_choice(ui, "convert-to", &mut self.to, &currencies);
        let from = currencies
            .iter()
            .find(|r| r.id == self.from)
            .and_then(|r| r.div);
        let to = currencies
            .iter()
            .find(|r| r.id == self.to)
            .and_then(|r| r.div);
        match from
            .zip(to)
            .filter(|(a, b)| a.is_finite() && b.is_finite() && *b > 0.0)
        {
            Some((a, b)) => {
                ui.heading(format!(
                    "{} {}",
                    value(Some(self.amount.max(0.0) * a / b)),
                    currencies
                        .iter()
                        .find(|r| r.id == self.to)
                        .map_or(self.to.as_str(), |r| r.name.as_str())
                ));
            }
            None => {
                ui.label("Conversion unavailable for currencies without a current price.");
            }
        }
    }

    fn market(&mut self, ui: &mut egui::Ui, prices: &Prices) {
        let query = self.search.trim().to_lowercase();
        let missing: Vec<_> = self
            .favorites
            .iter()
            .filter(|f| !prices.rows().any(|r| r.kind == f.kind && r.id == f.id))
            .map(|f| MarketRow {
                kind: f.kind.clone(),
                id: f.id.clone(),
                name: f.name.clone(),
                div: None,
                change: None,
                series: Vec::new(),
                details_id: String::new(),
            })
            .collect();
        let mut rows: Vec<_> = prices
            .rows()
            .chain(missing.iter())
            .filter(|row| {
                if query.is_empty() {
                    if self.category == "Favorites" {
                        self.is_favorite(row)
                    } else {
                        row.kind == self.category && row.div.is_some()
                    }
                } else {
                    row.div.is_some()
                        && (row.name.to_lowercase().contains(&query)
                            || category_label(&row.kind).to_lowercase().contains(&query))
                }
            })
            .collect();
        rows.sort_by(|a, b| {
            let order = match self.sort {
                Sort::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                Sort::Divine | Sort::Exalted => compare_price(a.div, b.div),
                Sort::Change => compare_price(a.change, b.change),
            };
            let order = if self.descending {
                order.reverse()
            } else {
                order
            };
            order
                .then_with(|| a.name.cmp(&b.name))
                .then_with(|| a.kind.cmp(&b.kind))
        });
        ui.label(format!("{} items", rows.len()));
        egui::ScrollArea::vertical()
            .id_salt("economy-market")
            .max_height(360.0)
            .show(ui, |ui| {
                egui::Grid::new("economy-table")
                    .striped(true)
                    .min_col_width(65.0)
                    .show(ui, |ui| {
                        ui.label("Favorite");
                        for (key, label) in [
                            (Sort::Name, "Item"),
                            (Sort::Divine, "Divine"),
                            (Sort::Exalted, "Exalted"),
                            (Sort::Change, "7 days"),
                        ] {
                            let mark = if self.sort == key {
                                if self.descending { " ↓" } else { " ↑" }
                            } else {
                                ""
                            };
                            if ui.button(format!("{label}{mark}")).clicked() {
                                if self.sort == key {
                                    self.descending = !self.descending;
                                } else {
                                    self.sort = key;
                                    self.descending = key != Sort::Name;
                                }
                            }
                        }
                        ui.label("Trend");
                        ui.end_row();
                        for row in &rows {
                            if ui
                                .button(if self.is_favorite(row) { "★" } else { "☆" })
                                .on_hover_text("Toggle favorite")
                                .clicked()
                            {
                                self.toggle_favorite(row);
                            }
                            let selected = self
                                .selected
                                .as_ref()
                                .is_some_and(|(k, id)| k == &row.kind && id == &row.id);
                            if ui
                                .selectable_label(selected, &row.name)
                                .on_hover_text(category_label(&row.kind))
                                .clicked()
                            {
                                self.selected = Some((row.kind.clone(), row.id.clone()));
                            }
                            ui.label(value(row.div));
                            ui.label(value(
                                row.div.zip(prices.rate("exalted")).map(|(v, r)| v * r),
                            ));
                            ui.label(
                                row.change
                                    .map_or_else(|| "—".into(), |c| format!("{c:+.0}%")),
                            );
                            trend(ui, &row.series, egui::vec2(85.0, 24.0), row.change);
                            ui.end_row();
                        }
                    });
                if rows.is_empty() {
                    ui.label(if self.category == "Favorites" && query.is_empty() {
                        "No favorites yet. Star an item to save it here."
                    } else {
                        "No matching items."
                    });
                }
            });
        if let Some(row) = prices.rows().find(|r| {
            self.selected
                .as_ref()
                .is_some_and(|(k, id)| k == &r.kind && id == &r.id)
        }) {
            ui.separator();
            ui.heading(&row.name);
            ui.label(format!(
                "{} Divine · {}",
                value(row.div),
                category_label(&row.kind)
            ));
            if row.series.iter().filter(|v| v.is_finite()).count() >= 2 {
                trend(
                    ui,
                    &row.series,
                    egui::vec2(ui.available_width().min(600.0), 120.0),
                    row.change,
                );
                ui.small("Daily price history in Divine");
            } else {
                ui.label("Price history unavailable.");
            }
            if !row.details_id.is_empty() {
                ui.hyperlink_to("View on poe.ninja", detail_url(prices.league(), row));
            }
        }
    }

    fn is_favorite(&self, row: &MarketRow) -> bool {
        self.favorites
            .iter()
            .any(|f| f.kind == row.kind && f.id == row.id)
    }
    fn toggle_favorite(&mut self, row: &MarketRow) {
        if self.is_favorite(row) {
            self.favorites
                .retain(|f| f.kind != row.kind || f.id != row.id);
        } else {
            self.favorites.push(Favorite {
                kind: row.kind.clone(),
                id: row.id.clone(),
                name: row.name.clone(),
            });
        }
        self.favorite_error = self
            .save_favorites()
            .err()
            .map(|e| format!("Could not save favorites: {e}"));
    }
    fn save_favorites(&self) -> Result<(), String> {
        let path = favorite_path().ok_or("Configuration directory unavailable")?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let data = serde_json::to_vec(&self.favorites).map_err(|e| e.to_string())?;
        fs::write(path, data).map_err(|e| e.to_string())
    }
}

fn favorite_path() -> Option<PathBuf> {
    crate::platform_config_dir()
        .map(|dir| dir.join("rust-exile-guide").join("economy-favorites.json"))
}
fn category_label(id: &str) -> &str {
    KINDS
        .iter()
        .find(|(kind, _, _)| *kind == id)
        .map_or(id, |(_, label, _)| *label)
}
fn value(number: Option<f64>) -> String {
    number
        .filter(|v| v.is_finite())
        .map_or_else(|| "—".into(), format_value)
}
fn compare_price(a: Option<f64>, b: Option<f64>) -> Ordering {
    a.filter(|v| v.is_finite())
        .partial_cmp(&b.filter(|v| v.is_finite()))
        .unwrap_or(Ordering::Equal)
}
fn currency_choice(
    ui: &mut egui::Ui,
    salt: &str,
    selected: &mut String,
    currencies: &[&MarketRow],
) {
    let name = currencies
        .iter()
        .find(|r| r.id == *selected)
        .map_or(selected.as_str(), |r| r.name.as_str());
    egui::ComboBox::from_id_salt(salt)
        .selected_text(name)
        .show_ui(ui, |ui| {
            for row in currencies {
                ui.selectable_value(selected, row.id.clone(), &row.name);
            }
        });
}
fn trend(ui: &mut egui::Ui, series: &[f64], size: egui::Vec2, change: Option<f64>) {
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let values: Vec<_> = series.iter().copied().filter(|v| v.is_finite()).collect();
    if values.len() < 2 {
        return;
    }
    let low = values.iter().copied().fold(f64::INFINITY, f64::min);
    let high = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let span = (high - low).max(high.abs() * 0.02).max(f64::EPSILON);
    let points: Vec<_> = values
        .iter()
        .enumerate()
        .map(|(index, v)| {
            egui::pos2(
                rect.left() + index as f32 / (values.len() - 1) as f32 * rect.width(),
                rect.bottom() - (((v - low) / span) as f32 * 0.8 + 0.1) * rect.height(),
            )
        })
        .collect();
    let color = if change.unwrap_or(0.0) < 0.0 {
        Color32::from_rgb(224, 132, 112)
    } else {
        Color32::from_rgb(127, 191, 147)
    };
    ui.painter()
        .add(egui::Shape::line(points, Stroke::new(1.5_f32, color)));
}
fn detail_url(league: &str, row: &MarketRow) -> String {
    let league = league.to_lowercase();
    let hardcore = league.starts_with("hc ");
    let league: String = league
        .strip_prefix("hc ")
        .unwrap_or(&league)
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect();
    let slug = KINDS
        .iter()
        .find(|(id, _, _)| *id == row.kind)
        .map_or("currency", |(_, _, slug)| *slug);
    let detail: String = row
        .details_id
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                char::from(b).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect();
    format!(
        "https://poe.ninja/poe2/economy/{league}{}/{slug}/{detail}",
        if hardcore { "hc" } else { "" }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const CURRENCY: &[u8] = br#"{
        "core": {"primary":"divine","rates":{"exalted":500}},
        "items":[
            {"id":"divine","name":"Divine Orb"},
            {"id":"exalted","name":"Exalted Orb"},
            {"id":"mirror","name":"Mirror of Kalandra"}
        ],
        "lines":[
            {"id":"exalted","primaryValue":0.002},
            {"id":"mirror","primaryValue":7000}
        ]
    }"#;

    fn render(economy: &mut Economy, ctx: &egui::Context, loader: &mut PriceLoader) -> String {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1200.0, 900.0),
            )),
            ..Default::default()
        };
        ctx.run_ui(input, |ui| {
            egui::CentralPanel::default().show_inside(ui, |ui| {
                economy.ui(ui, loader, &mut String::new());
            });
        })
        .shapes
        .into_iter()
        .filter_map(|shape| match shape.shape {
            egui::Shape::Text(text) => Some(text.galley.job.text.clone()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
    }

    fn currency_loader(ctx: &egui::Context) -> PriceLoader {
        PriceLoader::with_fixture(
            ctx.clone(),
            &[("Currency", CURRENCY)],
            vec!["Currency".into()],
        )
    }

    #[test]
    fn renders_currency_market_and_converter() {
        let ctx = egui::Context::default();
        let mut loader = currency_loader(&ctx);
        let mut economy = Economy {
            category: "Currency".into(),
            ..Default::default()
        };
        let text = render(&mut economy, &ctx, &mut loader);
        assert!(
            text.contains("Mirror of Kalandra") && text.contains("Runes of Aldur"),
            "{text}"
        );

        economy.converter = true;
        let text = render(&mut economy, &ctx, &mut loader);
        assert!(
            text.contains("Currency converter") && text.contains("500 Exalted Orb"),
            "{text}"
        );
    }

    #[test]
    fn searches_across_categories_without_changing_the_selected_category() {
        let ctx = egui::Context::default();
        let essence = br#"{
            "core":{"primary":"divine","rates":{"exalted":500}},
            "items":[{"id":"essence-of-battle","name":"Essence of Battle"}],
            "lines":[{"id":"essence-of-battle","primaryValue":0.01}]
        }"#;
        let mut types: Vec<_> = KINDS
            .iter()
            .map(|(kind, _, _)| (*kind).to_owned())
            .collect();
        types.sort();
        let mut loader = PriceLoader::with_fixture(
            ctx.clone(),
            &[("Currency", CURRENCY), ("Essences", essence)],
            types,
        );
        let mut economy = Economy {
            category: "Currency".into(),
            search: "  BATTLE  ".into(),
            ..Default::default()
        };
        let text = render(&mut economy, &ctx, &mut loader);
        assert!(
            text.contains("Essence of Battle") && text.contains("1 items"),
            "{text}"
        );
        assert!(!text.contains("Mirror of Kalandra"), "{text}");
        assert_eq!(economy.category, "Currency");
    }

    #[test]
    fn favorites_keep_unpriced_items_and_hide_unstarred_items() {
        let ctx = egui::Context::default();
        let mut loader = currency_loader(&ctx);
        let mut economy = Economy {
            category: "Favorites".into(),
            favorites: vec![
                Favorite {
                    kind: "Currency".into(),
                    id: "divine".into(),
                    name: "Divine Orb".into(),
                },
                Favorite {
                    kind: "Currency".into(),
                    id: "unlisted".into(),
                    name: "Unlisted Orb".into(),
                },
            ],
            ..Default::default()
        };
        let text = render(&mut economy, &ctx, &mut loader);
        assert!(
            text.contains("2 items") && text.contains("Divine Orb"),
            "{text}"
        );
        assert!(text.contains("Unlisted Orb\n—\n—"), "{text}");
        assert!(!text.contains("Mirror of Kalandra"), "{text}");
    }
}

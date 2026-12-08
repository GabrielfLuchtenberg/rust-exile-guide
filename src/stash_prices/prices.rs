use std::{
    collections::HashMap,
    sync::{Arc, mpsc},
    thread,
    time::{Duration, Instant},
};

use eframe::egui;
use reqwest::blocking::Client;
use serde::{Deserialize, de::DeserializeOwned};

const NINJA: &str = "https://poe.ninja/poe2/api";
const FRESH_FOR: Duration = Duration::from_secs(31 * 60);
const RETRY_AFTER: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Default, PartialEq, Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Currency {
    #[default]
    Exalted,
    Chaos,
}

impl Currency {
    pub fn label(self) -> &'static str {
        match self {
            Self::Exalted => "ex",
            Self::Chaos => "c",
        }
    }

    fn id(self) -> &'static str {
        match self {
            Self::Exalted => "exalted",
            Self::Chaos => "chaos",
        }
    }
}

#[derive(Default)]
pub(super) struct Prices {
    values: HashMap<String, f64>,
    rates: HashMap<String, f64>,
}

impl Prices {
    pub fn value(&self, id: &str) -> Option<f64> {
        self.values
            .get(id)
            .copied()
            .filter(|value| value.is_finite() && *value > 0.0)
    }

    fn convert(&self, div: f64, core: Currency) -> Option<f64> {
        self.rates
            .get(core.id())
            .filter(|&&rate| rate.is_finite() && rate > 0.0)
            .map(|rate| div * rate)
            .filter(|value| value.is_finite())
    }

    pub fn passes_minimum(&self, div: f64, core: Currency, min: f64) -> bool {
        self.convert(div, core).unwrap_or(div) >= min
    }

    pub fn label(&self, div: f64, core: Currency) -> String {
        match self.convert(div, core) {
            Some(value) if div < 0.8 => format!("{} {}", format_value(value), core.label()),
            _ => format!("{} div", format_value(div)),
        }
    }

    pub fn demo<'a>(ids: impl Iterator<Item = &'a str>) -> Self {
        let values = ids
            .map(|id| {
                let hash = id.bytes().fold(0u32, |hash, byte| {
                    hash.wrapping_mul(31).wrapping_add(u32::from(byte))
                });
                let price =
                    ((f64::from(hash % 1000) / 1000.0).powi(4) * 3000.0).round() / 1000.0 + 0.001;
                (id.to_owned(), price)
            })
            .collect();
        Self {
            values,
            rates: [("exalted".into(), 400.0), ("chaos".into(), 30.0)].into(),
        }
    }
}

fn format_value(value: f64) -> String {
    let (value, suffix) = if value >= 10_000.0 {
        (value / 1000.0, "k")
    } else {
        (value, "")
    };
    let decimals = if value >= 100.0 {
        0
    } else if value >= 10.0 {
        1
    } else if value >= 0.01 {
        2
    } else {
        (1.0 - value.log10().floor()) as usize
    };
    let factor = 10_f64.powi(decimals as i32);
    let rounded = if factor.is_finite() && (value * factor).is_finite() {
        (value * factor).round() / factor
    } else {
        value
    };
    let formatted = format!("{rounded:.decimals$}");
    let number = if formatted.contains('.') {
        formatted.trim_end_matches('0').trim_end_matches('.')
    } else {
        &formatted
    };
    format!("{number}{suffix}")
}

#[derive(Clone, PartialEq)]
pub(super) struct Request {
    pub league: String,
    pub types: Vec<String>,
}

pub(super) enum Status {
    Loading,
    Ready(Prices),
    Offline,
}

pub(super) struct PriceLoader {
    send: mpsc::Sender<Request>,
    receive: mpsc::Receiver<(Request, Status)>,
    pending: bool,
    results: HashMap<Vec<String>, (Instant, Status)>,
    league: String,
}

impl PriceLoader {
    pub fn new(ctx: egui::Context) -> Self {
        let (send, requests) = mpsc::channel::<Request>();
        let (replies, receive) = mpsc::channel();
        thread::spawn(move || {
            let mut source = PriceSource::default();
            while let Ok(request) = requests.recv() {
                let prices = source.load(&request).map_or(Status::Offline, Status::Ready);
                if replies.send((request, prices)).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
        });
        Self {
            send,
            receive,
            pending: false,
            results: HashMap::new(),
            league: String::new(),
        }
    }

    pub fn prices(&mut self, league: &str, types: &[String]) -> &Status {
        if let Ok((request, status)) = self.receive.try_recv() {
            self.pending = false;
            if request.league == self.league {
                self.results.insert(request.types, (Instant::now(), status));
            }
        }
        if league != self.league {
            self.league = league.into();
            self.results.clear();
        }
        let cached = self.results.get(types);
        let expired = cached.is_none_or(|(at, status)| {
            at.elapsed()
                >= match status {
                    Status::Ready(_) => FRESH_FOR,
                    _ => RETRY_AFTER,
                }
        });
        if expired && !self.pending {
            self.pending = self
                .send
                .send(Request {
                    league: league.into(),
                    types: types.to_vec(),
                })
                .is_ok();
            if !self.pending {
                return &Status::Offline;
            }
        }
        cached.map_or(&Status::Loading, |(_, status)| status)
    }
}

#[derive(Default)]
struct PriceSource {
    client: Option<Client>,
    suggested: Option<(Instant, String)>,
    categories: HashMap<(String, String), (Instant, Arc<Overview>)>,
}

#[derive(Deserialize)]
struct IndexState {
    #[serde(rename = "economyLeagues")]
    economy_leagues: Vec<League>,
}

#[derive(Deserialize)]
struct League {
    name: String,
    indexed: bool,
    hardcore: bool,
}

#[derive(Deserialize)]
struct Overview {
    core: Core,
    items: Vec<Item>,
    lines: Vec<Line>,
}

#[derive(Deserialize)]
struct Core {
    primary: String,
    rates: HashMap<String, f64>,
}

#[derive(Deserialize)]
struct Item {
    id: String,
}

#[derive(Deserialize)]
struct Line {
    id: String,
    #[serde(rename = "primaryValue")]
    primary_value: f64,
}

impl PriceSource {
    fn client(&mut self) -> Option<&Client> {
        if self.client.is_none() {
            #[allow(deprecated)]
            let _ = rustls::crypto::ring::default_provider().install_default();
            self.client = Client::builder()
                .timeout(Duration::from_secs(8))
                .user_agent(concat!("rust-exile-guide/", env!("CARGO_PKG_VERSION")))
                .build()
                .ok();
        }
        self.client.as_ref()
    }

    fn league(&mut self) -> Option<String> {
        if let Some((at, league)) = &self.suggested
            && at.elapsed() < FRESH_FOR
        {
            return Some(league.clone());
        }
        let index: IndexState = read(self.client()?.get(format!("{NINJA}/data/index-state")))?;
        let name = index
            .economy_leagues
            .iter()
            .find(|league| league.indexed && !league.hardcore && league.name != "Standard")
            .or_else(|| {
                index
                    .economy_leagues
                    .iter()
                    .find(|league| league.indexed && league.name == "Standard")
            })?
            .name
            .clone();
        self.suggested = Some((Instant::now(), name.clone()));
        Some(name)
    }

    fn category(&mut self, league: &str, category: &str) -> Option<Arc<Overview>> {
        let key = (league.to_owned(), category.to_owned());
        let fresh = self
            .categories
            .get(&key)
            .filter(|(at, _)| at.elapsed() < FRESH_FOR);
        if let Some((_, overview)) = fresh {
            return Some(overview.clone());
        }
        let request = self
            .client()?
            .get(format!("{NINJA}/economy/exchange/current/overview"))
            .query(&[("league", league), ("type", category)]);
        if let Some(overview) = read::<Overview>(request).map(Arc::new) {
            self.categories
                .insert(key, (Instant::now(), overview.clone()));
            Some(overview)
        } else {
            self.categories
                .get(&key)
                .map(|(_, overview)| overview.clone())
        }
    }

    fn load(&mut self, request: &Request) -> Option<Prices> {
        let league = if request.league.is_empty() {
            self.league()?
        } else {
            request.league.clone()
        };
        self.categories.retain(|(name, _), _| name == &league);
        let mut prices = Prices::default();
        for category in &request.types {
            if let Some(overview) = self.category(&league, category) {
                prices.merge(&overview);
            }
        }
        (!prices.values.is_empty()).then_some(prices)
    }
}

impl Prices {
    fn merge(&mut self, overview: &Overview) {
        if overview.core.primary != "divine" {
            return;
        }
        if self.rates.is_empty() {
            self.rates.clone_from(&overview.core.rates);
        }
        for line in &overview.lines {
            if line.primary_value.is_finite() && line.primary_value > 0.0 {
                self.values
                    .entry(line.id.clone())
                    .or_insert(line.primary_value);
            }
        }
        if overview.items.iter().any(|item| item.id == "divine") {
            self.values.entry("divine".into()).or_insert(1.0);
        }
    }
}

fn read<T: DeserializeOwned>(request: reqwest::blocking::RequestBuilder) -> Option<T> {
    request.send().ok()?.error_for_status().ok()?.json().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uses_divine_threshold_and_keeps_tiny_prices_visible() {
        let prices = Prices {
            rates: [("exalted".into(), 400.0), ("chaos".into(), 30.0)].into(),
            ..Prices::default()
        };
        assert_eq!(prices.label(0.8, Currency::Exalted), "0.8 div");
        assert_eq!(prices.label(0.05, Currency::Chaos), "1.5 c");
        assert_eq!(prices.label(0.00001, Currency::Exalted), "0.004 ex");
        assert_eq!(prices.label(25_000.0, Currency::Chaos), "25k div");
        assert!(!prices.passes_minimum(0.001, Currency::Exalted, 1.0));
        assert!(prices.passes_minimum(0.01, Currency::Exalted, 1.0));
    }

    #[test]
    fn exchange_overviews_match_slot_ids_and_supply_the_primary_coin() {
        let overview = serde_json::from_str(
            r#"{
            "core": {"primary":"divine","rates":{"exalted":400}},
            "items":[{"id":"divine"},{"id":"transmute"},{"id":"unpriced"}],
            "lines":[{"id":"transmute","primaryValue":0.05}]
        }"#,
        )
        .unwrap();
        let mut prices = Prices::default();
        prices.merge(&overview);
        assert_eq!(prices.value("divine"), Some(1.0));
        assert_eq!(prices.value("unpriced"), None);
        assert_eq!(
            prices.label(prices.value("transmute").unwrap(), Currency::Exalted),
            "20 ex"
        );
    }
}

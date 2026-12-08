use std::{
    collections::HashMap,
    sync::mpsc,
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
pub(crate) enum Currency {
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
pub(crate) struct Prices {
    values: HashMap<String, f64>,
    rows: Vec<MarketRow>,
    league: String,
    leagues: Vec<String>,
    rates: HashMap<String, f64>,
}

pub(crate) struct MarketRow {
    pub kind: String,
    pub id: String,
    pub name: String,
    pub div: Option<f64>,
    pub change: Option<f64>,
    pub series: Vec<f64>,
    pub details_id: String,
}

impl Prices {
    pub fn rows(&self) -> impl Iterator<Item = &MarketRow> {
        self.rows.iter()
    }

    pub fn league(&self) -> &str {
        &self.league
    }

    pub fn leagues(&self) -> &[String] {
        &self.leagues
    }

    pub fn rate(&self, id: &str) -> Option<f64> {
        self.rates
            .get(id)
            .copied()
            .filter(|rate| *rate > 0.0 && rate.is_finite())
    }

    pub fn value(&self, id: &str) -> Option<f64> {
        self.values
            .get(id)
            .copied()
            .filter(|value| value.is_finite() && *value > 0.0)
    }

    fn convert(&self, div: f64, core: Currency) -> Option<f64> {
        self.rate(core.id())
            .map(|rate| div * rate)
            .filter(|value| value.is_finite())
    }

    pub fn passes_minimum(&self, div: f64, core: Currency, min: f64) -> bool {
        self.convert(div, core).unwrap_or(div) >= min
    }

    pub fn label(&self, div: f64, core: Currency) -> String {
        match self.convert(div, core) {
            Some(value) if div < 0.8 => format!("{} {}", format_stash_value(value), core.label()),
            _ => format!("{} div", format_stash_value(div)),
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
            ..Self::default()
        }
    }
}

fn format_stash_value(value: f64) -> String {
    if value >= 10_000.0 {
        format!("{}k", format_value(value / 1000.0))
    } else {
        format_value(value)
    }
}

pub(crate) fn format_value(value: f64) -> String {
    let decimals = if value >= 100.0 {
        0
    } else if value >= 10.0 {
        1
    } else if value <= 0.0 || value >= 0.01 {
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
    number.to_owned()
}

struct Request {
    league: String,
    types: Vec<String>,
    refresh: bool,
}

pub(crate) enum Status {
    Loading,
    Ready(Prices),
    Offline,
}

pub(crate) struct PriceLoader {
    send: mpsc::Sender<Request>,
    receive: mpsc::Receiver<(Request, Status)>,
    pending: bool,
    refresh: Option<(String, Vec<String>)>,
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
            refresh: None,
            results: HashMap::new(),
            league: String::new(),
        }
    }

    pub fn refresh(&mut self, league: &str, types: &[String]) {
        self.refresh = Some((league.into(), types.to_vec()));
    }

    pub fn prices(&mut self, league: &str, types: &[String]) -> &Status {
        if let Ok((request, status)) = self.receive.try_recv() {
            self.pending = false;
            if request.league == self.league {
                if request.refresh {
                    self.results.retain(|types, _| {
                        types == &request.types
                            || !types.iter().any(|kind| request.types.contains(kind))
                    });
                }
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
        let force = self
            .refresh
            .as_ref()
            .is_some_and(|(wanted_league, wanted_types)| {
                wanted_league == league && wanted_types == types
            });
        if (expired || force) && !self.pending {
            if force {
                self.refresh = None;
            }
            self.pending = self
                .send
                .send(Request {
                    league: league.into(),
                    types: types.to_vec(),
                    refresh: force,
                })
                .is_ok();
            if !self.pending {
                return &Status::Offline;
            }
        }
        cached.map_or(&Status::Loading, |(_, status)| status)
    }
}

struct PriceSource {
    endpoint: String,
    client: Option<Client>,
    league_index: Option<(Instant, IndexState)>,
    categories: HashMap<(String, String), (Instant, Overview)>,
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
#[serde(rename_all = "camelCase")]
struct Item {
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    details_id: String,
}

#[derive(Deserialize)]
struct Line {
    id: String,
    #[serde(rename = "primaryValue")]
    primary_value: f64,
    sparkline: Option<Sparkline>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sparkline {
    total_change: Option<f64>,
    #[serde(default)]
    data: Vec<Option<f64>>,
}

impl Default for PriceSource {
    fn default() -> Self {
        Self {
            endpoint: NINJA.into(),
            client: None,
            league_index: None,
            categories: HashMap::new(),
        }
    }
}

impl PriceSource {
    fn client(&mut self) -> Option<&Client> {
        if self.client.is_none() {
            self.client = client_builder()
                .timeout(Duration::from_secs(8))
                .user_agent(concat!("rust-exile-guide/", env!("CARGO_PKG_VERSION")))
                .build()
                .ok();
        }
        self.client.as_ref()
    }

    fn league_index(&mut self, refresh: bool) -> Option<&IndexState> {
        let expired = self
            .league_index
            .as_ref()
            .is_none_or(|(at, _)| at.elapsed() >= FRESH_FOR);
        let url = format!("{}/data/index-state", self.endpoint);
        if (refresh || expired)
            && let Some(index) = self.client().and_then(|client| read(client.get(url)))
        {
            self.league_index = Some((Instant::now(), index));
        }
        self.league_index.as_ref().map(|(_, index)| index)
    }

    fn load(&mut self, request: &Request) -> Option<Prices> {
        let index = self.league_index(request.refresh);
        let league = if request.league.is_empty() {
            index?
                .economy_leagues
                .iter()
                .find(|league| league.indexed && !league.hardcore && league.name != "Standard")
                .or_else(|| {
                    index?
                        .economy_leagues
                        .iter()
                        .find(|league| league.indexed && league.name == "Standard")
                })
                .map(|league| league.name.clone())
                .unwrap_or_else(|| "Standard".into())
        } else {
            request.league.clone()
        };
        let leagues = index
            .into_iter()
            .flat_map(|index| &index.economy_leagues)
            .filter(|league| league.indexed)
            .map(|league| league.name.clone())
            .collect();
        self.categories.retain(|(name, _), _| name == &league);
        let client = self.client()?.clone();
        let url = format!("{}/economy/exchange/current/overview", self.endpoint);
        let fetched = thread::scope(|scope| {
            request
                .types
                .iter()
                .filter_map(|kind| {
                    let key = (league.clone(), kind.clone());
                    let fresh = self
                        .categories
                        .get(&key)
                        .is_some_and(|(at, _)| at.elapsed() < FRESH_FOR);
                    if fresh && !request.refresh {
                        return None;
                    }
                    let call = client
                        .get(&url)
                        .query(&[("league", league.as_str()), ("type", kind.as_str())]);
                    Some((key, scope.spawn(move || read::<Overview>(call))))
                })
                .collect::<Vec<_>>()
                .into_iter()
                .filter_map(|(key, reply)| Some((key, reply.join().ok()??)))
                .collect::<Vec<_>>()
        });
        for (key, overview) in fetched {
            self.categories.insert(key, (Instant::now(), overview));
        }

        let mut prices = Prices {
            league: league.clone(),
            leagues,
            ..Prices::default()
        };
        for kind in &request.types {
            if let Some((_, overview)) = self.categories.get(&(league.clone(), kind.clone())) {
                prices.merge(kind, overview);
            }
        }
        (!prices.rows.is_empty()).then_some(prices)
    }
}

impl Prices {
    fn merge(&mut self, kind: &str, overview: &Overview) {
        if overview.core.primary != "divine" {
            return;
        }
        if self.rates.is_empty() {
            self.rates.clone_from(&overview.core.rates);
        }
        let lines: HashMap<_, _> = overview
            .lines
            .iter()
            .map(|line| (line.id.as_str(), line))
            .collect();
        for item in &overview.items {
            self.append_row(
                kind,
                &item.id,
                Some(item),
                lines.get(item.id.as_str()).copied(),
            );
        }
        let items: std::collections::HashSet<_> =
            overview.items.iter().map(|item| item.id.as_str()).collect();
        for line in &overview.lines {
            if !items.contains(line.id.as_str()) {
                self.append_row(kind, &line.id, None, Some(line));
            }
        }
    }

    fn append_row(&mut self, kind: &str, id: &str, item: Option<&Item>, line: Option<&Line>) {
        let div = line
            .map(|line| line.primary_value)
            .filter(|value| value.is_finite() && *value > 0.0)
            .or_else(|| (id == "divine").then_some(1.0));
        let sparkline = line.and_then(|line| line.sparkline.as_ref());
        let change = sparkline
            .and_then(|spark| spark.total_change)
            .filter(|value| value.is_finite());
        let series = match (div, change, sparkline) {
            (Some(div), Some(change), Some(spark)) if change > -100.0 => {
                let base = div / (1.0 + change / 100.0);
                spark
                    .data
                    .iter()
                    .flatten()
                    .map(|point| base * (1.0 + point / 100.0))
                    .filter(|value| value.is_finite())
                    .collect()
            }
            _ => Vec::new(),
        };
        if let Some(div) = div {
            self.values.entry(id.into()).or_insert(div);
        }
        self.rows.push(MarketRow {
            kind: kind.into(),
            id: id.into(),
            name: item
                .map(|item| item.name.as_str())
                .filter(|name| !name.is_empty())
                .unwrap_or(id)
                .into(),
            div,
            change,
            series,
            details_id: item.map(|item| item.details_id.clone()).unwrap_or_default(),
        });
    }
}

fn client_builder() -> reqwest::blocking::ClientBuilder {
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    Client::builder()
}

fn read<T: DeserializeOwned>(request: reqwest::blocking::RequestBuilder) -> Option<T> {
    request.send().ok()?.error_for_status().ok()?.json().ok()
}

#[cfg(test)]
impl PriceLoader {
    pub(crate) fn with_fixture(
        ctx: egui::Context,
        categories: &[(&str, &[u8])],
        requested: Vec<String>,
    ) -> Self {
        let mut loader = Self::new(ctx);
        let mut prices = Prices {
            league: "Runes of Aldur".into(),
            ..Prices::default()
        };
        for (kind, json) in categories {
            let overview = serde_json::from_slice(json).unwrap();
            prices.merge(kind, &overview);
        }
        loader
            .results
            .insert(requested, (Instant::now(), Status::Ready(prices)));
        loader
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refresh_failure_preserves_cached_prices_and_recovery_replaces_them() {
        use std::io::{BufRead, BufReader, Write};
        use std::net::TcpListener;

        const INDEX: &str =
            r#"{"economyLeagues":[{"name":"Test League","indexed":true,"hardcore":false}]}"#;
        const OVERVIEW: &str = r#"{"core":{"primary":"divine","rates":{}},"items":[],"lines":[{"id":"exalted","primaryValue":0.01}]}"#;
        const INDEX_PATH: &str = "/data/index-state";
        const OVERVIEW_PATH: &str =
            "/economy/exchange/current/overview?league=Test+League&type=Currency";

        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let endpoint = format!("http://{}", listener.local_addr().unwrap());
        let server = thread::spawn(move || {
            let updated = OVERVIEW.replace("0.01", "0.02");
            let deadline = Instant::now() + Duration::from_secs(5);
            for (path, status, body) in [
                (INDEX_PATH, "200 OK", INDEX),
                (OVERVIEW_PATH, "200 OK", OVERVIEW),
                (INDEX_PATH, "503 Service Unavailable", ""),
                (OVERVIEW_PATH, "503 Service Unavailable", ""),
                (INDEX_PATH, "200 OK", INDEX),
                (OVERVIEW_PATH, "200 OK", &updated),
            ] {
                let mut socket = loop {
                    match listener.accept() {
                        Ok((socket, _)) => break socket,
                        Err(error)
                            if error.kind() == std::io::ErrorKind::WouldBlock
                                && Instant::now() < deadline =>
                        {
                            thread::sleep(Duration::from_millis(2));
                        }
                        Err(error) => panic!("waiting for {path}: {error}"),
                    }
                };
                socket
                    .set_read_timeout(Some(Duration::from_secs(2)))
                    .unwrap();
                socket.set_nonblocking(false).unwrap();
                let mut request_line = String::new();
                let mut request = BufReader::new(&socket);
                request.read_line(&mut request_line).unwrap();
                let mut header = String::new();
                while request.read_line(&mut header).unwrap() != 0 && header != "\r\n" {
                    header.clear();
                }
                assert_eq!(request_line.trim_end(), format!("GET {path} HTTP/1.1"));
                write!(socket, "HTTP/1.1 {status}\r\nContent-Length: {}\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
            }
        });

        let mut source = PriceSource {
            endpoint,
            client: Some(
                client_builder()
                    .no_proxy()
                    .timeout(Duration::from_secs(2))
                    .build()
                    .unwrap(),
            ),
            ..PriceSource::default()
        };
        let mut request = Request {
            league: String::new(),
            types: vec!["Currency".into()],
            refresh: false,
        };
        let first = source.load(&request).unwrap();
        assert_eq!(first.league(), "Test League");
        assert_eq!(first.value("exalted"), Some(0.01));
        assert_eq!(source.load(&request).unwrap().value("exalted"), Some(0.01));

        request.refresh = true;
        assert_eq!(source.load(&request).unwrap().value("exalted"), Some(0.01));
        assert_eq!(source.load(&request).unwrap().value("exalted"), Some(0.02));
        server.join().unwrap();
    }

    #[test]
    fn league_switch_discards_in_flight_prices() {
        let (send, requests) = mpsc::channel();
        let (replies, receive) = mpsc::channel();
        let mut loader = PriceLoader {
            send,
            receive,
            pending: false,
            refresh: None,
            results: HashMap::new(),
            league: String::new(),
        };
        let types = vec!["Currency".into()];
        assert!(matches!(
            loader.prices("Old League", &types),
            Status::Loading
        ));
        let old = requests.try_recv().unwrap();
        assert!(matches!(
            loader.prices("New League", &types),
            Status::Loading
        ));
        replies
            .send((
                old,
                Status::Ready(Prices {
                    league: "Old League".into(),
                    ..Prices::default()
                }),
            ))
            .unwrap();
        assert!(matches!(
            loader.prices("New League", &types),
            Status::Loading
        ));
        let new = requests.try_recv().unwrap();
        assert_eq!(new.league, "New League");
        replies
            .send((
                new,
                Status::Ready(Prices {
                    league: "New League".into(),
                    ..Prices::default()
                }),
            ))
            .unwrap();
        assert!(
            matches!(loader.prices("New League", &types), Status::Ready(prices) if prices.league() == "New League")
        );
    }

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
            "lines":[{"id":"transmute","primaryValue":0.05,"sparkline":{"totalChange":25,"data":[0,25]}}]
        }"#,
        )
        .unwrap();
        let mut prices = Prices::default();
        prices.merge("Currency", &overview);
        assert_eq!(prices.value("divine"), Some(1.0));
        assert_eq!(prices.value("unpriced"), None);
        let row = prices.rows().find(|row| row.id == "transmute").unwrap();
        assert_eq!(row.change, Some(25.0));
        assert_eq!(row.series, [0.04, 0.05]);
        assert_eq!(
            prices.label(prices.value("transmute").unwrap(), Currency::Exalted),
            "20 ex"
        );
    }
}

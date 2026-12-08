use std::{
    env,
    error::Error,
    fs,
    path::{Path, PathBuf},
};

use eframe::egui;
use rust_exile_guide::item_lang::{ItemLanguage, NameLists, TradeData};

mod economy;
mod inspector;
mod prices;
mod stash_prices;

const SAMPLE: &str = include_str!("../assets/sample-item.txt");
const NAMES: &str = include_str!("../assets/names-pt.json");

fn main() -> Result<(), Box<dyn Error>> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1100.0, 760.0])
            .with_min_inner_size([480.0, 500.0]),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "Item Inspector · Rust Exile Guide",
        options,
        Box::new(|cc| Ok(Box::new(inspector::Inspector::new(cc)))),
    )?;
    Ok(())
}

fn load_language() -> (ItemLanguage, Option<String>) {
    let names: NameLists =
        serde_json::from_str(NAMES).expect("the bundled Portuguese name lists are valid");
    match read_trade_cache() {
        Ok((en, pt)) => (ItemLanguage::new(&names, &en, &pt), None),
        Err(status) => (
            ItemLanguage::new(&names, &TradeData::default(), &TradeData::default()),
            Some(status),
        ),
    }
}

fn read_trade_cache() -> Result<(TradeData, TradeData), String> {
    let dir = trade_cache_dir().ok_or_else(|| {
        "Trade data is unavailable. Some Portuguese modifiers will stay in Portuguese.".to_owned()
    })?;
    let read = |lang| read_trade_data(&dir.join(format!("trade-data-{lang}.json")));
    match (read("en"), read("pt")) {
        (Ok(en), Ok(pt)) => Ok((en, pt)),
        (Err(error), _) | (_, Err(error)) => Err(format!(
            "Some Portuguese modifiers will stay in Portuguese. {error}"
        )),
    }
}

fn read_trade_data(path: &Path) -> Result<TradeData, String> {
    let file = fs::File::open(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let data: TradeData = serde_json::from_reader(std::io::BufReader::new(file))
        .map_err(|error| format!("{}: {error}", path.display()))?;
    if !data.stats.iter().any(|group| !group.entries.is_empty()) {
        return Err(format!("{} contains no trade stats.", path.display()));
    }
    Ok(data)
}

fn trade_cache_dir() -> Option<PathBuf> {
    if let Some(dir) = env::var_os("RUST_EXILE_TRADE_DATA_DIR").filter(|dir| !dir.is_empty()) {
        return Some(dir.into());
    }
    if let Some(dir) = env::var_os("GDE_USER_DATA").filter(|dir| !dir.is_empty()) {
        return Some(PathBuf::from(dir).join("price-data"));
    }

    let config = platform_config_dir()?;
    let candidates =
        ["Guia do Exilado", "guia-do-exilado"].map(|app| config.join(app).join("price-data"));
    candidates
        .iter()
        .find(|dir| {
            dir.join("trade-data-en.json").is_file() && dir.join("trade-data-pt.json").is_file()
        })
        .or_else(|| candidates.iter().find(|dir| dir.is_dir()))
        .or_else(|| candidates.first())
        .cloned()
}

#[cfg(target_os = "macos")]
fn platform_config_dir() -> Option<PathBuf> {
    env::var_os("HOME").map(|home| PathBuf::from(home).join("Library/Application Support"))
}

#[cfg(target_os = "windows")]
fn platform_config_dir() -> Option<PathBuf> {
    env::var_os("APPDATA").map(PathBuf::from)
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn platform_config_dir() -> Option<PathBuf> {
    env::var_os("XDG_CONFIG_HOME")
        .filter(|dir| Path::new(dir).is_absolute())
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
}

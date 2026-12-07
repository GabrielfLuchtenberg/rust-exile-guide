use crate::js_trim;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ModKind {
    Prefix,
    Suffix,
    Implicit,
    Unique,
    Rune,
    Enchant,
    Desecrated,
    Explicit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ModOrigin {
    Crafted,
    Desecrated,
    Fractured,
    Essence,
    Corrupted,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum ModPart {
    Text {
        text: String,
    },
    Range {
        value: f64,
        min: f64,
        max: f64,
        shown: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemMod {
    pub kind: ModKind,
    // A recognized advanced header can explicitly have no origin.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin: Option<Option<ModOrigin>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tier: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<String>,
    pub lines: Vec<Vec<ModPart>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_lines: Option<Vec<Vec<ModPart>>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub incr: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub roll: Option<f64>,
}

impl ItemMod {
    fn new(kind: ModKind) -> Self {
        Self {
            kind,
            origin: None,
            name: None,
            tier: None,
            tags: None,
            lines: Vec::new(),
            base_lines: None,
            incr: None,
            roll: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Property {
    pub label: String,
    pub value: String,
}

#[derive(Debug, Default, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedItem {
    pub item_class: String,
    pub rarity: String,
    pub name: String,
    pub base: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_level: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quality: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level_req: Option<f64>,
    pub attrs: Vec<Property>,
    pub properties: Vec<Property>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sockets: Option<String>,
    pub mods: Vec<ItemMod>,
    pub corrupted: bool,
    pub twice_corrupted: bool,
    pub sanctified: bool,
    pub unidentified: bool,
    pub mirrored: bool,
    pub foil: bool,
    pub advanced: bool,
    pub prefixes: usize,
    pub suffixes: usize,
    pub max_affixes: usize,
}

fn number(text: &str) -> f64 {
    text.parse().unwrap_or(f64::NAN)
}

fn parse_integer(text: &str) -> f64 {
    pattern!(r"^[+-]?[0-9]+")
        .find(js_trim(text))
        .map_or(f64::NAN, |digits| number(digits.as_str()))
}

fn parse_line(line: &str) -> (Vec<ModPart>, Vec<f64>) {
    let mut parts = Vec::new();
    let mut rolls = Vec::new();
    let mut last = 0;
    let range = pattern!(
        r"([+-]?[0-9]+(?:\.[0-9]+)?)\((-?[0-9]+(?:\.[0-9]+)?)[-–](-?[0-9]+(?:\.[0-9]+)?)\)"
    );
    for capture in range.captures_iter(line) {
        let whole = capture.get_match();
        if whole.start() > last {
            parts.push(ModPart::Text {
                text: line[last..whole.start()].into(),
            });
        }
        let shown = &capture[1];
        let value = number(shown);
        let min = number(&capture[2]);
        let max = number(&capture[3]);
        parts.push(ModPart::Range {
            value,
            min,
            max,
            shown: shown.into(),
        });
        if max != min {
            rolls.push(((value.abs() - min.abs()) / (max.abs() - min.abs())).clamp(0.0, 1.0));
        }
        last = whole.end();
    }
    if last < line.len() {
        parts.push(ModPart::Text {
            text: line[last..].into(),
        });
    }
    (parts, rolls)
}

pub fn scale_parts(parts: &mut [ModPart], percent: f64) {
    let scale = |value: f64, shown: &str| {
        let decimal_places = pattern!(r"\.([0-9]+)")
            .captures(shown)
            .map_or(0, |c| c[1].len());
        let factor = 10_f64.powi(i32::try_from(decimal_places).unwrap_or(i32::MAX));
        let scaled = value * (1.0 + percent / 100.0) * factor;
        if !scaled.is_finite() {
            return scaled / factor;
        }
        let floor = scaled.floor();
        let rounded = if scaled - floor >= 0.5 {
            floor + 1.0
        } else {
            floor
        };
        rounded / factor
    };
    let has_ranges = parts
        .iter()
        .any(|part| matches!(part, ModPart::Range { .. }));
    for part in parts {
        match part {
            ModPart::Text { text } if !has_ranges => {
                *text = pattern!(r"[0-9]+(?:\.[0-9]+)?")
                    .replace_all(text, |captures: &regex::Captures<'_>| {
                        let digits = &captures[0];
                        format_number(scale(number(digits), digits))
                    })
                    .into_owned();
            }
            ModPart::Range {
                value,
                min,
                max,
                shown,
            } => {
                *value = scale(*value, shown);
                *min = scale(*min, shown);
                *max = scale(*max, shown);
                let sign = if shown.starts_with('+') && *value >= 0.0 {
                    "+"
                } else {
                    ""
                };
                *shown = format!("{sign}{}", format_number(*value));
            }
            ModPart::Text { .. } => {}
        }
    }
}

fn format_number(value: f64) -> String {
    match value {
        0.0 => "0".into(),
        f64::INFINITY => "Infinity".into(),
        f64::NEG_INFINITY => "-Infinity".into(),
        value if value.abs() >= 1e21 => format!("{value:e}").replace('e', "e+"),
        value if value.abs() < 1e-6 => format!("{value:e}"),
        value => value.to_string(),
    }
}

fn advanced_header(line: &str) -> Option<ItemMod> {
    if let Some(header) =
        pattern!(r"(?i)^\{\s*(Corruption Enhancement|Enhancement)\s*(?:—\s*(.+?))?\s*\}$")
            .captures(line)
    {
        let mut modifier = ItemMod::new(ModKind::Enchant);
        if header[1].eq_ignore_ascii_case("Corruption Enhancement") {
            modifier.origin = Some(Some(ModOrigin::Corrupted));
        }
        modifier.tags = header.get(2).map(|tag| tag.as_str().into());
        return Some(modifier);
    }
    let Some(header) = pattern!(r#"(?i)^\{\s*([A-Za-z ]*?)\s*Modifier(?:\s+"([^"]+)")?(?:\s*\((?:Tier|Rank):\s*([0-9]+)\))?(?:\s*—\s*(.+?))?\s*\}$"#).captures(line) else {
        return (line.starts_with('{') && line.ends_with('}'))
            .then(|| ItemMod::new(ModKind::Explicit));
    };
    let words = header[1].to_ascii_lowercase();
    let origin = [
        ("crafted", ModOrigin::Crafted),
        ("master", ModOrigin::Crafted),
        ("desecrated", ModOrigin::Desecrated),
        ("fractured", ModOrigin::Fractured),
        ("essence", ModOrigin::Essence),
        ("corrupted", ModOrigin::Corrupted),
    ]
    .into_iter()
    .find_map(|(key, origin)| words.contains(key).then_some(origin));
    let default_kind = if origin == Some(ModOrigin::Desecrated) {
        ModKind::Desecrated
    } else {
        ModKind::Explicit
    };
    let kind = [
        ("prefix", ModKind::Prefix),
        ("suffix", ModKind::Suffix),
        ("implicit", ModKind::Implicit),
        ("unique", ModKind::Unique),
        ("rune", ModKind::Rune),
        ("enchant", ModKind::Enchant),
    ]
    .into_iter()
    .find_map(|(key, kind)| words.contains(key).then_some(kind))
    .unwrap_or(default_kind);
    let mut modifier = ItemMod::new(kind);
    modifier.origin = Some(origin);
    modifier.name = header.get(2).map(|name| name.as_str().into());
    modifier.tier = header.get(3).map(|tier| number(tier.as_str()));
    modifier.tags = header.get(4).map(|tags| tags.as_str().into());
    Some(modifier)
}

fn clean_modifier(line: &str) -> (String, Option<ModKind>) {
    let cleaned = pattern!(r"\s*\([^0-9()\s]+-[^0-9()\s]+\)").replace(line, "");
    let suffix = pattern!(r"(?i)\s\((implicit|rune|enchant|desecrated|crafted|fractured)\)$");
    if let Some(c) = suffix.captures(&cleaned) {
        let kind = match c[1].to_ascii_lowercase().as_str() {
            "implicit" => ModKind::Implicit,
            "rune" => ModKind::Rune,
            "enchant" => ModKind::Enchant,
            "desecrated" => ModKind::Desecrated,
            _ => ModKind::Explicit,
        };
        return (cleaned[..c.get_match().start()].into(), Some(kind));
    }
    (cleaned.into_owned(), None)
}

fn parse_advanced(section: &[&str], mods: &mut Vec<ItemMod>) {
    let mut current = None;
    for line in section {
        if let Some(header) = advanced_header(line) {
            if let Some(previous) = current.replace(header) {
                mods.push(previous);
            }
            continue;
        }
        if line.starts_with('(') && line.ends_with(')') {
            continue;
        }
        let modifier = current.get_or_insert_with(|| ItemMod::new(ModKind::Explicit));
        let cleaned = pattern!(r"\s+—\s+Unscalable Value$").replace(line, "");
        let (text, _) = clean_modifier(&cleaned);
        let (mut parts, rolls) = parse_line(&text);
        if let Some(increase) = pattern!(r"(?i)([0-9]+(?:\.[0-9]+)?)%\s*Increased")
            .captures(modifier.tags.as_deref().unwrap_or_default())
        {
            let percent = number(&increase[1]);
            modifier
                .base_lines
                .get_or_insert_with(Vec::new)
                .push(parts.clone());
            modifier.incr = Some(percent);
            scale_parts(&mut parts, percent);
        }
        if !rolls.is_empty() {
            let previous_lines = modifier.lines.len() as f64;
            let mean = rolls.iter().sum::<f64>() / rolls.len() as f64;
            modifier.roll = Some(
                (modifier.roll.unwrap_or_default() * previous_lines + mean)
                    / (previous_lines + 1.0),
            );
        }
        modifier.lines.push(parts);
    }
    mods.extend(current);
}

fn parse_requirements(section: &[&str], item: &mut ParsedItem) {
    if let Some(inline) = section[0].strip_prefix("Requires: ") {
        for part in inline.split(',') {
            if let Some(level) = pattern!(r"Level ([0-9]+)").captures(part) {
                item.level_req = Some(number(&level[1]));
            } else if let Some(attr) = pattern!(r"([0-9]+)\s+(Str|Dex|Int)").captures(part) {
                item.attrs.push(Property {
                    label: attr[2].into(),
                    value: attr[1].into(),
                });
            }
        }
        return;
    }
    for line in &section[1..] {
        if let Some(req) =
            pattern!(r"^(Level|Str|Dex|Int|Strength|Dexterity|Intelligence): ([0-9]+)")
                .captures(line)
        {
            if &req[1] == "Level" {
                item.level_req = Some(number(&req[2]));
            } else {
                item.attrs.push(Property {
                    label: req[1][..3].into(),
                    value: req[2].into(),
                });
            }
        }
    }
}

pub fn parse_item(raw: &str) -> Option<ParsedItem> {
    let cleaned = raw.replace('\r', "");
    let text = js_trim(&cleaned);
    if !text
        .split(['\n', '\u{2028}', '\u{2029}'])
        .any(|line| line.starts_with("Item Class: "))
    {
        return None;
    }
    let lines: Vec<_> = text.split('\n').map(js_trim).collect();
    let mut sections = lines
        .split(|&line| line == "--------")
        .filter(|section| !section.is_empty());
    let head = sections.next().unwrap_or_default();
    let get = |label| {
        head.iter()
            .find_map(|line| line.strip_prefix(label))
            .unwrap_or_default()
    };
    let mut names = head
        .iter()
        .filter(|line| !line.starts_with("Item Class: ") && !line.starts_with("Rarity: "));
    let mut item = ParsedItem {
        item_class: get("Item Class: ").into(),
        rarity: get("Rarity: ").into(),
        name: names.next().copied().unwrap_or_default().into(),
        base: names.next().copied().unwrap_or_default().into(),
        ..ParsedItem::default()
    };

    let mut after_item_level = false;
    for section in sections {
        let first = section[0];
        if section.len() == 1 {
            match first {
                "Corrupted" => item.corrupted = true,
                "Twice Corrupted" => {
                    item.corrupted = true;
                    item.twice_corrupted = true;
                }
                "Unidentified" => item.unidentified = true,
                "Mirrored" => item.mirrored = true,
                "Sanctified" => item.sanctified = true,
                "Foil Unique" => item.foil = true,
                _ => {}
            }
        }
        if let Some(level) = first.strip_prefix("Item Level: ") {
            item.item_level = Some(parse_integer(level));
            after_item_level = true;
        } else if first == "Requirements:"
            || first.starts_with("Requires ")
            || first.starts_with("Requires: ")
        {
            parse_requirements(section, &mut item);
        } else if let Some(sockets) = first.strip_prefix("Sockets: ") {
            item.sockets = Some(js_trim(sockets).into());
        } else if first.starts_with("Note: ") {
            continue;
        } else if section.iter().any(|line| line.starts_with('{')) {
            item.advanced = true;
            parse_advanced(section, &mut item.mods);
        } else if !after_item_level {
            for line in section {
                if let Some(prop) = pattern!(r"^([^:]+):\s*(.+)$").captures(line) {
                    let value = pattern!(r"\s*\((augmented|unmet)\)").replace_all(&prop[2], "");
                    if &prop[1] == "Quality" {
                        item.quality = Some(number(&pattern!(r"[^0-9]").replace_all(&value, "")));
                    } else {
                        item.properties.push(Property {
                            label: prop[1].into(),
                            value: value.into_owned(),
                        });
                    }
                }
            }
        } else if section
            .iter()
            .all(|line| pattern!(r"[0-9]|\((?:implicit|rune|enchant)\)").is_match(line))
        {
            for line in section {
                let (text, kind) = clean_modifier(line);
                let default_kind = if item.rarity == "Unique" {
                    ModKind::Unique
                } else {
                    ModKind::Explicit
                };
                let mut modifier = ItemMod::new(kind.unwrap_or(default_kind));
                modifier.lines.push(parse_line(&text).0);
                item.mods.push(modifier);
            }
        }
    }

    for modifier in &item.mods {
        match modifier.kind {
            ModKind::Prefix => item.prefixes += 1,
            ModKind::Suffix => item.suffixes += 1,
            _ => {}
        }
    }
    item.max_affixes = match item.rarity.as_str() {
        "Rare" => 3,
        "Magic" => 1,
        _ => 0,
    };
    if item.base.is_empty() {
        if item.rarity == "Normal" || item.unidentified {
            item.base = js_trim(
                pattern!(r"^(Superior|Exceptional) ")
                    .replace(&item.name, "")
                    .as_ref(),
            )
            .into();
        } else if item.rarity == "Magic" {
            let mut base = item.name.as_str();
            for modifier in &item.mods {
                if let Some(name) = &modifier.name {
                    base = match modifier.kind {
                        ModKind::Prefix => base
                            .strip_prefix(name)
                            .and_then(|rest| rest.strip_prefix(' '))
                            .unwrap_or(base),
                        ModKind::Suffix => base
                            .strip_suffix(name)
                            .and_then(|rest| rest.strip_suffix(' '))
                            .unwrap_or(base),
                        _ => base,
                    };
                }
            }
            item.base = js_trim(base).into();
        }
    }
    Some(item)
}

pub fn modifiers_page(item: &ParsedItem) -> String {
    let class = js_trim(&item.item_class);
    let base = if item.base.is_empty() {
        &item.name
    } else {
        &item.base
    };
    let base_pattern = match class {
        "Tablet" | "Tablets" => Some(pattern!(r"[A-Za-z]+ Tablet(?-u:\b)")),
        "Relic" | "Relics" => Some(pattern!(r"[A-Za-z]+ Relic(?-u:\b)")),
        "Jewel" | "Jewels" => Some(pattern!(
            r"(?:Time-Lost )?(?-u:\b)(?:Ruby|Emerald|Sapphire|Diamond)(?-u:\b)"
        )),
        _ => None,
    };
    if let Some(found) = base_pattern.and_then(|pattern| pattern.find(base)) {
        return found.as_str().into();
    }
    let mut page = class.to_owned();
    if matches!(
        class,
        "Body Armours" | "Helmets" | "Gloves" | "Boots" | "Shields"
    ) {
        for (label, suffix) in [
            (pattern!(r"(?i)^Armour"), "_str"),
            (pattern!(r"(?i)^Evasion"), "_dex"),
            (pattern!(r"(?i)^Energy Shield"), "_int"),
        ] {
            if item
                .properties
                .iter()
                .any(|prop| label.is_match(&prop.label))
            {
                page.push_str(suffix);
            }
        }
    }
    page
}

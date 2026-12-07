use crate::{JS_SPACE, js_trim, js_whitespace};
use indexmap::IndexMap;
use regex::{Captures, Regex};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};
use unicode_normalization::UnicodeNormalization;

const LABELS: &[(&str, &str)] = &[
    ("Classe do Item", "Item Class"),
    ("Raridade", "Rarity"),
    ("Nível do Item", "Item Level"),
    ("Nível da Pedra-guia", "Waystone Tier"),
    ("Tamanho da Pilha", "Stack Size"),
    ("Encaixes", "Sockets"),
    ("Qualidade", "Quality"),
    ("Dano Físico", "Physical Damage"),
    ("Dano Elemental", "Elemental Damage"),
    ("Dano Elétrico", "Lightning Damage"),
    ("Dano de Frio", "Cold Damage"),
    ("Dano de Fogo", "Fire Damage"),
    ("Chance de Golpe Crítico", "Critical Hit Chance"),
    ("Ataques por Segundo", "Attacks per Second"),
    ("Armadura", "Armour"),
    ("Evasão", "Evasion"),
    ("Escudo de Energia", "Energy Shield"),
    ("Chance de Bloqueio", "Block chance"),
    ("Espaços de Patuás", "Charm Slots"),
    ("Salvaguarda Rúnica", "Runic Ward"),
    ("Espírito", "Spirit"),
    ("Tempo de Recarregamento", "Reload Time"),
    ("Concede Habilidade", "Grants Skill"),
    ("Nota", "Note"),
    ("Nível", "Level"),
    ("Renascimentos Disponíveis", "Revives Available"),
    ("Tamanho de Grupos de Monstros", "Monster Pack Size"),
    ("Monstros Mágicos", "Magic Monsters"),
    ("Monstros Raros", "Rare Monsters"),
    ("Chance de obtenção de Pedra-guia", "Waystone Drop Chance"),
    ("Raridade de Itens", "Item Rarity"),
    ("Raridade de Monstros", "Monster Rarity"),
    ("Efetividade do Monstro", "Monster Effectiveness"),
];
const RARITY: &[(&str, &str)] = &[
    ("Normal", "Normal"),
    ("Mágico", "Magic"),
    ("Raro", "Rare"),
    ("Único", "Unique"),
    ("Gema", "Gem"),
    ("Moeda", "Currency"),
];
const FLAGS: &[(&str, &str)] = &[
    ("Corrompido", "Corrupted"),
    ("Espelhado", "Mirrored"),
    ("Não identificado", "Unidentified"),
    ("Corrompido Duas Vezes", "Twice Corrupted"),
    ("Sem Identificação", "Unidentified"),
    ("Não Identificado", "Unidentified"),
    ("Santificado", "Sanctified"),
    ("Item Rompido", "Fractured Item"),
];
const ATTR: &[(&str, &str)] = &[
    ("For", "Str"),
    ("Des", "Dex"),
    ("Int", "Int"),
    ("Força", "Strength"),
    ("Destreza", "Dexterity"),
    ("Inteligência", "Intelligence"),
];
const SUFFIX_KIND: &[(&str, &str)] = &[
    ("implícito", "implicit"),
    ("runa", "rune"),
    ("melhoria", "enchant"),
    ("profanado", "desecrated"),
    ("criado", "crafted"),
    ("rompido", "fractured"),
    ("implicit", "implicit"),
    ("rune", "rune"),
    ("enchant", "enchant"),
    ("desecrated", "desecrated"),
    ("crafted", "crafted"),
    ("fractured", "fractured"),
];

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct NameLists {
    pub classes: IndexMap<String, String>,
    pub bases: IndexMap<String, String>,
    pub uniques: IndexMap<String, String>,
    pub items: IndexMap<String, String>,
}
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct TradeEntry {
    pub id: String,
    pub text: Option<String>,
    pub name: Option<String>,
    pub r#type: Option<String>,
}
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct TradeGroup {
    pub id: Option<String>,
    pub entries: Vec<TradeEntry>,
}
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
/// Stats and name groups from the upstream trade-data cache for one language.
pub struct TradeData {
    pub stats: Vec<TradeGroup>,
    pub items: Vec<TradeGroup>,
    pub r#static: Vec<TradeGroup>,
}
struct Candidate {
    pt: String,
    en: String,
    pt_re: OnceLock<Option<Regex>>,
}
/// Dictionaries for clipboard translation and Portuguese display text.
pub struct ItemLanguage {
    stats: IndexMap<String, Vec<Candidate>>,
    reverse: IndexMap<String, Vec<(String, String)>>,
    classes: IndexMap<String, String>,
    bases: IndexMap<String, String>,
    uniques: IndexMap<String, String>,
    items: IndexMap<String, String>,
    names: IndexMap<String, String>,
    exact: HashMap<String, String>,
    game_names: HashMap<String, String>,
    en_id: IndexMap<String, String>,
    pt_id: IndexMap<String, String>,
}
fn cached_template(pattern: &str) -> Option<Regex> {
    static CACHE: OnceLock<Mutex<HashMap<String, Option<Regex>>>> = OnceLock::new();
    let mut cache = CACHE
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    if let Some(regex) = cache.get(pattern) {
        return regex.clone();
    }
    if cache.len() > 4000 {
        cache.clear();
    }
    let regex = Regex::new(pattern).ok();
    cache.insert(pattern.into(), regex.clone());
    regex
}
fn replace(text: &str, pattern: &Regex, value: &str) -> String {
    pattern.replace_all(text, value).into_owned()
}
fn lookup<'a>(pairs: &'a [(&str, &str)], key: &str) -> Option<&'a str> {
    pairs.iter().find(|(a, _)| *a == key).map(|(_, b)| *b)
}
fn clean(s: &str) -> String {
    replace(&s.replace('ㅤ', ""), pattern!(r"\s+"), " ")
        .trim_matches(js_whitespace)
        .to_owned()
}
fn stat_key(s: &str) -> String {
    let s = replace(
        &s.replace('ㅤ', ""),
        pattern!(r"\((-?[0-9]+(?:\.[0-9]+)?)[–-](-?[0-9]+(?:\.[0-9]+)?)\)"),
        "",
    )
    .replace('#', "0");
    clean(&replace(&s, pattern!(r"[+-]?[0-9]+(?:\.[0-9]+)?"), "#")).to_lowercase()
}
fn template_regex(template: &str) -> Option<Regex> {
    let normalized = clean(template);
    let parts: Vec<_> = normalized.split('#').collect();
    let parts: Vec<_> = parts
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let p = if i + 1 < parts.len() && (i == 0 || p.encode_utf16().count() > 1 || *p == "+")
            {
                p.strip_suffix('+')
                    .or_else(|| p.strip_suffix('-'))
                    .unwrap_or(p)
            } else {
                p
            };
            regex::escape(p)
        })
        .collect();
    cached_template(&format!(
        "(?i)^{}$",
        parts
            .join(r"([+-]?[0-9]+(?:\.[0-9]+)?(?:\([^)]*\))?)")
            .replace(' ', &format!("[{JS_SPACE}]+"))
    ))
}
pub fn is_pt_item_text(s: &str) -> bool {
    s.split(['\n', '\r', '\u{2028}', '\u{2029}'])
        .any(|l| l.starts_with("Classe do Item: "))
}
fn ids(groups: &[TradeGroup], first: bool) -> IndexMap<String, String> {
    let mut out = IndexMap::new();
    for g in groups {
        for e in &g.entries {
            if let Some(text) = &e.text
                && (!first || !out.contains_key(&e.id))
            {
                out.insert(e.id.clone(), text.clone());
            }
        }
    }
    out
}
fn invert_names(m: &IndexMap<String, String>) -> IndexMap<String, String> {
    m.iter().map(|(a, b)| (b.clone(), a.clone())).collect()
}
fn trigrams(e: &TradeEntry) -> HashSet<String> {
    let text = e
        .name
        .as_ref()
        .or(e.r#type.as_ref())
        .or(e.text.as_ref())
        .map(String::as_str)
        .unwrap_or("");
    let text: String = text
        .nfd()
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .collect::<String>()
        .to_lowercase()
        .chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == ' ')
        .collect();
    let text = format!("  {text} ");
    text.as_bytes()
        .windows(3)
        .map(|s| String::from_utf8(s.to_vec()).unwrap())
        .collect()
}
// Upstream aligns within a 12-entry band and backtracks to preserve duplicate-name priority.
fn align(en: &[TradeGroup], pt: &[TradeGroup], out: &mut IndexMap<String, String>) {
    for (gi, g) in en.iter().enumerate() {
        let Some(p) = pt.get(gi).filter(|p| p.id == g.id) else {
            continue;
        };
        let e = &g.entries;
        let p = &p.entries;
        let n = e.len();
        let m = p.len();
        let et: Vec<_> = e.iter().map(trigrams).collect();
        let pt: Vec<_> = p.iter().map(trigrams).collect();
        let mut scores = vec![HashMap::new(); n + 1];
        let mut moves = vec![HashMap::new(); n + 1];
        scores[0].insert(0, 0.0f64);
        for i in 0..=n {
            for j in i.saturating_sub(12)..=m.min(i + 12) {
                if i == 0 && j == 0 {
                    continue;
                }
                let at = |i: usize, j: usize| *scores[i].get(&j).unwrap_or(&-1e9);
                let mut best = -1e9;
                let mut mv = ' ';
                if i > 0 && j > 0 {
                    let c = et[i - 1].intersection(&pt[j - 1]).count();
                    let sim = c as f64 / (et[i - 1].len() + pt[j - 1].len() - c).max(1) as f64;
                    let v = at(i - 1, j - 1) + sim - 0.1;
                    if v > best {
                        best = v;
                        mv = 'd';
                    }
                }
                if i > 0 && at(i - 1, j) - 0.4 > best {
                    best = at(i - 1, j) - 0.4;
                    mv = 'u';
                }
                if j > 0 && at(i, j - 1) - 0.4 > best {
                    best = at(i, j - 1) - 0.4;
                    mv = 'l';
                }
                scores[i].insert(j, best);
                moves[i].insert(j, mv);
            }
        }
        let (mut i, mut j) = (n, m);
        while i > 0 || j > 0 {
            match moves[i].get(&j) {
                Some('d') => {
                    let a = &e[i - 1];
                    let b = &p[j - 1];
                    for (a, b) in [
                        (&a.name, &b.name),
                        (&a.r#type, &b.r#type),
                        (&a.text, &b.text),
                    ] {
                        if let (Some(a), Some(b)) = (a, b)
                            && !a.is_empty()
                            && !b.is_empty()
                        {
                            out.entry(b.clone()).or_insert_with(|| a.clone());
                        }
                    }
                    i -= 1;
                    j -= 1;
                }
                Some('u') => i -= 1,
                Some('l') => j -= 1,
                _ => break,
            }
        }
    }
}
impl ItemLanguage {
    pub fn new(names: &NameLists, en: &TradeData, pt: &TradeData) -> Self {
        // Forward translation uses the last English text for duplicate IDs.
        // Reverse ID lookup uses the first text in each language.
        let en_all = ids(&en.stats, false);
        let en_id = ids(&en.stats, true);
        let pt_id = ids(&pt.stats, true);
        let mut stats: IndexMap<String, Vec<Candidate>> = IndexMap::new();
        let mut add = |pt: &str, en: &str| {
            let list = stats.entry(stat_key(pt)).or_default();
            if !list.iter().any(|c| c.pt == pt && c.en == en) {
                list.push(Candidate {
                    pt: pt.into(),
                    en: en.into(),
                    pt_re: OnceLock::new(),
                });
            }
        };
        for g in &pt.stats {
            for e in &g.entries {
                if let (Some(p), Some(e)) = (&e.text, en_all.get(&e.id).filter(|s| !s.is_empty())) {
                    add(p, e);
                    let pl: Vec<_> = p.split('\n').collect();
                    let el: Vec<_> = e.split('\n').collect();
                    if pl.len() > 1 && pl.len() == el.len() {
                        for (p, e) in pl.iter().zip(el) {
                            add(p, e);
                        }
                    }
                }
            }
        }
        let pseudo: HashSet<_> = pt_id
            .iter()
            .filter(|(id, _)| id.starts_with("pseudo."))
            .map(|(_, v)| v.as_str())
            .collect();
        let mut reverse: IndexMap<String, Vec<(String, String)>> = IndexMap::new();
        for c in stats.values().flatten() {
            let list = reverse.entry(stat_key(&c.en)).or_default();
            if list.iter().any(|(p, _)| p == &c.pt) {
                continue;
            }
            let pos = if pseudo.contains(c.pt.as_str()) {
                list.len()
            } else {
                list.iter()
                    .position(|(p, _)| pseudo.contains(p.as_str()))
                    .unwrap_or(list.len())
            };
            list.insert(pos, (c.pt.clone(), c.en.clone()));
        }
        let mut trade = IndexMap::new();
        align(&en.items, &pt.items, &mut trade);
        align(&en.r#static, &pt.r#static, &mut trade);
        let mut exact = HashMap::new();
        let mut game_names = HashMap::new();
        for (p, e) in &trade {
            exact.insert(e.to_lowercase().replace(['’', '\''], ""), e.clone());
            game_names.entry(e.clone()).or_insert_with(|| p.clone());
        }
        Self {
            stats,
            reverse,
            classes: invert_names(&names.classes),
            bases: invert_names(&names.bases),
            uniques: invert_names(&names.uniques),
            items: invert_names(&names.items),
            names: trade,
            exact,
            game_names,
            en_id,
            pt_id,
        }
    }
    pub fn game_name(&self, text: &str) -> Option<&str> {
        self.game_names.get(text).map(String::as_str)
    }
    fn property(&self, line: &str) -> Option<String> {
        let m = pattern!(r"^([^:{]+?):\s*(.*)$").captures(line)?;
        let label = lookup(LABELS, js_trim(&m[1]))?;
        let mut value = replace(
            &replace(&m[2], pattern!(r"(?i)\(aumentado\)"), "(augmented)"),
            pattern!(r"(?i)\(n[ãa]o atendido\)"),
            "(unmet)",
        );
        if label == "Rarity" {
            value = lookup(RARITY, js_trim(&value)).unwrap_or(&value).to_owned();
        }
        if label == "Item Class" {
            value = self.classes.get(js_trim(&value)).cloned().unwrap_or(value);
        }
        Some(format!("{label}: {value}"))
    }
    fn mod_body(&self, text: &str) -> Option<String> {
        for c in self.stats.get(&stat_key(text))? {
            let regex = c.pt_re.get_or_init(|| template_regex(&c.pt));
            if let Some(m) = regex
                .as_ref()
                .and_then(|regex| regex.captures(js_trim(text)))
            {
                let mut i = 0;
                return Some(
                    pattern!(r"\+?#")
                        .replace_all(&c.en, |_: &Captures<'_>| {
                            i += 1;
                            let v = m.get(i).map(|m| m.as_str()).unwrap_or("#");
                            if c.pt.contains("-#") {
                                v.strip_prefix('-').unwrap_or(v).to_owned()
                            } else {
                                v.to_owned()
                            }
                        })
                        .into_owned(),
                );
            }
        }
        None
    }
    fn mod_line(&self, line: &str) -> String {
        let cleaned = line.replace('ㅤ', "");
        let mut body = js_trim(&cleaned).to_owned();
        let mut suffix = String::new();
        if let Some(m) = pattern!(r"(?i)\s\((implícito|runa|melhoria|profanado|criado|rompido|implicit|rune|enchant|desecrated|crafted|fractured)\)$").captures(&body)
            && let Some(kind) = lookup(SUFFIX_KIND, &m[1].to_lowercase())
        {
            suffix = format!(" ({kind})");
            body.truncate(m.get_match().start());
        }
        body = pattern!(r"\s*\((?:[^0-9()\s]+)-(?:[^0-9()\s]+)\)")
            .replace(&body, "")
            .into_owned();
        let mut unscal = "";
        if let Some(m) = pattern!(r"\s+—\s+Valor não escalável$").find(&body) {
            body = body[..m.start()].into();
            unscal = " — Unscalable Value";
        }
        let filled = self
            .mod_body(&body)
            .filter(|filled| !filled.is_empty())
            .or_else(|| {
                self.mod_body(&replace(
                    &body,
                    pattern!(r"(?-u:\b)(\p{L}{3,})s(?-u:\b)"),
                    "$1",
                ))
                .filter(|filled| !filled.is_empty())
            })
            .or_else(|| {
                let p = pattern!(r"(?-u:\b)reduzid([oa]s?)(?-u:\b)");
                if p.is_match(&body) {
                    self.mod_body(&p.replace(&body, "aumentad$1")).map(|s| {
                        pattern!(r"(?-u:\b)increased(?-u:\b)")
                            .replace(&s, "reduced")
                            .into_owned()
                    })
                } else {
                    None
                }
            });
        filled
            .filter(|filled| !filled.is_empty())
            .map(|s| format!("{s}{unscal}{suffix}"))
            .unwrap_or_else(|| line.into())
    }
    pub fn translate_item_text(&self, raw: &str) -> String {
        if !is_pt_item_text(raw) {
            return raw.into();
        }
        let raw = raw.replace('\r', "");
        let mut out: Vec<String> = Vec::new();
        let mut section = 0;
        let mut rarity = String::new();
        for raw_line in raw.split('\n') {
            let line = js_trim(raw_line);
            if line == "--------" {
                section += 1;
                out.push(line.into());
                continue;
            }
            if line.is_empty() {
                out.push(raw_line.into());
                continue;
            }
            if section == 0 {
                if let Some(p) = self.property(line) {
                    if let Some(r) = p.strip_prefix("Rarity: ") {
                        rarity = r.into();
                    }
                    out.push(p);
                    continue;
                }
                let known = self
                    .uniques
                    .get(line)
                    .or_else(|| self.bases.get(line))
                    .or_else(|| self.items.get(line))
                    .or_else(|| self.names.get(line));
                if known.is_none() && rarity == "Magic" {
                    let mut best = "";
                    for pt in self.bases.keys() {
                        if pt.encode_utf16().count() <= best.encode_utf16().count() {
                            continue;
                        }
                        if let Some(at) = line.find(pt) {
                            let end = at + pt.len();
                            if (at == 0 || line[..at].ends_with(' '))
                                && (end == line.len() || line[end..].starts_with(' '))
                            {
                                best = pt;
                            }
                        }
                    }
                    if let Some(en) = self.bases.get(best) {
                        out.push(en.clone());
                        continue;
                    }
                }
                out.push(
                    known
                        .map(|s| {
                            self.exact
                                .get(&s.to_lowercase().replace(['’', '\''], ""))
                                .unwrap_or(s)
                                .clone()
                        })
                        .unwrap_or_else(|| line.into()),
                );
                continue;
            }
            if let Some(flag) = lookup(FLAGS, line) {
                out.push(flag.into());
                continue;
            }
            if line.starts_with('{') {
                out.push(translate_header(line));
                continue;
            }
            if line == "Requisitos:" {
                out.push("Requirements:".into());
                continue;
            }
            if let Some(req) = line.strip_prefix("Requer: ") {
                out.push(format!(
                    "Requires: {}",
                    pattern!(r"(?-u:\b)(For|Des|Int)(?-u:\b)").replace_all(
                        &req.replace("Nível", "Level"),
                        |m: &Captures<'_>| lookup(ATTR, &m[0]).unwrap().to_owned()
                    )
                ));
                continue;
            }
            if let Some(req) =
                pattern!(r"^(Nível|For|Des|Int|Força|Destreza|Inteligência):\s*([0-9]+)(.*)$")
                    .captures(line)
            {
                let prev = out.last().map(String::as_str).unwrap_or("");
                if prev == "Requirements:"
                    || pattern!(r"^(Level|Str|Dex|Int|Strength|Dexterity|Intelligence): ")
                        .is_match(prev)
                {
                    out.push(format!(
                        "{}: {}{}",
                        if &req[1] == "Nível" {
                            "Level"
                        } else {
                            lookup(ATTR, &req[1]).unwrap_or(&req[1])
                        },
                        &req[2],
                        &req[3]
                    ));
                    continue;
                }
            }
            if let Some(p) = self.property(line) {
                out.push(p);
                continue;
            }
            if let Some(m) =
                pattern!(r"^Resta(?:m)? ([0-9]+) utiliza[çc](?:ão|ões)$").captures(line)
            {
                out.push(format!(
                    "{} {} remaining",
                    &m[1],
                    if &m[1] == "1" { "use" } else { "uses" }
                ));
                continue;
            }
            out.push(self.mod_line(line));
        }
        out.join("\n")
    }
    pub fn game_stat(&self, text: &str, trade_id: Option<&str>) -> String {
        if let Some(id) = trade_id.filter(|id| !id.is_empty())
            && let (Some(en), Some(pt)) = (self.en_id.get(id), self.pt_id.get(id))
            && !en.is_empty()
            && !pt.is_empty()
        {
            let english: Vec<_> = en.split('\n').collect();
            let portuguese: Vec<_> = pt.split('\n').collect();
            if english.len() == portuguese.len() {
                for (en, pt) in english.into_iter().zip(portuguese) {
                    if let Some(done) = fill_template(en, pt, text) {
                        return done;
                    }
                }
            }
        }
        if let Some(list) = self.reverse.get(&stat_key(text)) {
            for (pt, en) in list {
                if let Some(done) = fill_template(en, pt, text) {
                    return done;
                }
            }
        }
        let reduced = pattern!(r"(?-u:\b)reduced(?-u:\b)");
        if reduced.is_match(text) {
            let inc = reduced.replace(text, "increased");
            let translated = self.game_stat(&inc, None);
            if translated != inc {
                return pattern!(r"(?-u:\b)aumentad([oa]s?)(?-u:\b)")
                    .replace(&translated, "reduzid$1")
                    .into_owned();
            }
        }
        text.into()
    }
    pub fn game_prop(&self, text: &str) -> String {
        if let Some(m) = pattern!(r"^([^:]+):\s*(.*)$").captures(text) {
            let label = js_trim(&m[1]);
            let pt = LABELS
                .iter()
                .find(|(_, en)| *en == label)
                .map(|(pt, _)| *pt)
                .or_else(|| lookup(EXTRA_LABELS, label));
            if let Some(pt) = pt {
                return format!("{pt}: {}", &m[2]);
            }
        }
        text.into()
    }
}
const EXTRA_LABELS: &[(&str, &str)] = &[
    ("Total DPS", "DPS Total"),
    ("Elemental DPS", "DPS Elemental"),
    ("Physical DPS", "DPS Físico"),
    ("Block", "Chance de Bloqueio"),
    ("Pack Size", "Tamanho de Grupos de Monstros"),
    ("Gold Found", "Ouro Encontrado"),
    ("Evasion Rating", "Evasão"),
    ("Requires", "Requer"),
];
fn fill_template(en: &str, pt: &str, text: &str) -> Option<String> {
    let text = clean(text);
    let regex = template_regex(en)?;
    let m = regex.captures(&text)?;
    if pt.matches('#').count() != m.len() - 1 {
        return None;
    }
    let mut i = 0;
    let done = pattern!(r"([+-]?)#")
        .replace_all(pt, |s: &Captures<'_>| {
            i += 1;
            let v = m.get(i).map(|m| m.as_str()).unwrap_or("#");
            if v.starts_with(['+', '-']) {
                v.into()
            } else {
                format!("{}{v}", &s[1])
            }
        })
        .into_owned();
    if done.is_empty() {
        return None;
    }
    let number = m
        .get(1)
        .map(|m| m.as_str())
        .and_then(|v| {
            pattern!(r"^[+-]?[0-9]+(?:\.[0-9]+)?")
                .find(v)
                .and_then(|m| m.as_str().parse::<f64>().ok())
        })
        .unwrap_or(0.0);
    Some(if m.len() == 2 && number.abs() > 1.0 {
        pattern!(r"(?-u:\b)espaço de patuá")
            .replace(&done, "espaços de patuá")
            .into_owned()
    } else {
        done
    })
}
fn translate_header(line: &str) -> String {
    if let Some(m) =
        pattern!(r"(?i)^\{\s*Melhoria(\s+de\s+Corrup[çc][ãa]o)?\s*(?:—\s*(.+?))?\s*\}$")
            .captures(line)
    {
        return format!(
            "{{ {}{} }}",
            if m.get(1).is_some() {
                "Corruption Enhancement"
            } else {
                "Enhancement"
            },
            m.get(2)
                .map(|m| format!(" — {}", m.as_str()))
                .unwrap_or_default()
        );
    }
    let Some(m) = pattern!(r#"(?i)^\{\s*(.*?)\s*(?:"([^"]+)")?\s*(?:\((?:Nível|Nivel|Categoria|Tier|Rank)\s*:\s*([0-9]+)\))?\s*(?:—\s*(.+?))?\s*\}$"#).captures(line) else { return line.into(); };
    let words = m[1].to_lowercase();
    let origin = [
        (pattern!(r"profan"), "Desecrated"),
        (pattern!(r"rompid|fratur"), "Fractured"),
        (pattern!(r"cri(ou|ado)|mestre"), "Crafted"),
        (pattern!(r"ess[êe]ncia"), "Essence"),
        (pattern!(r"corromp"), "Corrupted"),
    ]
    .iter()
    .find(|(p, _)| p.is_match(&words))
    .map(|(_, v)| *v)
    .unwrap_or("");
    let kind = [
        (pattern!(r"prefixo"), "Prefix Modifier"),
        (pattern!(r"sufixo"), "Suffix Modifier"),
        (pattern!(r"impl[íi]cito"), "Implicit Modifier"),
        (pattern!(r"[úu]nico"), "Unique Modifier"),
        (pattern!(r"runa"), "Rune Modifier"),
        (pattern!(r"melhoria"), "Enchant Modifier"),
    ]
    .iter()
    .find(|(p, _)| p.is_match(&words))
    .map(|(_, v)| *v)
    .unwrap_or("Modifier");
    format!(
        "{{ {}{kind}{}{}{} }}",
        if origin.is_empty() {
            String::new()
        } else {
            format!("{origin} ")
        },
        m.get(2)
            .map(|m| format!(" \"{}\"", m.as_str()))
            .unwrap_or_default(),
        m.get(3)
            .map(|m| format!(" (Tier: {})", m.as_str()))
            .unwrap_or_default(),
        m.get(4)
            .map(|m| format!(" — {}", m.as_str()))
            .unwrap_or_default()
    )
}
pub fn untranslated_mods(raw: &str, translated: &str) -> usize {
    let p = raw.replace('\r', "");
    let e = translated.replace('\r', "");
    let p: Vec<_> = p.split('\n').collect();
    let e: Vec<_> = e.split('\n').collect();
    if p.len() != e.len() {
        return 0;
    }
    let mut count = 0;
    let mut start = 0;
    let tagged = pattern!(r"(?i)\s\((implícito|runa|melhoria|implicit|rune|enchant)\)$");
    let letters = pattern!(r"\p{L}{3,}");
    for i in 0..=p.len() {
        if i < p.len() && p[i].trim_matches(js_whitespace) != "--------" {
            continue;
        }
        let header = p[start..i].iter().any(|l| js_trim(l).starts_with('{'));
        for j in start..i {
            let line = p[j].trim_matches(js_whitespace);
            if !line.is_empty()
                && !line.starts_with('{')
                && line == e[j].trim_matches(js_whitespace)
                && letters.is_match(line)
                && (header || tagged.is_match(line))
            {
                count += 1;
            }
        }
        start = i + 1;
    }
    count
}

use rust_exile_guide::item_lang::{
    ItemLanguage, NameLists, TradeData, is_pt_item_text, untranslated_mods,
};
use rust_exile_guide::item_parser::{modifiers_page, parse_item};
use serde_json::{Value, json};

fn normalize_numbers(value: &mut Value) {
    match value {
        Value::Number(number) => *value = json!(number.as_f64().unwrap()),
        Value::Array(entries) => entries.iter_mut().for_each(normalize_numbers),
        Value::Object(fields) => fields.values_mut().for_each(normalize_numbers),
        _ => {}
    }
}

#[test]
fn matches_pinned_typescript_oracle() {
    let corpus_json = match std::env::var_os("ITEM_LANGUAGE_CORPUS") {
        Some(path) => std::fs::read_to_string(path).expect("read generated oracle corpus"),
        None => include_str!("fixtures/item-language.json").to_owned(),
    };
    let corpus: Value = serde_json::from_str(&corpus_json).unwrap();
    let names: NameLists = serde_json::from_value(corpus["names"].clone()).unwrap();
    let en: TradeData = serde_json::from_value(corpus["en"].clone()).unwrap();
    let pt: TradeData = serde_json::from_value(corpus["pt"].clone()).unwrap();
    let language = ItemLanguage::new(&names, &en, &pt);
    for case in corpus["items"].as_array().unwrap() {
        let raw = case["raw"].as_str().unwrap();
        let label = case["label"].as_str().unwrap();
        assert_eq!(
            json!(is_pt_item_text(raw)),
            case["isPortuguese"],
            "detection {label}"
        );
        let translated = language.translate_item_text(raw);
        assert_eq!(json!(translated), case["translated"], "translation {label}");
        assert_eq!(
            json!(untranslated_mods(raw, &translated)),
            case["untranslated"],
            "untranslated {label}"
        );
        let parsed = parse_item(&translated);
        let mut actual = serde_json::to_value(&parsed).unwrap();
        let mut expected = case["parsed"].clone();
        normalize_numbers(&mut expected);
        normalize_numbers(&mut actual);
        assert_eq!(actual, expected, "parse {label}");
        let page = parsed.as_ref().map(modifiers_page);
        assert_eq!(json!(page), case["modifiersPage"], "modifier page {label}");
    }
    for case in corpus["stats"].as_array().unwrap() {
        let text = case["text"].as_str().unwrap();
        assert_eq!(
            json!(language.game_stat(text, case["id"].as_str())),
            case["expected"],
            "stat {text}"
        );
    }
    for case in corpus["props"].as_array().unwrap() {
        let text = case["text"].as_str().unwrap();
        assert_eq!(
            json!(language.game_prop(text)),
            case["expected"],
            "property {text}"
        );
    }
    for case in corpus["gameNames"].as_array().unwrap() {
        let text = case["text"].as_str().unwrap();
        assert_eq!(
            json!(language.game_name(text)),
            case["expected"],
            "name {text}"
        );
    }
}

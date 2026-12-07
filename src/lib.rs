use regex::Regex;

const JS_SPACE: &str =
    r"\t-\r\x20\u{a0}\u{1680}\u{2000}-\u{200a}\u{2028}\u{2029}\u{202f}\u{205f}\u{3000}\u{feff}";

fn compile_pattern(source: &str) -> Result<Regex, regex::Error> {
    Regex::new(&source.replace(r"\s", &format!("[{JS_SPACE}]")))
}

fn js_whitespace(c: char) -> bool {
    c.is_whitespace() && c != '\u{85}' || c == '\u{feff}'
}

fn js_trim(text: &str) -> &str {
    text.trim_matches(js_whitespace)
}

macro_rules! pattern {
    ($source:literal) => {{
        static PATTERN: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
            crate::compile_pattern($source).expect("valid parser pattern")
        });
        &*PATTERN
    }};
}

pub mod item_lang;
pub mod item_parser;

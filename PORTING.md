# Item language port

The behavioral reference is [Guia do Exilado at 6fdfde3](https://github.com/zahduk/guia-do-exilado/tree/6fdfde3891f66b288f6acda5828e912335ced12c). The Rust library accepts clipboard text, the upstream `names-pt.json` shape, and the English and Portuguese trade cache shapes. The caller supplies those inputs and can reuse the same `ItemLanguage` instance across items.

- `item_lang` ports dictionary construction, clipboard translation, and the untranslated modifier count from `item-lang.ts`. It also ports Portuguese display names, properties, and modifiers from `item-lang-game.ts`.
- `item_parser` ports the structured item, modifier ranges and quality adjustment, and modifier page lookup from `item-parser.ts`.

Upstream price checks and item info translate before parsing. The comparison overlay uses the untranslated count, and PoB and Craft of Exile receive English clipboard text. The price check display uses the reverse lookups. Accordingly, the Rust library exposes clipboard translation and structured parsing separately. Loading, desktop integration, and packaging belong to later slices.

## Verification

`cargo test --locked --offline --test item_language_parity` compares Rust with output captured directly from the pinned TypeScript. It checks all 14 original Portuguese fixtures, their English translations, additional inputs, reverse lookups, and modifier page selection. The full parsed structures are compared, including omitted keys and explicit nulls. The test treats integral and floating-point JSON representations of the same number as equal, following JavaScript's number model.

Use Node 24 to regenerate the oracle from a checkout or archive of the pinned commit. Cargo tests use the checked-in corpus directly.

```sh
node --no-warnings tests/fixtures/generate-item-language.mjs /path/to/pinned/upstream
cargo test --locked --offline --test item_language_parity
```

The default oracle uses upstream `names-pt.json` and a deterministic trade dictionary. To verify a real trade cache, set `TRADE_DATA_DIR` to a directory containing `trade-data-en.json` and `trade-data-pt.json`. Save the generated corpus outside the repository.

```sh
TRADE_DATA_DIR=/path/to/price-data node --no-warnings \
  tests/fixtures/generate-item-language.mjs /path/to/pinned/upstream /tmp/item-language-real.json
ITEM_LANGUAGE_CORPUS=/tmp/item-language-real.json cargo test --locked --test item_language_parity
```

The unmodified upstream `npm run test:lang` reads the cache under `APPDATA/guia-do-exilado/price-data`. A real cache was unavailable during this port. The suite ran against the deterministic dictionaries instead, so unmatched Portuguese lines remain in the corpus and their fallback behavior is compared. Running against production trade data remains open.

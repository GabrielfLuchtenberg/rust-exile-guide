# Item Inspector

Run `cargo run --locked` to open the desktop window. The sample boots load on launch. Replace the sample with item text copied from the game. Use the advanced clipboard format to see named modifiers, tiers, and roll ranges.

The inspector reads the English and Portuguese trade cache files from the existing Guia do Exilado profile. To choose a different location, set `RUST_EXILE_TRADE_DATA_DIR` to the directory containing `trade-data-en.json` and `trade-data-pt.json` before starting the app. With no cache, Portuguese names and property labels still translate. Modifiers that require trade data stay in the original text.

The bundled Portuguese name lists come from [the pinned upstream revision](https://github.com/zahduk/guia-do-exilado/blob/6fdfde3891f66b288f6acda5828e912335ced12c/renderer/public/data/names-pt.json).

See [desktop verification](VERIFY.md) for the inspector, Economy, and the stash overlay.

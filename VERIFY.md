# Verify Rust Exile Guide

## Automated checks

Run from the repository root with Rust 1.100.1, Clippy, and rustfmt installed.

```sh
rtk proxy cargo fmt --check
rtk proxy cargo clippy --locked --all-targets --all-features -- -D warnings
rtk proxy cargo test --locked --all-features
rtk proxy cargo build --locked --all-features --bin rust-exile-guide
```

The tests exercise item-language parity, stash-slot layout, the economy display, and price-loader behavior. The HTTP tests bind only to loopback and use fixed responses. GitHub Actions runs the commands on macOS, Windows, and Linux, with an additional Linux X11 window startup check.

## Desktop smoke test

Run `rtk proxy cargo run --locked` in a desktop session. Record the OS, display scale, and build revision.

1. Confirm **Item Inspector** opens with the sample item and grouped modifiers. Clear the input, paste a copied item, then use **Load demo** to restore the sample.
2. Open **Economy**. Check the active league, search for a currency, star it, and find it under **Favorites**. Use **Converter** to convert one Divine Orb to Exalted Orbs. Compare the result with the displayed exchange quote.
3. Open **Stash prices**. Try a different special tab, a stash folder, and a position adjustment. Confirm the preview changes with each setting.
4. Close and reopen the app. Confirm the favorite and stash settings persist.

## In-game overlay

Use a real Path of Exile 2 session. Record the OS, window mode, display scale, and selected tab for each run.

| Platform | Sessions to cover |
| --- | --- |
| macOS | Fullscreen and borderless fullscreen. Grant Accessibility and Input Monitoring as needed. |
| Windows | Windowed and borderless. Repeat at 100% and at a higher display scale. |
| Linux | X11. Check windowed and borderless with a compositor running. |

1. Open a special stash tab in the game. Choose the same tab in the guide.
2. Hold F7. Confirm that price labels align with the corresponding slots and the game keeps focus.
3. Click a rune subtab with F7 held. Confirm the game receives the click and the labels switch with it.
4. Release F7. Confirm the overlay disappears. Repeat after switching focus away from the game.
5. Repeat with a special tab inside a stash folder. Check the folder offset and the reset control.

Keep failed assertions, screenshots, and relevant app output with the platform and display settings. A passing compile or X11 startup check does not establish in-game overlay behavior.

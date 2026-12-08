# Guia do Exilado migration checklist

Use the [pinned upstream app](https://github.com/zahduk/guia-do-exilado/tree/6fdfde3891f66b288f6acda5828e912335ced12c) as the behavioral reference. The finished app runs on macOS, Windows, and Linux without Electron, Angular, or Node.js.

## Items, trade, and builds

- [x] **Item-language parser.** Translate English and Portuguese clipboard input, parse item metadata and modifier ranges, and look up Portuguese display text. Shared fixtures match the pinned TypeScript output. [Port and test details](PORTING.md)
- [x] **Item Inspector window.** Paste an item or load the bundled sample. Inspect properties, requirements, grouped modifiers, tiers, and rolls. The window was exercised on macOS. Windows and Linux passed compile checks. [Run instructions](INSPECTOR.md)
- [ ] **In-game Item Inspector.** Capture the copied item through the game shortcut and show the inspector beside the game.
- [ ] **Waystone ratings.** Flag dangerous and desirable map modifiers, with configurable ratings and unknown-modifier handling.
- [ ] **Price check.** Build trade filters from a copied item, show listings, and open the search on the trade site.
- [ ] **Path of Building 2 integration.** Discover and import builds, then evaluate item changes with the PoB2 calculation engine.
- [ ] **Item comparison.** Show whether a copied item upgrades the active PoB2 build and explain the changes.
- [ ] **Upgrader.** Search trade listings for upgrades to the active build and rank the results.
- [ ] **Stash prices.** Show poe.ninja values over the corresponding stash slots. The Rust app includes the 12 special tabs and a click-through F7 overlay. In-game verification and the upstream overlay tab picker are pending. The macOS overlay targets fullscreen and borderless fullscreen. Linux requires X11.
- [ ] **Economy and profit.** Browse poe.ninja prices, favorites, and trends, and convert currencies. The pinned upstream Tools page shows a Profit Calculator placeholder. The Rust app mirrors that state. Desktop interaction verification is pending.

## Campaign and guides

- [ ] **Campaign tracker.** Auto-advance campaign steps and show the timer, per-act splits, and permanent area bonuses.
- [ ] **Campaign HUD.** Show the current step, vendor tips, and boss rewards over the game.
- [ ] **Area layouts.** Show the current area's map over the game.
- [ ] **Passive tree overlay.** Show which nodes to allocate, keep, and remove as the build progresses.
- [ ] **Gem overlay.** Show the active build's gem groups.
- [ ] **Rune overlay.** Show rune rewards.
- [ ] **Guides and build library.** Browse upstream guides and creator builds.

## Search, crafting, and tools

- [ ] **Regex search.** Provide quick and full vendor and stash searches for items, waystones, tablets, relics, and bases, with favorites and saved searches.
- [ ] **Loot filter editor.** Discover, edit, and update the game's filter files.
- [ ] **Craft simulator.** Simulate the currencies, essences, and omens supported by the upstream beta.
- [ ] **Instill planner.** Find passives available with the user's emotions.
- [ ] **Chat macros and hideout shortcut.** Preserve one game action per shortcut, without reading the screen or game memory.
- [ ] **Alarms and notes.** Recreate their Tools tabs and in-game widgets.
- [ ] **Trades tools.** Recreate the trade shortcuts and workflow in the Tools tab.
- [ ] **OBS integration.** Port the overlay mirror used for streaming.

## Desktop integration and release

- [ ] **Desktop shell and settings.** Port navigation, tray controls, language selection, and the relevant preferences. Preserve saved settings and user data where the Rust app replaces an upstream feature.
- [ ] **Game log discovery.** Locate or select the game log, follow new lines, and recover when the log or game session changes. Verify on macOS, Windows, and Linux.
- [ ] **Game focus, clipboard, and global shortcuts.** Preserve shortcut routing and clipboard behavior. Verify on macOS, Windows, and Linux.
- [ ] **Overlay windows.** Preserve placement, click-through, interaction, and dismissal. Verify the overlays on macOS, Windows, and Linux.
- [ ] **Platform releases.** Package and verify the app on all three operating systems, including launch, upgrade, and distribution.
- [ ] **Performance comparison.** Compare idle memory, idle CPU, startup time, and workflow responsiveness with upstream under equivalent workloads.

---
name: verify
description: Verify Rust Exile Guide after changes to the desktop app, parser, or overlays.
---

# Verify Rust Exile Guide

Run the automated checks in [VERIFY.md](../../../VERIFY.md) from the repository root. Use the [feature map](features/README.md) to select desktop steps for the change.

Use an isolated Cargo target directory when concurrent builds would contend with your run. Record the executable path, revision, OS, display scale, and any relevant app output. For desktop changes, open the native app in a graphical session and check the affected workflow. For overlay changes, follow the in-game checklist in VERIFY.md. Report which checks ran and which platform behavior remains unverified.

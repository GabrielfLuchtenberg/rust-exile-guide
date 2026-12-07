# Rust port

Replace the entire Guia do Exilado desktop application with a standalone Rust application. The finished app must run without Electron, Angular, or Node.js.

Support macOS, Windows, and Linux. Verify platform-dependent features on all three operating systems, including overlays, global shortcuts, and game log discovery.

The primary goals are lower resource usage and better performance. Compare the Rust app with the upstream desktop app under equivalent workloads. Track idle memory and CPU use, startup time, and responsiveness in the workflows being ported.

Use `zahduk/guia-do-exilado` as the behavioral reference. Preserve observable behavior unless a change is explicitly agreed upon.

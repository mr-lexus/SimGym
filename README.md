[![SimGym — Sim racing pedal trainer](docs/media/share.jpg)](https://mr-lexus.github.io/SimGym/)

# SimGym

Practise braking, trail braking and throttle control on Windows with your own pedals or gamepad. SimGym runs offline. You can train without starting a racing simulator or signing in.

**[Download for Windows x64](https://github.com/mr-lexus/SimGym/releases/download/v0.6.0-beta.1/SimGym_0.6.0_x64-setup.exe)** · [Try the interactive drill](https://mr-lexus.github.io/SimGym/#training) · [Release notes and checksums](https://github.com/mr-lexus/SimGym/releases/tag/v0.6.0-beta.1) · [Руководство на русском](README.ru.md)

[English](https://mr-lexus.github.io/SimGym/) · [Русский](https://mr-lexus.github.io/SimGym/ru/) · [Español](https://mr-lexus.github.io/SimGym/es/) · [Français](https://mr-lexus.github.io/SimGym/fr/) · [Deutsch](https://mr-lexus.github.io/SimGym/de/)

## Start with one pedal

1. Download the [installer](https://github.com/mr-lexus/SimGym/releases/download/v0.6.0-beta.1/SimGym_0.6.0_x64-setup.exe) for Windows 10 or 11 x64. It includes the offline WebView2 installer. If WebView2 is already installed, you can run [simgym.exe](https://github.com/mr-lexus/SimGym/releases/download/v0.6.0-beta.1/simgym.exe) directly.
2. Connect your controller. Open **Hardware → Axes**, assign the brake, record both endpoints and confirm that the reading travels from 0 to 100%. Save your setup.
3. Choose **Universal → Braking threshold → Hit 60%**. Press **Start training**. Try to reach 60% in one motion, hold it and release smoothly.
4. Compare the first peak on the white line with the target. An amber segment means the pedal left the tolerance band. Repeat the weakest phase on its own.

**0.6.0 beta 1** · Both Windows files are unsigned. Compare the output of `Get-FileHash .\simgym.exe -Algorithm SHA256` or the corresponding installer command with [SHA256SUMS.txt](https://github.com/mr-lexus/SimGym/releases/download/v0.6.0-beta.1/SHA256SUMS.txt).

## Inside the app

| Live training | Session review |
| --- | --- |
| [![Live brake and throttle traces](docs/media/en/training.png)](docs/media/en/training.png) | [![Phase accuracy and attempt comparison](docs/media/en/results.png)](docs/media/en/results.png) |
| **Exercise library** | **Progress** |
| [![Pedal exercise library](docs/media/en/library.png)](docs/media/en/library.png) | [![Session history and progress chart](docs/media/en/progress.png)](docs/media/en/progress.png) |

[Open the full gallery](https://mr-lexus.github.io/SimGym/#gallery). Screenshots show the Windows interface with simulated input.

- **51 variations across 13 exercise families.** Build pressure, hold it steady, release the brake, control the throttle or switch pedals. Choose from three difficulty levels.
- **Rolling starts.** Open Throttle → Rolling start. Hold speed on the throttle or use the brake with full throttle. On green, floor the throttle or release the brake. The report separates time in range, reaction, pedal movement and speed gain over a configurable window of 3 seconds by default. Take up to 60 seconds of unscored practice before the lights. ACC defaults to an average-speed target with early warnings and time to correct overshoots. Strict and symmetric rules are also available. Each tab saves its own settings.
- **10 profiles.** Compare Universal with class-specific targets for Assetto Corsa Competizione, iRacing, Assetto Corsa and Le Mans Ultimate. These are training targets. SimGym does not read game telemetry, detect ABS or estimate lap times.
- **Four guided programs.** Shift your release point, react to a cue, practise a two-stage trail from memory or make ten brake-to-throttle transitions.
- **Repeatable feedback.** Adjust tempo and tolerance, hide the target, run a 5, 10 or 15 minute warm-up and compare sessions under matching conditions. For curve drills, each phase needs at least 80% in the tolerance band. Rolling starts use a separate [training model](docs/rolling-physics.md) and [vehicle catalog](docs/rolling-cars.md). Vehicle specifications and training estimates have not been validated against paired in-game starts.

## Reading the brake targets

Use the **peak brake input** on the drill screen. **About profile** shows the largest target used by any drill in that profile. For [Brake to throttle](https://mr-lexus.github.io/SimGym/#profiles), the target is 65% of that maximum. ACC GT3 uses 65% of 100%, while iRacing GT3 uses 65% of 70%, or **45.5%**. The throttle still reaches 80% in both.

These percentages describe the calibrated controller signal. [Sambo Academy](https://www.sambosetups.com/trail-braking-brake-release) suggests 65–70% for dry GT3 practice in iRacing. [Popometer’s Zolder guide](https://popometer.io/acc/setups/10195) reserves full braking for long braking zones in the McLaren 720S GT3 Evo in ACC. The other profile maxima are SimGym practice settings. For example, [Le Mans Ultimate](https://guide.lemansultimate.com/hc/en-gb/articles/13211078435983-ABS-Anti-Lock-Braking-System-for-LMGT3-Cars) discusses the ABS threshold without assigning a fixed pedal percentage. Check your car and setup in the simulator.

## Hardware and local data

SimGym reads DirectInput devices and XInput controllers. Assign the pedals to separate USB devices or use a gamepad's LT and RT triggers. A combined axis supports 46 variants. The four pedal-switch drills and the two-pedal rolling start require independent axes. The app does not drive the wheel motor.

Settings and history stay in `%APPDATA%\dev.simgym.desktop`. A standalone EXE uses the same folder as the installed app.

The PXN VD4 was detected during a device probe. Physical pedal travel was not verified. Automated tests use synthetic input. Please include your controller, axis layout, Windows version and steps to reproduce when [reporting a problem](https://github.com/mr-lexus/SimGym/issues).

## Build and test

Use Windows x64, Node.js 24 with npm, Rust MSVC, the C++ build tools, Windows SDK and WebView2.

```powershell
npm ci
npm test
node site/check-rolling.mjs
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
npm run tauri -- build --ci
```

The build runs TypeScript and Vite, then writes the executable and NSIS installer under `src-tauri/target/release`. Run `npm run tauri -- dev` for development.

### Website

GitHub Pages serves `docs/` from `main`. Edit the five translation files in `site/` and the shared template in `site/build.mjs`. Styles and browser behaviour live in `docs/style.css` and `docs/site.js`.

```powershell
npm run site:capture
npm run site
npm run site:test
```

The capture and browser tests use locally installed Google Chrome. Only recapture when the interface changes. The capture script supplies deterministic data to the app through Tauri's test mocks. It does not open a controller or read your settings. To check generated pages without rewriting them, run `npm run site -- --check`.

## License

[Apache-2.0](LICENSE) · [Third-party notices](THIRD-PARTY-NOTICES.txt) · [Golos Text](docs/fonts/golos-text-OFL.txt) · [Roboto Condensed](docs/fonts/roboto-condensed-OFL.txt)

# Rusty Anchor Band (24/7 Free Roam)

Brings the mission-only Rusty Anchor rock band from **Day Release (`bil_fun`)** into **24/7 free roam** at **The Rusty Anchor** in Key Lento (`KY27B_BAR_1_GFA_BESPOKE`, `(-2246.22, -5274.10, 4.10)`).

## Features
- **24/7 Free-Roam Band**: Automatically spawns a 1–4 piece Key Lento rock band (`s_m_x_kl_musicianrock_00` & `cs_tub_drummer`) whenever you approach or enter The Rusty Anchor.
- **Mission & Cutscene Safe**: Automatically detects `bil_fun` ("Day Release") and active cutscenes, despawning cleanly so it never collides with story missions.
- **Dynamic MLO Stage Detection**: Auto-locates the stage from `KY27B_BAR_1_GFA_BESPOKE` and live stage props (`Drum Kit 01A`, `Microphone Stand 01A/02A`, `Speaker Stage 01A/01C`, `Guitar Amp 02A`), plus a 1-click **Snap Stage to My Position** button in the Mod Menu.
- **Stage Radio Emitter**: Drives live music through the Rusty Anchor stage speaker/amp emitter with live station cycling (`viper::audio::radio_stations`) and 0–100% volume control.
- **Clean Cleanup & Hot Reload**: Despawns all musicians, detaches/deletes spawned props, and shuts down the stage emitter when you leave the bar or unload/reload the mod.

## Controls
- **Mod Menu**: Auto-assigned `F5`–`F12` in VIper Launcher **Key Bindings**.
- **Rebindable Actions** (unbound by default): `toggle_band`, `teleport_rusty_anchor`, `toggle_music`, `respawn_band`.

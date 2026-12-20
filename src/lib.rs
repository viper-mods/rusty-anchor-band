//! Rusty Anchor Band (`viper_rusty_anchor_band`) for GTA VI (VIper).
//!
//! Brings the mission-only Rusty Anchor rock band from Day Release (`bil_fun`) into 24/7 free roam
//! at The Rusty Anchor in Key Lento (`KY27B_BAR_1_GFA_BESPOKE`, `(-2246.22, -5274.10, 4.10)`).
//! Automatically yields whenever `bil_fun` or a cutscene is active, cleans up when leaving the bar
//! or on hot-reload/unload, and provides full Mod Menu & Launcher UI controls.

#![cfg_attr(not(test), no_std)]
#![cfg_attr(test, allow(dead_code))]

extern crate alloc;

mod config;
mod data;
mod natives;
mod stage;

#[cfg(not(test))]
mod runtime {
    use alloc::format;
    use alloc::rc::Rc;
    use alloc::string::String;
    use alloc::vec::Vec;
    use core::cell::RefCell;

    use viper::audio::{self, RadioStation};
    use viper::menu::{Event, Menu, MenuHandler, Page, Row};
    use viper::schedule::Flow;
    use viper::{DamageType, EntityKind, Game, Mod, Model, Result, ScriptHandle, Vec3};

    use crate::config::{ModConfig, MAX_BAND_SIZE, MIN_BAND_SIZE};
    use crate::data::{
        bones, prop_models, BIL_FUN_SCRIPT_NAME, BIL_FUN_STAGE1_HASH, RUSTY_ANCHOR_INTERIOR_HASH,
        RUSTY_ANCHOR_POI,
    };
    use crate::natives;
    use crate::stage::{
        build_band_formation, build_stage_props, distance_3d, evaluate_activity,
        resolve_stage_anchor, BandActivity, ObservedProp, StageAnchor, StageSource,
    };

    const PAGE_MAIN: u32 = 0;
    const TICK_INTERVAL_MS: u64 = 500;
    const STAGE_PROP_SCAN_RADIUS_M: f32 = 28.0;

    /// Tracked entity identity `(address, slot)` so we can safely verify liveness & clean up.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    struct EntityKey {
        addr: usize,
        slot: u32,
        kind: EntityKind,
    }

    struct LiveBand {
        anchor: StageAnchor,
        musicians: Vec<EntityKey>,
        props: Vec<EntityKey>,
        emitter_handle: Option<ScriptHandle>,
        emitter_active: bool,
    }

    impl LiveBand {
        fn new(anchor: StageAnchor) -> Self {
            Self {
                anchor,
                musicians: Vec::new(),
                props: Vec::new(),
                emitter_handle: None,
                emitter_active: false,
            }
        }
    }

    struct ModState {
        config: ModConfig,
        activity: BandActivity,
        last_distance_m: f32,
        last_anchor: StageAnchor,
        live: Option<LiveBand>,
        /// Retry counter while ped models are streaming in.
        streaming_pending: bool,
    }

    impl ModState {
        fn new(config: ModConfig) -> Self {
            let last_anchor = StageAnchor {
                pos: config.stage_pos,
                heading: config.stage_heading,
                source: if config.custom_stage {
                    StageSource::CustomPinned
                } else {
                    StageSource::PoiFallback
                },
            };
            Self {
                config,
                activity: BandActivity::OutOfRange,
                last_distance_m: 9999.0,
                last_anchor,
                live: None,
                streaming_pending: false,
            }
        }
    }

    pub fn register(m: &mut Mod) {
        m.author("VIper Community")
            .description("Keeps the Rusty Anchor live rock band playing 24/7 in free roam")
            .url("https://viper-mods.com");

        let mut initial = ModConfig::default();
        initial.apply_lookup(|k| m.setting(k));

        let state = Rc::new(RefCell::new(ModState::new(initial)));

        // Standardized Mod Menu (auto-assigned F5-F12 in Key Bindings; zero hardcoded F-keys).
        m.mod_menu(BandMenu {
            state: Rc::clone(&state),
        });

        // Rebindable quick actions (unbound by default per VIper key binding rules).
        {
            let st = Rc::clone(&state);
            m.unbound_action("toggle_band", move |g| {
                let mut s = st.borrow_mut();
                s.config.enabled = !s.config.enabled;
                save_settings(g, &s.config);
                if !s.config.enabled {
                    teardown_band(g, &mut s);
                    s.activity = BandActivity::Disabled;
                }
                if s.config.notifications {
                    let _ = g.notify(if s.config.enabled {
                        "Rusty Anchor Band: Enabled (24/7 Free Roam)"
                    } else {
                        "Rusty Anchor Band: Disabled"
                    });
                }
                Ok(())
            });
        }
        {
            let st = Rc::clone(&state);
            m.unbound_action("teleport_rusty_anchor", move |g| {
                let s = st.borrow();
                teleport_to_rusty_anchor(g, &s)
            });
        }
        {
            let st = Rc::clone(&state);
            m.unbound_action("toggle_music", move |g| {
                let mut s = st.borrow_mut();
                s.config.emitter_enabled = !s.config.emitter_enabled;
                save_settings(g, &s.config);
                apply_emitter_state(g, &mut s);
                if s.config.notifications {
                    let _ = g.notify(if s.config.emitter_enabled {
                        "Rusty Anchor Stage Music: ON"
                    } else {
                        "Rusty Anchor Stage Music: OFF"
                    });
                }
                Ok(())
            });
        }
        {
            let st = Rc::clone(&state);
            m.unbound_action("respawn_band", move |g| {
                let mut s = st.borrow_mut();
                teardown_band(g, &mut s);
                tick_band(g, &mut s);
                if s.config.notifications {
                    let _ = g.notify("Rusty Anchor Band: Respawned");
                }
                Ok(())
            });
        }

        // Load saved runtime settings and start the 500 ms proximity/lifecycle loop.
        {
            let st = Rc::clone(&state);
            m.on_start(move |g| {
                {
                    let mut s = st.borrow_mut();
                    load_saved_settings(g, &mut s.config);
                }
                let tick_st = Rc::clone(&st);
                g.every(TICK_INTERVAL_MS, move |g| {
                    tick_band(g, &mut tick_st.borrow_mut());
                    Ok(Flow::Continue)
                });
                Ok(())
            });
        }

        // Clean up all spawned musicians, props, and audio emitter on hot reload or unload.
        {
            let st = Rc::clone(&state);
            m.on_unload(move |g| {
                teardown_band(g, &mut st.borrow_mut());
                Ok(())
            });
        }
    }

    fn bil_fun_running(g: &Game<'_>) -> bool {
        let name_hash = viper::hash::joaat(BIL_FUN_SCRIPT_NAME);
        g.script(name_hash).is_some() || g.script(BIL_FUN_STAGE1_HASH).is_some()
    }

    fn interior_origin(g: &Game<'_>) -> Option<[f32; 3]> {
        let interior = g.interior_by_name(RUSTY_ANCHOR_INTERIOR_HASH)?;
        let (pos, _) = interior.location().ok()?;
        Some([pos.x, pos.y, pos.z])
    }

    fn scan_stage_props(g: &Game<'_>, center: [f32; 3]) -> Vec<ObservedProp> {
        let mut out = Vec::new();
        let objs = g.objects_near(Vec3::new(center[0], center[1], center[2]), STAGE_PROP_SCAN_RADIUS_M);
        for obj in objs {
            let Ok(model) = obj.model() else { continue };
            let hash = model.hash();
            if !prop_models::STAGE_ANCHOR_PROPS.contains(&hash) {
                continue;
            }
            let Ok(pos) = obj.position() else { continue };
            let heading = obj.heading().unwrap_or(0.0);
            out.push(ObservedProp {
                model_hash: hash,
                pos: [pos.x, pos.y, pos.z],
                heading,
            });
        }
        out
    }

    fn find_mlo_audio_anchor(g: &Game<'_>, center: [f32; 3]) -> Option<ScriptHandle> {
        let objs = g.objects_near(Vec3::new(center[0], center[1], center[2]), STAGE_PROP_SCAN_RADIUS_M);
        for &preferred in prop_models::AUDIO_EMITTER_PROPS {
            for obj in &objs {
                if obj.model().map(|m| m.hash()).ok() == Some(preferred) {
                    if let Ok(h) = obj.handle() {
                        return Some(h);
                    }
                }
            }
        }
        None
    }

    fn tick_band(g: &Game<'_>, s: &mut ModState) {
        let Ok(player) = g.player() else {
            return;
        };
        let Ok(ppos) = player.position() else {
            return;
        };
        let ppos_arr = [ppos.x, ppos.y, ppos.z];

        let int_origin = interior_origin(g);
        let rough_center = if s.config.custom_stage {
            s.config.stage_pos
        } else {
            int_origin.unwrap_or(RUSTY_ANCHOR_POI)
        };

        let dist = distance_3d(ppos_arr, rough_center);
        s.last_distance_m = dist;

        let bil_active = bil_fun_running(g);
        let cut_active = g.cutscene_active();
        let currently_spawned = s.live.is_some();

        let next_activity = evaluate_activity(
            &s.config,
            currently_spawned,
            dist,
            bil_active,
            cut_active,
        );
        s.activity = next_activity;

        if !next_activity.should_spawn() {
            if s.live.is_some() {
                teardown_band(g, s);
            }
            s.streaming_pending = false;
            return;
        }

        // If already spawned, verify all musicians are still alive; respawn if any were culled.
        if let Some(ref live) = s.live {
            let expected = s.config.band_size as usize;
            let alive_count = count_alive(g, &live.musicians);
            if alive_count == expected && !s.streaming_pending {
                // Keep emitter synchronized if settings changed.
                apply_emitter_state(g, s);
                return;
            }
            // Partial or culled band: rebuild cleanly.
            teardown_band(g, s);
        }

        // Resolve exact stage anchor using live MLO stage props when available.
        let observed = scan_stage_props(g, rough_center);
        let anchor = resolve_stage_anchor(&s.config, int_origin, &observed);
        s.last_anchor = anchor;

        spawn_band(g, s, anchor, &observed);
    }

    fn count_alive(g: &Game<'_>, keys: &[EntityKey]) -> usize {
        let mut alive = 0usize;
        for &k in keys {
            let still_live = g
                .entities_near(k.kind, Vec3::new(RUSTY_ANCHOR_POI[0], RUSTY_ANCHOR_POI[1], RUSTY_ANCHOR_POI[2]), 120.0)
                .map(|list| list.iter().any(|e| e.address() == k.addr && e.slot() == k.slot && e.is_alive()))
                .unwrap_or(false);
            if still_live {
                alive += 1;
            }
        }
        alive
    }

    fn spawn_band(g: &Game<'_>, s: &mut ModState, anchor: StageAnchor, observed: &[ObservedProp]) {
        let formation = build_band_formation(anchor, s.config.band_size);
        let mut live = LiveBand::new(anchor);
        let mut any_streaming = false;

        for slot in &formation {
            let pos = Vec3::new(slot.pos[0], slot.pos[1], slot.pos[2]);
            let primary = Model::from_hash(slot.role.primary_model());
            let ped = match g.spawn_ped(primary, pos, slot.heading) {
                Ok(p) => Some(p),
                Err(viper::Error::ModelStreaming) => {
                    any_streaming = true;
                    None
                }
                Err(_) => {
                    // Fallback to `s_m_x_kl_musicianrock_00` if alternate model unavailable.
                    let fb = Model::from_hash(slot.role.fallback_model());
                    match g.spawn_ped(fb, pos, slot.heading) {
                        Ok(p) => Some(p),
                        Err(viper::Error::ModelStreaming) => {
                            any_streaming = true;
                            None
                        }
                        Err(_) => None,
                    }
                }
            };

            let Some(ped) = ped else { continue };

            // Protect stage musicians from ambient panic, gunfire, or despawn drift.
            for dmg in DamageType::all() {
                let _ = ped.set_proof(dmg, true);
            }
            let _ = ped.stand_still(None);

            if let Ok(ped_h) = ped.handle() {
                natives::set_blocking_non_temp_events(g, ped_h, true);
                natives::freeze_entity(g, ped_h, true);

                // Best-effort: attach electric guitar if prop model is loaded in memory.
                if s.config.spawn_props {
                    if let Some(guitar_hash) = slot.role.attached_guitar_model() {
                        if let Ok(guitar) = g.spawn_object(Model::from_hash(guitar_hash), pos, slot.heading) {
                            if let Ok(g_h) = guitar.handle() {
                                let bone = natives::get_ped_bone_index(g, ped_h, bones::SKEL_SPINE3)
                                    .unwrap_or(0);
                                let _ = natives::attach_entity_to_entity(
                                    g,
                                    g_h,
                                    ped_h,
                                    bone,
                                    Vec3::new(0.08, 0.22, -0.05),
                                    Vec3::new(15.0, -35.0, 95.0),
                                );
                            }
                            live.props.push(EntityKey {
                                addr: guitar.entity().address(),
                                slot: guitar.entity().slot(),
                                kind: EntityKind::Object,
                            });
                        }
                    }
                }

                // Fallback emitter host if no MLO speaker/amp object is present.
                if live.emitter_handle.is_none() {
                    live.emitter_handle = Some(ped_h);
                }
            }

            live.musicians.push(EntityKey {
                addr: ped.entity().address(),
                slot: ped.entity().slot(),
                kind: EntityKind::Ped,
            });
        }

        // Best-effort stage props (mic stand, drum kit, amp, stage speaker) if loaded & not already in MLO.
        if s.config.spawn_props {
            for pslot in build_stage_props(anchor, observed) {
                let pos = Vec3::new(pslot.pos[0], pslot.pos[1], pslot.pos[2]);
                if let Ok(obj) = g.spawn_object_on_ground(Model::from_hash(pslot.model_hash), pos, pslot.heading) {
                    if let Ok(oh) = obj.handle() {
                        natives::freeze_entity(g, oh, true);
                        if pslot.model_hash == prop_models::SPEAKER_STAGE_01A
                            || pslot.model_hash == prop_models::GUITAR_AMP_02A
                        {
                            live.emitter_handle = Some(oh);
                        }
                    }
                    live.props.push(EntityKey {
                        addr: obj.entity().address(),
                        slot: obj.entity().slot(),
                        kind: EntityKind::Object,
                    });
                }
            }
        }

        // Prefer a real MLO stage speaker/amp as the radio emitter anchor when available.
        if let Some(mlo_anchor) = find_mlo_audio_anchor(g, anchor.pos) {
            live.emitter_handle = Some(mlo_anchor);
        }

        s.streaming_pending = any_streaming;
        if !live.musicians.is_empty() {
            viper::log!(
                "rusty-anchor-band: spawned {} musician(s), {} prop(s) at ({:.1}, {:.1}, {:.1}) [{}]",
                live.musicians.len(),
                live.props.len(),
                anchor.pos[0],
                anchor.pos[1],
                anchor.pos[2],
                anchor.source.label()
            );
            s.live = Some(live);
            apply_emitter_state(g, s);
        }
    }

    fn resolve_station_hash(g: &Game<'_>, index: u16) -> Option<u32> {
        let stations: Vec<RadioStation> = audio::radio_stations(g);
        if stations.is_empty() {
            return None;
        }
        let idx = (index as usize) % stations.len();
        Some(stations[idx].hash())
    }

    fn apply_emitter_state(g: &Game<'_>, s: &mut ModState) {
        let station_hash = if s.config.emitter_enabled {
            resolve_station_hash(g, s.config.station_index)
        } else {
            None
        };
        let vol = s.config.emitter_volume_norm();
        let enabled = s.config.emitter_enabled;

        if let Some(ref mut live) = s.live {
            if let Some(h) = live.emitter_handle {
                natives::configure_stage_emitter(g, h, enabled, station_hash, vol);
                live.emitter_active = enabled;
            }
        }
    }

    fn teardown_band(g: &Game<'_>, s: &mut ModState) {
        let Some(live) = s.live.take() else { return };

        if live.emitter_active {
            if let Some(h) = live.emitter_handle {
                natives::configure_stage_emitter(g, h, false, None, 0.0);
            }
        }

        let center = Vec3::new(live.anchor.pos[0], live.anchor.pos[1], live.anchor.pos[2]);

        // Detach & delete spawned props first.
        if let Ok(objs) = g.entities_near(EntityKind::Object, center, 150.0) {
            for e in objs {
                if live.props.iter().any(|k| k.addr == e.address() && k.slot == e.slot()) {
                    if let Ok(h) = e.handle() {
                        natives::detach_entity(g, h);
                    }
                    let _ = e.delete();
                }
            }
        }

        // Delete spawned musicians.
        if let Ok(peds) = g.entities_near(EntityKind::Ped, center, 150.0) {
            for e in peds {
                if live.musicians.iter().any(|k| k.addr == e.address() && k.slot == e.slot()) {
                    let _ = e.delete();
                }
            }
        }

        viper::log!("rusty-anchor-band: band torn down cleanly");
    }

    fn teleport_to_rusty_anchor(g: &Game<'_>, s: &ModState) -> Result<()> {
        let dst = if s.config.custom_stage {
            Vec3::new(s.config.stage_pos[0], s.config.stage_pos[1], s.config.stage_pos[2])
        } else {
            Vec3::new(RUSTY_ANCHOR_POI[0], RUSTY_ANCHOR_POI[1], RUSTY_ANCHOR_POI[2])
        };
        g.player()?.teleport_to_spot(dst)?;
        if s.config.notifications {
            let _ = g.notify("Teleported to The Rusty Anchor (Key Lento)");
        }
        Ok(())
    }

    fn load_saved_settings(g: &Game<'_>, cfg: &mut ModConfig) {
        let st = g.settings();
        if let Some(v) = st.get_bool("enabled") {
            cfg.enabled = v;
        }
        if let Some(v) = st.get_i64("band_size") {
            cfg.band_size = v.clamp(MIN_BAND_SIZE as i64, MAX_BAND_SIZE as i64) as u8;
        }
        if let Some(v) = st.get_bool("emitter_enabled") {
            cfg.emitter_enabled = v;
        }
        if let Some(v) = st.get_i64("emitter_volume") {
            cfg.emitter_volume = v.clamp(0, 100) as u8;
        }
        if let Some(v) = st.get_i64("station_index") {
            cfg.station_index = v.clamp(0, 255) as u16;
        }
        if let Some(v) = st.get_bool("spawn_props") {
            cfg.spawn_props = v;
        }
        if let Some(v) = st.get_bool("custom_stage") {
            cfg.custom_stage = v;
        }
        if let Some(v) = st.get_f32("stage_x") {
            cfg.stage_pos[0] = v;
        }
        if let Some(v) = st.get_f32("stage_y") {
            cfg.stage_pos[1] = v;
        }
        if let Some(v) = st.get_f32("stage_z") {
            cfg.stage_pos[2] = v;
        }
        if let Some(v) = st.get_f32("stage_heading") {
            cfg.stage_heading = v;
        }
        if let Some(v) = st.get_bool("notifications") {
            cfg.notifications = v;
        }
        cfg.normalize();
    }

    fn save_settings(g: &Game<'_>, cfg: &ModConfig) {
        let st = g.settings();
        let _ = st.set("enabled", cfg.enabled);
        let _ = st.set("band_size", cfg.band_size as i64);
        let _ = st.set("emitter_enabled", cfg.emitter_enabled);
        let _ = st.set("emitter_volume", cfg.emitter_volume as i64);
        let _ = st.set("station_index", cfg.station_index as i64);
        let _ = st.set("spawn_props", cfg.spawn_props);
        let _ = st.set("custom_stage", cfg.custom_stage);
        let _ = st.set("stage_x", cfg.stage_pos[0] as f64);
        let _ = st.set("stage_y", cfg.stage_pos[1] as f64);
        let _ = st.set("stage_z", cfg.stage_pos[2] as f64);
        let _ = st.set("stage_heading", cfg.stage_heading as f64);
        let _ = st.set("notifications", cfg.notifications);
        let _ = st.save();
    }

    // -----------------------------------------------------------------------------------------
    // Mod Menu
    // -----------------------------------------------------------------------------------------

    struct BandMenu {
        state: Rc<RefCell<ModState>>,
    }

    impl MenuHandler for BandMenu {
        fn open(&mut self, g: &Game<'_>) -> Result<Page> {
            Ok(Page::new(PAGE_MAIN, "Rusty Anchor Band", self.build_main_rows(g)))
        }

        fn event(&mut self, g: &Game<'_>, menu: &mut Menu, event: Event) -> Result<()> {
            let mut refresh = false;
            match event {
                Event::Toggled {
                    page: PAGE_MAIN,
                    row,
                    on,
                } => {
                    let id = menu.row_id_of(PAGE_MAIN, row);
                    let mut s = self.state.borrow_mut();
                    match id {
                        Some("enabled") => {
                            s.config.enabled = on;
                            save_settings(g, &s.config);
                            if !on {
                                teardown_band(g, &mut s);
                                s.activity = BandActivity::Disabled;
                            } else {
                                tick_band(g, &mut s);
                            }
                            refresh = true;
                        }
                        Some("emitter_enabled") => {
                            s.config.emitter_enabled = on;
                            save_settings(g, &s.config);
                            apply_emitter_state(g, &mut s);
                            refresh = true;
                        }
                        Some("spawn_props") => {
                            s.config.spawn_props = on;
                            save_settings(g, &s.config);
                            teardown_band(g, &mut s);
                            tick_band(g, &mut s);
                            refresh = true;
                        }
                        _ => {}
                    }
                }
                Event::Changed {
                    page: PAGE_MAIN,
                    row_id,
                    value,
                    ..
                } => {
                    match row_id {
                        Some("band_size") => {
                            if let Some(v) = value.as_i64() {
                                let mut s = self.state.borrow_mut();
                                let next = v.clamp(MIN_BAND_SIZE as i64, MAX_BAND_SIZE as i64) as u8;
                                if next != s.config.band_size {
                                    s.config.band_size = next;
                                    save_settings(g, &s.config);
                                    teardown_band(g, &mut s);
                                    tick_band(g, &mut s);
                                    refresh = true;
                                }
                            }
                        }
                        Some("emitter_volume") => {
                            if let Some(v) = value.as_i64() {
                                let mut s = self.state.borrow_mut();
                                s.config.emitter_volume = v.clamp(0, 100) as u8;
                                save_settings(g, &s.config);
                                apply_emitter_state(g, &mut s);
                            }
                        }
                        _ => {}
                    }
                }
                Event::Selected {
                    page: PAGE_MAIN,
                    row,
                } => {
                    let id = menu.row_id_of(PAGE_MAIN, row);
                    match id {
                        Some("teleport") => {
                            let s = self.state.borrow();
                            teleport_to_rusty_anchor(g, &s)?;
                            refresh = true;
                        }
                        Some("station") => {
                            let count = audio::radio_stations(g).len().max(1);
                            let mut s = self.state.borrow_mut();
                            s.config.station_index =
                                ((s.config.station_index as usize + 1) % count) as u16;
                            save_settings(g, &s.config);
                            apply_emitter_state(g, &mut s);
                            refresh = true;
                        }
                        Some("snap_stage") => {
                            let me = g.player()?;
                            let pos = me.position()?;
                            let heading = me.heading().unwrap_or(0.0);
                            let mut s = self.state.borrow_mut();
                            s.config.custom_stage = true;
                            s.config.stage_pos = [pos.x, pos.y, pos.z];
                            s.config.stage_heading = heading;
                            save_settings(g, &s.config);
                            teardown_band(g, &mut s);
                            tick_band(g, &mut s);
                            if s.config.notifications {
                                let _ = g.notify("Rusty Anchor Stage pinned to your position");
                            }
                            refresh = true;
                        }
                        Some("reset_stage") => {
                            let mut s = self.state.borrow_mut();
                            s.config.custom_stage = false;
                            s.config.stage_pos = RUSTY_ANCHOR_POI;
                            s.config.stage_heading = 0.0;
                            save_settings(g, &s.config);
                            teardown_band(g, &mut s);
                            tick_band(g, &mut s);
                            if s.config.notifications {
                                let _ = g.notify("Rusty Anchor Stage reset to Auto-Detect");
                            }
                            refresh = true;
                        }
                        Some("respawn") => {
                            let mut s = self.state.borrow_mut();
                            teardown_band(g, &mut s);
                            tick_band(g, &mut s);
                            refresh = true;
                        }
                        _ => {}
                    }
                }
                _ => {}
            }

            if refresh {
                let rows = self.build_main_rows(g);
                if let Some(p) = menu.page_mut() {
                    p.set_rows(rows);
                }
            }
            Ok(())
        }
    }

    impl BandMenu {
        fn build_main_rows(&self, g: &Game<'_>) -> Vec<Row> {
            let s = self.state.borrow();
            let stations = audio::radio_stations(g);
            let station_label: String = if stations.is_empty() {
                String::from("None")
            } else {
                let idx = (s.config.station_index as usize) % stations.len();
                format!("#{} ({:#010X})", idx + 1, stations[idx].hash())
            };

            let status_value = format!(
                "{} ({:.0} m)",
                s.activity.label(),
                s.last_distance_m
            );

            let stage_desc = format!(
                "Source: {} | ({:.1}, {:.1}, {:.1})",
                s.last_anchor.source.label(),
                s.last_anchor.pos[0],
                s.last_anchor.pos[1],
                s.last_anchor.pos[2]
            );

            alloc::vec![
                Row::toggle("Band Enabled (24/7)", s.config.enabled)
                    .id("enabled")
                    .description("Keep the Rusty Anchor rock band playing in free roam. Automatically yields during Day Release (bil_fun) and cutscenes."),
                Row::action("Live Status")
                    .id("status")
                    .detail(status_value)
                    .description(stage_desc),
                Row::action("Teleport to The Rusty Anchor")
                    .id("teleport")
                    .detail("Key Lento")
                    .description("Warp directly to The Rusty Anchor in Key Lento (-2246.2, -5274.1, 4.1)."),
                Row::int(
                    "Band Size",
                    s.config.band_size as i64,
                    MIN_BAND_SIZE as i64,
                    MAX_BAND_SIZE as i64,
                    1,
                )
                .id("band_size")
                .description("Choose 1–4 musicians on stage (Lead Guitar/Vocals, Rhythm Guitar, Drummer, Stage Guitar #2)."),
                Row::toggle("Stage Music Emitter", s.config.emitter_enabled)
                    .id("emitter_enabled")
                    .description("Play live radio audio from the Rusty Anchor stage speaker/amp emitter."),
                Row::action("Cycle Stage Radio Station")
                    .id("station")
                    .detail(station_label)
                    .description("Cycle unlocked GTA VI radio stations played through the Rusty Anchor stage emitter."),
                Row::int("Stage Music Volume (%)", s.config.emitter_volume as i64, 0, 100, 10)
                    .id("emitter_volume")
                    .description("Adjust the Rusty Anchor stage audio emitter volume (0%–100%)."),
                Row::toggle("Stage Props & Instruments", s.config.spawn_props)
                    .id("spawn_props")
                    .description("Best-effort attach electric guitars & place missing stage props (mic stand, drum kit, amp, speaker) when loaded."),
                Row::action("Snap Stage to My Position")
                    .id("snap_stage")
                    .description("Pin the band stage center & facing direction to your exact current spot inside The Rusty Anchor."),
                Row::action("Reset Stage to Auto-Detect")
                    .id("reset_stage")
                    .description("Use automatic KY27B_BAR_1_GFA_BESPOKE interior & live MLO stage prop detection."),
                Row::action("Respawn Band Now")
                    .id("respawn")
                    .description("Cleanly despawn and respawn the band & stage emitter immediately."),
            ]
        }
    }
}

#[cfg(not(test))]
viper::register!(runtime::register);

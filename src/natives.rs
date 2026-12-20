//! Verified GTA VI (`1.0.2.1`) native wrappers for stage ped stability, instrument attachment,
//! and stage radio audio emitter control.

#![cfg(not(test))]

use viper::commands::Args;
use viper::{Game, ScriptHandle, Vec3};

use crate::data::native_hashes;

/// Freezes or unfreezes an entity's position (`ENTITY::FREEZE_ENTITY_POSITION`).
pub fn freeze_entity(g: &Game<'_>, entity: ScriptHandle, freeze: bool) {
    let mut a = Args::new();
    a.handle(entity).bool(freeze);
    // SAFETY: verified 1.0.2.1 layout `(Entity:2, toggle:1) -> 0` (matches `viper::landing`).
    unsafe {
        let _ = g.call_by_hash(native_hashes::FREEZE_ENTITY_POSITION, &a, 0);
    }
}

/// Prevents ambient/non-temporary events from making stage musicians flee (`PED::SET_BLOCKING_OF_NON_TEMPORARY_EVENTS`).
pub fn set_blocking_non_temp_events(g: &Game<'_>, ped: ScriptHandle, block: bool) {
    let mut a = Args::new();
    a.handle(ped).bool(block);
    // SAFETY: verified 1.0.2.1 RVA `0x04BD_5CB0` `(Ped:2, toggle:1) -> 0`.
    unsafe {
        let _ = g.call_by_hash(native_hashes::SET_BLOCKING_OF_NON_TEMPORARY_EVENTS, &a, 0);
    }
}

/// Resolves a ped's bone index from a RAGE bone ID (`PED::GET_PED_BONE_INDEX`).
pub fn get_ped_bone_index(g: &Game<'_>, ped: ScriptHandle, bone_id: i32) -> Option<i32> {
    let mut a = Args::new();
    a.handle(ped).i32(bone_id);
    // SAFETY: verified 1.0.2.1 RVA `0x04BC_BFF0` `(Ped:2, boneId:1) -> i32`.
    let idx = unsafe { g.call_by_hash(native_hashes::GET_PED_BONE_INDEX, &a, 1) }?.i32();
    (idx >= 0).then_some(idx)
}

/// Attaches an instrument prop to a musician's bone (`ENTITY::ATTACH_ENTITY_TO_ENTITY`).
pub fn attach_entity_to_entity(
    g: &Game<'_>,
    entity: ScriptHandle,
    target: ScriptHandle,
    bone_idx: i32,
    pos_offset: Vec3,
    rot_deg: Vec3,
) -> bool {
    let mut a = Args::new();
    // Verified 14-slot layout (matches `dual-wield` and `driveby-any-weapon`):
    // (entity1:2, entity2:2, boneIndex:1, pos:2, rotDeg:2,
    //  useSoftPinning:1, collision:1, isPed:1, fixedRot:1, rotationOrder:1)
    a.handle(entity)
        .handle(target)
        .i32(bone_idx)
        .vec3(pos_offset)
        .vec3(rot_deg)
        .bool(false)
        .bool(false)
        .bool(false)
        .bool(true)
        .i32(2);
    // SAFETY: verified 1.0.2.1 `ATTACH_ENTITY_TO_ENTITY` (`0x54F8_6920_9464_42C7`) 14-slot layout.
    unsafe { g.call_by_hash(native_hashes::ATTACH_ENTITY_TO_ENTITY, &a, 0) }.is_some()
}

/// Detaches a previously attached instrument prop (`ENTITY::DETACH_ENTITY`).
pub fn detach_entity(g: &Game<'_>, entity: ScriptHandle) {
    let mut a = Args::new();
    a.handle(entity).bool(false).bool(false);
    // SAFETY: verified 1.0.2.1 `DETACH_ENTITY` (`0x4071_352C_9B32_1629`).
    unsafe {
        let _ = g.call_by_hash(native_hashes::DETACH_ENTITY, &a, 0);
    }
}

/// Enables or disables the stage radio emitter on an entity (`AUDIO::_SET_ENTITY_AUDIO_EMITTER_ENABLED`
/// + `AUDIO::_TURN_ENTITY_RADIO_ON/OFF` + `_CHANGE_ENTITY_RADIO_STATION` + `_SET_ENTITY_RADIO_VOLUME`).
pub fn configure_stage_emitter(
    g: &Game<'_>,
    entity: ScriptHandle,
    enabled: bool,
    station_hash: Option<u32>,
    volume_norm: f32,
) {
    let mut en = Args::new();
    en.handle(entity).bool(enabled);
    // SAFETY: verified 1.0.2.1 RVA `0x04BF_8930` `(Entity:2, enabled:1) -> 0`.
    unsafe {
        let _ = g.call_by_hash(native_hashes::SET_ENTITY_AUDIO_EMITTER_ENABLED, &en, 0);
    }

    if enabled {
        let mut on = Args::new();
        on.handle(entity);
        // SAFETY: verified 1.0.2.1 RVA `0x04BF_A5C0` `(Entity:2) -> 0`.
        unsafe {
            let _ = g.call_by_hash(native_hashes::TURN_ENTITY_RADIO_ON, &on, 0);
        }

        if let Some(hash) = station_hash {
            let mut st = Args::new();
            st.handle(entity).u32(hash);
            // SAFETY: verified 1.0.2.1 RVA `0x04BF_27C0` `(Entity:2, stationHash:1) -> 0`.
            unsafe {
                let _ = g.call_by_hash(native_hashes::CHANGE_ENTITY_RADIO_STATION, &st, 0);
            }
        }

        let mut vol = Args::new();
        vol.handle(entity).f32(volume_norm.clamp(0.0, 1.0));
        // SAFETY: verified 1.0.2.1 RVA `0x04BF_8A10` `(Entity:2, volume:1) -> 0`.
        unsafe {
            let _ = g.call_by_hash(native_hashes::SET_ENTITY_RADIO_VOLUME, &vol, 0);
        }
    } else {
        let mut off = Args::new();
        off.handle(entity);
        // SAFETY: verified 1.0.2.1 `AUDIO::_TURN_ENTITY_RADIO_OFF` `(Entity:2) -> 0`.
        unsafe {
            let _ = g.call_by_hash(native_hashes::TURN_ENTITY_RADIO_OFF, &off, 0);
        }
    }
}

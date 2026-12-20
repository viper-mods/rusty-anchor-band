//! Verified GTA VI (`1.0.2.1`) constants for The Rusty Anchor (`KY27B_BAR_1_GFA_BESPOKE`),
//! `bil_fun` ("Day Release") mission guard, band ped models, instrument props, and native hashes.

/// Verified POI coordinates for The Rusty Anchor in Key Lento (`pois.rs` / `phone.rs`).
pub const RUSTY_ANCHOR_POI: [f32; 3] = [-2246.22, -5274.10, 4.10];

/// Verified `CInteriorProxy` archetype hash for The Rusty Anchor (`KY27B_BAR_1_GFA_BESPOKE`).
pub const RUSTY_ANCHOR_INTERIOR_HASH: u64 = 0xD201_E42A_94E5_651A;

/// Verified `bil_fun` ("Day Release") mission script stage-1 hash (`story.rs`).
pub const BIL_FUN_STAGE1_HASH: u32 = 0x8759_6796;

/// Verified `bil_fun` ("Day Release") script name (hashed via JOAAT at runtime).
pub const BIL_FUN_SCRIPT_NAME: &str = "bil_fun";

/// Verified GTA VI `1.0.2.1` ped model hashes (`peds.rs`).
pub mod ped_models {
    /// `s_m_x_kl_musicianrock_00` — Key Lento rock musician.
    pub const KL_MUSICIAN_ROCK: u64 = 0x343C_CAE3_93B7_3843;
    /// `cs_tub_drummer` — Drummer ped model.
    pub const TUB_DRUMMER: u64 = 0x5D4C_C92C_FF53_0693;
}

/// Verified GTA VI `1.0.2.1` musical instrument & stage prop hashes (`props.rs`).
pub mod prop_models {
    pub const DRUM_KIT_01A: u64 = 0x21D0_4418_ACC5_300D;
    pub const DRUM_STICK_01A: u64 = 0xC58D_9680_9D1C_8745;
    pub const MIC_STAND_01A: u64 = 0x1F95_8572_7E69_B211;
    pub const MIC_STAND_02A: u64 = 0x4FC3_5017_00B2_47D7;
    pub const PIANO_KEYBOARD_02A: u64 = 0x37DC_FCA9_18E8_6E77;
    pub const SPEAKER_STAGE_01A: u64 = 0x5FBF_AF56_25BA_E5BD;
    pub const SPEAKER_STAGE_01C: u64 = 0x60D9_60E0_33DD_1A7A;
    pub const GUITAR_AMP_02A: u64 = 0xF93D_F6C3_A081_6EE5;
    pub const GUITAR_ELECTRIC_01A: u64 = 0x05A8_1824_19F3_6CC0;
    pub const GUITAR_ELECTRIC_02A: u64 = 0x1BD4_CCDD_0F5D_445E;
    pub const LIGHT_STAGE_01A: u64 = 0xEBB8_1FCE_0930_B766;
    pub const LIGHT_STAGE_02A: u64 = 0xDFDA_1366_C4F0_A6A7;
    pub const ANALOGUE_MIXER_01A: u64 = 0x3F53_57C4_3C35_9065;

    /// Stage equipment props searched inside `KY27B_BAR_1_GFA_BESPOKE` to auto-locate the stage.
    /// Ordered with primary stage-center anchors first.
    pub const STAGE_ANCHOR_PROPS: &[u64] = &[
        DRUM_KIT_01A,
        MIC_STAND_01A,
        MIC_STAND_02A,
        SPEAKER_STAGE_01A,
        SPEAKER_STAGE_01C,
        GUITAR_AMP_02A,
        PIANO_KEYBOARD_02A,
        LIGHT_STAGE_01A,
        LIGHT_STAGE_02A,
        ANALOGUE_MIXER_01A,
    ];

    /// Speaker/amp props preferred as the stage audio emitter anchor if present in the MLO.
    pub const AUDIO_EMITTER_PROPS: &[u64] = &[
        SPEAKER_STAGE_01A,
        SPEAKER_STAGE_01C,
        GUITAR_AMP_02A,
        DRUM_KIT_01A,
        MIC_STAND_01A,
    ];
}

/// Verified RAGE skeleton bone IDs.
pub mod bones {
    /// `SKEL_Spine3` — upper torso anchor for slung electric guitars.
    pub const SKEL_SPINE3: i32 = 0x60F2;
}

/// Verified GTA VI `1.0.2.1` native command hashes (`profiles/natives.1.0.2.1.json`).
pub mod native_hashes {
    /// `ENTITY::FREEZE_ENTITY_POSITION` (RVA `0x03C0_8A00` / verified in `viper::landing`)
    pub const FREEZE_ENTITY_POSITION: u64 = 0x294E_68AB_8261_0485;
    /// `ENTITY::ATTACH_ENTITY_TO_ENTITY` (14-slot layout, verified in `dual-wield` & `driveby-any-weapon`)
    pub const ATTACH_ENTITY_TO_ENTITY: u64 = 0x54F8_6920_9464_42C7;
    /// `ENTITY::DETACH_ENTITY` (verified in `dual-wield`)
    pub const DETACH_ENTITY: u64 = 0x4071_352C_9B32_1629;
    /// `PED::GET_PED_BONE_INDEX` (RVA `0x04BC_BFF0`)
    pub const GET_PED_BONE_INDEX: u64 = 0x41A5_51CE_C0BD_72F7;
    /// `PED::SET_BLOCKING_OF_NON_TEMPORARY_EVENTS` (RVA `0x04BD_5CB0`)
    pub const SET_BLOCKING_OF_NON_TEMPORARY_EVENTS: u64 = 0x9268_240B_6075_56B2;
    /// `AUDIO::_SET_ENTITY_AUDIO_EMITTER_ENABLED` (RVA `0x04BF_8930`)
    pub const SET_ENTITY_AUDIO_EMITTER_ENABLED: u64 = 0x8A6F_13E7_CB15_38E6;
    /// `AUDIO::_TURN_ENTITY_RADIO_ON` (RVA `0x04BF_A5C0`)
    pub const TURN_ENTITY_RADIO_ON: u64 = 0x31B0_1D2D_A84E_FE7B;
    /// `AUDIO::_TURN_ENTITY_RADIO_OFF`
    pub const TURN_ENTITY_RADIO_OFF: u64 = 0xE762_788D_9217_7600;
    /// `AUDIO::_CHANGE_ENTITY_RADIO_STATION` (RVA `0x04BF_27C0`)
    pub const CHANGE_ENTITY_RADIO_STATION: u64 = 0xBB47_85FF_35F1_69D8;
    /// `AUDIO::_SET_ENTITY_RADIO_VOLUME` (RVA `0x04BF_8A10`)
    pub const SET_ENTITY_RADIO_VOLUME: u64 = 0x3ABE_57D5_95F9_AD3F;
}

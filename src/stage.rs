//! Stage anchor resolution, proximity hysteresis, mission yield logic, and 3D band formation math.
//! Pure `no_std` logic — fully unit-tested on the host without needing the game runtime.

use alloc::vec::Vec;

use crate::config::ModConfig;
use crate::data::{ped_models, prop_models, RUSTY_ANCHOR_POI};

/// Where the resolved Rusty Anchor stage origin came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StageSource {
    /// Player-pinned stage via "Snap Stage to My Position" or TOML `custom_stage = true`.
    CustomPinned,
    /// Auto-detected from live stage equipment props inside `KY27B_BAR_1_GFA_BESPOKE`.
    LiveStageProps,
    /// `KY27B_BAR_1_GFA_BESPOKE` interior origin (`Interior::location`).
    InteriorOrigin,
    /// Verified Rusty Anchor POI fallback (`(-2246.22, -5274.10, 4.10)`).
    PoiFallback,
}

impl StageSource {
    pub fn label(self) -> &'static str {
        match self {
            StageSource::CustomPinned => "Custom Pinned",
            StageSource::LiveStageProps => "Live MLO Stage Props",
            StageSource::InteriorOrigin => "Interior Origin",
            StageSource::PoiFallback => "Rusty Anchor POI",
        }
    }
}

/// Resolved world-space stage center and crowd-facing heading (radians, GTA heading convention:
/// `forward = (-sin(h), cos(h), 0)`, `right = (cos(h), sin(h), 0)`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StageAnchor {
    pub pos: [f32; 3],
    pub heading: f32,
    pub source: StageSource,
}

/// A live stage prop discovered inside The Rusty Anchor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ObservedProp {
    pub model_hash: u64,
    pub pos: [f32; 3],
    pub heading: f32,
}

/// Resolves the best stage center & heading from available live data.
pub fn resolve_stage_anchor(
    cfg: &ModConfig,
    interior_origin: Option<[f32; 3]>,
    observed_props: &[ObservedProp],
) -> StageAnchor {
    if cfg.custom_stage {
        return StageAnchor {
            pos: cfg.stage_pos,
            heading: cfg.stage_heading,
            source: StageSource::CustomPinned,
        };
    }

    // Prefer a live Drum Kit or Mic Stand or Stage Speaker inside the interior.
    let mut primary: Option<ObservedProp> = None;
    let mut sum = [0.0f32; 3];
    let mut count = 0u32;

    for prop in observed_props {
        if !prop_models::STAGE_ANCHOR_PROPS.contains(&prop.model_hash) {
            continue;
        }
        sum[0] += prop.pos[0];
        sum[1] += prop.pos[1];
        sum[2] += prop.pos[2];
        count += 1;

        if primary.is_none()
            || prop.model_hash == prop_models::DRUM_KIT_01A
            || (prop.model_hash == prop_models::MIC_STAND_01A
                && primary.map(|p| p.model_hash) != Some(prop_models::DRUM_KIT_01A))
        {
            primary = Some(*prop);
        }
    }

    if count > 0 {
        let inv = 1.0 / (count as f32);
        let center = [sum[0] * inv, sum[1] * inv, sum[2] * inv];
        let heading = primary.map(|p| p.heading).unwrap_or(cfg.stage_heading);
        return StageAnchor {
            pos: center,
            heading,
            source: StageSource::LiveStageProps,
        };
    }

    if let Some(origin) = interior_origin {
        return StageAnchor {
            pos: origin,
            heading: cfg.stage_heading,
            source: StageSource::InteriorOrigin,
        };
    }

    StageAnchor {
        pos: RUSTY_ANCHOR_POI,
        heading: cfg.stage_heading,
        source: StageSource::PoiFallback,
    }
}

/// Reason why the free-roam band is currently active or dormant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BandActivity {
    Active,
    Disabled,
    YieldedToMission,
    YieldedToCutscene,
    OutOfRange,
}

impl BandActivity {
    pub fn label(self) -> &'static str {
        match self {
            BandActivity::Active => "Playing on Stage",
            BandActivity::Disabled => "Disabled",
            BandActivity::YieldedToMission => "Yielded to Day Release (bil_fun)",
            BandActivity::YieldedToCutscene => "Paused (Cutscene)",
            BandActivity::OutOfRange => "Dormant (Away from Rusty Anchor)",
        }
    }

    pub fn should_spawn(self) -> bool {
        self == BandActivity::Active
    }
}

/// Evaluates whether the free-roam band should be active, using spawn/despawn hysteresis
/// and yielding immediately whenever `bil_fun` ("Day Release") or a cutscene is active.
pub fn evaluate_activity(
    cfg: &ModConfig,
    currently_spawned: bool,
    distance_m: f32,
    bil_fun_active: bool,
    cutscene_active: bool,
) -> BandActivity {
    if !cfg.enabled {
        return BandActivity::Disabled;
    }
    if bil_fun_active {
        return BandActivity::YieldedToMission;
    }
    if cutscene_active {
        return BandActivity::YieldedToCutscene;
    }
    if !distance_m.is_finite() {
        return BandActivity::OutOfRange;
    }
    let threshold = if currently_spawned {
        cfg.despawn_radius
    } else {
        cfg.spawn_radius
    };
    if distance_m <= threshold {
        BandActivity::Active
    } else {
        BandActivity::OutOfRange
    }
}

/// 3D Euclidean distance between two positions.
pub fn distance_3d(a: [f32; 3], b: [f32; 3]) -> f32 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    libm_sqrt(dx * dx + dy * dy + dz * dz)
}

/// Role of a musician in the Rusty Anchor band.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BandRole {
    LeadVocalGuitar,
    RhythmGuitar,
    Drummer,
    StageGuitarTwo,
}

impl BandRole {
    pub fn primary_model(self) -> u64 {
        match self {
            BandRole::Drummer => ped_models::TUB_DRUMMER,
            _ => ped_models::KL_MUSICIAN_ROCK,
        }
    }

    pub fn fallback_model(self) -> u64 {
        ped_models::KL_MUSICIAN_ROCK
    }

    pub fn attached_guitar_model(self) -> Option<u64> {
        match self {
            BandRole::LeadVocalGuitar => Some(prop_models::GUITAR_ELECTRIC_01A),
            BandRole::RhythmGuitar | BandRole::StageGuitarTwo => {
                Some(prop_models::GUITAR_ELECTRIC_02A)
            }
            BandRole::Drummer => None,
        }
    }
}

/// Planned world-space slot for one band member.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MemberSlot {
    pub role: BandRole,
    pub pos: [f32; 3],
    pub heading: f32,
}

/// Planned world-space slot for a static stage prop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StagePropSlot {
    pub model_hash: u64,
    pub pos: [f32; 3],
    pub heading: f32,
}

/// Converts stage-local `(right, forward, up)` offsets into world-space coordinates using
/// GTA heading convention (`forward = (-sin h, cos h)`, `right = (cos h, sin h)`).
pub fn stage_to_world(anchor: StageAnchor, right: f32, forward: f32, up: f32) -> [f32; 3] {
    let (s, c) = sin_cos_f32(anchor.heading);
    let fx = -s;
    let fy = c;
    let rx = c;
    let ry = s;
    [
        anchor.pos[0] + rx * right + fx * forward,
        anchor.pos[1] + ry * right + fy * forward,
        anchor.pos[2] + up,
    ]
}

/// Builds the 1–4 piece band formation around `anchor`.
pub fn build_band_formation(anchor: StageAnchor, band_size: u8) -> Vec<MemberSlot> {
    let count = band_size.clamp(1, 4);
    let mut out = Vec::with_capacity(count as usize);

    // 1: Front-center vocalist / lead guitarist
    out.push(MemberSlot {
        role: BandRole::LeadVocalGuitar,
        pos: stage_to_world(anchor, 0.0, 0.55, 0.0),
        heading: anchor.heading,
    });

    if count >= 2 {
        // 2: Stage-left rhythm guitarist, angled slightly inward toward crowd
        out.push(MemberSlot {
            role: BandRole::RhythmGuitar,
            pos: stage_to_world(anchor, -1.35, 0.15, 0.0),
            heading: anchor.heading - 0.18,
        });
    }

    if count >= 3 {
        // 3: Back-center drummer
        out.push(MemberSlot {
            role: BandRole::Drummer,
            pos: stage_to_world(anchor, 0.0, -1.10, 0.0),
            heading: anchor.heading,
        });
    }

    if count >= 4 {
        // 4: Stage-right second guitarist / bassist, angled slightly inward
        out.push(MemberSlot {
            role: BandRole::StageGuitarTwo,
            pos: stage_to_world(anchor, 1.35, 0.15, 0.0),
            heading: anchor.heading + 0.18,
        });
    }

    out
}

/// Builds best-effort stage prop placements (mic stand, drum kit, guitar amp, stage speaker).
/// Skips any prop model already present near the stage so we don't duplicate existing MLO props.
pub fn build_stage_props(
    anchor: StageAnchor,
    observed_props: &[ObservedProp],
) -> Vec<StagePropSlot> {
    let has_model = |h: u64| observed_props.iter().any(|p| p.model_hash == h);
    let mut props = Vec::new();

    if !has_model(prop_models::MIC_STAND_01A) && !has_model(prop_models::MIC_STAND_02A) {
        props.push(StagePropSlot {
            model_hash: prop_models::MIC_STAND_01A,
            pos: stage_to_world(anchor, 0.0, 1.05, 0.0),
            heading: anchor.heading,
        });
    }
    if !has_model(prop_models::DRUM_KIT_01A) {
        props.push(StagePropSlot {
            model_hash: prop_models::DRUM_KIT_01A,
            pos: stage_to_world(anchor, 0.0, -0.55, 0.0),
            heading: anchor.heading,
        });
    }
    if !has_model(prop_models::GUITAR_AMP_02A) {
        props.push(StagePropSlot {
            model_hash: prop_models::GUITAR_AMP_02A,
            pos: stage_to_world(anchor, -1.75, -0.65, 0.0),
            heading: anchor.heading - 0.25,
        });
    }
    if !has_model(prop_models::SPEAKER_STAGE_01A) && !has_model(prop_models::SPEAKER_STAGE_01C) {
        props.push(StagePropSlot {
            model_hash: prop_models::SPEAKER_STAGE_01A,
            pos: stage_to_world(anchor, 1.75, -0.65, 0.0),
            heading: anchor.heading + 0.25,
        });
    }

    props
}

// --- Pure no_std math helpers (no libm/std dependency required) ---

fn libm_sqrt(x: f32) -> f32 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut g = x * 0.5 + 0.5;
    for _ in 0..8 {
        g = 0.5 * (g + x / g);
    }
    g
}

fn wrap_pi(mut x: f32) -> f32 {
    const TWO_PI: f32 = core::f32::consts::TAU;
    const PI: f32 = core::f32::consts::PI;
    if !x.is_finite() {
        return 0.0;
    }
    while x > PI {
        x -= TWO_PI;
    }
    while x < -PI {
        x += TWO_PI;
    }
    x
}

/// Accurate `no_std` `(sin(x), cos(x))` using range reduction + 9th-order Taylor polynomial.
pub fn sin_cos_f32(rad: f32) -> (f32, f32) {
    let x = wrap_pi(rad);
    let x2 = x * x;
    // sin(x) = x - x^3/6 + x^5/120 - x^7/5040 + x^9/362880
    let s = x * (1.0 - x2 * (1.0 / 6.0 - x2 * (1.0 / 120.0 - x2 * (1.0 / 5040.0 - x2 / 362880.0))));
    // cos(x) = 1 - x^2/2 + x^4/24 - x^6/720 + x^8/40320
    let c = 1.0 - x2 * (0.5 - x2 * (1.0 / 24.0 - x2 * (1.0 / 720.0 - x2 / 40320.0)));
    (s, c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activity_yields_to_bil_fun_and_cutscenes() {
        let cfg = ModConfig::default();
        assert_eq!(
            evaluate_activity(&cfg, true, 5.0, true, false),
            BandActivity::YieldedToMission
        );
        assert_eq!(
            evaluate_activity(&cfg, true, 5.0, false, true),
            BandActivity::YieldedToCutscene
        );
        assert_eq!(
            evaluate_activity(&cfg, false, 10.0, false, false),
            BandActivity::Active
        );
    }

    #[test]
    fn activity_hysteresis_prevents_boundary_thrashing() {
        let cfg = ModConfig {
            spawn_radius: 45.0,
            despawn_radius: 65.0,
            ..ModConfig::default()
        };
        // At 55m: not spawned yet -> stay dormant; already spawned -> stay active.
        assert_eq!(
            evaluate_activity(&cfg, false, 55.0, false, false),
            BandActivity::OutOfRange
        );
        assert_eq!(
            evaluate_activity(&cfg, true, 55.0, false, false),
            BandActivity::Active
        );
        // Past 65m -> despawn cleanly.
        assert_eq!(
            evaluate_activity(&cfg, true, 66.0, false, false),
            BandActivity::OutOfRange
        );
    }

    #[test]
    fn stage_resolution_priority_order() {
        let mut cfg = ModConfig::default();
        let props = [
            ObservedProp {
                model_hash: prop_models::DRUM_KIT_01A,
                pos: [-2248.0, -5275.0, 4.3],
                heading: 1.2,
            },
            ObservedProp {
                model_hash: prop_models::MIC_STAND_01A,
                pos: [-2246.0, -5275.0, 4.3],
                heading: 0.4,
            },
        ];

        // Live props beat interior origin & POI when custom_stage is false.
        let a = resolve_stage_anchor(&cfg, Some([-2246.0, -5274.0, 4.1]), &props);
        assert_eq!(a.source, StageSource::LiveStageProps);
        assert!((a.pos[0] - (-2247.0)).abs() < 1e-4);
        assert!((a.heading - 1.2).abs() < 1e-4);

        // Interior origin beats POI fallback when no props observed.
        let b = resolve_stage_anchor(&cfg, Some([-2245.0, -5273.0, 4.2]), &[]);
        assert_eq!(b.source, StageSource::InteriorOrigin);

        // POI fallback when neither props nor interior are ready.
        let c = resolve_stage_anchor(&cfg, None, &[]);
        assert_eq!(c.source, StageSource::PoiFallback);
        assert_eq!(c.pos, RUSTY_ANCHOR_POI);

        // Custom pinned overrides everything.
        cfg.custom_stage = true;
        cfg.stage_pos = [-2250.0, -5276.0, 4.5];
        cfg.stage_heading = 2.1;
        let d = resolve_stage_anchor(&cfg, Some([-2245.0, -5273.0, 4.2]), &props);
        assert_eq!(d.source, StageSource::CustomPinned);
        assert_eq!(d.pos, [-2250.0, -5276.0, 4.5]);
    }

    #[test]
    fn formation_and_props_respect_band_size_and_deduplicate_mlo_props() {
        let anchor = StageAnchor {
            pos: [0.0, 0.0, 4.0],
            heading: 0.0,
            source: StageSource::PoiFallback,
        };
        assert_eq!(build_band_formation(anchor, 1).len(), 1);
        assert_eq!(build_band_formation(anchor, 3).len(), 3);
        let four = build_band_formation(anchor, 4);
        assert_eq!(four.len(), 4);
        assert_eq!(four[0].role, BandRole::LeadVocalGuitar);
        assert_eq!(four[2].role, BandRole::Drummer);

        // If MLO already has a Drum Kit and Mic Stand, only spawn missing Amp + Speaker.
        let existing = [
            ObservedProp {
                model_hash: prop_models::DRUM_KIT_01A,
                pos: [0.0, -0.5, 4.0],
                heading: 0.0,
            },
            ObservedProp {
                model_hash: prop_models::MIC_STAND_02A,
                pos: [0.0, 1.0, 4.0],
                heading: 0.0,
            },
        ];
        let props = build_stage_props(anchor, &existing);
        assert_eq!(props.len(), 2);
        assert!(props.iter().any(|p| p.model_hash == prop_models::GUITAR_AMP_02A));
        assert!(props.iter().any(|p| p.model_hash == prop_models::SPEAKER_STAGE_01A));
    }

    #[test]
    fn sin_cos_accuracy() {
        let (s0, c0) = sin_cos_f32(0.0);
        assert!(s0.abs() < 1e-5 && (c0 - 1.0).abs() < 1e-5);
        let (s90, c90) = sin_cos_f32(core::f32::consts::FRAC_PI_2);
        assert!((s90 - 1.0).abs() < 1e-4 && c90.abs() < 1e-4);
    }
}

#![allow(unused_imports)]
use bevy::asset::RenderAssetUsages;
use bevy::core_pipeline::bloom::Bloom;
use bevy::core_pipeline::experimental::taa::{TemporalAntiAliasPlugin, TemporalAntiAliasing};
use bevy::core_pipeline::motion_blur::MotionBlur;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
use bevy::pbr::{
    Atmosphere, AtmosphereSettings, CascadeShadowConfigBuilder, DirectionalLightShadowMap, DistanceFog, FogFalloff, NotShadowCaster, ScreenSpaceAmbientOcclusion,
    ShadowFilteringMethod,
};
use bevy::prelude::*;
use bevy::render::camera::Exposure;
use bevy::render::mesh::VertexAttributeValues;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection};
use bevy::window::{CursorOptions, PresentMode, PrimaryWindow};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};
use crate::prelude::*;
use crate::state::State;

pub(crate) const MAX_AMMO: u32 = 6;
pub(crate) const START_LIVES: i32 = 5;
pub(crate) const RELOAD_TIME: f32 = 0.8;
/// Durak temizlenince kamera kalkmadan önce kısa dinlenme (saniye, oyun zamanı: duraklatma bekletir).
pub(crate) const CLEAR_HOLD: f32 = 1.0;
/// Fon müziği düzeyi (ana sese göre çarpan; ayrı müzik ayarı yok).
pub(crate) const MUSIC_VOL: f32 = 0.5;
/// Aynı anda en fazla kaç düşman nişan alabilir (zorluk + Virtua Cop ritmi).
pub(crate) const MAX_SHOOTERS: [usize; 5] = [1, 1, 2, 2, 2];


/// exe doğrudan çalıştırılınca da "assets" klasörünü bul.
pub(crate) fn asset_dir() -> String {
    let candidates = [
        std::env::current_dir().ok().map(|d| d.join("assets")),
        std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.join("assets"))),
        std::env::current_exe().ok().and_then(|e| e.ancestors().nth(3).map(|p| p.join("assets"))),
    ];
    for c in candidates.into_iter().flatten() {
        if c.join("sounds").is_dir() {
            return c.to_string_lossy().into_owned();
        }
    }
    "assets".into()
}

/// Sunum kipi. RUSTCOP_PRESENT=fifo|mailbox|immediate ile denenebilir; RUSTCOP_NOVSYNC=1 ölçüm içindir.
pub(crate) fn present_mode() -> PresentMode {
    if std::env::var("RUSTCOP_NOVSYNC").is_ok() {
        return PresentMode::AutoNoVsync;
    }
    match std::env::var("RUSTCOP_PRESENT").as_deref() {
        Ok("fifo") => PresentMode::Fifo,
        Ok("mailbox") => PresentMode::Mailbox,
        Ok("immediate") => PresentMode::Immediate,
        Ok("relaxed") => PresentMode::FifoRelaxed,
        Ok("auto") => PresentMode::AutoVsync,
        // Varsayılan Mailbox: yırtılma yok, gecikme düşük. Bu dizüstünde Fifo kare sürelerini
        // 6 ms / 25 ms diye sıçratıyordu (titreme); Mailbox + kare sınırı düzgün akıyor.
        _ => PresentMode::Mailbox,
    }
}

/// Kare sınırı: varsayılan 240. RUSTCOP_FPS_CAP=sayı ile değişir, 0 = sınırsız. Ölçüm kipinde (NOVSYNC) sınırsız.
pub(crate) fn frame_cap() -> f64 {
    if std::env::var("RUSTCOP_NOVSYNC").is_ok() {
        return 0.0;
    }
    std::env::var("RUSTCOP_FPS_CAP").ok().and_then(|v| v.parse().ok()).unwrap_or(240.0)
}


/// Kare sınırlayıcı (Mailbox sunumda GPU boşuna 300+ FPS çizmesin). RUSTCOP_FPS_CAP=0 kapatır.
#[derive(Resource)]
pub(crate) struct FrameCap(pub(crate) f64);

pub(crate) fn frame_limiter(cap: Res<FrameCap>, mut last: Local<Option<std::time::Instant>>) {
    if cap.0 > 0.0 {
        let target = std::time::Duration::from_secs_f64(1.0 / cap.0);
        if let Some(prev) = *last {
            let spent = prev.elapsed();
            if spent < target {
                let rest = target - spent;
                if rest > std::time::Duration::from_micros(1500) {
                    std::thread::sleep(rest - std::time::Duration::from_micros(1000));
                }
                while prev.elapsed() < target {
                    std::hint::spin_loop();
                }
            }
        }
    }
    *last = Some(std::time::Instant::now());
}

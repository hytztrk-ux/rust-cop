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

/// Ses efektleri (sentezlenmiş .ogg dosyaları).
#[derive(Resource)]
pub(crate) struct Sfx {
    pub(crate) shot: Handle<AudioSource>,
    pub(crate) enemy_shot: Handle<AudioSource>,
    pub(crate) click: Handle<AudioSource>,
    pub(crate) tick: Handle<AudioSource>,
    pub(crate) reload_open: Handle<AudioSource>,
    pub(crate) reload_close: Handle<AudioSource>,
    pub(crate) casings: Handle<AudioSource>,
    pub(crate) hit: Handle<AudioSource>,
    pub(crate) ricochet: Handle<AudioSource>,
    pub(crate) hurt: Handle<AudioSource>,
    pub(crate) civilian: Handle<AudioSource>,
    pub(crate) explosion: Handle<AudioSource>,
    pub(crate) clear: Handle<AudioSource>,
    pub(crate) music: Handle<AudioSource>,
}

/// Fon müziği varlığının işareti (aynı anda en fazla bir tane).
#[derive(Component)]
pub(crate) struct Music;

/// Fon müziği: yalnız oynarken (Playing ekranı + Phase::Playing) çalar; başlık, oyun bitti ve sonuç
/// ekranında susar (varlık silinir), yeni oyunda baştan başlar. Duraklatmada varlık kalır, sink'i
/// screen_effects bekletir. Ana ses GlobalVolume ile yalnız sink doğarken uygulanır, bu yüzden
/// düzey her karede ana sesle yeniden çarpılır (canlı ayar, RUSTCOP_MUTE / bot sessizliği dahil).
pub(crate) fn music_control(
    mut commands: Commands,
    menu: Res<MenuState>,
    game: Res<Game>,
    sfx: Option<Res<Sfx>>,
    vol: Res<GlobalVolume>,
    mut music: Query<(Entity, Option<&mut AudioSink>), With<Music>>,
) {
    use bevy::audio::AudioSinkPlayback;
    let in_game = menu.screen == Screen::Playing || menu.screen == Screen::Paused || (menu.screen == Screen::Settings && menu.back == Screen::Paused);
    if !in_game || game.phase != Phase::Playing {
        for (e, _) in &music {
            commands.entity(e).despawn();
        }
        return;
    }
    if music.is_empty() {
        if menu.screen == Screen::Playing {
            if let Some(sfx) = sfx {
                commands.spawn((
                    Music,
                    AudioPlayer::new(sfx.music.clone()),
                    PlaybackSettings::LOOP.with_volume(bevy::audio::Volume::Linear(MUSIC_VOL)),
                ));
            }
        }
        return;
    }
    let want = bevy::audio::Volume::Linear(MUSIC_VOL * vol.volume.to_linear());
    for (_, sink) in &mut music {
        if let Some(mut s) = sink {
            if s.volume() != want {
                s.set_volume(want);
            }
        }
    }
}

pub(crate) fn play(commands: &mut Commands, h: &Handle<AudioSource>, vol: f32, speed: f32) {
    commands.spawn((
        AudioPlayer::new(h.clone()),
        PlaybackSettings::DESPAWN.with_volume(bevy::audio::Volume::Linear(vol)).with_speed(speed),
    ));
}

/// Basit sözde rastgele (ses perdesi çeşitliliği için).
pub(crate) fn jitter(seed: f32) -> f32 {
    let x = (seed * 12.9898).sin() * 43758.547;
    x - x.floor()
}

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

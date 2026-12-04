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

/// Kurşun durduran kutular (görüş hattı testleri için).
#[derive(Resource, Default)]
pub(crate) struct Walls(pub(crate) Vec<(Vec3, Vec3)>);

pub(crate) fn collect_walls(mut walls: ResMut<Walls>, q: Query<(&Transform, &Collider)>) {
    walls.0 = q.iter().map(|(t, c)| (t.translation, c.half)).collect();
}

/// Kameradan bir noktaya görüş hattı açık mı?
pub(crate) fn los_clear(walls: &Walls, from: Vec3, to: Vec3) -> bool {
    let d = to - from;
    let len = d.length();
    let dir = d / len;
    !walls.0.iter().any(|(c, h)| ray_aabb(from, dir, *c, *h).is_some_and(|(t, _)| t < len - 0.25))
}

/// Oyuncu bu düşmanı gerçekten görebiliyor mu? (ekranda + önü kapalı değil)
pub(crate) fn actor_visible(walls: &Walls, cam: &Transform, feet: Vec3) -> bool {
    let fwd = *cam.forward();
    let head = feet + Vec3::Y * 1.62;
    let chest = feet + Vec3::Y * 1.2;
    in_view(cam.translation, fwd, chest, 0.95) && (los_clear(walls, cam.translation, head) || los_clear(walls, cam.translation, chest))
}

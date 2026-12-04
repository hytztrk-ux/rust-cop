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

// ================================================================ effects & HUD

pub(crate) fn flying(mut q: Query<(&mut Transform, &mut Flying, Has<Debris>)>, time: Res<Time>) {
    let dt = time.delta_secs();
    for (mut tf, mut f, debris) in &mut q {
        f.vel.y -= 14.0 * dt;
        tf.translation += f.vel * dt;
        // varil parçası: yerin (y=0) altına inmez; seker, sürtünmeyle yavaşlar, sonra yatık durur
        if debris && tf.translation.y < DEBRIS_REST_Y {
            tf.translation.y = DEBRIS_REST_Y;
            if f.vel.y < -1.5 {
                f.vel = Vec3::new(f.vel.x * 0.55, -f.vel.y * 0.35, f.vel.z * 0.55);
                f.spin *= 0.5;
            } else if f.spin != Vec3::ZERO {
                f.vel = Vec3::ZERO;
                f.spin = Vec3::ZERO;
                // yere yatır: yalnız Y dönüşü kalsın
                let (yaw, _, _) = tf.rotation.to_euler(EulerRot::YXZ);
                tf.rotation = Quat::from_rotation_y(yaw);
            } else {
                f.vel = Vec3::ZERO;
            }
            continue;
        }
        if f.spin == Vec3::ZERO {
            // kıvılcım: gidiş yönüne uzanır
            if let Some(dir) = f.vel.try_normalize() {
                tf.rotation = Quat::from_rotation_arc(Vec3::Z, dir);
            }
        } else {
            let s = f.spin * dt;
            tf.rotate(Quat::from_euler(EulerRot::XYZ, s.x, s.y, s.z));
        }
    }
}

pub(crate) fn lifetimes(mut commands: Commands, mut q: Query<(Entity, &mut Lifetime)>, time: Res<Time>) {
    for (e, mut l) in &mut q {
        l.0 -= time.delta_secs();
        if l.0 <= 0.0 {
            commands.entity(e).despawn();
        }
    }
}

pub(crate) fn popups(mut q: Query<(&mut Node, &Popup)>, mut fresh: Query<&mut TextFont, Added<Popup>>, font: Option<Res<UiFont>>, time: Res<Time>) {
    if let Some(font) = font {
        for mut f in &mut fresh {
            f.font = font.0.clone();
            f.font_size = 26.0;
        }
    }
    for (mut node, p) in &mut q {
        if let Val::Px(top) = node.top {
            node.top = Val::Px(top + p.vy * time.delta_secs());
        }
    }
}


// ================================================================ particles: duman, toz, mermi izi

/// Duman / toz kartı oluştur.
#[allow(clippy::too_many_arguments)]
pub(crate) fn spawn_puff(commands: &mut Commands, art: &Art, pos: Vec3, vel: Vec3, life: f32, size: (f32, f32), dust: bool, alpha: f32, seed: f32) {
    let list = if dust { &art.dust } else { &art.smoke };
    commands.spawn((
        Mesh3d(art.quad.clone()),
        MeshMaterial3d(list[list.len() / 2].clone()),
        Transform::from_translation(pos).with_scale(Vec3::splat(size.0)),
        Puff { vel, age: 0.0, life, size, dust, alpha, spin: (jitter(seed) - 0.5) * 2.0, level: usize::MAX },
        NotShadowCaster,
    ));
}

/// Mermi izi: `from`dan `to`ya hızla giden kısa parlak çizgi.
pub(crate) fn spawn_tracer(commands: &mut Commands, art: &Art, from: Vec3, to: Vec3, speed: f32) {
    commands.spawn((
        Mesh3d(art.tracer.clone()),
        MeshMaterial3d(art.tracer_m.clone()),
        Transform::from_translation(from).with_scale(Vec3::new(1.0, 1.0, 0.001)),
        Tracer { from, to, t: 0.0, speed },
        NotShadowCaster,
    ));
}

/// Kıvılcım demeti (hızına göre uzayan çizgiler).
pub(crate) fn spawn_sparks(commands: &mut Commands, art: &Art, pos: Vec3, normal: Vec3, n: usize, speed: f32, seed: f32) {
    for i in 0..n {
        let a = jitter(seed + i as f32 * 3.1) * TAU;
        let b = jitter(seed + i as f32 * 7.7);
        let side = normal.any_orthonormal_vector();
        let up = normal.cross(side);
        let dir = (normal * (0.6 + b) + side * a.cos() + up * a.sin()).normalize();
        commands.spawn((
            Mesh3d(art.spark.clone()),
            MeshMaterial3d(art.spark_m.clone()),
            Transform::from_translation(pos),
            Flying { vel: dir * speed * (0.6 + b * 0.8), spin: Vec3::ZERO },
            Lifetime(0.08 + b * 0.1),
            NotShadowCaster,
        ));
    }
}

pub(crate) fn puffs(mut commands: Commands, art: Option<Res<Art>>, cam: Query<&GlobalTransform, With<Camera3d>>, mut q: Query<(Entity, &mut Transform, &mut Puff, &mut MeshMaterial3d<StandardMaterial>)>, time: Res<Time>) {
    let Some(art) = art else { return };
    let Ok(cam) = cam.single() else { return };
    let cam_pos = cam.translation();
    let dt = time.delta_secs().min(0.05);
    for (e, mut tf, mut p, mut mat) in &mut q {
        p.age += dt;
        if p.age >= p.life {
            commands.entity(e).despawn();
            continue;
        }
        let drag = (-2.8 * dt).exp();
        p.vel *= drag;
        p.vel.y += if p.dust { -0.25 } else { 0.3 } * dt;
        tf.translation += p.vel * dt;
        let k = p.age / p.life;
        tf.scale = Vec3::splat(p.size.0 + (p.size.1 - p.size.0) * ease_out(k));
        // kameraya dönük, yavaşça döner
        let to_cam = (cam_pos - tf.translation).normalize_or(Vec3::Z);
        tf.rotation = Quat::from_rotation_arc(Vec3::Z, to_cam) * Quat::from_rotation_z(p.spin * (1.0 + p.age));
        let a = p.alpha * (1.0 - k).powf(1.4) * (p.age / 0.05).min(1.0);
        let list = if p.dust { &art.dust } else { &art.smoke };
        let level = ((a * list.len() as f32).round() as usize).clamp(1, list.len()) - 1;
        if level != p.level {
            p.level = level;
            mat.0 = list[level].clone();
        }
    }
}

pub(crate) fn tracers(mut commands: Commands, mut q: Query<(Entity, &mut Transform, &mut Tracer)>, time: Res<Time>) {
    let dt = time.delta_secs().min(0.05);
    for (e, mut tf, mut tr) in &mut q {
        tr.t += dt * tr.speed;
        let d = tr.to - tr.from;
        let len = d.length();
        let streak = 2.2f32.min(len * 0.5);
        if tr.t - streak >= len || len < 0.01 {
            commands.entity(e).despawn();
            continue;
        }
        let dir = d / len;
        let head = tr.from + dir * tr.t.min(len);
        let tail = tr.from + dir * (tr.t - streak).max(0.0);
        tf.translation = (head + tail) * 0.5;
        tf.rotation = Quat::from_rotation_arc(Vec3::Z, dir);
        tf.scale = Vec3::new(1.0, 1.0, head.distance(tail).max(0.001));
    }
}

/// Düşman efektleri: ateş edince namlu dumanı + mermi izi + kovan; düşünce yerde toz.
pub(crate) fn enemy_fx(
    mut commands: Commands,
    art: Option<Res<Art>>,
    mut actors: Query<(Entity, &mut Actor, &Rig, &Transform)>,
    gts: Query<&GlobalTransform>,
    cam: Query<&GlobalTransform, With<Camera3d>>,
    time: Res<Time>,
) {
    let Some(art) = art else { return };
    let Ok(cam) = cam.single() else { return };
    let cam_pos = cam.translation();
    let now = time.elapsed_secs();
    for (e, mut a, rig, tf) in &mut actors {
        if a.state == State::Firing {
            if a.fx & 1 == 0 {
                a.fx |= 1;
                let seed = now + e.index() as f32;
                if let Some(muzzle) = rig.flash.and_then(|f| gts.get(f).ok()).map(|g| g.translation()) {
                    let to_cam = (cam_pos - muzzle).normalize_or(Vec3::Z);
                    for i in 0..2 {
                        spawn_puff(&mut commands, &art, muzzle, to_cam * 0.6 + Vec3::Y * 0.25 + Vec3::X * (i as f32 - 0.5) * 0.2, 0.9, (0.08, 0.5), false, 0.4, seed + i as f32);
                    }
                    // mermi izi kameranın biraz yanından geçer (oyuncuyu vurma kuralı aynı, sadece görüntü)
                    let right = cam.right();
                    let miss = right * (jitter(seed) - 0.5) * 0.8 - Vec3::Y * 0.25;
                    let end = cam_pos + miss - to_cam * 1.2;
                    spawn_tracer(&mut commands, &art, muzzle, end, 160.0);
                }
                if let Some(g) = rig.gun.and_then(|g| gts.get(g).ok()) {
                    let side = Vec3::new(tf.rotation.mul_vec3(Vec3::X).x, 0.0, tf.rotation.mul_vec3(Vec3::X).z);
                    commands.spawn((
                        Mesh3d(art.casing.clone()),
                        MeshMaterial3d(art.brass.clone()),
                        Transform::from_translation(g.translation() + Vec3::Y * 0.05),
                        Flying { vel: side * 1.6 + Vec3::Y * 2.2, spin: Vec3::new(14.0, 6.0, 9.0) },
                        Lifetime(0.7),
                        NotShadowCaster,
                    ));
                }
            }
        } else {
            a.fx &= !1;
        }
        // gövde yere değince toz kalkar
        if a.state == State::Dying && a.t > 0.6 && a.fx & 2 == 0 {
            a.fx |= 2;
            let back = tf.rotation.mul_vec3(Vec3::Y);
            let center = Vec3::new(tf.translation.x, a.home.y, tf.translation.z) + Vec3::new(back.x, 0.0, back.z) * 0.7;
            for i in 0..5 {
                let ang = i as f32 * TAU / 5.0 + jitter(now + i as f32);
                let dir = Vec3::new(ang.cos(), 0.0, ang.sin());
                spawn_puff(&mut commands, &art, center + dir * 0.35 + Vec3::Y * 0.1, dir * 1.4 + Vec3::Y * 0.35, 1.1, (0.25, 0.9), true, 0.5, now + i as f32 * 1.7);
            }
        }
    }
}

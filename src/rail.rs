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

pub(crate) fn stop_transform(i: usize) -> Transform {
    let s = &STOPS[i];
    Transform::from_translation(s.cam).looking_at(s.look, Vec3::Y)
}


// ================================================================ rail camera

pub(crate) fn bezier(a: Vec3, b: Vec3, c: Vec3, t: f32) -> Vec3 {
    let u = 1.0 - t;
    a * (u * u) + b * (2.0 * u * t) + c * (t * t)
}

/// Yol boyunca ilerleme: başta ve sonda sinüs rampayla hızlanıp yavaşlar, ortada sabit hız.
/// (Hız sıfırdan başlar ve sıfırda biter, ivme sıçramaz.)
pub(crate) fn travel(t: f32, r: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let ramp = |u: f32| u * 0.5 - r / TAU * (PI * u / r).sin();
    let v = if t < r {
        ramp(t)
    } else if t > 1.0 - r {
        (1.0 - r) - ramp(1.0 - t)
    } else {
        r * 0.5 + (t - r)
    };
    v / (1.0 - r)
}

/// Bezier eğrisinde yay uzunluğuna göre konum (eşit adımlarla eşit mesafe: hız dalgalanmaz).
pub(crate) fn bezier_arc(a: Vec3, b: Vec3, c: Vec3, s: f32) -> Vec3 {
    const N: usize = 48;
    let mut acc = [0.0f32; N + 1];
    let mut prev = a;
    for i in 1..=N {
        let p = bezier(a, b, c, i as f32 / N as f32);
        acc[i] = acc[i - 1] + p.distance(prev);
        prev = p;
    }
    let goal = s.clamp(0.0, 1.0) * acc[N];
    let i = acc.partition_point(|&d| d < goal).clamp(1, N);
    let seg = (acc[i] - acc[i - 1]).max(1e-5);
    let f = (goal - acc[i - 1]) / seg;
    bezier(a, b, c, (i as f32 - 1.0 + f) / N as f32)
}

pub(crate) const RAMP: f32 = 0.28;

pub(crate) fn camera_rail(
    mut commands: Commands,
    art: Option<Res<Art>>,
    level: Res<Level>,
    mut game: ResMut<Game>,
    mut cam: Query<&mut Transform, With<Camera3d>>,
    actors: Query<(&Actor, &Transform), Without<Camera3d>>,
    time: Res<Time>,
    mut walk_phase: Local<f32>,
) {
    let Some(art) = art else { return };
    let Ok(mut tf) = cam.single_mut() else { return };
    let dt = time.delta_secs();
    let stop = game.stop;
    let mut speed = 0.0; // 0..1: kamera ne kadar hızlı gidiyor (sallanma için)
    if game.phase == Phase::Playing && game.moving {
        let target = stop_transform(stop);
        let dist = game.from.translation.distance(target.translation).max(1.0);
        // süre öncekiyle aynı (oyun temposu değişmesin), hız profili yumuşak
        game.move_t = (game.move_t + dt * 7.0 / dist).min(1.0);
        let t = game.move_t;
        let s = travel(t, RAMP);
        speed = ((travel(t + 0.01, RAMP) - s) / 0.01 * (1.0 - RAMP)).clamp(0.0, 1.0);
        let (a, b, c) = (game.from.translation, STOPS[stop].via, target.translation);
        let pos = bezier_arc(a, b, c, s);
        game.base.translation = pos;
        // bakış: önce gidilen yöne (ileriye bakış), sonra durağın hedefine doğru yumuşakça döner
        let ahead = bezier_arc(a, b, c, (s + 0.12).min(1.0)) - pos;
        let flat = Vec3::new(ahead.x, 0.0, ahead.z);
        let path_rot = if flat.length() > 0.2 {
            let look_y = STOPS[stop].look.y - pos.y;
            Transform::from_translation(pos).looking_at(pos + flat.normalize() * 6.0 + Vec3::Y * look_y * 0.6, Vec3::Y).rotation
        } else {
            target.rotation
        };
        let wa = ease_in_out(t / 0.3);
        let wb = ease_in_out((t - 0.3) / 0.62);
        game.base.rotation = game.from.rotation.slerp(path_rot, wa * 0.6).slerp(target.rotation, wb);
        while game.ambush_done < level.ambush[stop].len() && level.ambush[stop][game.ambush_done].delay <= t {
            let p = level.ambush[stop][game.ambush_done].clone();
            spawn_actor(&mut commands, &art, &Placed { delay: 0.0, ..p }, stop, true);
            game.ambush_done += 1;
        }
        // durağa varmadan düşmanlar çıkmaya başlar: aksiyon kesilmez
        if !game.spawned && t >= 0.8 {
            game.spawned = true;
            for p in &level.stops[stop] {
                spawn_actor(&mut commands, &art, p, stop, false);
            }
            game.show("ACTION!", 0.7);
        }
        if game.move_t >= 1.0 {
            game.moving = false;
            game.arrived_for = 0.0;
        }
    } else {
        game.arrived_for += dt;
        // Virtua Cop gibi: kamera duraksa da nişan alan düşmana doğru hafifçe döner
        if game.phase == Phase::Playing {
            let base_rot = stop_transform(stop).rotation;
            // tehdit konumlarının toplamı ve sayısı (Vec ayırmadan)
            let (sum, count) = actors
                .iter()
                .filter(|(a, _)| a.kind == Kind::Enemy && matches!(a.state, State::Aiming | State::Firing | State::Ready))
                .fold((Vec3::ZERO, 0u32), |(s, n), (_, t)| (s + t.translation, n + 1));
            let want = if count == 0 {
                base_rot
            } else {
                let focus = sum / count as f32 + Vec3::Y * 1.2;
                let look = Transform::from_translation(game.base.translation).looking_at(focus, Vec3::Y).rotation;
                base_rot.slerp(look, 0.3)
            };
            game.base.rotation = game.base.rotation.slerp(want, smooth(2.5, dt));
        }
    }

    let mut final_tf = game.base;
    // her atışta kamera hafifçe tepki verir (yumuşak sönüm)
    let kick = (game.recoil / 0.09).clamp(0.0, 1.0);
    final_tf.rotate_local_x(kick * kick * 0.012);
    // yürürken adım sallanması: hızla orantılı, köşesiz (sin^2) — durunca kendiliğinden söner
    *walk_phase += dt * 8.5 * speed.max(0.0);
    let bob = (*walk_phase).sin();
    final_tf.translation.y += bob * bob * 0.03 * speed;
    final_tf.rotate_local_z((*walk_phase * 0.5).sin() * 0.004 * speed);
    if game.shake > 0.0 {
        game.shake -= dt;
        let k = game.shake.max(0.0) * 0.5;
        let e = time.elapsed_secs() * 60.0;
        final_tf.translation += Vec3::new(e.sin() * k * 0.3, (e * 1.3).cos() * k * 0.3, 0.0);
    }
    *tf = final_tf;
}

/// Duraktaki düşmanlar bitince kamera akmaya devam eder.
pub(crate) fn check_stop_clear(mut commands: Commands, mut game: ResMut<Game>, actors: Query<(Entity, &Actor)>, time: Res<Time>, sfx: Option<Res<Sfx>>) {
    // can bittiyse durak temizlenmiş sayılmaz: GAME OVER'a phase_control karar verir (sonuç ekranı yok)
    if game.phase != Phase::Playing || game.moving || game.lives <= 0 {
        return;
    }
    // dinlenme anı: oyun zamanıyla sayar (duraklatınca sistem zaten çalışmaz); bitince kamera kalkar / sonuç ekranı
    if let Some(left) = game.clear_hold {
        let left = left - time.delta_secs();
        if left > 0.0 {
            game.clear_hold = Some(left);
            // bant, bekleme süresi kadar ekranda kalsın (hud_banner kendi sayacıyla erken silmesin)
            if game.banner == CLEAR_BANNER {
                game.banner_t = left + 0.05;
            }
            return;
        }
        game.clear_hold = None;
        if game.banner == CLEAR_BANNER {
            game.banner_t = 0.0;
        }
        advance_stop(&mut game);
        return;
    }
    if game.arrived_for < 0.6 {
        return;
    }
    if actors.iter().any(|(_, a)| a.kind == Kind::Enemy && !a.ambush && a.state != State::Dying) {
        return;
    }
    // düşenler düşmeye devam eder, kamera beklemeden akar
    for (e, a) in &actors {
        if (a.kind == Kind::Civilian || a.ambush) && a.state != State::Dying {
            commands.entity(e).despawn();
        }
    }
    // SES: bolge temizlendi
    if let Some(sfx) = &sfx {
        play(&mut commands, &sfx.clear, 0.7, 1.0);
    }
    game.clear_hold = Some(CLEAR_HOLD);
    // son durakta bant yok: sonuç ekranı "STAGE CLEAR!" ile zaten duyuruyor, sadece soluk alma payı
    if game.stop + 1 < STOPS.len() {
        game.show(CLEAR_BANNER, CLEAR_HOLD + 0.05);
    }
}

const CLEAR_BANNER: &str = "AREA CLEAR";

/// Dinlenme bitti: son duraksa sonuç ekranı, değilse kamera sonraki durağa akar.
fn advance_stop(game: &mut Game) {
    if game.stop + 1 >= STOPS.len() {
        game.phase = Phase::Results;
        game.phase_t = 0.0;
        let acc = if game.shots > 0 { game.hits * 100 / game.shots } else { 0 };
        let bonus = acc as i32 * 50 + game.justice as i32 * 1000 + game.lives * 2000;
        game.score += bonus;
        let text = format!(
            "STAGE CLEAR!\n\nACCURACY  {}%\nJUSTICE SHOTS  {}\nLIFE BONUS  {}\nBONUS  {}\nSCORE  {}\n\nCLICK TO PLAY AGAIN",
            acc,
            game.justice,
            game.lives * 2000,
            bonus,
            game.score
        );
        game.show(&text, f32::MAX);
        return;
    }
    game.from = game.base;
    game.stop += 1;
    game.move_t = 0.0;
    game.ambush_done = 0;
    game.spawned = false;
    game.moving = true;
}

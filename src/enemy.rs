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

// ================================================================ actor logic

/// Aktöre özgü sabit animasyon/yan adım evresi. Entity indeksi koşudan koşuya değiştiği için
/// (varlık oluşturma sırası) kullanılmaz: yerleşim verisinden türetilir, her koşuda aynıdır.
pub(crate) fn actor_phase(a: &Actor) -> f32 {
    a.cover.x * 1.37 + a.cover.z * 0.71 + a.delay * 3.1
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn actor_ai(
    mut commands: Commands,
    mut game: ResMut<Game>,
    mut bot: ResMut<Bot>,
    walls: Res<Walls>,
    sfx: Option<Res<Sfx>>,
    mut actors: Query<(Entity, &mut Actor, &mut Transform, &mut Visibility)>,
    cam: Query<&Transform, (With<Camera3d>, Without<Actor>)>,
    time: Res<Time>,
    mut civs: Local<Vec<Vec3>>,
) {
    if game.phase != Phase::Playing {
        return;
    }
    let Some(sfx) = sfx else { return };
    let Ok(cam) = cam.single() else { return };
    let dt = time.delta_secs();
    let now = time.elapsed_secs();
    let mut shooters = actors.iter().filter(|(_, a, _, _)| matches!(a.state, State::Aiming | State::Firing)).count();
    let right = *cam.right();
    // sivil konumları: yürüyerek gelen düşman siville aynı nişan hattına girmesin
    // (Local arabellek: her karede yeniden ayırma yapılmaz)
    civs.clear();
    civs.extend(actors.iter().filter(|(_, a, _, _)| a.kind == Kind::Civilian && a.state != State::Dying).map(|(_, _, t, _)| t.translation));
    for (entity, mut a, mut tf, mut vis) in &mut actors {
        a.t += dt;
        a.life += dt;
        let phase = actor_phase(&a);
        // yolda kalan pusu düşmanı kameranın arkasında kalırsa kaybolur
        if a.ambush && a.state != State::Dying && a.life > 1.0 && (tf.translation - cam.translation).dot(*cam.forward()) < 0.5 {
            commands.entity(entity).despawn();
            continue;
        }
        match a.state {
            State::Wait => {
                if a.t >= a.delay {
                    a.state = State::Enter;
                    a.t = 0.0;
                    *vis = Visibility::Visible;
                }
            }
            State::Enter => {
                let dur = match a.exit {
                    Exit::WalkL | Exit::WalkR => a.cover.distance(a.home) / 3.0,
                    Exit::RollL | Exit::RollR => 0.6,
                    Exit::Door => 0.45,
                    Exit::Appear => 0.01,
                    _ => 0.25,
                };
                let k = (a.t / dur).min(1.0);
                let s = if matches!(a.exit, Exit::WalkL | Exit::WalkR | Exit::Door) { k } else { 1.0 - (1.0 - k) * (1.0 - k) };
                tf.translation = a.cover.lerp(a.home, s);
                if k >= 1.0 {
                    tf.translation = a.home;
                    a.state = State::Ready;
                    a.t = 0.0;
                }
            }
            State::Ready => {
                let seen = actor_visible(&walls, cam, tf.translation);
                // emniyet: 4 saniyedir görünmüyorsa kameranın önüne yürüyerek gelsin (oyun takılmasın)
                a.hidden_t = if seen || game.moving { 0.0 } else { a.hidden_t + dt };
                if a.kind == Kind::Enemy && a.hidden_t > 4.0 {
                    let f = Vec3::new(cam.forward().x, 0.0, cam.forward().z).normalize_or_zero();
                    let slot = (entity.index() % 3) as f32 - 1.0;
                    let base = Vec3::new(cam.translation.x, 0.0, cam.translation.z);
                    // kameranın önünde görünen ve boş bir nokta ara
                    let mut target = base + f * 7.0 + right * slot * 1.6;
                    'search: for dist in [6.0f32, 8.0, 5.0, 10.0, 4.0] {
                        for side in [slot, 0.0, -1.0, 1.0, -2.0, 2.0] {
                            let cand = base + f * dist + right * side * 1.5;
                            let free = !walls.0.iter().any(|(c, h)| overlaps(cand, *c, *h));
                            let clear_of_civ = civs.iter().all(|c| angular_sep_deg(cam.translation, *c + Vec3::Y, cand + Vec3::Y) >= required_sep_deg(cam.translation, *c + Vec3::Y, cand + Vec3::Y) + 1.0);
                            if free && clear_of_civ && actor_visible(&walls, cam, cand) {
                                target = cand;
                                break 'search;
                            }
                        }
                    }
                    a.cover = tf.translation;
                    a.home = target;
                    a.exit = Exit::WalkL;
                    a.state = State::Enter;
                    a.t = 0.0;
                    a.hidden_t = 0.0;
                    continue;
                }
                if a.kind == Kind::Enemy && a.t >= 0.25 && seen && shooters < MAX_SHOOTERS[game.stop] {
                    a.state = State::Aiming;
                    a.t = 0.0;
                    shooters += 1;
                }
            }
            State::Aiming => {
                // nişan alırken yana adım atar (kütük gibi durmasın), siper çıkışlıların hepsi
                if matches!(a.exit, Exit::Left | Exit::Right | Exit::WalkL | Exit::WalkR | Exit::RollL | Exit::RollR | Exit::Appear | Exit::Door) {
                    let off = ((a.life * 0.9 + phase).sin() * 0.35).clamp(-0.35, 0.35);
                    tf.translation = a.home + right * off;
                }
                // görmediğin düşman sana ateş edemez: ekranda ve önü açık olmalı
                let seen = actor_visible(&walls, cam, tf.translation);
                if !seen {
                    a.t = (a.t - dt * 2.0).max(0.0);
                }
                a.hidden_t = if seen || game.moving { 0.0 } else { a.hidden_t + dt };
                if a.hidden_t > 4.0 {
                    a.state = State::Ready;
                    a.hidden_t = 4.1;
                    continue;
                }
                if a.t >= a.fire_time && seen {
                    a.state = State::Firing;
                    a.t = 0.0;
                    game.damage();
                    game.hurt_side = ((tf.translation - cam.translation).normalize_or_zero().dot(right) * 2.0).clamp(-1.0, 1.0);
                    play(&mut commands, &sfx.enemy_shot, 0.7, 0.9 + jitter(now) * 0.2);
                    play(&mut commands, &sfx.hurt, 0.8, 1.0);
                    if bot.on {
                        let inv = in_view(cam.translation, *cam.forward(), tf.translation + Vec3::Y * 1.2, 1.0);
                        let line = format!(
                            "{:6.1}s DAMAGE stop={} by={:?} visible={} in_view={} dist={:.1}",
                            bot.t,
                            game.stop + 1,
                            entity,
                            seen,
                            inv,
                            (tf.translation - cam.translation).length()
                        );
                        bot.log.push(line);
                        bot.seen_hits += 1;
                    }
                }
            }
            State::Firing => {
                if a.t >= 0.15 {
                    a.state = State::Aiming;
                    a.t = 0.0;
                    a.fire_time = (a.fire_time * 0.92).max(3.0);
                }
            }
            State::Surrender => {
                if a.t >= 0.8 {
                    a.state = State::Dying;
                    a.t = 0.0;
                }
            }
            State::Dying => {
                // vurulunca bir iki adım geriye sendeler
                if a.t < 0.35 {
                    let away = Vec3::new(tf.translation.x - cam.translation.x, 0.0, tf.translation.z - cam.translation.z).normalize_or_zero();
                    tf.translation += (away * 1.3 + right * a.hit_dir * 0.5) * dt;
                }
                if a.t > 1.6 {
                    commands.entity(entity).despawn();
                }
            }
        }
    }
}

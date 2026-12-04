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

/// Otomatik test oyuncusu: RUSTCOP_BOT=1 ile açılır, oyunu baştan sona oynar ve rapor yazar.
#[derive(Resource, Default)]
pub(crate) struct Bot {
    pub(crate) on: bool,
    pub(crate) cursor: Vec2,
    pub(crate) fire: bool,
    pub(crate) reload: bool,
    pub(crate) target: Option<Entity>,
    pub(crate) seen_t: f32,
    pub(crate) cool: f32,
    pub(crate) kills: u32,
    pub(crate) t: f32,
    pub(crate) shot_t: f32,
    pub(crate) shot_n: u32,
    pub(crate) log: Vec<String>,
    pub(crate) unseen_hits: u32,
    pub(crate) seen_hits: u32,
    pub(crate) done: bool,
    pub(crate) diag_t: f32,
    /// kare süreleri (sn) — performans raporu için
    pub(crate) frames: Vec<f32>,
}


// ================================================================ automatic test player

/// Test oyuncusu: görünen en tehlikeli düşmanı seçer, insan gibi gecikmeyle nişan alıp ateş eder.
/// Bazen silaha (Justice Shot) bazen kafaya nişan alır ki bütün vuruş bölgeleri denensin.
#[allow(clippy::too_many_arguments)]
pub(crate) fn bot_player(
    mut bot: ResMut<Bot>,
    game: Res<Game>,
    time: Res<Time>,
    walls: Res<Walls>,
    windows: Query<&Window, With<PrimaryWindow>>,
    cam: Query<(&Camera, &GlobalTransform, &Transform), With<Camera3d>>,
    actors: Query<(Entity, &Actor, &Transform), Without<Camera3d>>,
    parts: Query<(&Part, &GlobalTransform)>,
    barrels: Query<(Entity, &Transform), With<Barrel>>,
) {
    if !bot.on {
        return;
    }
    let dt = time.delta_secs();
    bot.t += dt;
    bot.cool -= dt;
    let Ok(window) = windows.single() else { return };
    let center = Vec2::new(window.width(), window.height()) * 0.5;
    if game.phase != Phase::Playing {
        return;
    }
    if game.ammo == 0 && game.reload_t <= 0.0 {
        bot.reload = true;
        return;
    }
    let Ok((camera, cam_gt, cam_tf)) = cam.single() else { return };
    // patlayan varil: yarıçapında en az iki düşman varsa ve sivil yoksa varile ateş et.
    // Yarıçapta bir düşman varken ikincisi yoldaysa (bekliyor / giriyor) ilkini bekletir: oyuncu gibi zamanlar.
    let mut hold = [Vec3::ZERO; 4];
    let mut n_hold = 0;
    let mut barrel_aim: Option<(Entity, Vec3)> = None;
    for (be, btf) in &barrels {
        let bp = btf.translation;
        let center = bp + Vec3::Y * BARREL_H * 0.5;
        if !in_view(cam_tf.translation, *cam_tf.forward(), center, 0.95) || !los_clear(&walls, cam_tf.translation, center) {
            continue;
        }
        let (mut inside, mut pending, mut civ) = (0, 0, false);
        for (_, a, tf) in &actors {
            match a.kind {
                Kind::Civilian => civ |= a.state != State::Dying && (in_blast(bp, tf.translation) || in_blast(bp, a.home)),
                Kind::Enemy => match a.state {
                    State::Ready | State::Aiming | State::Firing if in_blast(bp, tf.translation) => inside += 1,
                    // çıkış yolu zaten yarıçapta olan (yuvarlanan / kayan) düşman da patlamada ölür: içeride say.
                    // Yoksa bot ilk düşmanı, ikincisi daha giriş yaparken vurur (durak 3 varili hiç patlamıyordu).
                    State::Enter if in_blast(bp, tf.translation) && in_blast(bp, a.home) => inside += 1,
                    State::Wait | State::Enter if in_blast(bp, a.home) => pending += 1,
                    _ => {}
                },
            }
        }
        if civ {
            continue;
        }
        if inside >= 2 {
            barrel_aim = Some((be, center));
            break;
        }
        if inside >= 1 && pending >= 1 && n_hold < hold.len() {
            hold[n_hold] = bp;
            n_hold += 1;
        }
    }
    if let Some((be, center)) = barrel_aim {
        if bot.target != Some(be) {
            bot.target = Some(be);
            bot.seen_t = 0.0;
        }
        bot.seen_t += dt;
        if let Ok(v) = camera.world_to_viewport(cam_gt, center) {
            bot.cursor = bot.cursor.lerp(v, (dt * 12.0).min(1.0));
            if bot.seen_t > 0.3 && bot.cool <= 0.0 && bot.cursor.distance(v) < 6.0 {
                bot.fire = true;
                bot.cool = 0.35;
            }
        }
        return;
    }
    let mut best: Option<(f32, Entity, Vec3, bool)> = None;
    for (e, a, tf) in &actors {
        if a.kind != Kind::Enemy || !matches!(a.state, State::Ready | State::Aiming | State::Firing | State::Enter) {
            continue;
        }
        // varil için bekletilen düşman (ateş etmek üzere değilse) hedef alınmaz
        let urgent = matches!(a.state, State::Aiming | State::Firing) && a.t > a.fire_time * 0.6;
        if !urgent && hold[..n_hold].iter().any(|&bp| in_blast(bp, tf.translation)) {
            continue;
        }
        if !actor_visible(&walls, cam_tf, tf.translation) {
            continue;
        }
        let aiming = matches!(a.state, State::Aiming | State::Firing);
        let urgency = if aiming { 10.0 + a.t / a.fire_time } else { 5.0 - (tf.translation - cam_tf.translation).length() * 0.1 };
        if best.is_none_or(|(u, _, _, _)| urgency > u) {
            best = Some((urgency, e, tf.translation, aiming));
        }
    }
    let Some((_, target, feet, aiming)) = best else {
        bot.cursor = bot.cursor.lerp(center, (dt * 3.0).min(1.0));
        bot.target = None;
        return;
    };
    if bot.target != Some(target) {
        bot.target = Some(target);
        bot.seen_t = 0.0;
    }
    bot.seen_t += dt;
    let n = bot.kills;
    let mut point = feet + Vec3::Y * 1.2;
    if aiming && n % 4 == 3 {
        if let Some((_, gt)) = parts.iter().find(|(p, _)| p.owner == target && p.zone == Zone::Gun) {
            point = gt.translation();
        }
    } else if n % 5 == 4 {
        point = feet + Vec3::Y * 1.62;
    }
    if let Ok(v) = camera.world_to_viewport(cam_gt, point) {
        bot.cursor = bot.cursor.lerp(v, (dt * 12.0).min(1.0));
        if bot.seen_t > 0.45 && bot.cool <= 0.0 && bot.cursor.distance(v) < 6.0 {
            bot.fire = true;
            bot.cool = 0.35;
        }
    }
}

/// Test raporu: ekran görüntüleri, takılan düşmanlar, sonuç; bitince dosyaya yazar ve kapanır.
#[allow(clippy::too_many_arguments)]
pub(crate) fn bot_report(
    mut commands: Commands,
    mut bot: ResMut<Bot>,
    game: Res<Game>,
    walls: Res<Walls>,
    actors: Query<(Entity, &Actor, &Transform), Without<Camera3d>>,
    cam: Query<&Transform, With<Camera3d>>,
    mut stuck: Local<std::collections::HashMap<Entity, f32>>,
    mut last_stop: Local<usize>,
    mut exit: EventWriter<AppExit>,
    time: Res<Time>,
    adapter: Option<Res<bevy::render::renderer::RenderAdapterInfo>>,
) {
    use bevy::render::view::screenshot::{save_to_disk, Screenshot};
    if !bot.on || bot.done {
        return;
    }
    // ilk 3 saniye yükleme sayılmaz
    // ekran görüntüsü alınan karelerin ardından 4 kare ölçüme girmez (geri okuma takılması)
    if bot.t > 3.0 && bot.t - bot.shot_t > 0.15 {
        let d = time.delta_secs();
        bot.frames.push(d);
    }
    if bot.t - bot.shot_t > 4.0 {
        bot.shot_t = bot.t;
        bot.shot_n += 1;
        let _ = std::fs::create_dir_all("test_shots");
        let path = format!("test_shots/shot_{:02}.png", bot.shot_n);
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
    }
    if game.stop != *last_stop {
        *last_stop = game.stop;
        let line = format!("{:6.1}s ---- AREA {} (score {}, lives {})", bot.t, game.stop + 1, game.score, game.lives);
        bot.log.push(line);
    }
    // ekranda görünmeden 8 saniyeden uzun bekleyen düşman = hata
    if let Ok(cam) = cam.single() {
        for (e, a, tf) in &actors {
            if a.kind == Kind::Enemy && matches!(a.state, State::Ready | State::Aiming) && !actor_visible(&walls, cam, tf.translation) {
                let t = stuck.entry(e).or_insert(0.0);
                *t += time.delta_secs();
                if *t > 8.0 && *t < 8.0 + time.delta_secs() * 1.5 {
                    let line = format!("{:6.1}s STUCK enemy {:?} at {:.1?} (not visible for 8s)", bot.t, e, tf.translation);
                    bot.log.push(line);
                }
            }
        }
    }
    // her 10 saniyede bir: duraktaki düşmanların durumu
    if bot.t - bot.diag_t > 10.0 {
        bot.diag_t = bot.t;
        if let Ok(cam) = cam.single() {
            let mut lines = vec![format!("{:6.1}s DIAG stop={} moving={} cam={:.1?}", bot.t, game.stop + 1, game.moving, cam.translation)];
            for (e, a, tf) in &actors {
                let st = match a.state { State::Wait => "wait", State::Enter => "enter", State::Ready => "ready", State::Aiming => "aiming", State::Firing => "firing", State::Surrender => "surrender", State::Dying => "dying" };
                let vis = actor_visible(&walls, cam, tf.translation);
                let why = if vis {
                    String::new()
                } else {
                    let chest = tf.translation + Vec3::Y * 1.2;
                    let inv = in_view(cam.translation, *cam.forward(), chest, 0.95);
                    let d = chest - cam.translation;
                    let len = d.length();
                    let blk = walls.0.iter().find(|(c, h)| ray_aabb(cam.translation, d / len, *c, *h).is_some_and(|(t, _)| t < len - 0.25));
                    format!(" in_view={} blocker={:.1?}", inv, blk)
                };
                lines.push(format!("        {:?} {} {} pos={:.1?} visible={}{}", e, if a.kind == Kind::Enemy { "enemy" } else { "civ" }, st, tf.translation, vis, why));
            }
            bot.log.extend(lines);
        }
    }
    let finished = matches!(game.phase, Phase::Results | Phase::GameOver) || bot.t > 200.0;
    if finished {
        bot.done = true;
        let acc = if game.shots > 0 { game.hits * 100 / game.shots } else { 0 };
        let stuck_n = bot.log.iter().filter(|l| l.contains("STUCK")).count();
        let mut out = vec![
            "RUST COP OTOMATIK TEST".to_string(),
            format!("sonuc: {}", match game.phase { Phase::Results => "BOLUM BITTI", Phase::GameOver => "GAME OVER", Phase::Playing => "ZAMAN ASIMI" }),
            format!("sure: {:.1}s  skor: {}  can: {}  atis: {}  isabet: {} (%{})  justice: {}", bot.t, game.score, game.lives, game.shots, game.hits, acc, game.justice),
            format!("oyuncu vuruldu: {} kez (hepsi gorunur dusmandan)  takilan dusman: {}", bot.seen_hits, stuck_n),
            frame_stats(&bot.frames),
            // geçerli ana ses (yüzde); bot kipinde ayar dosyası okunmaz, varsayılan 1.0
            format!("SES: {}", (volume_override().unwrap_or(1.0) * 100.0).round() as i32),
            format!("gpu: {}", adapter.map(|a| format!("{} ({:?}, {:?})", a.name, a.device_type, a.backend)).unwrap_or_else(|| "?".into())),
            String::new(),
        ];
        out.extend(bot.log.iter().cloned());
        let _ = std::fs::write("test_log.txt", out.join("\n"));
        exit.write(AppExit::Success);
    }
}

/// Kare süresi özeti: ortalama FPS, %1 en düşük FPS, en kötü kare (ms).
pub(crate) fn frame_stats(frames: &[f32]) -> String {
    if frames.is_empty() {
        return "fps: veri yok".into();
    }
    let n = frames.len();
    let total: f32 = frames.iter().sum();
    let mut sorted = frames.to_vec();
    sorted.sort_by(|a, b| b.partial_cmp(a).unwrap());
    let k = (n / 100).max(1);
    let low: f32 = sorted[..k].iter().sum::<f32>() / k as f32;
    let over = |ms: f32| frames.iter().filter(|&&d| d * 1000.0 > ms).count();
    // kare süresi dağılımı (ms kovaları) — takılma deseni için
    let edges = [4.0f32, 8.0, 12.0, 15.0, 18.0, 22.0, 30.0, 50.0];
    let mut hist = vec![0usize; edges.len() + 1];
    for &d in frames {
        let ms = d * 1000.0;
        let i = edges.iter().position(|&e| ms < e).unwrap_or(edges.len());
        hist[i] += 1;
    }
    let hist_s: Vec<String> = hist.iter().enumerate().map(|(i, c)| format!("<{}:{}", edges.get(i).map(|e| e.to_string()).unwrap_or("+".into()), c)).collect();
    // ardışık kare süresi farkı: titreşim (jitter) ölçüsü
    let jitter: f32 = frames.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f32>() / (n.max(2) - 1) as f32;
    format!(
        "fps: ort {:.1}  %1 dusuk {:.1}  en kotu kare {:.1} ms  medyan {:.2} ms  jitter {:.2} ms  kare {}  >16.7ms: {}  >33ms: {}\nhist: {}",
        n as f32 / total,
        1.0 / low,
        sorted[0] * 1000.0,
        sorted[n / 2] * 1000.0,
        jitter * 1000.0,
        n,
        over(16.7),
        over(33.3),
        hist_s.join(" ")
    )
}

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

/// Ekranın sağ altındaki altıpatlar (kameraya bağlı). Silindir her atışta 60° döner.
pub(crate) fn spawn_view_gun(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, art: &Art, cam: Entity) {
    // ortam yansıması yok: tam metal kararır, o yüzden yarı metal + biraz pürüzlü (çelik grisi okunur)
    let steel = materials.add(StandardMaterial { base_color: Color::srgb(0.42, 0.44, 0.48), metallic: 0.45, perceptual_roughness: 0.38, ..default() });
    let steel_dark = materials.add(StandardMaterial { base_color: Color::srgb(0.13, 0.13, 0.15), metallic: 0.4, perceptual_roughness: 0.5, ..default() });
    let wood = flat(materials, Color::srgb(0.45, 0.25, 0.12));
    let brass = materials.add(StandardMaterial { base_color: Color::srgb(0.85, 0.65, 0.25), metallic: 0.9, perceptual_roughness: 0.3, ..default() });
    let sleeve = materials.add(StandardMaterial { base_color: Color::srgb(0.12, 0.2, 0.45), perceptual_roughness: 0.78, ..default() });
    let cuff = materials.add(StandardMaterial { base_color: Color::srgb(0.93, 0.93, 0.92), perceptual_roughness: 0.8, ..default() });
    let along_z = Quat::from_rotation_x(FRAC_PI_2); // silindir meshleri Y ekseninde, namlu yönüne çevir
    let gun = commands
        .spawn((ViewGun, Transform::from_xyz(0.3, -0.27, -0.6), Visibility::default()))
        .with_children(|g| {
            let mut b = |mesh: Mesh, mat: &Handle<StandardMaterial>, tf: Transform| {
                g.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(mat.clone()), tf));
            };
            b(Cylinder::new(0.017, 0.24).into(), &steel, Transform::from_xyz(0.0, 0.025, -0.15).with_rotation(along_z)); // namlu
            b(Cuboid::new(0.022, 0.016, 0.24).into(), &steel, Transform::from_xyz(0.0, 0.045, -0.15)); // üst ray
            b(Cuboid::new(0.008, 0.02, 0.012).into(), &steel_dark, Transform::from_xyz(0.0, 0.06, -0.26)); // arpacık
            b(Cuboid::new(0.046, 0.075, 0.13).into(), &steel, Transform::from_xyz(0.0, 0.01, 0.02)); // gövde
            b(Cuboid::new(0.02, 0.035, 0.03).into(), &steel_dark, Transform::from_xyz(0.0, 0.05, 0.085).with_rotation(Quat::from_rotation_x(-0.5))); // horoz
            b(Cuboid::new(0.012, 0.03, 0.05).into(), &steel_dark, Transform::from_xyz(0.0, -0.045, 0.03)); // tetik korkuluğu
            b(Cuboid::new(0.042, 0.14, 0.065).into(), &wood, Transform::from_xyz(0.0, -0.09, 0.105).with_rotation(Quat::from_rotation_x(0.3))); // kabza
            // el: avuç + kabzayı saran parmaklar + başparmak (yuvarlak hatlar)
            b(ell(Vec3::new(0.05, 0.058, 0.06), 16), &art.skin, Transform::from_xyz(0.004, -0.098, 0.112));
            for i in 0..4 {
                let y = -0.058 - i as f32 * 0.024;
                b(Capsule3d::new(0.011, 0.05).mesh().longitudes(10).latitudes(4).build(), &art.skin, Transform::from_xyz(0.004, y, 0.068).with_rotation(Quat::from_rotation_z(FRAC_PI_2)));
            }
            b(Capsule3d::new(0.012, 0.045).mesh().longitudes(10).latitudes(4).build(), &art.skin, Transform::from_xyz(-0.034, -0.025, 0.07).with_rotation(Quat::from_rotation_x(1.2)));
            // kol: ceket kolu + beyaz manşet
            b(taper(0.062, 0.36, 1.0, 1.0, 0.9, 1.08), &sleeve, Transform::from_xyz(0.02, -0.14, 0.4).with_rotation(Quat::from_rotation_x(FRAC_PI_2 - 0.12)));
            b(Cylinder::new(0.055, 0.03).mesh().resolution(14).build(), &cuff, Transform::from_xyz(0.012, -0.115, 0.185).with_rotation(Quat::from_rotation_x(FRAC_PI_2 - 0.12)));
        })
        .id();
    // dönen silindir: 6 hazne + pirinç fişek dipleri (dönüşü görünür olsun)
    let cyl = commands
        .spawn((ViewCylinder { angle: 0.0, spin: 0.0 }, Transform::from_xyz(0.0, 0.003, 0.0), Visibility::default()))
        .with_children(|c| {
            c.spawn((Mesh3d(meshes.add(Cylinder::new(0.043, 0.08))), MeshMaterial3d(steel.clone()), Transform::from_rotation(along_z)));
            for i in 0..6 {
                let a = i as f32 * TAU / 6.0;
                let (x, y) = (a.cos() * 0.027, a.sin() * 0.027);
                // olukler
                c.spawn((Mesh3d(meshes.add(Cuboid::new(0.012, 0.012, 0.07))), MeshMaterial3d(steel_dark.clone()), Transform::from_xyz((a + 0.52).cos() * 0.041, (a + 0.52).sin() * 0.041, 0.0)));
                // arkadan görünen fişek dipleri
                c.spawn((Mesh3d(meshes.add(Cylinder::new(0.009, 0.004))), MeshMaterial3d(brass.clone()), Transform::from_xyz(x, y, 0.041).with_rotation(along_z)));
            }
        })
        .id();
    let flash = commands
        .spawn((ViewFlash, Mesh3d(art.flash.clone()), MeshMaterial3d(art.flash_m.clone()), Transform::from_xyz(0.0, 0.025, -0.32).with_rotation(Quat::from_rotation_x(FRAC_PI_2)).with_scale(Vec3::new(0.75, 0.9, 0.75)), Visibility::Hidden))
        .id();
    let light = commands
        .spawn((ViewLight, PointLight { intensity: 0.0, range: 14.0, color: Color::srgb(1.0, 0.8, 0.45), shadows_enabled: false, ..default() }, Transform::from_xyz(0.0, 0.05, -0.4)))
        .id();
    commands.entity(gun).add_children(&[cyl, flash, light]);
    commands.entity(cam).add_child(gun);
}


// ================================================================ shooting

pub(crate) fn ray_aabb(o: Vec3, d: Vec3, c: Vec3, h: Vec3) -> Option<(f32, Vec3)> {
    let mut tmin = f32::MIN;
    let mut tmax = f32::MAX;
    let mut n = Vec3::ZERO;
    for i in 0..3 {
        if d[i].abs() < 1e-6 {
            if o[i] < c[i] - h[i] || o[i] > c[i] + h[i] {
                return None;
            }
            continue;
        }
        let t1 = (c[i] - h[i] - o[i]) / d[i];
        let t2 = (c[i] + h[i] - o[i]) / d[i];
        let (tn, tf, sign) = if t1 < t2 { (t1, t2, -1.0) } else { (t2, t1, 1.0) };
        if tn > tmin {
            tmin = tn;
            n = Vec3::ZERO;
            n[i] = sign;
        }
        tmax = tmax.min(tf);
        if tmin > tmax {
            return None;
        }
    }
    (tmin > 0.0).then_some((tmin, n))
}

pub(crate) fn popup(commands: &mut Commands, at: Vec2, text: &str, color: Color) {
    // Oyunun yazı tipi doğuşta verilir (komut içinde kaynak okunur): ikinci karede yazı tipi değişmez.
    let text = text.to_owned();
    commands.queue(move |world: &mut World| {
        let tf = match world.get_resource::<crate::hud::UiFont>() {
            Some(f) => TextFont { font: f.0.clone(), font_size: 26.0, ..default() },
            None => TextFont { font_size: 24.0, ..default() },
        };
        world.spawn((
            Popup { vy: -70.0 },
            Lifetime(0.8),
            Text::new(text),
            tf,
            TextColor(color),
            TextShadow::default(),
            Node { position_type: PositionType::Absolute, left: Val::Px(at.x + 18.0), top: Val::Px(at.y - 30.0), ..default() },
            GlobalZIndex(15),
        ));
    });
}

pub(crate) fn reload_tick(mut commands: Commands, mut game: ResMut<Game>, sfx: Option<Res<Sfx>>, time: Res<Time>) {
    if game.reload_t > 0.0 {
        game.reload_t -= time.delta_secs();
        if game.reload_t <= 0.0 {
            game.reload_t = 0.0;
            game.ammo = MAX_AMMO;
            if let Some(sfx) = sfx {
                play(&mut commands, &sfx.reload_close, 0.9, 1.0);
            }
        }
    }
    if game.recoil > 0.0 {
        game.recoil -= time.delta_secs();
    }
    if game.dry > 0.0 {
        game.dry = (game.dry - time.delta_secs()).max(0.0);
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn shoot(
    mut commands: Commands,
    art: Option<Res<Art>>,
    mut game: ResMut<Game>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    cam: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    mut actors: Query<&mut Actor>,
    rigs: Query<&Rig>,
    parts: Query<(&Part, &GlobalTransform)>,
    walls: Query<(&GlobalTransform, &Collider)>,
    mut bot: ResMut<Bot>,
    sfx: Option<Res<Sfx>>,
    time: Res<Time>,
    muzzle: Query<&GlobalTransform, With<ViewFlash>>,
    (barrels, mut barrel_hits, car, mut car_hits, aim): (Query<(Entity, &GlobalTransform), With<Barrel>>, EventWriter<BarrelHit>, Option<Res<Car>>, EventWriter<CarHit>, Res<Aim>),
) {
    let Some(art) = art else { return };
    let Some(sfx) = sfx else { return };
    if game.phase != Phase::Playing {
        return;
    }
    let Ok(window) = windows.single() else { return };
    let size = Vec2::new(window.width(), window.height());
    let now = time.elapsed_secs();
    // girdi: fare ya da test oyuncusu
    let (cursor, fire, reload_btn) = if bot.on {
        let f = bot.fire;
        let r = bot.reload;
        bot.fire = false;
        bot.reload = false;
        (Some(bot.cursor), f, r)
    } else if aim.block_click {
        // pencereye odağı geri veren tıklama: ateş de şarjör de sayılmaz
        (window.cursor_position(), false, keys.just_pressed(KeyCode::KeyR))
    } else {
        (window.cursor_position(), mouse.just_pressed(MouseButton::Left), mouse.just_pressed(MouseButton::Right) || keys.just_pressed(KeyCode::KeyR))
    };

    // şarjör: sağ tık, R, ya da ekranın kenarına ateş (Virtua Cop gibi)
    let edge = cursor.is_none_or(|c| c.x < 14.0 || c.y < 14.0 || c.x > size.x - 14.0 || c.y > size.y - 14.0);
    if reload_btn || (fire && edge) {
        if game.reload_t <= 0.0 && game.ammo < MAX_AMMO {
            play(&mut commands, &sfx.reload_open, 0.8, 1.0);
        }
        game.start_reload();
        return;
    }
    if !fire || game.reload_t > 0.0 {
        return;
    }
    if game.ammo == 0 {
        // boş tetik: yalnız tık sesi + küçük silah seğirmesi; doldurma oyuncudan gelir
        play(&mut commands, &sfx.click, 0.8, 1.0);
        game.dry = 0.12;
        return;
    }
    let Some(cursor) = cursor else { return };
    let Ok((camera, cam_tf)) = cam.single() else { return };
    let Ok(ray) = camera.viewport_to_world(cam_tf, cursor) else { return };
    game.ammo -= 1;
    game.shots += 1;
    game.recoil = 0.09;
    play(&mut commands, &sfx.shot, 1.0, 0.94 + jitter(now) * 0.12);
    play(&mut commands, &sfx.tick, 0.5, 1.0);

    let o = ray.origin;
    let d: Vec3 = *ray.direction;
    let muzzle_pos = muzzle.single().map(|g| g.translation()).unwrap_or(o);
    // namlu dumanı (dünyada kalır, kamera ilerleyince geride kalır)
    for i in 0..2 {
        spawn_puff(&mut commands, &art, muzzle_pos + d * 0.05, d * 0.9 + Vec3::Y * 0.15, 0.7, (0.03, 0.22), false, 0.22, now + i as f32 * 2.3);
    }

    let mut wall: Option<(f32, Vec3)> = None;
    for (gt, col) in &walls {
        if let Some((t, n)) = ray_aabb(o, d, gt.translation(), col.half) {
            if wall.is_none_or(|(bt, _)| t < bt) {
                wall = Some((t, n));
            }
        }
    }
    if d.y < 0.0 {
        let t = -o.y / d.y;
        if wall.is_none_or(|(bt, _)| t < bt) {
            wall = Some((t, Vec3::Y));
        }
    }

    // vücut parçalarıyla ışın testi (parçanın kendi dönmüş kutusu)
    let mut best: Option<(f32, Entity, Zone, Vec3)> = None;
    for (part, gt) in &parts {
        let Ok(a) = actors.get(part.owner) else { continue };
        if matches!(a.state, State::Wait | State::Dying | State::Surrender) {
            continue;
        }
        if part.zone == Zone::Gun && !matches!(a.state, State::Aiming | State::Firing) {
            continue;
        }
        let inv = gt.affine().inverse();
        let lo = inv.transform_point3(o);
        let ld = inv.transform_vector3(d);
        if let Some((t, _)) = ray_aabb(lo, ld, Vec3::ZERO, part.half) {
            // silah her zaman öncelikli (Justice Shot kolay olsun)
            let better = match best {
                None => true,
                Some((bt, _, bz, _)) => (part.zone == Zone::Gun && bz != Zone::Gun && t < bt + 0.3) || (t < bt && bz != Zone::Gun),
            };
            if better {
                best = Some((t, part.owner, part.zone, gt.translation()));
            }
        }
    }

    // patlayan varil: kurşunun ilk çarptığı şeyse patlar (barrel.rs işler)
    let mut barrel: Option<(f32, Entity)> = None;
    for (be, gt) in &barrels {
        let c = gt.translation() + Vec3::Y * BARREL_H * 0.5;
        if let Some((t, _)) = ray_aabb(o, d, c, Vec3::new(BARREL_R, BARREL_H * 0.5, BARREL_R)) {
            if barrel.is_none_or(|(bt, _)| t < bt) {
                barrel = Some((t, be));
            }
        }
    }
    if let Some((bt, be)) = barrel {
        if wall.is_none_or(|(wt, _)| bt < wt) && best.is_none_or(|(at, ..)| bt < at) {
            spawn_tracer(&mut commands, &art, muzzle_pos, o + d * bt, 260.0);
            game.hits += 1;
            barrel_hits.write(BarrelHit { barrel: be, cursor });
            return;
        }
    }

    // araba (durak 5): kurşunun ilk çarptığı şeyse parça hasarı (car.rs işler). Kırık cam ve kopmuş parça
    // engel değil: camın arkasındaki düşman cam kırılınca vurulur.
    if let Some((ct, part)) = car.as_ref().and_then(|c| c.ray(o, d)) {
        if wall.is_none_or(|(wt, _)| ct < wt) && best.is_none_or(|(at, ..)| ct < at) {
            spawn_tracer(&mut commands, &art, muzzle_pos, o + d * ct, 260.0);
            car_hits.write(CarHit { part, point: o + d * ct, dir: d, cursor });
            return;
        }
    }

    match (best, wall) {
        (Some((t, owner, zone, part_pos)), w) if w.is_none_or(|(wt, _)| t < wt + 0.2) => {
            let hit_point = o + d * t;
            spawn_tracer(&mut commands, &art, muzzle_pos, hit_point, 260.0);
            spawn_sparks(&mut commands, &art, hit_point - d * 0.08, -d, 5, 3.0, now);
            // vuruş parlaması + kumaş tozu
            commands.spawn((Mesh3d(art.flash.clone()), MeshMaterial3d(art.flash_m.clone()), Transform::from_translation(hit_point - d * 0.1).with_scale(Vec3::splat(0.7)), Lifetime(0.04), NotShadowCaster));
            spawn_puff(&mut commands, &art, hit_point - d * 0.12, -d * 0.6 + Vec3::Y * 0.2, 0.5, (0.08, 0.35), true, 0.35, now + 4.0);
            let Ok(mut a) = actors.get_mut(owner) else { return };
            // sivil vurulunca düşman vuruş sesi yerine kendi sesi (perde sabit)
            if a.kind == Kind::Civilian {
                play(&mut commands, &sfx.civilian, 0.8, 1.0);
            } else {
                play(&mut commands, &sfx.hit, 0.9, 0.9 + jitter(now + 1.0) * 0.2);
            }
            game.hitmark = 0.25;
            game.killmark = a.kind == Kind::Enemy && zone != Zone::Gun;
            if bot.on {
                bot.kills += 1;
                let line = format!("{:6.1}s HIT stop={} zone={} kind={}", bot.t, game.stop + 1, match zone { Zone::Head => "head", Zone::Gun => "gun(justice)", Zone::Body => "body", Zone::Limb => "limb" }, if a.kind == Kind::Enemy { "enemy" } else { "CIVILIAN" });
                bot.log.push(line);
            }
            let right = cam_tf.right();
            a.hit_dir = if (hit_point - a.home).dot(*right) > 0.0 { 1.0 } else { -1.0 };
            match a.kind {
                Kind::Enemy => {
                    game.hits += 1;
                    let pts = match zone {
                        Zone::Gun => {
                            game.justice += 1;
                            a.state = State::Surrender;
                            a.t = 0.0;
                            // silah elinden uçar
                            if let Ok(rig) = rigs.get(owner) {
                                if let Some(g) = rig.gun {
                                    commands.entity(g).insert(Visibility::Hidden);
                                }
                            }
                            commands.spawn((
                                Mesh3d(art.gun.clone()),
                                MeshMaterial3d(art.metal.clone()),
                                Transform::from_translation(part_pos),
                                Flying { vel: Vec3::new(a.hit_dir * 2.0, 5.0, 0.0), spin: Vec3::new(12.0, 3.0, 8.0) },
                                Lifetime(1.2),
                            ));
                            popup(&mut commands, cursor, "JUSTICE SHOT! 1000", Color::srgb(0.4, 1.0, 1.0));
                            1000
                        }
                        Zone::Head => {
                            a.headshot = true;
                            popup(&mut commands, cursor, "HEAD SHOT 500", Color::srgb(1.0, 0.6, 0.2));
                            500
                        }
                        _ => {
                            // nişan alırken: dört eşit dilim 100 / 200 / 300 / 400 (en hızlı %25'lik dilim 400);
                            // nişan almıyorsa sabit 200 (eskisi gibi)
                            let pts = if a.state == State::Aiming {
                                let quick = 1.0 - (a.t / a.fire_time).clamp(0.0, 1.0);
                                100 + ((quick * 4.0) as i32).min(3) * 100
                            } else {
                                200
                            };
                            popup(&mut commands, cursor, &pts.to_string(), Color::srgb(1.0, 0.95, 0.4));
                            pts
                        }
                    };
                    game.score += pts;
                    if a.state != State::Surrender {
                        a.state = State::Dying;
                        a.t = 0.0;
                    }
                }
                Kind::Civilian => {
                    game.score -= 500;
                    game.damage();
                    a.state = State::Dying;
                    a.t = 0.0;
                    popup(&mut commands, cursor, "CIVILIAN! -500", Color::srgb(1.0, 0.3, 0.3));
                }
            }
        }
        (_, Some((t, n))) => {
            play(&mut commands, &sfx.ricochet, 0.45, 0.85 + jitter(now + 2.0) * 0.3);
            let p = o + d * t + n * 0.006;
            spawn_tracer(&mut commands, &art, muzzle_pos, p, 260.0);
            commands.spawn((
                Mesh3d(art.hole.clone()),
                MeshMaterial3d(art.hole_m.clone()),
                Transform::from_translation(p).with_rotation(Quat::from_rotation_arc(Vec3::Z, n)),
                Lifetime(10.0),
                NotShadowCaster,
            ));
            // sekme: kıvılcım + yüzeyden toz bulutu
            spawn_sparks(&mut commands, &art, p + n * 0.02, n, 6, 4.0, now + 9.0);
            for i in 0..3 {
                let side = n.any_orthonormal_vector() * (i as f32 - 1.0) * 0.35;
                spawn_puff(&mut commands, &art, p + n * 0.08, n * (1.0 + i as f32 * 0.3) + side + Vec3::Y * 0.2, 0.9 + i as f32 * 0.2, (0.1, 0.55), true, 0.45, now + i as f32 * 5.1);
            }
        }
        _ => {
            spawn_tracer(&mut commands, &art, muzzle_pos, o + d * 60.0, 260.0);
        }
    }
}


/// Tabancanın yumuşak hareket durumu (yaylı geri tepme, gecikmeli nişan, salınım).
#[derive(Default)]
pub(crate) struct GunMotion {
    pub(crate) aim: Quat,
    pub(crate) offset: Vec3,
    pub(crate) kick: f32,
    pub(crate) kick_vel: f32,
    pub(crate) last_shots: u32,
    pub(crate) ejected: bool,
    pub(crate) t: f32,
}

pub(crate) fn smooth(rate: f32, dt: f32) -> f32 {
    1.0 - (-rate * dt).exp()
}

pub(crate) fn ease_in_out(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Altıpatlar: nişangâhı gecikmeyle takip eder, nefes alır gibi salınır, yaylı geri teper,
/// her atışta silindir 60° döner. Şarjörde silah kalkar, silindir açılır, boş kovanlar düşer.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(crate) fn view_gun(
    mut commands: Commands,
    mut st: Local<GunMotion>,
    windows: Query<&Window, With<PrimaryWindow>>,
    game: Res<Game>,
    art: Option<Res<Art>>,
    time: Res<Time>,
    cam: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    mut gun: Query<&mut Transform, (With<ViewGun>, Without<ViewCylinder>, Without<ViewFlash>)>,
    mut cyl: Query<(&mut Transform, &mut ViewCylinder, &GlobalTransform), (Without<ViewGun>, Without<ViewFlash>)>,
    mut flash: Query<&mut Visibility, With<ViewFlash>>,
    mut light: Query<&mut PointLight, With<ViewLight>>,
    sfx: Option<Res<Sfx>>,
    bot: Res<Bot>,
) {
    let Some(art) = art else { return };
    let Ok(window) = windows.single() else { return };
    let Ok((camera, cam_tf)) = cam.single() else { return };
    let Ok(mut tf) = gun.single_mut() else { return };
    let dt = time.delta_secs().min(0.05);
    st.t += dt;
    if st.aim == Quat::from_xyzw(0.0, 0.0, 0.0, 0.0) {
        st.aim = Quat::IDENTITY;
    }
    let size = Vec2::new(window.width(), window.height());
    let cursor = if bot.on { bot.cursor } else { window.cursor_position().unwrap_or(size * 0.5) };
    let ndc = (cursor / size) * 2.0 - Vec2::ONE; // -1..1

    // 1) nişan: silah imlece doğru kısmen döner ve hafifçe kayar, ikisi de gecikmeli
    let base = Vec3::new(0.3, -0.27, -0.6);
    let mut want_aim = Quat::IDENTITY;
    if let Ok(ray) = camera.viewport_to_world(cam_tf, cursor) {
        let target_local = cam_tf.affine().inverse().transform_point3(ray.origin + *ray.direction * 12.0);
        want_aim = Quat::IDENTITY.slerp(Quat::from_rotation_arc(Vec3::NEG_Z, (target_local - base).normalize()), 0.7);
    }
    st.aim = st.aim.slerp(want_aim, smooth(14.0, dt));
    let want_off = Vec3::new(ndc.x * 0.05, -ndc.y * 0.035, 0.0);
    st.offset = st.offset.lerp(want_off, smooth(10.0, dt));

    // 2) yaylı geri tepme: her yeni atışta darbe, sonra sönümlü salınımla geri gelir
    if game.shots > st.last_shots {
        st.kick_vel += 14.0;
    }
    if game.shots < st.last_shots {
        st.kick = 0.0;
        st.kick_vel = 0.0;
    }
    st.last_shots = game.shots;
    let acc = -260.0 * st.kick - 20.0 * st.kick_vel;
    st.kick_vel += acc * dt;
    st.kick += st.kick_vel * dt;

    // 3) nefes salınımı + yürürken sallanma
    let sway = Vec3::new((st.t * 1.3).sin() * 0.004, (st.t * 2.1).sin() * 0.003, 0.0);
    let walk = if game.moving { Vec3::new((st.t * 4.5).sin() * 0.012, -(st.t * 9.0).sin().abs() * 0.012, 0.0) } else { Vec3::ZERO };

    // boş tetik seğirmesi (namlu ışığı yok): kısa, küçük bir geri-ileri hareket
    let twitch = (game.dry / 0.12 * PI).sin().max(0.0);
    let mut pos = base + st.offset + sway + walk + Vec3::new(0.0, st.kick * 0.03 + twitch * 0.004, st.kick * 0.09 + twitch * 0.012);
    let mut rot = st.aim * Quat::from_rotation_x(st.kick * 0.55 + twitch * 0.06) * Quat::from_rotation_z(-st.kick * 0.08);

    // 4) şarjör: kalk (0-0.25), silindir açık + kovanlar düşer (0.25-0.75), kapan ve in (0.75-1)
    let mut swing = 0.0;
    let mut reloading = false;
    if game.reload_t > 0.0 {
        reloading = true;
        let p = 1.0 - game.reload_t / RELOAD_TIME;
        let up = ease_in_out(p / 0.25) * (1.0 - ease_in_out((p - 0.75) / 0.25));
        pos += Vec3::new(-0.08, 0.02, 0.1) * up;
        rot = rot * Quat::from_rotation_x(1.0 * up) * Quat::from_rotation_z(0.9 * up);
        swing = ease_in_out((p - 0.2) / 0.12) * (1.0 - ease_in_out((p - 0.72) / 0.1));
        if p > 0.35 && !st.ejected {
            st.ejected = true;
            if let Some(sfx) = &sfx {
                play(&mut commands, &sfx.casings, 0.7, 1.0);
            }
            if let Ok((_, _, cyl_gt)) = cyl.single() {
                let origin = cyl_gt.translation();
                for i in 0..6 {
                    let a = i as f32 * TAU / 6.0;
                    commands.spawn((
                        Mesh3d(art.casing.clone()),
                        MeshMaterial3d(art.brass.clone()),
                        Transform::from_translation(origin).with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
                        Flying { vel: Vec3::new(a.cos() * 0.4, -0.5 - a.sin().abs() * 0.4, a.sin() * 0.3), spin: Vec3::new(9.0, 4.0, 6.0) },
                        Lifetime(0.7),
                    ));
                }
            }
        }
    } else {
        st.ejected = false;
    }
    tf.translation = pos;
    tf.rotation = rot;

    if let Ok((mut ct, mut c, _)) = cyl.single_mut() {
        let step = TAU / 6.0;
        let target = game.shots as f32 * step;
        if (target - c.angle).abs() > TAU {
            c.angle = target; // yeni oyun
        }
        c.angle += (target - c.angle) * smooth(25.0, dt);
        if reloading && swing > 0.5 {
            c.spin = (c.spin + dt * 22.0) % TAU;
        } else {
            let snap = (c.spin / step).round() * step;
            c.spin += (snap - c.spin) * smooth(12.0, dt);
        }
        ct.translation = Vec3::new(-0.065 * swing, 0.003 - 0.022 * swing, 0.0);
        ct.rotation = Quat::from_rotation_y(-0.7 * swing) * Quat::from_rotation_z(c.angle + c.spin);
    }
    if let Ok(mut fv) = flash.single_mut() {
        *fv = if game.recoil > 0.05 { Visibility::Visible } else { Visibility::Hidden };
    }
    // namlu ateşi çevreyi bir anlığına aydınlatır
    if let Ok(mut l) = light.single_mut() {
        l.intensity = (game.recoil / 0.09).clamp(0.0, 1.0).powi(2) * 1_200_000.0;
    }
}

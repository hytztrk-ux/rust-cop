#![allow(unused_imports)]
use bevy::pbr::NotShadowCaster;
use bevy::prelude::*;
use std::f32::consts::TAU;
use crate::prelude::*;
use crate::state::State;

// ================================================================ patlayan varil (Virtua Cop gibi)

/// Patlama yarıçapı (yerde, metre). İçindeki bütün düşmanlar ölür, sivil varsa sivil vuruşu sayılır.
pub(crate) const BARREL_RADIUS: f32 = 3.0;
/// Varil yüksekliği ve yarıçapı.
pub(crate) const BARREL_H: f32 = 0.9;
pub(crate) const BARREL_R: f32 = 0.3;
/// Patlamada ölen her düşman için puan.
pub(crate) const BARREL_KILL_PTS: i32 = 1000;
/// Çoklu indirme ödülü: ilk düşmandan sonraki her düşman için ek puan.
pub(crate) const BARREL_MULTI_BONUS: i32 = 1500;
/// Varil yerleri (durak, ayak konumu). Kurallar: kamera yolundan >= 1.4 m yatay (kamera 1.7 m'den geçer,
/// clear_path 1.6 m), durak kamerasından > 4.5 m, sivil yarıçap + 0.4 m dışında ve kameradan >= MIN_SEP_DEG.
/// Konumlar build_level sonrası NİHAİ ayak konumlarına göre seçildi (STOPS verisi değil; bot modunda
/// test_log.txt'deki HOMES satırları). Durak 1: soldan kayan + sandık arkasından yükselen düşman (0.5 sn arayla);
/// durak 3: koridorda soldan çıkan + sağdan yuvarlanan; durak 4: sandık arkası + soldan kayan (+ kapıdaki).
/// Varil, sandık siperlerinin kameradan bakınca arkasında kalmayacak yerde.
/// Durak 4: soldan çıkan (-7.5,-23.7) ile sandık arkasından yükselen (-6.8,-24.9) düşmanın arası; konteyner
/// ucu (z > -22.8) ile sandık (z < -24.0) arasındaki boşlukta, ikisinin de arkasında kalmaz. Sivil sağda (~24 derece).
pub(crate) const BARREL_SPOTS: [(usize, Vec3); 3] = [(0, Vec3::new(-2.0, 0.0, 8.0)), (2, Vec3::new(5.6, 0.0, -15.2)), (3, Vec3::new(-6.8, 0.0, -23.3))];

#[derive(Component)]
pub(crate) struct Barrel;

/// Varil parçası: yere çarpınca seker, sonra yerde durur (fx::flying işler).
#[derive(Component)]
pub(crate) struct Debris;
/// Parçanın yerde durduğu merkez yüksekliği (zemin y=0; parça/kapak ~0.05 m kalın).
pub(crate) const DEBRIS_REST_Y: f32 = 0.03;

/// Oyuncunun kurşunu bir varile isabet etti (shoot yazar, barrel_explode okur).
#[derive(Event)]
pub(crate) struct BarrelHit {
    pub(crate) barrel: Entity,
    pub(crate) cursor: Vec2,
}

/// Patlama efektleri için hazır mesh ve malzemeler (patlama anında yeni varlık eklenmez).
#[derive(Resource)]
pub(crate) struct BarrelArt {
    pub(crate) sphere: Handle<Mesh>,
    pub(crate) chunk: Handle<Mesh>,
    pub(crate) lid: Handle<Mesh>,
    pub(crate) scorch: Handle<Mesh>,
    pub(crate) red: Handle<StandardMaterial>,
    pub(crate) scorch_m: Handle<StandardMaterial>,
    /// ateş topu kademeleri: beyaz-sarı -> turuncu -> kırmızı -> is
    pub(crate) fire: [Handle<StandardMaterial>; 4],
}

/// Ateş topu: büyür, yükselir, rengi kararır.
#[derive(Component)]
pub(crate) struct Fireball {
    pub(crate) vel: Vec3,
    pub(crate) age: f32,
    pub(crate) life: f32,
    pub(crate) size: (f32, f32),
    pub(crate) level: usize,
}

/// Patlama ışığı: hızla söner.
#[derive(Component)]
pub(crate) struct BlastLight {
    pub(crate) age: f32,
}

const BLAST_LIGHT: f32 = 4.0e6;
const BLAST_LIGHT_TIME: f32 = 0.3;

/// Nokta patlama alanında mı? (yerde yarıçap, yükseklik farkı 1.5 m'den az: konteyner tepesi hariç)
pub(crate) fn in_blast(barrel: Vec3, p: Vec3) -> bool {
    Vec2::new(p.x - barrel.x, p.z - barrel.z).length() < BARREL_RADIUS && (p.y - barrel.y).abs() < 1.5
}

/// Varilleri kurar. Kural denetimi başarısız olan varil konmaz (stderr UYARI, bot modunda test_log.txt).
pub(crate) fn setup_barrels(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, level: Res<Level>, mut bot: ResMut<Bot>) {
    // parlak kırmızı + sarı tehlike bandı: düz renkli limanda hemen göze çarpsın
    let red = materials.add(StandardMaterial { base_color: Color::srgb(0.82, 0.07, 0.04), emissive: LinearRgba::rgb(0.35, 0.02, 0.0), perceptual_roughness: 0.55, metallic: 0.15, ..default() });
    let yellow = materials.add(StandardMaterial { base_color: Color::srgb(1.0, 0.82, 0.05), emissive: LinearRgba::rgb(0.3, 0.22, 0.0), perceptual_roughness: 0.6, ..default() });
    let black = flat(&mut materials, Color::srgb(0.08, 0.08, 0.09));
    let lid_m = flat(&mut materials, Color::srgb(0.55, 0.08, 0.05));
    let body = meshes.add(Cylinder::new(BARREL_R, BARREL_H).mesh().resolution(16).build());
    let band = meshes.add(Cylinder::new(BARREL_R + 0.008, 0.16).mesh().resolution(16).build());
    let ring = meshes.add(Cylinder::new(BARREL_R + 0.014, 0.035).mesh().resolution(16).build());
    let stripe = meshes.add(Cuboid::new(0.05, 0.165, 0.03));
    let cap = meshes.add(Cylinder::new(0.05, 0.05).mesh().resolution(8).build());
    let lid = meshes.add(Cylinder::new(BARREL_R * 0.92, 0.03).mesh().resolution(16).build());
    if bot.on {
        // yerleşim için: build_level sonrası nihai ayak konumları
        for (si, st) in level.stops.iter().enumerate() {
            let homes: Vec<String> = st.iter().map(|p| format!("{}({:.1},{:.1})", if p.kind == Kind::Enemy { "e" } else { "c" }, p.home.x, p.home.z)).collect();
            let line = format!("HOMES stop={} {}", si + 1, homes.join(" "));
            bot.log.push(line);
        }
    }
    for (stop, pos) in BARREL_SPOTS {
        let cam = STOPS[stop].cam;
        let mut civ_d = f32::MAX;
        let mut civ_deg = f32::MAX;
        for p in level.stops[stop].iter().filter(|p| p.kind == Kind::Civilian) {
            civ_d = civ_d.min(Vec2::new(p.home.x - pos.x, p.home.z - pos.z).length());
            // pay = açı - gereken açı (sivil kameraya yakınsa daha büyük açı gerekir)
            let (a, b) = (p.home + Vec3::Y, pos + Vec3::Y * 0.5);
            civ_deg = civ_deg.min(angular_sep_deg(cam, a, b) - required_sep_front_deg(cam, a, b, BARREL_R) + MIN_SEP_DEG);
        }
        let enemies: Vec<String> = level.stops[stop]
            .iter()
            .filter(|p| p.kind == Kind::Enemy && in_blast(pos, p.home))
            .map(|p| format!("({:.1},{:.1})", p.home.x, p.home.z))
            .collect();
        let ok = civ_d > BARREL_RADIUS + 0.4 && civ_deg >= MIN_SEP_DEG;
        let line = format!(
            "BARREL_POS stop={} pos=({:.1},{:.1}) civ_dist={:.1} civ_deg={:.1} enemies_in_radius={} {}",
            stop + 1,
            pos.x,
            pos.z,
            civ_d,
            civ_deg,
            enemies.join(" "),
            if ok { "ok" } else { "ATLANDI" }
        );
        if !ok {
            eprintln!("UYARI: {line}");
        }
        if bot.on {
            bot.log.push(line);
        }
        if !ok {
            continue;
        }
        commands.spawn((Barrel, Transform::from_translation(pos), Visibility::default())).with_children(|b| {
            b.spawn((Mesh3d(body.clone()), MeshMaterial3d(red.clone()), Transform::from_xyz(0.0, BARREL_H * 0.5, 0.0)));
            b.spawn((Mesh3d(band.clone()), MeshMaterial3d(yellow.clone()), Transform::from_xyz(0.0, BARREL_H * 0.55, 0.0)));
            // çember kabartmaları
            for y in [0.03, BARREL_H * 0.28, BARREL_H * 0.82, BARREL_H - 0.02] {
                b.spawn((Mesh3d(ring.clone()), MeshMaterial3d(black.clone()), Transform::from_xyz(0.0, y, 0.0)));
            }
            // tehlike bandındaki eğik siyah şeritler
            for i in 0..10 {
                let a = i as f32 * TAU / 10.0;
                let r = BARREL_R + 0.012;
                b.spawn((
                    Mesh3d(stripe.clone()),
                    MeshMaterial3d(black.clone()),
                    Transform::from_xyz(a.sin() * r, BARREL_H * 0.55, a.cos() * r).with_rotation(Quat::from_rotation_y(a) * Quat::from_rotation_z(0.6)),
                ));
            }
            b.spawn((Mesh3d(lid.clone()), MeshMaterial3d(lid_m.clone()), Transform::from_xyz(0.0, BARREL_H + 0.005, 0.0)));
            b.spawn((Mesh3d(cap.clone()), MeshMaterial3d(black.clone()), Transform::from_xyz(0.14, BARREL_H + 0.02, 0.06)));
        });
    }
    let mut fire_m = |c: Color, e: LinearRgba| materials.add(StandardMaterial { base_color: c, emissive: e, alpha_mode: AlphaMode::Blend, perceptual_roughness: 1.0, ..default() });
    let fire = [
        fire_m(Color::srgba(1.0, 0.95, 0.7, 0.95), LinearRgba::rgb(14.0, 9.0, 3.5)),
        fire_m(Color::srgba(1.0, 0.55, 0.1, 0.85), LinearRgba::rgb(9.0, 3.0, 0.4)),
        fire_m(Color::srgba(0.7, 0.18, 0.05, 0.6), LinearRgba::rgb(2.5, 0.45, 0.08)),
        fire_m(Color::srgba(0.12, 0.1, 0.09, 0.4), LinearRgba::BLACK),
    ];
    let scorch_m = materials.add(StandardMaterial { base_color: Color::srgba(0.03, 0.03, 0.03, 0.8), alpha_mode: AlphaMode::Blend, unlit: true, ..default() });
    commands.insert_resource(BarrelArt {
        sphere: meshes.add(Sphere::new(1.0).mesh().ico(2).unwrap()),
        chunk: meshes.add(Cuboid::new(0.2, 0.05, 0.26)),
        lid,
        scorch: meshes.add(Plane3d::default().mesh().size(2.8, 2.8)),
        red,
        scorch_m,
        fire,
    });
}

/// Vurulan varil patlar: yarıçaptaki düşmanlar ölür (puan + çoklu indirme ödülü), sivil varsa ceza.
/// Oyuncu hiçbir zaman hasar almaz.
#[allow(clippy::too_many_arguments)]
pub(crate) fn barrel_explode(
    mut commands: Commands,
    mut hits: EventReader<BarrelHit>,
    barrels: Query<&Transform, With<Barrel>>,
    mut actors: Query<(&mut Actor, &Transform), Without<Barrel>>,
    mut game: ResMut<Game>,
    mut bot: ResMut<Bot>,
    art: Option<Res<Art>>,
    bart: Option<Res<BarrelArt>>,
    sfx: Option<Res<Sfx>>,
    cam: Query<&GlobalTransform, With<Camera3d>>,
    time: Res<Time>,
) {
    let (Some(art), Some(bart), Some(sfx)) = (art, bart, sfx) else {
        hits.clear();
        return;
    };
    let now = time.elapsed_secs();
    let right = cam.single().map(|c| *c.right()).unwrap_or(Vec3::X);
    for hit in hits.read() {
        let Ok(btf) = barrels.get(hit.barrel) else { continue };
        let pos = btf.translation;
        let center = pos + Vec3::Y * BARREL_H * 0.5;
        commands.entity(hit.barrel).despawn();
        let (mut kills, mut civs) = (0i32, 0i32);
        for (mut a, tf) in &mut actors {
            if matches!(a.state, State::Wait | State::Dying | State::Surrender) || !in_blast(pos, tf.translation) {
                continue;
            }
            a.hit_dir = if (tf.translation - pos).dot(right) > 0.0 { 1.0 } else { -1.0 };
            a.state = State::Dying;
            a.t = 0.0;
            match a.kind {
                Kind::Enemy => kills += 1,
                Kind::Civilian => civs += 1,
            }
        }
        let pts = kills * BARREL_KILL_PTS + (kills - 1).max(0) * BARREL_MULTI_BONUS;
        game.score += pts - civs * 500;
        for _ in 0..civs {
            game.damage();
        }
        game.hitmark = 0.25;
        game.killmark = kills > 0;
        game.shake = game.shake.max(0.6);
        let text = if kills >= 2 { format!("PATLAMA! x{kills}  +{pts}") } else if kills == 1 { format!("PATLAMA! +{pts}") } else { "PATLAMA!".to_string() };
        popup(&mut commands, hit.cursor, &text, Color::srgb(1.0, 0.55, 0.15));
        if civs > 0 {
            popup(&mut commands, hit.cursor + Vec2::new(0.0, 30.0), "CIVILIAN! -500", Color::srgb(1.0, 0.3, 0.3));
        }
        if bot.on {
            let line = format!("{:6.1}s BARREL stop={} kills={} civ={}", bot.t, game.stop + 1, kills, civs);
            bot.log.push(line);
            for _ in 0..civs {
                let line = format!("{:6.1}s HIT stop={} zone=blast kind=CIVILIAN", bot.t, game.stop + 1);
                bot.log.push(line);
            }
        }
        // ses: mevcut sesler yavaşlatılıp üst üste: derin gümbürtü + metal çınlaması
        play(&mut commands, &sfx.shot, 1.0, 0.42);
        play(&mut commands, &sfx.enemy_shot, 1.0, 0.5);
        play(&mut commands, &sfx.hit, 0.8, 0.45);
        play(&mut commands, &sfx.ricochet, 0.5, 0.55);
        // parlama ışığı
        commands.spawn((
            PointLight { intensity: BLAST_LIGHT, range: 22.0, color: Color::srgb(1.0, 0.65, 0.3), shadows_enabled: false, ..default() },
            Transform::from_translation(center + Vec3::Y * 0.6),
            BlastLight { age: 0.0 },
        ));
        // çekirdek flaş + ateş topları
        commands.spawn((
            Mesh3d(bart.sphere.clone()),
            MeshMaterial3d(bart.fire[0].clone()),
            Transform::from_translation(center).with_scale(Vec3::splat(1.0)),
            Fireball { vel: Vec3::Y * 0.5, age: 0.0, life: 0.16, size: (1.0, 2.6), level: 0 },
            NotShadowCaster,
        ));
        for i in 0..7 {
            let s = now + i as f32 * 1.37;
            let a = jitter(s) * TAU;
            let dir = Vec3::new(a.cos() * 0.8, 1.0 + jitter(s + 0.5), a.sin() * 0.8);
            commands.spawn((
                Mesh3d(bart.sphere.clone()),
                MeshMaterial3d(bart.fire[0].clone()),
                Transform::from_translation(center + dir * 0.2).with_scale(Vec3::splat(0.4)),
                Fireball { vel: dir * 2.2, age: 0.0, life: 0.45 + jitter(s + 1.1) * 0.35, size: (0.4, 1.3 + jitter(s + 2.0) * 0.6), level: 0 },
                NotShadowCaster,
            ));
        }
        // kıvılcımlar
        spawn_sparks(&mut commands, &art, center + Vec3::Y * 0.2, Vec3::Y, 22, 9.0, now);
        // varil parçaları + uçan kapak
        for i in 0..8 {
            let s = now + 3.0 + i as f32 * 2.11;
            let a = i as f32 * TAU / 8.0 + jitter(s);
            let h = 3.0 + jitter(s) * 3.0;
            commands.spawn((
                Mesh3d(bart.chunk.clone()),
                MeshMaterial3d(bart.red.clone()),
                Transform::from_translation(center),
                Flying { vel: Vec3::new(a.cos() * h, 5.0 + jitter(s + 0.3) * 5.0, a.sin() * h), spin: Vec3::new(9.0 + jitter(s + 0.6) * 6.0, 7.0, 11.0) },
                Lifetime(1.3),
                Debris,
            ));
        }
        commands.spawn((
            Mesh3d(bart.lid.clone()),
            MeshMaterial3d(bart.red.clone()),
            Transform::from_translation(pos + Vec3::Y * BARREL_H),
            Flying { vel: Vec3::new(0.8, 11.0, -0.5), spin: Vec3::new(6.0, 2.0, 4.0) },
            Lifetime(1.8),
            Debris,
        ));
        // kara duman sütunu + yerde toz halkası
        for i in 0..9 {
            let s = now + 7.0 + i as f32 * 1.9;
            let a = jitter(s) * TAU;
            let v = Vec3::new(a.cos() * 1.2, 1.4 + jitter(s + 0.7) * 1.4, a.sin() * 1.2);
            spawn_puff(&mut commands, &art, center + Vec3::Y * 0.4 + v * 0.15, v, 2.0 + jitter(s + 1.3), (0.6, 2.8), false, 0.75, s);
        }
        for i in 0..6 {
            let ang = i as f32 * TAU / 6.0;
            let dir = Vec3::new(ang.cos(), 0.0, ang.sin());
            spawn_puff(&mut commands, &art, pos + dir * 0.5 + Vec3::Y * 0.15, dir * 3.0 + Vec3::Y * 0.3, 1.2, (0.4, 1.6), true, 0.6, now + 20.0 + i as f32);
        }
        // yerde is lekesi
        commands.spawn((Mesh3d(bart.scorch.clone()), MeshMaterial3d(bart.scorch_m.clone()), Transform::from_translation(pos + Vec3::Y * 0.015), Lifetime(15.0), NotShadowCaster));
    }
}

/// Ateş topları ve patlama ışığı (malzeme kademesi sadece değişince atanır: kare başına ayırma yok).
pub(crate) fn blast_fx(
    mut commands: Commands,
    bart: Option<Res<BarrelArt>>,
    mut balls: Query<(Entity, &mut Transform, &mut Fireball, &mut MeshMaterial3d<StandardMaterial>)>,
    mut lights: Query<(Entity, &mut PointLight, &mut BlastLight)>,
    time: Res<Time>,
) {
    let Some(bart) = bart else { return };
    let dt = time.delta_secs().min(0.05);
    for (e, mut tf, mut f, mut mat) in &mut balls {
        f.age += dt;
        if f.age >= f.life {
            commands.entity(e).despawn();
            continue;
        }
        let k = f.age / f.life;
        f.vel *= (-3.0 * dt).exp();
        f.vel.y += 1.5 * dt;
        tf.translation += f.vel * dt;
        tf.scale = Vec3::splat(f.size.0 + (f.size.1 - f.size.0) * ease_out(k));
        let level = ((k * 4.0) as usize).min(3);
        if level != f.level {
            f.level = level;
            mat.0 = bart.fire[level].clone();
        }
    }
    for (e, mut l, mut b) in &mut lights {
        b.age += dt;
        let k = 1.0 - b.age / BLAST_LIGHT_TIME;
        if k <= 0.0 {
            commands.entity(e).despawn();
            continue;
        }
        l.intensity = BLAST_LIGHT * k * k;
    }
}

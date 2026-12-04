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

// ================================================================ polygon characters

pub(crate) fn piece(
    commands: &mut Commands,
    parent: Entity,
    mesh: &Handle<Mesh>,
    mat: &Handle<StandardMaterial>,
    pos: Vec3,
    hit: Option<(Entity, Vec3, Zone)>,
) -> Entity {
    let mut ec = commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), Transform::from_translation(pos)));
    if let Some((owner, half, zone)) = hit {
        ec.insert(Part { owner, half, zone });
    }
    let id = ec.id();
    commands.entity(parent).add_child(id);
    id
}

/// Döndürülmüş süs parçası (kaş, yaka, burun gibi).
pub(crate) fn piece_rot(commands: &mut Commands, parent: Entity, mesh: &Handle<Mesh>, mat: &Handle<StandardMaterial>, pos: Vec3, rot: Quat) -> Entity {
    let id = piece(commands, parent, mesh, mat, pos, None);
    commands.entity(id).insert(Transform::from_translation(pos).with_rotation(rot));
    id
}

pub(crate) fn joint(commands: &mut Commands, parent: Entity, pos: Vec3) -> Entity {
    let id = commands.spawn((Transform::from_translation(pos), Visibility::default())).id();
    commands.entity(parent).add_child(id);
    id
}

/// Vücut ölçüleri (metre). Ayak tabanı = 0.
pub(crate) const HIPS_Y: f32 = 0.92;
pub(crate) const SHOULDER: Vec3 = Vec3::new(0.215, 0.5, 0.0); // gövdeye göre (sağ omuz; sol için x eksi)
pub(crate) const UPPER_ARM: f32 = 0.28;
pub(crate) const FOREARM: f32 = 0.25;
pub(crate) const NECK_Y: f32 = 0.56;

/// Elipsoit: küre meshi eksenlere göre ölçeklenir (normaller düzgün kalır).
pub(crate) fn ell(r: Vec3, sectors: u32) -> Mesh {
    Sphere::new(1.0).mesh().uv(sectors, (sectors * 2 / 3).max(6)).scaled_by(r)
}

/// Sivrilen kapsül (kol, bacak, gövde): üstte `top`, altta `bot` kalınlık çarpanı.
pub(crate) fn taper(r: f32, len: f32, sx: f32, sz: f32, bot: f32, top: f32) -> Mesh {
    let mut m = Capsule3d::new(r, len).mesh().longitudes(16).latitudes(10).build();
    let half = len * 0.5 + r;
    let pos: Vec<[f32; 3]> = match m.attribute(Mesh::ATTRIBUTE_POSITION) {
        Some(VertexAttributeValues::Float32x3(v)) => v.clone(),
        _ => return m,
    };
    let nor: Vec<[f32; 3]> = match m.attribute(Mesh::ATTRIBUTE_NORMAL) {
        Some(VertexAttributeValues::Float32x3(v)) => v.clone(),
        _ => return m,
    };
    let mut np = Vec::with_capacity(pos.len());
    let mut nn = Vec::with_capacity(pos.len());
    for (p, n) in pos.iter().zip(&nor) {
        let t = (p[1] / half * 0.5 + 0.5).clamp(0.0, 1.0);
        let k = bot + (top - bot) * t;
        np.push([p[0] * k * sx, p[1], p[2] * k * sz]);
        nn.push(Vec3::new(n[0] / (k * sx), n[1], n[2] / (k * sz)).normalize().to_array());
    }
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, np);
    m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nn);
    m
}

pub(crate) fn body_meshes(meshes: &mut Assets<Mesh>) -> BodyMeshes {
    let mut add = |m: Mesh| meshes.add(m);
    BodyMeshes {
        pelvis: add(ell(Vec3::new(0.175, 0.12, 0.125), 16)),
        chest: add(taper(0.15, 0.34, 1.42, 0.8, 0.72, 1.02)),
        shoulder: add(ell(Vec3::new(0.072, 0.066, 0.078), 14)),
        joint: add(ell(Vec3::splat(1.0), 12)),
        shirt: add(ell(Vec3::new(0.05, 0.12, 0.02), 12)),
        tie: add(taper(0.024, 0.2, 1.0, 0.45, 1.25, 0.7)),
        knot: add(ell(Vec3::new(0.026, 0.022, 0.016), 10)),
        lapel: add(ell(Vec3::new(0.028, 0.12, 0.01), 10)),
        belt: add(ell(Vec3::new(0.19, 0.03, 0.125), 18)),
        button: add(ell(Vec3::splat(0.011), 8)),
        neck: add(Cylinder::new(0.05, 0.13).mesh().resolution(14).build()),
        head: add(ell(Vec3::new(0.1, 0.12, 0.11), 22)),
        jaw: add(ell(Vec3::new(0.078, 0.06, 0.085), 16)),
        hair_top: add(ell(Vec3::new(0.104, 0.068, 0.114), 18)),
        hair_back: add(ell(Vec3::new(0.1, 0.1, 0.072), 14)),
        long_hair: add(ell(Vec3::new(0.118, 0.17, 0.075), 14)),
        ear: add(ell(Vec3::new(0.014, 0.03, 0.022), 8)),
        eye: add(ell(Vec3::new(0.02, 0.012, 0.01), 10)),
        pupil: add(ell(Vec3::new(0.009, 0.009, 0.005), 8)),
        brow: add(ell(Vec3::new(0.026, 0.006, 0.008), 8)),
        nose: add(ell(Vec3::new(0.016, 0.032, 0.02), 10)),
        lips: add(ell(Vec3::new(0.028, 0.008, 0.01), 10)),
        shade: add(ell(Vec3::new(0.033, 0.02, 0.011), 12)),
        bridge: add(ell(Vec3::new(0.014, 0.005, 0.005), 6)),
        thigh: add(taper(0.075, 0.27, 1.0, 1.0, 0.8, 1.12)),
        shin: add(taper(0.06, 0.28, 1.0, 1.0, 0.78, 1.05)),
        shoe: add(Capsule3d::new(0.05, 0.16).mesh().longitudes(12).latitudes(6).build().rotated_by(Quat::from_rotation_x(FRAC_PI_2)).scaled_by(Vec3::new(1.05, 0.78, 1.0))),
        upper_arm: add(taper(0.056, 0.19, 1.0, 1.0, 0.82, 1.0)),
        forearm: add(taper(0.048, 0.17, 1.0, 1.0, 0.78, 1.0)),
        cuff: add(Cylinder::new(0.043, 0.025).mesh().resolution(12).build()),
        hand: add(ell(Vec3::new(0.034, 0.05, 0.043), 12)),
        thumb: add(ell(Vec3::new(0.013, 0.026, 0.013), 8)),
    }
}

/// Tabanca: sürgü + kabza + tetik korkuluğu, tek mesh. Namlu -Y, kabza -Z yönünde (el koordinatı).
pub(crate) fn pistol_mesh() -> Mesh {
    let mut m = Mesh::from(Cuboid::new(0.03, 0.18, 0.036)).translated_by(Vec3::new(0.0, -0.075, 0.042));
    let parts = [
        Mesh::from(Cuboid::new(0.027, 0.04, 0.095)).rotated_by(Quat::from_rotation_x(0.28)).translated_by(Vec3::new(0.0, -0.01, -0.012)),
        Mesh::from(Cuboid::new(0.01, 0.045, 0.012)).translated_by(Vec3::new(0.0, -0.055, 0.012)),
        Mesh::from(Cylinder::new(0.008, 0.02)).translated_by(Vec3::new(0.0, -0.17, 0.045)),
    ];
    for p in &parts {
        let _ = m.merge(p);
    }
    m
}

pub(crate) fn spawn_actor(commands: &mut Commands, art: &Art, p: &Placed, stop: usize, ambush: bool) -> Entity {
    let civ = p.kind == Kind::Civilian;
    let b = &art.body;
    let (jacket, pants, tie) = if civ { art.civ.clone() } else { art.outfits[p.outfit % art.outfits.len()].clone() };
    let root = commands.spawn((Transform::from_translation(p.cover), Visibility::Hidden)).id();
    let hips = joint(commands, root, Vec3::new(0.0, HIPS_Y, 0.0));
    piece(commands, hips, &b.pelvis, &pants, Vec3::new(0.0, -0.03, 0.0), Some((root, Vec3::new(0.17, 0.12, 0.12), Zone::Body)));
    // bacaklar: kalça -> diz -> ayak
    let mut th = [Entity::PLACEHOLDER; 2];
    let mut kn = [Entity::PLACEHOLDER; 2];
    for (i, s) in [-1.0f32, 1.0].iter().enumerate() {
        let hip = joint(commands, hips, Vec3::new(s * 0.095, -0.04, 0.0));
        piece(commands, hip, &b.thigh, &pants, Vec3::new(0.0, -0.21, 0.0), Some((root, Vec3::new(0.085, 0.23, 0.085), Zone::Limb)));
        let knee = joint(commands, hip, Vec3::new(0.0, -0.42, 0.0));
        let kj = piece(commands, knee, &b.joint, &pants, Vec3::ZERO, None);
        commands.entity(kj).insert(Transform::from_scale(Vec3::splat(0.066)));
        piece(commands, knee, &b.shin, &pants, Vec3::new(0.0, -0.2, 0.0), Some((root, Vec3::new(0.07, 0.22, 0.07), Zone::Limb)));
        piece(commands, knee, &b.shoe, &art.leather, Vec3::new(0.0, -0.418, 0.045), None);
        th[i] = hip;
        kn[i] = knee;
    }
    // gövde: ceket, gömlek, kravat, yakalar, kemer
    let torso = joint(commands, hips, Vec3::ZERO);
    piece(commands, torso, &b.chest, &jacket, Vec3::new(0.0, 0.25, 0.0), Some((root, Vec3::new(0.23, 0.31, 0.14), Zone::Body)));
    piece(commands, torso, &b.belt, &art.leather, Vec3::new(0.0, 0.03, 0.0), None);
    for s in [-1.0f32, 1.0] {
        piece(commands, torso, &b.shoulder, &jacket, Vec3::new(s * 0.19, 0.475, 0.0), None);
    }
    piece(commands, torso, &b.shirt, &art.white, Vec3::new(0.0, 0.455, 0.112), None);
    piece_rot(commands, torso, &b.tie, &tie, Vec3::new(0.0, 0.4, 0.128), Quat::from_rotation_x(-0.12));
    piece(commands, torso, &b.knot, &tie, Vec3::new(0.0, 0.535, 0.12), None);
    if !civ {
        for s in [-1.0f32, 1.0] {
            piece_rot(commands, torso, &b.lapel, &pants, Vec3::new(s * 0.058, 0.45, 0.121), Quat::from_rotation_z(s * 0.34) * Quat::from_rotation_x(-0.15));
        }
        for y in [0.2f32, 0.11] {
            piece(commands, torso, &b.button, &art.black, Vec3::new(0.0, y, 0.124), None);
        }
    }
    // baş: boyun, kafa, çene, saç, yüz
    let head = joint(commands, torso, Vec3::new(0.0, NECK_Y, 0.0));
    piece(commands, head, &b.neck, &art.skin, Vec3::new(0.0, 0.03, 0.0), None);
    piece(commands, head, &b.head, &art.skin, Vec3::new(0.0, 0.15, 0.0), Some((root, Vec3::new(0.11, 0.135, 0.12), Zone::Head)));
    piece(commands, head, &b.jaw, &art.skin, Vec3::new(0.0, 0.085, 0.022), None);
    piece(commands, head, &b.hair_top, &art.hair_m, Vec3::new(0.0, 0.214, -0.012), None);
    piece(commands, head, &b.hair_back, &art.hair_m, Vec3::new(0.0, 0.15, -0.05), None);
    piece_rot(commands, head, &b.nose, &art.skin, Vec3::new(0.0, 0.142, 0.106), Quat::from_rotation_x(-0.3));
    piece(commands, head, &b.lips, &art.lips, Vec3::new(0.0, 0.099, 0.101), None);
    for s in [-1.0f32, 1.0] {
        piece(commands, head, &b.ear, &art.skin, Vec3::new(s * 0.1, 0.145, 0.0), None);
        // kaşlar: düşmanlar çatık
        let tilt = if civ { -0.12 } else { 0.22 };
        piece_rot(commands, head, &b.brow, &art.hair_m, Vec3::new(s * 0.04, 0.19, 0.099), Quat::from_rotation_z(s * tilt));
        if civ {
            piece(commands, head, &b.eye, &art.eye_white, Vec3::new(s * 0.038, 0.166, 0.095), None);
            piece(commands, head, &b.pupil, &art.black, Vec3::new(s * 0.038, 0.166, 0.104), None);
        } else {
            piece(commands, head, &b.shade, &art.shades, Vec3::new(s * 0.041, 0.166, 0.101), None);
        }
    }
    if civ {
        piece(commands, head, &b.long_hair, &art.hair_m, Vec3::new(0.0, 0.1, -0.07), None);
    } else {
        piece(commands, head, &b.bridge, &art.shades, Vec3::new(0.0, 0.172, 0.109), None);
    }
    // kollar: omuz -> dirsek -> bilek -> el (sağ elde tabanca)
    let mut sh = [Entity::PLACEHOLDER; 2];
    let mut el = [Entity::PLACEHOLDER; 2];
    let mut wr = [Entity::PLACEHOLDER; 2];
    let mut gun = None;
    let mut flash = None;
    for (i, s) in [-1.0f32, 1.0].iter().enumerate() {
        let shoulder = joint(commands, torso, Vec3::new(s * SHOULDER.x, SHOULDER.y, SHOULDER.z));
        piece(commands, shoulder, &b.upper_arm, &jacket, Vec3::new(0.0, -0.14, 0.0), Some((root, Vec3::new(0.065, 0.16, 0.065), Zone::Limb)));
        let elbow = joint(commands, shoulder, Vec3::new(0.0, -UPPER_ARM, 0.0));
        let ej = piece(commands, elbow, &b.joint, &jacket, Vec3::ZERO, None);
        commands.entity(ej).insert(Transform::from_scale(Vec3::splat(0.05)));
        piece(commands, elbow, &b.forearm, &jacket, Vec3::new(0.0, -0.125, 0.0), Some((root, Vec3::new(0.055, 0.14, 0.055), Zone::Limb)));
        piece(commands, elbow, &b.cuff, &art.white, Vec3::new(0.0, -0.235, 0.0), None);
        let wrist = joint(commands, elbow, Vec3::new(0.0, -FOREARM, 0.0));
        piece(commands, wrist, &b.hand, &art.skin, Vec3::new(0.0, -0.045, 0.006), None);
        piece_rot(commands, wrist, &b.thumb, &art.skin, Vec3::new(-s * 0.022, -0.03, 0.03), Quat::from_rotation_x(0.5));
        if *s > 0.0 && !civ {
            let g = piece(commands, wrist, &art.gun, &art.metal, Vec3::new(0.0, -0.03, 0.0), None);
            // vuruş kutusu biraz cömert (Justice Shot kolay olsun)
            commands.entity(g).insert(Part { owner: root, half: Vec3::new(0.07, 0.13, 0.08), zone: Zone::Gun });
            gun = Some(g);
            let f = piece(commands, wrist, &art.flash, &art.flash_m, Vec3::new(0.0, -0.27, 0.045), None);
            commands.entity(f).insert(Visibility::Hidden);
            flash = Some(f);
        }
        sh[i] = shoulder;
        el[i] = elbow;
        wr[i] = wrist;
    }
    commands.entity(root).insert((
        Actor {
            kind: p.kind,
            exit: p.exit,
            state: State::Wait,
            t: 0.0,
            delay: p.delay * 1.4,
            home: p.home,
            cover: p.cover,
            fire_time: 4.0 - stop as f32 * 0.2,
            hit_dir: 0.0,
            hidden_t: 0.0,
            headshot: false,
            ambush,
            life: 0.0,
            fx: 0,
        },
        Rig { hips, torso, head, sh, el, wr, th, kn, gun, flash },
    ));
    root
}


pub(crate) fn ease_out(k: f32) -> f32 {
    1.0 - (1.0 - k) * (1.0 - k)
}

/// İki kemikli IK (omuz -> dirsek -> bilek). Kemikler dinlenmede -Y yönünde.
/// Dönüş: (omuz dönüşü, dirsek dönüşü). `pole`: dirseğin bakacağı yön.
pub(crate) fn ik2(shoulder: Vec3, target: Vec3, a: f32, b: f32, pole: Vec3) -> (Quat, Quat) {
    let d = target - shoulder;
    let len = d.length().clamp(0.05, (a + b) * 0.995);
    let dir = d.normalize_or(Vec3::NEG_Y);
    let cos_a = ((a * a + len * len - b * b) / (2.0 * a * len)).clamp(-1.0, 1.0);
    let perp = (pole - dir * pole.dot(dir)).normalize_or(Vec3::X);
    let upper = dir * cos_a + perp * (1.0 - cos_a * cos_a).max(0.0).sqrt();
    let q_sh = Quat::from_rotation_arc(Vec3::NEG_Y, upper);
    let elbow = shoulder + upper * a;
    let fore = (shoulder + dir * len - elbow).normalize_or(upper);
    let q_el = Quat::from_rotation_arc(Vec3::NEG_Y, q_sh.inverse() * fore);
    (q_sh, q_el)
}

/// Kolu IK ile hedefe götürür; `aim` verilirse bilek namluyu o yöne çevirir. (gövde uzayında)
pub(crate) fn arm_to(pose: &mut Pose, side: usize, target: Vec3, pole: Vec3, aim: Option<Vec3>) {
    let s = if side == 0 { -1.0 } else { 1.0 };
    let shoulder = Vec3::new(s * SHOULDER.x, SHOULDER.y, SHOULDER.z);
    let (q_sh, q_el) = ik2(shoulder, target, UPPER_ARM, FOREARM, pole);
    pose.sh[side] = q_sh;
    pose.el[side] = q_el;
    pose.wr[side] = match aim {
        Some(dir) => Quat::from_rotation_arc(Vec3::NEG_Y, (q_sh * q_el).inverse() * dir.normalize()),
        None => Quat::from_rotation_x(-0.15),
    };
}

/// Yürüyüş döngüsü: uyluk ileri-geri, salınımdaki bacağın dizi bükülür, kalça hafifçe iner-kalkar.
pub(crate) fn walk_legs(pose: &mut Pose, phase: f32, amount: f32) {
    for (i, off) in [0.0f32, PI].iter().enumerate() {
        let p = phase + off;
        let swing = p.sin() * 0.55 * amount;
        let knee = (0.12 + 0.95 * p.cos().max(0.0)) * amount;
        pose.th[i] = Quat::from_rotation_x(-swing);
        pose.kn[i] = Quat::from_rotation_x(knee);
    }
    pose.hips_y = HIPS_Y - 0.025 * amount + (phase * 2.0).cos() * 0.018 * amount;
}

/// Prosedürel animasyon: her durum bir duruş üretir, eklemler zamana bağlı yumuşatmayla ona yaklaşır.
/// (Vuruş anları hızlı, diğer geçişler yumuşak; kare hızından bağımsız.)
pub(crate) fn animate_rigs(
    actors: Query<(Entity, &Actor, &Rig)>,
    mut roots: Query<&mut Transform, (With<Rig>, Without<Camera3d>)>,
    mut joints: Query<&mut Transform, (Without<Rig>, Without<Camera3d>)>,
    mut vis: Query<&mut Visibility, Without<Actor>>,
    cam: Query<&GlobalTransform, With<Camera3d>>,
    time: Res<Time>,
) {
    let Ok(cam) = cam.single() else { return };
    let cam_pos = cam.translation();
    let now = time.elapsed_secs();
    let dt = time.delta_secs().min(0.05);
    for (entity, a, rig) in &actors {
        let Ok(mut root_tf) = roots.get_mut(entity) else { continue };
        let to_cam = cam_pos - root_tf.translation;
        let yaw = to_cam.x.atan2(to_cam.z);
        let ph = entity.index() as f32 * 0.77;
        let breath = (now * 2.2 + ph).sin();
        let sway = (now * 1.1 + ph).sin();
        let mut pose = Pose {
            root: Quat::from_rotation_y(yaw),
            lift: 0.0,
            hips_y: HIPS_Y,
            hips_x: sway * 0.02,
            hips: Quat::from_rotation_z(-sway * 0.03),
            torso: Quat::from_rotation_x(breath * 0.025) * Quat::from_rotation_z(sway * 0.03),
            head: Quat::IDENTITY,
            sh: [Quat::from_rotation_z(-0.1), Quat::from_rotation_z(0.1)],
            el: [Quat::from_rotation_x(-0.25); 2],
            wr: [Quat::IDENTITY; 2],
            th: [Quat::from_rotation_z(-0.04), Quat::from_rotation_z(0.04)],
            kn: [Quat::from_rotation_x(0.06); 2],
        };
        let mut flash_on = false;
        let mut rate = 11.0;
        // kameraya doğru nişan yönü (gövde uzayında): yatayda düz, dikeyde kameranın yüksekliğine göre
        let horiz = Vec2::new(to_cam.x, to_cam.z).length().max(0.5);
        let rise = to_cam.y - (HIPS_Y + 0.47);
        let aim_dir = Vec3::new(0.0, rise, horiz).normalize();
        let chest = Vec3::new(0.0, 0.47, 0.0);
        if a.kind == Kind::Civilian {
            // eller havada, korkudan titriyor
            let shake = (now * 9.0 + ph).sin() * 0.012;
            arm_to(&mut pose, 0, Vec3::new(-0.2, 0.97 + shake, 0.04), Vec3::new(-0.5, -0.3, -1.0), None);
            arm_to(&mut pose, 1, Vec3::new(0.2, 0.97 - shake, 0.04), Vec3::new(0.5, -0.3, -1.0), None);
            pose.torso = Quat::from_rotation_z((now * 7.0).sin() * 0.025) * Quat::from_rotation_x(0.06);
            pose.head = Quat::from_rotation_x(0.12);
        }
        match a.state {
            State::Enter => match a.exit {
                Exit::WalkL | Exit::WalkR | Exit::Door => {
                    let phase = a.t * 9.0 + ph;
                    walk_legs(&mut pose, phase, 1.0);
                    pose.hips_x = 0.0;
                    if a.kind == Kind::Enemy {
                        // silah aşağıda hazır, sol kol yürürken sallanır
                        let bob = phase.sin() * 0.02;
                        arm_to(&mut pose, 1, Vec3::new(0.12, 0.2 + bob, 0.28), Vec3::new(1.0, -1.0, -0.3), Some(Vec3::new(0.0, -0.45, 1.0)));
                        pose.sh[0] = Quat::from_rotation_x((phase + PI).sin() * -0.45) * Quat::from_rotation_z(-0.1);
                        pose.el[0] = Quat::from_rotation_x(-0.35);
                    }
                    pose.torso = Quat::from_rotation_y(phase.sin() * 0.08) * Quat::from_rotation_x(0.06);
                    let dir = a.home - a.cover;
                    if dir.length_squared() > 0.01 && a.exit != Exit::Door {
                        let walk_yaw = dir.x.atan2(dir.z);
                        pose.root = Quat::from_rotation_y(yaw).slerp(Quat::from_rotation_y(walk_yaw), 0.45);
                    }
                    rate = 16.0;
                }
                Exit::RollL | Exit::RollR => {
                    // yana takla: toplanır, döner, çömelerek kalkar
                    let k = (a.t / 0.6).min(1.0);
                    let dir = if a.exit == Exit::RollL { 1.0 } else { -1.0 };
                    let tuck = (k * PI).sin().max(0.0).powf(0.5);
                    pose.hips_y = HIPS_Y - 0.45 * tuck - 0.12;
                    pose.hips = Quat::from_rotation_z(dir * ease_in_out(k) * TAU);
                    pose.th = [Quat::from_rotation_x(-1.9 * tuck - 0.5); 2];
                    pose.kn = [Quat::from_rotation_x(2.3 * tuck + 0.6); 2];
                    pose.sh = [Quat::from_rotation_x(-1.0 * tuck) * Quat::from_rotation_z(-0.2), Quat::from_rotation_x(-1.0 * tuck) * Quat::from_rotation_z(0.2)];
                    pose.el = [Quat::from_rotation_x(-1.8 * tuck); 2];
                    pose.torso = Quat::from_rotation_x(0.6 * tuck);
                    pose.head = Quat::from_rotation_x(0.5 * tuck);
                    rate = 30.0;
                }
                Exit::Up | Exit::Top => {
                    // siperin arkasından çömelmiş halden doğrulur
                    let c = 1.0 - ease_out((a.t / 0.25).min(1.0));
                    pose.th = [Quat::from_rotation_x(-1.1 * c); 2];
                    pose.kn = [Quat::from_rotation_x(1.9 * c); 2];
                    pose.torso = Quat::from_rotation_x(0.35 * c);
                    arm_to(&mut pose, 1, Vec3::new(0.12, 0.25, 0.3), Vec3::new(1.0, -1.0, -0.3), Some(Vec3::new(0.0, -0.3, 1.0)));
                    rate = 22.0;
                }
                Exit::Left | Exit::Right => {
                    // siperden yana çıkarken adım atar, gövde eğilir
                    let k = (a.t / 0.25).min(1.0);
                    let lean = if a.exit == Exit::Left { -1.0 } else { 1.0 } * (1.0 - k);
                    walk_legs(&mut pose, a.t * 14.0, 0.7);
                    pose.torso = Quat::from_rotation_z(lean * 0.25);
                    arm_to(&mut pose, 1, Vec3::new(0.08, 0.35, 0.4), Vec3::new(1.0, -1.0, -0.3), Some(aim_dir));
                    arm_to(&mut pose, 0, Vec3::new(0.04, 0.33, 0.37), Vec3::new(-1.0, -1.0, -0.3), None);
                    rate = 22.0;
                }
                _ => {}
            },
            State::Aiming | State::Firing => {
                // iki elle nişan: sağ el namluyu kameraya tutar, sol el destekler; hafif titreme
                let wob = Vec3::new((now * 2.3 + ph).cos(), (now * 3.1 + ph).sin(), 0.0) * 0.012;
                let mut kick = 0.0;
                if a.state == State::Firing {
                    kick = 1.0 - (a.t / 0.15).clamp(0.0, 1.0);
                    flash_on = a.t < 0.07;
                    rate = 40.0;
                }
                let dir = (aim_dir + Vec3::Y * 0.35 * kick).normalize();
                // tabanca omuz hizasında ve sağda (eski duruşla aynı yer): göğse nişan alan vuruş silaha gitmesin
                let shoulder_r = Vec3::new(SHOULDER.x, SHOULDER.y, 0.0);
                let grip = shoulder_r + Vec3::new(-0.07, 0.0, 0.0) + aim_dir * 0.47 + wob + Vec3::new(0.0, 0.03, -0.07) * kick;
                arm_to(&mut pose, 1, grip, Vec3::new(1.0, -1.0, -0.4), Some(dir));
                arm_to(&mut pose, 0, grip + Vec3::new(-0.05, -0.04, -0.06), Vec3::new(-1.0, -1.2, -0.4), Some(dir));
                // nişanda gövde hafif öne, baş namlu hizasına
                pose.torso = Quat::from_rotation_x(0.05 - kick * 0.08) * Quat::from_rotation_y(0.06);
                pose.head = Quat::from_rotation_x(0.06) * Quat::from_rotation_z(-0.08) * Quat::from_rotation_y(-0.06);
                // yana adım atarken bacaklar yürür
                let strafe_v = (a.life * 0.9 + ph).cos().abs();
                walk_legs(&mut pose, now * 10.0 + ph, 0.55 * strafe_v);
                pose.th[0] = Quat::from_rotation_z(-0.1) * pose.th[0];
                pose.th[1] = Quat::from_rotation_z(0.1) * pose.th[1];
                pose.kn = [pose.kn[0] * Quat::from_rotation_x(0.12), pose.kn[1] * Quat::from_rotation_x(0.12)];
                pose.hips_y -= 0.03;
                pose.hips_x = 0.0;
            }
            State::Surrender => {
                arm_to(&mut pose, 0, Vec3::new(-0.22, 0.95, 0.06), Vec3::new(-0.6, -0.3, -1.0), None);
                arm_to(&mut pose, 1, Vec3::new(0.22, 0.95, 0.06), Vec3::new(0.6, -0.3, -1.0), None);
                pose.torso = Quat::from_rotation_x(-0.1);
                pose.head = Quat::from_rotation_x(0.15);
                rate = 14.0;
            }
            State::Ready | State::Wait if a.kind == Kind::Enemy => {
                // etrafı kolaçan eder, silah aşağıda iki elle hazır
                pose.head = Quat::from_rotation_y((now * 0.8 + ph).sin() * 0.45);
                let low = chest + Vec3::new(0.06, -0.2 + breath * 0.01, 0.3);
                let d = Vec3::new(0.0, -0.4, 1.0);
                arm_to(&mut pose, 1, low, Vec3::new(1.0, -1.0, -0.3), Some(d));
                arm_to(&mut pose, 0, low + Vec3::new(-0.04, -0.03, -0.03), Vec3::new(-1.0, -1.0, -0.3), Some(d));
            }
            State::Dying => {
                // önce vurulduğu yere göre sarsılır, dizleri çözülür, sonra sırtüstü düşer
                let jolt = ease_out((a.t / 0.1).min(1.0));
                let side = a.hit_dir;
                let fall = ease_in_out(((a.t - 0.1) / 0.55).clamp(0.0, 1.0));
                pose.torso = Quat::from_rotation_x(-0.5 * jolt) * Quat::from_rotation_y(side * 0.45 * jolt) * Quat::from_rotation_z(-side * 0.2 * jolt);
                pose.head = Quat::from_rotation_x(if a.headshot { -0.9 } else { -0.4 } * jolt) * Quat::from_rotation_y(side * 0.3 * jolt);
                pose.sh = [
                    Quat::from_rotation_z(-1.1 * jolt) * Quat::from_rotation_x(-1.3 * jolt),
                    Quat::from_rotation_z(1.1 * jolt) * Quat::from_rotation_x(-1.1 * jolt),
                ];
                pose.el = [Quat::from_rotation_x(-0.7 * jolt), Quat::from_rotation_x(-0.9 * jolt)];
                pose.wr = [Quat::from_rotation_x(0.4 * jolt); 2];
                pose.th = [Quat::from_rotation_x(-0.9 * fall) * Quat::from_rotation_z(-0.1), Quat::from_rotation_x(-0.6 * fall) * Quat::from_rotation_z(0.15)];
                pose.kn = [Quat::from_rotation_x(1.5 * fall), Quat::from_rotation_x(1.1 * fall)];
                pose.hips_y = HIPS_Y - 0.33 * fall;
                pose.hips_x = 0.0;
                pose.root = Quat::from_rotation_y(yaw + side * 0.5 * fall) * Quat::from_rotation_x(-1.47 * fall);
                pose.lift = 0.13 * fall;
                // yerde kısa süre kalır, sonra zemine gömülerek kaybolur
                if a.t > 1.3 {
                    pose.lift -= ((a.t - 1.3) / 0.3).min(1.0) * 0.45;
                }
                rate = 45.0;
            }
            _ => {}
        }
        let k = smooth(rate, dt);
        // ilk görünüşte (bekleme bitince) duruş anında otursun
        let k = if a.state == State::Wait { 1.0 } else { k };
        root_tf.rotation = root_tf.rotation.slerp(pose.root, if a.state == State::Dying { 1.0 } else { smooth(14.0, dt).max(k * 0.5) });
        if a.state == State::Dying {
            // yatan gövde zemine gömülmesin (kök ayak tabanında döner)
            root_tf.translation.y = a.home.y + pose.lift;
        }
        if let Ok(mut t) = joints.get_mut(rig.hips) {
            t.translation.y += (pose.hips_y - t.translation.y) * k;
            t.translation.x += (pose.hips_x - t.translation.x) * k;
            t.rotation = t.rotation.slerp(pose.hips, k);
        }
        let pairs = [
            (rig.torso, pose.torso),
            (rig.head, pose.head),
            (rig.sh[0], pose.sh[0]),
            (rig.sh[1], pose.sh[1]),
            (rig.el[0], pose.el[0]),
            (rig.el[1], pose.el[1]),
            (rig.wr[0], pose.wr[0]),
            (rig.wr[1], pose.wr[1]),
            (rig.th[0], pose.th[0]),
            (rig.th[1], pose.th[1]),
            (rig.kn[0], pose.kn[0]),
            (rig.kn[1], pose.kn[1]),
        ];
        for (e, q) in pairs {
            if let Ok(mut t) = joints.get_mut(e) {
                t.rotation = t.rotation.slerp(q, k);
            }
        }
        if let Some(f) = rig.flash {
            if let Ok(mut v) = vis.get_mut(f) {
                *v = if flash_on { Visibility::Visible } else { Visibility::Hidden };
            }
        }
    }
}

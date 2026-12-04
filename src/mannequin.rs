#![allow(unused_imports)]
use bevy::animation::{AnimationTarget, RepeatAnimation};
use bevy::gltf::GltfMaterialName;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::render::render_resource::{AsBindGroup, ShaderRef};
use bevy::prelude::*;
use bevy::render::view::NoFrustumCulling;
use bevy::render::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::render::mesh::VertexAttributeValues;
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};
use std::time::Duration;
use crate::prelude::*;
use crate::state::State;

// ================================================================ manken karakterler (Quaternius CC0)
// Tek iskeletli "Mannequin" (assets/models/mannequin.glb, 53 kemik, DEF-* adları) + gömülü 46 klip.
// Bütün aktörler aynı sahne ve aynı AnimationGraph tutamacını paylaşır. Vuruş kutuları (Part) kemiklere
// çocuk olarak takılır, böylece çömelme / yuvarlanma / düşüşte bölgeler figürü izler.

pub(crate) const MAN_PATH: &str = "models/mannequin.glb";

// klip sırası (ManArt.nodes indeksi) -> glTF animasyon indeksi (dosyadaki sıra, alfabetik)
pub(crate) const C_IDLE: usize = 0;
pub(crate) const C_WALK: usize = 1;
pub(crate) const C_JOG: usize = 2;
pub(crate) const C_CROUCH: usize = 3;
pub(crate) const C_PIDLE: usize = 4;
pub(crate) const C_AIM: usize = 5;
pub(crate) const C_SHOOT: usize = 6;
pub(crate) const C_HITC: usize = 7;
pub(crate) const C_HITH: usize = 8;
pub(crate) const C_DEATH: usize = 9;
pub(crate) const C_ROLL: usize = 10;
/// Idle_Loop, Walk_Loop, Jog_Fwd_Loop, Crouch_Idle_Loop, Pistol_Idle_Loop, Pistol_Aim_Neutral, Pistol_Shoot,
/// Hit_Chest, Hit_Head, Death01, Roll (Roll_RM değil: kök hareketi yok, yer değiştirmeyi oyun yapar)
const CLIP_GLTF: [usize; 11] = [9, 45, 13, 2, 21, 19, 23, 7, 8, 4, 28];
const NO_CLIP: usize = usize::MAX;

/// Paylaşılan manken varlıkları (Art içinde).
pub(crate) struct ManArt {
    pub(crate) scene: Handle<Scene>,
    pub(crate) graph: Handle<AnimationGraph>,
    pub(crate) nodes: Vec<AnimationNodeIndex>,
    pub(crate) brim: Handle<Mesh>,
    pub(crate) crown: Handle<Mesh>,
    pub(crate) vest: Handle<Mesh>,
    pub(crate) beanie: Handle<Mesh>,
    // yüz ve sivil aksesuarları
    pub(crate) eye: Handle<Mesh>,
    pub(crate) brow: Handle<Mesh>,
    pub(crate) shades: Handle<Mesh>,
    pub(crate) hardhat: Handle<Mesh>,
    pub(crate) visor: Handle<Mesh>,
    pub(crate) bag: Handle<Mesh>,
    pub(crate) strap: Handle<Mesh>,
    /// yüz ve aksesuar malzemeleri (gövde boyası PaintCache.glow'da, köşe renginden)
    pub(crate) eye_m: Handle<StandardMaterial>,
    pub(crate) shades_m: Handle<StandardMaterial>,
    pub(crate) hat_m: Handle<StandardMaterial>,
    pub(crate) cap_m: Handle<StandardMaterial>,
    pub(crate) bag_m: Handle<StandardMaterial>,
}

pub(crate) fn mannequin_art(assets: &AssetServer, graphs: &mut Assets<AnimationGraph>, meshes: &mut Assets<Mesh>, mats: &mut Assets<StandardMaterial>) -> ManArt {
    let clips = CLIP_GLTF.iter().map(|&i| assets.load(GltfAssetLabel::Animation(i).from_asset(MAN_PATH)));
    let (graph, nodes) = AnimationGraph::from_clips(clips);
    // aksesuarlar da gövde boyası gibi gölgede okunur: renge bağlı küçük öz ışıma (pozlamadan bağımsız)
    let mat = |m: &mut Assets<StandardMaterial>, c: Color, rough: f32| {
        let e = c.to_linear() * GLOW.x;
        m.add(StandardMaterial { base_color: c, perceptual_roughness: rough, reflectance: 0.22, emissive: e, emissive_exposure_weight: 0.0, ..default() })
    };
    ManArt {
        eye: meshes.add(ell(Vec3::new(0.017, 0.021, 0.012), 8)),
        brow: meshes.add(Cuboid::new(0.036, 0.01, 0.012)),
        shades: meshes.add(Cuboid::new(0.17, 0.042, 0.02)),
        hardhat: meshes.add(ell(Vec3::new(0.124, 0.088, 0.134), 14)),
        visor: meshes.add(Cuboid::new(0.15, 0.012, 0.1)),
        bag: meshes.add(Cuboid::new(0.07, 0.19, 0.24)),
        strap: meshes.add(Cuboid::new(0.035, 0.56, 0.012)),
        eye_m: mat(mats, Color::srgb(0.03, 0.03, 0.035), 0.6),
        shades_m: mats.add(StandardMaterial { base_color: Color::srgb(0.02, 0.02, 0.025), metallic: 0.3, perceptual_roughness: 0.18, ..default() }),
        hat_m: mat(mats, Color::srgb(0.96, 0.95, 0.9), 0.6),
        cap_m: mat(mats, Color::srgb(0.3, 0.58, 0.95), 0.8),
        bag_m: mat(mats, Color::srgb(0.62, 0.43, 0.25), 0.8),
        scene: assets.load(GltfAssetLabel::Scene(0).from_asset(MAN_PATH)),
        graph: graphs.add(graph),
        nodes,
        brim: meshes.add(Cylinder::new(0.16, 0.014).mesh().resolution(20).build()),
        crown: meshes.add(Cylinder::new(0.1, 0.1).mesh().resolution(16).build()),
        vest: meshes.add(Cuboid::new(0.34, 0.3, 0.25)),
        beanie: meshes.add(ell(Vec3::new(0.115, 0.08, 0.12), 14)),
    }
}

/// Aktör kökündeki manken durumu. Kemik varlıkları sahne kurulunca (mannequin_ready) doldurulur.
#[derive(Component)]
pub(crate) struct Man {
    pub(crate) civ: bool,
    pub(crate) outfit: usize,
    pub(crate) player: Entity,
    pub(crate) clip: usize,
    /// upper_arm.L, forearm.L, upper_arm.R, forearm.R
    pub(crate) arms: [Entity; 4],
    pub(crate) spine: Entity,
    /// eller yukarı ağırlığı (sivil / teslim), 0..1
    pub(crate) up: f32,
    /// kıyafet çeşidi 0..LOOKS (konumdan sabit; her koşuda aynı)
    pub(crate) look: usize,
}

const LOOKS: usize = 4;

/// Kişiye özgü kıyafet çeşidi: yerleşim konumundan ve türden türetilir (entity indeksinden değil).
fn look_of(p: &Placed) -> usize {
    let x = (p.cover.x * 10.0).round() as i32 as u32;
    let z = (p.cover.z * 10.0).round() as i32 as u32;
    let h = x.wrapping_mul(73_856_093) ^ z.wrapping_mul(19_349_663) ^ (p.outfit as u32).wrapping_mul(83_492_791);
    (h ^ (h >> 13)) as usize % LOOKS
}

pub(crate) fn spawn_actor(commands: &mut Commands, art: &Art, p: &Placed, stop: usize, ambush: bool) -> Entity {
    let civ = p.kind == Kind::Civilian;
    let model = commands.spawn(SceneRoot(art.man.scene.clone())).id();
    let root = commands
        .spawn((
            Transform::from_translation(p.cover),
            Visibility::Hidden,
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
            Rig { gun: None, flash: None },
            Man { civ, outfit: p.outfit, player: Entity::PLACEHOLDER, clip: NO_CLIP, arms: [Entity::PLACEHOLDER; 4], spine: Entity::PLACEHOLDER, up: if civ { 1.0 } else { 0.0 }, look: look_of(p) },
        ))
        .id();
    commands.entity(root).add_child(model);
    root
}

/// Kemik adı -> (bölge, kutu merkezi kemik uzayında, yarı boyut). Kemiklerin Y ekseni kemik boyunca.
const HIT_BOXES: [(&str, Zone, Vec3, Vec3); 11] = [
    ("DEF-head", Zone::Head, Vec3::new(0.0, 0.11, 0.02), Vec3::new(0.11, 0.125, 0.12)),
    ("DEF-spine.002", Zone::Body, Vec3::new(0.0, 0.13, 0.0), Vec3::new(0.17, 0.21, 0.12)),
    ("DEF-hips", Zone::Body, Vec3::new(0.0, 0.06, 0.0), Vec3::new(0.17, 0.12, 0.12)),
    ("DEF-thigh.L", Zone::Limb, Vec3::new(0.0, 0.2, 0.0), Vec3::new(0.08, 0.22, 0.08)),
    ("DEF-thigh.R", Zone::Limb, Vec3::new(0.0, 0.2, 0.0), Vec3::new(0.08, 0.22, 0.08)),
    ("DEF-shin.L", Zone::Limb, Vec3::new(0.0, 0.21, 0.0), Vec3::new(0.065, 0.22, 0.065)),
    ("DEF-shin.R", Zone::Limb, Vec3::new(0.0, 0.21, 0.0), Vec3::new(0.065, 0.22, 0.065)),
    ("DEF-upper_arm.L", Zone::Limb, Vec3::new(0.0, 0.137, 0.0), Vec3::new(0.055, 0.15, 0.055)),
    ("DEF-upper_arm.R", Zone::Limb, Vec3::new(0.0, 0.137, 0.0), Vec3::new(0.055, 0.15, 0.055)),
    ("DEF-forearm.L", Zone::Limb, Vec3::new(0.0, 0.135, 0.0), Vec3::new(0.05, 0.15, 0.05)),
    ("DEF-forearm.R", Zone::Limb, Vec3::new(0.0, 0.135, 0.0), Vec3::new(0.05, 0.15, 0.05)),
];

/// Sahne örneği kurulunca (AnimationPlayer eklendi): grafiği bağla, renkleri ver, vuruş kutularını,
/// tabancayı ve aksesuarları kemiklere tak. Her aktör için bir kez çalışır.
#[allow(clippy::too_many_arguments)]
pub(crate) fn mannequin_ready(
    mut commands: Commands,
    art: Option<Res<Art>>,
    players: Query<Entity, Added<AnimationPlayer>>,
    parents: Query<&ChildOf>,
    mut men: Query<(&mut Man, Option<&mut Rig>)>,
    children: Query<&Children>,
    names: Query<&Name>,
    meshes: Query<(Option<&GltfMaterialName>, &Mesh3d, Option<&SkinnedMesh>), With<MeshMaterial3d<StandardMaterial>>>,
    mut mesh_assets: ResMut<Assets<Mesh>>,
    bindposes: Res<Assets<SkinnedMeshInverseBindposes>>,
    mut cache: Local<PaintCache>,
    mut glow_mats: ResMut<Assets<ManMat>>,
) {
    let Some(art) = art else { return };
    for player in &players {
        // aktör kökünü bul (oyuncu -> ... -> SceneRoot -> kök)
        let mut root = player;
        let mut found = false;
        for _ in 0..8 {
            if men.contains(root) {
                found = true;
                break;
            }
            match parents.get(root) {
                Ok(c) => root = c.parent(),
                Err(_) => break,
            }
        }
        if !found {
            continue;
        }
        let Ok((mut man, rig)) = men.get_mut(root) else { continue };
        commands.entity(player).insert((AnimationGraphHandle(art.man.graph.clone()), AnimationTransitions::new()));
        man.player = player;
        let accent = if man.civ { art.civ.2.clone() } else { art.outfits[man.outfit % art.outfits.len()].2.clone() };
        let mut gun = None;
        let mut flash = None;
        // yüz / aksesuar için: kemik varlığı -> bağlama pozu (örgü uzayı -> kemik uzayı)
        let mut bind: Option<(Vec<Entity>, Vec<Mat4>)> = None;
        let mut head = Entity::PLACEHOLDER;
        let mut chest = Entity::PLACEHOLDER;
        let mut hips = Entity::PLACEHOLDER;
        for e in children.iter_descendants(root) {
            if let Ok((mat_name, mesh3d, skinned)) = meshes.get(e) {
                let j = mat_name.is_some_and(|n| n.0 == "M_Joints");
                let glow = cache.glow.get_or_insert_with(|| {
                    let m = |c: Color| ManMat { base: StandardMaterial { base_color: c, perceptual_roughness: 0.88, reflectance: 0.22, ..default() }, extension: ManGlow { k: GLOW } };
                    [glow_mats.add(m(Color::WHITE)), glow_mats.add(m(Color::srgb(0.78, 0.78, 0.78)))]
                });
                let paint = glow[j as usize].clone();
                let mut ec = commands.entity(e);
                if std::env::var("RUSTCOP_XNOPAINT").is_err() {
                    ec.remove::<MeshMaterial3d<StandardMaterial>>().insert(MeshMaterial3d(paint));
                }
                ec.insert(NoFrustumCulling);
                if let Some(sk) = skinned {
                    if let Some(h) = std::env::var("RUSTCOP_XNOPAINT").is_err().then(|| painted_mesh(&mut cache, &mut mesh_assets, &mesh3d.0, &sk.joints, &names, man.civ, man.outfit, man.look)).flatten() {
                        ec.insert(Mesh3d(h));
                    }
                    if bind.is_none() {
                        if let Some(ib) = bindposes.get(&sk.inverse_bindposes) {
                            bind = Some((sk.joints.clone(), ib.to_vec()));
                        }
                    }
                }
                continue;
            }
            let Ok(name) = names.get(e) else { continue };
            let n = name.as_str();
            for (bone, zone, c, half) in HIT_BOXES {
                if n == bone {
                    let part = commands.spawn((Transform::from_translation(c), Part { owner: root, half, zone })).id();
                    commands.entity(e).add_child(part);
                }
            }
            match n {
                "DEF-head" => head = e,
                "DEF-spine.002" => chest = e,
                "DEF-hips" => hips = e,
                _ => {}
            }
            match n {
                "DEF-upper_arm.L" => man.arms[0] = e,
                "DEF-forearm.L" => man.arms[1] = e,
                "DEF-upper_arm.R" => man.arms[2] = e,
                "DEF-forearm.R" => man.arms[3] = e,
                "DEF-spine.001" => man.spine = e,
                // sağ elde tabanca: namlu parmak yönünde (+Y), kabza avuçtan aşağı (-Z)
                "DEF-hand.R" if !man.civ => {
                    let g = commands
                        .spawn((
                            Mesh3d(art.gun.clone()),
                            MeshMaterial3d(art.metal.clone()),
                            Transform::from_xyz(-0.025, 0.075, 0.0).with_rotation(Quat::from_rotation_z(PI)),
                            // vuruş kutusu biraz cömert (Justice Shot kolay olsun)
                            Part { owner: root, half: Vec3::new(0.07, 0.13, 0.08), zone: Zone::Gun },
                        ))
                        .id();
                    let f = commands
                        .spawn((Mesh3d(art.flash.clone()), MeshMaterial3d(art.flash_m.clone()), Transform::from_xyz(0.0, -0.24, 0.042), Visibility::Hidden))
                        .id();
                    commands.entity(g).add_child(f);
                    commands.entity(e).add_child(g);
                    gun = Some(g);
                    flash = Some(f);
                }
                // tür aksesuarı: 0 fötr şapka, 1 yelek, 2 bere
                "DEF-head" if !man.civ && man.outfit % 3 == 0 => {
                    let b = commands.spawn((Mesh3d(art.man.brim.clone()), MeshMaterial3d(accent.clone()), Transform::from_xyz(0.0, 0.205, 0.01))).id();
                    let c = commands.spawn((Mesh3d(art.man.crown.clone()), MeshMaterial3d(accent.clone()), Transform::from_xyz(0.0, 0.25, 0.0))).id();
                    commands.entity(e).add_children(&[b, c]);
                }
                "DEF-head" if !man.civ && man.outfit % 3 == 2 => {
                    let b = commands.spawn((Mesh3d(art.man.beanie.clone()), MeshMaterial3d(accent.clone()), Transform::from_xyz(0.0, 0.17, 0.0))).id();
                    commands.entity(e).add_child(b);
                }
                "DEF-spine.002" if !man.civ && man.outfit % 3 == 1 => {
                    let v = commands.spawn((Mesh3d(art.man.vest.clone()), MeshMaterial3d(accent.clone()), Transform::from_xyz(0.0, 0.12, 0.01))).id();
                    commands.entity(e).add_child(v);
                }
                _ => {}
            }
        }
        if let Some((joints, ibm)) = bind.as_ref().filter(|_| std::env::var("RUSTCOP_XNOFACE").is_err()) {
            dress_face(&mut commands, &art.man, &man, joints, ibm, [head, chest, hips]);
        }
        if let Some(mut rig) = rig {
            rig.gun = gun;
            rig.flash = flash;
        }
    }
}

/// Durum -> (klip, geçiş ms, hız, döngü). Kısa çapraz geçişler; vuruşta önce tepki, sonra Death01.
fn pick_clip(a: &Actor, civ: bool) -> (usize, u64, f32, bool) {
    let stand = if civ { C_IDLE } else { C_PIDLE };
    match a.state {
        State::Wait => match a.exit {
            // siperin arkasında çömelik bekler
            Exit::Up | Exit::Top if !civ => (C_CROUCH, 0, 1.0, true),
            _ => (stand, 0, 1.0, true),
        },
        State::Enter => match a.exit {
            Exit::WalkL | Exit::WalkR => (C_JOG, 150, 1.0, true),
            Exit::Door => (C_WALK, 120, 1.3, true),
            // Roll 1.47 sn -> oyunun 0.6 sn'lik yuvarlanmasına sıkıştırılır
            Exit::RollL | Exit::RollR => (C_ROLL, 80, 2.45, false),
            Exit::Up | Exit::Top => (stand, 250, 1.0, true),
            _ => (stand, 200, 1.0, true),
        },
        State::Ready => (stand, 220, 1.0, true),
        State::Aiming => (C_AIM, 200, 1.0, true),
        State::Firing => (C_SHOOT, 60, 1.5, false),
        State::Surrender => (C_IDLE, 200, 1.0, true),
        State::Dying if a.t < 0.18 => (if a.headshot { C_HITH } else { C_HITC }, 60, 1.0, false),
        State::Dying => (C_DEATH, 150, 1.8, false),
    }
}

/// Aktör durumunu klibe çevirir, gövdeyi kameraya / yürüyüş yönüne döndürür, namlu ışığını yakar.
/// (Oyun zincirinde actor_ai ve shoot'tan sonra; ayırma yok.)
pub(crate) fn animate_mannequins(
    art: Option<Res<Art>>,
    mut actors: Query<(&Actor, &mut Man, &Rig, &mut Transform), Without<Camera3d>>,
    mut players: Query<(&mut AnimationPlayer, &mut AnimationTransitions)>,
    mut vis: Query<&mut Visibility, Without<Actor>>,
    cam: Query<&GlobalTransform, With<Camera3d>>,
    time: Res<Time>,
) {
    let Some(art) = art else { return };
    let Ok(cam) = cam.single() else { return };
    let cam_pos = cam.translation();
    let dt = time.delta_secs().min(0.05);
    for (a, mut man, rig, mut tf) in &mut actors {
        // klip
        if let Ok((mut player, mut tr)) = players.get_mut(man.player) {
            let (clip, fade, speed, looped) = pick_clip(a, man.civ);
            if clip != man.clip {
                let fade = if man.clip == NO_CLIP { 0 } else { fade };
                let anim = tr.play(&mut player, art.man.nodes[clip], Duration::from_millis(fade));
                anim.set_speed(speed);
                if looped {
                    anim.repeat();
                } else {
                    anim.set_repeat(RepeatAnimation::Never);
                }
                man.clip = clip;
            }
        }
        // yön: kameraya; yürürken / yuvarlanırken gidiş yönüne
        let to_cam = cam_pos - tf.translation;
        let mut yaw = to_cam.x.atan2(to_cam.z);
        let dir = a.home - a.cover;
        if a.state == State::Enter && matches!(a.exit, Exit::WalkL | Exit::WalkR | Exit::Door | Exit::RollL | Exit::RollR) && dir.length_squared() > 0.01 {
            yaw = dir.x.atan2(dir.z);
        }
        let target = Quat::from_rotation_y(yaw);
        match a.state {
            State::Wait => tf.rotation = target,
            // düşerken dönmez; yerde kısa kalır, sonra zemine gömülerek kaybolur
            State::Dying => tf.translation.y = a.home.y - ((a.t - 1.3) / 0.3).clamp(0.0, 1.0) * 0.45,
            _ => {
                let k = smooth(if a.state == State::Enter { 18.0 } else { 10.0 }, dt);
                tf.rotation = tf.rotation.slerp(target, k);
            }
        }
        // eller yukarı: sivil (ölmediyse) ve Justice Shot sonrası teslim
        let up = if (man.civ && a.state != State::Dying) || a.state == State::Surrender { 1.0 } else { 0.0 };
        man.up += (up - man.up) * smooth(if up > 0.5 { 10.0 } else { 6.0 }, dt);
        if a.state == State::Wait {
            man.up = up;
        }
        if let Some(f) = rig.flash {
            if let Ok(mut v) = vis.get_mut(f) {
                let on = a.state == State::Firing && a.t < 0.07;
                let want = if on { Visibility::Visible } else { Visibility::Hidden };
                if *v != want {
                    *v = want;
                }
            }
        }
    }
}

/// Animasyondan sonra (PostUpdate, dönüşüm yayılımından önce) kolları kaldırır: klipte "eller yukarı" yok.
/// Omuz kemiğinin bir önceki karedeki dünya dönüşü kullanılır (bir kare gecikme görünmez).
pub(crate) fn mannequin_pose(
    men: Query<(&Man, &Actor, &Transform)>,
    mut bones: Query<(&mut Transform, &ChildOf), Without<Man>>,
    globals: Query<&GlobalTransform>,
    time: Res<Time>,
) {
    let now = time.elapsed_secs();
    for (man, a, root_tf) in &men {
        if man.up < 0.002 || man.arms[0] == Entity::PLACEHOLDER {
            continue;
        }
        let w = man.up.min(1.0);
        let ph = actor_phase(a);
        let root_rot = root_tf.rotation;
        // korkudan titreme (sivil), teslimde daha sakin
        let fear = if man.civ { 1.0 } else { 0.4 };
        for side in 0..2 {
            let sx = if side == 0 { 1.0 } else { -1.0 }; // L kemikleri +X'te
            let shake = (now * 9.0 + ph + side as f32 * 1.7).sin() * 0.05 * fear;
            let upper_dir = root_rot * Vec3::new(sx * 0.8, 0.5 + shake, 0.08).normalize();
            let fore_dir = root_rot * Vec3::new(sx * 0.1, 1.0, 0.1 + shake * 0.5).normalize();
            let (ua, fa) = (man.arms[side * 2], man.arms[side * 2 + 1]);
            let Ok((_, ua_parent)) = bones.get(ua) else { continue };
            let Ok(pg) = globals.get(ua_parent.parent()) else { continue };
            let pr = pg.rotation();
            let ua_new = {
                let Ok((mut t, _)) = bones.get_mut(ua) else { continue };
                let gr = pr * t.rotation;
                let ng = Quat::from_rotation_arc((gr * Vec3::Y).normalize(), upper_dir) * gr;
                t.rotation = t.rotation.slerp(pr.inverse() * ng, w);
                pr * t.rotation
            };
            if let Ok((mut t, _)) = bones.get_mut(fa) {
                let gr = ua_new * t.rotation;
                let ng = Quat::from_rotation_arc((gr * Vec3::Y).normalize(), fore_dir) * gr;
                t.rotation = t.rotation.slerp(ua_new.inverse() * ng, w);
            }
        }
        // sivil: gövde hafifçe sallanır
        if man.civ && man.spine != Entity::PLACEHOLDER {
            if let Ok((mut t, _)) = bones.get_mut(man.spine) {
                t.rotation = t.rotation * Quat::from_rotation_z((now * 6.5 + ph).sin() * 0.05 * w) * Quat::from_rotation_x(-0.06 * w);
            }
        }
    }
}

// ================================================================ kıyafet boyama (renk blokları)
// Manken örgüsü kopyalanır ve her köşeye baskın kemiğine (+ bağlama pozundaki konumuna) göre bir bölge
// rengi yazılır: ten, saç, üst, iç gömlek, kemer, pantolon, ayakkabı, eller, şerit. Malzeme beyaz, renk
// köşe renginden gelir. Her (kaynak örgü, tür, çeşit) için bir kez üretilir ve paylaşılır: kare başına iş yok.

const R_SKIN: u8 = 0;
const R_HAIR: u8 = 1;
const R_TOP: u8 = 2;
const R_INNER: u8 = 3;
const R_BELT: u8 = 4;
const R_PANTS: u8 = 5;
const R_SHOES: u8 = 6;
const R_HANDS: u8 = 7;
const R_STRIPE: u8 = 8;

#[derive(Default)]
pub(crate) struct PaintCache {
    regions: HashMap<AssetId<Mesh>, Vec<u8>>,
    painted: HashMap<(AssetId<Mesh>, usize), Handle<Mesh>>,
    /// deri ve eklem boyası (ilk kullanımda üretilir)
    glow: Option<[Handle<ManMat>; 2]>,
}

/// Köşe rengine bağlı hafif öz ışıma + kenar ışığı (assets/shaders/man_glow.wgsl): gölgede de renk okunur.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub(crate) struct ManGlow {
    /// x taban öz ışıma, y kenar ışığı, z kenar üssü
    #[uniform(100)]
    pub(crate) k: Vec4,
}

impl MaterialExtension for ManGlow {
    fn fragment_shader() -> ShaderRef {
        "shaders/man_glow.wgsl".into()
    }
}

pub(crate) type ManMat = ExtendedMaterial<StandardMaterial, ManGlow>;

const GLOW: Vec4 = Vec4::new(0.16, 0.3, 3.0, 0.0);

/// Bağlama pozu (T-pozu, metre, yüz +Z) konumuna ve baskın kemiğe göre bölge.
fn region_of(bone: &str, p: Vec3) -> u8 {
    let torso = bone.starts_with("DEF-spine");
    match bone {
        "DEF-head" if p.y > 1.745 || (p.z < -0.02 && p.y > 1.6) => R_HAIR,
        "DEF-head" => R_SKIN,
        "DEF-neck" if p.y > 1.53 => R_SKIN,
        "DEF-foot.L" | "DEF-foot.R" | "DEF-toe.L" | "DEF-toe.R" => R_SHOES,
        "DEF-shin.L" | "DEF-shin.R" if p.y < 0.13 => R_SHOES,
        "DEF-shin.L" | "DEF-shin.R" | "DEF-thigh.L" | "DEF-thigh.R" => R_PANTS,
        "DEF-hips" if p.y > 0.995 => R_BELT,
        "DEF-hips" => R_PANTS,
        _ if bone.starts_with("DEF-hand") || bone.starts_with("DEF-f_") || bone.starts_with("DEF-thumb") => R_HANDS,
        _ if torso && p.y > 1.22 && p.y < 1.3 => R_STRIPE,
        _ if torso && p.z > 0.06 && p.x.abs() < 0.045 && p.y > 1.08 => R_INNER,
        _ => R_TOP,
    }
}

fn region_map(mesh: &Mesh, joints: &[Entity], names: &Query<&Name>) -> Option<Vec<u8>> {
    let Some(VertexAttributeValues::Float32x3(pos)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { return None };
    let Some(VertexAttributeValues::Uint16x4(ji)) = mesh.attribute(Mesh::ATTRIBUTE_JOINT_INDEX) else { return None };
    let Some(VertexAttributeValues::Float32x4(jw)) = mesh.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT) else { return None };
    let bone_names: Vec<&str> = joints.iter().map(|&e| names.get(e).map(|n| n.as_str()).unwrap_or("")).collect();
    Some(
        pos.iter()
            .zip(ji.iter().zip(jw.iter()))
            .map(|(p, (j, w))| {
                let k = (0..4).fold(0, |b, q| if w[q] > w[b] { q } else { b });
                region_of(bone_names.get(j[k] as usize).copied().unwrap_or(""), Vec3::from_array(*p))
            })
            .collect(),
    )
}

const SKINS: [(f32, f32, f32); 4] = [(0.93, 0.74, 0.6), (0.8, 0.57, 0.41), (0.58, 0.39, 0.26), (0.96, 0.81, 0.69)];
const HAIRS: [(f32, f32, f32); 4] = [(0.07, 0.055, 0.045), (0.3, 0.18, 0.08), (0.6, 0.46, 0.24), (0.16, 0.12, 0.1)];

fn rgb(c: (f32, f32, f32)) -> Color {
    Color::srgb(c.0, c.1, c.2)
}

/// Bölge renkleri (R_* sırası). Düşman: tür rengi baskın üst, koyu pantolon; sivil: açık, dost renkler.
fn palette(civ: bool, outfit: usize, v: usize) -> [Color; 9] {
    if civ {
        let top = if v / 2 % 2 == 0 { (0.8, 0.9, 1.0) } else { (0.95, 0.96, 0.97) };
        let worker = v % 2 == 0; // baret + fosforlu şerit; diğerleri şapka + çanta
        let pants = [(0.48, 0.62, 0.82), (0.76, 0.68, 0.5), (0.82, 0.76, 0.62), (0.7, 0.72, 0.75)][v];
        let skin = SKINS[(v + 2) % 4];
        return [
            rgb(skin),
            rgb(HAIRS[(v + 1) % 4]),
            rgb(top),
            rgb(top),
            rgb((0.42, 0.28, 0.16)),
            rgb(pants),
            rgb(if worker { (0.6, 0.42, 0.26) } else { (0.92, 0.92, 0.9) }),
            rgb(skin),
            rgb(if worker { (0.75, 1.0, 0.18) } else { top }),
        ];
    }
    let t = outfit % 3;
    let top = [(0.78, 0.09, 0.07), (0.95, 0.42, 0.06), (0.95, 0.72, 0.1)][t];
    // tür 0: koyu ceket içi siyah gömlek ve siyah eldiven
    let inner = if t == 0 { (0.1, 0.1, 0.12) } else { top };
    // pantolon koyu gri / lacivert / kahve: gölgede bacaklar kaybolmasın
    let pants = [(0.2, 0.21, 0.24), (0.28, 0.28, 0.3), (0.16, 0.2, 0.34), (0.3, 0.22, 0.16)][(v + t) % 4];
    let shoes = if t == 0 || v % 2 == 0 { (0.07, 0.07, 0.08) } else { (0.3, 0.17, 0.09) };
    let skin = SKINS[(v * 3 + t + 1) % 4];
    let hands = if t == 0 { (0.09, 0.09, 0.1) } else { skin };
    [rgb(skin), rgb(HAIRS[(v * 3 + t) % 4]), rgb(top), rgb(inner), rgb((0.08, 0.08, 0.08)), rgb(pants), rgb(shoes), rgb(hands), rgb(top)]
}

/// Boyalı örgü (önbellekten ya da yeni). Kaynak örgü yoksa None (eski görünüm kalır).
#[allow(clippy::too_many_arguments)]
fn painted_mesh(cache: &mut PaintCache, meshes: &mut Assets<Mesh>, src: &Handle<Mesh>, joints: &[Entity], names: &Query<&Name>, civ: bool, outfit: usize, look: usize) -> Option<Handle<Mesh>> {
    let key = if civ { 100 + look } else { (outfit % 3) * 10 + look };
    let id = src.id();
    if let Some(h) = cache.painted.get(&(id, key)) {
        return Some(h.clone());
    }
    let mesh = meshes.get(src)?;
    if !cache.regions.contains_key(&id) {
        let r = region_map(mesh, joints, names)?;
        cache.regions.insert(id, r);
    }
    let pal = palette(civ, outfit, look).map(|c| c.to_linear().to_f32_array());
    let cols: Vec<[f32; 4]> = cache.regions[&id].iter().map(|&r| pal[r as usize]).collect();
    let mut m = mesh.clone();
    m.insert_attribute(Mesh::ATTRIBUTE_COLOR, cols);
    let h = meshes.add(m);
    cache.painted.insert((id, key), h.clone());
    Some(h)
}

/// Örgü (bağlama pozu) uzayındaki bir konum/dönüşü kemik uzayına çevirir: ters bağlama matrisiyle.
fn bone_tf(joints: &[Entity], ibm: &[Mat4], bone: Entity, p: Vec3, rot: Quat) -> Option<Transform> {
    let i = joints.iter().position(|&e| e == bone)?;
    Some(Transform::from_matrix(*ibm.get(i)? * Mat4::from_rotation_translation(rot, p)))
}

/// Yüz (gözler, kaşlar ya da güneş gözlüğü) ve sivil aksesuarları (baret ya da şapka + çanta).
/// Konumlar bağlama pozunda metre cinsinden (yüz +Z); kemiklere çocuk olarak takılır.
fn dress_face(commands: &mut Commands, art: &ManArt, man: &Man, joints: &[Entity], ibm: &[Mat4], bones: [Entity; 3]) {
    let [head, chest, hips] = bones;
    let t = man.outfit % 3;
    let v = man.look;
    let shades = !man.civ && (t == 0 || (t == 1 && v % 2 == 0));
    let mut put = |bone: Entity, mesh: &Handle<Mesh>, mat: &Handle<StandardMaterial>, p: Vec3, rot: Quat| {
        if let Some(tf) = bone_tf(joints, ibm, bone, p, rot) {
            let c = commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), tf)).id();
            commands.entity(bone).add_child(c);
        }
    };
    for sx in [1.0f32, -1.0] {
        if !shades {
            put(head, &art.eye, &art.eye_m, Vec3::new(sx * 0.036, 1.686, 0.106), Quat::IDENTITY);
        }
        // düşman: iç uçları aşağı (sert bakış); sivil: iç uçları yukarı (endişeli)
        let tilt = if man.civ { -0.15 } else { 0.32 };
        put(head, &art.brow, &art.eye_m, Vec3::new(sx * 0.037, 1.721, 0.111), Quat::from_rotation_z(sx * tilt));
    }
    if shades {
        put(head, &art.shades, &art.shades_m, Vec3::new(0.0, 1.688, 0.116), Quat::IDENTITY);
    }
    if !man.civ {
        return;
    }
    if v % 2 == 0 {
        // işçi: baret (gövde rengindeki fosforlu şerit boyamada)
        put(head, &art.hardhat, &art.hat_m, Vec3::new(0.0, 1.752, -0.005), Quat::IDENTITY);
        put(head, &art.brim, &art.hat_m, Vec3::new(0.0, 1.745, 0.008), Quat::IDENTITY);
    } else {
        // şapka + omuz çantası
        put(head, &art.beanie, &art.cap_m, Vec3::new(0.0, 1.755, -0.005), Quat::IDENTITY);
        put(head, &art.visor, &art.cap_m, Vec3::new(0.0, 1.748, 0.15), Quat::IDENTITY);
        put(chest, &art.strap, &art.bag_m, Vec3::new(0.0, 1.27, 0.13), Quat::from_rotation_z(-0.55) * Quat::from_rotation_x(-0.12));
        put(hips, &art.bag, &art.bag_m, Vec3::new(-0.2, 0.98, 0.0), Quat::IDENTITY);
    }
}

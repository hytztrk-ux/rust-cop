#![allow(unused_imports)]
use bevy::animation::{AnimationTarget, RepeatAnimation};
use bevy::gltf::GltfMaterialName;
use bevy::prelude::*;
use bevy::render::view::NoFrustumCulling;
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
}

pub(crate) fn mannequin_art(assets: &AssetServer, graphs: &mut Assets<AnimationGraph>, meshes: &mut Assets<Mesh>) -> ManArt {
    let clips = CLIP_GLTF.iter().map(|&i| assets.load(GltfAssetLabel::Animation(i).from_asset(MAN_PATH)));
    let (graph, nodes) = AnimationGraph::from_clips(clips);
    ManArt {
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
            Man { civ, outfit: p.outfit, player: Entity::PLACEHOLDER, clip: NO_CLIP, arms: [Entity::PLACEHOLDER; 4], spine: Entity::PLACEHOLDER, up: if civ { 1.0 } else { 0.0 } },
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
    meshes: Query<Option<&GltfMaterialName>, With<MeshMaterial3d<StandardMaterial>>>,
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
        let (main, joints, accent) = if man.civ { art.civ.clone() } else { art.outfits[man.outfit % art.outfits.len()].clone() };
        let mut gun = None;
        let mut flash = None;
        for e in children.iter_descendants(root) {
            if let Ok(mat_name) = meshes.get(e) {
                let j = mat_name.is_some_and(|n| n.0 == "M_Joints");
                commands.entity(e).insert((MeshMaterial3d(if j { joints.clone() } else { main.clone() }), NoFrustumCulling));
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

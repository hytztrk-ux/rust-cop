#![allow(unused_imports)]
use bevy::pbr::NotShadowCaster;
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, TAU};
use crate::prelude::*;
use crate::state::State;

// ================================================================ hasarla parçalanan araba (durak 5)
//
// Araba durağın ortasında, düşmanların siperi. Kurşunun çarptığı parça kırılır: cam ilk vuruşta tuzla buz olur
// (sonra kurşunu durdurmaz), kapı / kaput / bagaj / tampon / ayna ezilir sonra kopup uçar ve yerde kalır,
// lastik iner (araba o köşeye çöker), far kırılır. Her vuruş hasarı 1 artırır: CAR_SMOKE_DMG'de kaput tüter,
// CAR_FIRE_DMG'de yanar; yanarken arabaya gelen ilk kurşun onu varil gibi patlatır (yarıçaptaki düşmanlar ölür,
// sivil cezası, sarsıntı, çoklu indirme ödülü) ve geriye yanık enkaz kalır. Durak düşmanlar ölünce biter,
// araba patlamasa da.

/// Arabanın durağı (STOPS indeksi: 5. durak).
pub(crate) const CAR_STOP: usize = 4;
/// Arabanın yerdeki merkezi. Uzun ekseni dünya X'i (ön/kaput -X, yakın yan +Z: kameraya bakan yan).
pub(crate) const CAR_POS: Vec3 = Vec3::new(6.0, 0.0, -39.5);
pub(crate) const CAR_HALF_L: f32 = 2.15;
pub(crate) const CAR_HALF_W: f32 = 0.9;
/// Görüş ve kurşun durduran alt gövde kutusu (yerel merkez, yarı boyut). Cam, tavan ve direkler görüşü kesmez.
pub(crate) const CAR_BODY_C: Vec3 = Vec3::new(0.0, 0.63, 0.0);
pub(crate) const CAR_BODY_H: Vec3 = Vec3::new(2.15, 0.29, 0.9);
/// Hasar eşikleri (her isabet +1): duman, yangın. Yanarken gelen ilk isabet patlatır.
pub(crate) const CAR_SMOKE_DMG: u32 = 6;
pub(crate) const CAR_FIRE_DMG: u32 = 11;
/// Patlama yarıçapı (arabanın merkezinden, yerde; yükseklik farkı < 1.5 m).
pub(crate) const CAR_BLAST_RADIUS: f32 = 4.0;
/// Aynı anda yaşayan en çok cam kırığı.
pub(crate) const CAR_MAX_SHARDS: usize = 48;
/// İnen lastiğin o köşede gövdeyi indirdiği miktar (m).
pub(crate) const CAR_TYRE_SAG: f32 = 0.11;
/// Parça puanları (cam / far: 50, kopan parça / lastik: 100). Patlama varil puanını kullanır.
pub(crate) const CAR_GLASS_PTS: i32 = 50;
pub(crate) const CAR_PART_PTS: i32 = 100;
/// Durak 5 düşmanlarının çıkış noktası (spawn sırasına göre; None = place()'in varsayılanı).
/// 1: kaputun arkasından sola eğilir, 3: bagajın arkasından sağa, 6: arabanın içinden yakın arka kapıdan iner.
pub(crate) const CAR_COVERS: [Option<Vec3>; 7] = [
    None,
    Some(Vec3::new(4.1, 0.0, -41.0)),
    None,
    Some(Vec3::new(7.9, 0.0, -41.0)),
    None,
    None,
    Some(Vec3::new(6.55, 0.0, -39.2)),
];
/// Bot dalga arasında bu sırayla parçalara ateş eder (hasar kademeleri denensin).
pub(crate) const BOT_CAR_ORDER: [&str; 10] = ["ayna_yakin", "far_yakin", "lastik_on_yakin", "kaput", "tampon_on", "kapi_on_yakin", "lastik_arka_yakin", "bagaj", "stop_yakin", "tampon_arka"];

pub(crate) fn car_cover(idx: usize) -> Option<Vec3> {
    CAR_COVERS.get(idx).copied().flatten()
}

/// build_level'in görüş / gömülme testleri için gövde kutusu (dünya merkezi, tam boyut).
pub(crate) fn car_static_box() -> (Vec3, Vec3, Color) {
    (CAR_POS + CAR_BODY_C, CAR_BODY_H * 2.0, Color::BLACK)
}

pub(crate) fn in_car_blast(p: Vec3) -> bool {
    Vec2::new(p.x - CAR_POS.x, p.z - CAR_POS.z).length() < CAR_BLAST_RADIUS && (p.y - CAR_POS.y).abs() < 1.5
}

/// Sivil yerleşim kuralı (durak 5): patlama yarıçapı + 0.4 m dışında ve kameradan bakınca arabanın
/// arkasında / önünde değil (arabanın açısal yarı genişliği + 0.6 m + sivilin yarı genişliği).
pub(crate) fn car_civ_ok(cam: Vec3, h: Vec3) -> bool {
    if Vec2::new(h.x - CAR_POS.x, h.z - CAR_POS.z).length() <= CAR_BLAST_RADIUS + 0.4 {
        return false;
    }
    let chest = h + Vec3::Y;
    let car_c = CAR_POS + Vec3::Y * 0.8;
    let need = ((CAR_HALF_L + 0.6) / (car_c - cam).length().max(0.5)).atan().to_degrees() + (CIV_HALF_W / (chest - cam).length().max(0.5)).atan().to_degrees();
    angular_sep_deg(cam, chest, car_c) >= need
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum CarStage {
    Intact,
    Smoke,
    Fire,
    Wreck,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum PartKind {
    Body,   // alt gövde: ezilir, kopmaz
    Panel,  // tavan: ezilir, kopmaz
    Glass,  // ilk vuruşta kırılır
    Detach, // hp biter: kopar, uçar
    Tyre,   // iner, köşe çöker
    Light,  // kırılır, söner
}

pub(crate) struct CarPart {
    pub(crate) name: &'static str,
    pub(crate) label: &'static str,
    pub(crate) kind: PartKind,
    /// isabet kutusu (arabanın yerel ekseninde merkez + yarı boyut; eğim yok sayılır)
    pub(crate) c: Vec3,
    pub(crate) h: Vec3,
    pub(crate) hp: i32,
    pub(crate) ent: Entity,
    pub(crate) local: Transform,
    pub(crate) gone: bool,
    pub(crate) open: bool,
    pub(crate) dented: bool,
    pub(crate) corner: usize,
}

#[derive(Resource)]
pub(crate) struct Car {
    pub(crate) root: Entity,
    /// kök konumu (lastik inince alçalır)
    pub(crate) pos: Vec3,
    pub(crate) parts: Vec<CarPart>,
    /// boyalı parçalar (ilk üçü: ön gövde, arka gövde, marşpiyel); patlamada hepsi yanık olur
    pub(crate) paint: Vec<Entity>,
    pub(crate) dmg: u32,
    pub(crate) stage: CarStage,
    pub(crate) sag: [f32; 4],
    pub(crate) fx_t: f32,
    dent: Handle<StandardMaterial>,
    burnt: Handle<StandardMaterial>,
    shard_m: Handle<StandardMaterial>,
    light_off: Handle<StandardMaterial>,
    shard: Handle<Mesh>,
}

impl Car {
    /// Işının ilk çarptığı sağlam parça (kırık cam, kopmuş / açık parça engel değil).
    pub(crate) fn ray(&self, o: Vec3, d: Vec3) -> Option<(f32, usize)> {
        let lo = o - self.pos;
        let mut best: Option<(f32, usize)> = None;
        for (i, p) in self.parts.iter().enumerate() {
            if p.gone || p.open {
                continue;
            }
            if let Some((t, _)) = ray_aabb(lo, d, p.c, p.h) {
                if best.is_none_or(|(bt, _)| t < bt) {
                    best = Some((t, i));
                }
            }
        }
        best
    }
    /// from -> to doğrusu arabaya çarpıyor mu?
    pub(crate) fn blocks(&self, from: Vec3, to: Vec3) -> bool {
        let v = to - from;
        let len = v.length();
        len > 1e-3 && self.ray(from, v / len).is_some_and(|(t, _)| t < len - 0.1)
    }
    pub(crate) fn find(&self, name: &str) -> Option<usize> {
        self.parts.iter().position(|p| p.name == name)
    }
}

/// Oyuncunun kurşunu arabanın bir parçasına çarptı (shoot yazar, car_damage okur).
#[derive(Event)]
pub(crate) struct CarHit {
    pub(crate) part: usize,
    pub(crate) point: Vec3,
    pub(crate) dir: Vec3,
    pub(crate) cursor: Vec2,
}

#[derive(Component)]
pub(crate) struct CarShard;
/// Kopmuş araba parçası (yere inince Flying kaldırılır: donar).
#[derive(Component)]
pub(crate) struct CarPiece;

fn root_tf(sag: [f32; 4]) -> Transform {
    // köşeler: 0 ön-yakın, 1 ön-uzak, 2 arka-yakın, 3 arka-uzak
    let pitch = ((sag[0] + sag[1]) - (sag[2] + sag[3])) * 0.5 / 2.7;
    let roll = ((sag[0] + sag[2]) - (sag[1] + sag[3])) * 0.5 / 1.6;
    let drop = (sag[0] + sag[1] + sag[2] + sag[3]) * 0.25;
    Transform::from_translation(CAR_POS - Vec3::Y * drop).with_rotation(Quat::from_rotation_z(pitch) * Quat::from_rotation_x(roll))
}

fn apply_root(commands: &mut Commands, car: &mut Car) {
    let tf = root_tf(car.sag);
    car.pos = tf.translation;
    commands.entity(car.root).insert(tf);
}

fn piece(commands: &mut Commands, root: Entity, mesh: Handle<Mesh>, mat: &Handle<StandardMaterial>, tf: Transform) -> Entity {
    let e = commands.spawn((Mesh3d(mesh), MeshMaterial3d(mat.clone()), tf)).id();
    commands.entity(root).add_child(e);
    e
}

#[allow(clippy::too_many_arguments)]
fn part(name: &'static str, label: &'static str, kind: PartKind, c: Vec3, h: Vec3, hp: i32, ent: Entity, local: Transform) -> CarPart {
    CarPart { name, label, kind, c, h, hp, ent, local, gone: false, open: false, dented: false, corner: 0 }
}

/// Arabayı ilkel şekillerden kurar (düz renkli low-poly). Kopabilen parçalar yatık modellenir ve takılı
/// dururken döndürülür: yere düşünce Debris onları yatırır (yalnız Y dönüşü kalır).
pub(crate) fn setup_car(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let paint = materials.add(StandardMaterial { base_color: Color::srgb(0.1, 0.52, 0.56), metallic: 0.3, perceptual_roughness: 0.42, ..default() });
    let dent = materials.add(StandardMaterial { base_color: Color::srgb(0.07, 0.3, 0.32), metallic: 0.15, perceptual_roughness: 0.85, ..default() });
    let burnt = materials.add(StandardMaterial { base_color: Color::srgb(0.07, 0.06, 0.055), perceptual_roughness: 1.0, ..default() });
    let glass = materials.add(StandardMaterial { base_color: Color::srgba(0.22, 0.34, 0.42, 0.5), alpha_mode: AlphaMode::Blend, perceptual_roughness: 0.08, reflectance: 0.8, ..default() });
    let shard_m = materials.add(StandardMaterial { base_color: Color::srgb(0.72, 0.86, 0.92), emissive: LinearRgba::rgb(0.15, 0.2, 0.22), perceptual_roughness: 0.1, ..default() });
    let black = flat(&mut materials, Color::srgb(0.06, 0.06, 0.07));
    let trim = flat(&mut materials, Color::srgb(0.16, 0.16, 0.17));
    let interior = flat(&mut materials, Color::srgb(0.12, 0.1, 0.09));
    let seat = flat(&mut materials, Color::srgb(0.36, 0.25, 0.18));
    let tyre_m = flat(&mut materials, Color::srgb(0.08, 0.08, 0.08));
    let rim_m = materials.add(StandardMaterial { base_color: Color::srgb(0.75, 0.76, 0.78), metallic: 0.7, perceptual_roughness: 0.3, ..default() });
    let head_m = materials.add(StandardMaterial { base_color: Color::srgb(1.0, 0.97, 0.85), emissive: LinearRgba::rgb(2.0, 1.9, 1.5), ..default() });
    let tail_m = materials.add(StandardMaterial { base_color: Color::srgb(0.85, 0.05, 0.04), emissive: LinearRgba::rgb(1.2, 0.05, 0.02), ..default() });
    let light_off = flat(&mut materials, Color::srgb(0.12, 0.11, 0.1));
    let plate_m = flat(&mut materials, Color::srgb(0.93, 0.93, 0.9));

    let tyre_mesh = meshes.add(Cylinder::new(0.33, 0.22).mesh().resolution(14).build().rotated_by(Quat::from_rotation_x(FRAC_PI_2)));
    let rim_mesh = meshes.add(Cylinder::new(0.19, 0.235).mesh().resolution(10).build().rotated_by(Quat::from_rotation_x(FRAC_PI_2)));
    let wheel_mesh = meshes.add(Cylinder::new(0.15, 0.03).mesh().resolution(10).build());
    let shard = meshes.add(Cuboid::new(0.07, 0.012, 0.05));
    let mut cub = |x: f32, y: f32, z: f32| meshes.add(Cuboid::new(x, y, z));
    let t = Transform::from_xyz;
    let v = Vec3::new;
    let rz = Quat::from_rotation_z;

    let root = commands.spawn((Transform::from_translation(CAR_POS), Visibility::default())).id();
    let mut parts: Vec<CarPart> = Vec::new();
    let mut pe: Vec<Entity> = Vec::new();
    // alt gövde: ön ve arka bölüm boyalı, orta bölüm koyu iç (kapı kopunca görünür), marşpiyel, şasi
    pe.push(piece(&mut commands, root, cub(1.4, 0.58, 1.8), &paint, t(-1.45, 0.63, 0.0)));
    pe.push(piece(&mut commands, root, cub(1.2, 0.58, 1.8), &paint, t(1.55, 0.63, 0.0)));
    pe.push(piece(&mut commands, root, cub(1.7, 0.12, 1.8), &paint, t(0.1, 0.38, 0.0)));
    piece(&mut commands, root, cub(1.7, 0.5, 1.5), &interior, t(0.1, 0.59, 0.0));
    piece(&mut commands, root, cub(3.9, 0.1, 1.6), &black, t(0.0, 0.3, 0.0));
    piece(&mut commands, root, cub(1.1, 0.02, 1.6), &black, t(-1.5, 0.925, 0.0)); // motor bölmesi
    piece(&mut commands, root, cub(0.9, 0.02, 1.6), &black, t(1.6, 0.925, 0.0)); // bagaj içi
    piece(&mut commands, root, cub(1.85, 0.04, 1.82), &trim, t(0.1, 0.94, 0.0)); // cam altı çıtası
    piece(&mut commands, root, cub(0.03, 0.15, 0.75), &black, t(-2.165, 0.72, 0.0)); // ızgara
    parts.push(part("govde", "", PartKind::Body, CAR_BODY_C, CAR_BODY_H, 999, pe[0], Transform::IDENTITY));
    // tavan
    let tf = t(0.15, 1.41, 0.0);
    let e = piece(&mut commands, root, cub(1.5, 0.06, 1.56), &paint, tf);
    pe.push(e);
    parts.push(part("tavan", "", PartKind::Panel, v(0.15, 1.41, 0.0), v(0.75, 0.04, 0.78), 999, e, tf));
    // camlar: ön, arka (eğik), dört yan cam
    let tf = t(-0.72, 1.17, 0.0).with_rotation(rz(-0.62));
    let e = piece(&mut commands, root, cub(0.04, 0.52, 1.5), &glass, tf);
    parts.push(part("on_cam", "CAM!", PartKind::Glass, v(-0.72, 1.17, 0.0), v(0.16, 0.21, 0.75), 1, e, tf));
    let tf = t(1.05, 1.17, 0.0).with_rotation(rz(0.75));
    let e = piece(&mut commands, root, cub(0.04, 0.5, 1.5), &glass, tf);
    parts.push(part("arka_cam", "CAM!", PartKind::Glass, v(1.05, 1.17, 0.0), v(0.17, 0.2, 0.75), 1, e, tf));
    for (name, x, w, z) in [("cam_on_yakin", -0.28f32, 0.62f32, 0.79f32), ("cam_arka_yakin", 0.5, 0.7, 0.79), ("cam_on_uzak", -0.28, 0.62, -0.79), ("cam_arka_uzak", 0.5, 0.7, -0.79)] {
        let tf = t(x, 1.17, z);
        let e = piece(&mut commands, root, cub(w, 0.38, 0.03), &glass, tf);
        parts.push(part(name, "CAM!", PartKind::Glass, v(x, 1.17, z), v(w * 0.5, 0.19, 0.03), 1, e, tf));
    }
    // direkler (A, B, C) ve iç: koltuklar, arka koltuk, torpido, direksiyon
    for z in [-0.77f32, 0.77] {
        piece(&mut commands, root, cub(0.05, 0.52, 0.05), &black, t(-0.72, 1.17, z).with_rotation(rz(-0.62)));
        piece(&mut commands, root, cub(0.07, 0.42, 0.05), &black, t(0.11, 1.17, z * 1.026));
        piece(&mut commands, root, cub(0.05, 0.5, 0.05), &black, t(1.05, 1.17, z).with_rotation(rz(0.75)));
        piece(&mut commands, root, cub(0.45, 0.1, 0.45), &seat, t(-0.15, 0.89, z * 0.5));
        piece(&mut commands, root, cub(0.12, 0.45, 0.45), &seat, t(0.07, 1.1, z * 0.5).with_rotation(rz(0.15)));
    }
    piece(&mut commands, root, cub(0.12, 0.4, 1.3), &seat, t(0.78, 1.04, 0.0));
    piece(&mut commands, root, cub(0.3, 0.1, 1.5), &black, t(-0.55, 1.0, 0.0));
    piece(&mut commands, root, wheel_mesh, &black, t(-0.4, 1.08, 0.38).with_rotation(rz(1.2)));
    // kaput ve bagaj kapağı (yatık)
    let tf = t(-1.53, 0.955, 0.0).with_rotation(rz(0.035));
    let e = piece(&mut commands, root, cub(1.22, 0.05, 1.72), &paint, tf);
    pe.push(e);
    parts.push(part("kaput", "KAPUT!", PartKind::Detach, v(-1.53, 0.955, 0.0), v(0.61, 0.035, 0.86), 3, e, tf));
    let tf = t(1.62, 0.955, 0.0);
    let e = piece(&mut commands, root, cub(1.0, 0.05, 1.72), &paint, tf);
    pe.push(e);
    parts.push(part("bagaj", "BAGAJ!", PartKind::Detach, v(1.62, 0.955, 0.0), v(0.5, 0.035, 0.86), 3, e, tf));
    // kapılar: yatık levha, X ekseninde -90 derece döndürülüp dikilir (yerel y -> dünya -z, z -> dünya y)
    let door_rot = Quat::from_rotation_x(-FRAC_PI_2);
    for (name, x, z) in [("kapi_on_yakin", -0.33f32, 0.88f32), ("kapi_arka_yakin", 0.52, 0.88), ("kapi_on_uzak", -0.33, -0.88), ("kapi_arka_uzak", 0.52, -0.88)] {
        let tf = t(x, 0.69, z).with_rotation(door_rot);
        let e = piece(&mut commands, root, cub(0.86, 0.06, 0.5), &paint, tf);
        pe.push(e);
        let hy = if z > 0.0 { -0.035 } else { 0.035 };
        let handle = commands.spawn((Mesh3d(cub(0.14, 0.03, 0.03)), MeshMaterial3d(trim.clone()), t(0.25, hy, 0.12))).id();
        commands.entity(e).add_child(handle);
        parts.push(part(name, "KAPI!", PartKind::Detach, v(x, 0.69, z), v(0.43, 0.25, 0.04), 3, e, tf));
    }
    // tamponlar (Z'de 90 derece: yerel x -> dünya y, y -> dünya -x) + plaka
    for (name, x, s) in [("tampon_on", -2.2f32, -1.0f32), ("tampon_arka", 2.2, 1.0)] {
        let tf = t(x, 0.42, 0.0).with_rotation(rz(FRAC_PI_2));
        let e = piece(&mut commands, root, cub(0.22, 0.16, 1.86), &trim, tf);
        pe.push(e);
        let plate = commands.spawn((Mesh3d(cub(0.11, 0.02, 0.42)), MeshMaterial3d(plate_m.clone()), t(0.0, -s * 0.09, 0.0))).id();
        commands.entity(e).add_child(plate);
        parts.push(part(name, "TAMPON!", PartKind::Detach, v(x, 0.42, 0.0), v(0.08, 0.11, 0.93), 2, e, tf));
    }
    // aynalar
    for (name, z) in [("ayna_yakin", 0.98f32), ("ayna_uzak", -0.98)] {
        let tf = t(-0.55, 1.0, z);
        let e = piece(&mut commands, root, cub(0.16, 0.1, 0.12), &paint, tf);
        pe.push(e);
        parts.push(part(name, "AYNA!", PartKind::Detach, v(-0.55, 1.0, z), v(0.08, 0.05, 0.06), 1, e, tf));
    }
    // farlar ve stoplar
    for (name, x, y, z, hs, mat, label) in [
        ("far_yakin", -2.165f32, 0.74f32, 0.6f32, v(0.02, 0.06, 0.16), &head_m, "FAR!"),
        ("far_uzak", -2.165, 0.74, -0.6, v(0.02, 0.06, 0.16), &head_m, "FAR!"),
        ("stop_yakin", 2.165, 0.76, 0.62, v(0.02, 0.05, 0.15), &tail_m, "STOP!"),
        ("stop_uzak", 2.165, 0.76, -0.62, v(0.02, 0.05, 0.15), &tail_m, "STOP!"),
    ] {
        let tf = t(x, y, z);
        let e = piece(&mut commands, root, cub(hs.x * 2.0, hs.y * 2.0, hs.z * 2.0), mat, tf);
        parts.push(part(name, label, PartKind::Light, v(x, y, z), hs + v(0.01, 0.0, 0.0), 1, e, tf));
    }
    // tekerlekler: lastik + jant (lastik inince ikisi birlikte basılır)
    for (i, (name, x, z)) in [("lastik_on_yakin", -1.35f32, 0.8f32), ("lastik_on_uzak", -1.35, -0.8), ("lastik_arka_yakin", 1.35, 0.8), ("lastik_arka_uzak", 1.35, -0.8)].into_iter().enumerate() {
        let tf = t(x, 0.33, z);
        let e = piece(&mut commands, root, tyre_mesh.clone(), &tyre_m, tf);
        let rim = commands.spawn((Mesh3d(rim_mesh.clone()), MeshMaterial3d(rim_m.clone()), Transform::IDENTITY)).id();
        commands.entity(e).add_child(rim);
        let mut p = part(name, "LASTİK!", PartKind::Tyre, v(x, 0.33, z), v(0.33, 0.33, 0.115), 1, e, tf);
        p.corner = i;
        parts.push(p);
    }
    commands.insert_resource(Car { root, pos: CAR_POS, parts, paint: pe, dmg: 0, stage: CarStage::Intact, sag: [0.0; 4], fx_t: 0.0, dent, burnt, shard_m, light_off, shard });
}

/// Gövde kutusu görüş hattı testlerine (Walls) eklenir; collect_walls'tan sonra çalışır.
pub(crate) fn car_walls(mut walls: ResMut<Walls>) {
    walls.0.push((CAR_POS + CAR_BODY_C, CAR_BODY_H));
}

fn log_car(bot: &mut Bot, stage: &str, part: &str, by: &str, dmg: u32) {
    if bot.on {
        let line = format!("{:6.1}s CAR stage={} part={}{} dmg={}", bot.t, stage, part, by, dmg);
        bot.log.push(line);
    }
}

fn spawn_shards(commands: &mut Commands, car: &Car, at: Vec3, dir: Vec3, n: usize, live: &mut usize, now: f32) {
    let n = n.min(CAR_MAX_SHARDS.saturating_sub(*live));
    *live += n;
    for i in 0..n {
        let s = now * 3.1 + i as f32 * 1.73;
        let a = jitter(s) * TAU;
        let vel = Vec3::new(a.cos() * 1.6, 1.5 + jitter(s + 0.4) * 2.5, a.sin() * 1.6) + dir * (1.0 + jitter(s + 0.9) * 1.5);
        let off = (Vec3::new(jitter(s + 0.2), jitter(s + 0.3), jitter(s + 0.6)) - Vec3::splat(0.5)) * 0.3;
        commands.spawn((
            Mesh3d(car.shard.clone()),
            MeshMaterial3d(car.shard_m.clone()),
            Transform::from_translation(at + off).with_rotation(Quat::from_rotation_y(a)),
            Flying { vel, spin: Vec3::new(8.0 + jitter(s + 1.1) * 6.0, 5.0, 7.0) },
            Lifetime(1.0 + jitter(s + 1.5) * 0.8),
            Debris,
            CarShard,
            NotShadowCaster,
        ));
    }
}

/// Parça arabadan kopar: kökten ayrılır, dünya konumuyla uçar (Debris: seker, yere yatar).
fn detach(commands: &mut Commands, car: &mut Car, i: usize, push: Vec3, now: f32) {
    let world = root_tf(car.sag).mul_transform(car.parts[i].local);
    let p = &mut car.parts[i];
    p.gone = true;
    let out = Vec3::new(world.translation.x - CAR_POS.x, 0.0, world.translation.z - CAR_POS.z).normalize_or_zero();
    let s = now * 1.7 + i as f32 * 2.3;
    let vel = out * (2.0 + jitter(s) * 1.5) + push + Vec3::Y * (4.0 + jitter(s + 0.5) * 2.5);
    let spin = Vec3::new(5.0 + jitter(s + 0.2) * 5.0, 3.0, 6.0 + jitter(s + 0.7) * 4.0);
    commands.entity(p.ent).remove::<ChildOf>().insert((world, Flying { vel, spin }, Debris, CarPiece));
}

/// Bir isabetin parçaya etkisi. cursor None = düşman kurşunu (puan / açılır yazı yok).
#[allow(clippy::too_many_arguments)]
fn damage_part(commands: &mut Commands, car: &mut Car, i: usize, point: Vec3, dir: Vec3, cursor: Option<Vec2>, game: &mut Game, bot: &mut Bot, art: &Art, sfx: &Sfx, now: f32, live: &mut usize) {
    let (kind, name, label, ent) = (car.parts[i].kind, car.parts[i].name, car.parts[i].label, car.parts[i].ent);
    let by = if cursor.is_some() { "" } else { " by=enemy" };
    car.dmg += 1;
    let mut pts = 0;
    match kind {
        PartKind::Glass => {
            car.parts[i].gone = true;
            commands.entity(ent).insert(Visibility::Hidden);
            spawn_shards(commands, car, point, dir, 12, live, now);
            play(commands, &sfx.hit, 0.7, 1.7 + jitter(now) * 0.3);
            play(commands, &sfx.ricochet, 0.5, 1.5);
            pts = CAR_GLASS_PTS;
            log_car(bot, "glass", name, by, car.dmg);
        }
        PartKind::Light => {
            car.parts[i].gone = true;
            commands.entity(ent).insert(MeshMaterial3d(car.light_off.clone()));
            spawn_shards(commands, car, point, dir, 5, live, now);
            spawn_sparks(commands, art, point - dir * 0.05, -dir, 6, 3.0, now);
            play(commands, &sfx.hit, 0.6, 1.9);
            pts = CAR_GLASS_PTS;
            log_car(bot, "light", name, by, car.dmg);
        }
        PartKind::Tyre => {
            car.parts[i].gone = true;
            car.sag[car.parts[i].corner] = CAR_TYRE_SAG;
            let mut tf = car.parts[i].local;
            tf.translation.y -= 0.07;
            tf.scale = Vec3::new(1.0, 0.72, 1.0);
            car.parts[i].local = tf;
            commands.entity(ent).insert(tf);
            apply_root(commands, car);
            for k in 0..4 {
                let s = now + k as f32 * 3.1;
                let vel = Vec3::new((jitter(s) - 0.5) * 2.0, 0.6, (jitter(s + 0.5) - 0.5) * 2.0) - dir * 0.5;
                spawn_puff(commands, art, point + Vec3::Y * 0.1, vel, 0.9, (0.15, 0.7), true, 0.5, s);
            }
            play(commands, &sfx.enemy_shot, 0.6, 0.55);
            play(commands, &sfx.reload_open, 0.6, 0.5);
            pts = CAR_PART_PTS;
            log_car(bot, "tyre", name, by, car.dmg);
        }
        PartKind::Detach => {
            car.parts[i].hp -= 1;
            if car.parts[i].hp > 0 {
                spawn_sparks(commands, art, point - dir * 0.04, -dir, 6, 3.5, now);
                play(commands, &sfx.ricochet, 0.5, 0.75 + jitter(now) * 0.2);
                if !car.parts[i].dented {
                    car.parts[i].dented = true;
                    commands.entity(ent).insert(MeshMaterial3d(car.dent.clone()));
                    log_car(bot, "dent", name, by, car.dmg);
                }
            } else {
                detach(commands, car, i, dir * 2.5, now);
                spawn_sparks(commands, art, point, -dir, 10, 4.5, now);
                spawn_puff(commands, art, point, Vec3::Y * 0.6 - dir * 0.4, 1.0, (0.2, 0.9), true, 0.45, now + 2.0);
                play(commands, &sfx.hit, 0.8, 0.6);
                play(commands, &sfx.ricochet, 0.6, 0.55);
                pts = CAR_PART_PTS;
                log_car(bot, "part", name, by, car.dmg);
            }
        }
        PartKind::Body | PartKind::Panel => {
            spawn_sparks(commands, art, point - dir * 0.04, -dir, 6, 3.5, now);
            play(commands, &sfx.ricochet, 0.5, 0.7 + jitter(now) * 0.2);
            if !car.parts[i].dented {
                car.parts[i].dented = true;
                if kind == PartKind::Body {
                    for k in 0..3 {
                        commands.entity(car.paint[k]).insert(MeshMaterial3d(car.dent.clone()));
                    }
                } else {
                    commands.entity(ent).insert(MeshMaterial3d(car.dent.clone()));
                }
                log_car(bot, "dent", name, by, car.dmg);
            }
        }
    }
    if let Some(cur) = cursor {
        game.hits += 1;
        if pts > 0 {
            game.score += pts;
            popup(commands, cur, &format!("{label} +{pts}"), Color::srgb(0.6, 0.9, 1.0));
        }
    }
    let cur = cursor.unwrap_or(Vec2::new(560.0, 300.0));
    if car.stage == CarStage::Intact && car.dmg >= CAR_SMOKE_DMG {
        car.stage = CarStage::Smoke;
        log_car(bot, "smoke", "kaput", "", car.dmg);
        popup(commands, cur + Vec2::new(0.0, 30.0), "ARAÇ DUMAN ATIYOR!", Color::srgb(0.85, 0.85, 0.85));
        play(commands, &sfx.reload_open, 0.7, 0.4);
    }
    if car.stage == CarStage::Smoke && car.dmg >= CAR_FIRE_DMG {
        car.stage = CarStage::Fire;
        log_car(bot, "fire", "kaput", "", car.dmg);
        popup(commands, cur + Vec2::new(0.0, 30.0), "ARAÇ YANIYOR!", Color::srgb(1.0, 0.5, 0.1));
        play(commands, &sfx.shot, 0.8, 0.5);
    }
}

/// Yanan araba patlar: varil kuralları (yarıçaptaki düşmanlar ölür, puan + çoklu indirme, sivil cezası,
/// sarsıntı), daha büyük ateş topu; camlar kırılır, lastikler iner, kalan parçalar uçar, boya yanar.
#[allow(clippy::too_many_arguments)]
fn explode(commands: &mut Commands, car: &mut Car, actors: &mut Query<(&mut Actor, &Transform)>, cursor: Vec2, game: &mut Game, bot: &mut Bot, art: &Art, bart: &BarrelArt, sfx: &Sfx, right: Vec3, now: f32, live: &mut usize) {
    car.stage = CarStage::Wreck;
    let center = car.pos + Vec3::new(-0.6, 0.7, 0.0);
    let (mut kills, mut civs) = (0i32, 0i32);
    for (mut a, tf) in actors.iter_mut() {
        // arabanın içinde bekleyen (kapıdan inecek) düşman da ölür: enkazdan inmesin
        let in_car = a.state == State::Wait && Vec2::new(a.cover.x - CAR_POS.x, a.cover.z - CAR_POS.z).length() < 1.2;
        if !in_car && matches!(a.state, State::Wait | State::Dying | State::Surrender) || !in_car_blast(tf.translation) {
            continue;
        }
        a.hit_dir = if (tf.translation - CAR_POS).dot(right) > 0.0 { 1.0 } else { -1.0 };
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
    game.hits += 1;
    game.hitmark = 0.25;
    game.killmark = kills > 0;
    game.shake = game.shake.max(0.9);
    let text = if kills >= 2 { format!("ARAÇ PATLADI! x{kills}  +{pts}") } else if kills == 1 { format!("ARAÇ PATLADI! +{pts}") } else { "ARAÇ PATLADI!".to_string() };
    popup(commands, cursor, &text, Color::srgb(1.0, 0.55, 0.15));
    if civs > 0 {
        popup(commands, cursor + Vec2::new(0.0, 30.0), "CIVILIAN! -500", Color::srgb(1.0, 0.3, 0.3));
    }
    if bot.on {
        let line = format!("{:6.1}s CAR stage=explode kills={} civ={} dmg={}", bot.t, kills, civs, car.dmg);
        bot.log.push(line);
        for _ in 0..civs {
            let line = format!("{:6.1}s HIT stop={} zone=blast kind=CIVILIAN", bot.t, game.stop + 1);
            bot.log.push(line);
        }
    }
    play(commands, &sfx.shot, 1.0, 0.36);
    play(commands, &sfx.enemy_shot, 1.0, 0.42);
    play(commands, &sfx.hit, 0.9, 0.38);
    play(commands, &sfx.ricochet, 0.6, 0.45);
    commands.spawn((
        PointLight { intensity: 6.0e6, range: 26.0, color: Color::srgb(1.0, 0.62, 0.28), shadows_enabled: false, ..default() },
        Transform::from_translation(center + Vec3::Y),
        BlastLight { age: 0.0 },
    ));
    commands.spawn((
        Mesh3d(bart.sphere.clone()),
        MeshMaterial3d(bart.fire[0].clone()),
        Transform::from_translation(center),
        Fireball { vel: Vec3::Y * 0.6, age: 0.0, life: 0.2, size: (1.4, 3.6), level: 0 },
        NotShadowCaster,
    ));
    for i in 0..10 {
        let s = now + i as f32 * 1.37;
        let a = jitter(s) * TAU;
        let d = Vec3::new(a.cos() * 1.2, 1.0 + jitter(s + 0.5), a.sin() * 0.8);
        let at = center + Vec3::X * ((i as f32 / 9.0) - 0.5) * 3.0 + d * 0.2;
        commands.spawn((
            Mesh3d(bart.sphere.clone()),
            MeshMaterial3d(bart.fire[0].clone()),
            Transform::from_translation(at).with_scale(Vec3::splat(0.5)),
            Fireball { vel: d * 2.4, age: 0.0, life: 0.55 + jitter(s + 1.1) * 0.4, size: (0.5, 1.6 + jitter(s + 2.0) * 0.8), level: 0 },
            NotShadowCaster,
        ));
    }
    spawn_sparks(commands, art, center + Vec3::Y * 0.3, Vec3::Y, 30, 10.0, now);
    for i in 0..12 {
        let s = now + 7.0 + i as f32 * 1.9;
        let a = jitter(s) * TAU;
        let vel = Vec3::new(a.cos() * 1.4, 1.4 + jitter(s + 0.7) * 1.6, a.sin() * 1.0);
        spawn_puff(commands, art, center + Vec3::Y * 0.4 + vel * 0.2, vel, 2.4 + jitter(s + 1.3), (0.8, 3.4), false, 0.75, s);
    }
    for i in 0..8 {
        let ang = i as f32 * TAU / 8.0;
        let d = Vec3::new(ang.cos(), 0.0, ang.sin());
        spawn_puff(commands, art, CAR_POS + d * 1.6 + Vec3::Y * 0.15, d * 3.5 + Vec3::Y * 0.3, 1.3, (0.5, 1.9), true, 0.6, now + 20.0 + i as f32);
    }
    commands.spawn((Mesh3d(bart.scorch.clone()), MeshMaterial3d(bart.scorch_m.clone()), Transform::from_translation(CAR_POS + Vec3::Y * 0.014).with_scale(Vec3::new(1.75, 1.0, 1.15)), NotShadowCaster));
    // enkaz: boya yanar, cam kırılır, farlar söner, lastikler iner, kalan parçalar uçar
    for k in 0..car.paint.len() {
        let e = car.paint[k];
        commands.entity(e).insert(MeshMaterial3d(car.burnt.clone()));
    }
    for i in 0..car.parts.len() {
        if car.parts[i].gone {
            continue;
        }
        let (kind, ent) = (car.parts[i].kind, car.parts[i].ent);
        match kind {
            PartKind::Glass => {
                car.parts[i].gone = true;
                commands.entity(ent).insert(Visibility::Hidden);
                let at = car.pos + car.parts[i].c;
                spawn_shards(commands, car, at, Vec3::Y, 4, live, now + i as f32);
            }
            PartKind::Light => {
                car.parts[i].gone = true;
                commands.entity(ent).insert(MeshMaterial3d(car.light_off.clone()));
            }
            PartKind::Tyre => {
                car.parts[i].gone = true;
                car.sag[car.parts[i].corner] = CAR_TYRE_SAG;
                let mut tf = car.parts[i].local;
                tf.translation.y -= 0.07;
                tf.scale = Vec3::new(1.0, 0.72, 1.0);
                car.parts[i].local = tf;
                commands.entity(ent).insert(tf);
            }
            PartKind::Detach => {
                let out = Vec3::new(car.parts[i].c.x, 0.0, car.parts[i].c.z).normalize_or_zero();
                detach(commands, car, i, out * 4.0 + Vec3::Y * 3.0, now);
            }
            _ => {}
        }
    }
    apply_root(commands, car);
}

/// Oyuncu isabetleri (CarHit) ve düşman kurşunları. shoot'tan hemen sonra çalışır.
#[allow(clippy::too_many_arguments)]
pub(crate) fn car_damage(
    mut commands: Commands,
    mut hits: EventReader<CarHit>,
    car: Option<ResMut<Car>>,
    mut actors: Query<(&mut Actor, &Transform)>,
    mut game: ResMut<Game>,
    mut bot: ResMut<Bot>,
    art: Option<Res<Art>>,
    bart: Option<Res<BarrelArt>>,
    sfx: Option<Res<Sfx>>,
    cam: Query<&GlobalTransform, With<Camera3d>>,
    shards: Query<(), With<CarShard>>,
    time: Res<Time>,
) {
    let (Some(car), Some(art), Some(bart), Some(sfx)) = (car, art, bart, sfx) else {
        hits.clear();
        return;
    };
    let car = car.into_inner();
    let now = time.elapsed_secs();
    let mut live = shards.iter().count();
    let (cam_pos, right) = cam.single().map(|c| (c.translation(), *c.right())).unwrap_or((Vec3::ZERO, Vec3::X));
    for hit in hits.read() {
        match car.stage {
            CarStage::Wreck => {
                // enkaz: yalnız kıvılcım
                spawn_sparks(&mut commands, &art, hit.point - hit.dir * 0.04, -hit.dir, 5, 3.0, now);
                play(&mut commands, &sfx.ricochet, 0.45, 0.8);
                game.hits += 1;
            }
            CarStage::Fire => explode(&mut commands, car, &mut actors, hit.cursor, &mut game, &mut bot, &art, &bart, &sfx, right, now, &mut live),
            _ => damage_part(&mut commands, car, hit.part, hit.point, hit.dir, Some(hit.cursor), &mut game, &mut bot, &art, &sfx, now, &mut live),
        }
    }
    // düşman kurşunu: ateş eden düşmanla kamera arasındaki sağlam cam kırılır (yalnız cam; patlatmaz)
    if game.stop != CAR_STOP || car.stage == CarStage::Wreck {
        return;
    }
    let mut chip: [Option<(usize, Vec3, Vec3)>; 2] = [None; 2];
    let mut n = 0;
    for (a, tf) in actors.iter() {
        if n >= chip.len() || a.kind != Kind::Enemy || a.state != State::Firing || a.t != 0.0 {
            continue;
        }
        let o = tf.translation + Vec3::Y * 1.3;
        let v = cam_pos - o;
        let len = v.length();
        let d = v / len.max(1e-3);
        if let Some((t, i)) = car.ray(o, d) {
            if t < len && car.parts[i].kind == PartKind::Glass {
                chip[n] = Some((i, o + d * t, d));
                n += 1;
            }
        }
    }
    for (i, p, d) in chip.into_iter().flatten() {
        if !car.parts[i].gone {
            damage_part(&mut commands, car, i, p, d, None, &mut game, &mut bot, &art, &sfx, now, &mut live);
        }
    }
}

/// Duman / yangın / enkaz dumanı, kapıdan inen düşman için kapı, yere inen parçaların dondurulması.
#[allow(clippy::too_many_arguments)]
pub(crate) fn car_tick(
    mut commands: Commands,
    car: Option<ResMut<Car>>,
    game: Res<Game>,
    art: Option<Res<Art>>,
    bart: Option<Res<BarrelArt>>,
    sfx: Option<Res<Sfx>>,
    actors: Query<&Actor>,
    pieces: Query<(Entity, &Flying), With<CarPiece>>,
    time: Res<Time>,
) {
    let (Some(mut car), Some(art), Some(bart), Some(sfx)) = (car, art, bart, sfx) else { return };
    // yere inmiş parça donar: Flying kaldırılır (kare başına iş kalmaz)
    for (e, f) in &pieces {
        if f.vel == Vec3::ZERO && f.spin == Vec3::ZERO {
            commands.entity(e).remove::<Flying>();
        }
    }
    if game.stop != CAR_STOP {
        return;
    }
    let car = &mut *car;
    let dt = time.delta_secs().min(0.05);
    let now = time.elapsed_secs();
    // arabanın içinden inen düşman: yakın arka kapı açılır (menteşe ön kenarda)
    if let Some(i) = car.find("kapi_arka_yakin") {
        let leaving = actors.iter().any(|a| a.kind == Kind::Enemy && a.state == State::Enter && a.exit == Exit::WalkR && Vec2::new(a.cover.x - CAR_POS.x, a.cover.z - CAR_POS.z).length() < 1.2);
        if leaving && !car.parts[i].gone && !car.parts[i].open {
            let p = &mut car.parts[i];
            p.open = true;
            let hinge = Vec3::new(0.09, 0.69, 0.88);
            let rot = Quat::from_rotation_y(-1.1);
            p.local = Transform::from_translation(hinge + rot * Vec3::new(0.43, 0.0, 0.0)).with_rotation(rot * Quat::from_rotation_x(-FRAC_PI_2));
            commands.entity(p.ent).insert(p.local);
            play(&mut commands, &sfx.reload_open, 0.7, 0.55);
        }
    }
    if car.stage == CarStage::Intact {
        return;
    }
    car.fx_t += dt;
    let period = match car.stage {
        CarStage::Smoke => 0.14,
        CarStage::Fire => 0.06,
        _ => 0.2,
    };
    if car.fx_t < period {
        return;
    }
    car.fx_t = 0.0;
    let s = now * 7.3;
    let side = Vec3::new((jitter(s) - 0.5) * 0.6, 0.0, (jitter(s + 0.3) - 0.5) * 1.0);
    let engine = car.pos + Vec3::new(-1.45, 1.0, 0.0) + side;
    match car.stage {
        CarStage::Smoke => spawn_puff(&mut commands, &art, engine, Vec3::new(0.2, 1.2 + jitter(s + 0.6) * 0.6, 0.0), 1.8, (0.25, 1.3), false, 0.45, s),
        CarStage::Fire => {
            commands.spawn((
                Mesh3d(bart.sphere.clone()),
                MeshMaterial3d(bart.fire[1].clone()),
                Transform::from_translation(engine).with_scale(Vec3::splat(0.2)),
                Fireball { vel: Vec3::new(0.0, 1.6 + jitter(s + 0.9), 0.0), age: 0.0, life: 0.45 + jitter(s + 1.2) * 0.25, size: (0.18, 0.55), level: 1 },
                NotShadowCaster,
            ));
            if jitter(s + 2.0) < 0.4 {
                spawn_puff(&mut commands, &art, engine + Vec3::Y * 0.3, Vec3::new(0.2, 1.6, 0.0), 2.0, (0.3, 1.6), false, 0.6, s + 3.0);
            }
        }
        _ => {
            let at = car.pos + Vec3::new(-0.4, 0.9, 0.0) + side * 2.0;
            spawn_puff(&mut commands, &art, at, Vec3::new(0.3, 1.4 + jitter(s + 0.6), 0.0), 2.6, (0.4, 2.2), false, 0.65, s);
            if jitter(s + 4.0) < 0.5 {
                commands.spawn((
                    Mesh3d(bart.sphere.clone()),
                    MeshMaterial3d(bart.fire[1].clone()),
                    Transform::from_translation(at).with_scale(Vec3::splat(0.2)),
                    Fireball { vel: Vec3::Y * 1.4, age: 0.0, life: 0.4, size: (0.15, 0.45), level: 1 },
                    NotShadowCaster,
                ));
            }
        }
    }
}

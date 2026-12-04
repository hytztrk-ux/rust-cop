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
    /// sağlam duruş (ezilme duruşları bundan türetilir) ve ilk hp
    pub(crate) rest: Transform,
    pub(crate) max: i32,
    /// görünen kutunun yarı boyutu ve mesh içindeki merkezi (sıfırsa isabet kutusu sabit)
    pub(crate) half: Vec3,
    pub(crate) mc: Vec3,
    /// kabin alt varlığının çocuğu (local kabine göre)
    pub(crate) in_cabin: bool,
}

#[derive(Resource)]
pub(crate) struct Car {
    pub(crate) root: Entity,
    /// kök konumu (lastik inince alçalır)
    pub(crate) pos: Vec3,
    pub(crate) parts: Vec<CarPart>,
    /// boyalı parçalar (ilki gövde); kademeli isleşir, patlamada hepsi yanık olur
    pub(crate) paint: Vec<Entity>,
    /// boyalı parça başına ezik payı (0-2) ve uygulanmış boya kademesi
    pdent: Vec<u8>,
    plv: Vec<u8>,
    /// patlamada yanık malzemeye geçen boyasız parçalar (krom, iç, koltuk)
    burn: Vec<Entity>,
    /// kabin alt varlığı (cam, direk, tavan, iç) ve şimdiki dönüşümü
    cabin: Entity,
    cabin_tf: Transform,
    /// vurulan parçanın kısa titremesi (parça, süre, yön) ve gövde vuruşunda bütün arabanın sarsılması
    wob: Vec<(usize, f32, Vec3)>,
    kick: f32,
    kick_dir: Vec3,
    paint_m: [Handle<StandardMaterial>; 4],
    pub(crate) dmg: u32,
    pub(crate) stage: CarStage,
    pub(crate) sag: [f32; 4],
    pub(crate) fx_t: f32,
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
    CarPart { name, label, kind, c, h, hp, ent, local, gone: false, open: false, dented: false, corner: 0, rest: local, max: hp, half: Vec3::ZERO, mc: Vec3::ZERO, in_cabin: false }
}

/// Boya kademeleri (renk, metalik, pürüzlülük, vernik): 0 parlak yeni, 1 matlaşmış, 2 isli, 3 kurum. Patlamada `burnt`.
const PAINT_LV: [((f32, f32, f32), f32, f32, f32); 4] = [
    ((0.05, 0.2, 0.78), 0.3, 0.2, 1.0),
    ((0.05, 0.17, 0.6), 0.2, 0.38, 0.5),
    ((0.06, 0.12, 0.36), 0.1, 0.62, 0.15),
    ((0.045, 0.05, 0.075), 0.0, 0.88, 0.0),
];

fn tri(pos: &mut Vec<[f32; 3]>, nor: &mut Vec<[f32; 3]>, a: Vec3, b: Vec3, c: Vec3, n: Vec3) {
    pos.extend([a.to_array(), b.to_array(), c.to_array()]);
    nor.extend([n.to_array(); 3]);
}

/// Dışbükey profil (XY, saat yönünün tersine) Z boyunca ±hw kalınlıkta düz gölgeli prizma.
fn prism(profile: &[Vec2], hw: f32) -> Mesh {
    let (mut pos, mut nor) = (Vec::new(), Vec::new());
    let p = |v: Vec2, z: f32| Vec3::new(v.x, v.y, z);
    let n = profile.len();
    for i in 1..n - 1 {
        tri(&mut pos, &mut nor, p(profile[0], hw), p(profile[i], hw), p(profile[i + 1], hw), Vec3::Z);
        tri(&mut pos, &mut nor, p(profile[0], -hw), p(profile[i + 1], -hw), p(profile[i], -hw), Vec3::NEG_Z);
    }
    for i in 0..n {
        let (a, b) = (profile[i], profile[(i + 1) % n]);
        let d = b - a;
        let out = Vec3::new(d.y, -d.x, 0.0).normalize_or_zero();
        tri(&mut pos, &mut nor, p(a, -hw), p(b, -hw), p(b, hw), out);
        tri(&mut pos, &mut nor, p(a, -hw), p(b, hw), p(a, hw), out);
    }
    let uv = vec![[0.0f32, 0.0]; pos.len()];
    Mesh::new(bevy::render::mesh::PrimitiveTopology::TriangleList, bevy::render::render_asset::RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
}

/// Dönmüş / ölçeklenmiş kutunun eksen hizalı sınırı (merkez, yarı boyut).
fn aabb(tf: &Transform, mc: Vec3, half: Vec3) -> (Vec3, Vec3) {
    let m = Mat3::from_quat(tf.rotation) * Mat3::from_diagonal(tf.scale);
    let h = m.x_axis.abs() * half.x + m.y_axis.abs() * half.y + m.z_axis.abs() * half.z;
    (tf.transform_point(mc), h)
}

/// Parçanın isabet kutusunu görünen duruşuna göre yeniden hesaplar (kabin parçaları kabin dönüşümüyle).
fn refit(car: &mut Car, i: usize) {
    let p = &car.parts[i];
    if p.half == Vec3::ZERO {
        return;
    }
    let tf = if p.in_cabin { car.cabin_tf.mul_transform(p.local) } else { p.local };
    let (c, h) = aabb(&tf, p.mc, p.half);
    let p = &mut car.parts[i];
    p.c = c;
    p.h = h + Vec3::splat(0.012);
}

fn about(rest: Transform, pivot: Vec3, q: Quat) -> Transform {
    Transform { translation: pivot + q * (rest.translation - pivot), rotation: q * rest.rotation, scale: rest.scale }
}

/// Ezilen parçanın aldığı vuruş sayısına göre duruşu: kaput / bagaj menteşeden kalkar ve bükülür, kapı içeri
/// göçer sonra sarkar, tampon bir ucundan düşer, tavan çöker.
fn pose(p: &CarPart) -> Transform {
    let r = p.rest;
    let k = (p.max - p.hp).max(0);
    let side = if r.translation.z > 0.0 { 1.0 } else { -1.0 };
    let rz = Quat::from_rotation_z;
    if k == 0 {
        return r;
    }
    if p.name == "kaput" {
        let hinge = r.translation + r.rotation * Vec3::X * 0.575;
        return if k == 1 { about(r, hinge, rz(-0.07)).with_scale(Vec3::new(0.98, 1.0, 0.96)) } else { about(r, hinge, rz(-0.36)).with_scale(Vec3::new(0.95, 1.0, 0.92)) };
    }
    if p.name == "bagaj" {
        let hinge = r.translation - r.rotation * Vec3::X * 0.45;
        return if k == 1 { about(r, hinge, rz(0.08)).with_scale(Vec3::new(0.98, 1.0, 0.96)) } else { about(r, hinge, rz(0.42)).with_scale(Vec3::new(0.95, 1.0, 0.93)) };
    }
    if p.name.starts_with("kapi") {
        let hinge = r.translation - Vec3::X * 0.44;
        if k == 1 {
            let mut t = about(r, hinge, rz(-0.035));
            t.translation.z -= side * 0.018;
            return t;
        }
        return about(r, hinge, Quat::from_rotation_y(-side * 0.26) * rz(-0.14));
    }
    if p.name.starts_with("tampon") {
        return about(r, r.translation - Vec3::Z * 0.93, Quat::from_rotation_x(0.14) * rz(0.06 * r.translation.x.signum()));
    }
    if p.name == "tavan" {
        let k = k.min(4) as f32;
        let mut t = r;
        t.translation.y -= 0.028 * k;
        t.rotation = rz(0.025 * k) * Quat::from_rotation_x(0.02 * k) * r.rotation;
        t.scale = Vec3::new(1.0, 1.0, 1.0 - 0.02 * k);
        return t;
    }
    r
}

/// Kabinin (camlar, direkler, tavan, iç) hasar kademesine göre çöküşü.
fn cabin_pose(stage: CarStage) -> Transform {
    let (s, roll, pitch) = match stage {
        CarStage::Intact => (1.0, 0.0, 0.0),
        CarStage::Smoke => (0.95, 0.015, 0.0),
        CarStage::Fire => (0.88, 0.03, -0.03),
        CarStage::Wreck => (0.6, 0.06, -0.06),
    };
    Transform::from_xyz(0.0, 0.93, 0.0).with_rotation(Quat::from_rotation_z(pitch) * Quat::from_rotation_x(roll)).with_scale(Vec3::new(1.0, s, 1.0))
}

fn set_cabin(commands: &mut Commands, car: &mut Car) {
    let tf = cabin_pose(car.stage);
    if tf == car.cabin_tf {
        return;
    }
    car.cabin_tf = tf;
    commands.entity(car.cabin).insert(tf);
    for i in 0..car.parts.len() {
        if car.parts[i].in_cabin {
            refit(car, i);
        }
    }
}

/// Boya kademesi: genel hasar (duman matlaşır, yangın isli) + parçanın kendi ezikliği (en çok kurum).
fn recolor(commands: &mut Commands, car: &mut Car) {
    let g: u8 = match car.stage {
        CarStage::Fire => 2,
        CarStage::Smoke => 1,
        _ => 0,
    };
    for k in 0..car.paint.len() {
        let lv = (g + car.pdent[k]).min(3);
        if lv != car.plv[k] && car.stage != CarStage::Wreck {
            car.plv[k] = lv;
            commands.entity(car.paint[k]).insert(MeshMaterial3d(car.paint_m[lv as usize].clone()));
        }
    }
}

fn bump_paint(car: &mut Car, ent: Entity) {
    if let Some(k) = car.paint.iter().position(|&e| e == ent) {
        // gövde (ilk boyalı parça) en çok bir kademe koyulaşır: bütün araba birden kararmasın
        car.pdent[k] = (car.pdent[k] + 1).min(if k == 0 { 1 } else { 2 });
    }
}

fn wobble(car: &mut Car, i: usize, dir: Vec3) {
    car.wob.retain(|w| w.0 != i);
    car.wob.push((i, 0.0, dir));
}

/// Low-poly sedan: prizma gövde (kaput / kabin / bagaj hattı), çamurluk boşlukları, jantlı lastikler, koyu camlar,
/// far / stop, ızgara, tampon, ayna, plaka, kapı aralıkları ve kolları. Kopabilen parçalar yatık modellenir ve
/// takılı dururken döndürülür: yere düşünce Debris onları yatırır (yalnız Y dönüşü kalır). Kabin (cam, direk,
/// tavan, iç) ayrı bir alt varlıktır: hasarla basılarak çöker.
pub(crate) fn setup_car(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let paint_m = PAINT_LV.map(|(c, m, r, cc)| {
        materials.add(StandardMaterial { base_color: Color::srgb(c.0, c.1, c.2), metallic: m, perceptual_roughness: r, clearcoat: cc, clearcoat_perceptual_roughness: 0.08, reflectance: 0.6, ..default() })
    });
    let paint = paint_m[0].clone();
    let burnt = materials.add(StandardMaterial { base_color: Color::srgb(0.06, 0.05, 0.045), perceptual_roughness: 1.0, ..default() });
    let glass = materials.add(StandardMaterial { base_color: Color::srgba(0.04, 0.07, 0.1, 0.84), alpha_mode: AlphaMode::Blend, perceptual_roughness: 0.04, reflectance: 1.0, ..default() });
    let shard_m = materials.add(StandardMaterial { base_color: Color::srgb(0.72, 0.86, 0.92), emissive: LinearRgba::rgb(0.15, 0.2, 0.22), perceptual_roughness: 0.1, ..default() });
    let chrome = materials.add(StandardMaterial { base_color: Color::srgb(0.82, 0.83, 0.86), metallic: 0.6, perceptual_roughness: 0.2, reflectance: 0.9, ..default() });
    let black = materials.add(StandardMaterial { base_color: Color::srgb(0.03, 0.03, 0.035), perceptual_roughness: 0.55, ..default() });
    let interior = flat(&mut materials, Color::srgb(0.05, 0.045, 0.045));
    let seat = flat(&mut materials, Color::srgb(0.2, 0.17, 0.15));
    let tyre_m = flat(&mut materials, Color::srgb(0.045, 0.045, 0.05));
    let head_m = materials.add(StandardMaterial { base_color: Color::srgb(1.0, 0.98, 0.9), emissive: LinearRgba::rgb(2.4, 2.3, 1.9), ..default() });
    let tail_m = materials.add(StandardMaterial { base_color: Color::srgb(0.85, 0.04, 0.03), emissive: LinearRgba::rgb(1.5, 0.04, 0.02), ..default() });
    let amber = materials.add(StandardMaterial { base_color: Color::srgb(1.0, 0.55, 0.1), emissive: LinearRgba::rgb(0.6, 0.25, 0.02), ..default() });
    let light_off = flat(&mut materials, Color::srgb(0.1, 0.1, 0.1));
    let plate_m = flat(&mut materials, Color::srgb(0.93, 0.93, 0.88));

    let v2 = Vec2::new;
    let rot_x = |m: Mesh| m.rotated_by(Quat::from_rotation_x(FRAC_PI_2));
    let hull = meshes.add(prism(&[v2(-2.12, 0.28), v2(2.1, 0.28), v2(2.2, 0.4), v2(2.2, 0.74), v2(2.1, 0.9), v2(1.2, 0.93), v2(-0.95, 0.93), v2(-2.08, 0.86), v2(-2.22, 0.72), v2(-2.22, 0.42)], 0.9));
    let win_f = meshes.add(prism(&[v2(-0.88, 0.04), v2(0.06, 0.04), v2(0.06, 0.42), v2(-0.33, 0.42)], 0.012));
    let win_r = meshes.add(prism(&[v2(0.14, 0.04), v2(1.12, 0.04), v2(0.76, 0.42), v2(0.14, 0.42)], 0.012));
    let tyre_mesh = meshes.add(rot_x(Cylinder::new(0.33, 0.22).mesh().resolution(18).build()));
    // jant ve kollar lastik yüzünden (±0.11) az dışarı taşar ki görünsün
    let rim_mesh = meshes.add(rot_x(Cylinder::new(0.21, 0.228).mesh().resolution(14).build()));
    let hub_mesh = meshes.add(rot_x(Cylinder::new(0.075, 0.24).mesh().resolution(10).build()));
    let arch_mesh = meshes.add(rot_x(Cylinder::new(0.39, 1.812).mesh().resolution(18).build()));
    let pipe_mesh = meshes.add(Cylinder::new(0.035, 0.2).mesh().resolution(8).build().rotated_by(Quat::from_rotation_z(FRAC_PI_2)));
    let wheel_mesh = meshes.add(Cylinder::new(0.15, 0.03).mesh().resolution(12).build());
    let spoke = meshes.add(Cuboid::new(0.04, 0.17, 0.234));
    let shard = meshes.add(Cuboid::new(0.07, 0.012, 0.05));
    let mut cub = |x: f32, y: f32, z: f32| meshes.add(Cuboid::new(x, y, z));
    let t = Transform::from_xyz;
    let v = Vec3::new;
    let rz = Quat::from_rotation_z;
    let door_rot = Quat::from_rotation_x(-FRAC_PI_2);

    let root = commands.spawn((Transform::from_translation(CAR_POS), Visibility::default())).id();
    let cabin_tf = cabin_pose(CarStage::Intact);
    let cabin = commands.spawn((cabin_tf, Visibility::default())).id();
    commands.entity(root).add_child(cabin);
    let mut parts: Vec<CarPart> = Vec::new();
    let mut pe: Vec<Entity> = Vec::new();
    let mut burn: Vec<Entity> = Vec::new();
    // gövde: tek prizma (kaput eğimi, kabin tabanı, bagaj), çamurluk boşlukları, marşpiyel, bel çıtası
    pe.push(piece(&mut commands, root, hull, &paint, Transform::IDENTITY));
    parts.push(part("govde", "", PartKind::Body, CAR_BODY_C, CAR_BODY_H, 999, pe[0], Transform::IDENTITY));
    for x in [-1.35f32, 1.35] {
        piece(&mut commands, root, arch_mesh.clone(), &black, t(x, 0.33, 0.0));
    }
    burn.push(piece(&mut commands, root, cub(1.8, 0.08, 1.83), &black, t(0.05, 0.32, 0.0)));
    burn.push(piece(&mut commands, root, cub(2.17, 0.025, 1.816), &chrome, t(0.125, 0.915, 0.0)));
    for z in [-0.902f32, 0.902] {
        // kapı aralığı / kapı kopunca görünen boşluk
        piece(&mut commands, root, cub(1.84, 0.52, 0.004), &interior, t(0.05, 0.67, z));
    }
    piece(&mut commands, root, cub(1.1, 0.01, 1.6), &black, t(-1.5, 0.905, 0.0).with_rotation(rz(0.062))); // motor bölmesi
    piece(&mut commands, root, cub(0.85, 0.01, 1.6), &black, t(1.65, 0.93, 0.0).with_rotation(rz(-0.033))); // bagaj içi
    piece(&mut commands, root, cub(0.03, 0.15, 0.72), &black, t(-2.228, 0.6, 0.0)); // ızgara
    for y in [0.56f32, 0.64] {
        burn.push(piece(&mut commands, root, cub(0.035, 0.018, 0.72), &chrome, t(-2.232, y, 0.0)));
    }
    for z in [-0.6f32, 0.6] {
        burn.push(piece(&mut commands, root, cub(0.02, 0.15, 0.4), &chrome, t(-2.218, 0.66, z)));
        piece(&mut commands, root, cub(0.02, 0.15, 0.44), &black, t(2.198, 0.66, z));
        piece(&mut commands, root, cub(0.02, 0.04, 0.1), &amber, t(-2.224, 0.66, z * 1.42));
    }
    burn.push(piece(&mut commands, root, pipe_mesh, &chrome, t(2.22, 0.27, -0.55)));
    // kabin (yerel y=0 bel hattı): ön / arka cam eğik, yan camlar yamuk prizma, tavan, direkler, iç
    let glass_part = |name: &'static str, e: Entity, tf: Transform, mc: Vec3, half: Vec3| {
        let mut p = part(name, "CAM!", PartKind::Glass, Vec3::ZERO, Vec3::ZERO, 1, e, tf);
        p.in_cabin = true;
        p.mc = mc;
        p.half = half;
        p
    };
    let tf = t(-0.615, 0.235, 0.0).with_rotation(rz(0.612));
    let e = piece(&mut commands, cabin, cub(0.818, 0.02, 1.44), &glass, tf);
    parts.push(glass_part("on_cam", e, tf, Vec3::ZERO, v(0.409, 0.01, 0.72)));
    let tf = t(0.96, 0.235, 0.0).with_rotation(rz(-0.775));
    let e = piece(&mut commands, cabin, cub(0.672, 0.02, 1.44), &glass, tf);
    parts.push(glass_part("arka_cam", e, tf, Vec3::ZERO, v(0.336, 0.01, 0.72)));
    for (name, front, z) in [("cam_on_yakin", true, 0.735f32), ("cam_arka_yakin", false, 0.735), ("cam_on_uzak", true, -0.735), ("cam_arka_uzak", false, -0.735)] {
        let tf = t(0.0, 0.0, z);
        let (mesh, mc, hx) = if front { (win_f.clone(), v(-0.41, 0.23, 0.0), 0.47) } else { (win_r.clone(), v(0.63, 0.23, 0.0), 0.49) };
        let e = piece(&mut commands, cabin, mesh, &glass, tf);
        parts.push(glass_part(name, e, tf, mc, v(hx, 0.19, 0.012)));
    }
    let tf = t(0.22, 0.49, 0.0);
    let e = piece(&mut commands, cabin, cub(1.06, 0.06, 1.46), &paint, tf);
    pe.push(e);
    let mut roof = part("tavan", "", PartKind::Panel, Vec3::ZERO, Vec3::ZERO, 999, e, tf);
    roof.in_cabin = true;
    roof.half = v(0.53, 0.03, 0.73);
    parts.push(roof);
    for z in [-0.725f32, 0.725] {
        pe.push(piece(&mut commands, cabin, cub(0.83, 0.05, 0.05), &paint, t(-0.615, 0.235, z).with_rotation(rz(0.612))));
        pe.push(piece(&mut commands, cabin, cub(0.69, 0.06, 0.06), &paint, t(0.96, 0.235, z).with_rotation(rz(-0.775))));
        pe.push(piece(&mut commands, cabin, cub(1.02, 0.05, 0.05), &paint, t(0.22, 0.445, z)));
        burn.push(piece(&mut commands, cabin, cub(0.08, 0.44, 0.05), &black, t(0.1, 0.23, z)));
        burn.push(piece(&mut commands, cabin, cub(2.06, 0.04, 0.04), &black, t(0.13, 0.02, z)));
        burn.push(piece(&mut commands, cabin, cub(0.12, 0.36, 0.42), &seat, t(0.0, 0.15, z * 0.52).with_rotation(rz(0.12))));
        burn.push(piece(&mut commands, cabin, cub(0.08, 0.12, 0.22), &seat, t(0.03, 0.39, z * 0.52)));
    }
    burn.push(piece(&mut commands, cabin, cub(0.12, 0.34, 1.2), &seat, t(0.74, 0.15, 0.0).with_rotation(rz(-0.1))));
    burn.push(piece(&mut commands, cabin, cub(0.34, 0.12, 1.42), &black, t(-0.75, 0.07, 0.0)));
    burn.push(piece(&mut commands, cabin, wheel_mesh, &black, t(-0.5, 0.17, 0.38).with_rotation(rz(1.2))));
    // kaput ve bagaj kapağı (gövde eğimine yatık)
    let panel = |commands: &mut Commands, parts: &mut Vec<CarPart>, name: &'static str, label: &'static str, mesh: Handle<Mesh>, tf: Transform, half: Vec3, hp: i32, mat: &Handle<StandardMaterial>| {
        let e = piece(commands, root, mesh, mat, tf);
        let mut p = part(name, label, PartKind::Detach, Vec3::ZERO, Vec3::ZERO, hp, e, tf);
        p.half = half;
        parts.push(p);
        e
    };
    pe.push(panel(&mut commands, &mut parts, "kaput", "KAPUT!", cub(1.15, 0.05, 1.74), t(-1.515, 0.925, 0.0).with_rotation(rz(0.062)), v(0.575, 0.025, 0.87), 3, &paint));
    pe.push(panel(&mut commands, &mut parts, "bagaj", "BAGAJ!", cub(0.9, 0.05, 1.74), t(1.65, 0.945, 0.0).with_rotation(rz(-0.033)), v(0.45, 0.025, 0.87), 3, &paint));
    // kapılar: yatık levha, X ekseninde -90 derece döndürülüp dikilir (yerel y -> dünya -z, z -> dünya y)
    for (name, x, z) in [("kapi_on_yakin", -0.4f32, 0.915f32), ("kapi_arka_yakin", 0.51, 0.915), ("kapi_on_uzak", -0.4, -0.915), ("kapi_arka_uzak", 0.51, -0.915)] {
        let e = panel(&mut commands, &mut parts, name, "KAPI!", cub(0.88, 0.04, 0.5), t(x, 0.67, z).with_rotation(door_rot), v(0.44, 0.02, 0.25), 3, &paint);
        pe.push(e);
        let hy = if z > 0.0 { -0.03 } else { 0.03 };
        let handle = commands.spawn((Mesh3d(cub(0.14, 0.025, 0.03)), MeshMaterial3d(chrome.clone()), t(0.28, hy, 0.13))).id();
        commands.entity(e).add_child(handle);
    }
    // tamponlar (Z'de 90 derece: yerel x -> dünya y, y -> dünya -x) + alt siyah dudak + plaka
    for (name, x, s) in [("tampon_on", -2.25f32, -1.0f32), ("tampon_arka", 2.24, 1.0)] {
        let e = panel(&mut commands, &mut parts, name, "TAMPON!", cub(0.18, 0.12, 1.86), t(x, 0.38, 0.0).with_rotation(rz(FRAC_PI_2)), v(0.09, 0.06, 0.93), 2, &paint);
        pe.push(e);
        let lip = commands.spawn((Mesh3d(cub(0.04, 0.125, 1.8)), MeshMaterial3d(black.clone()), t(-0.08, 0.0, 0.0))).id();
        let plate = commands.spawn((Mesh3d(cub(0.11, 0.01, 0.46)), MeshMaterial3d(plate_m.clone()), t(0.01, -s * 0.062, 0.0))).id();
        commands.entity(e).add_children(&[lip, plate]);
    }
    // aynalar: boyalı kapak, siyah ayak, cam yüz (arkaya bakar)
    for (name, z) in [("ayna_yakin", 0.97f32), ("ayna_uzak", -0.97)] {
        let e = panel(&mut commands, &mut parts, name, "AYNA!", cub(0.12, 0.09, 0.14), t(-0.82, 1.0, z), v(0.06, 0.045, 0.07), 1, &paint);
        pe.push(e);
        let stalk = commands.spawn((Mesh3d(cub(0.06, 0.03, 0.08)), MeshMaterial3d(black.clone()), t(0.02, -0.03, -z.signum() * 0.09))).id();
        let face = commands.spawn((Mesh3d(cub(0.01, 0.07, 0.11)), MeshMaterial3d(glass.clone()), t(0.061, 0.0, 0.0))).id();
        commands.entity(e).add_children(&[stalk, face]);
    }
    // farlar ve stoplar
    for (name, x, z, hs, mat, label) in [
        ("far_yakin", -2.225f32, 0.6f32, v(0.015, 0.055, 0.17), &head_m, "FAR!"),
        ("far_uzak", -2.225, -0.6, v(0.015, 0.055, 0.17), &head_m, "FAR!"),
        ("stop_yakin", 2.205, 0.6, v(0.015, 0.065, 0.2), &tail_m, "STOP!"),
        ("stop_uzak", 2.205, -0.6, v(0.015, 0.065, 0.2), &tail_m, "STOP!"),
    ] {
        let tf = t(x, 0.66, z);
        let e = piece(&mut commands, root, cub(hs.x * 2.0, hs.y * 2.0, hs.z * 2.0), mat, tf);
        parts.push(part(name, label, PartKind::Light, v(x, 0.66, z), hs + v(0.012, 0.0, 0.0), 1, e, tf));
    }
    // tekerlekler: lastik + krom jant, göbek, beş kol (lastik inince birlikte basılır)
    for (i, (name, x, z)) in [("lastik_on_yakin", -1.35f32, 0.8f32), ("lastik_on_uzak", -1.35, -0.8), ("lastik_arka_yakin", 1.35, 0.8), ("lastik_arka_uzak", 1.35, -0.8)].into_iter().enumerate() {
        let tf = t(x, 0.33, z);
        let e = piece(&mut commands, root, tyre_mesh.clone(), &tyre_m, tf);
        // gümüş jant çanağı, üstünde beş koyu kol arası boşluk, krom göbek
        let rim = commands.spawn((Mesh3d(rim_mesh.clone()), MeshMaterial3d(chrome.clone()), Transform::IDENTITY)).id();
        let hub = commands.spawn((Mesh3d(hub_mesh.clone()), MeshMaterial3d(chrome.clone()), Transform::IDENTITY)).id();
        commands.entity(e).add_children(&[rim, hub]);
        burn.extend([rim, hub]);
        for k in 0..5 {
            let q = rz((k as f32 + 0.5) * TAU / 5.0);
            let s = commands.spawn((Mesh3d(spoke.clone()), MeshMaterial3d(black.clone()), Transform::from_translation(q * Vec3::Y * 0.115).with_rotation(q))).id();
            commands.entity(e).add_child(s);
        }
        let mut p = part(name, "LASTİK!", PartKind::Tyre, v(x, 0.33, z), v(0.33, 0.33, 0.115), 1, e, tf);
        p.corner = i;
        parts.push(p);
    }
    let n = pe.len();
    let mut car = Car { root, pos: CAR_POS, parts, paint: pe, pdent: vec![0; n], plv: vec![0; n], burn, cabin, cabin_tf, wob: Vec::new(), kick: 0.0, kick_dir: Vec3::ZERO, paint_m, dmg: 0, stage: CarStage::Intact, sag: [0.0; 4], fx_t: 0.0, burnt, shard_m, light_off, shard };
    for i in 0..car.parts.len() {
        refit(&mut car, i);
    }
    commands.insert_resource(car);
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

/// Cam kırığı (chip = false) ya da boya / sac kırpıntısı (chip = true) saçar.
#[allow(clippy::too_many_arguments)]
fn spawn_shards(commands: &mut Commands, car: &Car, at: Vec3, dir: Vec3, n: usize, live: &mut usize, now: f32, chip: bool) {
    let n = n.min(CAR_MAX_SHARDS.saturating_sub(*live));
    *live += n;
    let mat = if chip { car.paint_m[2].clone() } else { car.shard_m.clone() };
    for i in 0..n {
        let s = now * 3.1 + i as f32 * 1.73;
        let a = jitter(s) * TAU;
        let vel = Vec3::new(a.cos() * 1.6, 1.5 + jitter(s + 0.4) * 2.5, a.sin() * 1.6) + dir * (1.0 + jitter(s + 0.9) * 1.5);
        let off = (Vec3::new(jitter(s + 0.2), jitter(s + 0.3), jitter(s + 0.6)) - Vec3::splat(0.5)) * 0.3;
        commands.spawn((
            Mesh3d(car.shard.clone()),
            MeshMaterial3d(mat.clone()),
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
            spawn_shards(commands, car, point, dir, 14, live, now, false);
            play(commands, &sfx.hit, 0.7, 1.7 + jitter(now) * 0.3);
            play(commands, &sfx.ricochet, 0.5, 1.5);
            pts = CAR_GLASS_PTS;
            log_car(bot, "glass", name, by, car.dmg);
        }
        PartKind::Light => {
            car.parts[i].gone = true;
            // lamba kırılır: söner, yuvasında ezik kalır, camı saçılır
            let mut tf = car.parts[i].local;
            tf.scale = Vec3::new(0.6, 0.7, 0.75);
            tf.translation.x -= dir.x.signum() * 0.004;
            commands.entity(ent).insert((MeshMaterial3d(car.light_off.clone()), tf));
            spawn_shards(commands, car, point, dir, 7, live, now, false);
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
                // ezilir: kaput / bagaj kalkar, kapı göçer sonra sarkar, tampon bir ucundan düşer
                let tf = pose(&car.parts[i]);
                car.parts[i].local = tf;
                commands.entity(ent).insert(tf);
                refit(car, i);
                wobble(car, i, dir);
                bump_paint(car, ent);
                spawn_shards(commands, car, point - dir * 0.03, -dir, 3, live, now, true);
                if !car.parts[i].dented {
                    car.parts[i].dented = true;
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
            spawn_shards(commands, car, point - dir * 0.03, -dir, 3, live, now, true);
            bump_paint(car, ent);
            if kind == PartKind::Body {
                // gövdeye gelen kurşun bütün arabayı kısa süre sarsar
                car.kick = 0.25;
                car.kick_dir = dir;
            } else {
                // tavan her vuruşta biraz daha çöker
                car.parts[i].hp -= 1;
                let tf = pose(&car.parts[i]);
                car.parts[i].local = tf;
                commands.entity(ent).insert(tf);
                refit(car, i);
                wobble(car, i, dir);
            }
            if !car.parts[i].dented {
                car.parts[i].dented = true;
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
    recolor(commands, car);
    set_cabin(commands, car);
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
                spawn_shards(commands, car, at, Vec3::Y, 4, live, now + i as f32, false);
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
    // yanık gövde kalır: krom / iç kararır, lastikler erir (dört köşe çöker), kabin basılır, tavan göçer
    for k in 0..car.burn.len() {
        let e = car.burn[k];
        commands.entity(e).insert(MeshMaterial3d(car.burnt.clone()));
    }
    for i in 0..car.parts.len() {
        let p = &mut car.parts[i];
        if p.kind == PartKind::Tyre {
            p.local = p.rest.with_translation(p.rest.translation - Vec3::Y * 0.12).with_scale(Vec3::new(0.92, 0.55, 0.9));
            commands.entity(p.ent).insert((p.local, MeshMaterial3d(car.burnt.clone())));
        }
        if p.kind == PartKind::Panel {
            p.hp = p.max - 4;
            let tf = pose(p);
            p.local = tf;
            commands.entity(p.ent).insert(tf);
        }
    }
    car.sag = [CAR_TYRE_SAG + 0.07; 4];
    car.wob.clear();
    car.kick = 0.0;
    set_cabin(commands, car);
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
            let hinge = Vec3::new(0.07, 0.67, 0.915);
            let rot = Quat::from_rotation_y(-1.1);
            p.local = Transform::from_translation(hinge + rot * Vec3::new(0.44, 0.0, 0.0)).with_rotation(rot * Quat::from_rotation_x(-FRAC_PI_2));
            commands.entity(p.ent).insert(p.local);
            play(&mut commands, &sfx.reload_open, 0.7, 0.55);
        }
    }
    // vuruş geri bildirimi: vurulan parça kısa süre titrer, gövde vuruşunda bütün araba sarsılır
    let mut k = 0;
    while k < car.wob.len() {
        let (i, t, d) = car.wob[k];
        let t = t + dt;
        let p = &car.parts[i];
        if p.gone || t >= 0.3 {
            if !p.gone {
                commands.entity(p.ent).insert(p.local);
            }
            car.wob.swap_remove(k);
            continue;
        }
        let mut tf = p.local;
        tf.translation += d * 0.035 * (1.0 - t / 0.3) * (t * 70.0).sin();
        commands.entity(p.ent).insert(tf);
        car.wob[k].1 = t;
        k += 1;
    }
    if car.kick > 0.0 {
        car.kick -= dt;
        let mut tf = root_tf(car.sag);
        if car.kick > 0.0 {
            tf.translation += car.kick_dir * 0.025 * (car.kick / 0.25) * (car.kick * 80.0).sin();
        }
        commands.entity(car.root).insert(tf);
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

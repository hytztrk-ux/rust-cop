//! Rust Cop — Virtua Cop tarzı raylı nişancı (düz renkli 3D poligon sürüm).
//! Fare: nişan | Sol tık: ateş | Sağ tık / R / ekran kenarına ateş: şarjör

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

const MAX_AMMO: u32 = 6;
const START_LIVES: i32 = 5;
const RELOAD_TIME: f32 = 0.8;
/// Aynı anda en fazla kaç düşman nişan alabilir (zorluk + Virtua Cop ritmi).
const MAX_SHOOTERS: [usize; 4] = [1, 1, 2, 2];

// ================================================================ level data

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Enemy,
    Civilian,
}

/// Düşman nasıl ortaya çıkar.
#[derive(Clone, Copy, PartialEq)]
enum Exit {
    Appear,
    Left,  // konteynerin solundan kayar
    Right, // konteynerin sağından kayar
    Up,    // sandık / varil arkasından yükselir
    Top,   // konteynerin tepesinde arkadan yükselir
    Door,  // kapıdan çıkar
    WalkL, // yürüyerek gelir
    WalkR,
    RollL, // takla atarak gelir
    RollR,
}

struct Spawn {
    pos: Vec3, // ayak konumu
    kind: Kind,
    outfit: usize,
    delay: f32,
    exit: Exit,
}

/// Kameranın durduğu nokta. `via`: oraya giderken geçtiği ara nokta.
/// `ambush`: yolda giderken çıkan düşmanlar (delay = yolun yüzde kaçında çıkacağı).
struct Stop {
    via: Vec3,
    cam: Vec3,
    look: Vec3,
    spawns: &'static [Spawn],
    ambush: &'static [Spawn],
}

const fn e(x: f32, y: f32, z: f32, outfit: usize, delay: f32, exit: Exit) -> Spawn {
    Spawn { pos: Vec3::new(x, y, z), kind: Kind::Enemy, outfit, delay, exit }
}
const fn c(x: f32, z: f32, delay: f32) -> Spawn {
    Spawn { pos: Vec3::new(x, 0.0, z), kind: Kind::Civilian, outfit: 0, delay, exit: Exit::Appear }
}

const CONTAINER_TOP: f32 = 2.6;

const STOPS: &[Stop] = &[
    // 1) depo önü
    Stop {
        via: Vec3::new(0.0, 2.2, 24.0),
        cam: Vec3::new(0.0, 1.7, 14.0),
        look: Vec3::new(0.0, 1.3, 2.0),
        spawns: &[
            e(-3.0, 0.0, 2.4, 0, 0.2, Exit::Door),
            e(-6.5, 0.0, 6.0, 1, 0.6, Exit::Left),
            c(1.0, 4.5, 0.4),
            e(3.0, 0.0, 5.5, 2, 1.1, Exit::Up),
            e(5.5, 0.0, 7.0, 1, 1.6, Exit::RollR),
            e(2.2, 0.0, 2.4, 0, 2.2, Exit::Door),
        ],
        ambush: &[e(-1.8, 0.0, 9.0, 2, 0.45, Exit::Left)],
    },
    // 2) konteyner yığınları
    Stop {
        via: Vec3::new(2.5, 1.7, 9.0),
        cam: Vec3::new(4.0, 1.7, 5.0),
        look: Vec3::new(10.0, 1.4, -3.0),
        spawns: &[
            e(8.6, 0.0, 0.6, 0, 0.2, Exit::Right),
            e(11.0, CONTAINER_TOP, -4.6, 2, 0.7, Exit::Top),
            e(7.0, 0.0, -2.6, 1, 1.0, Exit::WalkL),
            c(9.8, -0.6, 0.5),
            e(12.4, 0.0, 1.8, 1, 1.6, Exit::Up),
            e(6.2, 0.0, 1.0, 0, 2.3, Exit::RollL),
        ],
        ambush: &[e(6.0, 0.0, 4.0, 1, 0.5, Exit::Right)],
    },
    // 3) konteyner koridoru
    Stop {
        via: Vec3::new(7.0, 1.7, -2.0),
        cam: Vec3::new(6.0, 1.7, -8.0),
        look: Vec3::new(6.0, 1.4, -20.0),
        spawns: &[
            e(3.6, 0.0, -16.0, 0, 0.2, Exit::Left),
            e(8.4, 0.0, -17.0, 1, 0.6, Exit::Right),
            e(6.0, CONTAINER_TOP, -23.4, 2, 1.0, Exit::Top),
            c(7.2, -13.5, 0.4),
            e(4.6, 0.0, -14.0, 1, 1.4, Exit::RollR),
            e(6.6, 0.0, -19.6, 0, 1.9, Exit::Up),
            e(9.0, 0.0, -13.0, 2, 2.6, Exit::WalkR),
        ],
        ambush: &[e(3.2, 0.0, -4.0, 0, 0.35, Exit::Left), e(9.0, 0.0, -6.0, 2, 0.7, Exit::Right)],
    },
    // 4) iskele
    Stop {
        via: Vec3::new(3.0, 1.7, -20.0),
        cam: Vec3::new(0.0, 1.7, -24.0),
        look: Vec3::new(-10.0, 1.4, -30.0),
        spawns: &[
            e(-7.6, 0.0, -28.4, 1, 0.2, Exit::Door),
            e(-4.4, 0.0, -24.6, 0, 0.6, Exit::Up),
            c(-6.0, -26.0, 0.3),
            e(-10.6, 0.0, -25.6, 2, 1.0, Exit::Left),
            e(-3.0, 0.0, -30.0, 1, 1.5, Exit::RollL),
            e(-9.0, CONTAINER_TOP, -33.2, 0, 2.0, Exit::Top),
            e(-12.0, 0.0, -30.4, 2, 2.6, Exit::WalkR),
            e(-5.0, 0.0, -29.4, 0, 3.2, Exit::Door),
        ],
        ambush: &[e(-3.0, 0.0, -20.0, 1, 0.5, Exit::Up)],
    },
];

/// Sabit sahne parçaları: (merkez, boyut, renk, kurşun durdurur mu)
fn scenery() -> Vec<(Vec3, Vec3, Color)> {
    let beige = Color::srgb(0.86, 0.78, 0.62);
    let roof = Color::srgb(0.45, 0.30, 0.25);
    let red = Color::srgb(0.75, 0.16, 0.12);
    let blue = Color::srgb(0.12, 0.32, 0.65);
    let green = Color::srgb(0.18, 0.52, 0.30);
    let orange = Color::srgb(0.90, 0.48, 0.10);
    let gray = Color::srgb(0.55, 0.57, 0.60);
    vec![
        // depo A (sol arka)
        (Vec3::new(-6.0, 4.0, -1.0), Vec3::new(18.0, 8.0, 4.0), beige),
        (Vec3::new(-6.0, 8.3, -1.0), Vec3::new(18.4, 0.6, 4.4), roof),
        // sağdaki konteyner yığınları
        (Vec3::new(14.0, 1.3, -1.0), Vec3::new(2.4, 2.6, 6.0), blue),
        (Vec3::new(14.0, 3.9, -1.0), Vec3::new(2.4, 2.6, 6.0), orange),
        (Vec3::new(11.0, 1.3, -6.5), Vec3::new(6.0, 2.6, 2.4), green), // üstünde düşman çıkar
        (Vec3::new(16.6, 1.3, -6.5), Vec3::new(2.4, 2.6, 6.0), red),
        // koridor duvarları (konteyner sıraları)
        (Vec3::new(1.6, 1.3, -18.0), Vec3::new(2.4, 2.6, 12.0), red),
        (Vec3::new(1.6, 3.9, -16.0), Vec3::new(2.4, 2.6, 6.0), blue),
        (Vec3::new(10.6, 1.3, -18.0), Vec3::new(2.4, 2.6, 12.0), green),
        (Vec3::new(10.6, 3.9, -20.0), Vec3::new(2.4, 2.6, 6.0), orange),
        (Vec3::new(6.0, 1.3, -25.2), Vec3::new(6.0, 2.6, 2.4), blue), // koridor sonu
        // iskele: depo B ve konteynerler
        (Vec3::new(-10.0, 3.5, -36.0), Vec3::new(14.0, 7.0, 3.0), Color::srgb(0.70, 0.74, 0.80)),
        (Vec3::new(-10.0, 7.2, -36.0), Vec3::new(14.4, 0.5, 3.4), roof),
        (Vec3::new(-9.0, 1.3, -34.6), Vec3::new(6.0, 2.6, 2.4), red),
        (Vec3::new(-16.0, 1.3, -28.0), Vec3::new(2.4, 2.6, 8.0), gray),
        // uzaktaki binalar
        (Vec3::new(-20.0, 6.0, 10.0), Vec3::new(6.0, 12.0, 14.0), Color::srgb(0.80, 0.82, 0.86)),
        (Vec3::new(22.0, 5.0, -20.0), Vec3::new(6.0, 10.0, 18.0), Color::srgb(0.84, 0.76, 0.70)),
    ]
}

fn stop_axes(i: usize) -> (Vec3, Vec3) {
    let s = &STOPS[i];
    let fwd = Vec3::new(s.look.x - s.cam.x, 0.0, s.look.z - s.cam.z).normalize();
    (fwd, fwd.cross(Vec3::Y).normalize())
}

/// fwd yönünü en yakın eksene yuvarla (kapı ve siper kutuları eksene hizalı).
fn axis_snap(v: Vec3) -> Vec3 {
    if v.x.abs() > v.z.abs() {
        Vec3::new(v.x.signum(), 0.0, 0.0)
    } else {
        Vec3::new(0.0, 0.0, v.z.signum())
    }
}

#[derive(Clone, Copy, PartialEq)]
enum CoverKind {
    Container,
    Crate,
    Barrels,
    DoorFrame,
}

#[derive(Clone)]
struct Placed {
    home: Vec3,
    cover: Vec3,
    kind: Kind,
    outfit: usize,
    delay: f32,
    exit: Exit,
    covers: Vec<(Vec3, Vec3, CoverKind)>,
}

fn place(stop: usize, idx: usize, sp: &Spawn, home: Vec3) -> Placed {
    let (fwd, right) = stop_axes(stop);
    let f = axis_snap(fwd);
    let r = axis_snap(right);
    let side = match sp.exit {
        Exit::Left | Exit::WalkL | Exit::RollL => -1.0,
        Exit::Right | Exit::WalkR | Exit::RollR => 1.0,
        _ => 0.0,
    };
    let dist = match sp.exit {
        Exit::Left | Exit::Right => 1.6,
        Exit::WalkL | Exit::WalkR => 3.6,
        Exit::RollL | Exit::RollR => 3.0,
        _ => 0.0,
    };
    let cover = match sp.exit {
        Exit::Up | Exit::Top => home - Vec3::Y * 1.9,
        Exit::Door => home + f * 1.7,
        Exit::Appear => home,
        _ => home + r * side * dist,
    };
    let mut covers = Vec::new();
    match sp.exit {
        Exit::Left | Exit::Right | Exit::WalkL | Exit::WalkR | Exit::RollL | Exit::RollR => {
            // konteyner ucu: yandan çıkan düşmanı saklar
            let p = cover - f * 0.4 + r * side * 0.6;
            let size = if f.x != 0.0 { Vec3::new(2.4, 2.6, 2.6) } else { Vec3::new(2.6, 2.6, 2.4) };
            covers.push((Vec3::new(p.x, 1.3, p.z), size, CoverKind::Container));
        }
        Exit::Up => {
            let p = home - fwd * 0.8;
            let kind = if idx % 2 == 0 { CoverKind::Crate } else { CoverKind::Barrels };
            covers.push((Vec3::new(p.x, 0.6, p.z), Vec3::new(1.8, 1.2, 1.0), kind));
        }
        Exit::Door => {
            // kapı çerçevesi: iki pervaz + üst kiriş + karanlık iç
            let wall = home + f * 0.7;
            let thick = Vec3::new(if f.x != 0.0 { 0.4 } else { 1.6 }, 3.4, if f.x != 0.0 { 1.6 } else { 0.4 });
            for s in [-1.0, 1.0] {
                let p = wall + r * s * 1.4;
                covers.push((Vec3::new(p.x, 1.7, p.z), thick, CoverKind::DoorFrame));
            }
            let lintel = if f.x != 0.0 { Vec3::new(0.4, 0.8, 4.4) } else { Vec3::new(4.4, 0.8, 0.4) };
            covers.push((Vec3::new(wall.x, 3.0, wall.z), lintel, CoverKind::DoorFrame));
        }
        _ => {}
    }
    Placed { home, cover, kind: sp.kind, outfit: sp.outfit, delay: sp.delay, exit: sp.exit, covers }
}

/// Kameradan bakınca düşmanın başı ve göğsü açıkta mı? Kapalıysa kameraya doğru yaklaştırılır.
const FOV_Y: f32 = 62.0;
const ASPECT: f32 = 16.0 / 9.0;

/// Nokta kameranın görüş alanında mı? (margin < 1 = kenardan içeride)
fn in_view(cam: Vec3, fwd: Vec3, p: Vec3, margin: f32) -> bool {
    let f = fwd.normalize();
    let r = f.cross(Vec3::Y).normalize();
    let u = r.cross(f);
    let v = p - cam;
    let z = v.dot(f);
    if z < 1.0 {
        return false;
    }
    let ty = (FOV_Y.to_radians() * 0.5).tan();
    (v.dot(r) / z).abs() < ty * ASPECT * margin && (v.dot(u) / z).abs() < ty * margin
}

/// Düşmanın gövdesi bir kutunun içine giriyor mu?
fn overlaps(home: Vec3, c: Vec3, half: Vec3) -> bool {
    let body_c = home + Vec3::Y * 0.9;
    let body_h = Vec3::new(0.33, 0.85, 0.33);
    let d = (body_c - c).abs();
    d.x < body_h.x + half.x && d.y < body_h.y + half.y && d.z < body_h.z + half.z
}

/// Siperler kameranın geçtiği yolun dibinde olmasın (kamera kutunun içinden / dibinden geçmesin).
fn clear_path(path: &[Vec3], stops: &mut [Vec<Placed>], ambush: &mut [Vec<Placed>]) {
    let dist = |p: Vec3, c: Vec3, h: Vec3| ((p - c).abs() - h).max(Vec3::ZERO).length();
    let near_path = |c: Vec3, h: Vec3| -> Option<Vec3> {
        // yolun dibinde olmasın; durak noktalarında ise kameranın önünü kapatmasın (en az 4.5 m)
        STOPS
            .iter()
            .map(|s| s.cam)
            .find(|p| dist(*p, c, h) < 4.5)
            .or_else(|| path.iter().copied().find(|p| dist(*p, c, h) < 1.6))
    };
    for _round in 0..16 {
        let mut changed = false;
        for which in 0..2 {
            let list: &mut [Vec<Placed>] = if which == 0 { &mut *stops } else { &mut *ambush };
            for si in 0..list.len() {
                for i in 0..list[si].len() {
                    let hit = list[si][i].covers.iter().find_map(|(c, s, _)| near_path(*c, *s * 0.5));
                    if let Some(pp) = hit {
                        let h = list[si][i].home;
                        let away = Vec3::new(h.x - pp.x, 0.0, h.z - pp.z).normalize_or_zero();
                        let away = if away == Vec3::ZERO { Vec3::X } else { away };
                        let src = if which == 0 { &STOPS[si].spawns[i] } else { &STOPS[si].ambush[i] };
                        list[si][i] = place(si, i, src, h + away * 0.8);
                        changed = true;
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }
}

fn build_level() -> (Vec<Vec<Placed>>, Vec<Vec<Placed>>) {
    let mk = |list: fn(&Stop) -> &'static [Spawn]| -> Vec<Vec<Placed>> {
        STOPS
            .iter()
            .enumerate()
            .map(|(si, st)| list(st).iter().enumerate().map(|(i, sp)| place(si, i, sp, sp.pos)).collect())
            .collect()
    };
    let mut stops = mk(|s| s.spawns);
    let ambush = mk(|s| s.ambush);
    let static_boxes = scenery();
    // kameranın geçtiği yol: siperler bu yolun dibine kurulmasın (kamera kutunun içinden geçmesin)
    let mut path: Vec<Vec3> = Vec::new();
    let mut prev = Vec3::new(0.0, 2.6, 34.0);
    for st in STOPS {
        for k in 0..=24 {
            let t = k as f32 / 24.0;
            path.push(bezier(prev, st.via, st.cam, t));
        }
        prev = st.cam;
    }
    let mut ambush = ambush;
    clear_path(&path, &mut stops, &mut ambush);
    for _round in 0..16 {
        let mut boxes: Vec<(usize, usize, Vec3, Vec3)> = Vec::new();
        for (si, st) in stops.iter().chain(ambush.iter()).enumerate() {
            for (i, p) in st.iter().enumerate() {
                for (c, s, _) in &p.covers {
                    boxes.push((si, i, *c, *s * 0.5));
                }
            }
        }
        let mut changed = false;
        for si in 0..stops.len() {
            let cam = STOPS[si].cam;
            for i in 0..stops[si].len() {
                let p = &stops[si][i];
                let home = p.home;
                let pts = [home + Vec3::Y * 1.6, home + Vec3::Y * 1.25, home + Vec3::Y * 0.9];
                let need = if matches!(p.exit, Exit::Up | Exit::Top) { 2 } else { 3 };
                let blocked = pts[..need].iter().any(|&pt| {
                    let d = pt - cam;
                    let len = d.length();
                    let dir = d / len;
                    static_boxes.iter().any(|(c, s, _)| ray_aabb(cam, dir, *c, *s * 0.5).is_some_and(|(t, _)| t < len - 0.4))
                        || boxes.iter().any(|&(bs, bi, c, h)| {
                            !(bs == si && bi == i) && ray_aabb(cam, dir, c, h).is_some_and(|(t, _)| t < len - 0.4)
                        })
                });
                let look_dir = STOPS[si].look - cam;
                // 1) ekranın dışında kalmasın: görüş merkezine doğru çek
                let visible = in_view(cam, look_dir, home + Vec3::Y * 1.2, 0.72) && in_view(cam, look_dir, home + Vec3::Y * 0.3, 0.85);
                // 2) konteyner / dolap içine gömülmesin
                let inside = static_boxes.iter().any(|(c, s, _)| overlaps(home, *c, *s * 0.5))
                    || boxes.iter().any(|&(bs, bi, c, h)| !(bs == si && bi == i) && overlaps(home, c, h));
                if p.exit != Exit::Top && (blocked || !visible || inside) {
                    let (fwd, _) = stop_axes(si);
                    let sp = &STOPS[si].spawns[i];
                    let mut new_home = home;
                    if !visible {
                        let depth = (home - cam).dot(look_dir.normalize()).max(4.0);
                        let center = cam + look_dir.normalize() * depth;
                        new_home = new_home.lerp(Vec3::new(center.x, home.y, center.z), 0.3);
                    }
                    let dist = Vec3::new(home.x - cam.x, 0.0, home.z - cam.z).length();
                    if blocked || inside {
                        if dist > 6.5 && p.exit != Exit::Door {
                            new_home -= fwd * 0.6;
                        } else {
                            // zaten yakın: kameraya daha da yaklaştırma, yana kaydır
                            let depth = (home - cam).dot(look_dir.normalize()).max(4.0);
                            let center = cam + look_dir.normalize() * depth;
                            let side = Vec3::new(center.x - home.x, 0.0, center.z - home.z).normalize_or_zero();
                            new_home += side * 0.6;
                        }
                    }
                    stops[si][i] = place(si, i, sp, new_home);
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    clear_path(&path, &mut stops, &mut ambush);
    // düşmanlar birbirinin içine / önüne girmesin: kameradan bakınca üst üste binenleri yana aç
    for _pass in 0..3 {
        for si in 0..stops.len() {
            let cam = STOPS[si].cam;
            let f = (STOPS[si].look - cam).normalize();
            let r = f.cross(Vec3::Y).normalize();
            let proj = |p: Vec3| {
                let v = p + Vec3::Y * 1.0 - cam;
                let z = v.dot(f).max(0.5);
                Vec2::new(v.dot(r) / z, v.dot(Vec3::Y) / z)
            };
            for _ in 0..10 {
                let mut moved = false;
                let n = stops[si].len();
                for jdx in 0..n {
                    if stops[si][jdx].exit == Exit::Top {
                        continue;
                    }
                    let pj = proj(stops[si][jdx].home);
                    let others: Vec<Vec3> = stops[si]
                        .iter()
                        .enumerate()
                        .filter(|(k, _)| *k < jdx)
                        .map(|(_, p)| p.home)
                        .chain(ambush[si].iter().map(|p| p.home))
                        .collect();
                    for o in others {
                        let po = proj(o);
                        if (pj.x - po.x).abs() < 0.2 && (pj.y - po.y).abs() < 0.4 {
                            let side = if pj.x >= po.x { 1.0 } else { -1.0 };
                            let sp = &STOPS[si].spawns[jdx];
                            let h = stops[si][jdx].home;
                            stops[si][jdx] = place(si, jdx, sp, h + r * side * 0.7);
                            moved = true;
                            break;
                        }
                    }
                }
                if !moved {
                    break;
                }
            }
        }
        clear_path(&path, &mut stops, &mut ambush);
    }
    clear_path(&path, &mut stops, &mut ambush);
    (stops, ambush)
}

#[derive(Resource)]
struct Level {
    stops: Vec<Vec<Placed>>,
    ambush: Vec<Vec<Placed>>,
}

// ================================================================ components

#[derive(Clone, Copy, PartialEq)]
enum State {
    Wait,
    Enter,
    Ready,
    Aiming,
    Firing,
    Surrender, // Justice Shot sonrası eller havada
    Dying,
}

#[derive(Component)]
struct Actor {
    kind: Kind,
    exit: Exit,
    state: State,
    t: f32,
    delay: f32,
    home: Vec3,  // ayak konumu
    cover: Vec3, // saklandığı yer
    fire_time: f32,
    hidden_t: f32, // görünmeden geçen süre (takılmayı önlemek için)
    hit_dir: f32,  // vurulduğu taraf (-1 sol, +1 sağ) -> savrulma yönü
    headshot: bool,
    ambush: bool,  // yolda çıkan: kamera onu beklemez
    life: f32,
    fx: u8,        // efekt bayrakları: 1 = bu atışın dumanı çıktı, 2 = düşüş tozu çıktı
}

/// İnsan iskeleti: kalça, gövde, baş; iki parçalı kollar (omuz, dirsek, bilek) ve bacaklar (kalça, diz).
/// Hepsi ayrı varlık; animasyon bunları döndürür, meshler eklemlere bağlı.
#[derive(Component)]
struct Rig {
    hips: Entity,
    torso: Entity,
    head: Entity,
    sh: [Entity; 2], // omuz (sol, sağ)
    el: [Entity; 2], // dirsek
    wr: [Entity; 2], // bilek
    th: [Entity; 2], // kalça eklemi (uyluk)
    kn: [Entity; 2], // diz
    gun: Option<Entity>,
    flash: Option<Entity>,
}

/// Bir anlık duruş: animasyon bunu hesaplar, eklemler buna yumuşakça yaklaşır.
#[derive(Clone, Copy)]
struct Pose {
    root: Quat,
    lift: f32,
    hips_y: f32,
    hips_x: f32,
    hips: Quat,
    torso: Quat,
    head: Quat,
    sh: [Quat; 2],
    el: [Quat; 2],
    wr: [Quat; 2],
    th: [Quat; 2],
    kn: [Quat; 2],
}

#[derive(Clone, Copy, PartialEq)]
enum Zone {
    Head,
    Body,
    Limb,
    Gun,
}

/// Vurulabilir parça: kendi kutusuyla ışın testi yapılır.
#[derive(Component)]
struct Part {
    owner: Entity,
    half: Vec3,
    zone: Zone,
}

#[derive(Component)]
struct Collider {
    half: Vec3,
}

#[derive(Component)]
struct Lifetime(f32);

/// Basit fizik: düşen silah, sekme kıvılcımı vb.
#[derive(Component)]
struct Flying {
    vel: Vec3,
    spin: Vec3,
}

/// Duman / toz bulutu: kameraya dönük yumuşak kart, büyüyerek söner.
#[derive(Component)]
struct Puff {
    vel: Vec3,
    age: f32,
    life: f32,
    size: (f32, f32),
    dust: bool,
    alpha: f32,
    spin: f32,
    level: usize,
}

/// Mermi izi: kısa parlak çizgi, hedefe doğru uçar.
#[derive(Component)]
struct Tracer {
    from: Vec3,
    to: Vec3,
    t: f32,
    speed: f32,
}

#[derive(Component)]
struct Popup {
    vy: f32,
}

#[derive(Component)]
struct Crosshair;
#[derive(Component)]
struct ScoreText;
#[derive(Component)]
struct BannerText;
#[derive(Component)]
struct ReloadText;
#[derive(Component)]
struct BulletIcon(u32);
#[derive(Component)]
struct LifeIcon(i32);
#[derive(Component)]
struct DamageOverlay;
#[derive(Component)]
struct ViewGun;
#[derive(Component)]
struct ViewFlash;
#[derive(Component)]
struct ViewLight;
#[derive(Component)]
struct ViewCylinder {
    angle: f32,
    spin: f32,
}

/// Karakter meshleri (yumuşak gölgeli, yuvarlatılmış düşük poligon).
struct BodyMeshes {
    pelvis: Handle<Mesh>,
    chest: Handle<Mesh>,
    shoulder: Handle<Mesh>,
    joint: Handle<Mesh>,
    shirt: Handle<Mesh>,
    tie: Handle<Mesh>,
    knot: Handle<Mesh>,
    lapel: Handle<Mesh>,
    belt: Handle<Mesh>,
    button: Handle<Mesh>,
    neck: Handle<Mesh>,
    head: Handle<Mesh>,
    jaw: Handle<Mesh>,
    hair_top: Handle<Mesh>,
    hair_back: Handle<Mesh>,
    long_hair: Handle<Mesh>,
    ear: Handle<Mesh>,
    eye: Handle<Mesh>,
    pupil: Handle<Mesh>,
    brow: Handle<Mesh>,
    nose: Handle<Mesh>,
    lips: Handle<Mesh>,
    shade: Handle<Mesh>,
    bridge: Handle<Mesh>,
    thigh: Handle<Mesh>,
    shin: Handle<Mesh>,
    shoe: Handle<Mesh>,
    upper_arm: Handle<Mesh>,
    forearm: Handle<Mesh>,
    cuff: Handle<Mesh>,
    hand: Handle<Mesh>,
    thumb: Handle<Mesh>,
}

/// Ortak meshler ve renkler.
#[derive(Resource)]
struct Art {
    body: BodyMeshes,
    gun: Handle<Mesh>,
    flash: Handle<Mesh>,
    spark: Handle<Mesh>,
    hole: Handle<Mesh>,
    casing: Handle<Mesh>,
    quad: Handle<Mesh>,
    tracer: Handle<Mesh>,
    skin: Handle<StandardMaterial>,
    hair_m: Handle<StandardMaterial>,
    black: Handle<StandardMaterial>,
    leather: Handle<StandardMaterial>,
    white: Handle<StandardMaterial>,
    eye_white: Handle<StandardMaterial>,
    shades: Handle<StandardMaterial>,
    metal: Handle<StandardMaterial>,
    flash_m: Handle<StandardMaterial>,
    spark_m: Handle<StandardMaterial>,
    tracer_m: Handle<StandardMaterial>,
    hole_m: Handle<StandardMaterial>,
    brass: Handle<StandardMaterial>,
    lips: Handle<StandardMaterial>,
    /// duman ve toz için saydamlık kademeleri (her kare malzeme değişmesin diye hazır)
    smoke: Vec<Handle<StandardMaterial>>,
    dust: Vec<Handle<StandardMaterial>>,
    /// (ceket, pantolon, kravat)
    outfits: Vec<(Handle<StandardMaterial>, Handle<StandardMaterial>, Handle<StandardMaterial>)>,
    civ: (Handle<StandardMaterial>, Handle<StandardMaterial>, Handle<StandardMaterial>),
}

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Playing,
    Results,
    GameOver,
}

#[derive(Resource)]
struct Game {
    phase: Phase,
    ammo: u32,
    score: i32,
    shots: u32,
    hits: u32,
    justice: u32,
    lives: i32,
    stop: usize,
    moving: bool,
    move_t: f32,
    from: Transform,
    base: Transform,
    ambush_done: usize,
    spawned: bool,
    arrived_for: f32,
    hurt: f32,
    shake: f32,
    recoil: f32,
    reload_t: f32,
    hitmark: f32,
    killmark: bool,
    hurt_side: f32,
    banner: String,
    banner_t: f32,
    phase_t: f32,
}

impl Default for Game {
    fn default() -> Self {
        let start = Transform::from_xyz(0.0, 2.6, 34.0).looking_at(Vec3::new(0.0, 1.5, 20.0), Vec3::Y);
        Self {
            phase: Phase::Playing,
            ammo: MAX_AMMO,
            score: 0,
            shots: 0,
            hits: 0,
            justice: 0,
            lives: START_LIVES,
            stop: 0,
            moving: true,
            move_t: 0.0,
            from: start,
            base: start,
            ambush_done: 0,
            spawned: false,
            arrived_for: 0.0,
            hurt: 0.0,
            shake: 0.0,
            recoil: 0.0,
            reload_t: 0.0,
            hitmark: 0.0,
            killmark: false,
            hurt_side: 0.0,
            banner: "STAGE 1\nHARBOR".into(),
            banner_t: 2.0,
            phase_t: 0.0,
        }
    }
}

impl Game {
    fn damage(&mut self) {
        self.lives -= 1;
        self.hurt = 0.45;
        self.shake = 0.35;
    }
    fn show(&mut self, text: &str, secs: f32) {
        self.banner = text.into();
        self.banner_t = secs;
    }
    fn start_reload(&mut self) {
        if self.reload_t <= 0.0 && self.ammo < MAX_AMMO {
            self.reload_t = RELOAD_TIME;
        }
    }
}

/// Ses efektleri (sentezlenmiş .ogg dosyaları).
#[derive(Resource)]
struct Sfx {
    shot: Handle<AudioSource>,
    enemy_shot: Handle<AudioSource>,
    click: Handle<AudioSource>,
    tick: Handle<AudioSource>,
    reload_open: Handle<AudioSource>,
    reload_close: Handle<AudioSource>,
    casings: Handle<AudioSource>,
    hit: Handle<AudioSource>,
    ricochet: Handle<AudioSource>,
    hurt: Handle<AudioSource>,
}

fn play(commands: &mut Commands, h: &Handle<AudioSource>, vol: f32, speed: f32) {
    commands.spawn((
        AudioPlayer::new(h.clone()),
        PlaybackSettings::DESPAWN.with_volume(bevy::audio::Volume::Linear(vol)).with_speed(speed),
    ));
}

/// Basit sözde rastgele (ses perdesi çeşitliliği için).
fn jitter(seed: f32) -> f32 {
    let x = (seed * 12.9898).sin() * 43758.547;
    x - x.floor()
}

/// Kurşun durduran kutular (görüş hattı testleri için).
#[derive(Resource, Default)]
struct Walls(Vec<(Vec3, Vec3)>);

fn collect_walls(mut walls: ResMut<Walls>, q: Query<(&Transform, &Collider)>) {
    walls.0 = q.iter().map(|(t, c)| (t.translation, c.half)).collect();
}

/// Kameradan bir noktaya görüş hattı açık mı?
fn los_clear(walls: &Walls, from: Vec3, to: Vec3) -> bool {
    let d = to - from;
    let len = d.length();
    let dir = d / len;
    !walls.0.iter().any(|(c, h)| ray_aabb(from, dir, *c, *h).is_some_and(|(t, _)| t < len - 0.25))
}

/// Oyuncu bu düşmanı gerçekten görebiliyor mu? (ekranda + önü kapalı değil)
fn actor_visible(walls: &Walls, cam: &Transform, feet: Vec3) -> bool {
    let fwd = *cam.forward();
    let head = feet + Vec3::Y * 1.62;
    let chest = feet + Vec3::Y * 1.2;
    in_view(cam.translation, fwd, chest, 0.95) && (los_clear(walls, cam.translation, head) || los_clear(walls, cam.translation, chest))
}

/// Otomatik test oyuncusu: RUSTCOP_BOT=1 ile açılır, oyunu baştan sona oynar ve rapor yazar.
#[derive(Resource, Default)]
struct Bot {
    on: bool,
    cursor: Vec2,
    fire: bool,
    reload: bool,
    target: Option<Entity>,
    seen_t: f32,
    cool: f32,
    kills: u32,
    t: f32,
    shot_t: f32,
    shot_n: u32,
    log: Vec<String>,
    unseen_hits: u32,
    seen_hits: u32,
    done: bool,
    diag_t: f32,
    /// kare süreleri (sn) — performans raporu için
    frames: Vec<f32>,
}

/// exe doğrudan çalıştırılınca da "assets" klasörünü bul.
fn asset_dir() -> String {
    let candidates = [
        std::env::current_dir().ok().map(|d| d.join("assets")),
        std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.join("assets"))),
        std::env::current_exe().ok().and_then(|e| e.ancestors().nth(3).map(|p| p.join("assets"))),
    ];
    for c in candidates.into_iter().flatten() {
        if c.join("sounds").is_dir() {
            return c.to_string_lossy().into_owned();
        }
    }
    "assets".into()
}

/// Sunum kipi. RUSTCOP_PRESENT=fifo|mailbox|immediate ile denenebilir; RUSTCOP_NOVSYNC=1 ölçüm içindir.
fn present_mode() -> PresentMode {
    if std::env::var("RUSTCOP_NOVSYNC").is_ok() {
        return PresentMode::AutoNoVsync;
    }
    match std::env::var("RUSTCOP_PRESENT").as_deref() {
        Ok("fifo") => PresentMode::Fifo,
        Ok("mailbox") => PresentMode::Mailbox,
        Ok("immediate") => PresentMode::Immediate,
        Ok("relaxed") => PresentMode::FifoRelaxed,
        Ok("auto") => PresentMode::AutoVsync,
        // Varsayılan Mailbox: yırtılma yok, gecikme düşük. Bu dizüstünde Fifo kare sürelerini
        // 6 ms / 25 ms diye sıçratıyordu (titreme); Mailbox + kare sınırı düzgün akıyor.
        _ => PresentMode::Mailbox,
    }
}

/// Kare sınırı: varsayılan 240. RUSTCOP_FPS_CAP=sayı ile değişir, 0 = sınırsız. Ölçüm kipinde (NOVSYNC) sınırsız.
fn frame_cap() -> f64 {
    if std::env::var("RUSTCOP_NOVSYNC").is_ok() {
        return 0.0;
    }
    std::env::var("RUSTCOP_FPS_CAP").ok().and_then(|v| v.parse().ok()).unwrap_or(240.0)
}

fn stop_transform(i: usize) -> Transform {
    let s = &STOPS[i];
    Transform::from_translation(s.cam).looking_at(s.look, Vec3::Y)
}

fn main() {
    let (stops, ambush) = build_level();
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Rust Cop".into(),
                        resolution: (1280.0_f32, 720.0_f32).into(),
                        cursor_options: CursorOptions { visible: false, ..default() },
                        // ölçüm için: RUSTCOP_NOVSYNC=1 -> dikey eşitleme kapalı (GPU payını görmek için)
                        present_mode: present_mode(),
                        ..default()
                    }),
                    ..default()
                })
                .set(AssetPlugin { file_path: asset_dir(), ..default() }),
        )
        .add_plugins(TemporalAntiAliasPlugin)
        .insert_resource(ClearColor(Color::srgb(0.55, 0.75, 0.95)))
        // gölgeler serin mavi, güneş sıcak: sıcak/soğuk karşıtlığı
        .insert_resource(AmbientLight { color: Color::srgb(0.72, 0.8, 1.0), brightness: 760.0, ..default() })
        .insert_resource(FrameCap(frame_cap()))
        .insert_resource(Level { stops, ambush })
        .init_resource::<Game>()
        .insert_resource(Bot { on: std::env::var("RUSTCOP_BOT").is_ok(), ..default() })
        .init_resource::<Walls>()
        .add_systems(Startup, (setup, setup_gizmos))
        .add_systems(PostStartup, collect_walls)
        .add_systems(
            Update,
            (
                (camera_rail, check_stop_clear, actor_ai, reload_tick, bot_player, shoot, animate_rigs, enemy_fx, bot_report).chain(),
                draw_lockon,
                flying,
                puffs,
                tracers,
                texture_mips,
                lifetimes,
                popups,
                follow_crosshair,
                view_gun,
                hud_score,
                hud_banner,
                hud_reload,
                hud_icons,
                damage_overlay,
                phase_control,
            ),
        )
        .add_systems(Last, frame_limiter)
        .run();
}

// ================================================================ setup

fn setup_gizmos(mut store: ResMut<GizmoConfigStore>) {
    let (cfg, _) = store.config_mut::<DefaultGizmoConfigGroup>();
    cfg.depth_bias = -1.0;
    cfg.line.width = 2.0;
}

fn flat(materials: &mut Assets<StandardMaterial>, color: Color) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial { base_color: color, perceptual_roughness: 0.85, ..default() })
}

fn spawn_box(commands: &mut Commands, meshes: &mut Assets<Mesh>, mat: Handle<StandardMaterial>, center: Vec3, size: Vec3, solid: bool) {
    let mut ec = commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(size.x, size.y, size.z))),
        MeshMaterial3d(mat),
        Transform::from_translation(center),
    ));
    if solid {
        ec.insert(Collider { half: size * 0.5 });
    }
}

// ---------------------------------------------------------------- dokular

/// PBR dokuları (assets/textures). Yoksa düz renk kullanılır.
#[derive(Resource, Default, Clone)]
struct Tex {
    ground: Option<(Handle<Image>, Handle<Image>)>,
    wall: Option<(Handle<Image>, Handle<Image>)>,
    metal: Option<(Handle<Image>, Handle<Image>)>,
    wood: Option<(Handle<Image>, Handle<Image>)>,
    /// mip zinciri henüz üretilmemiş dokular
    pending: Vec<Handle<Image>>,
    /// bu dokuları kullanan malzemeler (doku güncellenince tazelenir)
    mats: Vec<Handle<StandardMaterial>>,
}

fn repeat_sampler() -> ImageSampler {
    ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        address_mode_w: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 16,
        ..default()
    })
}

fn load_textures(assets: &AssetServer) -> Tex {
    let dir = std::path::PathBuf::from(asset_dir()).join("textures");
    let mut tex = Tex::default();
    let mut pair = |name: &str, pending: &mut Vec<Handle<Image>>| -> Option<(Handle<Image>, Handle<Image>)> {
        let a = format!("{name}_albedo.png");
        let n = format!("{name}_normal.png");
        if !dir.join(&a).is_file() || !dir.join(&n).is_file() {
            warn!("doku yok: textures/{a} (duz renk kullanilacak)");
            return None;
        }
        let ha: Handle<Image> = assets.load_with_settings(format!("textures/{a}"), |s: &mut ImageLoaderSettings| {
            s.is_srgb = true;
            s.sampler = repeat_sampler();
        });
        let hn: Handle<Image> = assets.load_with_settings(format!("textures/{n}"), |s: &mut ImageLoaderSettings| {
            s.is_srgb = false;
            s.sampler = repeat_sampler();
        });
        pending.push(ha.clone());
        pending.push(hn.clone());
        Some((ha, hn))
    };
    let mut pending = Vec::new();
    tex.ground = pair("ground", &mut pending);
    tex.wall = pair("wall", &mut pending);
    tex.metal = pair("metal", &mut pending);
    tex.wood = pair("wood", &mut pending);
    tex.pending = pending;
    tex
}

/// PNG'lerde mip yok: uzakta karıncalanmasın diye mip zincirini burada üret (2x2 kutu filtresi).
fn add_mips(img: &mut Image) {
    let fmt = img.texture_descriptor.format;
    if !matches!(fmt, TextureFormat::Rgba8UnormSrgb | TextureFormat::Rgba8Unorm) || img.texture_descriptor.mip_level_count > 1 {
        return;
    }
    let (mut w, mut h) = (img.texture_descriptor.size.width as usize, img.texture_descriptor.size.height as usize);
    let Some(data) = img.data.as_mut() else { return };
    if data.len() < w * h * 4 {
        return;
    }
    let mut level = data[..w * h * 4].to_vec();
    let mut out = level.clone();
    let mut count = 1;
    while w > 1 && h > 1 {
        let (nw, nh) = (w / 2, h / 2);
        let mut next = vec![0u8; nw * nh * 4];
        for y in 0..nh {
            for x in 0..nw {
                for c in 0..4 {
                    let s = |xx: usize, yy: usize| level[(yy * w + xx) * 4 + c] as u32;
                    let v = s(2 * x, 2 * y) + s(2 * x + 1, 2 * y) + s(2 * x, 2 * y + 1) + s(2 * x + 1, 2 * y + 1);
                    next[(y * nw + x) * 4 + c] = ((v + 2) / 4) as u8;
                }
            }
        }
        out.extend_from_slice(&next);
        level = next;
        w = nw;
        h = nh;
        count += 1;
    }
    *data = out;
    img.texture_descriptor.mip_level_count = count;
}

/// Dokular yüklenince mip üret, onları kullanan malzemeleri tazele.
fn texture_mips(mut ev: EventReader<AssetEvent<Image>>, mut images: ResMut<Assets<Image>>, tex: Option<ResMut<Tex>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    let Some(mut tex) = tex else { return };
    let mut any = false;
    for e in ev.read() {
        if let AssetEvent::LoadedWithDependencies { id } = e {
            if let Some(i) = tex.pending.iter().position(|h| h.id() == *id) {
                tex.pending.swap_remove(i);
                if let Some(img) = images.get_mut(*id) {
                    add_mips(img);
                    any = true;
                }
            }
        }
    }
    if any {
        for m in tex.mats.clone() {
            let _ = mats.get_mut(&m);
        }
    }
}

/// Doku kaplamalı malzeme (doku yoksa düz renk). Doku açık renkli ayrıntı haritası, `color` ile boyanır.
fn surface(materials: &mut Assets<StandardMaterial>, tex: &mut Tex, maps: Option<(Handle<Image>, Handle<Image>)>, color: Color, rough: f32, metal: f32) -> Handle<StandardMaterial> {
    let textured = maps.is_some();
    let mut m = StandardMaterial { base_color: color, perceptual_roughness: rough, metallic: metal, ..default() };
    if let Some((a, n)) = maps {
        m.base_color_texture = Some(a);
        m.normal_map_texture = Some(n);
    }
    let h = materials.add(m);
    if textured {
        tex.mats.push(h.clone());
    }
    h
}

/// Kutu ya da düzlem meshine metre ölçekli UV ver (doku tekrar eder, kutu boyuna göre ölçeklenir) + teğetler.
fn retile(mut m: Mesh, tile: f32, offset: Vec3) -> Mesh {
    let pos: Vec<[f32; 3]> = match m.attribute(Mesh::ATTRIBUTE_POSITION) {
        Some(VertexAttributeValues::Float32x3(v)) => v.clone(),
        _ => return m,
    };
    let nor: Vec<[f32; 3]> = match m.attribute(Mesh::ATTRIBUTE_NORMAL) {
        Some(VertexAttributeValues::Float32x3(v)) => v.clone(),
        _ => return m,
    };
    let uv: Vec<[f32; 2]> = pos
        .iter()
        .zip(&nor)
        .map(|(p, n)| {
            let (p, n) = (Vec3::from(*p) + offset, Vec3::from(*n));
            let uv = if n.y.abs() > 0.5 {
                Vec2::new(p.x, p.z)
            } else if n.x.abs() > 0.5 {
                Vec2::new(-p.z * n.x.signum(), -p.y)
            } else {
                Vec2::new(p.x * n.z.signum(), -p.y)
            };
            (uv / tile).to_array()
        })
        .collect();
    m.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    if let Err(e) = m.generate_tangents() {
        warn!("teget uretilemedi: {e:?}");
    }
    m
}

fn tiled_box(size: Vec3, tile: f32, offset: Vec3) -> Mesh {
    retile(Mesh::from(Cuboid::new(size.x, size.y, size.z)), tile, offset)
}

/// Dokulu kutu (kurşun durdurabilir).
#[allow(clippy::too_many_arguments)]
fn spawn_tbox(commands: &mut Commands, meshes: &mut Assets<Mesh>, mat: Handle<StandardMaterial>, center: Vec3, size: Vec3, tile: f32, solid: bool) -> Entity {
    let mut ec = commands.spawn((Mesh3d(meshes.add(tiled_box(size, tile, center))), MeshMaterial3d(mat), Transform::from_translation(center)));
    if solid {
        ec.insert(Collider { half: size * 0.5 });
    }
    ec.id()
}

// ---------------------------------------------------------------- tabela yazısı (5x7 piksel yazı tipi, kendi çizimimiz)

fn glyph(c: char) -> [&'static str; 7] {
    match c {
        'A' => [".###.", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
        'B' => ["####.", "#...#", "#...#", "####.", "#...#", "#...#", "####."],
        'C' => [".###.", "#...#", "#....", "#....", "#....", "#...#", ".###."],
        'D' => ["####.", "#...#", "#...#", "#...#", "#...#", "#...#", "####."],
        'E' => ["#####", "#....", "#....", "####.", "#....", "#....", "#####"],
        'F' => ["#####", "#....", "#....", "####.", "#....", "#....", "#...."],
        'G' => [".###.", "#...#", "#....", "#.###", "#...#", "#...#", ".###."],
        'H' => ["#...#", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
        'I' => ["#####", "..#..", "..#..", "..#..", "..#..", "..#..", "#####"],
        'K' => ["#...#", "#..#.", "#.#..", "##...", "#.#..", "#..#.", "#...#"],
        'L' => ["#....", "#....", "#....", "#....", "#....", "#....", "#####"],
        'M' => ["#...#", "##.##", "#.#.#", "#.#.#", "#...#", "#...#", "#...#"],
        'N' => ["#...#", "##..#", "#.#.#", "#..##", "#...#", "#...#", "#...#"],
        'O' => [".###.", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."],
        'P' => ["####.", "#...#", "#...#", "####.", "#....", "#....", "#...."],
        'R' => ["####.", "#...#", "#...#", "####.", "#.#..", "#..#.", "#...#"],
        'S' => [".####", "#....", "#....", ".###.", "....#", "....#", "####."],
        'T' => ["#####", "..#..", "..#..", "..#..", "..#..", "..#..", "..#.."],
        'U' => ["#...#", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."],
        'V' => ["#...#", "#...#", "#...#", "#...#", ".#.#.", ".#.#.", "..#.."],
        'W' => ["#...#", "#...#", "#...#", "#.#.#", "#.#.#", "##.##", "#...#"],
        'X' => ["#...#", "#...#", ".#.#.", "..#..", ".#.#.", "#...#", "#...#"],
        'Y' => ["#...#", "#...#", ".#.#.", "..#..", "..#..", "..#..", "..#.."],
        '0' => [".###.", "#...#", "#..##", "#.#.#", "##..#", "#...#", ".###."],
        '1' => ["..#..", ".##..", "..#..", "..#..", "..#..", "..#..", ".###."],
        '2' => [".###.", "#...#", "....#", "...#.", "..#..", ".#...", "#####"],
        '4' => ["...#.", "..##.", ".#.#.", "#..#.", "#####", "...#.", "...#."],
        '7' => ["#####", "....#", "...#.", "..#..", ".#...", ".#...", ".#..."],
        '-' => [".....", ".....", ".....", "#####", ".....", ".....", "....."],
        _ => [".....", ".....", ".....", ".....", ".....", ".....", "....."],
    }
}

/// Yazıyı dokuya çizer (zemin rengi `bg`, yazı `fg`). Kenarlar yumuşak olsun diye harf noktaları hafif yuvarlatılır.
fn text_image(text: &str, fg: [u8; 4], bg: [u8; 4], scale: usize, pad: usize) -> Image {
    let chars: Vec<char> = text.chars().collect();
    let cell = 6 * scale;
    let w = (chars.len() * cell).saturating_sub(scale) + pad * 2;
    let h = 7 * scale + pad * 2;
    let mut data = Vec::with_capacity(w * h * 4);
    for _ in 0..w * h {
        data.extend_from_slice(&bg);
    }
    for (i, ch) in chars.iter().enumerate() {
        for (ry, row) in glyph(*ch).iter().enumerate() {
            for (rx, b) in row.chars().enumerate() {
                if b != '#' {
                    continue;
                }
                let (x0, y0) = (pad + i * cell + rx * scale, pad + ry * scale);
                for y in y0..y0 + scale {
                    for x in x0..x0 + scale {
                        let o = (y * w + x) * 4;
                        data[o..o + 4].copy_from_slice(&fg);
                    }
                }
            }
        }
    }
    let mut img = Image::new(
        Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    add_mips(&mut img);
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..default()
    });
    img
}

/// Yumuşak duman kartı dokusu: kenara doğru sönen, hafif pürüzlü daire.
fn puff_image() -> Image {
    let n = 64usize;
    let mut data = Vec::with_capacity(n * n * 4);
    for y in 0..n {
        for x in 0..n {
            let u = (x as f32 + 0.5) / n as f32 * 2.0 - 1.0;
            let v = (y as f32 + 0.5) / n as f32 * 2.0 - 1.0;
            let ang = v.atan2(u);
            let r = (u * u + v * v).sqrt() * (1.0 + 0.12 * (ang * 5.0).sin() + 0.06 * (ang * 11.0 + 1.3).sin());
            let fall = (1.0 - r).clamp(0.0, 1.0);
            let a = fall * fall * (3.0 - 2.0 * fall);
            let shade = 225 + (30.0 * (1.0 - r).clamp(0.0, 1.0)) as u8;
            data.extend_from_slice(&[shade, shade, shade, (a * 255.0) as u8]);
        }
    }
    Image::new(
        Extent3d { width: n as u32, height: n as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

// ---------------------------------------------------------------- birleşik dekor meshleri

/// Aynı malzemeli küçük parçaları tek meshe toplar (çok sayıda varlık yerine tek çizim).
#[derive(Default)]
struct Batch(Vec<(Handle<StandardMaterial>, Mesh)>);

impl Batch {
    fn add(&mut self, mat: &Handle<StandardMaterial>, mesh: Mesh) {
        if let Some((_, m)) = self.0.iter_mut().find(|(h, _)| h == mat) {
            let _ = m.merge(&mesh);
        } else {
            self.0.push((mat.clone(), mesh));
        }
    }
    fn cube(&mut self, mat: &Handle<StandardMaterial>, center: Vec3, size: Vec3) {
        self.add(mat, Mesh::from(Cuboid::new(size.x, size.y, size.z)).translated_by(center));
    }
    fn cube_rot(&mut self, mat: &Handle<StandardMaterial>, center: Vec3, size: Vec3, rot: Quat) {
        self.add(mat, Mesh::from(Cuboid::new(size.x, size.y, size.z)).rotated_by(rot).translated_by(center));
    }
    fn cyl(&mut self, mat: &Handle<StandardMaterial>, center: Vec3, r: f32, h: f32, rot: Quat) {
        self.add(mat, Cylinder::new(r, h).mesh().resolution(14).build().rotated_by(rot).translated_by(center));
    }
    /// İki nokta arası ince çubuk (kablo, çapraz kiriş).
    fn beam(&mut self, mat: &Handle<StandardMaterial>, a: Vec3, b: Vec3, r: f32) {
        let d = b - a;
        self.cyl(mat, (a + b) * 0.5, r, d.length(), Quat::from_rotation_arc(Vec3::Y, d.normalize()));
    }
    fn spawn(self, commands: &mut Commands, meshes: &mut Assets<Mesh>, shadows: bool) {
        for (mat, mesh) in self.0 {
            let mut ec = commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(mat), Transform::default()));
            if !shadows {
                ec.insert(NotShadowCaster);
            }
        }
    }
}

/// Konteyner malzemeleri: gövde (oluklu metal dokusu, renge boyanır) + koyu ayrıntı rengi.
struct Kit {
    tex: Tex,
    containers: Vec<(Color, Handle<StandardMaterial>, Handle<StandardMaterial>)>,
    stencil: Vec<(Handle<StandardMaterial>, Handle<Mesh>)>,
    n: usize,
}

impl Kit {
    fn mats(&mut self, materials: &mut Assets<StandardMaterial>, color: Color) -> (Handle<StandardMaterial>, Handle<StandardMaterial>) {
        if let Some((_, b, d)) = self.containers.iter().find(|(c, _, _)| *c == color) {
            return (b.clone(), d.clone());
        }
        let maps = self.tex.metal.clone();
        let body = surface(materials, &mut self.tex, maps, color, 0.62, 0.3);
        let dark = materials.add(StandardMaterial { base_color: color.mix(&Color::BLACK, 0.45), perceptual_roughness: 0.7, metallic: 0.4, ..default() });
        self.containers.push((color, body.clone(), dark.clone()));
        (body, dark)
    }
}

/// Konteyner: oluklu gövde + kapı ucu (kilit çubukları, kollar, menteşe), köşe dökümleri, üst/alt raylar, yan yazı.
fn spawn_container(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, kit: &mut Kit, center: Vec3, size: Vec3, color: Color) {
    let (body, dark) = kit.mats(materials, color);
    let textured = kit.tex.metal.is_some();
    spawn_tbox(commands, meshes, body, center, size, 2.6, true);
    let long_x = size.x > size.z;
    let (len, wid) = if long_x { (size.x, size.z) } else { (size.z, size.x) };
    let ax = if long_x { Vec3::X } else { Vec3::Z }; // uzun eksen
    let wx = if long_x { Vec3::Z } else { Vec3::X }; // en ekseni
    let dims = |a: f32, y: f32, w: f32| ax * a + Vec3::Y * y + wx * w;
    let sz = |a: f32, y: f32, w: f32| (ax * a + Vec3::Y * y + wx * w).abs();
    let mut b = Batch::default();
    let hy = size.y * 0.5;
    // köşe dökümleri
    for sa in [-1.0, 1.0] {
        for sy in [-1.0, 1.0] {
            for sw in [-1.0, 1.0] {
                b.cube(&dark, center + dims(sa * (len * 0.5 - 0.08), sy * (hy - 0.08), sw * (wid * 0.5 - 0.08)), Vec3::splat(0.18));
            }
        }
    }
    // üst ve alt raylar (uzun kenarlar)
    for sy in [-1.0, 1.0] {
        for sw in [-1.0, 1.0] {
            b.cube(&dark, center + dims(0.0, sy * (hy - 0.06), sw * (wid * 0.5 - 0.03)), sz(len - 0.3, 0.12, 0.08));
        }
    }
    // kapı ucu: ortada ek yeri, 4 kilit çubuğu, kollar
    let end = len * 0.5 + 0.03;
    b.cube(&dark, center + dims(end, 0.0, 0.0), sz(0.03, size.y - 0.3, 0.05));
    for w in [-0.36, -0.12, 0.12, 0.36] {
        let wo = w * wid;
        b.add(&dark, Cylinder::new(0.022, size.y - 0.35).mesh().resolution(8).build().translated_by(center + dims(end + 0.02, 0.0, wo)));
        b.cube(&dark, center + dims(end + 0.05, -0.15, wo + 0.06 * w.signum()), sz(0.04, 0.05, 0.16));
        for sy in [-1.0, 1.0] {
            b.cube(&dark, center + dims(end + 0.01, sy * (hy - 0.35), wo), sz(0.05, 0.08, 0.09));
        }
    }
    // menteşeler (kapı kenarlarında)
    for sw in [-1.0, 1.0] {
        for y in [-0.8, 0.0, 0.8] {
            b.cube(&dark, center + dims(end, y * hy, sw * (wid * 0.5 - 0.12)), sz(0.05, 0.12, 0.1));
        }
    }
    if !textured {
        // doku yoksa yan oluklar kutu şeritlerle
        let n = (len / 0.8) as i32;
        for i in 0..n {
            let o = -len * 0.5 + 0.4 + i as f32 * 0.8;
            for s in [-1.0, 1.0] {
                b.cube(&dark, center + dims(o, 0.0, s * (wid * 0.5 + 0.02)), sz(0.12, size.y * 0.9, 0.04));
            }
        }
    }
    b.spawn(commands, meshes, true);
    // yan yüzlerde şirket yazısı (uydurma isimler)
    if len > 5.0 && !kit.stencil.is_empty() {
        let (mat, mesh) = kit.stencil[kit.n % kit.stencil.len()].clone();
        kit.n += 1;
        for s in [-1.0f32, 1.0] {
            let normal = wx * s;
            let pos = center + normal * (wid * 0.5 + 0.012) + Vec3::Y * (hy * 0.35) - ax * (len * 0.12);
            let rot = Quat::from_rotation_arc(Vec3::Z, normal);
            commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), Transform::from_translation(pos).with_rotation(rot), NotShadowCaster));
        }
    }
}

/// Sayfa / pano tabelası: koyu çerçeve + yazı dokusu.
#[allow(clippy::too_many_arguments)]
fn spawn_sign(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, images: &mut Assets<Image>, text: &str, fg: [u8; 4], bg: [u8; 4], center: Vec3, normal: Vec3, height: f32) {
    let img = text_image(text, fg, bg, 10, 14);
    let aspect = img.texture_descriptor.size.width as f32 / img.texture_descriptor.size.height as f32;
    let width = height * aspect;
    let mat = materials.add(StandardMaterial {
        base_color_texture: Some(images.add(img)),
        perceptual_roughness: 0.55,
        emissive: LinearRgba::rgb(0.0, 0.0, 0.0),
        ..default()
    });
    let rot = Quat::from_rotation_arc(Vec3::Z, normal);
    let frame = materials.add(StandardMaterial { base_color: Color::srgb(0.12, 0.12, 0.13), metallic: 0.6, perceptual_roughness: 0.4, ..default() });
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(width + 0.16, height + 0.16, 0.08))),
        MeshMaterial3d(frame),
        Transform::from_translation(center).with_rotation(rot),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Rectangle::new(width, height))),
        MeshMaterial3d(mat),
        Transform::from_translation(center + normal * 0.045).with_rotation(rot),
        NotShadowCaster,
    ));
}

#[allow(clippy::too_many_arguments)]
fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    game: Res<Game>,
    level: Res<Level>,
    assets: Res<AssetServer>,
) {
    let mut tex = load_textures(&assets);
    let m = &mut materials;
    // kumaş: mat, hafif parlak; deri ve gözlük parlak
    let cloth = |m: &mut Assets<StandardMaterial>, c: Color| m.add(StandardMaterial { base_color: c, perceptual_roughness: 0.78, reflectance: 0.35, ..default() });
    let outfits = vec![
        (cloth(m, Color::srgb(0.13, 0.19, 0.4)), cloth(m, Color::srgb(0.1, 0.11, 0.17)), cloth(m, Color::srgb(0.72, 0.08, 0.1))),
        (cloth(m, Color::srgb(0.5, 0.14, 0.09)), cloth(m, Color::srgb(0.18, 0.18, 0.21)), cloth(m, Color::srgb(0.93, 0.93, 0.88))),
        (cloth(m, Color::srgb(0.18, 0.38, 0.22)), cloth(m, Color::srgb(0.27, 0.23, 0.18)), cloth(m, Color::srgb(0.88, 0.72, 0.14))),
    ];
    let puff_tex = images.add(puff_image());
    let fade = |m: &mut Assets<StandardMaterial>, c: Color, n: usize| -> Vec<Handle<StandardMaterial>> {
        (0..n)
            .map(|i| {
                m.add(StandardMaterial {
                    base_color: c.with_alpha((i + 1) as f32 / n as f32),
                    base_color_texture: Some(puff_tex.clone()),
                    alpha_mode: AlphaMode::Blend,
                    unlit: true,
                    double_sided: true,
                    cull_mode: None,
                    ..default()
                })
            })
            .collect()
    };
    let art = Art {
        body: body_meshes(&mut meshes),
        gun: meshes.add(pistol_mesh()),
        flash: meshes.add(ell(Vec3::new(0.055, 0.12, 0.055), 10)),
        spark: meshes.add(Cuboid::new(0.012, 0.012, 0.1)),
        hole: meshes.add(Circle::new(0.05)),
        casing: meshes.add(Cylinder::new(0.0055, 0.022).mesh().resolution(8).build()),
        quad: meshes.add(Rectangle::new(1.0, 1.0)),
        tracer: meshes.add(Cuboid::new(0.014, 0.014, 1.0)),
        skin: m.add(StandardMaterial { base_color: Color::srgb(0.9, 0.64, 0.48), perceptual_roughness: 0.55, reflectance: 0.4, ..default() }),
        hair_m: m.add(StandardMaterial { base_color: Color::srgb(0.1, 0.07, 0.05), perceptual_roughness: 0.6, ..default() }),
        black: flat(m, Color::srgb(0.04, 0.04, 0.05)),
        leather: m.add(StandardMaterial { base_color: Color::srgb(0.05, 0.04, 0.035), perceptual_roughness: 0.3, reflectance: 0.6, ..default() }),
        white: cloth(m, Color::srgb(0.93, 0.93, 0.92)),
        eye_white: m.add(StandardMaterial { base_color: Color::srgb(0.95, 0.95, 0.93), perceptual_roughness: 0.2, ..default() }),
        shades: m.add(StandardMaterial { base_color: Color::srgb(0.02, 0.02, 0.025), perceptual_roughness: 0.08, metallic: 0.3, reflectance: 0.9, ..default() }),
        metal: m.add(StandardMaterial { base_color: Color::srgb(0.16, 0.16, 0.18), metallic: 0.85, perceptual_roughness: 0.35, ..default() }),
        // ışıklar HDR: 1'den büyük renk -> parlama (bloom)
        flash_m: m.add(StandardMaterial { base_color: Color::linear_rgb(9.0, 5.5, 1.6), unlit: true, ..default() }),
        spark_m: m.add(StandardMaterial { base_color: Color::linear_rgb(12.0, 6.0, 1.5), unlit: true, ..default() }),
        tracer_m: m.add(StandardMaterial { base_color: Color::linear_rgb(10.0, 7.0, 3.0), unlit: true, ..default() }),
        hole_m: m.add(StandardMaterial { base_color: Color::srgb(0.06, 0.06, 0.06), perceptual_roughness: 0.9, ..default() }),
        brass: m.add(StandardMaterial { base_color: Color::srgb(0.85, 0.65, 0.25), metallic: 0.9, perceptual_roughness: 0.3, ..default() }),
        lips: m.add(StandardMaterial { base_color: Color::srgb(0.58, 0.3, 0.26), perceptual_roughness: 0.45, ..default() }),
        smoke: fade(m, Color::srgb(0.78, 0.78, 0.76), 10),
        dust: fade(m, Color::srgb(0.66, 0.6, 0.5), 10),
        outfits,
        civ: (cloth(m, Color::srgb(0.95, 0.95, 0.97)), cloth(m, Color::srgb(0.25, 0.38, 0.7)), cloth(m, Color::srgb(0.2, 0.45, 0.9))),
    };

    // --- kamera: HDR, TAA, SSAO, bloom, hareket bulanıklığı, film tonlama, renk ayarı, atmosfer + sis
    let cam = commands
        .spawn((
            (
                Camera3d::default(),
                Camera { hdr: true, ..default() },
                Msaa::Off,
                TemporalAntiAliasing::default(),
                ShadowFilteringMethod::Temporal,
                ScreenSpaceAmbientOcclusion::default(),
                Bloom { intensity: 0.12, ..Bloom::NATURAL },
                Tonemapping::TonyMcMapface,
                Exposure { ev100: 11.3 },
            ),
            (
                ColorGrading {
                    global: ColorGradingGlobal { post_saturation: 1.08, ..default() },
                    shadows: ColorGradingSection { lift: -0.01, saturation: 1.05, ..default() },
                    midtones: ColorGradingSection { contrast: 1.06, saturation: 1.04, ..default() },
                    highlights: ColorGradingSection { gain: 1.02, ..default() },
                },
                MotionBlur { shutter_angle: 0.45, samples: 2 },
                Projection::Perspective(PerspectiveProjection { fov: 62f32.to_radians(), ..default() }),
                Atmosphere::EARTH,
                AtmosphereSettings::default(),
                DistanceFog {
                    color: Color::srgb(0.6, 0.72, 0.86),
                    directional_light_color: Color::srgba(1.0, 0.9, 0.72, 0.4),
                    directional_light_exponent: 24.0,
                    falloff: FogFalloff::Linear { start: 45.0, end: 190.0 },
                },
                game.base,
            ),
        ))
        .id();
    spawn_view_gun(&mut commands, &mut meshes, &mut materials, &art, cam);

    // güneş: alçak ve sıcak (uzun gölgeler), gölgeler 4 kademe, yüksek çözünürlük
    commands.insert_resource(DirectionalLightShadowMap { size: 4096 });
    commands.spawn((
        DirectionalLight { illuminance: 15000.0, color: Color::srgb(1.0, 0.93, 0.82), shadows_enabled: true, ..default() },
        Transform::from_xyz(18.0, 17.0, 22.0).looking_at(Vec3::ZERO, Vec3::Y),
        CascadeShadowConfigBuilder { num_cascades: 4, first_cascade_far_bound: 9.0, maximum_distance: 90.0, ..default() }.build(),
    ));

    // --- zemin: dokulu beton rıhtım, deniz, şerit çizgileri
    let concrete = { let maps = tex.ground.clone(); surface(&mut materials, &mut tex, maps, Color::srgb(0.95, 0.95, 0.93), 0.88, 0.0) };
    let ground_mesh = retile(Plane3d::default().mesh().size(70.0, 110.0).build(), 5.0, Vec3::new(-2.0, 0.0, -5.0));
    commands.spawn((Mesh3d(meshes.add(ground_mesh)), MeshMaterial3d(concrete), Transform::from_xyz(-2.0, 0.0, -5.0)));
    let sea = materials.add(StandardMaterial { base_color: Color::srgb(0.05, 0.2, 0.33), perceptual_roughness: 0.12, reflectance: 0.5, ..default() });
    commands.spawn((Mesh3d(meshes.add(Plane3d::default().mesh().size(500.0, 500.0))), MeshMaterial3d(sea), Transform::from_xyz(0.0, -0.6, 0.0), NotShadowCaster));
    // rıhtım kenarı: beton duvar (denize iner)
    let quay = { let maps = tex.wall.clone(); surface(&mut materials, &mut tex, maps, Color::srgb(0.6, 0.6, 0.58), 0.9, 0.0) };
    spawn_tbox(&mut commands, &mut meshes, quay.clone(), Vec3::new(33.0 - 0.3, -0.35, -5.0), Vec3::new(0.6, 0.7, 110.0), 2.0, false);
    spawn_tbox(&mut commands, &mut meshes, quay, Vec3::new(-2.0, -0.35, -60.0 + 0.3), Vec3::new(70.0, 0.7, 0.6), 2.0, false);
    let curb = flat(&mut materials, Color::srgb(0.78, 0.78, 0.76));
    spawn_box(&mut commands, &mut meshes, curb.clone(), Vec3::new(31.0, 0.1, -5.0), Vec3::new(0.6, 0.2, 110.0), false);
    spawn_box(&mut commands, &mut meshes, curb, Vec3::new(-2.0, 0.1, -59.0), Vec3::new(70.0, 0.2, 0.6), false);
    let white_line = materials.add(StandardMaterial { base_color: Color::srgb(0.9, 0.9, 0.86), perceptual_roughness: 0.7, ..default() });
    for i in 0..6 {
        spawn_box(&mut commands, &mut meshes, white_line.clone(), Vec3::new(-9.0 + i as f32 * 2.6, 0.006, 6.5), Vec3::new(0.12, 0.01, 4.0), false);
    }
    let yellow = materials.add(StandardMaterial { base_color: Color::srgb(0.92, 0.74, 0.12), perceptual_roughness: 0.7, ..default() });
    for i in 0..14 {
        spawn_box(&mut commands, &mut meshes, yellow.clone(), Vec3::new(-0.8, 0.006, 30.0 - i as f32 * 4.5), Vec3::new(0.18, 0.01, 2.0), false);
    }

    let mut kit = Kit { tex: Tex::default(), containers: Vec::new(), stencil: Vec::new(), n: 0 };
    for word in ["ORSA LINE", "TIDEMARK", "NORVIK", "KESTREL"] {
        let img = text_image(word, [235, 235, 228, 255], [0, 0, 0, 0], 8, 4);
        let aspect = img.texture_descriptor.size.width as f32 / img.texture_descriptor.size.height as f32;
        let mesh = meshes.add(Rectangle::new(0.46 * aspect, 0.46));
        let h = images.add(img);
        kit.stencil.push((materials.add(StandardMaterial {
            base_color: Color::srgb(0.92, 0.92, 0.88),
            base_color_texture: Some(h),
            alpha_mode: AlphaMode::Mask(0.5),
            perceptual_roughness: 0.75,
            ..default()
        }), mesh));
    }
    kit.tex = std::mem::take(&mut tex);

    // --- sabit sahne: depolar dokulu sıva, konteynerler oluklu metal
    for (center, size, color) in scenery() {
        let is_building = size.y > 5.0 || size.x > 12.0;
        if is_building || size.y < 1.0 {
            let roof = size.y < 1.0;
            let maps = if roof { kit.tex.metal.clone() } else { kit.tex.wall.clone() };
            let mat = surface(&mut materials, &mut kit.tex, maps, color, if roof { 0.55 } else { 0.92 }, if roof { 0.3 } else { 0.0 });
            spawn_tbox(&mut commands, &mut meshes, mat, center, size, if roof { 1.6 } else { 3.5 }, true);
            if is_building && size.y > 5.0 {
                // pencere sıraları: çerçeve + cam
                let glass = materials.add(StandardMaterial { base_color: Color::srgb(0.1, 0.14, 0.2), metallic: 0.3, perceptual_roughness: 0.06, reflectance: 1.0, ..default() });
                let sill = materials.add(StandardMaterial { base_color: color.mix(&Color::WHITE, 0.4), perceptual_roughness: 0.8, ..default() });
                let front = if size.x >= size.z { Vec3::Z } else { Vec3::X };
                let span = if size.x >= size.z { size.x } else { size.z };
                let depth = if size.x >= size.z { size.z } else { size.x };
                let rows = ((size.y - 2.0) / 2.5) as i32;
                let cols = (span / 2.6) as i32;
                let mut b = Batch::default();
                for r in 0..rows {
                    for col in 0..cols {
                        let o = -span * 0.5 + 1.3 + col as f32 * 2.6;
                        let y = center.y - size.y * 0.5 + 3.0 + r as f32 * 2.5;
                        for s in [-1.0, 1.0] {
                            let along = if front == Vec3::Z { Vec3::X } else { Vec3::Z };
                            let p = Vec3::new(center.x, y, center.z) + along * o + front * s * (depth * 0.5 + 0.02);
                            let sz = |a: f32, h: f32, d: f32| (along * a + Vec3::Y * h + front * d).abs();
                            b.cube(&glass, p, sz(1.2, 1.2, 0.04));
                            b.cube(&sill, p + front * s * 0.04 - Vec3::Y * 0.66, sz(1.4, 0.1, 0.1));
                            b.cube(&sill, p + front * s * 0.03 + Vec3::Y * 0.63, sz(1.36, 0.06, 0.06));
                        }
                    }
                }
                b.spawn(&mut commands, &mut meshes, false);
            }
        } else {
            spawn_container(&mut commands, &mut meshes, &mut materials, &mut kit, center, size, color);
        }
    }

    // --- düşman siperleri
    // tahta dokusu koyu kahve: sandık açık çam gibi dursun diye doğrusal renkte büyütülür
    let wood = { let maps = kit.tex.wood.clone(); surface(&mut materials, &mut kit.tex, maps, Color::linear_rgb(2.1, 1.95, 1.8), 0.8, 0.0) };
    let wood_dark = materials.add(StandardMaterial { base_color: Color::srgb(0.32, 0.21, 0.11), perceptual_roughness: 0.85, ..default() });
    let drum = materials.add(StandardMaterial { base_color: Color::srgb(0.12, 0.33, 0.62), metallic: 0.5, perceptual_roughness: 0.45, ..default() });
    let drum_rim = materials.add(StandardMaterial { base_color: Color::srgb(0.08, 0.22, 0.42), metallic: 0.6, perceptual_roughness: 0.4, ..default() });
    let frame = { let maps = kit.tex.metal.clone(); surface(&mut materials, &mut kit.tex, maps, Color::srgb(0.5, 0.46, 0.42), 0.6, 0.4) };
    let void = materials.add(StandardMaterial { base_color: Color::srgb(0.02, 0.02, 0.03), unlit: true, ..default() });
    let palette = [Color::srgb(0.75, 0.16, 0.12), Color::srgb(0.12, 0.32, 0.65), Color::srgb(0.18, 0.52, 0.3), Color::srgb(0.9, 0.48, 0.1)];
    let mut ci = 0;
    for p in level.stops.iter().chain(level.ambush.iter()).flatten() {
        for (center, size, kind) in &p.covers {
            match kind {
                CoverKind::Container => {
                    spawn_container(&mut commands, &mut meshes, &mut materials, &mut kit, *center, *size, palette[ci % 4]);
                    ci += 1;
                }
                CoverKind::Crate => {
                    // sandık: tahta doku + kenar çıtaları + çapraz destek
                    spawn_tbox(&mut commands, &mut meshes, wood.clone(), *center, *size, 1.2, true);
                    let mut b = Batch::default();
                    let h = *size * 0.5;
                    for sy in [-1.0, 1.0] {
                        for sz in [-1.0, 1.0] {
                            b.cube(&wood_dark, *center + Vec3::new(0.0, sy * (h.y - 0.05), sz * (h.z + 0.01)), Vec3::new(size.x + 0.04, 0.1, 0.03));
                        }
                        for sx in [-1.0, 1.0] {
                            b.cube(&wood_dark, *center + Vec3::new(sx * (h.x - 0.05), 0.0, sy * (h.z + 0.01)), Vec3::new(0.1, size.y, 0.03));
                        }
                        let diag = (size.x - 0.2).hypot(size.y - 0.2);
                        let ang = (size.y - 0.2).atan2(size.x - 0.2);
                        b.cube_rot(&wood_dark, *center + Vec3::Z * sy * (h.z + 0.012), Vec3::new(diag, 0.09, 0.025), Quat::from_rotation_z(ang * sy));
                    }
                    b.spawn(&mut commands, &mut meshes, true);
                }
                CoverKind::Barrels => {
                    commands.spawn((Transform::from_translation(*center), Visibility::default(), Collider { half: *size * 0.5 }));
                    let mut b = Batch::default();
                    for dx in [-0.45, 0.45] {
                        let c = *center + Vec3::X * dx;
                        b.cyl(&drum, c, 0.42, size.y, Quat::IDENTITY);
                        for y in [-0.36, 0.0, 0.36] {
                            b.add(&drum_rim, Torus::new(0.4, 0.44).mesh().minor_resolution(6).major_resolution(20).build().translated_by(c + Vec3::Y * y * size.y));
                        }
                        b.cyl(&drum_rim, c + Vec3::Y * (size.y * 0.5 + 0.005), 0.4, 0.01, Quat::IDENTITY);
                    }
                    b.spawn(&mut commands, &mut meshes, true);
                }
                CoverKind::DoorFrame => {
                    spawn_tbox(&mut commands, &mut meshes, frame.clone(), *center, *size, 1.0, true);
                }
            }
        }
        if p.exit == Exit::Door {
            // kapının içi karanlık
            let back = p.cover + (p.cover - p.home).normalize() * 0.3;
            let sz = if (p.cover - p.home).x.abs() > 0.1 { Vec3::new(0.2, 3.0, 2.6) } else { Vec3::new(2.6, 3.0, 0.2) };
            spawn_box(&mut commands, &mut meshes, void.clone(), Vec3::new(back.x, 1.5, back.z), sz, false);
        }
    }

    dress_world(&mut commands, &mut meshes, &mut materials, &mut images, &mut kit);

    prewarm(&mut commands, &art);
    commands.insert_resource(kit.tex);
    commands.insert_resource(art);
    commands.insert_resource(Sfx {
        shot: assets.load("sounds/shot.ogg"),
        enemy_shot: assets.load("sounds/enemy_shot.ogg"),
        click: assets.load("sounds/click.ogg"),
        tick: assets.load("sounds/tick.ogg"),
        reload_open: assets.load("sounds/reload_open.ogg"),
        reload_close: assets.load("sounds/reload_close.ogg"),
        casings: assets.load("sounds/casings.ogg"),
        hit: assets.load("sounds/hit.ogg"),
        ricochet: assets.load("sounds/ricochet.ogg"),
        hurt: assets.load("sounds/hurt.ogg"),
    });
    let font: Handle<Font> = assets.load("fonts/Rajdhani-Bold.ttf");
    commands.insert_resource(UiFont(font.clone()));
    spawn_ui(&mut commands, &font);
}

/// İlk karede her karakter ve efekt türü bir kez çizilsin: gölgelendiriciler önceden derlenir,
/// oyunda ilk düşman çıktığında takılma ya da geç belirme olmaz. (Zeminin altında, görünmez.)
fn prewarm(commands: &mut Commands, art: &Art) {
    let mut x = -1.6;
    for (kind, outfit) in [(Kind::Enemy, 0), (Kind::Enemy, 1), (Kind::Enemy, 2), (Kind::Civilian, 0)] {
        let at = Vec3::new(x, -2.4, 24.0);
        x += 1.0;
        let p = Placed { home: at, cover: at, kind, outfit, delay: 0.0, exit: Exit::Appear, covers: Vec::new() };
        let e = spawn_actor(commands, art, &p, 0, false);
        commands.entity(e).remove::<(Actor, Rig)>().insert((Visibility::Visible, Lifetime(1.0)));
    }
    let at = Vec3::new(0.0, -2.0, 24.0);
    let items = [
        (art.flash.clone(), art.flash_m.clone()),
        (art.spark.clone(), art.spark_m.clone()),
        (art.tracer.clone(), art.tracer_m.clone()),
        (art.casing.clone(), art.brass.clone()),
        (art.hole.clone(), art.hole_m.clone()),
        (art.quad.clone(), art.smoke[3].clone()),
        (art.quad.clone(), art.dust[3].clone()),
    ];
    for (i, (mesh, mat)) in items.into_iter().enumerate() {
        commands.spawn((Mesh3d(mesh), MeshMaterial3d(mat), Transform::from_translation(at + Vec3::X * (i as f32 * 0.4 - 1.2)), Lifetime(1.0)));
    }
}

/// Liman süsleri: babalar, gemi, vinç ayrıntıları, paletler, borular, tabelalar, su birikintileri, lamba direkleri.
/// Hepsi görsel; kurşun / görüş hattı mantığına girmez ve oyunun geçtiği hatların dışında ya da alçakta durur.
fn dress_world(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, images: &mut Assets<Image>, kit: &mut Kit) {
    let mat = |m: &mut Assets<StandardMaterial>, c: Color, r: f32, metal: f32| m.add(StandardMaterial { base_color: c, perceptual_roughness: r, metallic: metal, ..default() });
    let iron = mat(materials, Color::srgb(0.13, 0.13, 0.14), 0.5, 0.6);
    let hazard = mat(materials, Color::srgb(0.95, 0.75, 0.1), 0.6, 0.0);
    let crane_m = mat(materials, Color::srgb(0.93, 0.62, 0.1), 0.55, 0.3);
    let cable = mat(materials, Color::srgb(0.08, 0.08, 0.08), 0.4, 0.7);
    let hull = mat(materials, Color::srgb(0.1, 0.13, 0.2), 0.6, 0.2);
    let hull_red = mat(materials, Color::srgb(0.55, 0.1, 0.08), 0.7, 0.1);
    let deck_white = mat(materials, Color::srgb(0.88, 0.88, 0.86), 0.7, 0.0);
    let dark_glass = mat(materials, Color::srgb(0.05, 0.07, 0.1), 0.1, 0.3);
    let pipe = mat(materials, Color::srgb(0.42, 0.44, 0.46), 0.45, 0.7);
    let pole = mat(materials, Color::srgb(0.25, 0.26, 0.28), 0.45, 0.6);
    let mut b = Batch::default();

    // babalar (rıhtım kenarı): döküm gövde + şapka, sarı bant
    for i in 0..20 {
        let z = 44.0 - i as f32 * 5.2;
        let c = Vec3::new(30.2, 0.0, z);
        b.cyl(&iron, c + Vec3::Y * 0.3, 0.17, 0.6, Quat::IDENTITY);
        b.add(&iron, ell(Vec3::new(0.23, 0.09, 0.23), 12).translated_by(c + Vec3::Y * 0.62));
        b.cyl(&hazard, c + Vec3::Y * 0.12, 0.175, 0.1, Quat::IDENTITY);
    }
    for i in 0..13 {
        let x = -33.0 + i as f32 * 5.2;
        let c = Vec3::new(x, 0.0, -58.2);
        b.cyl(&iron, c + Vec3::Y * 0.3, 0.17, 0.6, Quat::IDENTITY);
        b.add(&iron, ell(Vec3::new(0.23, 0.09, 0.23), 12).translated_by(c + Vec3::Y * 0.62));
        b.cyl(&hazard, c + Vec3::Y * 0.12, 0.175, 0.1, Quat::IDENTITY);
    }

    // gemi silueti (rıhtımın ucunda, koridorun sonunda görünür)
    let ship = Vec3::new(-4.0, 0.0, -80.0);
    b.cube(&hull_red, ship + Vec3::new(0.0, 0.3, 0.0), Vec3::new(72.0, 1.6, 12.2));
    b.cube(&hull, ship + Vec3::new(0.0, 3.6, 0.0), Vec3::new(72.0, 5.0, 12.0));
    // pruva: daralan uç
    b.cube_rot(&hull, ship + Vec3::new(37.5, 3.6, 0.0), Vec3::new(8.0, 5.0, 8.4), Quat::from_rotation_y(FRAC_PI_4));
    b.cube_rot(&hull_red, ship + Vec3::new(37.5, 0.3, 0.0), Vec3::new(8.0, 1.6, 8.6), Quat::from_rotation_y(FRAC_PI_4));
    b.cube(&deck_white, ship + Vec3::new(0.0, 6.15, 0.0), Vec3::new(72.0, 0.1, 12.1));
    // köprü üstü yapısı + baca
    let bridge = ship + Vec3::new(-28.0, 0.0, 0.0);
    b.cube(&deck_white, bridge + Vec3::new(0.0, 10.0, 0.0), Vec3::new(8.0, 8.0, 11.0));
    b.cube(&deck_white, bridge + Vec3::new(0.5, 14.6, 0.0), Vec3::new(6.0, 1.2, 14.0));
    for y in [8.0f32, 10.5, 13.0] {
        b.cube(&dark_glass, bridge + Vec3::new(4.02, y, 0.0), Vec3::new(0.05, 0.8, 10.0));
    }
    b.cyl(&hull_red, bridge + Vec3::new(-2.5, 17.5, 0.0), 1.5, 5.0, Quat::IDENTITY);
    b.cyl(&hull, bridge + Vec3::new(-2.5, 20.3, 0.0), 1.52, 0.8, Quat::IDENTITY);
    b.beam(&cable, bridge + Vec3::new(0.0, 15.2, 0.0), bridge + Vec3::new(0.0, 21.0, 0.0), 0.08);
    let (deck_body, _) = kit.mats(materials, Color::srgb(0.75, 0.16, 0.12));
    let mut deck = Batch::default();
    let cols = [Color::srgb(0.75, 0.16, 0.12), Color::srgb(0.12, 0.32, 0.65), Color::srgb(0.18, 0.52, 0.3), Color::srgb(0.9, 0.48, 0.1), Color::srgb(0.55, 0.57, 0.6)];
    let deck_mats: Vec<_> = cols.iter().map(|c| kit.mats(materials, *c).0).collect();
    let _ = deck_body;
    for i in 0..9 {
        for row in 0..3 {
            for lvl in 0..(2 + (i + row) % 2) {
                let c = ship + Vec3::new(-18.0 + i as f32 * 6.4, 6.2 + 1.3 + lvl as f32 * 2.6, -3.6 + row as f32 * 3.6);
                let mi = (i * 3 + row * 2 + lvl) % deck_mats.len();
                deck.add(&deck_mats[mi], tiled_box(Vec3::new(6.0, 2.55, 2.4), 2.6, c).translated_by(c));
            }
        }
    }
    deck.spawn(commands, meshes, true);

    // vinçler: ayaklar, çapraz kirişler, makine dairesi, araba, halat ve kanca
    for (x, z) in [(20.0f32, 6.0f32), (24.0, -30.0)] {
        for (dx, dz) in [(-1.5, -1.5), (1.5, -1.5), (-1.5, 1.5), (1.5, 1.5)] {
            b.cube(&crane_m, Vec3::new(x + dx, 9.0, z + dz), Vec3::new(0.4, 18.0, 0.4));
        }
        for y0 in [0.5f32, 6.5, 12.5] {
            for (a, c) in [((-1.5, -1.5), (1.5, -1.5)), ((-1.5, 1.5), (1.5, 1.5)), ((-1.5, -1.5), (-1.5, 1.5)), ((1.5, -1.5), (1.5, 1.5))] {
                let pa = Vec3::new(x + a.0, y0, z + a.1);
                let pc = Vec3::new(x + c.0, y0 + 5.5, z + c.1);
                b.beam(&crane_m, pa, pc, 0.07);
                b.beam(&crane_m, Vec3::new(pa.x, y0 + 5.5, pa.z), Vec3::new(pc.x, y0 + 5.5, pc.z), 0.1);
            }
        }
        b.cube(&crane_m, Vec3::new(x - 6.0, 18.5, z), Vec3::new(22.0, 1.0, 1.2));
        b.cube(&deck_white, Vec3::new(x + 1.0, 20.0, z), Vec3::new(3.4, 2.2, 3.0));
        b.cube(&dark_glass, Vec3::new(x - 0.72, 20.2, z), Vec3::new(0.05, 1.0, 2.4));
        let trolley = Vec3::new(x - 12.0, 17.7, z);
        b.cube(&iron, trolley, Vec3::new(1.6, 0.6, 1.6));
        for s in [-0.4f32, 0.4] {
            b.beam(&cable, trolley + Vec3::new(s, -0.3, 0.0), Vec3::new(trolley.x + s * 0.6, 9.6, z), 0.025);
        }
        b.cube(&hazard, Vec3::new(trolley.x, 9.3, z), Vec3::new(1.4, 0.6, 0.8));
        b.cube(&iron, Vec3::new(trolley.x, 8.75, z), Vec3::new(0.25, 0.5, 0.25));
    }

    // depo A önünde borular (yüksekte, kapılardan uzak) ve çatı kenarı
    b.cyl(&pipe, Vec3::new(-6.0, 7.35, 1.2), 0.09, 17.6, Quat::from_rotation_z(FRAC_PI_2));
    for x in [-14.6f32, -9.6] {
        b.cyl(&pipe, Vec3::new(x, 3.7, 1.14), 0.07, 7.3, Quat::IDENTITY);
        b.cyl(&pipe, Vec3::new(x, 0.08, 1.28), 0.07, 0.3, Quat::from_rotation_x(FRAC_PI_2));
    }
    for x in [-14.0f32, -10.5, -7.0, -0.5] {
        b.cube(&iron, Vec3::new(x, 7.35, 1.12), Vec3::new(0.08, 0.25, 0.2));
    }

    // paletler ve küçük yığınlar (alçak: görüş hattını kesmez)
    let wood = materials.add(StandardMaterial { base_color: Color::srgb(0.6, 0.45, 0.28), perceptual_roughness: 0.9, ..default() });
    let wood_d = materials.add(StandardMaterial { base_color: Color::srgb(0.38, 0.27, 0.16), perceptual_roughness: 0.9, ..default() });
    for (p, n, rot) in [(Vec3::new(-14.0, 0.0, 5.0), 4, 0.1f32), (Vec3::new(-12.6, 0.0, 6.4), 2, -0.3), (Vec3::new(-15.2, 0.0, -24.0), 3, 0.2), (Vec3::new(18.5, 0.0, -14.0), 5, 0.0), (Vec3::new(-19.0, 0.0, -44.0), 4, 0.4)] {
        let q = Quat::from_rotation_y(rot);
        for k in 0..n {
            let y = 0.07 + k as f32 * 0.15;
            for s in [-0.45f32, 0.0, 0.45] {
                b.cube_rot(&wood_d, p + q * Vec3::new(s, y - 0.03, 0.0), Vec3::new(0.12, 0.08, 1.0), q);
            }
            for t in [-0.42f32, -0.21, 0.0, 0.21, 0.42] {
                b.cube_rot(&wood, p + q * Vec3::new(0.0, y + 0.04, t), Vec3::new(1.2, 0.025, 0.14), q);
            }
        }
    }

    // lamba direkleri: yuvarlak direk + kavisli kol + lamba başlığı (kurşun kutusu aynı kalır)
    let lamp = materials.add(StandardMaterial { base_color: Color::srgb(1.0, 0.96, 0.8), emissive: LinearRgba::rgb(6.0, 5.4, 3.5), ..default() });
    for z in [18.0f32, 6.0, -10.0, -22.0] {
        commands.spawn((Transform::from_xyz(-2.6, 3.0, z), Visibility::default(), Collider { half: Vec3::new(0.1, 3.0, 0.1) }));
        b.cyl(&pole, Vec3::new(-2.6, 3.0, z), 0.085, 6.0, Quat::IDENTITY);
        b.cyl(&pole, Vec3::new(-2.6, 0.25, z), 0.14, 0.5, Quat::IDENTITY);
        b.beam(&pole, Vec3::new(-2.6, 5.7, z), Vec3::new(-2.1, 6.1, z), 0.05);
        b.beam(&pole, Vec3::new(-2.1, 6.1, z), Vec3::new(-1.5, 6.05, z), 0.05);
        b.add(&pole, ell(Vec3::new(0.28, 0.08, 0.18), 12).translated_by(Vec3::new(-1.5, 6.0, z)));
        b.cube(&lamp, Vec3::new(-1.5, 5.93, z), Vec3::new(0.38, 0.03, 0.22));
    }
    b.spawn(commands, meshes, true);

    // su birikintileri: koyu, çok parlak lekeler (güneşi yansıtır)
    let puddle = materials.add(StandardMaterial { base_color: Color::srgb(0.12, 0.13, 0.14), perceptual_roughness: 0.04, reflectance: 0.7, ..default() });
    let mut pb = Batch::default();
    for (x, z, r, a) in [(2.2f32, 10.5f32, 1.3f32, 0.3f32), (-4.5, 8.5, 0.9, 1.1), (5.2, -5.0, 1.1, 0.4), (7.4, -11.5, 0.8, 2.0), (-1.5, -21.0, 1.4, 0.9), (-6.0, -21.5, 0.7, 0.2), (1.0, 24.0, 1.6, 1.4)] {
        for (dx, dz, k) in [(0.0f32, 0.0f32, 1.0f32), (r * 0.6, r * 0.3, 0.6), (-r * 0.5, r * 0.4, 0.5)] {
            let m = Cylinder::new(1.0, 0.004).mesh().resolution(24).build().scaled_by(Vec3::new(r * k, 1.0, r * k * 0.6)).rotated_by(Quat::from_rotation_y(a)).translated_by(Vec3::new(x + dx, 0.004, z + dz));
            pb.add(&puddle, m);
        }
    }
    pb.spawn(commands, meshes, false);

    // tabelalar (uydurma isimler)
    spawn_sign(commands, meshes, materials, images, "KARAVEL LOGISTICS", [245, 240, 225, 255], [24, 52, 96, 255], Vec3::new(-6.0, 6.55, 1.08), Vec3::Z, 0.9);
    spawn_sign(commands, meshes, materials, images, "PIER 7", [30, 30, 30, 255], [240, 196, 40, 255], Vec3::new(-6.5, 5.6, -34.42), Vec3::Z, 1.0);
    spawn_sign(commands, meshes, materials, images, "WAREHOUSE 4", [240, 240, 235, 255], [150, 40, 30, 255], Vec3::new(18.96, 9.4, -20.0), Vec3::NEG_X, 0.9);
    spawn_sign(commands, meshes, materials, images, "HOTEL MARIN", [250, 235, 200, 255], [40, 40, 44, 255], Vec3::new(-16.9, 12.75, 10.0), Vec3::X, 1.2);
}

/// Ekranın sağ altındaki altıpatlar (kameraya bağlı). Silindir her atışta 60° döner.
fn spawn_view_gun(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, art: &Art, cam: Entity) {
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

/// Modern arayüz için yazı tipi (Rajdhani, OFL lisanslı).
#[derive(Resource, Clone)]
struct UiFont(Handle<Font>);

#[derive(Component)]
struct CrossLine(u8); // 0 üst, 1 alt, 2 sol, 3 sağ
#[derive(Component)]
struct CrossDot;
#[derive(Component)]
struct HitMark(u8);
#[derive(Component)]
struct AreaText;
#[derive(Component)]
struct HealthSeg(i32);
#[derive(Component)]
struct HealthText;
#[derive(Component)]
struct AmmoText;
#[derive(Component)]
struct CartTip(u32);
#[derive(Component)]
struct CartCase(u32);
#[derive(Component)]
struct ReloadBar;
#[derive(Component)]
struct ReloadBox;
#[derive(Component)]
struct DamageEdge(u8, f32); // kenar, katman gücü

const HUD_WHITE: Color = Color::srgba(0.96, 0.97, 1.0, 0.95);
const PANEL: Color = Color::srgba(0.03, 0.04, 0.06, 0.55);
const ACCENT: Color = Color::srgb(1.0, 0.72, 0.18);

fn text(font: &Handle<Font>, s: &str, size: f32, color: Color) -> (Text, TextFont, TextColor, TextShadow) {
    (
        Text::new(s),
        TextFont { font: font.clone(), font_size: size, ..default() },
        TextColor(color),
        TextShadow { offset: Vec2::splat(1.5), color: Color::srgba(0.0, 0.0, 0.0, 0.6) },
    )
}

fn spawn_ui(commands: &mut Commands, font: &Handle<Font>) {
    // hasar: ekran kenarlarından içe doğru kırmızı (katmanlı, yumuşak geçiş)
    for side in 0..4u8 {
        for (k, size) in [(0.5f32, 4.0f32), (0.3, 9.0), (0.18, 16.0)] {
            let mut node = Node { position_type: PositionType::Absolute, ..default() };
            match side {
                0 => { node.left = Val::Px(0.0); node.top = Val::Px(0.0); node.bottom = Val::Px(0.0); node.width = Val::Percent(size); }
                1 => { node.right = Val::Px(0.0); node.top = Val::Px(0.0); node.bottom = Val::Px(0.0); node.width = Val::Percent(size); }
                2 => { node.top = Val::Px(0.0); node.left = Val::Px(0.0); node.right = Val::Px(0.0); node.height = Val::Percent(size); }
                _ => { node.bottom = Val::Px(0.0); node.left = Val::Px(0.0); node.right = Val::Px(0.0); node.height = Val::Percent(size); }
            }
            commands.spawn((DamageEdge(side, k), node, BackgroundColor(Color::srgba(0.8, 0.0, 0.0, 0.0)), GlobalZIndex(5)));
        }
    }

    // --- sol üst: skor
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(18.0),
                left: Val::Px(22.0),
                flex_direction: FlexDirection::Column,
                padding: UiRect::axes(Val::Px(14.0), Val::Px(6.0)),
                border: UiRect::left(Val::Px(3.0)),
                ..default()
            },
            BackgroundColor(PANEL),
            BorderColor(ACCENT),
            GlobalZIndex(10),
        ))
        .with_children(|p| {
            p.spawn(text(font, "SCORE", 15.0, Color::srgba(1.0, 1.0, 1.0, 0.6)));
            p.spawn((ScoreText, text(font, "0", 38.0, HUD_WHITE)));
        });

    // --- üst orta: alan
    commands
        .spawn((
            Node { position_type: PositionType::Absolute, top: Val::Px(18.0), width: Val::Percent(100.0), justify_content: JustifyContent::Center, ..default() },
            GlobalZIndex(10),
        ))
        .with_children(|p| {
            p.spawn((
                Node { padding: UiRect::axes(Val::Px(16.0), Val::Px(4.0)), ..default() },
                BackgroundColor(PANEL),
                BorderRadius::all(Val::Px(3.0)),
            ))
            .with_children(|p| {
                p.spawn((AreaText, text(font, "", 20.0, HUD_WHITE)));
            });
        });

    // --- sol alt: can (bölmeli çubuk)
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(26.0),
                left: Val::Px(22.0),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(Val::Px(12.0)),
                row_gap: Val::Px(6.0),
                border: UiRect::left(Val::Px(3.0)),
                ..default()
            },
            BackgroundColor(PANEL),
            BorderColor(Color::srgb(0.35, 0.9, 0.5)),
            GlobalZIndex(10),
        ))
        .with_children(|p| {
            p.spawn(Node { column_gap: Val::Px(10.0), align_items: AlignItems::Baseline, ..default() }).with_children(|p| {
                p.spawn(text(font, "HEALTH", 15.0, Color::srgba(1.0, 1.0, 1.0, 0.6)));
                p.spawn((HealthText, text(font, "100", 26.0, HUD_WHITE)));
            });
            p.spawn(Node { column_gap: Val::Px(4.0), ..default() }).with_children(|p| {
                for i in 0..START_LIVES {
                    p.spawn((
                        HealthSeg(i),
                        Node { width: Val::Px(38.0), height: Val::Px(9.0), ..default() },
                        BackgroundColor(Color::srgb(0.35, 0.9, 0.5)),
                        BorderRadius::all(Val::Px(1.5)),
                    ));
                }
            });
        });

    // --- sağ alt: silah ve mermiler (gerçekçi fişek ikonları)
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(26.0),
                right: Val::Px(22.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexEnd,
                padding: UiRect::all(Val::Px(12.0)),
                row_gap: Val::Px(6.0),
                border: UiRect::right(Val::Px(3.0)),
                ..default()
            },
            BackgroundColor(PANEL),
            BorderColor(ACCENT),
            GlobalZIndex(10),
        ))
        .with_children(|p| {
            p.spawn(Node { column_gap: Val::Px(8.0), align_items: AlignItems::Baseline, ..default() }).with_children(|p| {
                p.spawn((AmmoText, text(font, "6", 52.0, HUD_WHITE)));
                p.spawn(text(font, "/ 6", 22.0, Color::srgba(1.0, 1.0, 1.0, 0.55)));
            });
            p.spawn(Node { column_gap: Val::Px(5.0), align_items: AlignItems::FlexEnd, ..default() }).with_children(|p| {
                for i in 0..MAX_AMMO {
                    p.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, ..default() }).with_children(|c| {
                        // kurşun ucu (bakır, yuvarlak)
                        c.spawn((
                            CartTip(i),
                            Node { width: Val::Px(11.0), height: Val::Px(11.0), ..default() },
                            BackgroundColor(Color::srgb(0.78, 0.45, 0.25)),
                            BorderRadius::top(Val::Px(5.5)),
                        ));
                        // pirinç kovan + dip
                        c.spawn((
                            CartCase(i),
                            Node { width: Val::Px(13.0), height: Val::Px(30.0), border: UiRect::bottom(Val::Px(4.0)), ..default() },
                            BackgroundColor(Color::srgb(0.88, 0.7, 0.32)),
                            BorderColor(Color::srgb(0.62, 0.46, 0.18)),
                        ));
                    });
                }
            });
            p.spawn(text(font, "SIX SHOOTER  .357", 14.0, Color::srgba(1.0, 1.0, 1.0, 0.55)));
        });

    // --- şarjör uyarısı + ilerleme çubuğu (nişangâhın altında)
    commands
        .spawn((
            ReloadBox,
            Node {
                position_type: PositionType::Absolute,
                top: Val::Percent(58.0),
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(4.0),
                ..default()
            },
            Visibility::Hidden,
            GlobalZIndex(12),
        ))
        .with_children(|p| {
            p.spawn((ReloadText, text(font, "RELOADING", 18.0, HUD_WHITE)));
            p.spawn((Node { width: Val::Px(120.0), height: Val::Px(4.0), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.2))))
                .with_children(|b| {
                    b.spawn((ReloadBar, Node { width: Val::Percent(0.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(ACCENT)));
                });
        });

    // --- orta: bildirim yazıları
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                top: Val::Percent(24.0),
                justify_content: JustifyContent::Center,
                ..default()
            },
            GlobalZIndex(10),
        ))
        .with_children(|p| {
            p.spawn((
                BannerText,
                Text::new(""),
                TextFont { font: font.clone(), font_size: 60.0, ..default() },
                TextColor(Color::srgb(1.0, 0.85, 0.35)),
                TextShadow { offset: Vec2::splat(3.0), color: Color::srgba(0.0, 0.0, 0.0, 0.7) },
                TextLayout::new_with_justify(JustifyText::Center),
            ));
        });

    // --- nişangâh: 4 çizgi + nokta (atışta açılır), isabet işareti
    for i in 0..4u8 {
        commands.spawn((
            CrossLine(i),
            Node { position_type: PositionType::Absolute, width: Val::Px(2.0), height: Val::Px(2.0), ..default() },
            BackgroundColor(HUD_WHITE),
            Outline { width: Val::Px(1.0), offset: Val::Px(0.0), color: Color::srgba(0.0, 0.0, 0.0, 0.6) },
            GlobalZIndex(20),
        ));
        commands.spawn((
            HitMark(i),
            Node { position_type: PositionType::Absolute, width: Val::Px(4.0), height: Val::Px(4.0), ..default() },
            BackgroundColor(HUD_WHITE),
            Visibility::Hidden,
            GlobalZIndex(21),
        ));
    }
    commands.spawn((
        CrossDot,
        Crosshair,
        Node { position_type: PositionType::Absolute, width: Val::Px(4.0), height: Val::Px(4.0), ..default() },
        BackgroundColor(HUD_WHITE),
        BorderRadius::MAX,
        Outline { width: Val::Px(1.0), offset: Val::Px(0.0), color: Color::srgba(0.0, 0.0, 0.0, 0.6) },
        GlobalZIndex(20),
    ));
}

// ================================================================ polygon characters

fn piece(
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
fn piece_rot(commands: &mut Commands, parent: Entity, mesh: &Handle<Mesh>, mat: &Handle<StandardMaterial>, pos: Vec3, rot: Quat) -> Entity {
    let id = piece(commands, parent, mesh, mat, pos, None);
    commands.entity(id).insert(Transform::from_translation(pos).with_rotation(rot));
    id
}

fn joint(commands: &mut Commands, parent: Entity, pos: Vec3) -> Entity {
    let id = commands.spawn((Transform::from_translation(pos), Visibility::default())).id();
    commands.entity(parent).add_child(id);
    id
}

/// Vücut ölçüleri (metre). Ayak tabanı = 0.
const HIPS_Y: f32 = 0.92;
const SHOULDER: Vec3 = Vec3::new(0.215, 0.5, 0.0); // gövdeye göre (sağ omuz; sol için x eksi)
const UPPER_ARM: f32 = 0.28;
const FOREARM: f32 = 0.25;
const NECK_Y: f32 = 0.56;

/// Elipsoit: küre meshi eksenlere göre ölçeklenir (normaller düzgün kalır).
fn ell(r: Vec3, sectors: u32) -> Mesh {
    Sphere::new(1.0).mesh().uv(sectors, (sectors * 2 / 3).max(6)).scaled_by(r)
}

/// Sivrilen kapsül (kol, bacak, gövde): üstte `top`, altta `bot` kalınlık çarpanı.
fn taper(r: f32, len: f32, sx: f32, sz: f32, bot: f32, top: f32) -> Mesh {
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

fn body_meshes(meshes: &mut Assets<Mesh>) -> BodyMeshes {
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
fn pistol_mesh() -> Mesh {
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

fn spawn_actor(commands: &mut Commands, art: &Art, p: &Placed, stop: usize, ambush: bool) -> Entity {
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

// ================================================================ rail camera

fn bezier(a: Vec3, b: Vec3, c: Vec3, t: f32) -> Vec3 {
    let u = 1.0 - t;
    a * (u * u) + b * (2.0 * u * t) + c * (t * t)
}

/// Yol boyunca ilerleme: başta ve sonda sinüs rampayla hızlanıp yavaşlar, ortada sabit hız.
/// (Hız sıfırdan başlar ve sıfırda biter, ivme sıçramaz.)
fn travel(t: f32, r: f32) -> f32 {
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
fn bezier_arc(a: Vec3, b: Vec3, c: Vec3, s: f32) -> Vec3 {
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

const RAMP: f32 = 0.28;

fn camera_rail(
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
            let threats: Vec<Vec3> = actors
                .iter()
                .filter(|(a, _)| a.kind == Kind::Enemy && matches!(a.state, State::Aiming | State::Firing | State::Ready))
                .map(|(_, t)| t.translation)
                .collect();
            let want = if threats.is_empty() {
                base_rot
            } else {
                let focus = threats.iter().copied().sum::<Vec3>() / threats.len() as f32 + Vec3::Y * 1.2;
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
fn check_stop_clear(mut commands: Commands, mut game: ResMut<Game>, actors: Query<(Entity, &Actor)>) {
    if game.phase != Phase::Playing || game.moving || game.arrived_for < 0.6 {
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

// ================================================================ actor logic

#[allow(clippy::too_many_arguments)]
fn actor_ai(
    mut commands: Commands,
    mut game: ResMut<Game>,
    mut bot: ResMut<Bot>,
    walls: Res<Walls>,
    sfx: Option<Res<Sfx>>,
    mut actors: Query<(Entity, &mut Actor, &mut Transform, &mut Visibility)>,
    cam: Query<&Transform, (With<Camera3d>, Without<Actor>)>,
    time: Res<Time>,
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
    for (entity, mut a, mut tf, mut vis) in &mut actors {
        a.t += dt;
        a.life += dt;
        let phase = entity.index() as f32 * 0.77;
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
                            if free && actor_visible(&walls, cam, cand) {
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
                if a.kind == Kind::Enemy && a.t >= 0.25 && seen && shooters < MAX_SHOOTERS[game.stop.min(3)] {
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

fn ease_out(k: f32) -> f32 {
    1.0 - (1.0 - k) * (1.0 - k)
}

/// İki kemikli IK (omuz -> dirsek -> bilek). Kemikler dinlenmede -Y yönünde.
/// Dönüş: (omuz dönüşü, dirsek dönüşü). `pole`: dirseğin bakacağı yön.
fn ik2(shoulder: Vec3, target: Vec3, a: f32, b: f32, pole: Vec3) -> (Quat, Quat) {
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
fn arm_to(pose: &mut Pose, side: usize, target: Vec3, pole: Vec3, aim: Option<Vec3>) {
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
fn walk_legs(pose: &mut Pose, phase: f32, amount: f32) {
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
fn animate_rigs(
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

/// Virtua Cop kilit çemberi: düşmanın etrafında küçülür, yeşil -> sarı -> kırmızı.
fn draw_lockon(mut gizmos: Gizmos, cam: Query<&GlobalTransform, With<Camera3d>>, actors: Query<(&Actor, &Transform)>) {
    let Ok(cam) = cam.single() else { return };
    let rot = cam.compute_transform().rotation;
    for (a, tf) in &actors {
        if a.kind != Kind::Enemy || !matches!(a.state, State::Aiming | State::Firing) {
            continue;
        }
        let k = if a.state == State::Firing { 1.0 } else { (a.t / a.fire_time).clamp(0.0, 1.0) };
        let color = if k < 0.45 {
            Color::srgb(0.2, 1.0, 0.3)
        } else if k < 0.8 {
            Color::srgb(1.0, 0.9, 0.1)
        } else {
            Color::srgb(1.0, 0.15, 0.1)
        };
        let center = tf.translation + Vec3::Y * 1.2 + (cam.translation() - tf.translation).normalize() * 0.4;
        // modern hedef köşeleri: daralarak kilitlenir, son anda ince bir halka da çıkar
        let r = 0.95 - k * 0.45;
        let right = rot * Vec3::X;
        let up = rot * Vec3::Y;
        let arm = r * 0.35;
        for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let corner = center + right * (sx * r) + up * (sy * r * 1.25);
            gizmos.line(corner, corner - right * (sx * arm), color);
            gizmos.line(corner, corner - up * (sy * arm), color);
        }
        if k > 0.75 {
            gizmos.circle(Isometry3d::new(center, rot), r * 0.35, color);
        }
    }
}

// ================================================================ shooting

fn ray_aabb(o: Vec3, d: Vec3, c: Vec3, h: Vec3) -> Option<(f32, Vec3)> {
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

fn popup(commands: &mut Commands, at: Vec2, text: &str, color: Color) {
    commands.spawn((
        Popup { vy: -70.0 },
        Lifetime(0.8),
        Text::new(text),
        TextFont { font_size: 24.0, ..default() },
        TextColor(color),
        TextShadow::default(),
        Node { position_type: PositionType::Absolute, left: Val::Px(at.x + 18.0), top: Val::Px(at.y - 30.0), ..default() },
        GlobalZIndex(15),
    ));
}

fn reload_tick(mut commands: Commands, mut game: ResMut<Game>, sfx: Option<Res<Sfx>>, time: Res<Time>) {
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
}

#[allow(clippy::too_many_arguments)]
fn shoot(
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
        play(&mut commands, &sfx.click, 0.8, 1.0); // boş tetik
        play(&mut commands, &sfx.reload_open, 0.8, 1.0);
        game.start_reload();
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

    match (best, wall) {
        (Some((t, owner, zone, part_pos)), w) if w.is_none_or(|(wt, _)| t < wt + 0.2) => {
            let hit_point = o + d * t;
            spawn_tracer(&mut commands, &art, muzzle_pos, hit_point, 260.0);
            spawn_sparks(&mut commands, &art, hit_point - d * 0.08, -d, 5, 3.0, now);
            // vuruş parlaması + kumaş tozu
            commands.spawn((Mesh3d(art.flash.clone()), MeshMaterial3d(art.flash_m.clone()), Transform::from_translation(hit_point - d * 0.1).with_scale(Vec3::splat(0.7)), Lifetime(0.04), NotShadowCaster));
            spawn_puff(&mut commands, &art, hit_point - d * 0.12, -d * 0.6 + Vec3::Y * 0.2, 0.5, (0.08, 0.35), true, 0.35, now + 4.0);
            let Ok(mut a) = actors.get_mut(owner) else { return };
            play(&mut commands, &sfx.hit, 0.9, 0.9 + jitter(now + 1.0) * 0.2);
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
                            let quick = if a.state == State::Aiming { 1.0 - (a.t / a.fire_time).clamp(0.0, 1.0) } else { 0.5 };
                            let pts = 100 + (quick * 300.0) as i32 / 100 * 100;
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

// ================================================================ effects & HUD

fn flying(mut q: Query<(&mut Transform, &mut Flying)>, time: Res<Time>) {
    let dt = time.delta_secs();
    for (mut tf, mut f) in &mut q {
        f.vel.y -= 14.0 * dt;
        tf.translation += f.vel * dt;
        if f.spin == Vec3::ZERO {
            // kıvılcım: gidiş yönüne uzanır
            if let Some(dir) = f.vel.try_normalize() {
                tf.rotation = Quat::from_rotation_arc(Vec3::Z, dir);
            }
        } else {
            let s = f.spin * dt;
            tf.rotate(Quat::from_euler(EulerRot::XYZ, s.x, s.y, s.z));
        }
    }
}

fn lifetimes(mut commands: Commands, mut q: Query<(Entity, &mut Lifetime)>, time: Res<Time>) {
    for (e, mut l) in &mut q {
        l.0 -= time.delta_secs();
        if l.0 <= 0.0 {
            commands.entity(e).despawn();
        }
    }
}

fn popups(mut q: Query<(&mut Node, &Popup)>, mut fresh: Query<&mut TextFont, Added<Popup>>, font: Option<Res<UiFont>>, time: Res<Time>) {
    if let Some(font) = font {
        for mut f in &mut fresh {
            f.font = font.0.clone();
            f.font_size = 26.0;
        }
    }
    for (mut node, p) in &mut q {
        if let Val::Px(top) = node.top {
            node.top = Val::Px(top + p.vy * time.delta_secs());
        }
    }
}

/// Modern nişangâh: 4 çizgi + nokta, atışta ve hareket ederken açılır, düşmanın üstündeyken kırmızı olur.
/// Vuruşta çapraz isabet işareti (öldürünce kırmızı).
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn follow_crosshair(
    windows: Query<&Window, With<PrimaryWindow>>,
    mut game: ResMut<Game>,
    bot: Res<Bot>,
    time: Res<Time>,
    cam: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    parts: Query<(&Part, &GlobalTransform)>,
    actors: Query<&Actor>,
    mut lines: Query<(&CrossLine, &mut Node, &mut BackgroundColor), (Without<CrossDot>, Without<HitMark>)>,
    mut dot: Query<(&mut Node, &mut BackgroundColor), (With<CrossDot>, Without<CrossLine>, Without<HitMark>)>,
    mut marks: Query<(&HitMark, &mut Node, &mut BackgroundColor, &mut Visibility), (Without<CrossLine>, Without<CrossDot>)>,
) {
    let Ok(window) = windows.single() else { return };
    let cursor = if bot.on { Some(bot.cursor) } else { window.cursor_position() };
    let Some(c) = cursor else { return };
    // imleç bir düşmanın üstünde mi?
    let mut over_enemy = false;
    if let Ok((camera, cam_gt)) = cam.single() {
        if let Ok(ray) = camera.viewport_to_world(cam_gt, c) {
            let d: Vec3 = *ray.direction;
            over_enemy = parts.iter().any(|(part, gt)| {
                actors.get(part.owner).is_ok_and(|a| a.kind == Kind::Enemy && !matches!(a.state, State::Dying | State::Surrender | State::Wait))
                    && {
                        let inv = gt.affine().inverse();
                        ray_aabb(inv.transform_point3(ray.origin), inv.transform_vector3(d), Vec3::ZERO, part.half).is_some()
                    }
            });
        }
    }
    let k = (game.recoil / 0.09).clamp(0.0, 1.0);
    let busy = game.reload_t > 0.0 || game.ammo == 0;
    let spread = 7.0 + k * 12.0 + if game.moving { 3.0 } else { 0.0 } + if busy { 6.0 } else { 0.0 };
    let len = 9.0;
    let color = if busy {
        Color::srgba(0.7, 0.7, 0.7, 0.5)
    } else if over_enemy {
        Color::srgb(1.0, 0.25, 0.2)
    } else {
        HUD_WHITE
    };
    for (l, mut n, mut bg) in &mut lines {
        let (x, y, w, h) = match l.0 {
            0 => (c.x - 1.0, c.y - spread - len, 2.0, len),
            1 => (c.x - 1.0, c.y + spread, 2.0, len),
            2 => (c.x - spread - len, c.y - 1.0, len, 2.0),
            _ => (c.x + spread, c.y - 1.0, len, 2.0),
        };
        n.left = Val::Px(x);
        n.top = Val::Px(y);
        n.width = Val::Px(w);
        n.height = Val::Px(h);
        bg.0 = color;
    }
    if let Ok((mut n, mut bg)) = dot.single_mut() {
        n.left = Val::Px(c.x - 2.0);
        n.top = Val::Px(c.y - 2.0);
        bg.0 = color;
    }
    // isabet işareti
    if game.hitmark > 0.0 {
        game.hitmark -= time.delta_secs();
    }
    let show = game.hitmark > 0.0;
    let grow = (1.0 - (game.hitmark / 0.25).clamp(0.0, 1.0)) * 5.0;
    let mark_color = if game.killmark { Color::srgb(1.0, 0.2, 0.15) } else { HUD_WHITE };
    for (m, mut n, mut bg, mut v) in &mut marks {
        *v = if show { Visibility::Visible } else { Visibility::Hidden };
        let (sx, sy) = match m.0 {
            0 => (-1.0, -1.0),
            1 => (1.0, -1.0),
            2 => (-1.0, 1.0),
            _ => (1.0, 1.0),
        };
        for (i, off) in [8.0 + grow].iter().enumerate() {
            let _ = i;
            n.left = Val::Px(c.x + sx * off - 2.0);
            n.top = Val::Px(c.y + sy * off - 2.0);
        }
        bg.0 = mark_color;
    }
}

/// Tabancanın yumuşak hareket durumu (yaylı geri tepme, gecikmeli nişan, salınım).
#[derive(Default)]
struct GunMotion {
    aim: Quat,
    offset: Vec3,
    kick: f32,
    kick_vel: f32,
    last_shots: u32,
    ejected: bool,
    t: f32,
}

fn smooth(rate: f32, dt: f32) -> f32 {
    1.0 - (-rate * dt).exp()
}

fn ease_in_out(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Altıpatlar: nişangâhı gecikmeyle takip eder, nefes alır gibi salınır, yaylı geri teper,
/// her atışta silindir 60° döner. Şarjörde silah kalkar, silindir açılır, boş kovanlar düşer.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn view_gun(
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

    let mut pos = base + st.offset + sway + walk + Vec3::new(0.0, st.kick * 0.03, st.kick * 0.09);
    let mut rot = st.aim * Quat::from_rotation_x(st.kick * 0.55) * Quat::from_rotation_z(-st.kick * 0.08);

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

fn hud_score(game: Res<Game>, mut score: Query<&mut Text, (With<ScoreText>, Without<AreaText>)>, mut area: Query<&mut Text, (With<AreaText>, Without<ScoreText>)>) {
    if let Ok(mut t) = score.single_mut() {
        let v = game.score.max(0);
        // binlik ayraçlı skor: 12,400
        let raw = v.to_string();
        let mut out = String::new();
        for (i, ch) in raw.chars().enumerate() {
            if i > 0 && (raw.len() - i) % 3 == 0 {
                out.push(',');
            }
            out.push(ch);
        }
        if t.0 != out {
            t.0 = out;
        }
    }
    if let Ok(mut t) = area.single_mut() {
        let s = format!("HARBOR   AREA {} / {}", game.stop + 1, STOPS.len());
        if t.0 != s {
            t.0 = s;
        }
    }
}

fn hud_banner(mut game: ResMut<Game>, time: Res<Time>, mut q: Query<&mut Text, With<BannerText>>) {
    let Ok(mut text) = q.single_mut() else { return };
    if game.banner_t > 0.0 {
        game.banner_t -= time.delta_secs();
        if text.0 != game.banner {
            text.0 = game.banner.clone();
        }
    } else if !text.0.is_empty() {
        text.0.clear();
    }
}

#[allow(clippy::type_complexity)]
fn hud_reload(
    game: Res<Game>,
    time: Res<Time>,
    mut boxq: Query<&mut Visibility, With<ReloadBox>>,
    mut label: Query<(&mut Text, &mut TextColor), With<ReloadText>>,
    mut bar: Query<&mut Node, With<ReloadBar>>,
) {
    let Ok(mut vis) = boxq.single_mut() else { return };
    let reloading = game.reload_t > 0.0;
    let empty = game.ammo == 0 && !reloading;
    *vis = if game.phase == Phase::Playing && (reloading || empty) { Visibility::Visible } else { Visibility::Hidden };
    if let Ok((mut t, mut c)) = label.single_mut() {
        if reloading {
            if t.0 != "RELOADING" {
                t.0 = "RELOADING".into();
            }
            c.0 = HUD_WHITE;
        } else {
            if t.0 != "RELOAD  [RMB]" {
                t.0 = "RELOAD  [RMB]".into();
            }
            let pulse = 0.55 + 0.45 * (time.elapsed_secs() * 6.0).sin().abs();
            c.0 = Color::srgba(1.0, 0.3, 0.25, pulse);
        }
    }
    if let Ok(mut n) = bar.single_mut() {
        let p = if reloading { 1.0 - game.reload_t / RELOAD_TIME } else { 0.0 };
        n.width = Val::Percent(p * 100.0);
    }
}

#[allow(clippy::type_complexity)]
fn hud_icons(
    game: Res<Game>,
    time: Res<Time>,
    mut ammo_text: Query<(&mut Text, &mut TextColor), (With<AmmoText>, Without<HealthText>)>,
    mut tips: Query<(&CartTip, &mut BackgroundColor), (Without<CartCase>, Without<HealthSeg>)>,
    mut cases: Query<(&CartCase, &mut BackgroundColor, &mut BorderColor), (Without<CartTip>, Without<HealthSeg>)>,
    mut segs: Query<(&HealthSeg, &mut BackgroundColor), (Without<CartTip>, Without<CartCase>)>,
    mut health_text: Query<&mut Text, (With<HealthText>, Without<AmmoText>)>,
) {
    if let Ok((mut t, mut c)) = ammo_text.single_mut() {
        let s = game.ammo.to_string();
        if t.0 != s {
            t.0 = s;
        }
        c.0 = if game.ammo <= 1 { Color::srgb(1.0, 0.35, 0.3) } else { HUD_WHITE };
    }
    // dolu fişek: bakır uç + pirinç kovan; boş hazne: sönük
    for (tip, mut bg) in &mut tips {
        bg.0 = if tip.0 < game.ammo { Color::srgb(0.78, 0.45, 0.25) } else { Color::srgba(1.0, 1.0, 1.0, 0.0) };
    }
    for (case, mut bg, mut bc) in &mut cases {
        let full = case.0 < game.ammo;
        bg.0 = if full { Color::srgb(0.88, 0.7, 0.32) } else { Color::srgba(1.0, 1.0, 1.0, 0.12) };
        bc.0 = if full { Color::srgb(0.62, 0.46, 0.18) } else { Color::srgba(1.0, 1.0, 1.0, 0.18) };
    }
    let lives = game.lives.max(0);
    let col = match lives {
        0..=1 => Color::srgb(1.0, 0.3, 0.25),
        2 => Color::srgb(1.0, 0.75, 0.2),
        _ => Color::srgb(0.35, 0.9, 0.5),
    };
    let pulse = if lives <= 1 { 0.6 + 0.4 * (time.elapsed_secs() * 5.0).sin().abs() } else { 1.0 };
    for (seg, mut bg) in &mut segs {
        bg.0 = if seg.0 < lives { col.with_alpha(pulse) } else { Color::srgba(1.0, 1.0, 1.0, 0.12) };
    }
    if let Ok(mut t) = health_text.single_mut() {
        let s = (lives * 100 / START_LIVES).to_string();
        if t.0 != s {
            t.0 = s;
        }
    }
}

/// Vurulunca ekran kenarları kızarır; ateş eden taraf daha kırmızı. Can azken kenarlar nabız gibi atar.
fn damage_overlay(mut game: ResMut<Game>, time: Res<Time>, mut q: Query<(&DamageEdge, &mut BackgroundColor)>) {
    if game.hurt > 0.0 {
        game.hurt -= time.delta_secs();
    }
    let h = (game.hurt.max(0.0) / 0.45).clamp(0.0, 1.0);
    let low = if game.lives == 1 && game.phase == Phase::Playing { 0.25 + 0.2 * (time.elapsed_secs() * 4.0).sin() } else { 0.0 };
    for (edge, mut bg) in &mut q {
        let side_boost = match edge.0 {
            0 => 1.0 + (-game.hurt_side).max(0.0) * 1.2,
            1 => 1.0 + game.hurt_side.max(0.0) * 1.2,
            _ => 0.8,
        };
        let a = (h * side_boost + low) * edge.1;
        bg.0 = Color::srgba(0.75, 0.0, 0.0, a.clamp(0.0, 0.8));
    }
}

fn phase_control(
    mut commands: Commands,
    mut game: ResMut<Game>,
    mouse: Res<ButtonInput<MouseButton>>,
    actors: Query<Entity, With<Actor>>,
    time: Res<Time>,
) {
    match game.phase {
        Phase::Playing => {
            if game.lives <= 0 {
                game.phase = Phase::GameOver;
                game.phase_t = 0.0;
                let text = format!("GAME OVER\n\nSCORE  {}\n\nCLICK TO CONTINUE", game.score.max(0));
                game.show(&text, f32::MAX);
            }
        }
        Phase::Results | Phase::GameOver => {
            game.phase_t += time.delta_secs();
            if game.phase_t > 1.0 && mouse.just_pressed(MouseButton::Left) {
                for e in &actors {
                    commands.entity(e).despawn();
                }
                *game = Game::default();
            }
        }
    }
}


// ================================================================ particles: duman, toz, mermi izi

/// Duman / toz kartı oluştur.
#[allow(clippy::too_many_arguments)]
fn spawn_puff(commands: &mut Commands, art: &Art, pos: Vec3, vel: Vec3, life: f32, size: (f32, f32), dust: bool, alpha: f32, seed: f32) {
    let list = if dust { &art.dust } else { &art.smoke };
    commands.spawn((
        Mesh3d(art.quad.clone()),
        MeshMaterial3d(list[list.len() / 2].clone()),
        Transform::from_translation(pos).with_scale(Vec3::splat(size.0)),
        Puff { vel, age: 0.0, life, size, dust, alpha, spin: (jitter(seed) - 0.5) * 2.0, level: usize::MAX },
        NotShadowCaster,
    ));
}

/// Mermi izi: `from`dan `to`ya hızla giden kısa parlak çizgi.
fn spawn_tracer(commands: &mut Commands, art: &Art, from: Vec3, to: Vec3, speed: f32) {
    commands.spawn((
        Mesh3d(art.tracer.clone()),
        MeshMaterial3d(art.tracer_m.clone()),
        Transform::from_translation(from).with_scale(Vec3::new(1.0, 1.0, 0.001)),
        Tracer { from, to, t: 0.0, speed },
        NotShadowCaster,
    ));
}

/// Kıvılcım demeti (hızına göre uzayan çizgiler).
fn spawn_sparks(commands: &mut Commands, art: &Art, pos: Vec3, normal: Vec3, n: usize, speed: f32, seed: f32) {
    for i in 0..n {
        let a = jitter(seed + i as f32 * 3.1) * TAU;
        let b = jitter(seed + i as f32 * 7.7);
        let side = normal.any_orthonormal_vector();
        let up = normal.cross(side);
        let dir = (normal * (0.6 + b) + side * a.cos() + up * a.sin()).normalize();
        commands.spawn((
            Mesh3d(art.spark.clone()),
            MeshMaterial3d(art.spark_m.clone()),
            Transform::from_translation(pos),
            Flying { vel: dir * speed * (0.6 + b * 0.8), spin: Vec3::ZERO },
            Lifetime(0.08 + b * 0.1),
            NotShadowCaster,
        ));
    }
}

fn puffs(mut commands: Commands, art: Option<Res<Art>>, cam: Query<&GlobalTransform, With<Camera3d>>, mut q: Query<(Entity, &mut Transform, &mut Puff, &mut MeshMaterial3d<StandardMaterial>)>, time: Res<Time>) {
    let Some(art) = art else { return };
    let Ok(cam) = cam.single() else { return };
    let cam_pos = cam.translation();
    let dt = time.delta_secs().min(0.05);
    for (e, mut tf, mut p, mut mat) in &mut q {
        p.age += dt;
        if p.age >= p.life {
            commands.entity(e).despawn();
            continue;
        }
        let drag = (-2.8 * dt).exp();
        p.vel *= drag;
        p.vel.y += if p.dust { -0.25 } else { 0.3 } * dt;
        tf.translation += p.vel * dt;
        let k = p.age / p.life;
        tf.scale = Vec3::splat(p.size.0 + (p.size.1 - p.size.0) * ease_out(k));
        // kameraya dönük, yavaşça döner
        let to_cam = (cam_pos - tf.translation).normalize_or(Vec3::Z);
        tf.rotation = Quat::from_rotation_arc(Vec3::Z, to_cam) * Quat::from_rotation_z(p.spin * (1.0 + p.age));
        let a = p.alpha * (1.0 - k).powf(1.4) * (p.age / 0.05).min(1.0);
        let list = if p.dust { &art.dust } else { &art.smoke };
        let level = ((a * list.len() as f32).round() as usize).clamp(1, list.len()) - 1;
        if level != p.level {
            p.level = level;
            mat.0 = list[level].clone();
        }
    }
}

fn tracers(mut commands: Commands, mut q: Query<(Entity, &mut Transform, &mut Tracer)>, time: Res<Time>) {
    let dt = time.delta_secs().min(0.05);
    for (e, mut tf, mut tr) in &mut q {
        tr.t += dt * tr.speed;
        let d = tr.to - tr.from;
        let len = d.length();
        let streak = 2.2f32.min(len * 0.5);
        if tr.t - streak >= len || len < 0.01 {
            commands.entity(e).despawn();
            continue;
        }
        let dir = d / len;
        let head = tr.from + dir * tr.t.min(len);
        let tail = tr.from + dir * (tr.t - streak).max(0.0);
        tf.translation = (head + tail) * 0.5;
        tf.rotation = Quat::from_rotation_arc(Vec3::Z, dir);
        tf.scale = Vec3::new(1.0, 1.0, head.distance(tail).max(0.001));
    }
}

/// Düşman efektleri: ateş edince namlu dumanı + mermi izi + kovan; düşünce yerde toz.
fn enemy_fx(
    mut commands: Commands,
    art: Option<Res<Art>>,
    mut actors: Query<(Entity, &mut Actor, &Rig, &Transform)>,
    gts: Query<&GlobalTransform>,
    cam: Query<&GlobalTransform, With<Camera3d>>,
    time: Res<Time>,
) {
    let Some(art) = art else { return };
    let Ok(cam) = cam.single() else { return };
    let cam_pos = cam.translation();
    let now = time.elapsed_secs();
    for (e, mut a, rig, tf) in &mut actors {
        if a.state == State::Firing {
            if a.fx & 1 == 0 {
                a.fx |= 1;
                let seed = now + e.index() as f32;
                if let Some(muzzle) = rig.flash.and_then(|f| gts.get(f).ok()).map(|g| g.translation()) {
                    let to_cam = (cam_pos - muzzle).normalize_or(Vec3::Z);
                    for i in 0..2 {
                        spawn_puff(&mut commands, &art, muzzle, to_cam * 0.6 + Vec3::Y * 0.25 + Vec3::X * (i as f32 - 0.5) * 0.2, 0.9, (0.08, 0.5), false, 0.4, seed + i as f32);
                    }
                    // mermi izi kameranın biraz yanından geçer (oyuncuyu vurma kuralı aynı, sadece görüntü)
                    let right = cam.right();
                    let miss = right * (jitter(seed) - 0.5) * 0.8 - Vec3::Y * 0.25;
                    let end = cam_pos + miss - to_cam * 1.2;
                    spawn_tracer(&mut commands, &art, muzzle, end, 160.0);
                }
                if let Some(g) = rig.gun.and_then(|g| gts.get(g).ok()) {
                    let side = Vec3::new(tf.rotation.mul_vec3(Vec3::X).x, 0.0, tf.rotation.mul_vec3(Vec3::X).z);
                    commands.spawn((
                        Mesh3d(art.casing.clone()),
                        MeshMaterial3d(art.brass.clone()),
                        Transform::from_translation(g.translation() + Vec3::Y * 0.05),
                        Flying { vel: side * 1.6 + Vec3::Y * 2.2, spin: Vec3::new(14.0, 6.0, 9.0) },
                        Lifetime(0.7),
                        NotShadowCaster,
                    ));
                }
            }
        } else {
            a.fx &= !1;
        }
        // gövde yere değince toz kalkar
        if a.state == State::Dying && a.t > 0.6 && a.fx & 2 == 0 {
            a.fx |= 2;
            let back = tf.rotation.mul_vec3(Vec3::Y);
            let center = Vec3::new(tf.translation.x, a.home.y, tf.translation.z) + Vec3::new(back.x, 0.0, back.z) * 0.7;
            for i in 0..5 {
                let ang = i as f32 * TAU / 5.0 + jitter(now + i as f32);
                let dir = Vec3::new(ang.cos(), 0.0, ang.sin());
                spawn_puff(&mut commands, &art, center + dir * 0.35 + Vec3::Y * 0.1, dir * 1.4 + Vec3::Y * 0.35, 1.1, (0.25, 0.9), true, 0.5, now + i as f32 * 1.7);
            }
        }
    }
}

/// Kare sınırlayıcı (Mailbox sunumda GPU boşuna 300+ FPS çizmesin). RUSTCOP_FPS_CAP=0 kapatır.
#[derive(Resource)]
struct FrameCap(f64);

fn frame_limiter(cap: Res<FrameCap>, mut last: Local<Option<std::time::Instant>>) {
    if cap.0 > 0.0 {
        let target = std::time::Duration::from_secs_f64(1.0 / cap.0);
        if let Some(prev) = *last {
            let spent = prev.elapsed();
            if spent < target {
                let rest = target - spent;
                if rest > std::time::Duration::from_micros(1500) {
                    std::thread::sleep(rest - std::time::Duration::from_micros(1000));
                }
                while prev.elapsed() < target {
                    std::hint::spin_loop();
                }
            }
        }
    }
    *last = Some(std::time::Instant::now());
}

// ================================================================ automatic test player

/// Test oyuncusu: görünen en tehlikeli düşmanı seçer, insan gibi gecikmeyle nişan alıp ateş eder.
/// Bazen silaha (Justice Shot) bazen kafaya nişan alır ki bütün vuruş bölgeleri denensin.
#[allow(clippy::too_many_arguments)]
fn bot_player(
    mut bot: ResMut<Bot>,
    game: Res<Game>,
    time: Res<Time>,
    walls: Res<Walls>,
    windows: Query<&Window, With<PrimaryWindow>>,
    cam: Query<(&Camera, &GlobalTransform, &Transform), With<Camera3d>>,
    actors: Query<(Entity, &Actor, &Transform), Without<Camera3d>>,
    parts: Query<(&Part, &GlobalTransform)>,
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
    let mut best: Option<(f32, Entity, Vec3, bool)> = None;
    for (e, a, tf) in &actors {
        if a.kind != Kind::Enemy || !matches!(a.state, State::Ready | State::Aiming | State::Firing | State::Enter) {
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
fn bot_report(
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
            format!("gpu: {}", adapter.map(|a| format!("{} ({:?}, {:?})", a.name, a.device_type, a.backend)).unwrap_or_else(|| "?".into())),
            String::new(),
        ];
        out.extend(bot.log.iter().cloned());
        let _ = std::fs::write("test_log.txt", out.join("\n"));
        exit.write(AppExit::Success);
    }
}

/// Kare süresi özeti: ortalama FPS, %1 en düşük FPS, en kötü kare (ms).
fn frame_stats(frames: &[f32]) -> String {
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

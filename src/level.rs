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

// ================================================================ level data

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Kind {
    Enemy,
    Civilian,
}

/// Düşman nasıl ortaya çıkar.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Exit {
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

pub(crate) struct Spawn {
    pub(crate) pos: Vec3, // ayak konumu
    pub(crate) kind: Kind,
    pub(crate) outfit: usize,
    pub(crate) delay: f32,
    pub(crate) exit: Exit,
}

/// Kameranın durduğu nokta. `via`: oraya giderken geçtiği ara nokta.
/// `ambush`: yolda giderken çıkan düşmanlar (delay = yolun yüzde kaçında çıkacağı).
pub(crate) struct Stop {
    pub(crate) via: Vec3,
    pub(crate) cam: Vec3,
    pub(crate) look: Vec3,
    pub(crate) spawns: &'static [Spawn],
    pub(crate) ambush: &'static [Spawn],
}

pub(crate) const fn e(x: f32, y: f32, z: f32, outfit: usize, delay: f32, exit: Exit) -> Spawn {
    Spawn { pos: Vec3::new(x, y, z), kind: Kind::Enemy, outfit, delay, exit }
}
pub(crate) const fn c(x: f32, z: f32, delay: f32) -> Spawn {
    Spawn { pos: Vec3::new(x, 0.0, z), kind: Kind::Civilian, outfit: 0, delay, exit: Exit::Appear }
}

pub(crate) const CONTAINER_TOP: f32 = 2.6;

pub(crate) const STOPS: &[Stop] = &[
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
    // 5) rıhtım sonu: ortada park etmiş araba (car.rs), düşmanların siperi. Siper kutusu yok: çıkış noktaları
    // CAR_COVERS'ta; build_level bu durakta konum değiştirmez (yalnız sivil kurala göre yerleşir).
    // İki dalga (gerçek süre = delay x1.4, mannequin.rs spawn_actor): 0.4-2.1 sn (kabin arkası, iki uçtan eğilen),
    // 9.8-11.8 sn (kaput / bagaj arkası, kapıdan inen). Veri: 0.3-1.5 ve 7.0-8.4.
    Stop {
        via: Vec3::new(2.0, 1.7, -29.5),
        cam: Vec3::new(6.0, 1.7, -32.0),
        look: Vec3::new(6.0, 1.0, -44.0),
        spawns: &[
            e(5.4, 0.0, -41.0, 0, 0.3, Exit::Up),
            e(2.9, 0.0, -40.0, 1, 0.9, Exit::Left),
            c(11.5, -41.5, 0.5),
            e(9.1, 0.0, -40.0, 2, 1.5, Exit::Right),
            e(4.3, 0.0, -40.9, 0, 7.0, Exit::Up),
            e(7.3, 0.0, -41.0, 1, 7.6, Exit::Up),
            e(7.0, 0.0, -37.3, 2, 8.4, Exit::WalkR),
        ],
        ambush: &[],
    },
];

/// Sabit sahne parçaları: (merkez, boyut, renk, kurşun durdurur mu)
pub(crate) fn scenery() -> Vec<(Vec3, Vec3, Color)> {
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

pub(crate) fn stop_axes(i: usize) -> (Vec3, Vec3) {
    let s = &STOPS[i];
    let fwd = Vec3::new(s.look.x - s.cam.x, 0.0, s.look.z - s.cam.z).normalize();
    (fwd, fwd.cross(Vec3::Y).normalize())
}

/// fwd yönünü en yakın eksene yuvarla (kapı ve siper kutuları eksene hizalı).
pub(crate) fn axis_snap(v: Vec3) -> Vec3 {
    if v.x.abs() > v.z.abs() {
        Vec3::new(v.x.signum(), 0.0, 0.0)
    } else {
        Vec3::new(0.0, 0.0, v.z.signum())
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum CoverKind {
    Container,
    Crate,
    Barrels,
    DoorFrame,
}

#[derive(Clone)]
pub(crate) struct Placed {
    pub(crate) home: Vec3,
    pub(crate) cover: Vec3,
    pub(crate) kind: Kind,
    pub(crate) outfit: usize,
    pub(crate) delay: f32,
    pub(crate) exit: Exit,
    pub(crate) covers: Vec<(Vec3, Vec3, CoverKind)>,
}

pub(crate) fn place(stop: usize, idx: usize, sp: &Spawn, home: Vec3) -> Placed {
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
    // durak 5: siper arabanın kendisi (car.rs); çıkış noktası CAR_COVERS'tan, siper kutusu yok
    if stop == CAR_STOP {
        let cover = car_cover(idx).unwrap_or(cover);
        return Placed { home, cover, kind: sp.kind, outfit: sp.outfit, delay: sp.delay, exit: sp.exit, covers: Vec::new() };
    }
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
pub(crate) const FOV_Y: f32 = 62.0;
pub(crate) const ASPECT: f32 = 16.0 / 9.0;

/// Nokta kameranın görüş alanında mı? (margin < 1 = kenardan içeride)
pub(crate) fn in_view(cam: Vec3, fwd: Vec3, p: Vec3, margin: f32) -> bool {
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
pub(crate) fn overlaps(home: Vec3, c: Vec3, half: Vec3) -> bool {
    let body_c = home + Vec3::Y * 0.9;
    let body_h = Vec3::new(0.33, 0.85, 0.33);
    let d = (body_c - c).abs();
    d.x < body_h.x + half.x && d.y < body_h.y + half.y && d.z < body_h.z + half.z
}

/// Siperler kameranın geçtiği yolun dibinde olmasın (kamera kutunun içinden / dibinden geçmesin).
pub(crate) fn clear_path(path: &[Vec3], stops: &mut [Vec<Placed>], ambush: &mut [Vec<Placed>]) {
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

pub(crate) fn build_level() -> (Vec<Vec<Placed>>, Vec<Vec<Placed>>) {
    let mk = |list: fn(&Stop) -> &'static [Spawn]| -> Vec<Vec<Placed>> {
        STOPS
            .iter()
            .enumerate()
            .map(|(si, st)| list(st).iter().enumerate().map(|(i, sp)| place(si, i, sp, sp.pos)).collect())
            .collect()
    };
    let mut stops = mk(|s| s.spawns);
    let ambush = mk(|s| s.ambush);
    // arabanın gövdesi de görüş / gömülme testlerine girer (yalnız durak 5'i etkiler)
    let mut static_boxes = scenery();
    static_boxes.push(car_static_box());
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
                if si != CAR_STOP && p.exit != Exit::Top && (blocked || !visible || inside) {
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
            if si == CAR_STOP {
                continue; // araba durağının konumları elle (car.rs CAR_COVERS ile birlikte) seçildi
            }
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
    separate_civilians(&mut stops, &ambush, &static_boxes);
    (stops, ambush)
}

/// Sivilin bir durakta duracağı yeri seçer. Kural: hiçbir düşman konumuyla (siper, çıkış yolu, ev, ±0.35 yan adım)
/// required_sep_deg + CIV_MOVE_PAD_DEG dereceden yakın olmasın; durağın varili required_sep_front_deg ile ayrık kalsın.
/// Sert koşullar: ekranda (görüş merkezine yakın), zeminde, statik kutu / siper içinde değil, kameradan bakınca
/// başı-göğsü-beli açıkta, durağın her varilinden yatayda > BARREL_RADIUS + 0.4 m. Kameradan en az CIV_MIN_DIST
/// (yoksa CIV_MIN_DIST_FALLBACK) m: kameranın dibindeki sivil ekranda geniş yer kaplar (eski durak 3 hatası).
/// Arama: sağ/sol ve ileri/geri, 0.25 m adımlı geniş ızgara. Kuralı sağlayan varsa en küçük kayma seçilir; yoksa
/// en kötü durum payı en büyük aday seçilir (asla yerinde bırakılmaz) ve validate_separation SEP yazar.
pub(crate) const CIV_MIN_DIST: f32 = 5.0;
pub(crate) const CIV_MIN_DIST_FALLBACK: f32 = 3.0;
/// Tercih edilen en büyük uzaklık (sivil sahnede insan gibi okunsun, koridor sonunda nokta olmasın); yoksa geniş aralık.
pub(crate) const CIV_PREF_MAX_DIST: f32 = 11.0;
pub(crate) const CIV_WIDE_MAX_DIST: f32 = 16.0;
fn separate_civilians(stops: &mut [Vec<Placed>], ambush: &[Vec<Placed>], static_boxes: &[(Vec3, Vec3, Color)]) {
    let chest = Vec3::Y * 1.0;
    for si in 0..stops.len() {
        let cam = STOPS[si].cam;
        let look_dir = STOPS[si].look - cam;
        let (fwd, right) = stop_axes(si);
        let enemies: Vec<Vec3> = stops[si]
            .iter()
            .chain(ambush[si].iter())
            .filter(|p| p.kind == Kind::Enemy)
            .flat_map(|p| enemy_positions(si, p))
            .collect();
        let barrels: Vec<Vec3> = BARREL_SPOTS.iter().filter(|(s, _)| *s == si).map(|(_, p)| *p).collect();
        let cover_boxes: Vec<(Vec3, Vec3)> = stops[si].iter().chain(ambush[si].iter()).flat_map(|p| p.covers.iter().map(|(c, s, _)| (*c, *s * 0.5))).collect();
        // en kötü durum payı (derece): açı - (gereken açı + CIV_MOVE_PAD_DEG); >= 0 ise kural sağlanır
        let margin = |h: Vec3| -> f32 {
            enemies
                .iter()
                .map(|q| angular_sep_deg(cam, h + chest, *q + chest) - required_sep_deg(cam, h + chest, *q + chest) - CIV_MOVE_PAD_DEG)
                .fold(f32::MAX, f32::min)
        };
        // sert koşullar; min_d / max_d: kameraya yatay uzaklık aralığı
        let valid = |h: Vec3, min_d: f32, max_d: f32| -> bool {
            let flat_d = Vec2::new(h.x - cam.x, h.z - cam.z).length();
            if flat_d < min_d || flat_d > max_d || !in_view(cam, look_dir, h + Vec3::Y * 1.2, 0.72) || !in_view(cam, look_dir, h + Vec3::Y * 0.3, 0.85) {
                return false;
            }
            if static_boxes.iter().any(|(c, s, _)| overlaps(h, *c, *s * 0.5)) || cover_boxes.iter().any(|(c, hs)| overlaps(h, *c, *hs)) {
                return false;
            }
            // varil: patlama alanının dışında ve nişan hattı ayrık (setup_barrels'ın denetimiyle aynı)
            if barrels.iter().any(|b| {
                let (a, t) = (h + chest, *b + Vec3::Y * 0.5);
                Vec2::new(h.x - b.x, h.z - b.z).length() <= BARREL_RADIUS + 0.4 || angular_sep_deg(cam, a, t) < required_sep_front_deg(cam, a, t, BARREL_R)
            }) {
                return false;
            }
            // araba durağı: patlama alanının dışında, kameradan bakınca arabanın arkasında / önünde değil
            if si == CAR_STOP && !car_civ_ok(cam, h) {
                return false;
            }
            // açıkta görünsün: baş, göğüs ve bel hizasına giden ışın hiçbir kutuya çarpmasın
            ![1.6, 1.2, 0.9].iter().any(|&y| {
                let d = h + Vec3::Y * y - cam;
                let len = d.length();
                let dir = d / len;
                static_boxes.iter().any(|(c, s, _)| ray_aabb(cam, dir, *c, *s * 0.5).is_some_and(|(t, _)| t < len - 0.4))
                    || cover_boxes.iter().any(|(c, hs)| ray_aabb(cam, dir, *c, *hs).is_some_and(|(t, _)| t < len - 0.4))
            })
        };
        for i in 0..stops[si].len() {
            if stops[si][i].kind != Kind::Civilian {
                continue;
            }
            let home = stops[si][i].home;
            if valid(home, CIV_MIN_DIST, CIV_PREF_MAX_DIST) && margin(home) >= 0.0 {
                continue;
            }
            // (kayma, aday): yanal ±12 m, derinlik -6..+14 m (ileri = kameradan uzak), 0.25 m adım
            let mut cands: Vec<(f32, Vec3)> = Vec::new();
            for k in -48..=48 {
                for m in -24..=56 {
                    let (l, d) = (0.25 * k as f32, 0.25 * m as f32);
                    cands.push((l.abs() + d.abs(), home + right * l + fwd * d));
                }
            }
            // öncelik: (a) kural, (b) kameradan 5-11 m (yoksa 5-16 m, en son 3-16 m), (c) en küçük kayma.
            // Hiçbir aralıkta kural sağlanmıyorsa en büyük en-kötü-pay (5-16 m, yoksa 3 m ve üstü).
            let mut pick: Option<(Vec3, f32)> = None;
            for (min_d, max_d) in [(CIV_MIN_DIST, CIV_PREF_MAX_DIST), (CIV_MIN_DIST, CIV_WIDE_MAX_DIST), (CIV_MIN_DIST_FALLBACK, CIV_WIDE_MAX_DIST)] {
                let good = cands
                    .iter()
                    .filter(|(_, h)| valid(*h, min_d, max_d))
                    .map(|(s, h)| (*s, *h, margin(*h)))
                    .filter(|c| c.2 >= 0.0)
                    .min_by(|a, b| a.0.total_cmp(&b.0));
                if let Some((_, h, mg)) = good {
                    pick = Some((h, mg));
                    break;
                }
            }
            if pick.is_none() {
                for (min_d, max_d) in [(CIV_MIN_DIST, CIV_WIDE_MAX_DIST), (CIV_MIN_DIST_FALLBACK, f32::MAX)] {
                    let best = cands
                        .iter()
                        .filter(|(_, h)| valid(*h, min_d, max_d))
                        .map(|(s, h)| (*s, *h, margin(*h)))
                        .max_by(|a, b| a.2.total_cmp(&b.2).then(b.0.total_cmp(&a.0)));
                    if let Some((_, h, mg)) = best {
                        pick = Some((h, mg));
                        break;
                    }
                }
            }
            let sp = &STOPS[si].spawns[i];
            match pick {
                Some((h, mg)) => {
                    let d = Vec2::new(h.x - cam.x, h.z - cam.z).length();
                    if mg >= 0.0 {
                        eprintln!("sivil kaydirildi: stop={} s{} {:.2?} -> {:.2?} kamera={:.1} m pay={:.1} der", si + 1, i, home, h, d, mg);
                    } else {
                        eprintln!("UYARI: sivil icin kurali saglayan konum yok, en buyuk paylisi secildi: stop={} s{} {:.2?} -> {:.2?} kamera={:.1} m pay={:.1} der", si + 1, i, home, h, d, mg);
                    }
                    stops[si][i] = place(si, i, sp, h);
                }
                None => eprintln!("UYARI: sivil icin ekranda uygun konum bulunamadi: stop={} s{}", si + 1, i),
            }
        }
    }
}

/// Sivil ile hedef arasındaki gereken açının mutlak tabanı (derece). Sabit 6 derece taban kaldırıldı (sep2):
/// önemli olan ekrandaki silüet örtüşmesi ve kimin önde olduğu (bkz. required_sep_deg).
pub(crate) const MIN_SEP_DEG: f32 = 2.5;
/// Sivil hedefin önünde ya da hizasındaysa (d_sivil < d_hedef + SEP_BEHIND_DIST) eklenen pay: hedefin herhangi
/// bir yerine atılan kurşun sivilden geçmemeli.
pub(crate) const SEP_FRONT_PAD_DEG: f32 = 1.5;
/// Sivil hedefin açıkça arkasındaysa eklenen pay: hedefe isabet eden kurşun hedefte durur, sivile yalnız ıska ulaşır.
pub(crate) const SEP_BEHIND_PAD_DEG: f32 = 0.5;
pub(crate) const SEP_BEHIND_DIST: f32 = 1.5;
/// separate_civilians'ın kuralın üstüne koyduğu güvenlik payı (SEP denetimi çıplak kuralı kullanır).
pub(crate) const CIV_MOVE_PAD_DEG: f32 = 0.5;
/// Sivilin kameradan bakınca kapladığı yarı genişlik (omuz + sallanan kol + sinme/kaçış payı, metre).
pub(crate) const CIV_HALF_W: f32 = 0.45;
/// Hedefin (düşman göğsü / varil) yarı genişliği (metre).
pub(crate) const TARGET_HALF_W: f32 = 0.3;

/// Sivil göğsü ile hedef göğsü arasında gereken en küçük açı (derece). Merkezler arası sabit 6 derece
/// kameraya yakın sivilde yetmez: 2.6 m'deki sivilin omzu/kolu merkezden ~10 derece taşar ve arkadaki
/// düşmanın göğsünü örter. Bu yüzden iki gövdenin açısal yarı genişlikleri toplanır (wc + wt); sivil önde ya da
/// hizadaysa + SEP_FRONT_PAD_DEG, en az SEP_BEHIND_DIST m arkadaysa + SEP_BEHIND_PAD_DEG; en az MIN_SEP_DEG.
pub(crate) fn required_sep_deg(cam: Vec3, civ: Vec3, target: Vec3) -> f32 {
    sep_need_deg(cam, civ, target, TARGET_HALF_W, false)
}

/// Varil gibi hedefler için: sivil arkada olsa da "önde" formülü (yarı genişlik verilir).
pub(crate) fn required_sep_front_deg(cam: Vec3, civ: Vec3, target: Vec3, half_w: f32) -> f32 {
    sep_need_deg(cam, civ, target, half_w, true)
}

fn sep_need_deg(cam: Vec3, civ: Vec3, target: Vec3, half_w: f32, front_only: bool) -> f32 {
    let dc = (civ - cam).length().max(0.5);
    let dt = (target - cam).length().max(0.5);
    let w = (CIV_HALF_W / dc).atan().to_degrees() + (half_w / dt).atan().to_degrees();
    let pad = if front_only || dc < dt + SEP_BEHIND_DIST { SEP_FRONT_PAD_DEG } else { SEP_BEHIND_PAD_DEG };
    MIN_SEP_DEG.max(w + pad)
}

/// Kameradan bakınca iki dünya noktası arasındaki açı (derece). Noktalar göğüs hizasında verilir.
pub(crate) fn angular_sep_deg(cam: Vec3, a: Vec3, b: Vec3) -> f32 {
    let da = (a - cam).normalize_or_zero();
    let db = (b - cam).normalize_or_zero();
    da.dot(db).clamp(-1.0, 1.0).acos().to_degrees()
}

/// Bir düşmanın nişan alınabilir olduğu bütün konumlar: siper, çıkış yolu, ev ve nişan alırkenki yan adım.
fn enemy_positions(stop: usize, p: &Placed) -> Vec<Vec3> {
    let (_, right) = stop_axes(stop);
    let mut v = Vec::new();
    for k in 0..=4 {
        v.push(p.cover.lerp(p.home, k as f32 / 4.0));
    }
    v.push(p.home + right * 0.35);
    v.push(p.home - right * 0.35);
    v
}

/// Açılışta her durak için sivil–düşman çiftlerini denetler; eşiğin altındakileri `SEP` satırı olarak döndürür.
pub(crate) fn validate_separation(stops: &[Vec<Placed>], ambush: &[Vec<Placed>]) -> Vec<String> {
    let mut out = Vec::new();
    let chest = Vec3::Y * 1.0;
    for si in 0..stops.len() {
        let cam = STOPS[si].cam;
        let all: Vec<(&str, usize, &Placed)> = stops[si]
            .iter()
            .enumerate()
            .map(|(i, p)| ("s", i, p))
            .chain(ambush[si].iter().enumerate().map(|(i, p)| ("a", i, p)))
            .collect();
        for (ct, ci, civ) in all.iter().filter(|(_, _, p)| p.kind == Kind::Civilian) {
            for (et, ei, en) in all.iter().filter(|(_, _, p)| p.kind == Kind::Enemy) {
                // en kötü pay: açı - gereken açı (negatifse ihlal)
                let (worst, need) = enemy_positions(si, en)
                    .iter()
                    .map(|q| (angular_sep_deg(cam, civ.home + chest, *q + chest), required_sep_deg(cam, civ.home + chest, *q + chest)))
                    .fold((f32::MAX, 0.0), |b, x| if x.0 - x.1 < b.0 - b.1 { x } else { b });
                if worst < need {
                    let line = format!("SEP stop={} civ={}{} enemy={}{} deg={:.1}", si + 1, ct, ci, et, ei, worst);
                    eprintln!("UYARI: sivil ve dusman ayni nisan hattinda: {}", line);
                    out.push(line);
                }
            }
        }
    }
    out
}

#[derive(Resource)]
pub(crate) struct Level {
    pub(crate) stops: Vec<Vec<Placed>>,
    pub(crate) ambush: Vec<Vec<Placed>>,
}

#![allow(unused_imports)]
//! Oyun içi gösterge (HUD): 90'lar atari polis görünümü. Sarı/siyah ikaz şeritleri, pas turuncusu vurgu,
//! eğik plakalar, rozet şeklinde canlar, tek tek boşalan fişekler. Tüm görseller açılışta kodla üretilir
//! (`UiArt`); kare başına ayırma ya da mesh yeniden kurma yok.
use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::window::PrimaryWindow;
use std::f32::consts::{PI, TAU};
use crate::prelude::*;
use crate::state::State;

/// Arayüz yazı tipi (Rajdhani Bold, OFL lisanslı, assets/fonts/OFL.txt).
#[derive(Resource, Clone)]
pub(crate) struct UiFont(pub(crate) Handle<Font>);

/// Kodla üretilmiş arayüz görselleri (açılışta bir kez).
#[derive(Resource, Clone)]
pub(crate) struct UiArt {
    /// yatay ikaz şeridi (32x8, yatay döşenir)
    pub(crate) stripe_h: Handle<Image>,
    /// dikey ikaz şeridi (8x32, dikey döşenir)
    pub(crate) stripe_v: Handle<Image>,
    /// iki ucu eğik plaka maskesi (beyaz; renk ImageNode ile verilir)
    pub(crate) plate: Handle<Image>,
    /// yıldızlı polis rozeti
    pub(crate) badge: Handle<Image>,
    /// dolu fişek / boş kovan
    pub(crate) cart: Handle<Image>,
    pub(crate) spent: Handle<Image>,
}

#[derive(Component)]
pub(crate) struct CrossLine(pub(crate) u8); // 0 üst, 1 alt, 2 sol, 3 sağ
#[derive(Component)]
pub(crate) struct CrossDot;
#[derive(Component)]
pub(crate) struct HitMark(pub(crate) u8);
#[derive(Component)]
pub(crate) struct AreaText;
#[derive(Component)]
pub(crate) struct AmmoText;
#[derive(Component)]
pub(crate) struct AmmoFrame;
#[derive(Component)]
pub(crate) struct LivesFrame;
#[derive(Component)]
pub(crate) struct ReloadBar;
#[derive(Component)]
pub(crate) struct ReloadBox;
#[derive(Component)]
pub(crate) struct ReloadHint;
#[derive(Component)]
pub(crate) struct ReloadTrack;
#[derive(Component)]
pub(crate) struct ReloadStripe;
#[derive(Component)]
pub(crate) struct BannerBox;
#[derive(Component)]
pub(crate) struct DamageEdge(pub(crate) u8, pub(crate) f32); // kenar, katman gücü

// palet (sRGB)
pub(crate) const HUD_WHITE: Color = Color::srgba(1.0, 0.97, 0.9, 0.97);
pub(crate) const CREAM: Color = Color::srgb(1.0, 0.96, 0.88);
pub(crate) const YELLOW: Color = Color::srgb(1.0, 0.8, 0.1);
pub(crate) const RUST: Color = Color::srgb(0.86, 0.36, 0.1);
pub(crate) const INK: Color = Color::srgba(0.05, 0.045, 0.04, 0.86);
/// opak koyu plaka (altındaki pas turuncusu çerçeve sızmasın)
pub(crate) const INK_SOLID: Color = Color::srgb(0.06, 0.055, 0.05);
/// menü düğmesi plakası (koyu panoda seçilsin diye biraz açık)
pub(crate) const BTN_FILL: Color = Color::srgba(0.15, 0.14, 0.13, 0.94);
pub(crate) const ALERT: Color = Color::srgb(1.0, 0.22, 0.16);
pub(crate) const DIM: Color = Color::srgba(1.0, 0.96, 0.88, 0.62);

pub(crate) fn text(font: &Handle<Font>, s: &str, size: f32, color: Color) -> (Text, TextFont, TextColor, TextShadow) {
    (
        Text::new(s),
        TextFont { font: font.clone(), font_size: size, ..default() },
        TextColor(color),
        TextShadow { offset: Vec2::splat((size * 0.06).clamp(1.5, 4.0)), color: Color::srgba(0.0, 0.0, 0.0, 0.85) },
    )
}

/// Eğik plaka (gerilir).
pub(crate) fn plate(art: &UiArt, c: Color) -> ImageNode {
    ImageNode::new(art.plate.clone()).with_color(c).with_mode(NodeImageMode::Stretch)
}

/// İkaz şeridi (döşenir).
pub(crate) fn stripe(art: &UiArt, vertical: bool) -> ImageNode {
    let h = if vertical { art.stripe_v.clone() } else { art.stripe_h.clone() };
    ImageNode::new(h).with_mode(NodeImageMode::Tiled { tile_x: !vertical, tile_y: vertical, stretch_value: 1.0 })
}

/// Eğik başlık: hafif döndürülmüş kutu.
pub(crate) fn tilt(rad: f32) -> Transform {
    Transform::from_rotation(Quat::from_rotation_z(rad))
}

// ---------------------------------------------------------------- kodla üretilen görseller

/// Kenar yumuşatma: işaretli uzaklık (piksel, dışarısı +) -> kaplama.
fn cover(d: f32) -> f32 {
    (0.5 - d).clamp(0.0, 1.0)
}

fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// RGBA (sRGB 0..1) üreten fonksiyondan görsel.
fn make_img(images: &mut Assets<Image>, w: u32, h: u32, f: impl Fn(f32, f32) -> [f32; 4]) -> Handle<Image> {
    let mut data = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let c = f(x as f32 + 0.5, y as f32 + 0.5);
            for v in c {
                data.push((v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
            }
        }
    }
    let mut img = Image::new(
        Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        ..default()
    });
    images.add(img)
}

const HZ_Y: [f32; 3] = [1.0, 0.8, 0.1];
const HZ_K: [f32; 3] = [0.07, 0.06, 0.05];

/// 45 derece sarı/siyah şerit; dönem 16 piksel, kenarlar yumuşak.
fn hazard(x: f32, y: f32) -> [f32; 4] {
    let u = (x + y) / 8.0;
    let f = u - u.floor();
    let band = (u.floor() as i32).rem_euclid(2) == 0;
    let edge = (f.min(1.0 - f) * 8.0 - 0.5).clamp(0.0, 1.0); // bant sınırına 1 piksel içinde yumuşat
    let (a, b) = if band { (HZ_Y, HZ_K) } else { (HZ_K, HZ_Y) };
    let c = mix3(mix3(a, b, 0.5), a, edge);
    [c[0], c[1], c[2], 1.0]
}

pub(crate) fn make_art(images: &mut Assets<Image>) -> UiArt {
    let stripe_h = make_img(images, 32, 8, hazard);
    let stripe_v = make_img(images, 8, 32, hazard);
    // plaka: 256x64, sol üst ve sağ alt köşe eğik (paralelkenar), eğim 0.36
    let plate = make_img(images, 256, 64, |x, y| {
        let s = 0.36;
        let left = (64.0 - y) * s - x; // sol kenar: üstte içeride
        let right = x - (256.0 - y * s);
        let d = left.max(right).max(-y).max(y - 64.0);
        [1.0, 1.0, 1.0, cover(d)]
    });
    // rozet: 6 köşeli şerif yıldızı, uçlarda top, ortada halka
    let badge = make_img(images, 64, 64, |x, y| {
        let p = Vec2::new(x - 32.0, y - 33.0);
        let a = p.y.atan2(p.x) + PI / 2.0;
        let u = (a * 6.0 / TAU).rem_euclid(1.0);
        let k = (2.0 * u - 1.0).abs();
        let r = 13.0 + 14.0 * k.powf(1.6);
        let mut d = p.length() - r;
        for i in 0..6 {
            let t = i as f32 * TAU / 6.0 - PI / 2.0;
            let tip = Vec2::new(t.cos(), t.sin()) * 27.5;
            d = d.min((p - tip).length() - 3.6);
        }
        let body = cover(d);
        let rim = cover(d + 2.2);
        let ring = ((p.length() - 10.0).abs() - 1.2).max(0.0);
        let mut c = mix3([0.45, 0.24, 0.04], [1.0, 0.78, 0.2], rim);
        let shade = (0.85 + 0.25 * (-p.y / 30.0)).clamp(0.7, 1.15);
        c = [c[0] * shade, c[1] * shade, c[2] * shade];
        c = mix3([0.5, 0.28, 0.05], c, (ring / 1.0).clamp(0.0, 1.0));
        if p.length() < 9.0 {
            c = mix3(c, [0.86, 0.36, 0.1], 0.75);
        }
        [c[0], c[1], c[2], body]
    });
    let cart = make_img(images, 18, 52, |x, y| cartridge(x, y, true));
    let spent = make_img(images, 18, 52, |x, y| cartridge(x, y, false));
    UiArt { stripe_h, stripe_v, plate, badge, cart, spent }
}

/// .357 fişek (18x52): bakır uç, pirinç kovan, dip tabla. `full == false` boş kovan (uç yok, karanlık ağız).
fn cartridge(x: f32, y: f32, full: bool) -> [f32; 4] {
    let cx = x - 9.0;
    let tip_top = 2.0;
    let case_top = 17.0;
    let rim_top = 45.0;
    let (half, part) = if y < case_top {
        let t = ((y - tip_top) / (case_top - tip_top)).clamp(0.0, 1.0);
        (6.0 * t.sqrt(), 0)
    } else if y < rim_top {
        (6.5, 1)
    } else {
        (7.8, 2)
    };
    let d = (cx.abs() - half).max(tip_top - y).max(y - 50.0);
    let a = cover(d);
    if part == 0 && !full {
        // boş kovanın ağzı: koyu elips
        let m = ((cx / 6.5).powi(2) + ((y - case_top) / 2.6).powi(2)).sqrt() - 1.0;
        return [0.05, 0.04, 0.03, cover(m * 3.0)];
    }
    let light = 1.0 - (cx / 8.0 + 0.25).abs().min(1.0) * 0.55;
    let base = match part {
        0 => [0.86, 0.46, 0.24],
        1 => [0.95, 0.74, 0.32],
        _ => [0.72, 0.52, 0.2],
    };
    let dull = if full { 1.0 } else { 0.42 };
    let edge = cover(d + 1.2);
    let c = mix3([0.2, 0.12, 0.04], [base[0] * light * dull, base[1] * light * dull, base[2] * light * dull], edge);
    [c[0], c[1], c[2], a]
}

// ---------------------------------------------------------------- kurulum

/// Açılış: yazı tipi, görseller ve HUD.
pub(crate) fn setup_hud(mut commands: Commands, assets: Res<AssetServer>, mut images: ResMut<Assets<Image>>) {
    let font: Handle<Font> = assets.load("fonts/Rajdhani-Bold.ttf");
    let art = make_art(&mut images);
    commands.insert_resource(UiFont(font.clone()));
    spawn_ui(&mut commands, &font, &art);
    commands.insert_resource(art);
}

/// Pas turuncusu çerçeveli eğik plaka: dış plaka çerçeve, iç plaka koyu (sağ ve alttan 4 px çerçeve görünür).
fn framed<'a>(p: &'a mut ChildSpawnerCommands, art: &UiArt, extra: impl Bundle) -> EntityCommands<'a> {
    let mut outer = p.spawn((Node { padding: UiRect { left: Val::Px(0.0), top: Val::Px(0.0), right: Val::Px(5.0), bottom: Val::Px(5.0) }, ..default() }, plate(art, RUST), extra));
    outer.with_children(|_| {});
    outer
}

pub(crate) fn spawn_ui(commands: &mut Commands, font: &Handle<Font>, art: &UiArt) {
    // hasar: ekran kenarlarından içe doğru kırmızı (katmanlı) + tüm ekrana kısa kırmızı parlama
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
    commands.spawn((
        DamageOverlay,
        Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
        BackgroundColor(Color::srgba(1.0, 0.1, 0.05, 0.0)),
        GlobalZIndex(4),
    ));

    // --- sol üst: skor plakası
    commands
        .spawn((Node { position_type: PositionType::Absolute, top: Val::Px(16.0), left: Val::Px(14.0), ..default() }, GlobalZIndex(10)))
        .with_children(|p| {
            framed(p, art, ()).with_children(|o| {
                o.spawn((
                    Node { flex_direction: FlexDirection::Column, min_width: Val::Px(220.0), padding: UiRect::new(Val::Px(30.0), Val::Px(34.0), Val::Px(6.0), Val::Px(4.0)), ..default() },
                    plate(art, INK_SOLID),
                ))
                .with_children(|c| {
                    c.spawn(Node { column_gap: Val::Px(8.0), align_items: AlignItems::Center, ..default() }).with_children(|r| {
                        r.spawn((Node { width: Val::Px(34.0), height: Val::Px(8.0), ..default() }, stripe(art, false)));
                        r.spawn(text(font, "SCORE", 17.0, YELLOW));
                    });
                    c.spawn((ScoreText, text(font, "0", 46.0, CREAM)));
                });
            });
        });

    // --- üst orta: alan başlığı (şerit + plaka + sarı etiket)
    commands
        .spawn((
            Node { position_type: PositionType::Absolute, top: Val::Px(14.0), width: Val::Percent(100.0), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, ..default() },
            GlobalZIndex(10),
        ))
        .with_children(|p| {
            p.spawn((Node { width: Val::Px(250.0), height: Val::Px(7.0), ..default() }, stripe(art, false)));
            p.spawn((
                Node { align_items: AlignItems::Center, column_gap: Val::Px(12.0), padding: UiRect::axes(Val::Px(26.0), Val::Px(4.0)), ..default() },
                plate(art, INK_SOLID),
            ))
            .with_children(|r| {
                r.spawn(text(font, "HARBOR", 22.0, CREAM));
                r.spawn((Node { padding: UiRect::axes(Val::Px(8.0), Val::Px(0.0)), ..default() }, BackgroundColor(YELLOW)))
                    .with_children(|t| {
                        t.spawn((AreaText, Text::new(""), TextFont { font: font.clone(), font_size: 20.0, ..default() }, TextColor(Color::srgb(0.06, 0.05, 0.04))));
                    });
            });
        });

    // --- sol alt: canlar = polis rozetleri
    commands
        .spawn((Node { position_type: PositionType::Absolute, bottom: Val::Px(16.0), left: Val::Px(14.0), ..default() }, GlobalZIndex(10)))
        .with_children(|p| {
            framed(p, art, LivesFrame).with_children(|o| {
                o.spawn((
                    Node { align_items: AlignItems::Center, column_gap: Val::Px(4.0), padding: UiRect::new(Val::Px(26.0), Val::Px(30.0), Val::Px(6.0), Val::Px(6.0)), ..default() },
                    plate(art, INK_SOLID),
                ))
                .with_children(|r| {
                    r.spawn((Node { margin: UiRect::right(Val::Px(6.0)), ..default() },)).with_children(|l| {
                        l.spawn(text(font, "LIVES", 17.0, YELLOW));
                    });
                    for i in 0..START_LIVES {
                        r.spawn((LifeIcon(i), Node { width: Val::Px(38.0), height: Val::Px(38.0), ..default() }, ImageNode::new(art.badge.clone())));
                    }
                });
            });
        });

    // --- sağ alt: tabanca, tek tek boşalan fişekler
    commands
        .spawn((Node { position_type: PositionType::Absolute, bottom: Val::Px(16.0), right: Val::Px(14.0), ..default() }, GlobalZIndex(10)))
        .with_children(|p| {
            framed(p, art, AmmoFrame).with_children(|o| {
                o.spawn((
                    Node { align_items: AlignItems::Center, column_gap: Val::Px(14.0), padding: UiRect::new(Val::Px(30.0), Val::Px(30.0), Val::Px(6.0), Val::Px(6.0)), ..default() },
                    plate(art, INK_SOLID),
                ))
                .with_children(|r| {
                    r.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::FlexEnd, ..default() }).with_children(|c| {
                        c.spawn(Node { align_items: AlignItems::Baseline, column_gap: Val::Px(4.0), ..default() }).with_children(|n| {
                            n.spawn((AmmoText, text(font, "6", 46.0, CREAM)));
                            n.spawn(text(font, "/6", 20.0, DIM));
                        });
                        c.spawn(text(font, ".357 SIX", 13.0, YELLOW));
                    });
                    r.spawn(Node { column_gap: Val::Px(3.0), align_items: AlignItems::FlexEnd, ..default() }).with_children(|row| {
                        for i in 0..MAX_AMMO {
                            row.spawn((BulletIcon(i), Node { width: Val::Px(18.0), height: Val::Px(52.0), ..default() }, ImageNode::new(art.cart.clone())));
                        }
                    });
                });
            });
        });

    // --- şarjör istemi: nişangâhın altında, ikaz şeritleri arasında (görüşü kapatmaz)
    commands
        .spawn((
            ReloadBox,
            Node { position_type: PositionType::Absolute, top: Val::Percent(60.0), width: Val::Percent(100.0), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(6.0), ..default() },
            Visibility::Hidden,
            GlobalZIndex(12),
        ))
        .with_children(|p| {
            p.spawn(Node { align_items: AlignItems::Center, ..default() }).with_children(|r| {
                r.spawn((ReloadStripe, Node { width: Val::Px(54.0), height: Val::Px(30.0), ..default() }, stripe(art, false)));
                r.spawn((Node { padding: UiRect::axes(Val::Px(26.0), Val::Px(0.0)), height: Val::Px(44.0), align_items: AlignItems::Center, ..default() }, plate(art, INK_SOLID)))
                    .with_children(|t| {
                        t.spawn((ReloadText, text(font, "RELOAD", 36.0, YELLOW)));
                    });
                r.spawn((ReloadStripe, Node { width: Val::Px(54.0), height: Val::Px(30.0), ..default() }, stripe(art, false)));
            });
            p.spawn((ReloadHint, Node { align_items: AlignItems::Center, column_gap: Val::Px(8.0), ..default() })).with_children(|h| {
                keycap(h, font, "RMB");
                h.spawn(text(font, "or", 16.0, DIM));
                keycap(h, font, "R");
            });
            p.spawn((ReloadTrack, Node { width: Val::Px(170.0), height: Val::Px(8.0), padding: UiRect::all(Val::Px(1.0)), ..default() }, BackgroundColor(INK), Outline::new(Val::Px(1.0), Val::ZERO, YELLOW)))
                .with_children(|b| {
                    b.spawn((ReloadBar, Node { width: Val::Percent(0.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(YELLOW)));
                });
        });

    // --- orta: bildirimler (ACTION!, bölüm sonu, oyun bitti) ikaz şeritli bant üstünde
    commands
        .spawn((
            Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), top: Val::Percent(20.0), justify_content: JustifyContent::Center, ..default() },
            GlobalZIndex(10),
        ))
        .with_children(|p| {
            p.spawn((
                BannerBox,
                Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(6.0), ..default() },
                BackgroundColor(Color::srgba(0.04, 0.035, 0.03, 0.78)),
                Visibility::Hidden,
                tilt(-0.035),
            ))
            .with_children(|b| {
                b.spawn((Node { width: Val::Percent(100.0), height: Val::Px(10.0), ..default() }, stripe(art, false)));
                b.spawn(Node { padding: UiRect::axes(Val::Px(48.0), Val::Px(2.0)), ..default() }).with_children(|t| {
                    t.spawn((
                        BannerText,
                        Text::new(""),
                        TextFont { font: font.clone(), font_size: 72.0, ..default() },
                        TextColor(YELLOW),
                        TextShadow { offset: Vec2::new(4.0, 4.0), color: Color::srgba(0.55, 0.16, 0.03, 1.0) },
                        TextLayout::new_with_justify(JustifyText::Center),
                    ));
                });
                b.spawn((Node { width: Val::Percent(100.0), height: Val::Px(10.0), ..default() }, stripe(art, false)));
            });
        });

    // --- nişangâh: 4 çizgi + nokta (atışta açılır), isabet işareti
    let edge = Outline { width: Val::Px(1.0), offset: Val::Px(0.0), color: Color::srgba(0.0, 0.0, 0.0, 0.75) };
    for i in 0..4u8 {
        commands.spawn((
            CrossLine(i),
            Node { position_type: PositionType::Absolute, width: Val::Px(2.0), height: Val::Px(2.0), ..default() },
            BackgroundColor(HUD_WHITE),
            edge,
            GlobalZIndex(20),
        ));
        commands.spawn((
            HitMark(i),
            Node { position_type: PositionType::Absolute, width: Val::Px(5.0), height: Val::Px(5.0), ..default() },
            BackgroundColor(HUD_WHITE),
            edge,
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
        edge,
        GlobalZIndex(20),
    ));
}

/// Tuş kapağı: krem çerçeveli koyu kutu.
pub(crate) fn keycap(p: &mut ChildSpawnerCommands, font: &Handle<Font>, label: &str) {
    p.spawn((
        Node { padding: UiRect::axes(Val::Px(7.0), Val::Px(0.0)), border: UiRect::new(Val::Px(1.5), Val::Px(1.5), Val::Px(1.5), Val::Px(3.0)), ..default() },
        BackgroundColor(INK),
        BorderColor(CREAM),
        BorderRadius::all(Val::Px(3.0)),
    ))
    .with_children(|k| {
        k.spawn(text(font, label, 16.0, CREAM));
    });
}

/// Virtua Cop kilit çemberi: düşmanın etrafında küçülür, yeşil -> sarı -> kırmızı.
pub(crate) fn draw_lockon(mut gizmos: Gizmos, cam: Query<&GlobalTransform, With<Camera3d>>, actors: Query<(&Actor, &Transform)>) {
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

/// Nişangâh: 4 çizgi + nokta, atışta ve hareket ederken açılır, düşmanın üstündeyken kırmızı olur.
/// Vuruşta çapraz isabet işareti (öldürünce kırmızı). Arayüz ölçeğini (UiScale) de pencere yüksekliğine
/// göre burada tutar: 720 px = 1.0. Konumlar mantıksal pikselden arayüz pikseline çevrilir.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(crate) fn follow_crosshair(
    windows: Query<&Window, With<PrimaryWindow>>,
    mut game: ResMut<Game>,
    bot: Res<Bot>,
    menu: Res<MenuState>,
    settings: Res<GameSettings>,
    time: Res<Time>,
    mut ui_scale: ResMut<UiScale>,
    cam: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    parts: Query<(&Part, &GlobalTransform)>,
    actors: Query<&Actor>,
    mut lines: Query<(&CrossLine, &mut Node, &mut BackgroundColor), (Without<CrossDot>, Without<HitMark>)>,
    mut dot: Query<(&mut Node, &mut BackgroundColor), (With<CrossDot>, Without<CrossLine>, Without<HitMark>)>,
    mut marks: Query<(&HitMark, &mut Node, &mut BackgroundColor, &mut Visibility), (Without<CrossLine>, Without<CrossDot>)>,
) {
    let Ok(window) = windows.single() else { return };
    let want = (window.height() / 720.0).clamp(0.75, 3.0);
    if (ui_scale.0 - want).abs() > 0.001 {
        ui_scale.0 = want;
    }
    let us = ui_scale.0.max(0.1);
    let cursor = if bot.on { Some(bot.cursor) } else { window.cursor_position() };
    let Some(c) = cursor else { return };
    let mut over_enemy = false;
    // nişangâh menülerde gizli (hud_visibility): isabet testi yalnız görünürken (ya da bot kipinde) yapılır
    let cross_shown = bot.on || (menu.screen == Screen::Playing && game.phase == Phase::Playing);
    if !cross_shown {
        // yalnız nişan testi atlanır; ölçek ve yerleşim aşağıda aynen sürer
    } else if let Ok((camera, cam_gt)) = cam.single() {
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
    let c = c / us;
    let k = (game.recoil / 0.09).clamp(0.0, 1.0);
    let busy = game.reload_t > 0.0 || game.ammo == 0;
    let sz = settings.crosshair / us;
    let spread = (7.0 + k * 12.0 + if game.moving { 3.0 } else { 0.0 } + if busy { 6.0 } else { 0.0 }) * sz;
    let len = 9.0 * sz;
    let th = (2.0 * sz).max(1.0 / us);
    let dot_r = (2.0 * sz).max(1.0 / us);
    let color = if game.ammo == 0 && game.reload_t <= 0.0 {
        Color::srgba(1.0, 0.45, 0.35, 0.6)
    } else if busy {
        Color::srgba(0.75, 0.72, 0.68, 0.5)
    } else if over_enemy {
        ALERT
    } else {
        HUD_WHITE
    };
    for (l, mut n, mut bg) in &mut lines {
        let (x, y, w, h) = match l.0 {
            0 => (c.x - th * 0.5, c.y - spread - len, th, len),
            1 => (c.x - th * 0.5, c.y + spread, th, len),
            2 => (c.x - spread - len, c.y - th * 0.5, len, th),
            _ => (c.x + spread, c.y - th * 0.5, len, th),
        };
        set_rect(&mut n, x, y, w, h);
        if bg.0 != color {
            bg.0 = color;
        }
    }
    if let Ok((mut n, mut bg)) = dot.single_mut() {
        set_rect(&mut n, c.x - dot_r, c.y - dot_r, dot_r * 2.0, dot_r * 2.0);
        if bg.0 != color {
            bg.0 = color;
        }
    }
    if game.hitmark > 0.0 {
        game.hitmark -= time.delta_secs();
    }
    let show = game.hitmark > 0.0;
    let grow = (1.0 - (game.hitmark / 0.25).clamp(0.0, 1.0)) * 5.0;
    let mark_color = if game.killmark { ALERT } else { YELLOW };
    let half = 2.5 / us;
    for (m, mut n, mut bg, mut v) in &mut marks {
        let want_v = if show { Visibility::Visible } else { Visibility::Hidden };
        if *v != want_v {
            *v = want_v;
        }
        let (sx, sy) = match m.0 {
            0 => (-1.0, -1.0),
            1 => (1.0, -1.0),
            2 => (-1.0, 1.0),
            _ => (1.0, 1.0),
        };
        let off = (9.0 + grow) / us;
        set_rect(&mut n, c.x + sx * off - half, c.y + sy * off - half, half * 2.0, half * 2.0);
        if bg.0 != mark_color {
            bg.0 = mark_color;
        }
    }
}

/// Node konumunu/boyutunu yalnız değiştiyse yazar (değişiklik algılama ve UI yerleşimi gereksiz tetiklenmez).
fn set_rect(n: &mut Mut<Node>, x: f32, y: f32, w: f32, h: f32) {
    let (l, t, wd, ht) = (Val::Px(x), Val::Px(y), Val::Px(w), Val::Px(h));
    if n.left != l || n.top != t || n.width != wd || n.height != ht {
        n.left = l;
        n.top = t;
        n.width = wd;
        n.height = ht;
    }
}

/// Binlik ayraçlı sayı (12,400); dizenin kapasitesini yeniden kullanır, ayırma yapmaz.
fn write_grouped(out: &mut String, v: i64) {
    out.clear();
    let mut buf = [0u8; 32];
    let mut n = 0;
    let mut x = v.max(0) as u64;
    let mut d = 0;
    loop {
        if d > 0 && d % 3 == 0 {
            buf[n] = b',';
            n += 1;
        }
        buf[n] = b'0' + (x % 10) as u8;
        n += 1;
        d += 1;
        x /= 10;
        if x == 0 {
            break;
        }
    }
    for i in (0..n).rev() {
        out.push(buf[i] as char);
    }
}

pub(crate) struct ScoreAnim {
    shown: f32,
    written: i64,
    area: usize,
}
impl Default for ScoreAnim {
    fn default() -> Self {
        Self { shown: 0.0, written: -1, area: usize::MAX }
    }
}

/// Skor sayarak yükselir (sayarken sarı); alan etiketi yalnız değişince yazılır.
#[allow(clippy::type_complexity)]
pub(crate) fn hud_score(
    game: Res<Game>,
    time: Res<Time<Real>>,
    mut anim: Local<ScoreAnim>,
    mut score: Query<(&mut Text, &mut TextColor), (With<ScoreText>, Without<AreaText>)>,
    mut area: Query<&mut Text, (With<AreaText>, Without<ScoreText>)>,
) {
    let target = game.score.max(0) as f32;
    let diff = target - anim.shown;
    if diff.abs() < 1.0 || diff < 0.0 {
        anim.shown = target;
    } else {
        anim.shown += (diff * (time.delta_secs() * 9.0).min(1.0)).max(diff.min(time.delta_secs() * 400.0));
    }
    let v = anim.shown.round() as i64;
    if let Ok((mut t, mut c)) = score.single_mut() {
        if v != anim.written {
            anim.written = v;
            write_grouped(&mut t.0, v);
        }
        let col = if (target - anim.shown).abs() >= 1.0 { YELLOW } else { CREAM };
        if c.0 != col {
            c.0 = col;
        }
    }
    if anim.area != game.stop {
        if let Ok(mut t) = area.single_mut() {
            anim.area = game.stop;
            use std::fmt::Write;
            t.0.clear();
            let _ = write!(t.0, "AREA {} / {}", game.stop + 1, STOPS.len());
        }
    }
}

/// Bildirim bandı: kısa yazılar (ACTION!) büyük ve sarı, çok satırlı sonuç yazıları daha küçük ve krem.
#[allow(clippy::type_complexity)]
pub(crate) fn hud_banner(
    mut game: ResMut<Game>,
    time: Res<Time>,
    menu: Res<MenuState>,
    mut q: Query<(&mut Text, &mut TextFont, &mut TextColor), With<BannerText>>,
    mut boxq: Query<&mut Visibility, With<BannerBox>>,
) {
    let Ok((mut text, mut font, mut color)) = q.single_mut() else { return };
    if game.banner_t > 0.0 {
        game.banner_t -= time.delta_secs();
        if text.0 != game.banner {
            text.0.clear();
            text.0.push_str(&game.banner);
            let multi = game.banner.contains('\n');
            font.font_size = if multi { 34.0 } else { 76.0 };
            color.0 = if multi { CREAM } else { YELLOW };
        }
    } else if !text.0.is_empty() {
        text.0.clear();
    }
    // menüdeyken (duraklatma/ayarlar) bant gizli: pano arkasından sızmasın
    let want = if text.0.is_empty() || menu.screen != Screen::Playing { Visibility::Hidden } else { Visibility::Inherited };
    if let Ok(mut v) = boxq.single_mut() {
        if *v != want {
            *v = want;
        }
    }
}

/// Şarjör istemi: boşken yanıp sönen RELOAD + tuş kapakları, boş tetikte sarsılır; doldururken ilerleme çubuğu.
#[allow(clippy::type_complexity)]
pub(crate) fn hud_reload(
    game: Res<Game>,
    time: Res<Time>,
    mut vis: Query<(&mut Visibility, Has<ReloadBox>, Has<ReloadHint>), Or<(With<ReloadBox>, With<ReloadHint>, With<ReloadTrack>)>>,
    mut label: Query<(&mut Text, &mut TextColor), With<ReloadText>>,
    mut nodes: Query<(&mut Node, Has<ReloadBox>), Or<(With<ReloadBox>, With<ReloadBar>)>>,
    mut stripes: Query<&mut ImageNode, With<ReloadStripe>>,
) {
    let reloading = game.reload_t > 0.0;
    let empty = game.ammo == 0 && !reloading;
    let show = game.phase == Phase::Playing && (reloading || empty);
    for (mut v, is_box, is_hint) in &mut vis {
        let on = if is_box { show } else if is_hint { empty } else { reloading };
        let want = if on { Visibility::Inherited } else { Visibility::Hidden };
        if *v != want {
            *v = want;
        }
    }
    if !show {
        return;
    }
    let t = time.elapsed_secs();
    let pulse = 0.5 + 0.5 * (t * 7.0).sin();
    let dry = (game.dry / 0.12).clamp(0.0, 1.0);
    if let Ok((mut txt, mut c)) = label.single_mut() {
        let s = if reloading { "RELOADING" } else { "RELOAD" };
        if txt.0 != s {
            txt.0.clear();
            txt.0.push_str(s);
        }
        c.0 = if reloading {
            CREAM
        } else if dry > 0.0 {
            Color::WHITE
        } else {
            YELLOW.mix(&ALERT, pulse)
        };
    }
    for mut img in &mut stripes {
        img.color = Color::srgba(1.0, 1.0, 1.0, if empty { 0.55 + 0.45 * pulse } else { 0.9 });
    }
    for (mut n, is_box) in &mut nodes {
        if is_box {
            let x = Val::Px(if dry > 0.0 { (t * 95.0).sin() * 7.0 * dry } else { 0.0 });
            if n.left != x {
                n.left = x;
            }
        } else {
            let p = if reloading { 1.0 - game.reload_t / RELOAD_TIME } else { 0.0 };
            n.width = Val::Percent(p * 100.0);
        }
    }
}

/// Fişekler, rozetler ve çerçeve renkleri. Görsel yalnız dolu/boş değişince değiştirilir.
#[allow(clippy::type_complexity)]
pub(crate) fn hud_icons(
    game: Res<Game>,
    time: Res<Time<Real>>,
    art: Option<Res<UiArt>>,
    mut ammo_text: Query<(&mut Text, &mut TextColor), With<AmmoText>>,
    mut bullets: Query<(&BulletIcon, &mut ImageNode), (Without<LifeIcon>, Without<AmmoFrame>, Without<LivesFrame>)>,
    mut lives_q: Query<(&LifeIcon, &mut ImageNode), (Without<BulletIcon>, Without<AmmoFrame>, Without<LivesFrame>)>,
    mut frames: Query<(&mut ImageNode, Has<AmmoFrame>), (Or<(With<AmmoFrame>, With<LivesFrame>)>, Without<BulletIcon>, Without<LifeIcon>)>,
) {
    let Some(art) = art else { return };
    let t = time.elapsed_secs();
    let pulse = 0.5 + 0.5 * (t * 7.0).sin();
    let reloading = game.reload_t > 0.0;
    let empty = game.ammo == 0 && !reloading;
    let low = game.ammo <= 2 && !reloading && !empty;
    if let Ok((mut txt, mut c)) = ammo_text.single_mut() {
        let d = (b'0' + game.ammo.min(9) as u8) as char;
        if txt.0.len() != 1 || !txt.0.starts_with(d) {
            txt.0.clear();
            txt.0.push(d);
        }
        c.0 = if empty { ALERT.with_alpha(0.55 + 0.45 * pulse) } else if low { YELLOW } else { CREAM };
    }
    let flash = (game.recoil / 0.09).clamp(0.0, 1.0);
    for (b, mut img) in &mut bullets {
        let full = b.0 < game.ammo;
        let want = if full { &art.cart } else { &art.spent };
        if img.image.id() != want.id() {
            img.image = want.clone();
        }
        img.color = if full {
            if low { Color::srgb(1.0, 0.85 + 0.15 * pulse, 0.7 + 0.3 * pulse) } else { Color::WHITE }
        } else if b.0 == game.ammo && flash > 0.0 {
            Color::srgb(1.0 + 1.5 * flash, 1.0 + 1.2 * flash, 1.0 + 0.8 * flash) // az önce atılan kovan parlar
        } else if empty {
            Color::srgb(1.0, 0.55 + 0.25 * pulse, 0.5 + 0.2 * pulse)
        } else {
            Color::srgba(1.0, 1.0, 1.0, 0.8)
        };
    }
    let lives = game.lives.max(0);
    let hurt = game.hurt > 0.0;
    let blink = ((game.hurt.max(0.0) * 22.0) as i32) % 2 == 0;
    for (l, mut img) in &mut lives_q {
        img.color = if l.0 < lives {
            if lives <= 1 { Color::srgb(1.0, 0.7 + 0.3 * pulse, 0.6 + 0.4 * pulse) } else { Color::WHITE }
        } else if l.0 == lives && hurt {
            if blink { Color::srgb(2.5, 0.5, 0.4) } else { Color::srgba(0.5, 0.45, 0.42, 0.6) } // az önce kaybedilen rozet yanıp söner
        } else {
            Color::srgba(0.16, 0.15, 0.14, 0.75)
        };
    }
    for (mut img, is_ammo) in &mut frames {
        img.color = if is_ammo {
            if empty { ALERT.with_alpha(0.5 + 0.5 * pulse) } else if low { RUST.mix(&YELLOW, pulse) } else { RUST }
        } else if hurt {
            ALERT
        } else if lives <= 1 {
            RUST.mix(&ALERT, pulse)
        } else {
            RUST
        };
    }
}

/// Vurulunca ekran kenarları kızarır (ateş eden taraf daha kırmızı) ve tüm ekran kısa bir an kızıl parlar.
/// Can azken kenarlar nabız gibi atar.
#[allow(clippy::type_complexity)]
pub(crate) fn damage_overlay(
    mut game: ResMut<Game>,
    time: Res<Time>,
    mut q: Query<(&DamageEdge, &mut BackgroundColor), Without<DamageOverlay>>,
    mut flash: Query<&mut BackgroundColor, (With<DamageOverlay>, Without<DamageEdge>)>,
) {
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
    if let Ok(mut bg) = flash.single_mut() {
        bg.0 = Color::srgba(1.0, 0.1, 0.05, h * h * 0.22);
    }
}

pub(crate) fn phase_control(
    mut commands: Commands,
    mut game: ResMut<Game>,
    mouse: Res<ButtonInput<MouseButton>>,
    actors: Query<Entity, With<Actor>>,
    buttons: Query<&Interaction, With<crate::menu::MenuButton>>,
    mut aim: ResMut<crate::menu::Aim>,
    time: Res<Time>,
) {
    match game.phase {
        Phase::Playing => {
            if game.lives <= 0 {
                game.phase = Phase::GameOver;
                game.phase_t = 0.0;
                let text = format!("GAME OVER\n\nSCORE  {}\n\nCLICK TO RESTART", game.score.max(0));
                game.show(&text, f32::MAX);
            }
        }
        Phase::Results | Phase::GameOver => {
            game.phase_t += time.delta_secs();
            // "Ana menü" düğmesinin üstündeki tıklama yalnız düğmeye gider (menu_buttons), yeniden başlatmaz
            let on_button = buttons.iter().any(|i| *i != Interaction::None);
            if game.phase_t > 1.0 && mouse.just_pressed(MouseButton::Left) && !on_button {
                crate::menu::reset_run(&mut commands, &mut game, &actors, &mut aim);
            }
        }
    }
}

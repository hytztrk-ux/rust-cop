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

/// Modern arayüz için yazı tipi (Rajdhani, OFL lisanslı).
#[derive(Resource, Clone)]
pub(crate) struct UiFont(pub(crate) Handle<Font>);

#[derive(Component)]
pub(crate) struct CrossLine(pub(crate) u8); // 0 üst, 1 alt, 2 sol, 3 sağ
#[derive(Component)]
pub(crate) struct CrossDot;
#[derive(Component)]
pub(crate) struct HitMark(pub(crate) u8);
#[derive(Component)]
pub(crate) struct AreaText;
#[derive(Component)]
pub(crate) struct HealthSeg(pub(crate) i32);
#[derive(Component)]
pub(crate) struct HealthText;
#[derive(Component)]
pub(crate) struct AmmoText;
#[derive(Component)]
pub(crate) struct CartTip(pub(crate) u32);
#[derive(Component)]
pub(crate) struct CartCase(pub(crate) u32);
#[derive(Component)]
pub(crate) struct ReloadBar;
#[derive(Component)]
pub(crate) struct ReloadBox;
#[derive(Component)]
pub(crate) struct DamageEdge(pub(crate) u8, pub(crate) f32); // kenar, katman gücü

pub(crate) const HUD_WHITE: Color = Color::srgba(0.96, 0.97, 1.0, 0.95);
pub(crate) const PANEL: Color = Color::srgba(0.03, 0.04, 0.06, 0.55);
pub(crate) const ACCENT: Color = Color::srgb(1.0, 0.72, 0.18);

pub(crate) fn text(font: &Handle<Font>, s: &str, size: f32, color: Color) -> (Text, TextFont, TextColor, TextShadow) {
    (
        Text::new(s),
        TextFont { font: font.clone(), font_size: size, ..default() },
        TextColor(color),
        TextShadow { offset: Vec2::splat(1.5), color: Color::srgba(0.0, 0.0, 0.0, 0.6) },
    )
}

pub(crate) fn spawn_ui(commands: &mut Commands, font: &Handle<Font>) {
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


/// Modern nişangâh: 4 çizgi + nokta, atışta ve hareket ederken açılır, düşmanın üstündeyken kırmızı olur.
/// Vuruşta çapraz isabet işareti (öldürünce kırmızı).
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(crate) fn follow_crosshair(
    windows: Query<&Window, With<PrimaryWindow>>,
    mut game: ResMut<Game>,
    bot: Res<Bot>,
    settings: Res<GameSettings>,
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
    // nişangâh boyutu ayarı (1.0 = eski boyut)
    let sz = settings.crosshair;
    let spread = (7.0 + k * 12.0 + if game.moving { 3.0 } else { 0.0 } + if busy { 6.0 } else { 0.0 }) * sz;
    let len = 9.0 * sz;
    let th = (2.0 * sz).max(1.0);
    let dot_r = (2.0 * sz).max(1.0);
    let color = if busy {
        Color::srgba(0.7, 0.7, 0.7, 0.5)
    } else if over_enemy {
        Color::srgb(1.0, 0.25, 0.2)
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
        n.left = Val::Px(x);
        n.top = Val::Px(y);
        n.width = Val::Px(w);
        n.height = Val::Px(h);
        bg.0 = color;
    }
    if let Ok((mut n, mut bg)) = dot.single_mut() {
        n.left = Val::Px(c.x - dot_r);
        n.top = Val::Px(c.y - dot_r);
        n.width = Val::Px(dot_r * 2.0);
        n.height = Val::Px(dot_r * 2.0);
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


pub(crate) fn hud_score(game: Res<Game>, mut score: Query<&mut Text, (With<ScoreText>, Without<AreaText>)>, mut area: Query<&mut Text, (With<AreaText>, Without<ScoreText>)>) {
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

pub(crate) fn hud_banner(mut game: ResMut<Game>, time: Res<Time>, mut q: Query<&mut Text, With<BannerText>>) {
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
pub(crate) fn hud_reload(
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
pub(crate) fn hud_icons(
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
pub(crate) fn damage_overlay(mut game: ResMut<Game>, time: Res<Time>, mut q: Query<(&DamageEdge, &mut BackgroundColor)>) {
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

pub(crate) fn phase_control(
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

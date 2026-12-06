//! Giriş ekranı, duraklatma menüsü, ayarlar ekranı ve göreli fare nişanı.
//! Oyun akışı `MenuState.screen` ile yönetilir; oyun sistemleri yalnız `Screen::Playing` iken çalışır.
#![allow(unused_imports)]
use bevy::audio::AudioSinkPlayback;
use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;
use bevy::window::{CursorGrabMode, PrimaryWindow, WindowFocused};
use crate::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Screen {
    Title,
    Playing,
    Paused,
    Settings,
}

#[derive(Resource)]
pub(crate) struct MenuState {
    pub(crate) screen: Screen,
    /// ayarlardan "Geri" ile dönülecek ekran
    pub(crate) back: Screen,
    built: Option<Screen>,
    /// debug ekran görüntüsü başlangıcı (0 yok, 1 oyun, 2 boş şarjör)
    debug_start: u8,
}

impl MenuState {
    pub(crate) fn new(bot: bool) -> Self {
        let mut screen = if bot { Screen::Playing } else { Screen::Title };
        // yalnız debug derlemede (ekran görüntüsü için) RUSTCOP_SCREEN: settings = ayarlar, pause = duraklatma,
        // play = doğrudan oyun, empty = oyun + boş şarjör ve 2 can
        let mut debug_start = 0;
        if cfg!(debug_assertions) && !bot {
            match std::env::var("RUSTCOP_SCREEN").as_deref() {
                Ok("settings") => screen = Screen::Settings,
                Ok("pause") => screen = Screen::Paused,
                Ok("play") => (screen, debug_start) = (Screen::Playing, 1),
                Ok("empty") => (screen, debug_start) = (Screen::Playing, 2),
                _ => {}
            }
        }
        Self { screen, back: Screen::Title, built: None, debug_start }
    }
    /// giriş ekranı ya da giriş ekranından açılan ayarlar (oyun arka planda değil)
    fn title_like(&self) -> bool {
        self.screen == Screen::Title || (self.screen == Screen::Settings && self.back == Screen::Title)
    }
}

/// Çalışma koşulu: oyun oynanıyor (menü/duraklatma yok).
pub(crate) fn playing(menu: Res<MenuState>) -> bool {
    menu.screen == Screen::Playing
}

/// Göreli nişan durumu: `pos` kesirli sanal nişan, `set` imlece en son yazılan (fiziksel piksele yuvarlanmış) konum.
#[derive(Resource, Default)]
pub(crate) struct Aim {
    pos: Vec2,
    set: Vec2,
    active: bool,
    /// yeni oyun: nişan ekran ortasından başlar
    fresh: bool,
    /// pencere odağının en son geri geldiği an (gerçek zaman, sn)
    refocus: Option<f32>,
    /// odağı geri veren tıklama: bu kısa süre içinde başlayan tıklama ateş / şarjör sayılmaz (weapon.rs shoot)
    pub(crate) block_click: bool,
}

/// Odağı veren tıklamanın yok sayıldığı süre (sn). Odak olayı ile tıklama aynı ya da ardışık karelerde gelebilir.
const REFOCUS_GRACE: f32 = 0.25;

/// Pencere odağı gidince (alt-tab, Win tuşu, bildirim) oyun duraklatılır: düşmanlar ateşe devam etmesin.
/// Odak geri gelince o an kaydedilir; aim_input bu süreden sonra tıklamaya izin verir. Bot kipinde yok.
pub(crate) fn focus_pause(mut events: EventReader<WindowFocused>, mut menu: ResMut<MenuState>, mut aim: ResMut<Aim>, bot: Res<Bot>, real: Res<Time<Real>>) {
    for ev in events.read() {
        if bot.on {
            continue;
        }
        if ev.focused {
            aim.refocus = Some(real.elapsed_secs());
        } else if menu.screen == Screen::Playing {
            menu.screen = Screen::Paused;
        }
    }
}

#[derive(Component)]
pub(crate) struct MenuRoot;
#[derive(Component)]
pub(crate) struct ResultsRoot;
#[derive(Component)]
pub(crate) struct HiddenByMenu;
#[derive(Component)]
pub(crate) struct Hover(bool);

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Action {
    Start,
    Settings,
    Quit,
    Resume,
    MainMenu,
    Back,
    Defaults,
    Step(SetField, i32),
}

#[derive(Component)]
pub(crate) struct MenuButton(Action);
#[derive(Component)]
pub(crate) struct Slider(SetField);
#[derive(Component)]
pub(crate) struct ValueText(SetField);


// ---------------------------------------------------------------- göreli nişan

/// Oyunda imleç gizlenir ve pencereye hapsedilir; imlecin bu karedeki yer değiştirmesi hassasiyetle
/// çarpılıp sanal nişana eklenir ve imleç oraya geri yazılır. Böylece diğer sistemler
/// `window.cursor_position()` ile sanal nişanı okur. Hassasiyet 1.0 = sistem imleciyle birebir (eski his,
/// Windows işaretçi ivmesi dahil). Menülerde normal görünür imleç kullanılır.
pub(crate) fn aim_input(
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    menu: Res<MenuState>,
    game: Res<Game>,
    settings: Res<GameSettings>,
    bot: Res<Bot>,
    real: Res<Time<Real>>,
    mut aim: ResMut<Aim>,
) {
    if bot.on {
        return;
    }
    let Ok(mut w) = windows.single_mut() else { return };
    // odak yoksa ya da yeni geldiyse tıklama ateş sayılmaz
    aim.block_click = !w.focused || aim.refocus.is_some_and(|t| real.elapsed_secs() - t < REFOCUS_GRACE);
    let size = Vec2::new(w.width(), w.height());
    let max = (size - Vec2::ONE).max(Vec2::ZERO);
    let scale = w.scale_factor();
    let grab = menu.screen == Screen::Playing && game.phase == Phase::Playing && w.focused;
    if grab {
        if !aim.active {
            aim.active = true;
            if aim.fresh {
                aim.fresh = false;
                aim.pos = size * 0.5;
            }
            aim.pos = aim.pos.clamp(Vec2::ZERO, max);
            if w.cursor_options.grab_mode != CursorGrabMode::Confined {
                w.cursor_options.grab_mode = CursorGrabMode::Confined;
            }
            if w.cursor_options.visible {
                w.cursor_options.visible = false;
            }
        } else if let Some(os) = w.cursor_position() {
            let d = os - aim.set;
            if d.length_squared() < 1e-6 {
                return;
            }
            let s = settings.sens;
            aim.pos = (aim.pos + d * s).clamp(Vec2::ZERO, max);
        }
        // fiziksel piksele yuvarla: sistem imleci aynı değeri bildirir, boşta titreme olmaz
        let set = (aim.pos * scale).round() / scale;
        aim.set = set;
        w.set_cursor_position(Some(set));
    } else if aim.active {
        aim.active = false;
        w.cursor_options.grab_mode = CursorGrabMode::None;
        w.cursor_options.visible = true;
    } else if !w.cursor_options.visible && menu.screen != Screen::Playing {
        w.cursor_options.visible = true;
    } else if !w.cursor_options.visible && game.phase != Phase::Playing {
        w.cursor_options.visible = true;
    }
}

// ---------------------------------------------------------------- arayüz parçaları

/// Düğme metni (üzerine gelince rengi değişir).
#[derive(Component)]
pub(crate) struct ButtonLabel;

/// Düğme görünümü: eğik plaka (menü), tuş (küçük - + < >), satır (aç/kapa anahtarı).
#[derive(Component, Clone, Copy, PartialEq)]
pub(crate) enum Look {
    Plate,
    Key,
    Row,
}

/// Ayar değerine bağlı parça: kaydırıcı dolgusu/topuzu, anahtar topuzu/yatağı.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Bind {
    Fill,
    Knob,
    Switch,
    SwitchTrack,
}
#[derive(Component)]
pub(crate) struct UiBind(SetField, Bind);

const INK_TEXT: Color = Color::srgb(0.06, 0.05, 0.04);

fn button(p: &mut ChildSpawnerCommands, font: &Handle<Font>, art: &UiArt, label: &str, action: Action, width: f32, height: f32, size: f32) {
    let wide = width > 80.0;
    let mut e = p.spawn((
        Button,
        MenuButton(action),
        Hover(false),
        Node {
            width: Val::Px(width),
            height: Val::Px(height),
            padding: UiRect::left(Val::Px(if wide { width * 0.09 + 14.0 } else { 0.0 })),
            border: if wide { UiRect::ZERO } else { UiRect::new(Val::Px(1.5), Val::Px(1.5), Val::Px(1.5), Val::Px(3.0)) },
            align_items: AlignItems::Center,
            justify_content: if wide { JustifyContent::FlexStart } else { JustifyContent::Center },
            ..default()
        },
    ));
    if wide {
        e.insert((Look::Plate, plate(art, BTN_FILL), BackgroundColor(Color::NONE)));
    } else {
        e.insert((Look::Key, BackgroundColor(INK), BorderColor(CREAM), BorderRadius::all(Val::Px(3.0))));
    }
    e.with_children(|b| {
        b.spawn((ButtonLabel, text(font, label, size, CREAM)));
    });
}

fn overlay<'a>(commands: &'a mut Commands, alpha: f32) -> EntityCommands<'a> {
    commands.spawn((
        MenuRoot,
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(Color::srgba(0.02, 0.018, 0.015, alpha)),
        GlobalZIndex(50),
    ))
}

/// Çerçeveli pano: üstte ve altta ikaz şeridi, pas turuncusu kenar.
fn frame_panel(root: &mut ChildSpawnerCommands, art: &UiArt, pad: f32, f: impl FnOnce(&mut ChildSpawnerCommands)) {
    root.spawn((
        Node { flex_direction: FlexDirection::Column, border: UiRect::all(Val::Px(2.0)), ..default() },
        BackgroundColor(Color::srgba(0.04, 0.036, 0.032, 0.97)),
        BorderColor(RUST),
        BoxShadow::new(Color::srgba(0.0, 0.0, 0.0, 0.6), Val::Px(8.0), Val::Px(10.0), Val::Px(0.0), Val::Px(14.0)),
    ))
    .with_children(|p| {
        p.spawn((Node { width: Val::Percent(100.0), height: Val::Px(10.0), ..default() }, stripe(art, false)));
        p.spawn(Node { flex_direction: FlexDirection::Column, padding: UiRect::axes(Val::Px(pad), Val::Px(20.0)), row_gap: Val::Px(10.0), ..default() })
            .with_children(f);
        p.spawn((Node { width: Val::Percent(100.0), height: Val::Px(10.0), ..default() }, stripe(art, false)));
    });
}

/// Eğik başlık + pas turuncusu alt çizgi.
fn heading(p: &mut ChildSpawnerCommands, font: &Handle<Font>, s: &str) {
    p.spawn((Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(2.0), margin: UiRect::bottom(Val::Px(8.0)), ..default() }, tilt(-0.04)))
        .with_children(|h| {
            h.spawn(text(font, s, 54.0, YELLOW));
            h.spawn((Node { width: Val::Px(110.0), height: Val::Px(5.0), ..default() }, BackgroundColor(RUST)));
        });
}

fn hint(p: &mut ChildSpawnerCommands, font: &Handle<Font>, s: &str) {
    p.spawn(text(font, s, 17.0, DIM));
}

fn build_title(commands: &mut Commands, font: &Handle<Font>, art: &UiArt) {
    overlay(commands, 0.12).with_children(|root| {
        // sol koyu sütun (sağ kenarında dikey ikaz şeridi): menü okunur, liman sağda görünür
        root.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                bottom: Val::Px(0.0),
                width: Val::Px(560.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                padding: UiRect::left(Val::Px(64.0)),
                row_gap: Val::Px(12.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.028, 0.025, 0.8)),
        ))
        .with_children(|p| {
            p.spawn((Node { position_type: PositionType::Absolute, right: Val::Px(0.0), top: Val::Px(0.0), bottom: Val::Px(0.0), width: Val::Px(14.0), ..default() }, stripe(art, true)));
            // logo: rozet + RUST (pas) COP (sarı), eğik
            p.spawn((Node { align_items: AlignItems::Center, column_gap: Val::Px(12.0), ..default() }, tilt(-0.06))).with_children(|l| {
                l.spawn((Node { width: Val::Px(80.0), height: Val::Px(80.0), ..default() }, ImageNode::new(art.badge.clone())));
                l.spawn(text(font, "RUST", 96.0, RUST));
                l.spawn(text(font, "COP", 96.0, YELLOW));
            });
            p.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(10.0), margin: UiRect::left(Val::Px(8.0)), ..default() }).with_children(|r| {
                r.spawn((Node { padding: UiRect::axes(Val::Px(10.0), Val::Px(1.0)), ..default() }, BackgroundColor(YELLOW))).with_children(|t| {
                    t.spawn((Text::new("LİMAN OPERASYONU"), TextFont { font: font.clone(), font_size: 22.0, ..default() }, TextColor(INK_TEXT)));
                });
                r.spawn((Node { width: Val::Px(150.0), height: Val::Px(10.0), ..default() }, stripe(art, false)));
            });
            p.spawn(Node { height: Val::Px(26.0), ..default() });
            button(p, font, art, "Başla", Action::Start, 340.0, 56.0, 30.0);
            button(p, font, art, "Ayarlar", Action::Settings, 340.0, 56.0, 30.0);
            button(p, font, art, "Çıkış", Action::Quit, 340.0, 56.0, 30.0);
        });
        // sağ alt: tuş ipuçları
        root.spawn((
            Node { position_type: PositionType::Absolute, bottom: Val::Px(18.0), right: Val::Px(22.0), align_items: AlignItems::Center, column_gap: Val::Px(7.0), padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)), ..default() },
            BackgroundColor(INK),
        ))
        .with_children(|h| {
            keycap(h, font, "SOL TIK");
            hint(h, font, "ateş");
            h.spawn(Node { width: Val::Px(8.0), ..default() });
            keycap(h, font, "SAĞ TIK");
            keycap(h, font, "R");
            hint(h, font, "/ ekran kenarına ateş: şarjör");
            h.spawn(Node { width: Val::Px(8.0), ..default() });
            keycap(h, font, "ESC");
            hint(h, font, "duraklat");
        });
    });
}

fn build_pause(commands: &mut Commands, font: &Handle<Font>, art: &UiArt) {
    overlay(commands, 0.5).with_children(|root| {
        frame_panel(root, art, 44.0, |p| {
            heading(p, font, "DURAKLATILDI");
            button(p, font, art, "Devam", Action::Resume, 320.0, 52.0, 28.0);
            button(p, font, art, "Ayarlar", Action::Settings, 320.0, 52.0, 28.0);
            button(p, font, art, "Ana menü", Action::MainMenu, 320.0, 52.0, 28.0);
            button(p, font, art, "Çıkış", Action::Quit, 320.0, 52.0, 28.0);
            p.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(8.0), margin: UiRect::top(Val::Px(6.0)), ..default() }).with_children(|h| {
                keycap(h, font, "ESC");
                hint(h, font, "devam");
            });
        });
    });
}

fn switch_on(s: &GameSettings, f: SetField) -> bool {
    match f {
        SetField::Fullscreen => s.fullscreen,
        SetField::Shake => s.shake,
        _ => false,
    }
}

fn build_settings(commands: &mut Commands, font: &Handle<Font>, art: &UiArt, s: &GameSettings, dark: bool) {
    overlay(commands, if dark { 0.62 } else { 0.5 }).with_children(|root| {
        frame_panel(root, art, 40.0, |p| {
            heading(p, font, "AYARLAR");
            for f in FIELDS {
                p.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(12.0), height: Val::Px(46.0), ..default() }).with_children(|row| {
                    row.spawn(Node { width: Val::Px(230.0), ..default() }).with_children(|l| {
                        l.spawn(text(font, GameSettings::label(f), 24.0, CREAM));
                    });
                    let slider = s.norm(f).is_some();
                    let toggle = matches!(f, SetField::Fullscreen | SetField::Shake);
                    if toggle {
                        // aç/kapa anahtarı: tüm satır tıklanır
                        row.spawn((
                            Button,
                            MenuButton(Action::Step(f, 1)),
                            Hover(false),
                            Look::Row,
                            Node { width: Val::Px(364.0), height: Val::Px(40.0), align_items: AlignItems::Center, column_gap: Val::Px(14.0), padding: UiRect::left(Val::Px(4.0)), ..default() },
                            BackgroundColor(Color::NONE),
                            BorderRadius::all(Val::Px(3.0)),
                        ))
                        .with_children(|b| {
                            b.spawn((
                                UiBind(f, Bind::SwitchTrack),
                                Node { width: Val::Px(66.0), height: Val::Px(28.0), border: UiRect::all(Val::Px(2.0)), ..default() },
                                BackgroundColor(if switch_on(s, f) { YELLOW } else { Color::srgb(0.2, 0.19, 0.18) }),
                                BorderColor(CREAM),
                                BorderRadius::all(Val::Px(14.0)),
                            ))
                            .with_children(|t| {
                                t.spawn((
                                    UiBind(f, Bind::Switch),
                                    Node { position_type: PositionType::Absolute, top: Val::Px(2.0), left: Val::Px(if switch_on(s, f) { 38.0 } else { 2.0 }), width: Val::Px(20.0), height: Val::Px(20.0), ..default() },
                                    BackgroundColor(CREAM),
                                    BorderRadius::MAX,
                                ));
                            });
                            b.spawn((ValueText(f), text(font, &s.value_text(f), 24.0, YELLOW)));
                        });
                        return;
                    }
                    button(row, font, art, if slider { "-" } else { "<" }, Action::Step(f, -1), 40.0, 40.0, 26.0);
                    if slider {
                        let n = s.norm(f).unwrap_or(0.0);
                        row.spawn((
                            Button,
                            Slider(f),
                            RelativeCursorPosition::default(),
                            Node { width: Val::Px(260.0), height: Val::Px(36.0), align_items: AlignItems::Center, ..default() },
                        ))
                        .with_children(|track| {
                            track
                                .spawn((
                                    Node { width: Val::Percent(100.0), height: Val::Px(10.0), ..default() },
                                    BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.65)),
                                    Outline::new(Val::Px(1.0), Val::ZERO, Color::srgba(1.0, 0.96, 0.88, 0.35)),
                                ))
                                .with_children(|t| {
                                    t.spawn((UiBind(f, Bind::Fill), Node { width: Val::Percent(n * 100.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(RUST)));
                                });
                            track.spawn((
                                UiBind(f, Bind::Knob),
                                Node {
                                    position_type: PositionType::Absolute,
                                    left: Val::Percent(n * 100.0),
                                    top: Val::Px(4.0),
                                    margin: UiRect::left(Val::Px(-7.0)),
                                    width: Val::Px(14.0),
                                    height: Val::Px(28.0),
                                    border: UiRect::all(Val::Px(2.0)),
                                    ..default()
                                },
                                BackgroundColor(YELLOW),
                                BorderColor(INK_TEXT),
                                BorderRadius::all(Val::Px(2.0)),
                            ));
                        });
                    } else {
                        row.spawn((Node { width: Val::Px(260.0), height: Val::Px(36.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }, BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.5))))
                            .with_children(|v| {
                                v.spawn((ValueText(f), text(font, &s.value_text(f), 24.0, YELLOW)));
                            });
                    }
                    button(row, font, art, if slider { "+" } else { ">" }, Action::Step(f, 1), 40.0, 40.0, 26.0);
                    row.spawn(Node { width: Val::Px(90.0), justify_content: JustifyContent::FlexEnd, ..default() }).with_children(|v| {
                        if slider {
                            v.spawn((ValueText(f), text(font, &s.value_text(f), 24.0, YELLOW)));
                        }
                    });
                });
            }
            if fps_env_override() {
                hint(p, font, "Not: FPS sınırı ortam değişkeniyle (RUSTCOP_FPS_CAP / RUSTCOP_NOVSYNC) belirleniyor.");
            }
            p.spawn(Node { column_gap: Val::Px(16.0), align_items: AlignItems::Center, margin: UiRect::top(Val::Px(12.0)), ..default() }).with_children(|b| {
                button(b, font, art, "Varsayılana dön", Action::Defaults, 290.0, 50.0, 26.0);
                button(b, font, art, "Geri", Action::Back, 200.0, 50.0, 26.0);
                b.spawn(Node { width: Val::Px(10.0), ..default() });
                keycap(b, font, "ESC");
                hint(b, font, "geri");
            });
        });
    });
}

// ---------------------------------------------------------------- sistemler (PostUpdate)

/// Yeni oyun: aktörleri kaldır, oyun durumunu sıfırla, dünyayı (variller, araba, efekt artıkları) baştan kur.
/// Tek yol: menüdeki "Başla" / "Ana menü" ve sonuç / oyun bitti ekranındaki tıklama (hud.rs phase_control).
pub(crate) fn reset_run(commands: &mut Commands, game: &mut Game, actors: &Query<Entity, With<Actor>>, aim: &mut Aim) {
    for e in actors {
        commands.entity(e).despawn();
    }
    *game = Game::default();
    aim.fresh = true;
    commands.queue(reset_world);
}

/// Önceki oyunun dünyadaki izleri: patlama / duman / kıvılcım / uçan parça / izli mermi / açılır yazı,
/// kurşun deliği ve is lekesi silinir; variller ve araba (parçalar, kademe, hasar, çökme, ateş/duman)
/// Startup'taki kurulum sistemleriyle yeniden kurulur.
fn reset_world(world: &mut World) {
    use bevy::ecs::system::RunSystemOnce;
    let marks: Vec<Handle<Mesh>> = [world.get_resource::<Art>().map(|a| a.hole.clone()), world.get_resource::<BarrelArt>().map(|b| b.scorch.clone())]
        .into_iter()
        .flatten()
        .collect();
    let mut doomed: Vec<Entity> = world
        .query_filtered::<Entity, Or<(With<Fireball>, With<BlastLight>, With<Debris>, With<Flying>, With<Puff>, With<Tracer>, With<Popup>, With<Barrel>)>>()
        .iter(world)
        .collect();
    doomed.extend(world.query::<(Entity, &Mesh3d)>().iter(world).filter(|(_, m)| marks.contains(&m.0)).map(|(e, _)| e));
    if let Some(car) = world.get_resource::<Car>() {
        doomed.push(car.root);
    }
    for e in doomed {
        // çocuklar ebeveynle birlikte silinmiş olabilir
        if let Ok(em) = world.get_entity_mut(e) {
            em.despawn();
        }
    }
    let _ = world.run_system_once(setup_barrels);
    let _ = world.run_system_once(setup_car);
}

/// Esc: oyunda duraklatır, duraklatmada devam eder, ayarlarda geri döner. Bot kipinde yok.
pub(crate) fn escape_key(keys: Res<ButtonInput<KeyCode>>, mut menu: ResMut<MenuState>, bot: Res<Bot>) {
    if bot.on || !keys.just_pressed(KeyCode::Escape) {
        return;
    }
    menu.screen = match menu.screen {
        Screen::Playing => Screen::Paused,
        Screen::Paused => Screen::Playing,
        Screen::Settings => menu.back,
        Screen::Title => Screen::Title,
    };
}

/// Düğmeler: üzerine gelince vurgu + "tik", basınca "klik" ve eylem.
/// PostUpdate'te çalışır: "Başla/Devam" tıklaması aynı karede ateş olarak sayılmaz.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn menu_buttons(
    mut commands: Commands,
    mut q: Query<(&Interaction, &MenuButton, &mut Hover, &mut BackgroundColor, Option<&mut ImageNode>, &mut Node, &Look, &Children), Changed<Interaction>>,
    mut labels: Query<&mut TextColor, With<ButtonLabel>>,
    mut menu: ResMut<MenuState>,
    mut settings: ResMut<GameSettings>,
    mut game: ResMut<Game>,
    actors: Query<Entity, With<Actor>>,
    sfx: Option<Res<Sfx>>,
    mut exit: EventWriter<AppExit>,
    mut aim: ResMut<Aim>,
) {
    if menu.debug_start > 0 {
        aim.fresh = true;
        if menu.debug_start == 2 {
            game.ammo = 0;
            game.lives = 2;
        }
        menu.debug_start = 0;
    }
    for (inter, btn, mut hover, mut bg, img, mut node, look, kids) in &mut q {
        // görünüm: plaka üzerine gelince sarıya döner ve sağa kayar, basınca pas turuncusu
        let (fill, label, shift) = match (*inter, *look) {
            (Interaction::None, Look::Row) => (Color::NONE, CREAM, 0.0),
            (Interaction::Hovered, Look::Row) => (Color::srgba(1.0, 0.8, 0.1, 0.14), CREAM, 0.0),
            (Interaction::Pressed, Look::Row) => (Color::srgba(0.86, 0.36, 0.1, 0.35), CREAM, 0.0),
            (Interaction::None, _) => (BTN_FILL, CREAM, 0.0),
            (Interaction::Hovered, _) => (YELLOW, INK_TEXT, 12.0),
            (Interaction::Pressed, _) => (RUST, CREAM, 16.0),
        };
        if let Some(mut img) = img {
            img.color = fill;
            node.margin.left = Val::Px(shift);
        } else {
            bg.0 = fill;
        }
        for k in kids.iter() {
            if let Ok(mut c) = labels.get_mut(k) {
                c.0 = label;
            }
        }
        match *inter {
            Interaction::None => {
                hover.0 = false;
            }
            Interaction::Hovered => {
                if !hover.0 {
                    hover.0 = true;
                    if let Some(s) = &sfx {
                        play(&mut commands, &s.tick, 0.35, 1.25);
                    }
                }
            }
            Interaction::Pressed => {
                hover.0 = true;
                if let Some(s) = &sfx {
                    play(&mut commands, &s.click, 0.7, 1.0);
                }
                match btn.0 {
                    Action::Start => {
                        reset_run(&mut commands, &mut game, &actors, &mut aim);
                        menu.screen = Screen::Playing;
                    }
                    Action::Settings => {
                        menu.back = menu.screen;
                        menu.screen = Screen::Settings;
                    }
                    Action::Quit => {
                        exit.write(AppExit::Success);
                    }
                    Action::Resume => menu.screen = Screen::Playing,
                    Action::MainMenu => {
                        reset_run(&mut commands, &mut game, &actors, &mut aim);
                        menu.screen = Screen::Title;
                    }
                    Action::Back => menu.screen = menu.back,
                    Action::Defaults => {
                        if *settings != GameSettings::default() {
                            *settings = GameSettings::default();
                        }
                    }
                    Action::Step(f, d) => settings.step(f, d),
                }
            }
        }
    }
}

/// Kaydırıcı: basılı tutup sürükleyerek değer verilir.
pub(crate) fn sliders(q: Query<(&Interaction, &RelativeCursorPosition, &Slider)>, mouse: Res<ButtonInput<MouseButton>>, mut settings: ResMut<GameSettings>) {
    if !mouse.pressed(MouseButton::Left) {
        return;
    }
    for (inter, rel, slider) in &q {
        if *inter != Interaction::Pressed {
            continue;
        }
        let Some(n) = rel.normalized else { continue };
        let mut next = settings.clone();
        next.set_norm(slider.0, n.x);
        if next != *settings {
            *settings = next;
        }
    }
}

/// Ekran değişince menüyü yeniden kur.
pub(crate) fn build_menus(mut commands: Commands, mut menu: ResMut<MenuState>, roots: Query<Entity, With<MenuRoot>>, font: Option<Res<UiFont>>, art: Option<Res<UiArt>>, settings: Res<GameSettings>) {
    if menu.built == Some(menu.screen) {
        return;
    }
    let (Some(font), Some(art)) = (font, art) else { return };
    for e in &roots {
        commands.entity(e).despawn();
    }
    match menu.screen {
        Screen::Title => build_title(&mut commands, &font.0, &art),
        Screen::Paused => build_pause(&mut commands, &font.0, &art),
        Screen::Settings => build_settings(&mut commands, &font.0, &art, &settings, menu.back == Screen::Title),
        Screen::Playing => {}
    }
    menu.built = Some(menu.screen);
}

/// Sonuç / oyun bitti ekranında "Ana menü" düğmesi (başka yere tıklamak eskisi gibi yeniden başlatır).
pub(crate) fn results_button(mut commands: Commands, menu: Res<MenuState>, game: Res<Game>, bot: Res<Bot>, roots: Query<Entity, With<ResultsRoot>>, font: Option<Res<UiFont>>, art: Option<Res<UiArt>>) {
    let want = !bot.on && menu.screen == Screen::Playing && game.phase != Phase::Playing && game.phase_t > 1.0;
    if want == !roots.is_empty() {
        return;
    }
    if !want {
        for e in &roots {
            commands.entity(e).despawn();
        }
        return;
    }
    let (Some(font), Some(art)) = (font, art) else { return };
    commands
        .spawn((
            ResultsRoot,
            Node { position_type: PositionType::Absolute, bottom: Val::Px(70.0), width: Val::Percent(100.0), justify_content: JustifyContent::Center, ..default() },
            GlobalZIndex(60),
        ))
        .with_children(|p| {
            button(p, &font.0, &art, "Ana menü", Action::MainMenu, 260.0, 50.0, 26.0);
        });
}

/// Ayar değerlerini (yazı ve kaydırıcı doluluğu) güncelle.
pub(crate) fn refresh_values(settings: Res<GameSettings>, mut texts: Query<(&ValueText, &mut Text)>, fresh: Query<(), Added<ValueText>>, mut binds: Query<(&UiBind, &mut Node, Option<&mut BackgroundColor>)>) {
    // metinler yalnız ayar değişince ya da yeni oluşunca yeniden yazılır (her karede String üretilmez)
    if settings.is_changed() || !fresh.is_empty() {
        for (v, mut t) in &mut texts {
            let s = settings.value_text(v.0);
            if t.0 != s {
                t.0 = s;
            }
        }
    }
    for (b, mut n, bg) in &mut binds {
        let v = Val::Percent(settings.norm(b.0).unwrap_or(0.0) * 100.0);
        let on = switch_on(&settings, b.0);
        match b.1 {
            Bind::Fill => {
                if n.width != v {
                    n.width = v;
                }
            }
            Bind::Knob => {
                if n.left != v {
                    n.left = v;
                }
            }
            Bind::Switch => {
                let x = Val::Px(if on { 38.0 } else { 2.0 });
                if n.left != x {
                    n.left = x;
                }
            }
            Bind::SwitchTrack => {
                if let Some(mut bg) = bg {
                    let c = if on { YELLOW } else { Color::srgb(0.2, 0.19, 0.18) };
                    if bg.0 != c {
                        bg.0 = c;
                    }
                }
            }
        }
    }
}

/// Ekran geçişlerinin yan etkileri: oyun dışında sanal zaman durur (düşman, ray, zamanlayıcı, animasyon);
/// duraklatmada çalan sesler de bekletilir, oyuna dönünce sürer.
pub(crate) fn screen_effects(menu: Res<MenuState>, mut prev: Local<Option<Screen>>, mut vtime: ResMut<Time<Virtual>>, sinks: Query<&AudioSink>) {
    if *prev == Some(menu.screen) {
        return;
    }
    *prev = Some(menu.screen);
    if menu.screen == Screen::Playing {
        vtime.unpause();
    } else {
        vtime.pause();
    }
    let freeze = menu.screen == Screen::Paused || (menu.screen == Screen::Settings && menu.back == Screen::Paused);
    for s in &sinks {
        if freeze {
            s.pause();
        } else {
            s.play();
        }
    }
}

/// Giriş ekranında HUD ve silah gizlenir; menülerde ve sonuç ekranında nişangâh gizlenir (sistem imleci görünür).
#[allow(clippy::type_complexity)]
pub(crate) fn hud_visibility(
    mut commands: Commands,
    menu: Res<MenuState>,
    game: Res<Game>,
    bot: Res<Bot>,
    mut roots: Query<(Entity, &mut Visibility, Has<CrossLine>, Has<CrossDot>, Has<HiddenByMenu>), (With<Node>, Without<ChildOf>, Without<MenuRoot>, Without<ResultsRoot>, Without<HitMark>)>,
    mut gun: Query<(Entity, &mut Visibility, Has<HiddenByMenu>), (With<ViewGun>, Without<Node>)>,
) {
    if bot.on {
        return;
    }
    let title = menu.title_like();
    let cross_hide = !(menu.screen == Screen::Playing && game.phase == Phase::Playing);
    for (e, mut vis, line, dot, marked) in &mut roots {
        let hide = title || ((line || dot) && cross_hide);
        if hide && *vis != Visibility::Hidden {
            *vis = Visibility::Hidden;
            commands.entity(e).insert(HiddenByMenu);
        } else if !hide && marked {
            *vis = Visibility::Inherited;
            commands.entity(e).remove::<HiddenByMenu>();
        }
    }
    for (e, mut vis, marked) in &mut gun {
        if title && *vis != Visibility::Hidden {
            *vis = Visibility::Hidden;
            commands.entity(e).insert(HiddenByMenu);
        } else if !title && marked {
            *vis = Visibility::Inherited;
            commands.entity(e).remove::<HiddenByMenu>();
        }
    }
}

/// Giriş ekranı arka planı: liman başlangıç kamerası yavaşça sağa sola bakar (gerçek zamanla).
pub(crate) fn title_camera(menu: Res<MenuState>, game: Res<Game>, real: Res<Time<Real>>, mut cam: Query<&mut Transform, With<Camera3d>>) {
    if !menu.title_like() {
        return;
    }
    let Ok(mut tf) = cam.single_mut() else { return };
    let t = real.elapsed_secs();
    let base = game.base;
    tf.translation = base.translation + Vec3::new(0.0, 0.12 * (t * 0.21).sin(), 0.0);
    tf.rotation = Quat::from_rotation_y(0.08 * (t * 0.13).sin()) * base.rotation;
}

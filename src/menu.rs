//! Giriş ekranı, duraklatma menüsü, ayarlar ekranı ve göreli fare nişanı.
//! Oyun akışı `MenuState.screen` ile yönetilir; oyun sistemleri yalnız `Screen::Playing` iken çalışır.
#![allow(unused_imports)]
use bevy::audio::AudioSinkPlayback;
use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;
use bevy::window::{CursorGrabMode, PrimaryWindow};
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
}

impl MenuState {
    pub(crate) fn new(bot: bool) -> Self {
        let mut screen = if bot { Screen::Playing } else { Screen::Title };
        // yalnız debug derlemede: RUSTCOP_SCREEN=settings ayarlar ekranını doğrudan açar (ekran görüntüsü için)
        if cfg!(debug_assertions) && !bot && std::env::var("RUSTCOP_SCREEN").as_deref() == Ok("settings") {
            screen = Screen::Settings;
        }
        Self { screen, back: Screen::Title, built: None }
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
pub(crate) struct SliderFill(SetField);
#[derive(Component)]
pub(crate) struct ValueText(SetField);

const BTN_BG: Color = Color::srgba(0.03, 0.04, 0.06, 0.72);
const BTN_HOVER: Color = Color::srgba(1.0, 0.72, 0.18, 0.22);
const BTN_PRESS: Color = Color::srgba(1.0, 0.72, 0.18, 0.55);
const BTN_EDGE: Color = Color::srgba(1.0, 1.0, 1.0, 0.25);
const DIM: Color = Color::srgba(1.0, 1.0, 1.0, 0.6);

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
    mut aim: ResMut<Aim>,
) {
    if bot.on {
        return;
    }
    let Ok(mut w) = windows.single_mut() else { return };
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

fn button(p: &mut ChildSpawnerCommands, font: &Handle<Font>, label: &str, action: Action, width: f32, height: f32, size: f32) {
    p.spawn((
        Button,
        MenuButton(action),
        Hover(false),
        Node {
            width: Val::Px(width),
            height: Val::Px(height),
            padding: UiRect::left(Val::Px(if width > 80.0 { 18.0 } else { 0.0 })),
            border: UiRect::left(Val::Px(3.0)),
            align_items: AlignItems::Center,
            justify_content: if width > 80.0 { JustifyContent::FlexStart } else { JustifyContent::Center },
            ..default()
        },
        BackgroundColor(BTN_BG),
        BorderColor(BTN_EDGE),
    ))
    .with_children(|b| {
        b.spawn(text(font, label, size, HUD_WHITE));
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
        BackgroundColor(Color::srgba(0.01, 0.02, 0.04, alpha)),
        GlobalZIndex(50),
    ))
}

fn build_title(commands: &mut Commands, font: &Handle<Font>) {
    overlay(commands, 0.35).with_children(|root| {
        // sol tarafta koyu şerit: menü okunur, liman sağda görünür
        root.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                bottom: Val::Px(0.0),
                width: Val::Px(560.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                padding: UiRect::left(Val::Px(96.0)),
                row_gap: Val::Px(12.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.01, 0.02, 0.04, 0.6)),
        ))
        .with_children(|p| {
            p.spawn(text(font, "RUST COP", 112.0, ACCENT));
            p.spawn(text(font, "LİMAN OPERASYONU", 24.0, DIM));
            p.spawn((Node { width: Val::Px(340.0), height: Val::Px(3.0), margin: UiRect::vertical(Val::Px(18.0)), ..default() }, BackgroundColor(ACCENT)));
            button(p, font, "Başla", Action::Start, 320.0, 54.0, 30.0);
            button(p, font, "Ayarlar", Action::Settings, 320.0, 54.0, 30.0);
            button(p, font, "Çıkış", Action::Quit, 320.0, 54.0, 30.0);
        });
        root.spawn((
            Node { position_type: PositionType::Absolute, bottom: Val::Px(22.0), right: Val::Px(28.0), ..default() },
        ))
        .with_children(|p| {
            p.spawn(text(font, "Sol tık: ateş   ·   Sağ tık / R / ekran kenarına ateş: şarjör   ·   Esc: duraklat", 18.0, DIM));
        });
    });
}

fn build_pause(commands: &mut Commands, font: &Handle<Font>) {
    overlay(commands, 0.55).with_children(|root| {
        root.spawn((
            Node {
                flex_direction: FlexDirection::Column,
                padding: UiRect::axes(Val::Px(36.0), Val::Px(28.0)),
                row_gap: Val::Px(12.0),
                border: UiRect::left(Val::Px(3.0)),
                ..default()
            },
            BackgroundColor(PANEL),
            BorderColor(ACCENT),
        ))
        .with_children(|p| {
            p.spawn(text(font, "DURAKLATILDI", 48.0, ACCENT));
            p.spawn((Node { height: Val::Px(8.0), ..default() },));
            button(p, font, "Devam", Action::Resume, 300.0, 50.0, 28.0);
            button(p, font, "Ayarlar", Action::Settings, 300.0, 50.0, 28.0);
            button(p, font, "Ana menü", Action::MainMenu, 300.0, 50.0, 28.0);
            button(p, font, "Çıkış", Action::Quit, 300.0, 50.0, 28.0);
        });
    });
}

fn build_settings(commands: &mut Commands, font: &Handle<Font>, s: &GameSettings, dark: bool) {
    overlay(commands, if dark { 0.7 } else { 0.6 }).with_children(|root| {
        root.spawn((
            Node {
                flex_direction: FlexDirection::Column,
                padding: UiRect::axes(Val::Px(40.0), Val::Px(28.0)),
                row_gap: Val::Px(10.0),
                border: UiRect::left(Val::Px(3.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.04, 0.06, 0.82)),
            BorderColor(ACCENT),
        ))
        .with_children(|p| {
            p.spawn(text(font, "AYARLAR", 48.0, ACCENT));
            p.spawn((Node { height: Val::Px(6.0), ..default() },));
            for f in FIELDS {
                p.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(12.0), height: Val::Px(46.0), ..default() }).with_children(|row| {
                    row.spawn(Node { width: Val::Px(230.0), ..default() }).with_children(|l| {
                        l.spawn(text(font, GameSettings::label(f), 26.0, HUD_WHITE));
                    });
                    let slider = s.norm(f).is_some();
                    button(row, font, if slider { "-" } else { "<" }, Action::Step(f, -1), 40.0, 40.0, 28.0);
                    if slider {
                        row.spawn((
                            Button,
                            Slider(f),
                            RelativeCursorPosition::default(),
                            Node { width: Val::Px(260.0), height: Val::Px(36.0), align_items: AlignItems::Center, ..default() },
                        ))
                        .with_children(|track| {
                            track
                                .spawn((
                                    Node { width: Val::Percent(100.0), height: Val::Px(8.0), ..default() },
                                    BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.14)),
                                    BorderRadius::all(Val::Px(2.0)),
                                ))
                                .with_children(|t| {
                                    t.spawn((
                                        SliderFill(f),
                                        Node { width: Val::Percent(s.norm(f).unwrap_or(0.0) * 100.0), height: Val::Percent(100.0), ..default() },
                                        BackgroundColor(ACCENT),
                                        BorderRadius::all(Val::Px(2.0)),
                                    ));
                                });
                        });
                    } else {
                        row.spawn(Node { width: Val::Px(260.0), justify_content: JustifyContent::Center, ..default() }).with_children(|v| {
                            v.spawn((ValueText(f), text(font, &s.value_text(f), 26.0, ACCENT)));
                        });
                    }
                    button(row, font, if slider { "+" } else { ">" }, Action::Step(f, 1), 40.0, 40.0, 28.0);
                    row.spawn(Node { width: Val::Px(90.0), justify_content: JustifyContent::FlexEnd, ..default() }).with_children(|v| {
                        if slider {
                            v.spawn((ValueText(f), text(font, &s.value_text(f), 26.0, ACCENT)));
                        }
                    });
                });
            }
            if fps_env_override() {
                p.spawn(text(font, "Not: FPS sınırı ortam değişkeniyle (RUSTCOP_FPS_CAP / RUSTCOP_NOVSYNC) belirleniyor.", 17.0, DIM));
            }
            p.spawn(Node { column_gap: Val::Px(14.0), margin: UiRect::top(Val::Px(14.0)), ..default() }).with_children(|b| {
                button(b, font, "Varsayılana dön", Action::Defaults, 260.0, 48.0, 26.0);
                button(b, font, "Geri", Action::Back, 180.0, 48.0, 26.0);
            });
        });
    });
}

// ---------------------------------------------------------------- sistemler (PostUpdate)

/// Yeni oyun: aktörleri kaldır, oyun durumunu sıfırla (sonuç ekranındaki tıklamayla aynı yol).
fn reset_run(commands: &mut Commands, game: &mut Game, actors: &Query<Entity, With<Actor>>, aim: &mut Aim) {
    for e in actors {
        commands.entity(e).despawn();
    }
    *game = Game::default();
    aim.fresh = true;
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
    mut q: Query<(&Interaction, &MenuButton, &mut Hover, &mut BackgroundColor, &mut BorderColor), Changed<Interaction>>,
    mut menu: ResMut<MenuState>,
    mut settings: ResMut<GameSettings>,
    mut game: ResMut<Game>,
    actors: Query<Entity, With<Actor>>,
    sfx: Option<Res<Sfx>>,
    mut exit: EventWriter<AppExit>,
    mut aim: ResMut<Aim>,
) {
    for (inter, btn, mut hover, mut bg, mut edge) in &mut q {
        match *inter {
            Interaction::None => {
                hover.0 = false;
                bg.0 = BTN_BG;
                edge.0 = BTN_EDGE;
            }
            Interaction::Hovered => {
                if !hover.0 {
                    hover.0 = true;
                    if let Some(s) = &sfx {
                        play(&mut commands, &s.tick, 0.35, 1.25);
                    }
                }
                bg.0 = BTN_HOVER;
                edge.0 = ACCENT;
            }
            Interaction::Pressed => {
                hover.0 = true;
                bg.0 = BTN_PRESS;
                edge.0 = ACCENT;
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
pub(crate) fn build_menus(mut commands: Commands, mut menu: ResMut<MenuState>, roots: Query<Entity, With<MenuRoot>>, font: Option<Res<UiFont>>, settings: Res<GameSettings>) {
    if menu.built == Some(menu.screen) {
        return;
    }
    let Some(font) = font else { return };
    for e in &roots {
        commands.entity(e).despawn();
    }
    match menu.screen {
        Screen::Title => build_title(&mut commands, &font.0),
        Screen::Paused => build_pause(&mut commands, &font.0),
        Screen::Settings => build_settings(&mut commands, &font.0, &settings, menu.back == Screen::Title),
        Screen::Playing => {}
    }
    menu.built = Some(menu.screen);
}

/// Sonuç / oyun bitti ekranında "Ana menü" düğmesi (başka yere tıklamak eskisi gibi yeniden başlatır).
pub(crate) fn results_button(mut commands: Commands, menu: Res<MenuState>, game: Res<Game>, bot: Res<Bot>, roots: Query<Entity, With<ResultsRoot>>, font: Option<Res<UiFont>>) {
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
    let Some(font) = font else { return };
    commands
        .spawn((
            ResultsRoot,
            Node { position_type: PositionType::Absolute, bottom: Val::Px(70.0), width: Val::Percent(100.0), justify_content: JustifyContent::Center, ..default() },
            GlobalZIndex(60),
        ))
        .with_children(|p| {
            button(p, &font.0, "Ana menü", Action::MainMenu, 240.0, 48.0, 26.0);
        });
}

/// Ayar değerlerini (yazı ve kaydırıcı doluluğu) güncelle.
pub(crate) fn refresh_values(settings: Res<GameSettings>, mut texts: Query<(&ValueText, &mut Text)>, mut fills: Query<(&SliderFill, &mut Node)>) {
    for (v, mut t) in &mut texts {
        let s = settings.value_text(v.0);
        if t.0 != s {
            t.0 = s;
        }
    }
    for (f, mut n) in &mut fills {
        let w = Val::Percent(settings.norm(f.0).unwrap_or(0.0) * 100.0);
        if n.width != w {
            n.width = w;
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

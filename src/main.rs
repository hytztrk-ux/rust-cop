//! Rust Cop — Virtua Cop tarzı raylı nişancı (düz renkli 3D poligon sürüm).
//! Fare: nişan | Sol tık: ateş | Sağ tık / R / ekran kenarına ateş: şarjör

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

mod prelude;
mod audio;
mod barrel;
mod bot;
mod car;
mod characters;
mod config;
mod enemy;
mod fx;
mod hud;
mod level;
mod mannequin;
mod menu;
mod rail;
mod settings;
mod state;
mod textures;
mod visibility;
mod weapon;
mod world;

fn main() {
    let (stops, ambush) = build_level();
    // sivil–düşman nişan hattı denetimi (bot modunda test_log.txt'ye de yazılır)
    let sep_lines = validate_separation(&stops, &ambush);
    let bot_on = std::env::var("RUSTCOP_BOT").is_ok();
    // oyuncu ayarları (settings.cfg); bot kipi dosyayı yok sayar, hep varsayılanlarla oynar
    let settings = if bot_on { GameSettings::default() } else { GameSettings::load() };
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
                        mode: settings.window_mode(),
                        ..default()
                    }),
                    ..default()
                })
                .set(AssetPlugin { file_path: asset_dir(), ..default() }),
        )
        .add_plugins(TemporalAntiAliasPlugin)
        .add_plugins(MaterialPlugin::<mannequin::ManMat>::default())
        .insert_resource(ClearColor(Color::srgb(0.55, 0.75, 0.95)))
        // gölgeler serin mavi, güneş sıcak: sıcak/soğuk karşıtlığı
        .insert_resource(AmbientLight { color: Color::srgb(0.72, 0.8, 1.0), brightness: 760.0, ..default() })
        // ortam değişkenleri (RUSTCOP_FPS_CAP / RUSTCOP_NOVSYNC) ayar dosyasından üstündür
        .insert_resource(FrameCap(effective_frame_cap(&settings)))
        .insert_resource(global_volume(&settings))
        .insert_resource(MenuState::new(bot_on))
        .init_resource::<Aim>()
        .insert_resource(settings)
        .insert_resource(Level { stops, ambush })
        .init_resource::<Game>()
        .insert_resource(Bot { on: bot_on, log: if bot_on { sep_lines } else { Vec::new() }, ..default() })
        .init_resource::<Walls>()
        .add_event::<BarrelHit>()
        .add_event::<CarHit>()
        .add_systems(Startup, (setup, setup_gizmos, setup_barrels, setup_car, setup_hud))
        .add_systems(Update, mannequin_ready)
        // manken: kollar animasyondan sonra, dönüşüm yayılımından önce (eller yukarı)
        .add_systems(PostUpdate, mannequin_pose.after(bevy::app::Animation).before(bevy::transform::TransformSystem::TransformPropagate))
        .add_systems(PostStartup, (collect_walls, car_walls.after(collect_walls)))
        .add_systems(
            Update,
            (
                // oyun zinciri yalnız oynarken çalışır (menü/duraklatmada girdi ve mantık durur)
                (apply_shake_setting, camera_rail, check_stop_clear, actor_ai, reload_tick, bot_player, shoot, barrel_explode, car_damage, car_tick, animate_mannequins, enemy_fx, bot_report)
                    .chain()
                    .run_if(playing),
                title_camera,
                draw_lockon,
                blast_fx,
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
                phase_control.run_if(playing),
            ),
        )
        // göreli nişan: oyun sistemleri imleci okumadan önce
        .add_systems(PreUpdate, (focus_pause, aim_input).chain().after(bevy::input::InputSystem))
        // menüler oyun sistemlerinden sonra: menü tıklaması aynı karede ateş sayılmaz
        .add_systems(
            PostUpdate,
            (escape_key, menu_buttons, sliders, build_menus, results_button, refresh_values, screen_effects, music_control, hud_visibility, apply_settings).chain(),
        )
        .add_systems(Last, frame_limiter)
        .run();
}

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

// ================================================================ components

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum State {
    Wait,
    Enter,
    Ready,
    Aiming,
    Firing,
    Surrender, // Justice Shot sonrası eller havada
    Dying,
}

#[derive(Component)]
pub(crate) struct Actor {
    pub(crate) kind: Kind,
    pub(crate) exit: Exit,
    pub(crate) state: State,
    pub(crate) t: f32,
    pub(crate) delay: f32,
    pub(crate) home: Vec3,  // ayak konumu
    pub(crate) cover: Vec3, // saklandığı yer
    pub(crate) fire_time: f32,
    pub(crate) hidden_t: f32, // görünmeden geçen süre (takılmayı önlemek için)
    pub(crate) hit_dir: f32,  // vurulduğu taraf (-1 sol, +1 sağ) -> savrulma yönü
    pub(crate) headshot: bool,
    pub(crate) ambush: bool,  // yolda çıkan: kamera onu beklemez
    pub(crate) life: f32,
    pub(crate) fx: u8,        // efekt bayrakları: 1 = bu atışın dumanı çıktı, 2 = düşüş tozu çıktı
}

/// Manken aktörünün sağ elindeki tabanca ve namlu ışığı (sahne kurulunca mannequin_ready doldurur).
#[derive(Component)]
pub(crate) struct Rig {
    pub(crate) gun: Option<Entity>,
    pub(crate) flash: Option<Entity>,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Zone {
    Head,
    Body,
    Limb,
    Gun,
}

/// Vurulabilir parça: kendi kutusuyla ışın testi yapılır.
#[derive(Component)]
pub(crate) struct Part {
    pub(crate) owner: Entity,
    pub(crate) half: Vec3,
    pub(crate) zone: Zone,
}

#[derive(Component)]
pub(crate) struct Collider {
    pub(crate) half: Vec3,
}

#[derive(Component)]
pub(crate) struct Lifetime(pub(crate) f32);

/// Basit fizik: düşen silah, sekme kıvılcımı vb.
#[derive(Component)]
pub(crate) struct Flying {
    pub(crate) vel: Vec3,
    pub(crate) spin: Vec3,
}

/// Duman / toz bulutu: kameraya dönük yumuşak kart, büyüyerek söner.
#[derive(Component)]
pub(crate) struct Puff {
    pub(crate) vel: Vec3,
    pub(crate) age: f32,
    pub(crate) life: f32,
    pub(crate) size: (f32, f32),
    pub(crate) dust: bool,
    pub(crate) alpha: f32,
    pub(crate) spin: f32,
    pub(crate) level: usize,
}

/// Mermi izi: kısa parlak çizgi, hedefe doğru uçar.
#[derive(Component)]
pub(crate) struct Tracer {
    pub(crate) from: Vec3,
    pub(crate) to: Vec3,
    pub(crate) t: f32,
    pub(crate) speed: f32,
}

#[derive(Component)]
pub(crate) struct Popup {
    pub(crate) vy: f32,
}

#[derive(Component)]
pub(crate) struct Crosshair;
#[derive(Component)]
pub(crate) struct ScoreText;
#[derive(Component)]
pub(crate) struct BannerText;
#[derive(Component)]
pub(crate) struct ReloadText;
#[derive(Component)]
pub(crate) struct BulletIcon(pub(crate) u32);
#[derive(Component)]
pub(crate) struct LifeIcon(pub(crate) i32);
#[derive(Component)]
pub(crate) struct DamageOverlay;
#[derive(Component)]
pub(crate) struct ViewGun;
#[derive(Component)]
pub(crate) struct ViewFlash;
#[derive(Component)]
pub(crate) struct ViewLight;
#[derive(Component)]
pub(crate) struct ViewCylinder {
    pub(crate) angle: f32,
    pub(crate) spin: f32,
}

/// Ortak meshler ve renkler.
#[derive(Resource)]
pub(crate) struct Art {
    pub(crate) man: ManArt,
    pub(crate) gun: Handle<Mesh>,
    pub(crate) flash: Handle<Mesh>,
    pub(crate) spark: Handle<Mesh>,
    pub(crate) hole: Handle<Mesh>,
    pub(crate) casing: Handle<Mesh>,
    pub(crate) quad: Handle<Mesh>,
    pub(crate) tracer: Handle<Mesh>,
    pub(crate) skin: Handle<StandardMaterial>,
    pub(crate) metal: Handle<StandardMaterial>,
    pub(crate) flash_m: Handle<StandardMaterial>,
    pub(crate) spark_m: Handle<StandardMaterial>,
    pub(crate) tracer_m: Handle<StandardMaterial>,
    pub(crate) hole_m: Handle<StandardMaterial>,
    pub(crate) brass: Handle<StandardMaterial>,
    /// duman ve toz için saydamlık kademeleri (her kare malzeme değişmesin diye hazır)
    pub(crate) smoke: Vec<Handle<StandardMaterial>>,
    pub(crate) dust: Vec<Handle<StandardMaterial>>,
    /// (ceket, pantolon, kravat)
    pub(crate) outfits: Vec<(Handle<StandardMaterial>, Handle<StandardMaterial>, Handle<StandardMaterial>)>,
    pub(crate) civ: (Handle<StandardMaterial>, Handle<StandardMaterial>, Handle<StandardMaterial>),
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Phase {
    Playing,
    Results,
    GameOver,
}

#[derive(Resource)]
pub(crate) struct Game {
    pub(crate) phase: Phase,
    pub(crate) ammo: u32,
    pub(crate) score: i32,
    pub(crate) shots: u32,
    pub(crate) hits: u32,
    pub(crate) justice: u32,
    pub(crate) lives: i32,
    pub(crate) stop: usize,
    pub(crate) moving: bool,
    pub(crate) move_t: f32,
    pub(crate) from: Transform,
    pub(crate) base: Transform,
    pub(crate) ambush_done: usize,
    pub(crate) spawned: bool,
    pub(crate) arrived_for: f32,
    /// Durak temizlendi, kamera kalkmadan önceki dinlenme anı: kalan süre (None = bekleme yok).
    pub(crate) clear_hold: Option<f32>,
    pub(crate) hurt: f32,
    pub(crate) shake: f32,
    pub(crate) recoil: f32,
    pub(crate) dry: f32,
    pub(crate) reload_t: f32,
    pub(crate) hitmark: f32,
    pub(crate) killmark: bool,
    pub(crate) hurt_side: f32,
    pub(crate) banner: String,
    pub(crate) banner_t: f32,
    pub(crate) phase_t: f32,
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
            clear_hold: None,
            hurt: 0.0,
            shake: 0.0,
            recoil: 0.0,
            dry: 0.0,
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
    pub(crate) fn damage(&mut self) {
        // aynı karede birden çok isabet (iki atıcı, patlamada iki sivil) canı eksiye düşürmesin
        self.lives = (self.lives - 1).max(0);
        self.hurt = 0.45;
        self.shake = 0.35;
    }
    pub(crate) fn show(&mut self, text: &str, secs: f32) {
        self.banner = text.into();
        self.banner_t = secs;
    }
    pub(crate) fn start_reload(&mut self) {
        if self.reload_t <= 0.0 && self.ammo < MAX_AMMO {
            self.reload_t = RELOAD_TIME;
        }
    }
}

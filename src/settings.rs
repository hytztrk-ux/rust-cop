//! Oyuncu ayarları: settings.cfg (anahtar=değer, yer: settings_path()), yükleme/kaydetme ve uygulama.
//! Bot kipinde dosya okunmaz/yazılmaz, hep varsayılanlar kullanılır.
#![allow(unused_imports)]
use bevy::prelude::*;
use bevy::window::{MonitorSelection, PrimaryWindow, WindowMode};
use crate::prelude::*;

pub(crate) const SETTINGS_FILE: &str = "settings.cfg";

/// settings.cfg yolu: Bevy'nin varsayılan varlık kökü gibi çözülür — CARGO_MANIFEST_DIR varsa (cargo run)
/// proje kökü, yoksa exe'nin klasörü. Böylece kısayoldan ya da başka klasörden açınca da aynı dosya kullanılır.
pub(crate) fn settings_path() -> std::path::PathBuf {
    if let Ok(dir) = std::env::var("CARGO_MANIFEST_DIR") {
        return std::path::PathBuf::from(dir).join(SETTINGS_FILE);
    }
    std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|p| p.join(SETTINGS_FILE)))
        .unwrap_or_else(|| SETTINGS_FILE.into())
}
/// FPS sınırı seçenekleri; 0 = sınırsız.
pub(crate) const FPS_OPTIONS: [u32; 5] = [60, 120, 144, 240, 0];

/// Ayar alanları (menüdeki satırlar bu sırayla çizilir).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum SetField {
    Sens,
    Volume,
    Crosshair,
    Fullscreen,
    FpsCap,
    Shake,
}

pub(crate) const FIELDS: [SetField; 6] = [SetField::Sens, SetField::Volume, SetField::Crosshair, SetField::Fullscreen, SetField::FpsCap, SetField::Shake];

#[derive(Resource, Clone, PartialEq, Debug)]
pub(crate) struct GameSettings {
    /// fare hassasiyeti: 1.0 = işletim sistemi imleciyle birebir (eski his)
    pub(crate) sens: f32,
    /// ana ses 0..1
    pub(crate) volume: f32,
    /// nişangâh boyut çarpanı
    pub(crate) crosshair: f32,
    pub(crate) fullscreen: bool,
    pub(crate) fps_cap: u32,
    pub(crate) shake: bool,
}

impl Default for GameSettings {
    fn default() -> Self {
        Self { sens: 1.0, volume: 1.0, crosshair: 1.0, fullscreen: false, fps_cap: 240, shake: true }
    }
}

/// (en az, en çok, adım) — kaydırıcılı alanlar için.
fn range(f: SetField) -> Option<(f32, f32, f32)> {
    match f {
        SetField::Sens => Some((0.2, 3.0, 0.05)),
        SetField::Volume => Some((0.0, 1.0, 0.05)),
        SetField::Crosshair => Some((0.5, 2.0, 0.1)),
        _ => None,
    }
}

fn quantize(v: f32, (lo, hi, step): (f32, f32, f32)) -> f32 {
    (((v - lo) / step).round() * step + lo).clamp(lo, hi)
}

fn parse_bool(s: &str) -> Option<bool> {
    match s.to_lowercase().as_str() {
        "evet" | "acik" | "açık" | "true" | "1" => Some(true),
        "hayir" | "hayır" | "kapali" | "kapalı" | "false" | "0" => Some(false),
        _ => None,
    }
}

fn yes_no(b: bool) -> &'static str {
    if b { "evet" } else { "hayır" }
}

impl GameSettings {
    pub(crate) fn label(f: SetField) -> &'static str {
        match f {
            SetField::Sens => "Fare hassasiyeti",
            SetField::Volume => "Ana ses",
            SetField::Crosshair => "Nişangâh boyutu",
            SetField::Fullscreen => "Ekran kipi",
            SetField::FpsCap => "FPS sınırı",
            SetField::Shake => "Ekran sarsıntısı",
        }
    }

    fn get(&self, f: SetField) -> f32 {
        match f {
            SetField::Sens => self.sens,
            SetField::Volume => self.volume,
            SetField::Crosshair => self.crosshair,
            _ => 0.0,
        }
    }

    fn set(&mut self, f: SetField, v: f32) {
        let Some(r) = range(f) else { return };
        let v = quantize(v, r);
        match f {
            SetField::Sens => self.sens = v,
            SetField::Volume => self.volume = v,
            SetField::Crosshair => self.crosshair = v,
            _ => {}
        }
    }

    /// Kaydırıcı doluluğu (0..1); kaydırıcısız alanlarda None.
    pub(crate) fn norm(&self, f: SetField) -> Option<f32> {
        range(f).map(|(lo, hi, _)| (self.get(f) - lo) / (hi - lo))
    }

    /// Kaydırıcıya tıklanan/sürüklenen konumdan değer ata.
    pub(crate) fn set_norm(&mut self, f: SetField, t: f32) {
        if let Some((lo, hi, _)) = range(f) {
            self.set(f, lo + t.clamp(0.0, 1.0) * (hi - lo));
        }
    }

    /// - / + düğmeleri: bir adım ileri/geri.
    pub(crate) fn step(&mut self, f: SetField, dir: i32) {
        if let Some((_, _, step)) = range(f) {
            self.set(f, self.get(f) + step * dir as f32);
            return;
        }
        match f {
            SetField::Fullscreen => self.fullscreen = !self.fullscreen,
            SetField::Shake => self.shake = !self.shake,
            SetField::FpsCap => {
                let n = FPS_OPTIONS.len() as i32;
                let i = FPS_OPTIONS.iter().position(|&v| v == self.fps_cap).unwrap_or(3) as i32;
                self.fps_cap = FPS_OPTIONS[(i + dir).rem_euclid(n) as usize];
            }
            _ => {}
        }
    }

    pub(crate) fn value_text(&self, f: SetField) -> String {
        match f {
            SetField::Sens => format!("{:.2}x", self.sens),
            SetField::Volume => format!("%{:.0}", self.volume * 100.0),
            SetField::Crosshair => format!("%{:.0}", self.crosshair * 100.0),
            SetField::Fullscreen => (if self.fullscreen { "Tam ekran" } else { "Pencere" }).into(),
            SetField::FpsCap => if self.fps_cap == 0 { "Sınırsız".into() } else { self.fps_cap.to_string() },
            SetField::Shake => (if self.shake { "Açık" } else { "Kapalı" }).into(),
        }
    }

    /// settings.cfg'yi oku; dosya yoksa ya da bozuksa geçersiz satırlar yok sayılır (varsayılan kalır).
    pub(crate) fn load() -> Self {
        let mut s = Self::default();
        // önce settings_path(); yoksa eski yer (çalışma klasörü) yedek olarak okunur
        let Ok(text) = std::fs::read_to_string(settings_path()).or_else(|_| std::fs::read_to_string(SETTINGS_FILE)) else { return s };
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else { continue };
            let v = v.trim();
            let num = v.replace(',', ".").parse::<f32>().ok().filter(|x| x.is_finite());
            match k.trim() {
                "fare_hassasiyeti" => if let Some(x) = num { s.set(SetField::Sens, x) },
                "ses" => if let Some(x) = num { s.set(SetField::Volume, x) },
                "nisangah_boyutu" => if let Some(x) = num { s.set(SetField::Crosshair, x) },
                "tam_ekran" => if let Some(b) = parse_bool(v) { s.fullscreen = b },
                "sarsinti" => if let Some(b) = parse_bool(v) { s.shake = b },
                "fps_siniri" => {
                    let lower = v.to_lowercase();
                    if lower == "sinirsiz" || lower == "sınırsız" {
                        s.fps_cap = 0;
                    } else if let Ok(n) = v.parse::<u32>() {
                        if FPS_OPTIONS.contains(&n) {
                            s.fps_cap = n;
                        }
                    }
                }
                _ => {}
            }
        }
        s
    }

    pub(crate) fn save(&self) {
        let text = format!(
            "# Rust Cop ayarları — elle düzenlenebilir, bozuk satırlar yok sayılır.\n\
             # fare_hassasiyeti: 0.20-3.00 (1.00 = sistem imleci)  ses: 0.00-1.00  nisangah_boyutu: 0.50-2.00\n\
             # tam_ekran / sarsinti: evet|hayır   fps_siniri: 60|120|144|240|0 (0 = sınırsız)\n\
             fare_hassasiyeti={:.2}\nses={:.2}\nnisangah_boyutu={:.2}\ntam_ekran={}\nfps_siniri={}\nsarsinti={}\n",
            self.sens,
            self.volume,
            self.crosshair,
            yes_no(self.fullscreen),
            self.fps_cap,
            yes_no(self.shake)
        );
        let path = settings_path();
        if let Err(e) = std::fs::write(&path, text) {
            eprintln!("UYARI: {} yazılamadı: {e}", path.display());
        }
    }

    pub(crate) fn window_mode(&self) -> WindowMode {
        if self.fullscreen { WindowMode::BorderlessFullscreen(MonitorSelection::Current) } else { WindowMode::Windowed }
    }
}

/// Ortam değişkeni (RUSTCOP_FPS_CAP / RUSTCOP_NOVSYNC) ayar dosyasından üstündür.
pub(crate) fn fps_env_override() -> bool {
    std::env::var("RUSTCOP_FPS_CAP").is_ok() || std::env::var("RUSTCOP_NOVSYNC").is_ok()
}

pub(crate) fn effective_frame_cap(s: &GameSettings) -> f64 {
    if fps_env_override() { frame_cap() } else { s.fps_cap as f64 }
}

/// Test sessizliği: RUSTCOP_VOLUME=0..100 varsa o (ikisini de ezer); yoksa RUSTCOP_MUTE ya da bot kipi
/// (RUSTCOP_BOT) açıksa 0. Hiçbiri yoksa None (settings.cfg'deki ses).
pub(crate) fn volume_override() -> Option<f32> {
    if let Some(v) = std::env::var("RUSTCOP_VOLUME").ok().and_then(|s| s.trim().parse::<f32>().ok()) {
        return Some((v / 100.0).clamp(0.0, 1.0));
    }
    if std::env::var("RUSTCOP_MUTE").is_ok() || std::env::var("RUSTCOP_BOT").is_ok() {
        return Some(0.0);
    }
    None
}

/// Geçerli ana ses (0..1): ortam değişkeni ayardan üstündür.
pub(crate) fn effective_volume(s: &GameSettings) -> f32 {
    volume_override().unwrap_or(s.volume)
}

pub(crate) fn global_volume(s: &GameSettings) -> GlobalVolume {
    GlobalVolume::new(bevy::audio::Volume::Linear(effective_volume(s)))
}

/// Ayar değişince hemen uygula (ilk karede değil: açılış değerleri main'de verildi). Diske yazma
/// sol tuş bırakılınca yapılır: kaydırıcı sürüklenirken her karede dosya yazılmaz.
#[allow(clippy::too_many_arguments)]
pub(crate) fn apply_settings(
    s: Res<GameSettings>,
    bot: Res<Bot>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut first: Local<bool>,
    mut dirty: Local<bool>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    mut cap: ResMut<FrameCap>,
    mut vol: ResMut<GlobalVolume>,
) {
    if !*first {
        *first = true;
        return;
    }
    if bot.on {
        return;
    }
    if *dirty && !mouse.pressed(MouseButton::Left) {
        *dirty = false;
        s.save();
    }
    if !s.is_changed() {
        return;
    }
    *vol = global_volume(&s);
    cap.0 = effective_frame_cap(&s);
    if let Ok(mut w) = windows.single_mut() {
        let mode = s.window_mode();
        if w.mode != mode {
            w.mode = mode;
        }
    }
    if mouse.pressed(MouseButton::Left) {
        // sürükleme / tıklama sürüyor: bırakılınca kaydedilir
        *dirty = true;
    } else {
        *dirty = false;
        s.save();
    }
}

/// Sarsıntı kapalıysa kamera sallantısını sıfırla (camera_rail'den önce çalışır).
pub(crate) fn apply_shake_setting(s: Res<GameSettings>, mut game: ResMut<Game>) {
    if !s.shake && game.shake > 0.0 {
        game.shake = 0.0;
    }
}

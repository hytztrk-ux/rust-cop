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

// ================================================================ setup

pub(crate) fn setup_gizmos(mut store: ResMut<GizmoConfigStore>) {
    let (cfg, _) = store.config_mut::<DefaultGizmoConfigGroup>();
    cfg.depth_bias = -1.0;
    cfg.line.width = 2.0;
}


/// Aynı malzemeli küçük parçaları tek meshe toplar (çok sayıda varlık yerine tek çizim).
#[derive(Default)]
pub(crate) struct Batch(pub(crate) Vec<(Handle<StandardMaterial>, Mesh)>);

impl Batch {
    pub(crate) fn add(&mut self, mat: &Handle<StandardMaterial>, mesh: Mesh) {
        if let Some((_, m)) = self.0.iter_mut().find(|(h, _)| h == mat) {
            let _ = m.merge(&mesh);
        } else {
            self.0.push((mat.clone(), mesh));
        }
    }
    pub(crate) fn cube(&mut self, mat: &Handle<StandardMaterial>, center: Vec3, size: Vec3) {
        self.add(mat, Mesh::from(Cuboid::new(size.x, size.y, size.z)).translated_by(center));
    }
    pub(crate) fn cube_rot(&mut self, mat: &Handle<StandardMaterial>, center: Vec3, size: Vec3, rot: Quat) {
        self.add(mat, Mesh::from(Cuboid::new(size.x, size.y, size.z)).rotated_by(rot).translated_by(center));
    }
    pub(crate) fn cyl(&mut self, mat: &Handle<StandardMaterial>, center: Vec3, r: f32, h: f32, rot: Quat) {
        self.add(mat, Cylinder::new(r, h).mesh().resolution(14).build().rotated_by(rot).translated_by(center));
    }
    /// İki nokta arası ince çubuk (kablo, çapraz kiriş).
    pub(crate) fn beam(&mut self, mat: &Handle<StandardMaterial>, a: Vec3, b: Vec3, r: f32) {
        let d = b - a;
        self.cyl(mat, (a + b) * 0.5, r, d.length(), Quat::from_rotation_arc(Vec3::Y, d.normalize()));
    }
    pub(crate) fn spawn(self, commands: &mut Commands, meshes: &mut Assets<Mesh>, shadows: bool) {
        for (mat, mesh) in self.0 {
            let mut ec = commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(mat), Transform::default()));
            if !shadows {
                ec.insert(NotShadowCaster);
            }
        }
    }
}

/// Konteyner malzemeleri: gövde (oluklu metal dokusu, renge boyanır) + koyu ayrıntı rengi.
pub(crate) struct Kit {
    pub(crate) tex: Tex,
    pub(crate) containers: Vec<(Color, Handle<StandardMaterial>, Handle<StandardMaterial>)>,
    pub(crate) stencil: Vec<(Handle<StandardMaterial>, Handle<Mesh>)>,
    pub(crate) n: usize,
}

impl Kit {
    pub(crate) fn mats(&mut self, materials: &mut Assets<StandardMaterial>, color: Color) -> (Handle<StandardMaterial>, Handle<StandardMaterial>) {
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
pub(crate) fn spawn_container(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, kit: &mut Kit, center: Vec3, size: Vec3, color: Color) {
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
pub(crate) fn spawn_sign(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, images: &mut Assets<Image>, text: &str, fg: [u8; 4], bg: [u8; 4], center: Vec3, normal: Vec3, height: f32) {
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
pub(crate) fn setup(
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
pub(crate) fn prewarm(commands: &mut Commands, art: &Art) {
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
pub(crate) fn dress_world(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, images: &mut Assets<Image>, kit: &mut Kit) {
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

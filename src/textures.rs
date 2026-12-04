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

pub(crate) fn flat(materials: &mut Assets<StandardMaterial>, color: Color) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial { base_color: color, perceptual_roughness: 0.85, ..default() })
}

pub(crate) fn spawn_box(commands: &mut Commands, meshes: &mut Assets<Mesh>, mat: Handle<StandardMaterial>, center: Vec3, size: Vec3, solid: bool) {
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
pub(crate) struct Tex {
    pub(crate) ground: Option<(Handle<Image>, Handle<Image>)>,
    pub(crate) wall: Option<(Handle<Image>, Handle<Image>)>,
    pub(crate) metal: Option<(Handle<Image>, Handle<Image>)>,
    pub(crate) wood: Option<(Handle<Image>, Handle<Image>)>,
    /// mip zinciri henüz üretilmemiş dokular
    pub(crate) pending: Vec<Handle<Image>>,
    /// bu dokuları kullanan malzemeler (doku güncellenince tazelenir)
    pub(crate) mats: Vec<Handle<StandardMaterial>>,
}

pub(crate) fn repeat_sampler() -> ImageSampler {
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

pub(crate) fn load_textures(assets: &AssetServer) -> Tex {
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
pub(crate) fn add_mips(img: &mut Image) {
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
pub(crate) fn texture_mips(mut ev: EventReader<AssetEvent<Image>>, mut images: ResMut<Assets<Image>>, tex: Option<ResMut<Tex>>, mut mats: ResMut<Assets<StandardMaterial>>) {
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
pub(crate) fn surface(materials: &mut Assets<StandardMaterial>, tex: &mut Tex, maps: Option<(Handle<Image>, Handle<Image>)>, color: Color, rough: f32, metal: f32) -> Handle<StandardMaterial> {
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
pub(crate) fn retile(mut m: Mesh, tile: f32, offset: Vec3) -> Mesh {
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

pub(crate) fn tiled_box(size: Vec3, tile: f32, offset: Vec3) -> Mesh {
    retile(Mesh::from(Cuboid::new(size.x, size.y, size.z)), tile, offset)
}

/// Dokulu kutu (kurşun durdurabilir).
#[allow(clippy::too_many_arguments)]
pub(crate) fn spawn_tbox(commands: &mut Commands, meshes: &mut Assets<Mesh>, mat: Handle<StandardMaterial>, center: Vec3, size: Vec3, tile: f32, solid: bool) -> Entity {
    let mut ec = commands.spawn((Mesh3d(meshes.add(tiled_box(size, tile, center))), MeshMaterial3d(mat), Transform::from_translation(center)));
    if solid {
        ec.insert(Collider { half: size * 0.5 });
    }
    ec.id()
}

// ---------------------------------------------------------------- tabela yazısı (5x7 piksel yazı tipi, kendi çizimimiz)

pub(crate) fn glyph(c: char) -> [&'static str; 7] {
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
pub(crate) fn text_image(text: &str, fg: [u8; 4], bg: [u8; 4], scale: usize, pad: usize) -> Image {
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
pub(crate) fn puff_image() -> Image {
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

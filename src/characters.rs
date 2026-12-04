#![allow(unused_imports)]
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};
use crate::prelude::*;

// ================================================================ ortak mesh yardımcıları
// Eski poligon karakterler kaldırıldı (4 Ara 2026): karakterler artık mannequin.rs'te (Quaternius mankeni).

/// Elipsoit: küre meshi eksenlere göre ölçeklenir (normaller düzgün kalır).
pub(crate) fn ell(r: Vec3, sectors: u32) -> Mesh {
    Sphere::new(1.0).mesh().uv(sectors, (sectors * 2 / 3).max(6)).scaled_by(r)
}

/// Tabanca: sürgü + kabza + tetik korkuluğu, tek mesh. Namlu -Y, kabza -Z yönünde (mesh koordinatı).
pub(crate) fn pistol_mesh() -> Mesh {
    let mut m = Mesh::from(Cuboid::new(0.03, 0.18, 0.036)).translated_by(Vec3::new(0.0, -0.075, 0.042));
    let parts = [
        Mesh::from(Cuboid::new(0.027, 0.04, 0.095)).rotated_by(Quat::from_rotation_x(0.28)).translated_by(Vec3::new(0.0, -0.01, -0.012)),
        Mesh::from(Cuboid::new(0.01, 0.045, 0.012)).translated_by(Vec3::new(0.0, -0.055, 0.012)),
        Mesh::from(Cylinder::new(0.008, 0.02)).translated_by(Vec3::new(0.0, -0.17, 0.045)),
    ];
    for p in &parts {
        let _ = m.merge(p);
    }
    m
}

pub(crate) fn ease_out(k: f32) -> f32 {
    1.0 - (1.0 - k) * (1.0 - k)
}

/// Sivrilen kapsül (görüş silahını tutan kol): üstte `top`, altta `bot` kalınlık çarpanı.
pub(crate) fn taper(r: f32, len: f32, sx: f32, sz: f32, bot: f32, top: f32) -> Mesh {
    use bevy::render::mesh::VertexAttributeValues;
    let mut m = Capsule3d::new(r, len).mesh().longitudes(16).latitudes(10).build();
    let half = len * 0.5 + r;
    let pos: Vec<[f32; 3]> = match m.attribute(Mesh::ATTRIBUTE_POSITION) {
        Some(VertexAttributeValues::Float32x3(v)) => v.clone(),
        _ => return m,
    };
    let nor: Vec<[f32; 3]> = match m.attribute(Mesh::ATTRIBUTE_NORMAL) {
        Some(VertexAttributeValues::Float32x3(v)) => v.clone(),
        _ => return m,
    };
    let mut np = Vec::with_capacity(pos.len());
    let mut nn = Vec::with_capacity(pos.len());
    for (p, n) in pos.iter().zip(&nor) {
        let t = (p[1] / half * 0.5 + 0.5).clamp(0.0, 1.0);
        let k = bot + (top - bot) * t;
        np.push([p[0] * k * sx, p[1], p[2] * k * sz]);
        nn.push(Vec3::new(n[0] / (k * sx), n[1], n[2] / (k * sz)).normalize().to_array());
    }
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, np);
    m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nn);
    m
}
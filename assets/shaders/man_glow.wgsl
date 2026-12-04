// Manken boyasi: kose rengine bagli hafif oz isima + kenar isigi.
// Golgede kiyafet rengi okunur, gunete duz/neon gorunmez (oz isima pozlamadan bagimsiz, kucuk).
#import bevy_pbr::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
    forward_io::{VertexOutput, FragmentOutput},
}

// x: taban oz isima, y: kenar isigi gucu, z: kenar ussu
@group(2) @binding(100) var<uniform> glow: vec4<f32>;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    pbr_input.material.base_color = alpha_discard(pbr_input.material, pbr_input.material.base_color);
    let c = pbr_input.material.base_color.rgb;
    let rim = pow(1.0 - saturate(dot(pbr_input.N, pbr_input.V)), glow.z);
    // kenar isigi renge dogru acilir (beyaza degil): koyu renkler de ayrisir
    let e = c * glow.x + mix(c, vec3(0.6), 0.35) * glow.y * rim;
    pbr_input.material.emissive = vec4(pbr_input.material.emissive.rgb + e, 0.0);
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}

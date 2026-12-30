// Cel shading: Bevy computes the light on a white surface and this turns it into flat bands.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    mesh_functions::get_world_from_local,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

struct Toon {
    // Color multiplied in the shadows.
    shadow: vec4<f32>,
    // Bands (0 = smooth clay), softness of the edge, rim light, surface grain.
    look: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> toon: Toon;

fn hash3(p: vec3<f32>) -> f32 {
    let q = fract(p * vec3<f32>(0.1031, 0.1030, 0.0973));
    let r = q + dot(q, q.yxz + 33.33);
    return fract((r.x + r.y) * r.z);
}

fn noise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let x00 = mix(hash3(i), hash3(i + vec3<f32>(1.0, 0.0, 0.0)), u.x);
    let x10 = mix(hash3(i + vec3<f32>(0.0, 1.0, 0.0)), hash3(i + vec3<f32>(1.0, 1.0, 0.0)), u.x);
    let x01 = mix(hash3(i + vec3<f32>(0.0, 0.0, 1.0)), hash3(i + vec3<f32>(1.0, 0.0, 1.0)), u.x);
    let x11 = mix(hash3(i + vec3<f32>(0.0, 1.0, 1.0)), hash3(i + vec3<f32>(1.0, 1.0, 1.0)), u.x);
    return mix(mix(x00, x10, u.y), mix(x01, x11, u.y), u.z);
}

/// Noise that fades out where it would be finer than a pixel, which would make it sparkle.
fn fine(p: vec3<f32>) -> f32 {
    let w = fwidth(p);
    return (noise(p) - 0.5) * (1.0 - smoothstep(0.25, 0.7, max(w.x, max(w.y, w.z))));
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
    let base = pbr.material.base_color;

    // Fingerprints on the clay. They belong to each piece and move with it, at the same size in all.
    let m = get_world_from_local(in.instance_index);
    let d = in.world_position.xyz - m[3].xyz;
    let own = vec3<f32>(dot(d, normalize(m[0].xyz)), dot(d, normalize(m[1].xyz)), dot(d, normalize(m[2].xyz)));
    let grain = (fine(own * 38.0) + fine(own * 90.0)) * toon.look.w;
    pbr.N = normalize(pbr.N + vec3<f32>(grain, -grain, grain * 0.5));

    pbr.material.base_color = vec4<f32>(1.0, 1.0, 1.0, base.a);
    let lit = apply_pbr_lighting(pbr).rgb;
    let level = dot(lit, vec3<f32>(0.2126, 0.7152, 0.0722));
    let tint = lit / max(level, 0.001);

    var k: f32;
    if toon.look.x < 0.5 {
        k = smoothstep(0.05, 1.0, level);
    } else {
        let s = toon.look.y;
        k = smoothstep(0.34 - s, 0.34 + s, level);
        if toon.look.x > 2.5 {
            k = k * 0.72 + 0.28 * smoothstep(0.78 - s, 0.78 + s, level);
        }
    }
    let rim = pow(1.0 - saturate(dot(pbr.N, pbr.V)), 4.0) * toon.look.z * k;
    let light = mix(toon.shadow.rgb, mix(vec3<f32>(1.0), tint, 0.35), k);

    var out: FragmentOutput;
    out.color = vec4<f32>(base.rgb * light * (1.0 + grain * 0.35) + vec3<f32>(rim), base.a);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}

// Inverted hull: the same mesh, slightly inflated and seen from the inside.
import bevy_pbr::render::{
    mesh_functions,
    mesh_view_bindings::view,
    forward_io::{Vertex, VertexOutput, decompress_vertex},
    view_transformations::position_world_to_clip,
};

struct Outline {
    color: vec4<f32>,
    // x: width as a fraction of the height of the frame.
    size: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> outline: Outline;

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let vertex = decompress_vertex(v, v.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(v.instance_index);
    let position = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(vertex.position, 1.0));
    let normal = normalize(mesh_functions::mesh_normal_local_to_world(vertex.normal, v.instance_index));
    // Same width on screen at any distance, a little thinner far away.
    let clip = position_world_to_clip(position.xyz);
    let width = outline.size.x * 2.0 * min(clip.w, 7.0) / view.clip_from_view[1][1];
    out.world_position = vec4<f32>(position.xyz + normal * width, 1.0);
    out.world_normal = normal;
    out.position = position_world_to_clip(out.world_position.xyz);
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    return outline.color;
}

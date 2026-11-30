// Bevy's standard surface, cut by a view's clipping planes (Curva's custom Bevy part `clip-planes`):
// a point on the far side of any plane, where n·p + d > 0, is not drawn. Otherwise as Bevy's own
// `pbr.wesl` draws it, forward.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
    pbr_types::{
        STANDARD_MATERIAL_FLAGS_UNLIT_BIT, STANDARD_MATERIAL_FLAGS_ALPHA_MODE_RESERVED_BITS,
        STANDARD_MATERIAL_FLAGS_ALPHA_MODE_OPAQUE,
    },
};

struct Clips {
    planes: array<vec4<f32>, 4>,
    // x: how many of the planes are in use.
    count: vec4<u32>,
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> clips: Clips;
// x: the mark this kind of object leaves in the alpha where it is opaque, for Curva's outlines
// (`kind_mark` in `outline.rs`, #828).
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var<uniform> kind: vec4<f32>;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    for (var i = 0u; i < clips.count.x; i++) {
        let plane = clips.planes[i];
        if (dot(plane.xyz, in.world_position.xyz) + plane.w > 0.0) {
            discard;
        }
    }
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    pbr_input.material.base_color = alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color,
    );
    var out: FragmentOutput;
    // An unlit material (the Hidden display mode's paper, #164) keeps its own colour, as in
    // Bevy's `pbr.wesl`.
    if ((pbr_input.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) != 0u) {
        out.color = pbr_input.material.base_color;
    } else {
        out.color = apply_pbr_lighting(pbr_input);
    }
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    // An opaque surface's alpha is otherwise always 1, and Curva copies the picture's colour to
    // the screen as opaque.
    let mode = pbr_input.material.flags & STANDARD_MATERIAL_FLAGS_ALPHA_MODE_RESERVED_BITS;
    if (mode == STANDARD_MATERIAL_FLAGS_ALPHA_MODE_OPAQUE) {
        out.color.a = kind.x;
    }
    return out;
}

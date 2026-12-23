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
    // The view's Ambient occlusion layer: its colour in rgb, its strength in a (0 where it does
    // not show).
    occlusion: vec4<f32>,
};

// How much of the light Bevy's ambient occlusion takes away where surfaces meet closest, as
// near as it comes: a box on a slab gives about a fifth. There the layer darkens fully, by its
// strength, and less elsewhere as Bevy's occlusion fades.
const FULL_OCCLUSION: f32 = 0.2;

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> clips: Clips;
// x: the mark this kind of object leaves in the alpha where it is opaque, for Curva's outlines
// (`kind_mark` in `outline.rs`, #828).
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var<uniform> kind: vec4<f32>;
// x: the paper background's grain, 0 to 1, asked for by the backdrop alone (`paper_grain` in
// `view_style.rs`, #226).
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var<uniform> paper: vec4<f32>;

// How far the paper background's grain scatters each pixel, at full strength: a sixth of the
// range at most, as the Finish layer's grain (`finish.rs`).
const PAPER_GRAIN: f32 = 0.16;

// A grain from -0.5 to 0.5 for each pixel of the view, fixed to its own pixels, as the Finish
// layer's (`finish.rs`).
fn grain_at(p: vec2<f32>) -> f32 {
    var q = fract(floor(p) * vec2<f32>(0.1031, 0.1030));
    q = q + dot(q, q.yx + 33.33);
    return fract((q.x + q.y) * q.x) - 0.5;
}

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
    // Bevy's `pbr.wesl`. The backdrop alone asks for the paper background's grain (Background
    // layer, spec `views-and-styles.md` §2.1): lighter and darker specks behind the model, fixed
    // to the view's pixels, which Bevy's unlit material and Curva's finish pass have no way to
    // put behind the model alone.
    if ((pbr_input.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) != 0u) {
        out.color = pbr_input.material.base_color;
        if (paper.x > 0.0) {
            // `in.position` is the fragment's pixel in the view's picture (Bevy's `VertexOutput`).
            out.color = vec4<f32>(
                clamp(
                    out.color.rgb + paper.x * PAPER_GRAIN * grain_at(in.position.xy),
                    vec3<f32>(0.0),
                    vec3<f32>(1.0),
                ),
                out.color.a,
            );
        }
    } else {
        out.color = apply_pbr_lighting(pbr_input);
    }
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    // The Ambient occlusion layer (Curva's custom Bevy part `occlusion-layer`): Bevy's own darkens
    // only the light from all around, faint under Curva's studio lights, and has no strength or
    // colour; the layer darkens towards its colour by its strength where Bevy finds surfaces meet.
    // Without Bevy's (the layer off, or a card without it) the occlusion is 1 and nothing changes.
    if (clips.occlusion.a > 0.0) {
        let occluded = 1.0 - dot(pbr_input.diffuse_occlusion, vec3(1.0 / 3.0));
        let shade = clamp(occluded / FULL_OCCLUSION, 0.0, 1.0) * clips.occlusion.a;
        out.color = vec4(mix(out.color.rgb, clips.occlusion.rgb, shade), out.color.a);
    }
    // An opaque surface's alpha is otherwise always 1, and Curva copies the picture's colour to
    // the screen as opaque.
    let mode = pbr_input.material.flags & STANDARD_MATERIAL_FLAGS_ALPHA_MODE_RESERVED_BITS;
    if (mode == STANDARD_MATERIAL_FLAGS_ALPHA_MODE_OPAQUE) {
        out.color.a = kind.x;
    }
    return out;
}

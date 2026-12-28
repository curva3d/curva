//! The shader programs the graphics card runs, in WGSL.

use crate::NO_OBJECT;

// The line program's table and its places, written out in its text, match the Rust side's.
const _: () = assert!(crate::line_table::LINE_ROWS == 20);
const _: () = assert!(crate::view_style::FADE_ROWS == 2);
const _: () = assert!(crate::line_table::HIDDEN_SLOT == 9);
const _: () = assert!(crate::LineKind::Curve as u32 == 1);
const _: () = assert!(crate::LineKind::MeshEdge as u32 == 8);
const _: () = assert!(crate::LineKind::SubdEdge as u32 == 5);
const _: () = assert!(crate::view_style::FACE_ROWS == 8);
const _: () = assert!(crate::lines::PATTERN_ROWS == 32);
const _: () = assert!(super::upload::OBJECT_BITS == 0x00FF_FFFF);

/// How many objects one row of the selection table holds (spec `display-pipeline.md` step 4).
pub(crate) const PICK_ROW: u32 = 4096;

/// Put in front of the line and face shaders: the selection table, one byte per object, 1 where
/// the object is selected. It is a texture, not a storage buffer, so the OpenGL fallback reads it
/// too. `picked` looks an object up; `widened` makes a selected line a pixel wider, as
/// [`crate::line_width`] does.
pub(crate) fn table_wgsl() -> String {
    let [r, g, b] = crate::SELECTED_COLOUR;
    format!(
        "
@group(0) @binding(1) var picks: texture_2d<u32>;
const SELECTED: vec3<f32> = vec3<f32>({r:?}, {g:?}, {b:?});
const NO_OBJECT: u32 = {NO_OBJECT}u;
const MM_PER_PIXEL: f32 = {mm:?};
fn picked(object: u32) -> bool {{
    if (object == NO_OBJECT) {{ return false; }}
    let size = textureDimensions(picks);
    let at = vec2<u32>(object % size.x, object / size.x);
    if (at.y >= size.y) {{ return false; }}
    return (textureLoad(picks, at, 0).r & 1u) != 0u;
}}
fn hidden_here(object: u32) -> bool {{
    if (object == NO_OBJECT) {{ return false; }}
    let size = textureDimensions(picks);
    let at = vec2<u32>(object % size.x, object / size.x);
    if (at.y >= size.y) {{ return false; }}
    return (textureLoad(picks, at, 0).r & 2u) != 0u;
}}
fn widened(width: f32, chosen: bool) -> f32 {{
    if (!chosen) {{ return width; }}
    return select(width - 1.0, width + MM_PER_PIXEL, width > 0.0);
}}
",
        mm = crate::MM_PER_PIXEL,
    )
}

/// The grid: true one-pixel lines, two vertices a segment, put at the far end of the depth
/// (just inside it, so it is not cut off there), so anything drawn, Curva's or Bevy's, covers it
/// (#344).
pub(crate) const GRID_SHADER: &str = "
struct Uniforms { matrix: mat4x4<f32>, light: vec4<f32>, pixel: vec4<f32>, clips: array<vec4<f32>, 4> };
@group(0) @binding(0) var<uniform> uniforms: Uniforms;
struct Out { @builtin(position) position: vec4<f32>, @location(0) colour: vec3<f32> };
@vertex fn vertex_main(@location(0) p: vec3<f32>, @location(1) c: vec3<f32>) -> Out {
    let at = uniforms.matrix * vec4<f32>(p, 1.0);
    return Out(vec4<f32>(at.xy, at.w * 0.99999, at.w), c);
}
@fragment fn fragment_main(input: Out) -> @location(0) vec4<f32> {
    return vec4<f32>(input.colour, 1.0);
}";

/// What the line and circle shaders share (spec `line-weights.md` §2): `segment` draws one
/// corner of a segment as a quad of two triangles facing the screen, as wide as its own width,
/// and lengthened by half that width at each end so the segments of a curve overlap at their
/// joins. `pixel.xy` is a pixel's size in clip space, `pixel.z` the screen's pixels per
/// millimetre.
macro_rules! segment_wgsl {
    () => {
        "
struct Uniforms {
    matrix: mat4x4<f32>, light: vec4<f32>, pixel: vec4<f32>, clips: array<vec4<f32>, 4>,
    // Each kind of line's look from the view's style (`LineTable::rows`): its colour and whether
    // to use it, then its width factor, fixed width (below zero for none) and whether it shows.
    lines: array<vec4<f32>, 20>,
    // Lines by distance (`Style::fade_rows`): the plane distances are measured from, then where
    // lines start to thin and fade, where they are thinnest, and how thin and faint there.
    fade: array<vec4<f32>, 2>,
    // Each kind of face's look (`Style::face_rows`); silhouettes read its outline factor.
    faces: array<vec4<f32>, 8>,
    // Objects' own dash patterns (`lines::pattern_rows`), two rows each: up to seven lengths in
    // millimetres, dash and gap in turn, and how many there are.
    patterns: array<vec4<f32>, 32>,
};
@group(0) @binding(0) var<uniform> uniforms: Uniforms;
// How far a point is between where lines start to thin and fade (0) and where they are
// thinnest and faintest (1).
fn distance_part(p: vec3<f32>) -> f32 {
    let plane = uniforms.fade[0];
    let range = uniforms.fade[1];
    let away = dot(plane.xyz, p) + plane.w;
    return clamp((away - range.x) / max(range.y - range.x, 1e-6), 0.0, 1.0);
}
// Where hidden lines' look is in `lines`, after the nine kinds of line (`HIDDEN_SLOT`).
const HIDDEN_SLOT: u32 = 9u;
// A line's object word: its object's number in the low three bytes (all ones for none), its
// kind in the top byte (`upload::packed`).
const OBJECT_BITS: u32 = 0x00FFFFFFu;
// This pass draws the lines surfaces hide, all in hidden lines' look, as the Technical display
// mode does: `dotted` turns this on.
const DOTTED: bool = false;
// One dot and one gap, in pixels.
const DOT_PERIOD: f32 = 6.0;
// One dash and one gap, in pixels, and how much of it is dash.
const DASH_PERIOD: f32 = 12.0;
const DASH_PART: f32 = 0.66;
// A curve's kind (`LineKind::Curve`), and how far towards the viewer a curve and a selected line
// are nudged, as a share of the depth range, to win over lines in the same place.
const CURVE_KIND: u32 = 1u;
const CURVE_LIFT: f32 = 3e-7;
const SELECTED_LIFT: f32 = 6e-7;
// Whether a line with its kind's pattern (`LineTable::rows`: 0 solid, 1 dashed, 2 dotted, in the
// whole part) is a gap `along` pixels along it.
fn in_gap(pattern: f32, along: f32) -> bool {
    let kind = floor(pattern + 1e-4);
    if (kind > 1.5) { return fract(along / DOT_PERIOD) >= 0.5; }
    if (kind > 0.5) { return fract(along / DASH_PERIOD) >= DASH_PART; }
    return false;
}
// Whether an object's own dash pattern `number` (#170) leaves a gap `mm` millimetres along: its
// lengths are millimetres on paper and screen whatever the zoom, as Rhino draws linetypes, and a
// dash of no length is a dot.
fn in_own_gap(number: u32, mm: f32) -> bool {
    let first = uniforms.patterns[number * 2u];
    let second = uniforms.patterns[number * 2u + 1u];
    var lengths = array<f32, 7>(first.x, first.y, first.z, first.w, second.x, second.y, second.z);
    let count = u32(second.w);
    var total = 0.0;
    for (var i = 0u; i < 7u; i = i + 1u) {
        if (i < count) { total = total + max(lengths[i], select(0.0, DOT_MM, i % 2u == 0u)); }
    }
    if (count == 0u || total <= 0.0) { return false; }
    var at = mm - floor(mm / total) * total;
    for (var i = 0u; i < 7u; i = i + 1u) {
        if (i < count) {
            let length = max(lengths[i], select(0.0, DOT_MM, i % 2u == 0u));
            if (at < length) { return i % 2u == 1u; }
            at = at - length;
        }
    }
    return false;
}
// How long a dot of an object's own pattern is, in millimetres.
const DOT_MM: f32 = 0.2;
// How opaque a line of that pattern number is: a tenth of the number past its pattern is how
// see-through it is.
fn opacity_of(pattern: f32) -> f32 {
    return clamp(1.0 - (pattern - floor(pattern + 1e-4)) * 10.0, 0.0, 1.0);
}
// Plain one-pixel lines, two corners a segment drawn as a line list, for meshes' wires:
// `thin` turns this on.
const THIN: bool = false;
// Clipping planes (spec `layouts.md` §3): `pixel.w` of them, each keeping the side where
// dot(n, p) + d is not above zero.
fn clipped(p: vec3<f32>) -> bool {
    let count = u32(uniforms.pixel.w);
    for (var i = 0u; i < 4u; i = i + 1u) {
        if (i < count && dot(uniforms.clips[i].xyz, p) + uniforms.clips[i].w > 0.0) {
            return true;
        }
    }
    return false;
}
struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) colour: vec3<f32>,
    @location(1) world: vec3<f32>,
    // Where along the line, in pixels, for dashes and dots (`in_gap`).
    @location(2) along: f32,
    // How far across the line from its middle, in pixels, and half its solid width: its outer
    // half pixel fades out, so its edges are smooth rather than stepped.
    @location(3) @interpolate(linear) across: f32,
    @location(4) @interpolate(linear) half: f32,
    // How faint the line is where it is furthest (`distance_part`), 0 for none.
    @location(5) @interpolate(flat) fade: f32,
    // The kind's pattern and opacity as one number (`in_gap`, `opacity_of`).
    @location(6) @interpolate(flat) pattern: f32,
    // The object's own dash pattern's number, 0 for none (`in_own_gap`).
    @location(7) @interpolate(flat) own: u32,
};
fn pixels(width: f32) -> f32 {
    return max(select(-width, width * uniforms.pixel.z, width > 0.0), 1.0);
}
// A line's own width as its kind's look sets it: fixed, or its own times a factor.
fn styled(width: f32, size: vec4<f32>) -> f32 {
    if (size.y >= 0.0) { return size.y; }
    return width * size.x;
}
fn segment(
    corner: u32,
    a: vec3<f32>, given_ca: vec3<f32>, given_wa: f32,
    b: vec3<f32>, given_cb: vec3<f32>, given_wb: f32,
    object: u32,
) -> Out {
    // The look the view's style gives this kind of line; hidden lines all take hidden lines'.
    let number = object & OBJECT_BITS;
    let slot = select((object >> 24u) & 15u, HIDDEN_SLOT, DOTTED);
    let look = uniforms.lines[slot * 2u];
    let size = uniforms.lines[slot * 2u + 1u];
    // A kind the style does not show draws no hidden lines either: Technical shows no mesh
    // wires, behind faces or not (#663).
    let own_shown = uniforms.lines[((object >> 24u) & 15u) * 2u + 1u].z;
    if (size.z < 0.5 || own_shown < 0.5) {
        return Out(vec4<f32>(2.0, 2.0, 2.0, 1.0), given_ca, a, 0.0, 0.0, 0.0, 0.0, 0.0, 0u);
    }
    // A pane hides this object by its own layers: it draws nothing.
    if (hidden_here(select(number, NO_OBJECT, number == OBJECT_BITS))) {
        return Out(vec4<f32>(2.0, 2.0, 2.0, 1.0), given_ca, a, 0.0, 0.0, 0.0, 0.0, 0.0, 0u);
    }
    // Thinner with distance, as far as the style's rule says (`fade`).
    let ta = distance_part(a);
    let tb = distance_part(b);
    let thin = uniforms.fade[1].z;
    // A selected object draws in the selection colour and a pixel wider (`line_width`).
    let chosen = picked(select(number, NO_OBJECT, number == OBJECT_BITS));
    let ca = select(select(given_ca, look.rgb, look.w > 0.5), SELECTED, chosen);
    let cb = select(select(given_cb, look.rgb, look.w > 0.5), SELECTED, chosen);
    let wa = widened(styled(given_wa, size) * mix(1.0, thin, ta), chosen);
    let wb = widened(styled(given_wb, size) * mix(1.0, thin, tb), chosen);
    var pa = uniforms.matrix * vec4<f32>(a, 1.0);
    var pb = uniforms.matrix * vec4<f32>(b, 1.0);
    // Behind the camera: cut the segment where it crosses the near plane.
    if (pa.z < 0.0 && pb.z < 0.0) {
        return Out(vec4<f32>(2.0, 2.0, 2.0, 1.0), ca, a, 0.0, 0.0, 0.0, 0.0, 0.0, 0u);
    }
    if (pa.z < 0.0) { pa = mix(pa, pb, pa.z / (pa.z - pb.z)); }
    if (pb.z < 0.0) { pb = mix(pb, pa, pb.z / (pb.z - pa.z)); }
    let px = uniforms.pixel.xy;
    var along = (pb.xy / pb.w - pa.xy / pa.w) / px;
    let length_px = length(along);
    if (length_px > 1e-6) { along = along / length_px; } else { along = vec2<f32>(1.0, 0.0); }
    let across = vec2<f32>(-along.y, along.x);
    // Corners 0-5 make two triangles: which end, and which side.
    var ends = array<f32, 6>(0.0, 0.0, 1.0, 0.0, 1.0, 1.0);
    var sides = array<f32, 6>(-1.0, 1.0, -1.0, 1.0, 1.0, -1.0);
    // A thin line is just its two ends.
    let end = select(ends[corner], f32(corner), THIN);
    let side = select(sides[corner], 0.0, THIN);
    var at = pa;
    var colour = ca;
    var world = a;
    var half = pixels(wa) * 0.5;
    if (end > 0.5) {
        at = pb;
        colour = cb;
        world = b;
        half = pixels(wb) * 0.5;
    }
    // How faint the line may get far away, worked out for each pixel from where it is; a
    // selected line never fades, so it stays easy to see.
    let fade = select(uniforms.fade[1].w, 0.0, chosen);
    // The kind's pattern; a selected line keeps it but is never see-through.
    let pattern = select(size.w, floor(size.w + 1e-4), chosen);
    // Half a pixel wider each side than the line, for its edge to fade out in.
    let edge = half + 0.5;
    let offset = across * side * edge + along * (end * 2.0 - 1.0) * half;
    // Where lines lie in the same place, a selected one wins, then a curve over an edge, as in
    // Rhino: a curve copied from a surface's edge (DupBorder) shows whole, not mixed with it. The
    // nudge towards the viewer is a few steps of the depth picture's precision, too little to
    // bring a line in front of anything that is really nearer.
    let kind = (object >> 24u) & 15u;
    let lift = select(select(0.0, CURVE_LIFT, kind == CURVE_KIND), SELECTED_LIFT, chosen);
    at = vec4<f32>(at.xy + offset * px * at.w, at.z - lift * at.w, at.w);
    // Measured along the line from a fixed point on screen, not from the segment's start, so the
    // dots run on across the short segments of a curve instead of each starting with a dot.
    let run = dot(at.xy / at.w / px, along);
    return Out(at, colour, world, run, side * edge, half, fade, pattern, object >> 28u);
}
@fragment fn fragment_main(input: Out) -> @location(0) vec4<f32> {
    if (clipped(input.world)) { discard; }
    if (in_gap(input.pattern, input.along)) { discard; }
    if (input.own > 0u && in_own_gap(input.own, input.along / uniforms.pixel.z)) { discard; }
    let faint = input.fade * distance_part(input.world);
    let shown = clamp(input.half + 0.5 - abs(input.across), 0.0, 1.0) * (1.0 - faint);
    let cover = shown * opacity_of(input.pattern);
    if (cover <= 0.0) { discard; }
    return vec4<f32>(input.colour, cover);
}
"
    };
}

/// The model's lines: each segment is one instance, both its ends.
pub(crate) const LINE_SHADER: &str = concat!(
    segment_wgsl!(),
    "
@vertex fn vertex_main(
    @builtin(vertex_index) corner: u32,
    @location(0) a: vec3<f32>, @location(1) ca: vec3<f32>, @location(2) wa: f32,
    @location(6) object: u32,
    @location(3) b: vec3<f32>, @location(4) cb: vec3<f32>, @location(5) wb: f32,
    @location(7) object_b: u32,
) -> Out {
    return segment(corner, a, ca, wa, b, cb, wb, object);
}"
);

/// Meshes' wires (`gpu/wires.rs`): a mesh's points, one vertex each, with where the mesh sits, its
/// colour and its object, for the whole draw. Plain one-pixel lines, in the look the view's style
/// gives a mesh's wires, as [`LINE_SHADER`] draws them thin: the selection colour when selected,
/// thinner and fainter with distance where the style says, cut by clipping planes, and dotted
/// behind faces with hidden lines. The dots are measured across the screen, as a wire's other end
/// is not known here.
pub(crate) const WIRE_SHADER: &str = concat!(
    segment_wgsl!(),
    "
@vertex fn vertex_main(
    @location(0) p: vec3<f32>, @location(1) middle: vec3<f32>, @location(2) given: vec3<f32>,
    @location(3) object: u32,
) -> Out {
    let a = middle + p;
    let number = object & OBJECT_BITS;
    let slot = select((object >> 24u) & 15u, HIDDEN_SLOT, DOTTED);
    let look = uniforms.lines[slot * 2u];
    let size = uniforms.lines[slot * 2u + 1u];
    let own_shown = uniforms.lines[((object >> 24u) & 15u) * 2u + 1u].z;
    if (size.z < 0.5 || own_shown < 0.5) {
        return Out(vec4<f32>(2.0, 2.0, 2.0, 1.0), given, a, 0.0, 0.0, 0.0, 0.0, 0.0, 0u);
    }
    // A pane hides this object by its own layers: it draws nothing, as a kind the style hides.
    if (hidden_here(select(number, NO_OBJECT, number == OBJECT_BITS))) {
        return Out(vec4<f32>(2.0, 2.0, 2.0, 1.0), given, a, 0.0, 0.0, 0.0, 0.0, 0.0, 0u);
    }
    let chosen = picked(select(number, NO_OBJECT, number == OBJECT_BITS));
    let colour = select(select(given, look.rgb, look.w > 0.5), SELECTED, chosen);
    let at = uniforms.matrix * vec4<f32>(a, 1.0);
    let lift = select(0.0, SELECTED_LIFT, chosen);
    let px = uniforms.pixel.xy;
    let run = (at.x / at.w / px.x + at.y / at.w / px.y) * 0.70710678;
    let fade = select(uniforms.fade[1].w, 0.0, chosen);
    let pattern = select(size.w, floor(size.w + 1e-4), chosen);
    return Out(vec4<f32>(at.xy, at.z - lift * at.w, at.w), colour, a, run, 0.0, 0.5, fade, pattern, 0u);
}"
);

/// Whole circles (#153): each circle is one instance, its centre and its two axes as long as
/// its radius, drawn as [`crate::CIRCLE_SEGMENTS`] segments worked out here, six corners each.
/// `CIRCLE_SEGMENTS` is put in front with the selection table ([`table_wgsl`]).
pub(crate) const CIRCLE_SHADER: &str = concat!(
    segment_wgsl!(),
    "
@vertex fn vertex_main(
    @builtin(vertex_index) index: u32,
    @location(0) centre: vec3<f32>, @location(1) x: vec3<f32>, @location(2) y: vec3<f32>,
    @location(3) colour: vec3<f32>, @location(4) width: f32, @location(5) object: u32,
) -> Out {
    let step = 6.283185307179586 / f32(CIRCLE_SEGMENTS);
    let piece = index / 6u;
    let ta = f32(piece) * step;
    let tb = f32(piece + 1u) * step;
    let a = centre + x * cos(ta) + y * sin(ta);
    let b = centre + x * cos(tb) + y * sin(tb);
    return segment(index % 6u, a, colour, width, b, colour, width, object);
}"
);

/// What the silhouettes' shaders share: `silhouette` draws one corner of a turn, the line two
/// triangles share, from that and each triangle's far corner (`turns.rs`). It is drawn as an edge
/// where, seen on screen, both far corners lie on the same side of the line: one triangle faces
/// the viewer and the other away. Elsewhere, and where a corner is behind the camera, it is left out.
macro_rules! silhouette_wgsl {
    () => {
        "
fn on_screen(p: vec3<f32>) -> vec3<f32> {
    let at = uniforms.matrix * vec4<f32>(p, 1.0);
    return vec3<f32>(at.xy / max(at.w, 1e-12), at.w);
}
// The kinds of line a mesh's and a SubD's turns draw as (`LineKind::MeshEdge`, `SubdEdge`).
const MESH_EDGE: u32 = 8u;
const SUBD_EDGE: u32 = 5u;
fn turns_away(a: vec3<f32>, b: vec3<f32>, c: vec3<f32>, d: vec3<f32>) -> bool {
    let sa = on_screen(a);
    let sb = on_screen(b);
    let sc = on_screen(c);
    let sd = on_screen(d);
    if (min(min(sa.z, sb.z), min(sc.z, sd.z)) <= 0.0) { return false; }
    let line = sb.xy - sa.xy;
    let to_c = sc.xy - sa.xy;
    let to_d = sd.xy - sa.xy;
    return (line.x * to_c.y - line.y * to_c.x) * (line.x * to_d.y - line.y * to_d.x) > 0.0;
}
fn silhouette(
    corner: u32, a: vec3<f32>, b: vec3<f32>, c: vec3<f32>, d: vec3<f32>,
    colour: vec3<f32>, width: f32, object: u32,
) -> Out {
    // The outline factor of the turn's kind of object, from its kind of line: none hides it,
    // and thicker doubles it (`OutlineLook::kinds`).
    let line = (object >> 24u) & 15u;
    let face = select(select(1u, 2u, line == MESH_EDGE), 3u, line == SUBD_EDGE);
    let factor = uniforms.faces[face * 2u + 1u].z;
    var out = segment(corner, a, colour, width * factor, b, colour, width * factor, object);
    if (factor <= 0.0 || !turns_away(a, b, c, d)) { out.position = vec4<f32>(2.0, 2.0, 2.0, 1.0); }
    return out;
}
"
    };
}

/// Silhouettes of curved faces (`turns.rs`): each turn is one instance, its four corners.
pub(crate) const TURN_SHADER: &str = concat!(
    segment_wgsl!(),
    silhouette_wgsl!(),
    "
@vertex fn vertex_main(
    @builtin(vertex_index) corner: u32,
    @location(0) a: vec3<f32>, @location(1) b: vec3<f32>,
    @location(2) c: vec3<f32>, @location(3) d: vec3<f32>,
    @location(4) colour: vec3<f32>, @location(5) width: f32, @location(6) object: u32,
) -> Out {
    return silhouette(corner, a, b, c, d, colour, width, object);
}"
);

/// Silhouettes of big meshes (`big_turns.rs`): each turn is one instance, four vertex numbers into
/// the mesh's points, whose texture starts with how the mesh draws (`gpu/big_turns.rs`). `POINT_ROW`
/// is put in front.
pub(crate) const BIG_TURN_SHADER: &str = concat!(
    segment_wgsl!(),
    silhouette_wgsl!(),
    "
@group(1) @binding(0) var points: texture_2d<u32>;
fn point(number: u32) -> vec3<f32> {
    let at = vec2<u32>(number % POINT_ROW, number / POINT_ROW + 1u);
    return bitcast<vec3<f32>>(textureLoad(points, at, 0).xyz);
}
@vertex fn vertex_main(
    @builtin(vertex_index) corner: u32, @location(0) turn: vec4<u32>,
) -> Out {
    let placed = textureLoad(points, vec2<u32>(0u, 0u), 0);
    let looks = bitcast<vec4<f32>>(textureLoad(points, vec2<u32>(1u, 0u), 0));
    let middle = bitcast<vec3<f32>>(placed.xyz);
    return silhouette(
        corner, middle + point(turn.x), middle + point(turn.y),
        middle + point(turn.z), middle + point(turn.w),
        looks.rgb, looks.a, placed.w,
    );
}"
);

/// Faces, each kind as the view's style gives it (`Style::face_rows`): shown or not, in one
/// colour or its own (the selection colour when selected), and how opaque. One pass draws the
/// opaque ones, hiding what is behind them; `see_through` makes a pass drawing the others over
/// the lines, so lines behind them show through. Lit mostly from the camera, like a headlight,
/// so whatever faces the viewer is brightest, or flat where the style says (Hidden, #164). Both
/// sides of a face are lit alike, as an open surface can be seen from either.
pub(crate) const FACE_SHADER: &str = "
struct Uniforms {
    matrix: mat4x4<f32>,
    // The direction faces are lit from, and 1 after it where the style lights them flat.
    light: vec4<f32>,
    pixel: vec4<f32>, clips: array<vec4<f32>, 4>,
    lines: array<vec4<f32>, 20>,
    fade: array<vec4<f32>, 2>,
    // Each kind of face's look (`Style::face_rows`): its colour and whether to use it, then its
    // opacity and whether it shows.
    faces: array<vec4<f32>, 8>,
};
@group(0) @binding(0) var<uniform> uniforms: Uniforms;
// A face's object word: its object's number in the low three bytes (all ones for none), its
// kind in the top byte (`upload::packed`).
const OBJECT_BITS: u32 = 0x00FFFFFFu;
// This pass draws the see-through faces rather than the opaque ones: `see_through` turns it on.
const SEE_THROUGH: bool = false;
// A command's preview: half see-through in its own colour whatever the style, lit (`preview`).
const PREVIEW: bool = false;
// Clipping planes (spec `layouts.md` §3): `pixel.w` of them, each keeping the side where
// dot(n, p) + d is not above zero.
fn clipped(p: vec3<f32>) -> bool {
    let count = u32(uniforms.pixel.w);
    for (var i = 0u; i < 4u; i = i + 1u) {
        if (i < count && dot(uniforms.clips[i].xyz, p) + uniforms.clips[i].w > 0.0) {
            return true;
        }
    }
    return false;
}
struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) colour: vec3<f32>,
    @location(2) world: vec3<f32>,
    // How opaque, 0 where the face's kind is hidden.
    @location(3) @interpolate(flat) opacity: f32,
};
@vertex fn vertex_main(
    @location(0) p: vec3<f32>, @location(1) n: vec3<f32>, @location(2) c: vec3<f32>,
    @location(3) object: u32,
) -> Out {
    let at = uniforms.matrix * vec4<f32>(p, 1.0);
    if (PREVIEW) { return Out(at, n, c, p, 0.5); }
    let number = object & OBJECT_BITS;
    let kind = object >> 24u;
    let look = uniforms.faces[kind * 2u];
    let how = uniforms.faces[kind * 2u + 1u];
    // A pane hides this object by its own layers: it draws nothing, as a kind the style hides.
    if (hidden_here(select(number, NO_OBJECT, number == OBJECT_BITS))) {
        return Out(vec4<f32>(2.0, 2.0, 2.0, 1.0), n, c, p, 0.0);
    }
    // A kind in one colour keeps it when selected: its selection shows by its lines.
    let chosen = picked(select(number, NO_OBJECT, number == OBJECT_BITS));
    let colour = select(select(c, SELECTED, chosen), look.rgb, look.w > 0.5);
    return Out(at, n, colour, p, select(0.0, how.x, how.y > 0.5));
}
@fragment fn fragment_main(input: Out) -> @location(0) vec4<f32> {
    if (clipped(input.world)) { discard; }
    var alpha = 1.0;
    if (PREVIEW) {
        alpha = input.opacity;
    } else {
        if (input.opacity <= 0.0 || (input.opacity < 1.0) != SEE_THROUGH) { discard; }
        if (SEE_THROUGH) { alpha = input.opacity; }
        if (uniforms.light.w > 0.5) { return vec4<f32>(input.colour, alpha); }
    }
    let n = normalize(input.normal);
    let facing = abs(dot(n, uniforms.light.xyz));
    // A little light from above as well, so tops and sides of a box differ.
    let above = abs(n.z);
    return vec4<f32>(input.colour * (0.25 + 0.5 * facing + 0.2 * above), alpha);
}";

/// [`FACE_SHADER`] drawing the faces the style makes see-through, over the lines.
pub(crate) fn see_through_faces() -> String {
    let on = FACE_SHADER.replace(
        "const SEE_THROUGH: bool = false;",
        "const SEE_THROUGH: bool = true;",
    );
    debug_assert_ne!(on, FACE_SHADER, "the face shader has no see-through switch");
    on
}

/// [`FACE_SHADER`] drawing a command's preview, ghosted in every display mode.
pub(crate) fn preview_faces() -> String {
    let on = FACE_SHADER.replace(
        "const PREVIEW: bool = false;",
        "const PREVIEW: bool = true;",
    );
    debug_assert_ne!(on, FACE_SHADER, "the face shader has no preview switch");
    on
}

/// `shader`, built on the shared line code, drawing dotted, for the Technical display mode's
/// hidden lines (#164): a dot and a gap every 6 pixels along each segment (`DOT_PERIOD`).
pub(crate) fn dotted(shader: &str) -> String {
    let dotted = shader.replace("const DOTTED: bool = false;", "const DOTTED: bool = true;");
    debug_assert_ne!(dotted, shader, "the shader has no dotted switch");
    dotted
}

/// The line `shader` drawing plain one-pixel lines, two corners a segment, for meshes' wires.
pub(crate) fn thin(shader: &str) -> String {
    let thin = shader.replace("const THIN: bool = false;", "const THIN: bool = true;");
    debug_assert_ne!(thin, shader, "the shader has no thin switch");
    thin
}

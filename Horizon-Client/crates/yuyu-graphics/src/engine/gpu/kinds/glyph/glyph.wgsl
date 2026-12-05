// Les lettres de yuyu-graphics : un rectangle par lettre, en pixels entiers de la cible, qui lit
// sa couverture dans sa page de l'atlas (une seule composante, rendue par swash à la taille
// exacte). Précédé de common.wgsl.

struct Glyph {
    rect: vec4<f32>,  // x, y, largeur, hauteur, en pixels de la cible
    uv: vec4<f32>,    // coin de la lettre dans sa page, en texels ; page
    color: vec4<f32>,
    clip: vec4<f32>,
    clip_radii: vec4<f32>,
}

@group(0) @binding(1) var<storage, read> glyphs: array<Glyph>;
@group(0) @binding(2) var atlas: texture_2d_array<f32>;

struct VsOut {
    @builtin(position) position: vec4<f32>,
    @location(0) local: vec2<f32>,
    @location(1) @interpolate(flat) index: u32,
}

@vertex
fn vs_main(@builtin(vertex_index) vertex: u32, @builtin(instance_index) index: u32) -> VsOut {
    let rect = glyphs[index].rect;
    let px = clamp_to_clip(rect.xy + corner(vertex) * rect.zw, glyphs[index].clip);
    var out: VsOut;
    out.position = to_clip_space(px);
    out.local = px - rect.xy;
    out.index = index;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let glyph = glyphs[in.index];
    // Le rectangle est en pixels entiers : chaque fragment tombe sur un texel exact.
    let texel = vec2<i32>(floor(glyph.uv.xy + in.local));
    let coverage = textureLoad(atlas, texel, i32(glyph.uv.z), 0).r;
    let clipped = clip_cover(in.position.xy, glyph.clip, glyph.clip_radii);
    return premultiply(glyph.color) * coverage * clipped;
}

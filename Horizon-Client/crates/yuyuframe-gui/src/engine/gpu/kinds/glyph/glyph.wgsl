// Les lettres de yuyuframe-gui : un rectangle par lettre qui lit sa couverture dans sa page de
// l'atlas (une seule composante, rendue par swash à la taille exacte). Précédé de common.wgsl.
//
// Au repos, le rectangle a la taille de la lettre rendue, en pixels entiers : chaque fragment tombe
// sur un texel exact (`textureLoad`). Dans un calque qui zoome, il est plus grand ou plus petit que
// la lettre : elle est lue filtrée, sans jamais sortir de sa zone de l'atlas.

struct Glyph {
    rect: vec4<f32>,   // x, y, largeur, hauteur, en pixels de la cible
    uv: vec4<f32>,     // coin et taille de la lettre dans sa page, en texels
    extra: vec4<f32>,  // page
    color: vec4<f32>,
    clip: vec4<f32>,
    clip_radii: vec4<f32>,
}

@group(0) @binding(1) var<storage, read> glyphs: array<Glyph>;
@group(0) @binding(2) var atlas: texture_2d_array<f32>;
@group(0) @binding(3) var linear: sampler;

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
    let page = i32(glyph.extra.x);
    var coverage = 0.0;
    if all(abs(glyph.rect.zw - glyph.uv.zw) < vec2<f32>(0.001)) {
        let texel = vec2<i32>(floor(glyph.uv.xy + in.local));
        coverage = textureLoad(atlas, texel, page, 0).r;
    } else {
        let at = glyph.uv.xy + in.local * glyph.uv.zw / max(glyph.rect.zw, vec2<f32>(0.0001));
        let texel = clamp(at, glyph.uv.xy, glyph.uv.xy + glyph.uv.zw);
        let dims = vec2<f32>(textureDimensions(atlas));
        coverage = textureSampleLevel(atlas, linear, texel / dims, page, 0.0).r;
    }
    let clipped = clip_cover(in.position.xy, glyph.clip, glyph.clip_radii);
    return premultiply(glyph.color) * coverage * clipped;
}

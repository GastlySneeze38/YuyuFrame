// Les lettres de yuyu-graphics : un rectangle par lettre, en pixels entiers de la cible, qui lit
// sa couverture dans l'atlas (une seule composante, rendue par swash à la taille exacte).
//
// Couleur reçue en sRGB, alpha non prémultiplié ; sortie prémultipliée, convertie en linéaire
// seulement si la cible est une vue sRGB (comme quad.wgsl).

struct Globals {
    // largeur, hauteur de la cible en pixels, cible sRGB (1) ou non (0), échelle interface → pixels
    size: vec4<f32>,
}

struct Glyph {
    rect: vec4<f32>,  // x, y, largeur, hauteur, en pixels de la cible
    uv: vec4<f32>,    // coin de la lettre dans l'atlas, en texels
    color: vec4<f32>,
}

@group(0) @binding(0) var<uniform> globals: Globals;
@group(0) @binding(1) var<storage, read> glyphs: array<Glyph>;
@group(0) @binding(2) var atlas: texture_2d<f32>;

struct VsOut {
    @builtin(position) position: vec4<f32>,
    @location(0) local: vec2<f32>,
    @location(1) @interpolate(flat) index: u32,
}

@vertex
fn vs_main(@builtin(vertex_index) vertex: u32, @builtin(instance_index) index: u32) -> VsOut {
    let rect = glyphs[index].rect;
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0),
        vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0),
    );
    let local = corners[vertex] * rect.zw;
    let px = rect.xy + local;
    var out: VsOut;
    out.position = vec4<f32>(px.x / globals.size.x * 2.0 - 1.0, 1.0 - px.y / globals.size.y * 2.0, 0.0, 1.0);
    out.local = local;
    out.index = index;
    return out;
}

fn to_linear(c: vec3<f32>) -> vec3<f32> {
    let low = c / 12.92;
    let high = pow((c + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4));
    return select(high, low, c <= vec3<f32>(0.04045));
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let glyph = glyphs[in.index];
    // Le rectangle est en pixels entiers : chaque fragment tombe sur un texel exact.
    let texel = vec2<i32>(floor(glyph.uv.xy + in.local));
    let coverage = textureLoad(atlas, texel, 0).r;
    var rgb = glyph.color.rgb;
    if globals.size.z > 0.5 {
        rgb = to_linear(rgb);
    }
    let a = glyph.color.a * coverage;
    return vec4<f32>(rgb * a, a);
}

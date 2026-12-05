// Les images de yuyu-graphics : un rectangle (coins arrondis possibles) qui lit sa zone de l'atlas
// des images, filtrée, multipliée par une teinte. Précédé de common.wgsl.
//
// L'atlas garde des pixels sRGB à alpha prémultiplié (filtrage correct sur les bords) ; la sortie
// est convertie en linéaire seulement si la cible est une vue sRGB.

struct Img {
    rect: vec4<f32>,       // pixels d'interface
    uv: vec4<f32>,         // coin et taille de l'image dans sa page, en texels
    tint: vec4<f32>,
    radii: vec4<f32>,
    extra: vec4<f32>,      // page de l'atlas
    clip: vec4<f32>,
    clip_radii: vec4<f32>,
}

@group(0) @binding(1) var<storage, read> images: array<Img>;
@group(0) @binding(2) var atlas: texture_2d_array<f32>;
@group(0) @binding(3) var linear: sampler;

struct VsOut {
    @builtin(position) position: vec4<f32>,
    @location(0) at: vec2<f32>,
    @location(1) @interpolate(flat) index: u32,
}

@vertex
fn vs_main(@builtin(vertex_index) vertex: u32, @builtin(instance_index) index: u32) -> VsOut {
    let rect = images[index].rect;
    // Un pixel de la cible en plus pour l'anticrénelage des coins.
    let grow = 1.0 / globals.size.w;
    let at = rect.xy - vec2<f32>(grow) + corner(vertex) * (rect.zw + vec2<f32>(2.0 * grow));
    let px = clamp_to_clip(at * globals.size.w, images[index].clip);
    var out: VsOut;
    out.position = to_clip_space(px);
    out.at = px / globals.size.w;
    out.index = index;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let img = images[in.index];
    let half = img.rect.zw * 0.5;
    let radii = clamp(img.radii, vec4<f32>(0.0), vec4<f32>(min(half.x, half.y)));
    let d = rounded_box(in.at - (img.rect.xy + half), half, radii);
    let cover = clamp(0.5 - d * globals.size.w, 0.0, 1.0);

    // Dans l'image, sans jamais lire hors de sa zone (le filtrage déborderait sur la voisine).
    let local = clamp((in.at - img.rect.xy) / max(img.rect.zw, vec2<f32>(0.0001)), vec2<f32>(0.0), vec2<f32>(1.0));
    let texel = clamp(img.uv.xy + local * img.uv.zw, img.uv.xy + vec2<f32>(0.5), img.uv.xy + img.uv.zw - vec2<f32>(0.5));
    let dims = vec2<f32>(textureDimensions(atlas));
    var c = textureSampleLevel(atlas, linear, texel / dims, i32(img.extra.x), 0.0);
    if globals.size.z > 0.5 && c.a > 0.0 {
        c = vec4<f32>(to_linear(c.rgb / c.a) * c.a, c.a);
    }
    // Couleur prémultipliée × teinte : la teinte multiplie chaque composante, son alpha estompe.
    let tint = premultiply(vec4<f32>(img.tint.rgb, 1.0)).rgb;
    let colored = vec4<f32>(c.rgb * tint, c.a) * img.tint.a;
    return colored * cover * clip_cover(in.position.xy, img.clip, img.clip_radii);
}

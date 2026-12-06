// Les images de yuyuframe-gui : un rectangle (coins arrondis possibles) qui lit sa zone de l'atlas
// des images, filtrée ou au plus proche (pixel art), entière ou en neuf morceaux, multipliée par
// une teinte. Précédé de common.wgsl.
//
// L'atlas garde des pixels sRGB à alpha prémultiplié (filtrage correct sur les bords) ; la sortie
// est convertie en linéaire seulement si la cible est une vue sRGB.

struct Img {
    rect: vec4<f32>,       // pixels d'interface
    uv: vec4<f32>,         // coin et taille de l'image dans sa page, en texels
    tint: vec4<f32>,
    radii: vec4<f32>,
    extra: vec4<f32>,      // page, pixel art (1), neuf morceaux (1)
    insets: vec4<f32>,     // bords de l'image en texels : gauche, haut, droite, bas
    border: vec4<f32>,     // bords dessinés, pixels d'interface : gauche, haut, droite, bas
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

// Une valeur gardée dans [lo + ½, hi − ½] : le filtrage d'un morceau ne lit pas son voisin.
fn keep_inside(v: f32, lo: f32, hi: f32) -> f32 {
    if hi - lo < 1.0 {
        return (lo + hi) * 0.5;
    }
    return clamp(v, lo + 0.5, hi - 0.5);
}

// Une coordonnée du dessin (0..`size`) → une coordonnée dans l'image (0..`source`), en neuf
// morceaux : les bords (`b0`, `b1` dessinés, `i0`, `i1` dans l'image) gardent leur proportion, le
// milieu s'étire. Chaque morceau ne lit que sa zone de l'image.
fn slice_axis(x: f32, size: f32, b0: f32, b1: f32, i0: f32, i1: f32, source: f32) -> f32 {
    if x < b0 {
        return keep_inside(x / max(b0, 0.0001) * i0, 0.0, i0);
    }
    if x > size - b1 {
        return keep_inside(source - (size - x) / max(b1, 0.0001) * i1, source - i1, source);
    }
    return keep_inside(i0 + (x - b0) / max(size - b0 - b1, 0.0001) * (source - i0 - i1), i0, source - i1);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let img = images[in.index];
    let half = img.rect.zw * 0.5;
    let radii = clamp(img.radii, vec4<f32>(0.0), vec4<f32>(min(half.x, half.y)));
    let d = rounded_box(in.at - (img.rect.xy + half), half, radii);
    let cover = clamp(0.5 - d * globals.size.w, 0.0, 1.0);

    let local = clamp(in.at - img.rect.xy, vec2<f32>(0.0), img.rect.zw);
    var inside = vec2<f32>(0.0);
    if img.extra.z > 0.5 {
        inside = vec2<f32>(
            slice_axis(local.x, img.rect.z, img.border.x, img.border.z, img.insets.x, img.insets.z, img.uv.z),
            slice_axis(local.y, img.rect.w, img.border.y, img.border.w, img.insets.y, img.insets.w, img.uv.w),
        );
    } else {
        inside = local / max(img.rect.zw, vec2<f32>(0.0001)) * img.uv.zw;
    }
    var texel = img.uv.xy + inside;
    if img.extra.y > 0.5 {
        // Au plus proche : le centre du texel, lu filtré, donne ce texel exactement.
        texel = floor(clamp(texel, img.uv.xy, img.uv.xy + img.uv.zw - vec2<f32>(0.001))) + vec2<f32>(0.5);
    } else {
        // Dans l'image, sans jamais lire hors de sa zone (le filtrage déborderait sur la voisine).
        texel = clamp(texel, img.uv.xy + vec2<f32>(0.5), img.uv.xy + img.uv.zw - vec2<f32>(0.5));
    }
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

// Ce que partagent les shaders de l'interface (quads, lettres, images, verre) : placé en tête de
// chacun par `concat!` (le WGSL n'a pas d'inclusion).
//
// Conventions : les couleurs arrivent en sRGB, alpha non prémultiplié ; la sortie est
// prémultipliée, convertie en linéaire seulement si la cible est une vue sRGB. Chaque instance
// porte sa découpe en pixels de la cible (`clip` : x0, y0, x1, y1 ; `clip_radii` : un rayon par
// coin) : le rectangle est fait par chaque vertex shader (`clamp_to_clip`, le même effet qu'un
// rectangle de découpe du GPU, ce qui laisse des découpes différentes dans un même appel), les
// coins arrondis le sont ici, par la même distance que les quads.

struct Globals {
    // largeur, hauteur de la cible en pixels, cible sRGB (1) ou non (0), échelle interface → pixels
    size: vec4<f32>,
}

@group(0) @binding(0) var<uniform> globals: Globals;

// Les six sommets d'un rectangle, en coordonnées 0..1.
fn corner(vertex: u32) -> vec2<f32> {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0),
        vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0),
    );
    return corners[vertex];
}

// Un sommet (pixels de la cible) ramené dans le rectangle de la découpe, arrondi aux pixels entiers
// vers l'extérieur : exactement les pixels qu'aurait gardés un rectangle de découpe du GPU.
fn clamp_to_clip(px: vec2<f32>, clip: vec4<f32>) -> vec2<f32> {
    return clamp(px, floor(clip.xy), max(ceil(clip.zw), floor(clip.xy)));
}

// Un point en pixels de la cible → coordonnées du GPU.
fn to_clip_space(px: vec2<f32>) -> vec4<f32> {
    return vec4<f32>(px.x / globals.size.x * 2.0 - 1.0, 1.0 - px.y / globals.size.y * 2.0, 0.0, 1.0);
}

fn to_linear(c: vec3<f32>) -> vec3<f32> {
    let low = c / 12.92;
    let high = pow((c + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4));
    return select(high, low, c <= vec3<f32>(0.04045));
}

// Couleur sRGB non prémultipliée → couleur de sortie prémultipliée.
fn premultiply(c: vec4<f32>) -> vec4<f32> {
    var rgb = c.rgb;
    if globals.size.z > 0.5 {
        rgb = to_linear(rgb);
    }
    return vec4<f32>(rgb * c.a, c.a);
}

// Distance signée au rectangle arrondi de demi-taille `half`, centré à l'origine (y vers le bas).
fn rounded_box(p: vec2<f32>, half: vec2<f32>, radii: vec4<f32>) -> f32 {
    var r = radii.x;
    if p.x >= 0.0 {
        if p.y >= 0.0 { r = radii.z; } else { r = radii.y; }
    } else if p.y >= 0.0 {
        r = radii.w;
    }
    let q = abs(p) - half + vec2<f32>(r);
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

// Combien le pixel `px` (pixels de la cible) est dans la découpe arrondie de l'instance.
fn clip_cover(px: vec2<f32>, clip: vec4<f32>, radii: vec4<f32>) -> f32 {
    if all(radii <= vec4<f32>(0.0)) {
        return 1.0;
    }
    let half = max((clip.zw - clip.xy) * 0.5, vec2<f32>(0.0));
    let center = clip.xy + half;
    let r = min(radii, vec4<f32>(min(half.x, half.y)));
    return clamp(0.5 - rounded_box(px - center, half, r), 0.0, 1.0);
}

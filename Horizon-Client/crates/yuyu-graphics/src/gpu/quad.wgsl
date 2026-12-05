// Le quad de yuyu-graphics : un rectangle à quatre rayons, avec contour, ombre portée et dégradé
// jusqu'à 8 arrêts, dessiné en une instance (docs/client-horizon/bibliotheque-graphique.md).
//
// - la forme : la distance au rectangle arrondi d'Inigo Quilez, un rayon par coin ;
// - l'anticrénelage : analytique, à partir de la distance en pixels, sans multi-échantillonnage ;
// - l'ombre : la forme floutée par une gaussienne, approchée par la fonction d'erreur sur la
//   distance (pas de passe de flou) ;
// - les couleurs arrivent en sRGB, alpha non prémultiplié ; la sortie est prémultipliée, convertie
//   en linéaire seulement si la cible est une vue sRGB.

struct Globals {
    // largeur, hauteur de la cible en pixels, cible sRGB (1) ou non (0), échelle interface → pixels
    size: vec4<f32>,
}

struct Quad {
    rect: vec4<f32>,          // x, y, largeur, hauteur (pixels d'interface)
    radii: vec4<f32>,         // haut-gauche, haut-droite, bas-droite, bas-gauche
    border_color: vec4<f32>,
    shadow_color: vec4<f32>,
    params: vec4<f32>,        // épaisseur du contour, flou de l'ombre, étalement, nombre d'arrêts
    extra: vec4<f32>,         // décalage de l'ombre x, y, dégradé radial (1) ou linéaire (0), angle
    offsets: array<vec4<f32>, 2>,
    colors: array<vec4<f32>, 8>,
}

@group(0) @binding(0) var<uniform> globals: Globals;
@group(0) @binding(1) var<storage, read> quads: array<Quad>;

struct VsOut {
    @builtin(position) position: vec4<f32>,
    // Position en pixels d'interface : les distances s'y calculent, l'anticrénelage les ramène en
    // pixels de la cible.
    @location(0) at: vec2<f32>,
    @location(1) @interpolate(flat) index: u32,
}

@vertex
fn vs_main(@builtin(vertex_index) vertex: u32, @builtin(instance_index) index: u32) -> VsOut {
    let rect = quads[index].rect;
    let shadow = quads[index].shadow_color;
    var reach = 0.0;
    if shadow.a > 0.0 {
        let p = quads[index].params;
        let offset = quads[index].extra.xy;
        reach = max(p.y, 0.0) * 1.5 + max(p.z, 0.0) + max(abs(offset.x), abs(offset.y));
    }
    // Un pixel de la cible en plus, pour l'anticrénelage du bord.
    let grow = reach + 1.0 / globals.size.w;
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0),
        vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0),
    );
    let corner = corners[vertex];
    let at = rect.xy - vec2<f32>(grow) + corner * (rect.zw + vec2<f32>(2.0 * grow));
    let px = at * globals.size.w;
    var out: VsOut;
    out.position = vec4<f32>(px.x / globals.size.x * 2.0 - 1.0, 1.0 - px.y / globals.size.y * 2.0, 0.0, 1.0);
    out.at = at;
    out.index = index;
    return out;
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

// La fonction d'erreur (Abramowitz et Stegun 7.1.27), assez précise pour une ombre.
fn erf(x: f32) -> f32 {
    let s = sign(x);
    let a = abs(x);
    let t = 1.0 + (0.278393 + (0.230389 + 0.078108 * a * a) * a) * a;
    let t2 = t * t;
    return s - s / (t2 * t2);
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

fn stop_offset(index: u32, k: u32) -> f32 {
    return quads[index].offsets[k / 4u][k % 4u];
}

// La couleur du remplissage au point `at`, prémultipliée.
fn fill_color(index: u32, at: vec2<f32>) -> vec4<f32> {
    let count = u32(quads[index].params.w);
    if count <= 1u {
        return premultiply(quads[index].colors[0]);
    }
    let rect = quads[index].rect;
    let half = rect.zw * 0.5;
    let rel = at - (rect.xy + half);
    var t = 0.0;
    if quads[index].extra.z > 0.5 {
        t = length(rel / max(half, vec2<f32>(0.001)));
    } else {
        let angle = quads[index].extra.w;
        let dir = vec2<f32>(cos(angle), sin(angle));
        let extent = abs(half.x * dir.x) + abs(half.y * dir.y);
        t = dot(rel, dir) / max(extent, 0.001) * 0.5 + 0.5;
    }
    t = clamp(t, 0.0, 1.0);
    var previous_offset = stop_offset(index, 0u);
    var previous = premultiply(quads[index].colors[0]);
    if t <= previous_offset {
        return previous;
    }
    for (var k = 1u; k < count; k = k + 1u) {
        let offset = stop_offset(index, k);
        let color = premultiply(quads[index].colors[k]);
        if t <= offset {
            let f = (t - previous_offset) / max(offset - previous_offset, 0.00001);
            return mix(previous, color, f);
        }
        previous_offset = offset;
        previous = color;
    }
    return previous;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let index = in.index;
    let rect = quads[index].rect;
    let half = rect.zw * 0.5;
    let p = in.at - (rect.xy + half);
    let radii = clamp(quads[index].radii, vec4<f32>(0.0), vec4<f32>(min(half.x, half.y)));
    // Distances en pixels d'interface, couverture en pixels de la cible.
    let scale = globals.size.w;
    let d = rounded_box(p, half, radii);
    let cover = clamp(0.5 - d * scale, 0.0, 1.0);

    let params = quads[index].params;
    var shape = fill_color(index, in.at);
    if params.x > 0.0 {
        let inside = clamp(0.5 - (d + params.x) * scale, 0.0, 1.0);
        shape = mix(premultiply(quads[index].border_color), shape, inside);
    }
    shape = shape * cover;

    let shadow_color = quads[index].shadow_color;
    if shadow_color.a <= 0.0 {
        return shape;
    }
    let blur = max(params.y, 0.0);
    let spread = params.z;
    let shadow_half = max(half + vec2<f32>(spread), vec2<f32>(0.0));
    let shadow_radii = max(radii + vec4<f32>(spread), vec4<f32>(0.0));
    let ds = rounded_box(p - quads[index].extra.xy, shadow_half, shadow_radii);
    var amount = 0.0;
    if blur * scale < 0.5 {
        amount = clamp(0.5 - ds * scale, 0.0, 1.0);
    } else {
        // Le flou est le diamètre visible, comme `box-shadow` : sigma = flou / 2.
        let sigma = blur * 0.5;
        amount = 0.5 - 0.5 * erf(ds / (sigma * 1.41421356));
    }
    let shadow = premultiply(shadow_color) * amount;
    return shape + shadow * (1.0 - shape.a);
}

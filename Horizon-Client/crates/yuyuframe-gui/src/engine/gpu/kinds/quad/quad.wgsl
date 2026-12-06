// Le quad de yuyuframe-gui : une forme (rectangle à quatre rayons, arc d'anneau, losange, segment)
// avec contour, ombre portée et dégradé jusqu'à 8 arrêts, dessinée en une instance
// (docs/client-horizon/bibliotheque-graphique.md). Précédé de common.wgsl.
//
// - la forme : sa distance signée (Inigo Quilez), en pixels d'interface ;
// - l'anticrénelage : analytique, à partir de la distance en pixels, sans multi-échantillonnage ;
// - l'ombre : la forme floutée par une gaussienne, approchée par la fonction d'erreur sur la
//   distance (pas de passe de flou) ;
// - les dégradés : linéaire (angle ou deux points), radial (centré ou placé), conique, quatre coins,
//   tramés d'un demi-niveau contre les paliers.

struct Quad {
    rect: vec4<f32>,          // x, y, largeur, hauteur (pixels d'interface)
    radii: vec4<f32>,         // haut-gauche, haut-droite, bas-droite, bas-gauche
    border_color: vec4<f32>,
    shadow_color: vec4<f32>,
    params: vec4<f32>,        // épaisseur du contour, flou de l'ombre, étalement, nombre d'arrêts
    extra: vec4<f32>,         // décalage de l'ombre x, y, genre de dégradé, -
    gradient: vec4<f32>,      // géométrie du dégradé (angle, points, centre et rayons)
    shape: vec4<f32>,         // genre de forme, puis ses nombres
    shape_more: vec4<f32>,
    offsets: array<vec4<f32>, 2>,
    colors: array<vec4<f32>, 8>,
    clip: vec4<f32>,          // pixels de la cible
    clip_radii: vec4<f32>,
}

const TAU: f32 = 6.28318530718;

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
    let at = rect.xy - vec2<f32>(grow) + corner(vertex) * (rect.zw + vec2<f32>(2.0 * grow));
    let px = clamp_to_clip(at * globals.size.w, quads[index].clip);
    var out: VsOut;
    out.position = to_clip_space(px);
    out.at = px / globals.size.w;
    out.index = index;
    return out;
}

// La fonction d'erreur (Abramowitz et Stegun 7.1.27), assez précise pour une ombre.
fn erf(x: f32) -> f32 {
    let s = sign(x);
    let a = abs(x);
    let t = 1.0 + (0.278393 + (0.230389 + 0.078108 * a * a) * a) * a;
    let t2 = t * t;
    return s - s / (t2 * t2);
}

// Distance au losange de demi-diagonales `b` (Inigo Quilez).
fn rhombus(p: vec2<f32>, b: vec2<f32>) -> f32 {
    let q = abs(p);
    let h = clamp(((b.x - 2.0 * q.x) * b.x - (b.y - 2.0 * q.y) * b.y) / max(dot(b, b), 0.0001), -1.0, 1.0);
    let d = length(q - 0.5 * b * vec2<f32>(1.0 - h, 1.0 + h));
    return d * sign(q.x * b.y + q.y * b.x - b.x * b.y);
}

// Distance au rectangle de demi-taille `half`, sans coins.
fn sharp_box(p: vec2<f32>, half: vec2<f32>) -> f32 {
    let q = abs(p) - half;
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0);
}

// Distance à la forme de l'instance, au point `at` (pixels d'interface).
fn shape_distance(index: u32, at: vec2<f32>) -> f32 {
    let rect = quads[index].rect;
    let half = rect.zw * 0.5;
    let p = at - (rect.xy + half);
    let s = quads[index].shape;
    let kind = u32(s.x + 0.5);
    if kind == 1u {
        // Arc d'anneau : rayon extérieur = demi petit côté, épaisseur vers l'intérieur.
        let outer = min(half.x, half.y);
        let thickness = s.y;
        let mid = outer - thickness * 0.5;
        let ring = abs(length(p) - mid) - thickness * 0.5;
        let sweep = s.w;
        if abs(sweep) >= TAU - 0.0001 {
            return ring;
        }
        let dir = select(1.0, -1.0, sweep < 0.0);
        let span = abs(sweep);
        var a = (atan2(p.y, p.x) - s.z) * dir;
        a = a - floor(a / TAU) * TAU;
        if a <= span {
            return ring;
        }
        let start = s.z;
        let end = s.z + sweep;
        let near_end = (a - span) < (TAU - a);
        let cap = select(start, end, near_end);
        if quads[index].shape_more.x > 0.5 {
            let c = mid * vec2<f32>(cos(cap), sin(cap));
            return length(p - c) - thickness * 0.5;
        }
        // Bout droit : au-delà du rayon qui ferme l'arc.
        let tangent = vec2<f32>(-sin(cap), cos(cap)) * dir;
        let outward = select(-tangent, tangent, near_end);
        return max(ring, dot(p, outward));
    }
    if kind == 2u {
        // Losange, coins arrondis par le premier rayon : le losange rétréci de ce rayon, puis
        // regonflé.
        let r = clamp(quads[index].radii.x, 0.0, min(half.x, half.y) * 0.5);
        let len = length(half);
        let b = max(half - r * len / max(half.yx, vec2<f32>(0.0001)), vec2<f32>(0.0));
        return rhombus(p, b) - r;
    }
    if kind == 3u {
        // Segment, de (s.y, s.z) à (s.w, shape_more.x), largeur shape_more.y.
        let more = quads[index].shape_more;
        let a = s.yz;
        let b = vec2<f32>(s.w, more.x);
        let w = more.y * 0.5;
        let ba = b - a;
        let pa = at - a;
        if more.z > 0.5 {
            let h = clamp(dot(pa, ba) / max(dot(ba, ba), 0.0001), 0.0, 1.0);
            return length(pa - ba * h) - w;
        }
        let len = length(ba);
        let u = ba / max(len, 0.0001);
        let local = vec2<f32>(dot(pa, u), dot(pa, vec2<f32>(-u.y, u.x)));
        return sharp_box(local - vec2<f32>(len * 0.5, 0.0), vec2<f32>(len * 0.5, w));
    }
    let radii = clamp(quads[index].radii, vec4<f32>(0.0), vec4<f32>(min(half.x, half.y)));
    return rounded_box(p, half, radii);
}

fn stop_offset(index: u32, k: u32) -> f32 {
    return quads[index].offsets[k / 4u][k % 4u];
}

// La couleur du remplissage au point `at`, prémultipliée.
fn fill_color(index: u32, at: vec2<f32>) -> vec4<f32> {
    let count = u32(quads[index].params.w);
    let mode = u32(quads[index].extra.z + 0.5);
    let rect = quads[index].rect;
    let uv = (at - rect.xy) / max(rect.zw, vec2<f32>(0.001));
    if mode == 5u {
        let top = mix(premultiply(quads[index].colors[0]), premultiply(quads[index].colors[1]), clamp(uv.x, 0.0, 1.0));
        let bottom = mix(premultiply(quads[index].colors[3]), premultiply(quads[index].colors[2]), clamp(uv.x, 0.0, 1.0));
        return mix(top, bottom, clamp(uv.y, 0.0, 1.0));
    }
    if count <= 1u {
        return premultiply(quads[index].colors[0]);
    }
    let g = quads[index].gradient;
    let half = rect.zw * 0.5;
    let rel = at - (rect.xy + half);
    var t = 0.0;
    if mode == 1u {
        t = length(rel / max(half, vec2<f32>(0.001)));
    } else if mode == 2u {
        let origin = rect.xy + g.xy * rect.zw;
        let d = (g.zw - g.xy) * rect.zw;
        t = dot(at - origin, d) / max(dot(d, d), 0.0001);
    } else if mode == 3u {
        let center = rect.xy + g.xy * rect.zw;
        t = length((at - center) / max(g.zw * rect.zw, vec2<f32>(0.001)));
    } else if mode == 4u {
        let center = rect.xy + g.xy * rect.zw;
        let d = at - center;
        let a = atan2(d.y, d.x) - g.z;
        t = a / TAU - floor(a / TAU);
    } else if mode == 6u {
        // Les bords : 0 dans le rectangle intérieur, 1 sur un bord, longueur par axe normalisée
        // (coins arrondis, sans les diagonales de quatre trapèzes).
        let band = max(g.xy * rect.zw, vec2<f32>(0.001));
        let u = max(abs(rel) - (half - band), vec2<f32>(0.0)) / band;
        t = length(u);
    } else {
        let angle = g.x;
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

// Le tramage des dégradés (`Dither` du client Java) : un bruit d'au plus un demi-niveau, différent
// à chaque pixel et stable d'une image à l'autre (bruit à gradient entrelacé de Jimenez). Une
// couleur unie n'en change pas.
fn dither(c: vec4<f32>, px: vec2<f32>) -> vec4<f32> {
    let noise = fract(52.9829189 * fract(dot(floor(px), vec2<f32>(0.06711056, 0.00583715)))) - 0.5;
    return vec4<f32>(clamp(c.rgb + vec3<f32>(noise / 255.0), vec3<f32>(0.0), vec3<f32>(c.a)), c.a);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let index = in.index;
    let rect = quads[index].rect;
    let half = rect.zw * 0.5;
    let p = in.at - (rect.xy + half);
    let radii = clamp(quads[index].radii, vec4<f32>(0.0), vec4<f32>(min(half.x, half.y)));
    let is_rect = quads[index].shape.x < 0.5;
    // Distances en pixels d'interface, couverture en pixels de la cible.
    let scale = globals.size.w;
    let d = shape_distance(index, in.at);
    let cover = clamp(0.5 - d * scale, 0.0, 1.0);
    let clipped = clip_cover(in.position.xy, quads[index].clip, quads[index].clip_radii);

    let params = quads[index].params;
    var shape = fill_color(index, in.at);
    if params.w > 1.5 || quads[index].extra.z > 4.5 {
        shape = dither(shape, in.position.xy);
    }
    if params.x > 0.0 {
        let inside = clamp(0.5 - (d + params.x) * scale, 0.0, 1.0);
        shape = mix(premultiply(quads[index].border_color), shape, inside);
    }
    shape = shape * cover;

    let shadow_color = quads[index].shadow_color;
    if shadow_color.a <= 0.0 {
        return shape * clipped;
    }
    let blur = max(params.y, 0.0);
    let spread = params.z;
    var ds = 0.0;
    if is_rect {
        let shadow_half = max(half + vec2<f32>(spread), vec2<f32>(0.0));
        let shadow_radii = max(radii + vec4<f32>(spread), vec4<f32>(0.0));
        ds = rounded_box(p - quads[index].extra.xy, shadow_half, shadow_radii);
    } else {
        ds = shape_distance(index, in.at - quads[index].extra.xy) - spread;
    }
    var amount = 0.0;
    if blur * scale < 0.5 {
        amount = clamp(0.5 - ds * scale, 0.0, 1.0);
    } else {
        // Le flou est le diamètre visible, comme `box-shadow` : sigma = flou / 2.
        let sigma = blur * 0.5;
        amount = 0.5 - 0.5 * erf(ds / (sigma * 1.41421356));
    }
    let shadow = premultiply(shadow_color) * amount;
    return (shape + shadow * (1.0 - shape.a)) * clipped;
}

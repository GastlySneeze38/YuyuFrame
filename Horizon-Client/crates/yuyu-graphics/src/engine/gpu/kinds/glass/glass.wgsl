// Le verre dépoli de yuyu-graphics : un rectangle arrondi qui montre l'image floutée derrière lui
// (le flou partagé de l'image, blur.wgsl), un peu saturée, sous un voile, avec le relief du verre
// du client Java (`GlassRim`, recopié réglage pour réglage) et un contour. Précédé de common.wgsl.
//
// Le relief, en trois effets, tous en pixels de la cible :
// - la réfraction : près du bord, le fond est lu décalé vers l'extérieur, de plus en plus fort en
//   approchant de la tranche, le rouge un peu plus, le bleu un peu moins (un léger liseré coloré) ;
// - le liseré de lumière : la tranche éclairée d'en haut à gauche (et en bas à droite), un gris
//   discret ailleurs, doublé d'un biseau doux ;
// - l'ombre du biseau : là où la tranche ne prend pas la lumière, elle s'assombrit un peu.
//
// Le flou est lu dans le même encodage que la cible (même format de vue) : il ressort tel quel.

struct Glass {
    rect: vec4<f32>,          // pixels d'interface
    radii: vec4<f32>,
    tint: vec4<f32>,
    border_color: vec4<f32>,
    params: vec4<f32>,        // épaisseur du contour, saturation, opacité du panneau, relief (0 à 1)
    clip: vec4<f32>,
    clip_radii: vec4<f32>,
}

@group(0) @binding(1) var<storage, read> panes: array<Glass>;
@group(0) @binding(2) var blurred: texture_2d<f32>;
@group(0) @binding(3) var linear: sampler;

struct VsOut {
    @builtin(position) position: vec4<f32>,
    @location(0) at: vec2<f32>,
    @location(1) @interpolate(flat) index: u32,
}

@vertex
fn vs_main(@builtin(vertex_index) vertex: u32, @builtin(instance_index) index: u32) -> VsOut {
    let rect = panes[index].rect;
    let grow = 1.0 / globals.size.w;
    let at = rect.xy - vec2<f32>(grow) + corner(vertex) * (rect.zw + vec2<f32>(2.0 * grow));
    let px = clamp_to_clip(at * globals.size.w, panes[index].clip);
    var out: VsOut;
    out.position = to_clip_space(px);
    out.at = px / globals.size.w;
    out.index = index;
    return out;
}

// Normale du bord le plus proche : radiale dans un coin arrondi, sinon celle du côté.
fn glass_normal(p: vec2<f32>, q: vec2<f32>) -> vec2<f32> {
    var n = vec2<f32>(0.0, 1.0);
    if q.x > 0.0 && q.y > 0.0 {
        n = normalize(q);
    } else if q.x > q.y {
        n = vec2<f32>(1.0, 0.0);
    }
    return n * vec2<f32>(select(1.0, -1.0, p.x < 0.0), select(1.0, -1.0, p.y < 0.0));
}

// La lumière vient d'en haut à gauche (y vers le bas ici) ; le bord opposé la renvoie aussi.
// L'orientation du bord, et la position le long du panneau : le clair part du coin et s'éteint un
// peu après le milieu d'un côté — un reflet, pas un trait.
fn glass_light(p: vec2<f32>, q: vec2<f32>, hs: vec2<f32>) -> f32 {
    let to_light = vec2<f32>(-0.7071, -0.7071);
    let facing = abs(dot(glass_normal(p, q), to_light));
    let along = abs(dot(p / max(hs, vec2<f32>(0.0001)), to_light)) * 0.7071;
    return facing * smoothstep(0.25, 0.85, along);
}

// Épaisseur du verre, de 0,25 à 1 : un panneau de moins de 28 pixels de demi-côté est plus mince.
fn glass_depth(half_min: f32) -> f32 {
    return clamp(half_min / 28.0, 0.25, 1.0);
}

// Décalage du fond vu à travers le bord, en pixels : nul au-delà de 16 pixels du bord, 24 sur la
// tranche (verre épais).
fn glass_bend(p: vec2<f32>, q: vec2<f32>, dist: f32, half_min: f32) -> vec2<f32> {
    let k = glass_depth(half_min);
    let t = clamp(1.0 - max(-dist, 0.0) / (16.0 * k), 0.0, 1.0);
    return glass_normal(p, q) * (t * t * 24.0 * k);
}

fn glass_rim(p: vec2<f32>, q: vec2<f32>, dist: f32, hs: vec2<f32>) -> f32 {
    let k = glass_depth(min(hs.x, hs.y));
    let lit = glass_light(p, q, hs);
    let inside = max(-dist, 0.0);
    let edge = 1.0 - smoothstep(0.75, 2.75, inside);
    let bevel = 1.0 - smoothstep(0.0, 10.0 * k, inside);
    return clamp(edge * mix(0.08, 0.36, lit) + bevel * bevel * lit * 0.08 * k, 0.0, 1.0);
}

fn glass_shadow(p: vec2<f32>, q: vec2<f32>, dist: f32, hs: vec2<f32>) -> f32 {
    let k = glass_depth(min(hs.x, hs.y));
    let inside = max(-dist, 0.0);
    let bevel = 1.0 - smoothstep(0.0, 10.0 * k, inside);
    let behind_edge = smoothstep(2.0, 3.75, inside);
    return bevel * bevel * behind_edge * (1.0 - glass_light(p, q, hs)) * 0.26 * k;
}

fn backdrop_at(px: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(blurred, linear, px / globals.size.xy, 0.0).rgb;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let pane = panes[in.index];
    let half = pane.rect.zw * 0.5;
    let radii = clamp(pane.radii, vec4<f32>(0.0), vec4<f32>(min(half.x, half.y)));
    let scale = globals.size.w;
    let p = in.at - (pane.rect.xy + half);
    let d = rounded_box(p, half, radii);
    let cover = clamp(0.5 - d * scale, 0.0, 1.0);

    // Le relief se calcule en pixels de la cible, comme dans le client Java.
    let relief = clamp(pane.params.w, 0.0, 1.0);
    let pp = p * scale;
    let hs = half * scale;
    var r = radii.x;
    if pp.x >= 0.0 {
        if pp.y >= 0.0 { r = radii.z; } else { r = radii.y; }
    } else if pp.y >= 0.0 {
        r = radii.w;
    }
    let q = abs(pp) - hs + vec2<f32>(r * scale);
    let dist = d * scale;
    let bend = glass_bend(pp, q, dist, min(hs.x, hs.y)) * relief;
    var behind = backdrop_at(in.position.xy + bend);
    if dot(bend, bend) > 0.01 {
        behind.r = backdrop_at(in.position.xy + bend * 1.30).r;
        behind.b = backdrop_at(in.position.xy + bend * 0.70).b;
    }
    let gray = dot(behind, vec3<f32>(0.2126, 0.7152, 0.0722));
    let saturated = clamp(mix(vec3<f32>(gray), behind, pane.params.y), vec3<f32>(0.0), vec3<f32>(1.0));
    let tint = premultiply(pane.tint);
    var rgb = saturated * (1.0 - tint.a) + tint.rgb;
    rgb = mix(rgb, vec3<f32>(0.0), glass_shadow(pp, q, dist, hs) * relief);
    rgb = mix(rgb, vec3<f32>(1.0), glass_rim(pp, q, dist, hs) * relief);
    var color = vec4<f32>(rgb, 1.0);

    let border = pane.params.x;
    if border > 0.0 {
        let inside = clamp(0.5 - (d + border) * scale, 0.0, 1.0);
        let edge = premultiply(pane.border_color);
        color = mix(edge + color * (1.0 - edge.a), color, inside);
    }
    // Tramé d'un demi-niveau, comme le verre du client Java.
    let noise = fract(52.9829189 * fract(dot(floor(in.position.xy), vec2<f32>(0.06711056, 0.00583715)))) - 0.5;
    color = vec4<f32>(clamp(color.rgb + vec3<f32>(noise / 255.0), vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
    return color * pane.params.z * cover * clip_cover(in.position.xy, pane.clip, pane.clip_radii);
}

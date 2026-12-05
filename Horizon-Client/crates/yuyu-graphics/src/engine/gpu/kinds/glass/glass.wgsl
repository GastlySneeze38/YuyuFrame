// Le verre dépoli de yuyu-graphics : un rectangle arrondi qui montre l'image du jeu floutée
// derrière lui (le flou partagé de l'image, blur.wgsl), un peu plus saturée, sous un voile, avec un
// contour et un reflet discret en haut. Précédé de common.wgsl.
//
// Le flou est lu dans le même encodage que la cible (même format de vue) : il ressort tel quel.

struct Glass {
    rect: vec4<f32>,          // pixels d'interface
    radii: vec4<f32>,
    tint: vec4<f32>,
    border_color: vec4<f32>,
    params: vec4<f32>,        // épaisseur du contour, saturation, opacité du panneau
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

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let pane = panes[in.index];
    let half = pane.rect.zw * 0.5;
    let radii = clamp(pane.radii, vec4<f32>(0.0), vec4<f32>(min(half.x, half.y)));
    let scale = globals.size.w;
    let p = in.at - (pane.rect.xy + half);
    let d = rounded_box(p, half, radii);
    let cover = clamp(0.5 - d * scale, 0.0, 1.0);

    let behind = textureSampleLevel(blurred, linear, in.position.xy / globals.size.xy, 0.0).rgb;
    let gray = dot(behind, vec3<f32>(0.2126, 0.7152, 0.0722));
    let saturated = clamp(mix(vec3<f32>(gray), behind, pane.params.y), vec3<f32>(0.0), vec3<f32>(1.0));
    let tint = premultiply(pane.tint);
    var color = vec4<f32>(saturated * (1.0 - tint.a) + tint.rgb, 1.0);

    // Un reflet léger sur le haut du panneau : ce qui le fait lire comme du verre, pas comme un
    // trou flou.
    let top = clamp(1.0 - (in.at.y - pane.rect.y) / max(min(pane.rect.z, pane.rect.w) * 0.6, 1.0), 0.0, 1.0);
    color = vec4<f32>(color.rgb + (vec3<f32>(1.0) - color.rgb) * 0.06 * top, 1.0);

    let border = pane.params.x;
    if border > 0.0 {
        let inside = clamp(0.5 - (d + border) * scale, 0.0, 1.0);
        let edge = premultiply(pane.border_color);
        color = mix(edge + color * (1.0 - edge.a), color, inside);
    }
    return color * pane.params.z * cover * clip_cover(in.position.xy, pane.clip, pane.clip_radii);
}

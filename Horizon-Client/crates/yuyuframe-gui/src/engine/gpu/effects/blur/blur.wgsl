// Le flou partagé du verre : dual Kawase (Marius Bjørge, « Bandwidth-efficient rendering »,
// SIGGRAPH 2015). Une copie de l'image du jeu est réduite de moitié plusieurs fois (`fs_down`),
// puis ramenée vers la moitié de sa taille (`fs_up`) : chaque niveau double la portée du flou, pour
// quelques lectures filtrées par pixel. Un triangle qui couvre toute la cible, pas de mélange.

struct Params {
    // demi-texel de la source (en coordonnées 0..1), décalage en demi-texels
    half_texel: vec2<f32>,
    offset: f32,
    _pad: f32,
}

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var source: texture_2d<f32>;
@group(0) @binding(2) var linear: sampler;

struct VsOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) vertex: u32) -> VsOut {
    let uv = vec2<f32>(f32((vertex << 1u) & 2u), f32(vertex & 2u));
    var out: VsOut;
    out.position = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    out.uv = uv;
    return out;
}

fn tap(uv: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(source, linear, uv, 0.0);
}

@fragment
fn fs_down(in: VsOut) -> @location(0) vec4<f32> {
    let o = params.half_texel * params.offset;
    var sum = tap(in.uv) * 4.0;
    sum += tap(in.uv - o);
    sum += tap(in.uv + o);
    sum += tap(in.uv + vec2<f32>(o.x, -o.y));
    sum += tap(in.uv - vec2<f32>(o.x, -o.y));
    return sum / 8.0;
}

// Pour un flou fort : la copie réduite au quart d'un coup (quatre lectures filtrées couvrent
// exactement les 4 × 4 pixels d'un texel du quart). Une passe et une écriture de moins ; la
// différence avec deux réductions de moitié disparaît sous les niveaux suivants.
@fragment
fn fs_down4(in: VsOut) -> @location(0) vec4<f32> {
    let o = params.half_texel * 2.0;
    var sum = tap(in.uv + vec2<f32>(-o.x, -o.y));
    sum += tap(in.uv + vec2<f32>(o.x, -o.y));
    sum += tap(in.uv + vec2<f32>(-o.x, o.y));
    sum += tap(in.uv + vec2<f32>(o.x, o.y));
    return sum / 4.0;
}

@fragment
fn fs_up(in: VsOut) -> @location(0) vec4<f32> {
    let o = params.half_texel * params.offset;
    var sum = tap(in.uv + vec2<f32>(-o.x * 2.0, 0.0));
    sum += tap(in.uv + vec2<f32>(-o.x, o.y)) * 2.0;
    sum += tap(in.uv + vec2<f32>(0.0, o.y * 2.0));
    sum += tap(in.uv + vec2<f32>(o.x, o.y)) * 2.0;
    sum += tap(in.uv + vec2<f32>(o.x * 2.0, 0.0));
    sum += tap(in.uv + vec2<f32>(o.x, -o.y)) * 2.0;
    sum += tap(in.uv + vec2<f32>(0.0, -o.y * 2.0));
    sum += tap(in.uv + vec2<f32>(-o.x, -o.y)) * 2.0;
    return sum / 12.0;
}

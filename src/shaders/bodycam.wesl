// Body-camera look: fisheye barrel distortion, chromatic aberration, vignette, film grain,
// slight desaturation and soft scanlines.
import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

@group(0) @binding(0) var screen_texture: texture_2d<f32>;
@group(0) @binding(1) var texture_sampler: sampler;

struct Settings {
    time: f32,
    strength: f32,
    grain: f32,
    aberration: f32,
}
@group(0) @binding(2) var<uniform> settings: Settings;

fn hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(12.9898, 78.233))) * 43758.5453);
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let c = uv * 2.0 - 1.0;
    let r2 = dot(c, c);
    let k = settings.strength;
    // barrel distortion, re-zoomed so the picture edges stay inside the frame
    let zoom = 1.0 + k * 1.7;
    let d = c * (1.0 + k * r2) / zoom;
    let suv = d * 0.5 + 0.5;
    let ab = settings.aberration * (0.4 + r2);
    let r = textureSample(screen_texture, texture_sampler, (d * (1.0 + ab)) * 0.5 + 0.5).r;
    let g = textureSample(screen_texture, texture_sampler, suv).g;
    let b = textureSample(screen_texture, texture_sampler, (d * (1.0 - ab)) * 0.5 + 0.5).b;
    var col = vec3<f32>(r, g, b);

    // slight desaturation + contrast, like a cheap sensor
    let l = dot(col, vec3<f32>(0.299, 0.587, 0.114));
    col = mix(vec3<f32>(l), col, 0.82);
    col = (col - 0.5) * 1.06 + 0.5;

    // vignette
    let vig = 1.0 - smoothstep(0.55, 1.9, r2 * 1.0);
    col = col * mix(0.55, 1.0, vig);

    // grain + scanlines
    let n = hash(uv * vec2<f32>(1920.0, 1080.0) + vec2<f32>(settings.time * 61.0, settings.time * 17.0));
    col = col + (n - 0.5) * settings.grain;
    col = col * (0.985 + 0.015 * sin(uv.y * 900.0));

    // outside the distorted frame: black
    let inside = step(abs(suv.x - 0.5), 0.5) * step(abs(suv.y - 0.5), 0.5);
    return vec4<f32>(col * inside, 1.0);
}

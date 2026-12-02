struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
}

@group(1) @binding(0)
var frame: texture_2d<f32>;

@group(1) @binding(1)
var frame_sampler: sampler;

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let centered = in.uv * 2.0 - vec2<f32>(1.0, 1.0);
    let radius_squared = dot(centered, centered);
    let curved = centered * (1.0 + radius_squared * 0.025);
    let uv = curved * 0.5 + vec2<f32>(0.5, 0.5);
    let dentro_de_pantalla =
        uv.x >= 0.0 && uv.x <= 1.0 && uv.y >= 0.0 && uv.y <= 1.0;

    let chromatic_offset = vec2<f32>(0.0008, 0.0);
    var color = textureSample(frame, frame_sampler, uv);
    color.r = textureSample(frame, frame_sampler, uv + chromatic_offset).r;
    color.b = textureSample(frame, frame_sampler, uv - chromatic_offset).b;

    let scanlines = 0.94 + 0.06 * sin(uv.y * 600.0 * 3.14159265);
    let vignette = 1.0 - 0.24 * smoothstep(0.3, 1.6, radius_squared);
    let crt_rgb = color.rgb * scanlines * vignette;

    let color_final = vec4<f32>(crt_rgb * in.color.rgb, color.a * in.color.a);
    return select(vec4<f32>(0.0, 0.0, 0.0, 1.0), color_final, dentro_de_pantalla);
}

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
    // Dividir entre 1.06 pega el centro de cada borde a la ventana: solo se
    // redondean las esquinas.
    let curved = centered * (1.0 + radius_squared * 0.06) / 1.06;
    let uv = curved * 0.5 + vec2<f32>(0.5, 0.5);
    let dentro_de_pantalla =
        uv.x >= 0.0 && uv.x <= 1.0 && uv.y >= 0.0 && uv.y <= 1.0;

    let resolucion_retro = vec2<f32>(320.0, 240.0);
    let pixel = floor(uv * resolucion_retro);
    let uv_pixel = (pixel + vec2<f32>(0.5, 0.5)) / resolucion_retro;

    let chromatic_offset = vec2<f32>(0.0012, 0.0);
    var color = textureSample(frame, frame_sampler, uv_pixel);
    color.r = textureSample(frame, frame_sampler, uv_pixel + chromatic_offset).r;
    color.b = textureSample(frame, frame_sampler, uv_pixel - chromatic_offset).b;

    let cuantizado = floor(clamp(color.rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * 31.0 + 0.5) / 31.0;
    let scanlines = 0.91 + 0.09 * cos(pixel.y * 3.14159265);
    let vignette = 1.0 - 0.28 * smoothstep(0.3, 1.6, radius_squared);
    var mascara_rgb = vec3<f32>(0.94, 0.94, 0.94);
    let franja = u32(pixel.x) % 3u;
    if franja == 0u {
        mascara_rgb.r = 1.0;
    } else if franja == 1u {
        mascara_rgb.g = 1.0;
    } else {
        mascara_rgb.b = 1.0;
    }
    let crt_rgb = cuantizado * scanlines * vignette * mascara_rgb;

    let color_final = vec4<f32>(crt_rgb * in.color.rgb, color.a * in.color.a);
    return select(vec4<f32>(0.0, 0.0, 0.0, 1.0), color_final, dentro_de_pantalla);
}

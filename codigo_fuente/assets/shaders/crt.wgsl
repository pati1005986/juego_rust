struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
}

@group(1) @binding(0)
var frame: texture_2d<f32>;

@group(1) @binding(1)
var frame_sampler: sampler;

struct ConfigCrt {
    retro_ancho: f32,
    retro_alto: f32,
    cuantizacion: f32,
    fuerza_scanlines: f32,
    aberracion: f32,
    vignette: f32,
    curva: f32,
    mascara: f32,
}

@group(3) @binding(0)
var<uniform> config: ConfigCrt;

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let centered = in.uv * 2.0 - vec2<f32>(1.0, 1.0);
    let radius_squared = dot(centered, centered);
    // Dividir entre 1.06 pega el centro de cada borde a la ventana: solo se
    // redondean las esquinas.
    let curved = centered * (1.0 + radius_squared * config.curva) / (1.0 + config.curva);
    let uv = curved * 0.5 + vec2<f32>(0.5, 0.5);
    let dentro_de_pantalla =
        uv.x >= 0.0 && uv.x <= 1.0 && uv.y >= 0.0 && uv.y <= 1.0;

    let resolucion_retro = vec2<f32>(config.retro_ancho, config.retro_alto);
    let pixel = floor(uv * resolucion_retro);
    let uv_pixel = (pixel + vec2<f32>(0.5, 0.5)) / resolucion_retro;

    let chromatic_offset = vec2<f32>(config.aberracion, 0.0);
    var color = textureSample(frame, frame_sampler, uv_pixel);
    color.r = textureSample(frame, frame_sampler, uv_pixel + chromatic_offset).r;
    color.b = textureSample(frame, frame_sampler, uv_pixel - chromatic_offset).b;

    let cuantizado = floor(clamp(color.rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * config.cuantizacion + 0.5) / config.cuantizacion;
    let scanlines = 1.0 - config.fuerza_scanlines + config.fuerza_scanlines * cos(pixel.y * 3.14159265);
    let vignette = 1.0 - config.vignette * smoothstep(0.3, 1.6, radius_squared);
    var mascara_rgb = vec3<f32>(config.mascara, config.mascara, config.mascara);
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

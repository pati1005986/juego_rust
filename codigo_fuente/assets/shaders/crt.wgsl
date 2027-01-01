struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
}

@group(1) @binding(0)
var frame: texture_2d<f32>;

@group(1) @binding(1)
var frame_sampler: sampler;

// Efectos psicodélicos, en píxeles lógicos; a cero no cambian nada.
struct ConfigEfectos {
    // ancho, alto, tiempo, ondulación
    ola: vec4<f32>,
    // límite, tono, aberración radial, aberración del choque
    color: vec4<f32>,
    // centro x, centro y, radio, fuerza
    choque: vec4<f32>,
}

struct ConfigCrt {
    retro_ancho: f32,
    retro_alto: f32,
    cuantizacion: f32,
    fuerza_scanlines: f32,
    aberracion: f32,
    vignette: f32,
    curva: f32,
    mascara: f32,
    efectos: ConfigEfectos,
}

@group(3) @binding(0)
var<uniform> config: ConfigCrt;

const ANCHO_ANILLO: f32 = 38.0;

// Giro de tono alrededor del eje gris: conserva los grises.
fn girar_tono(color: vec3<f32>, angulo: f32) -> vec3<f32> {
    let eje = vec3<f32>(0.57735027, 0.57735027, 0.57735027);
    let c = cos(angulo);
    return color * c + cross(eje, color) * sin(angulo) + eje * dot(eje, color) * (1.0 - c);
}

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

    // Se deforma la posición ya pegada a la rejilla: los píxeles gordos no se
    // tuercen, solo cambia lo que muestran.
    let tamano = config.efectos.ola.xy;
    let punto = uv_pixel * tamano;
    let t = config.efectos.ola.z;
    let ola = vec2<f32>(
        sin(punto.y * 0.021 + t * 1.7) * 0.6 + sin(punto.y * 0.047 - t * 1.1) * 0.4,
        sin(punto.x * 0.017 + t * 1.3) * 0.6 + sin(punto.x * 0.039 - t * 0.9) * 0.4,
    );
    let desde_choque = punto - config.efectos.choque.xy;
    let distancia = length(desde_choque);
    let direccion = desde_choque / max(distancia, 0.001);
    let perfil = (distancia - config.efectos.choque.z) / ANCHO_ANILLO;
    let anillo = exp(-perfil * perfil);
    var desplazamiento = ola * config.efectos.ola.w - direccion * anillo * config.efectos.choque.w;
    desplazamiento *= min(1.0, config.efectos.color.x / max(length(desplazamiento), 0.001));
    let uv_final = uv_pixel + desplazamiento / tamano;

    // La separación de color crece del centro a los bordes.
    let separacion = (uv_pixel * 2.0 - vec2<f32>(1.0, 1.0)) * config.efectos.color.z
        + direccion * anillo * config.efectos.color.w;
    let chromatic_offset = vec2<f32>(config.aberracion, 0.0) + separacion / tamano;
    var color = textureSample(frame, frame_sampler, uv_final);
    color.r = textureSample(frame, frame_sampler, uv_final + chromatic_offset).r;
    color.b = textureSample(frame, frame_sampler, uv_final - chromatic_offset).b;
    if config.efectos.color.y != 0.0 {
        color = vec4<f32>(girar_tono(color.rgb, config.efectos.color.y), color.a);
    }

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

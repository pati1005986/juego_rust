//! Fondo psicodélico: traslación de `fondo.py` (pygame) a ggez.
//!
//! Todo se acumula en un único `MeshBuilder` y no hay estado entre fotogramas:
//! lo que en Python eran superficies cacheadas y listas de caras mutables,
//! aquí se calcula a partir del tiempo y de un hash por índice (`ruido`).

use crate::game::{ALTO, ANCHO};
use crate::physics::{color_hsv, con_alfa, desaturar};
use ggez::glam::Vec2;
use ggez::graphics::{Color, DrawMode, MeshBuilder, Rect};
use ggez::GameResult;
use std::f32::consts::{PI, TAU};

// ---------------------------------------------------------------------------
// Constantes (mismos nombres/valores que en fondo.py)
// ---------------------------------------------------------------------------

const TOL: f32 = 0.5;
const FPS_PIXEL: f32 = 12.0;
const CUADRICULA_PIXEL: f32 = 4.0;
const PALETA_PIXEL: [[u8; 3]; 16] = [
    [8, 5, 18], [18, 11, 36], [42, 20, 67], [72, 26, 92],
    [112, 31, 126], [164, 43, 146], [216, 65, 161], [248, 132, 183],
    [31, 48, 104], [38, 91, 154], [47, 145, 190], [78, 205, 204],
    [246, 184, 87], [255, 221, 145], [238, 230, 210], [255, 250, 232],
];

const NIVEL_AZUL: u32 = 30;
const NIVELES_TENSION_AZUL: f32 = 20.0;
const AZUL_FONDO: [f32; 3] = [20.0, 114.0, 222.0];

const NIVEL_FONDO_INFINITO: u32 = 5;
const HUE_FONDO_INFINITO: f32 = 0.83;
const VELOCIDAD_FONDO_INFINITO: f32 = 2.4;
const ESTELAS_INFINITO: usize = 16;

const ANILLOS_P_MIN: f32 = 0.15;
const ECO_P_MIN: f32 = 0.25;

const VUELTAS_REMOLINO: f32 = 2.8;
const HILOS_REMOLINO: usize = 4;

const TAMANOS_CARA: [f32; 3] = [24.0, 36.0, 52.0];
const ALFA_CARA: [f32; 3] = [150.0, 205.0, 245.0];
const ESCALA_ESTILO: [f32; 3] = [1.0, 1.1, 1.2];
const ANGULOS_CARA: [f32; 5] = [-12.0, -6.0, 0.0, 6.0, 12.0];
const NUM_HUES_CARA: usize = 6;
const CARAS_MIN: f32 = 6.0;
const CARAS_MAX: f32 = 68.0;
const GOTAS_MAX: usize = 170;

// Espiral de caras (estilo Uzumaki).
const NIVEL_ESPIRAL: u32 = 20;
const BRAZOS_ESPIRAL: usize = 13;
/// Ángulo entre dos caras seguidas de un mismo brazo (radianes).
const PASO_ANGULAR_ESPIRAL: f32 = 0.27;
/// Cuánto encoge la distancia entre una cara y la siguiente (escala logarítmica).
const PASO_RADIAL_ESPIRAL: f32 = 0.4;
/// Tamaño de cada cara respecto a su distancia al centro (más = más apretadas).
const TAMANO_ESPIRAL: f32 = 0.2;
/// Caras por segundo que cada brazo traga hacia el centro.
const VELOCIDAD_ESPIRAL: f32 = 0.45;
/// Cuánto se retuerce y se estira cada cara al ser jalada.
const TORSION_ESPIRAL: f32 = 0.8;
const ESTIRON_ESPIRAL: f32 = 1.12;
/// Radio (px) en el que las caras desaparecen dentro del vacío central.
const RADIO_VACIO_ESPIRAL: f32 = 45.0;

#[derive(Debug, Clone, Copy)]
pub struct ParticulaAbstracta {
    pub posicion: Vec2,
    pub velocidad: Vec2,
    pub radio: f32,
    pub hue: f32,
    pub fase: f32,
}

// ---------------------------------------------------------------------------
// Punto de entrada
// ---------------------------------------------------------------------------

/// Número de cuadro de la animación: el fondo no cambia dentro de uno.
pub fn cuadro(tiempo: f32) -> i64 {
    (tiempo * FPS_PIXEL).floor() as i64
}

/// Un instante dentro del cuadro (su centro, a salvo de redondeos).
pub fn tiempo_de_cuadro(cuadro: i64) -> f32 {
    (cuadro as f32 + 0.5) / FPS_PIXEL
}

pub fn dibujar(
    malla: &mut MeshBuilder,
    tiempo: f32,
    hue: f32,
    gris: f32,
    nivel: u32,
    infinito: bool,
    bandas: usize,
    cantidad_particulas: usize,
    particulas: &[ParticulaAbstracta],
) -> GameResult {
    let tiempo = cuadro(tiempo) as f32 / FPS_PIXEL;
    if infinito {
        dibujar_psicodelico(
            malla,
            tiempo * VELOCIDAD_FONDO_INFINITO,
            HUE_FONDO_INFINITO,
            gris,
            NIVEL_FONDO_INFINITO,
            bandas,
            cantidad_particulas,
            particulas,
        )?;
        dibujar_estelas_infinito(malla, tiempo, gris)?;
    } else if nivel >= NIVEL_AZUL {
        dibujar_azul(malla, tiempo, gris, nivel)?;
    } else {
        dibujar_psicodelico(
            malla,
            tiempo,
            hue,
            gris,
            nivel,
            bandas,
            cantidad_particulas,
            particulas,
        )?;
    }
    if !infinito && nivel >= NIVEL_ESPIRAL {
        dibujar_espiral_llanto(malla, tiempo, nivel, gris)?;
    }
    Ok(())
}

fn dibujar_psicodelico(
    malla: &mut MeshBuilder,
    tiempo: f32,
    hue: f32,
    gris: f32,
    nivel: u32,
    bandas: usize,
    cantidad_particulas: usize,
    particulas: &[ParticulaAbstracta],
) -> GameResult {
    // Progreso de la transformación (0 en el nivel 1, 1 en el nivel 10).
    let p = (nivel.saturating_sub(1) as f32 / 9.0).clamp(0.0, 1.0);
    // El vaivén de color se intensifica con el nivel y el matiz deriva más rápido.
    let hue_base =
        (hue + (tiempo * 0.35).sin() * (0.05 + 0.07 * p) + p * tiempo * 0.02).rem_euclid(1.0);

    // Etapa A: cielo y parallax.
    dibujar_cielo(malla, hue_base, gris, bandas)?;
    dibujar_parallax(malla, tiempo, hue_base, gris)?;

    // Etapa B: capa abstracta.
    dibujar_caleidoscopio(malla, tiempo, hue_base, p, gris)?;
    dibujar_halftone(malla, tiempo, hue_base, gris)?;
    dibujar_anillos(malla, tiempo, hue_base, p, gris)?;
    dibujar_bloques(malla, tiempo, hue_base, p, gris)?;

    // Etapa C: remolinos, lluvia de caras, partículas y viñeta.
    dibujar_remolinos(malla, tiempo, hue_base, gris)?;
    dibujar_lluvia(malla, tiempo, hue_base, nivel, p, gris, bandas)?;

    for particula in particulas.iter().take(cantidad_particulas) {
        dibujar_particula(malla, particula, tiempo, gris)?;
    }

    if p > 0.0 {
        vineta_radial(
            malla,
            Color::from_rgb(24, 0, 48),
            a255(170.0) * p,
            0.35,
            1.6,
        )?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Utilidades de color y geometría
// ---------------------------------------------------------------------------

fn ancho() -> f32 {
    ANCHO as f32
}

fn alto() -> f32 {
    ALTO as f32
}

fn a255(valor: f32) -> f32 {
    valor / 255.0
}

fn hsv(h: f32, s: f32, v: f32, gris: f32) -> Color {
    cuantizar_pixel(desaturar(color_hsv(h.rem_euclid(1.0), s, v), gris))
}

/// Tinta de cómic (18, 14, 28), el color de los contornos oscuros.
fn tinta(gris: f32) -> Color {
    cuantizar_pixel(desaturar(Color::from_rgb(18, 14, 28), gris))
}

fn mezclar(a: Color, b: Color, t: f32) -> Color {
    cuantizar_pixel(Color::new(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
        1.0,
    ))
}

fn cuantizar_pixel(color: Color) -> Color {
    let mut mejor = 0;
    let mut distancia_mejor = f32::MAX;
    for (i, rgb) in PALETA_PIXEL.iter().enumerate() {
        let dr = color.r * 255.0 - rgb[0] as f32;
        let dg = color.g * 255.0 - rgb[1] as f32;
        let db = color.b * 255.0 - rgb[2] as f32;
        let distancia = dr * dr + dg * dg + db * db;
        if distancia < distancia_mejor {
            distancia_mejor = distancia;
            mejor = i;
        }
    }
    let rgb = PALETA_PIXEL[mejor];
    Color::new(
        rgb[0] as f32 / 255.0,
        rgb[1] as f32 / 255.0,
        rgb[2] as f32 / 255.0,
        color.a,
    )
}

/// Franjas horizontales que forman un degradado vertical (como `pygame.draw.rect`
/// por franja en Python).
fn franjas(malla: &mut MeshBuilder, cantidad: usize, color: impl Fn(f32) -> Color) -> GameResult {
    let alto_franja = (alto() / cantidad as f32).ceil() + 1.0;
    for i in 0..cantidad {
        let t = i as f32 / (cantidad - 1) as f32;
        malla.rectangle(
            DrawMode::fill(),
            Rect::new(0.0, (t * alto()).floor(), ancho(), alto_franja),
            color(t),
        )?;
    }
    Ok(())
}

/// Viñeta radial: anillos elípticos cuya opacidad crece hacia los bordes
/// (equivale a escalar la imagen 48x27 con `smoothscale` en Python).
fn vineta_radial(
    malla: &mut MeshBuilder,
    color: Color,
    escala: f32,
    d0: f32,
    exponente: f32,
) -> GameResult {
    const ANILLOS: usize = 14;
    const SEGMENTOS: usize = 40;
    let centro = Vec2::new(ancho() * 0.5, alto() * 0.5);
    let d_max = 1.01;
    let paso = (d_max - d0) / ANILLOS as f32;
    let punto = |d: f32, k: usize| {
        let a = k as f32 * TAU / SEGMENTOS as f32;
        centro + Vec2::new(a.cos() * ancho() * 0.705 * d, a.sin() * alto() * 0.705 * d)
    };
    for anillo in 0..ANILLOS {
        let d_in = d0 + anillo as f32 * paso;
        let d_out = d_in + paso;
        let medio = (d_in + d_out) * 0.5;
        let alfa = (((medio - d0) / (1.0 - d0)).clamp(0.0, 1.0).powf(exponente) * escala).min(1.0);
        if alfa < 0.004 {
            continue;
        }
        let color = con_alfa(color, alfa);
        for k in 0..SEGMENTOS {
            let cuadro = [
                punto(d_in, k),
                punto(d_out, k),
                punto(d_out, k + 1),
                punto(d_in, k + 1),
            ];
            malla.polygon(DrawMode::fill(), &cuadro, color)?;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Trazo orgánico: contornos ondulados que imitan una pincelada caricaturesca
// ---------------------------------------------------------------------------

fn punto_organico(
    centro: Vec2,
    radio: f32,
    angulo: f32,
    tiempo: f32,
    fase: f32,
    amplitud: f32,
    asimetria: f32,
) -> Vec2 {
    let ondulacion = (angulo * 3.0 + fase).sin() * amplitud
        + (angulo * 7.0 - fase * 1.7 + tiempo * 1.3).sin() * amplitud * 0.45
        + (angulo * 1.5 + tiempo * 0.6 + fase).sin() * amplitud * 0.55
        + (angulo * 2.0 + fase * 0.6).sin() * asimetria;
    let r = radio * (1.0 + ondulacion).max(0.22);
    let punto = centro + Vec2::new(angulo.cos(), angulo.sin()) * r;
    Vec2::new(
        (punto.x / CUADRICULA_PIXEL).round() * CUADRICULA_PIXEL,
        (punto.y / CUADRICULA_PIXEL).round() * CUADRICULA_PIXEL,
    )
}

fn contorno_organico(
    centro: Vec2,
    radio: f32,
    tiempo: f32,
    fase: f32,
    cantidad: usize,
    amplitud: f32,
    asimetria: f32,
) -> Vec<Vec2> {
    (0..cantidad)
        .map(|i| {
            punto_organico(
                centro,
                radio,
                i as f32 * TAU / cantidad as f32,
                tiempo,
                fase,
                amplitud,
                asimetria,
            )
        })
        .collect()
}

/// Mancha con contorno ondulado: la unidad básica de "pincelada" del fondo.
fn mancha_organica(
    malla: &mut MeshBuilder,
    centro: Vec2,
    radio: f32,
    color: Color,
    alfa: f32,
    tiempo: f32,
    fase: f32,
    puntos: usize,
    asimetria: f32,
) -> GameResult {
    let pts = contorno_organico(centro, radio, tiempo, fase, puntos, 0.42, asimetria);
    malla.polygon(DrawMode::fill(), &pts, con_alfa(color, alfa))?;
    Ok(())
}

/// Línea de contorno tipo tinta, exagerando el borde de la mancha.
fn trazo_contorno(
    malla: &mut MeshBuilder,
    centro: Vec2,
    radio: f32,
    color: Color,
    alfa: f32,
    tiempo: f32,
    fase: f32,
    grosor: f32,
) -> GameResult {
    let pts = contorno_organico(centro, radio * 1.05, tiempo, fase, 20, 0.5, 0.15);
    malla.polygon(DrawMode::stroke(grosor), &pts, con_alfa(color, alfa))?;
    Ok(())
}

/// Contorno oscuro tipo "tinta de cómic".
fn trazo_tinta(
    malla: &mut MeshBuilder,
    centro: Vec2,
    radio: f32,
    alfa: f32,
    tiempo: f32,
    fase: f32,
    grosor: f32,
    gris: f32,
) -> GameResult {
    let pts = contorno_organico(centro, radio * 1.08, tiempo, fase, 34, 0.48, 0.14);
    malla.polygon(DrawMode::stroke(grosor), &pts, con_alfa(tinta(gris), alfa))?;
    Ok(())
}

fn elipse_rotada(centro: Vec2, rx: f32, ry: f32, grados: f32) -> Vec<Vec2> {
    let (s, c) = grados.to_radians().sin_cos();
    (0..24)
        .map(|i| {
            let a = i as f32 * TAU / 24.0;
            let x = a.cos() * rx;
            let y = a.sin() * ry;
            centro + Vec2::new(x * c + y * s, -x * s + y * c)
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Etapa A: cielo y parallax
// ---------------------------------------------------------------------------

fn dibujar_cielo(malla: &mut MeshBuilder, hue_base: f32, gris: f32, bandas: usize) -> GameResult {
    let arriba = hsv(hue_base - 0.04, 0.4, 0.97, gris);
    let abajo = hsv(hue_base + 0.05, 0.3, 0.8, gris);
    franjas(malla, bandas.clamp(2, 48), |t| mezclar(arriba, abajo, t))
}

fn dibujar_parallax(malla: &mut MeshBuilder, tiempo: f32, hue_base: f32, gris: f32) -> GameResult {
    // (velocidad, radio_base, saturación, valor)
    const CAPAS: [(f32, f32, f32, f32); 3] = [
        (0.025, 0.12, 0.20, 0.10),
        (0.055, 0.22, 0.30, 0.14),
        (0.10, 0.34, 0.42, 0.18),
    ];
    let ancho = ancho();
    let alto = alto();
    for (indice, &(velocidad, radio_base, saturacion, valor)) in CAPAS.iter().enumerate() {
        let i = indice as f32;
        let tono = hue_base + i * 0.19 + 0.5;
        let color = hsv(tono, saturacion, valor, gris);
        let acento = hsv(tono + 0.12, saturacion, (valor + 0.12).min(1.0), gris);
        // En Python toda la capa lleva set_alpha(62 + indice * 17).
        let alfa = a255(62.0 + i * 17.0);
        for forma in 0..4 {
            let f = forma as f32;
            let radio = (ancho * radio_base * (0.72 + (forma % 3) as f32 * 0.22)).floor();
            let paso = ancho + radio * 2.0;
            let x = (f * ancho / 2.0 - tiempo * ancho * velocidad).rem_euclid(paso) - radio;
            let y = alto * (0.18 + (f * 0.29 + i * 0.17).rem_euclid(0.68));
            for centro_x in [x - paso, x, x + paso] {
                if centro_x + radio * 1.7 < 0.0 || centro_x - radio * 1.7 > ancho {
                    continue;
                }
                let centro = Vec2::new(centro_x, y);
                let pts = contorno_organico(
                    centro,
                    radio,
                    tiempo * (0.25 + velocidad),
                    i * 2.4 + f,
                    18,
                    0.26,
                    0.12,
                );
                malla.polygon(DrawMode::fill(), &pts, con_alfa(color, alfa))?;

                let alto_el = (radio / 4.0).floor().max(6.0);
                malla.ellipse(
                    DrawMode::fill(),
                    Vec2::new(centro_x + radio / 6.0, y - radio / 2.0 + alto_el / 2.0),
                    radio / 2.0,
                    alto_el / 2.0,
                    TOL,
                    con_alfa(acento, alfa * a255(180.0)),
                )?;
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Etapa B: caleidoscopio, halftone, anillos y bloques
// ---------------------------------------------------------------------------

fn dibujar_caleidoscopio(
    malla: &mut MeshBuilder,
    tiempo: f32,
    hue_base: f32,
    p: f32,
    gris: f32,
) -> GameResult {
    // El caleidoscopio gana brazos con el nivel: 6, 8, 10, 12.
    let brazos = 6 + 2 * ((p * 3.99) as usize);
    let centro = Vec2::new(ancho() * 0.5, alto() * 0.5);
    let radio = ANCHO.max(ALTO) as f32 * 0.65;
    let rotacion = tiempo * 0.12;
    let sector = TAU / brazos as f32;

    for brazo in 0..brazos {
        let b = brazo as f32;
        let ang_ini = rotacion + b * sector;
        let ang_fin = ang_ini + sector * 0.72;
        let hue = hue_base + b / brazos as f32 * 0.6 + tiempo * 0.03;
        let color = hsv(hue, 0.7, 0.9, gris);
        let pulso = radio * (0.75 + (tiempo * 1.5 + b).sin() * 0.2);

        let mut pts = Vec::with_capacity(12);
        pts.push(centro);
        for k in 0..=10 {
            let a = ang_ini + (ang_fin - ang_ini) * (k as f32 / 10.0);
            pts.push(centro + Vec2::new(a.cos(), a.sin()) * pulso);
        }
        malla.polygon(DrawMode::fill(), &pts, con_alfa(color, a255(26.0)))?;
        // Filo de cada cuña ligeramente marcado, como viñetas recortadas.
        malla.polygon(
            DrawMode::stroke(2.0),
            &pts,
            con_alfa(hsv(hue, 0.9, 0.6, gris), a255(22.0)),
        )?;
    }
    Ok(())
}

fn dibujar_halftone(malla: &mut MeshBuilder, tiempo: f32, hue_base: f32, gris: f32) -> GameResult {
    const PASO: i32 = 52;
    const CUBETAS: usize = 12;
    // Un color por "cubeta" horizontal, como en Python.
    let colores: Vec<Color> = (0..CUBETAS)
        .map(|b| {
            con_alfa(
                hsv(
                    hue_base + (b as f32 + 0.5) / CUBETAS as f32 * 0.15 + tiempo * 0.02,
                    0.4,
                    0.4,
                    gris,
                ),
                a255(26.0),
            )
        })
        .collect();

    for (fila, y) in (-PASO..ALTO as i32 + PASO)
        .step_by(PASO as usize)
        .enumerate()
    {
        // Las filas impares se desplazan medio paso (patrón de tresbolillo).
        let desfase = if fila % 2 == 1 { PASO / 2 } else { 0 };
        for x in (-PASO..ANCHO as i32 + PASO).step_by(PASO as usize) {
            let cx = (x + desfase) as f32;
            let cy = y as f32;
            let onda = (cx * 0.01 + tiempo * 0.4).sin() + (cy * 0.013 - tiempo * 0.3).cos();
            let radio = (3.2 + onda * 1.6).max(1.5).floor();
            let cubeta = ((cx / ancho() * CUBETAS as f32) as i32).clamp(0, CUBETAS as i32 - 1);
            malla.circle(
                DrawMode::fill(),
                Vec2::new(cx, cy),
                radio,
                TOL,
                colores[cubeta as usize],
            )?;
        }
    }
    Ok(())
}

/// Anillos concéntricos que nacen en el centro y se expanden (túnel hipnótico).
fn dibujar_anillos(
    malla: &mut MeshBuilder,
    tiempo: f32,
    hue_base: f32,
    p: f32,
    gris: f32,
) -> GameResult {
    let intensidad = (p - ANILLOS_P_MIN) / (1.0 - ANILLOS_P_MIN);
    if intensidad <= 0.0 {
        return Ok(());
    }
    let n = 8 + (4.0 * intensidad) as usize;
    let centro = Vec2::new((ANCHO / 2) as f32, (ALTO / 2) as f32);
    let radio_max = ancho().hypot(alto()) * 0.5;
    for i in 0..n {
        let u = (tiempo * 0.30 + i as f32 / n as f32).rem_euclid(1.0);
        let alfa = a255(90.0) * intensidad * (u * PI).sin();
        if alfa < a255(4.0) {
            continue;
        }
        let radio = (radio_max * u.powf(1.5)).floor();
        if radio < 4.0 {
            continue;
        }
        let color = hsv(hue_base + u * 0.45 + tiempo * 0.05, 0.85, 1.0, gris);
        malla.circle(
            DrawMode::stroke(2.0 + (4.0 * u).floor()),
            centro,
            radio,
            TOL,
            con_alfa(color, alfa),
        )?;
    }
    Ok(())
}

/// Las 6 manchas grandes con contorno de tinta, arco de acento y goteo.
fn dibujar_bloques(
    malla: &mut MeshBuilder,
    tiempo: f32,
    hue_base: f32,
    p: f32,
    gris: f32,
) -> GameResult {
    let visible = 1.0 - 0.3 * p; // las manchas se atenúan para dar paso a las caras
    for i in 0..6 {
        let f = i as f32;
        let hue = hue_base + f / 6.0 + tiempo * 0.025;
        let color = hsv(hue, 0.75, 0.85, gris);
        let color_pop = hsv(hue + 0.5, 0.85, 0.95, gris);
        let radio_base = 150.0 + f * 42.0;
        // Respiración: cada forma late a su propio ritmo (nunca sincronizadas).
        let radio = radio_base * (1.0 + 0.05 * p * (tiempo * (0.4 + f * 0.09) + f * 1.9).sin());
        let centro = Vec2::new(
            ancho() * (0.18 + (i % 3) as f32 * 0.24),
            alto() * (0.22 + (i % 2) as f32 * 0.28),
        );
        let fase = f * 1.7;

        mancha_organica(
            malla,
            centro,
            radio,
            color,
            a255(58.0 * visible),
            tiempo,
            fase,
            24,
            0.18,
        )?;
        trazo_contorno(
            malla,
            centro,
            radio,
            color_pop,
            a255(80.0 * visible),
            tiempo,
            fase,
            3.0,
        )?;
        trazo_tinta(
            malla,
            centro,
            radio,
            a255(110.0 * visible),
            tiempo,
            fase,
            5.0,
            gris,
        )?;

        // Arco de acento (pygame.draw.arc: ángulos antihorarios, eje y invertido).
        let a0 = (20.0 + f * 18.0 + tiempo * 14.0).to_radians();
        let a1 = (190.0 + f * 18.0 + tiempo * 14.0).to_radians();
        let radio_arco = radio + 9.0 - 6.0;
        let arco: Vec<Vec2> = (0..=24)
            .map(|k| {
                let a = a0 + (a1 - a0) * (k as f32 / 24.0);
                centro + Vec2::new(a.cos(), -a.sin()) * radio_arco
            })
            .collect();
        malla.line(&arco, 12.0, con_alfa(color_pop, a255(130.0 * visible)))?;

        if i % 2 == 0 {
            dibujar_goteo(
                malla,
                centro.x + radio * 0.3,
                centro.y + radio * 0.6,
                90.0 + f * 10.0,
                hue + 0.5,
                tiempo,
                f * 2.1,
                gris,
            )?;
        }
    }
    Ok(())
}

/// Chorro de pintura cayendo, con ancho decreciente y gota final.
fn dibujar_goteo(
    malla: &mut MeshBuilder,
    x: f32,
    y: f32,
    longitud: f32,
    hue: f32,
    tiempo: f32,
    fase: f32,
    gris: f32,
) -> GameResult {
    let grosor = 6.0_f32;
    let avance = (tiempo * 0.5 + fase).sin() * 0.5 + 0.5;
    let largo_actual = longitud * (0.3 + avance * 0.7);
    let color = hsv(hue, 0.75, 0.9, gris);

    const SEGMENTOS: usize = 18;
    for i in 0..SEGMENTOS {
        let t = i as f32 / SEGMENTOS as f32;
        if t * longitud > largo_actual {
            break;
        }
        let alfa = 150.0 * (1.0 - t * 0.6);
        let ancho_seg = (grosor * (1.0 - t * 0.7)).floor().max(1.0);
        let py = y + (t * longitud).floor();
        malla.line(
            &[Vec2::new(x, py), Vec2::new(x, py + 6.0)],
            ancho_seg,
            con_alfa(color, a255(alfa)),
        )?;
    }
    malla.circle(
        DrawMode::fill(),
        Vec2::new(x, y + largo_actual.min(longitud)),
        (grosor - 1.0).max(3.0),
        TOL,
        con_alfa(color, a255(190.0)),
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Etapa C: remolinos
// ---------------------------------------------------------------------------

fn dibujar_remolinos(malla: &mut MeshBuilder, tiempo: f32, hue_base: f32, gris: f32) -> GameResult {
    for i in 0..3 {
        let f = i as f32;
        let hue = hue_base + 0.18 + f * 0.16 + tiempo * 0.035;
        let radio = 160.0 + f * 40.0;
        // En Python (x, y) es la esquina de la capa de lado 2*radio.
        let esquina = Vec2::new(
            (ANCHO / 3) as f32 * (f + 1.0) - 80.0,
            (ALTO / 2) as f32 - 100.0,
        );
        dibujar_remolino(
            malla,
            esquina + Vec2::splat(radio),
            radio,
            hue,
            tiempo,
            i,
            gris,
        )?;
    }
    Ok(())
}

/// Espiral con grosor pulsante y goteo final, como una pincelada de acrílico.
fn dibujar_remolino(
    malla: &mut MeshBuilder,
    centro: Vec2,
    radio: f32,
    hue: f32,
    tiempo: f32,
    indice: usize,
    gris: f32,
) -> GameResult {
    let pasos = ((radio * 0.45) as usize).clamp(30, 70);
    let ts: Vec<f32> = (0..=pasos).map(|k| k as f32 / pasos as f32).collect();

    for hilo in 0..HILOS_REMOLINO {
        let h = hilo as f32;
        let fase_hilo = h * (TAU / HILOS_REMOLINO as f32);
        let puntos: Vec<Vec2> = ts
            .iter()
            .map(|&t| {
                let onda_brazo = (t * TAU * 2.0 + tiempo).sin() * 0.25;
                let distancia =
                    8.0 + t * (radio - 16.0) + (t * 14.0 + tiempo * 2.0).sin() * (radio * 0.03);
                let giro = t * TAU * VUELTAS_REMOLINO
                    + tiempo * (1.3 + indice as f32 * 0.4)
                    + onda_brazo
                    + fase_hilo;
                centro + Vec2::new(giro.cos(), giro.sin()) * distancia
            })
            .collect();

        // El color se refresca cada 4 segmentos: grupos [1..3], [4..7], [8..11], ...
        let mut inicio = 1usize;
        while inicio <= pasos {
            let fin = if inicio == 1 { 3usize } else { inicio + 3 };
            let fin = fin.min(pasos);
            let color = hsv(
                hue + inicio as f32 / pasos as f32 * 0.4
                    + h / HILOS_REMOLINO as f32 * 0.18
                    + tiempo * 0.05,
                0.85,
                1.0,
                gris,
            );
            let grosor = ((6.0 * (1.0 - ts[inicio]) + 2.0 * (tiempo * 3.0 + h).sin()).trunc()
                + 1.0)
                .max(1.0);
            malla.line(
                &puntos[inicio - 1..=fin],
                grosor,
                con_alfa(color, a255(170.0)),
            )?;
            inicio = fin + 1;
        }

        // Gota de pintura al final del brazo, con leve caída animada.
        let caida = (tiempo * 0.8 + fase_hilo).sin().abs() * radio * 0.12;
        let color_gota = hsv(hue + 0.5 + h * 0.1, 0.9, 1.0, gris);
        let fin = puntos[pasos];
        malla.circle(
            DrawMode::fill(),
            Vec2::new(fin.x, fin.y + caida),
            (radio * 0.035).max(2.0),
            TOL,
            con_alfa(color_gota, a255(150.0)),
        )?;
    }

    malla.circle(
        DrawMode::fill(),
        centro,
        (radio * 0.07).max(5.0),
        TOL,
        con_alfa(hsv(hue, 0.6, 1.0, gris), a255(170.0)),
    )?;
    malla.circle(
        DrawMode::stroke(2.0),
        centro,
        (radio * 0.12).max(9.0),
        TOL,
        con_alfa(hsv(hue + 0.5, 0.9, 1.0, gris), a255(90.0)),
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Partículas abstractas (ParticulaAbstracta.dibujar)
// ---------------------------------------------------------------------------

fn dibujar_particula(
    malla: &mut MeshBuilder,
    particula: &ParticulaAbstracta,
    tiempo: f32,
    gris: f32,
) -> GameResult {
    // El struct no guarda fase2/secciones/giro: se derivan de hue y fase.
    let fase = particula.fase;
    let fase2 = fase * 1.7 + particula.hue * TAU;
    let secciones = 6 + ((particula.hue.rem_euclid(1.0) * 5.0) as usize % 5);
    let giro = 0.7 + (fase / TAU).rem_euclid(1.0) * 0.9;

    let hue_base = particula.hue + tiempo * 0.02;
    let radio = particula.radio + (tiempo * 2.0 + fase).sin() * 8.0;
    let centro = particula.posicion;

    // Mancha principal con borde ondulado, contorno y tinta oscura.
    mancha_organica(
        malla,
        centro,
        radio,
        hsv(hue_base, 0.7, 0.95, gris),
        a255(82.0),
        tiempo,
        fase,
        18,
        0.16,
    )?;
    trazo_contorno(
        malla,
        centro,
        radio,
        hsv(hue_base, 0.85, 0.55, gris),
        a255(100.0),
        tiempo,
        fase,
        3.0,
    )?;
    trazo_tinta(malla, centro, radio, a255(130.0), tiempo, fase, 4.0, gris)?;

    // Salpicaduras de color complementario (efecto psicodélico "pop").
    let hue_complementario = hue_base + 0.5;
    for i in 0..secciones {
        let fi = i as f32;
        let n = secciones as f32;
        let angulo = fase2 + fi * (TAU / n) + tiempo * giro;
        let distancia = 5.0 + fi * (radio / n) * 0.75;
        let desplazamiento = Vec2::new(angulo.cos(), angulo.sin()) * distancia;
        let hue_punto = if i % 3 == 0 {
            hue_complementario
        } else {
            hue_base + fi / n * 0.28
        };
        let radio_punto = (radio * 0.2 - fi * 0.35).floor().max(3.0);
        mancha_organica(
            malla,
            centro + desplazamiento,
            radio_punto,
            hsv(hue_punto, 0.8, 0.95, gris),
            a255(200.0),
            tiempo * 1.4,
            fase + fi,
            10,
            0.12,
        )?;
    }

    malla.circle(
        DrawMode::stroke(2.0),
        centro,
        radio * 0.85,
        TOL,
        con_alfa(hsv(hue_base, 0.5, 0.85, gris), a255(35.0)),
    )?;

    // Brillo tipo "cel-shading": óvalo blanco desplazado y ligeramente girado.
    let brillo_pos = centro
        + Vec2::new(
            -radio * 0.32,
            -radio * 0.38 + (tiempo * 1.5 + fase).sin() * 3.0,
        );
    let inclinacion = fase.to_degrees().rem_euclid(40.0) - 20.0;
    let brillo = elipse_rotada(brillo_pos, radio * 0.35, radio * 0.21, inclinacion);
    malla.polygon(
        DrawMode::fill(),
        &brillo,
        con_alfa(desaturar(Color::from_rgb(255, 255, 255), gris), a255(60.0)),
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Lluvia de caras pensativas
// ---------------------------------------------------------------------------

struct CaraLluvia {
    tam: usize,
    k6: usize,
    centro: Vec2,
    r: f32,
    alto_sprite: f32,
    vy: f32,
    grados: f32,
    /// Índice de la cara: semilla de su personalidad (ritmo y muecas propios).
    indiv: u32,
    /// Fase individual (0..TAU), distinta incluso entre caras del mismo sprite.
    fase: f32,
    /// `Some(luz)` si la espiral la atrapó (0 = en el vacío, 1 = lejos).
    hundida: Option<f32>,
}

fn area_visible(centro: Vec2, extension: f32) -> bool {
    centro.x + extension >= 0.0
        && centro.x - extension <= ancho()
        && centro.y + extension >= 0.0
        && centro.y - extension <= alto()
}

fn estilo_de(p: f32) -> usize {
    if p < 0.34 {
        0
    } else if p < 0.67 {
        1
    } else {
        2
    }
}

/// Identificador de cada cara del "pool" (3 tamaños x 6 matices).
fn semilla_sprite(tam: usize, k6: usize) -> u32 {
    (tam * NUM_HUES_CARA + k6) as u32
}

fn fase_sprite(semilla: u32) -> f32 {
    ruido(semilla * 977 + 13) * TAU
}

fn hue_sprite(semilla: u32) -> f32 {
    let k = (semilla as usize % NUM_HUES_CARA) as f32;
    k / NUM_HUES_CARA as f32 + (ruido(semilla * 53 + 7) - 0.5) * 0.06
}

fn dibujar_lluvia(
    malla: &mut MeshBuilder,
    tiempo: f32,
    hue_base: f32,
    nivel: u32,
    p: f32,
    gris: f32,
    bandas: usize,
) -> GameResult {
    if nivel < 1 || nivel >= NIVEL_AZUL {
        return Ok(());
    }
    let ancho = ancho();
    let alto = alto();
    let estilo = estilo_de(p);
    let distorsion = (p * 9.0).round() / 9.0;
    let paleta: [Color; 12] =
        std::array::from_fn(|k| hsv(hue_base + k as f32 / 12.0 + tiempo * 0.05, 0.8, 1.0, gris));

    // Tope de caras según la calidad gráfica (bandas).
    let max_caras = if bandas <= 16 {
        24
    } else if bandas <= 32 {
        44
    } else {
        CARAS_MAX as usize
    };
    // Desde el nivel 20 las caras dejan de llover: pasan a la espiral.
    let cantidad = if nivel >= NIVEL_ESPIRAL {
        0
    } else {
        ((CARAS_MIN + p * (CARAS_MAX - CARAS_MIN)) as usize).min(max_caras)
    };

    let caras: Vec<CaraLluvia> = (0..cantidad)
        .map(|i| {
            let n = |k: u32| ruido(i as u32 * 16 + k);
            let sorteo = n(0);
            let tam = if sorteo < 0.45 {
                0
            } else if sorteo < 0.80 {
                1
            } else {
                2
            };
            let k6 = ((n(1) * NUM_HUES_CARA as f32) as usize).min(NUM_HUES_CARA - 1);
            let radio_tam = TAMANOS_CARA[tam];
            let r = (radio_tam * ESCALA_ESTILO[estilo]).floor();
            let alto_sprite = (r * 3.7).floor();
            let vy = (70.0 + radio_tam * 3.2) * (0.85 + 0.3 * n(2));
            let fase = n(3) * TAU;
            // Cada cara cae en bucle: entra por arriba y sale por abajo.
            let ciclo = alto + alto_sprite * 2.0;
            let y = (n(4) * ciclo + tiempo * vy).rem_euclid(ciclo) - alto_sprite;
            let x = n(5) * ancho + (tiempo * 1.1 + fase).sin() * 10.0;
            // Balanceo: cuadro de giro entre -12° y 12°.
            let giro = ((tiempo * 1.5 + fase).sin() + 1.0) / 2.0;
            let cuadro = ((giro * (ANGULOS_CARA.len() - 1) as f32 + 0.5) as usize)
                .min(ANGULOS_CARA.len() - 1);
            CaraLluvia {
                tam,
                k6,
                centro: Vec2::new(x, y),
                r,
                alto_sprite,
                vy,
                grados: ANGULOS_CARA[cuadro],
                indiv: i as u32,
                fase,
                hundida: None,
            }
        })
        .collect();

    // Eco: rastro que se derrite detrás de las caras (a partir de cierto nivel).
    if p >= ECO_P_MIN {
        dibujar_eco(malla, &caras, p, estilo, distorsion, gris)?;
    }

    // Hilos finos de lluvia de colores.
    let ng = (GOTAS_MAX as f32 * (0.25 + 0.75 * p)) as usize;
    for i in 0..ng {
        let n = |k: u32| ruido(i as u32 * 8 + k + 100_000);
        let x = n(0) * ancho;
        let y0 = n(1) * alto;
        let vel = 260.0 + n(2) * 260.0;
        let largo = (14.0 + n(3) * 20.0).floor();
        let k = ((n(4) * 12.0) as usize).min(11);
        let y = (y0 + vel * tiempo).rem_euclid(alto + largo) - largo;
        // Línea con pendiente -5/34 recortada a `largo`.
        malla.line(
            &[
                Vec2::new(x, y),
                Vec2::new(x - 5.0 * largo / 34.0, y + largo),
            ],
            2.0,
            con_alfa(paleta[k], a255(110.0)),
        )?;
    }

    // Estelas verticales sobre cada cara.
    for c in &caras {
        let color = paleta[(c.tam * NUM_HUES_CARA + c.k6) % 12];
        malla.rectangle(
            DrawMode::fill(),
            Rect::new(
                c.centro.x.floor() - 1.0,
                (c.centro.y - c.alto_sprite * 1.4).floor(),
                2.0,
                (c.alto_sprite * 0.95).floor(),
            ),
            con_alfa(color, a255(70.0)),
        )?;
    }

    // Caras: las lejanas primero (de menor a mayor tamaño).
    for tam in 0..3 {
        for c in caras.iter().filter(|c| c.tam == tam) {
            if !area_visible(c.centro, c.r * 2.0) {
                continue;
            }
            dibujar_cara(malla, c, tiempo, estilo, distorsion, gris)?;
        }
    }
    Ok(())
}

/// Aproximación sin estado del eco de Python (capa que solo se desvanece):
/// siluetas translúcidas que quedan detrás de cada cara. Cuanto mayor es el
/// nivel, más dura el rastro.
fn dibujar_eco(
    malla: &mut MeshBuilder,
    caras: &[CaraLluvia],
    p: f32,
    estilo: usize,
    distorsion: f32,
    gris: f32,
) -> GameResult {
    let frac = ((p - ECO_P_MIN) / (1.0 - ECO_P_MIN)).clamp(0.0, 1.0);
    let tau_eco = 0.10 + 0.30 * frac;
    let e = estilo as f32;
    for tam in 0..3 {
        for c in caras.iter().filter(|c| c.tam == tam) {
            let semilla = semilla_sprite(c.tam, c.k6);
            let fase = fase_sprite(semilla);
            let piel = hsv(hue_sprite(semilla), 0.62, 0.98, gris);
            for k in (1..=3).rev() {
                let atras = k as f32 * 0.05;
                let alfa =
                    a255(ALFA_CARA[c.tam]) * a255(110.0 + 100.0 * frac) * (-atras / tau_eco).exp();
                let centro = Vec2::new(c.centro.x, c.centro.y - c.vy * atras);
                if !area_visible(centro, c.r * 1.2) {
                    continue;
                }
                let pts = contorno_organico(
                    centro,
                    c.r,
                    0.0,
                    fase,
                    14,
                    0.05 + 0.035 * e + 0.2 * distorsion,
                    0.05 + 0.03 * e + 0.18 * distorsion,
                );
                malla.polygon(DrawMode::fill(), &pts, con_alfa(piel, alfa))?;
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Expresiones y muecas
// ---------------------------------------------------------------------------

/// Fuerza de una mueca en el nivel más bajo; sube hasta 1.0 con el nivel.
const MUECA_MIN: f32 = 0.6;

/// Todo lo que cambia en una cara al gesticular. Las longitudes están en
/// unidades de radio de la cara; cada campo se interpola linealmente entre la
/// expresión neutra y la mueca elegida.
#[derive(Clone, Copy)]
struct Expresion {
    /// Apertura de la mandíbula (0 cerrada, 1 muy abierta).
    abierta: f32,
    /// Semiancho de la boca.
    ancho: f32,
    /// -1 comisuras hacia abajo ... +1 sonrisa.
    sonrisa: f32,
    /// Asimetría: desplaza la boca e inclina las comisuras.
    lado: f32,
    dientes: f32,
    lengua: f32,
    /// Altura de cada ceja (negativo = más arriba).
    ceja_h: [f32; 2],
    /// Inclinación de cada ceja (positivo = extremo interior bajo, enojo).
    ceja_k: [f32; 2],
    /// Apertura de cada ojo (0 cerrado, 1 normal, >1 desorbitado).
    apertura: [f32; 2],
    /// Ojos de risa (párpado inferior subido, forma de "^").
    feliz: f32,
    /// Pupilas hacia la nariz.
    bizco: f32,
    mirada: [f32; 2],
    /// Arruga de la nariz.
    nariz: f32,
    /// Mejillas infladas / subidas.
    mejillas: f32,
    /// Vibración de la cara (rabia, risa).
    temblor: f32,
}

impl Expresion {
    /// La cara pensativa original: ceja alzada, mirada arriba, boca torcida.
    const NEUTRA: Expresion = Expresion {
        abierta: 0.0,
        ancho: 0.22,
        sonrisa: -0.05,
        lado: 0.0,
        dientes: 0.0,
        lengua: 0.0,
        ceja_h: [-0.58, -0.57],
        ceja_k: [-0.667, -0.25],
        apertura: [1.0, 1.0],
        feliz: 0.0,
        bizco: 0.0,
        mirada: [0.45, -0.55],
        nariz: 0.0,
        mejillas: 0.0,
        temblor: 0.0,
    };

    fn mezcla(a: &Self, b: &Self, t: f32) -> Self {
        let l = |x: f32, y: f32| x + (y - x) * t;
        let l2 = |x: [f32; 2], y: [f32; 2]| [l(x[0], y[0]), l(x[1], y[1])];
        Self {
            abierta: l(a.abierta, b.abierta),
            ancho: l(a.ancho, b.ancho),
            sonrisa: l(a.sonrisa, b.sonrisa),
            lado: l(a.lado, b.lado),
            dientes: l(a.dientes, b.dientes),
            lengua: l(a.lengua, b.lengua),
            ceja_h: l2(a.ceja_h, b.ceja_h),
            ceja_k: l2(a.ceja_k, b.ceja_k),
            apertura: l2(a.apertura, b.apertura),
            feliz: l(a.feliz, b.feliz),
            bizco: l(a.bizco, b.bizco),
            mirada: l2(a.mirada, b.mirada),
            nariz: l(a.nariz, b.nariz),
            mejillas: l(a.mejillas, b.mejillas),
            temblor: l(a.temblor, b.temblor),
        }
    }
}

/// Catálogo de muecas. Añade o cambia entradas libremente: cada cara elige una
/// al azar en cada ciclo.
const MUECAS: [Expresion; 6] = [
    // 0. Sorpresa: boca en "O", cejas arriba, ojos desorbitados.
    Expresion {
        abierta: 0.9,
        ancho: 0.16,
        sonrisa: 0.0,
        lado: 0.0,
        dientes: 0.0,
        lengua: 0.0,
        ceja_h: [-0.80, -0.82],
        ceja_k: [0.0, 0.0],
        apertura: [1.4, 1.4],
        feliz: 0.0,
        bizco: 0.0,
        mirada: [0.0, 0.0],
        nariz: 0.0,
        mejillas: 0.0,
        temblor: 0.0,
    },
    // 1. Lengua fuera y guiño.
    Expresion {
        abierta: 0.35,
        ancho: 0.30,
        sonrisa: 0.9,
        lado: 0.5,
        dientes: 0.0,
        lengua: 1.0,
        ceja_h: [-0.66, -0.50],
        ceja_k: [-0.3, 0.4],
        apertura: [1.0, 0.1],
        feliz: 0.0,
        bizco: 0.0,
        mirada: [0.0, 0.0],
        nariz: 0.0,
        mejillas: 0.6,
        temblor: 0.0,
    },
    // 2. Gruñido: dientes apretados, ceño fruncido, nariz arrugada, temblor.
    Expresion {
        abierta: 0.25,
        ancho: 0.30,
        sonrisa: -0.9,
        lado: 0.0,
        dientes: 1.0,
        lengua: 0.0,
        ceja_h: [-0.45, -0.45],
        ceja_k: [1.2, 1.2],
        apertura: [0.7, 0.7],
        feliz: 0.0,
        bizco: 0.0,
        mirada: [0.0, 0.1],
        nariz: 0.8,
        mejillas: 0.0,
        temblor: 1.0,
    },
    // 3. Bizco con boca de lado y lengua floja.
    Expresion {
        abierta: 0.45,
        ancho: 0.20,
        sonrisa: 0.2,
        lado: -0.6,
        dientes: 0.3,
        lengua: 0.4,
        ceja_h: [-0.70, -0.70],
        ceja_k: [-0.8, -0.8],
        apertura: [1.1, 1.1],
        feliz: 0.0,
        bizco: 1.0,
        mirada: [0.0, 0.0],
        nariz: 0.0,
        mejillas: 0.2,
        temblor: 0.0,
    },
    // 4. Asco: nariz arrugada, boca torcida, un ojo entrecerrado.
    Expresion {
        abierta: 0.15,
        ancho: 0.28,
        sonrisa: -0.7,
        lado: 0.6,
        dientes: 0.6,
        lengua: 0.0,
        ceja_h: [-0.50, -0.40],
        ceja_k: [0.9, 0.3],
        apertura: [0.45, 0.65],
        feliz: 0.0,
        bizco: 0.0,
        mirada: [-0.3, -0.2],
        nariz: 1.0,
        mejillas: 0.0,
        temblor: 0.0,
    },
    // 5. Carcajada: ojos de risa, bocaza, mejillas infladas, sacudida.
    Expresion {
        abierta: 1.0,
        ancho: 0.38,
        sonrisa: 1.0,
        lado: 0.0,
        dientes: 1.0,
        lengua: 0.5,
        ceja_h: [-0.75, -0.75],
        ceja_k: [-0.4, -0.4],
        apertura: [0.7, 0.7],
        feliz: 1.0,
        bizco: 0.0,
        mirada: [0.0, 0.0],
        nariz: 0.0,
        mejillas: 1.0,
        temblor: 0.6,
    },
];

fn suave(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Expresión de una cara en un instante. Sin estado: cada `individuo` tiene su
/// propio periodo y desfase, y en cada ciclo elige una mueca a partir de un
/// hash, de modo que ninguna cara gesticula a la vez que otra.
fn expresion_cara(tiempo: f32, individuo: u32, fase: f32, intensidad: f32) -> Expresion {
    let h = |m: u32, a: u32| ruido(individuo.wrapping_mul(m).wrapping_add(a));

    // Ciclo de muecas: cada 2.4 - 4.2 s toca una nueva.
    let periodo = 2.4 + 1.8 * h(7, 1);
    let t_ciclo = tiempo / periodo + h(11, 2) * 10.0;
    let ciclo = t_ciclo.floor();
    let frac = t_ciclo - ciclo;
    let semilla = individuo
        .wrapping_mul(131)
        .wrapping_add((ciclo as u32).wrapping_mul(17))
        .wrapping_add(5);
    let cual = ((ruido(semilla) * MUECAS.len() as f32) as usize).min(MUECAS.len() - 1);

    // Entra rápido (0 -> 18 %), se mantiene y se relaja (62 % -> 82 %).
    let envolvente = suave(frac / 0.18).min(1.0 - suave((frac - 0.62) / 0.20));
    let fuerza = envolvente * (MUECA_MIN + (1.0 - MUECA_MIN) * intensidad);
    let mut e = Expresion::mezcla(&Expresion::NEUTRA, &MUECAS[cual], fuerza);

    // Parpadeo independiente de la mueca.
    let periodo_parp = 2.6 + 1.8 * h(3, 9);
    let ph = (tiempo / periodo_parp + h(5, 4)).rem_euclid(1.0);
    let cierre = if ph < 0.07 {
        (ph / 0.07 * PI).sin()
    } else {
        0.0
    };
    e.apertura = [
        e.apertura[0] * (1.0 - cierre),
        e.apertura[1] * (1.0 - cierre),
    ];

    // Mirada errante cuando no está gesticulando.
    let libre = 1.0 - envolvente;
    e.mirada[0] += (tiempo * 0.9 + fase).sin() * 0.30 * libre;
    e.mirada[1] += (tiempo * 0.7 + fase * 1.3).cos() * 0.25 * libre;
    e
}

// ---------------------------------------------------------------------------
// Lluvia de caras
// ---------------------------------------------------------------------------

/// Cara pensativa que ahora gesticula y tiene más detalle. Réplica de
/// `_crear_cara` ampliada con:
///   - muecas animadas (`expresion_cara`),
///   - boca de verdad (labios, interior, dientes, lengua),
///   - ojos con iris, párpado/guiño, pestañas y mirada,
///   - nariz, arrugas de frente, sombreado y brillo.
/// estilo 0: cartoon sencillo.
/// estilo 1: pupilas hipnóticas, lágrimas de pintura y aura.
/// estilo 2: además se derrite por abajo y le sale un tercer ojo.
fn dibujar_cara(
    malla: &mut MeshBuilder,
    c: &CaraLluvia,
    tiempo: f32,
    estilo: usize,
    distorsion: f32,
    gris: f32,
) -> GameResult {
    let r = c.r;
    let semilla = semilla_sprite(c.tam, c.k6);
    let fase = fase_sprite(semilla);
    let hue = hue_sprite(semilla);
    let atrapada = c.hundida.is_some();
    let luz = c.hundida.unwrap_or(1.0);
    let alfa_g = if atrapada { luz } else { a255(ALFA_CARA[c.tam]) };
    // Alpha de cada elemento = su alpha propio x alpha de profundidad.
    let al = |v: f32| a255(v) * alfa_g;

    let ex = if atrapada {
        expresion_sollozo(tiempo, c.fase)
    } else {
        expresion_cara(tiempo, c.indiv, c.fase, distorsion)
    };
    // Los detalles finos solo se dibujan en las caras grandes.
    let detalle = r >= 30.0;

    // La rabia y la risa hacen vibrar toda la cara.
    let sacudida = Vec2::new(
        (tiempo * 31.0 + c.fase).sin(),
        (tiempo * 37.0 + c.fase * 2.0).cos(),
    ) * r
        * 0.018
        * ex.temblor;
    let centro = c.centro + sacudida;

    let (sin_r, cos_r) = c.grados.to_radians().sin_cos();
    let local = |x: f32, y: f32| {
        let punto = centro + Vec2::new(x * cos_r + y * sin_r, -x * sin_r + y * cos_r);
        if atrapada {
            torcer(punto, c.centro)
        } else {
            punto
        }
    };
    let u = |dx: f32, dy: f32| local(dx * r, dy * r);
    let elip = |p: Vec2, rx: f32, ry: f32| elipse_rotada(p, rx, ry.max(0.5), c.grados);

    let g = (r / 11.0).floor().max(2.0);
    let borde = (g - 1.0).max(2.0);
    let mut piel = hsv(hue, 0.62, 0.98, gris);
    if atrapada {
        // Mismo color, pero lívido y cada vez más oscuro hacia el centro.
        let livido = mezclar(piel, desaturar(Color::from_rgb(190, 195, 200), gris), 0.75);
        piel = mezclar(tinta(gris), livido, 0.25 + 0.75 * luz);
    }
    let pop = hsv(hue + 0.5, 0.9, 1.0, gris);
    let iris = hsv(hue + 0.33, 0.8, 0.9, gris);
    let ink = tinta(gris);
    let blanco = desaturar(Color::from_rgb(255, 255, 255), gris);
    let interior = if atrapada {
        Color::BLACK
    } else {
        desaturar(Color::from_rgb(70, 10, 40), gris)
    };
    let rosa_lengua = desaturar(Color::from_rgb(240, 90, 120), gris);
    let e = estilo as f32;

    // La mandíbula baja con la boca: arrastra la mano y alarga la cara.
    let mandibula = ex.abierta * 0.22;

    // Aura psicodélica que pulsa.
    if estilo >= 1 {
        let pulso = 1.16 + 0.04 * (tiempo * 3.0 + c.fase).sin();
        malla.circle(
            DrawMode::stroke((r / 9.0).floor().max(2.0)),
            u(0.0, 0.0),
            r * pulso,
            TOL,
            con_alfa(pop, al(90.0)),
        )?;
    }

    // Chorreones de la cara derritiéndose (su largo ondula).
    if estilo >= 2 {
        let goteos = [
            (-0.62, 0.35 + 0.35 * ruido(semilla * 31 + 1)),
            (-0.15, 0.35 + 0.35 * ruido(semilla * 31 + 2)),
            (0.62, 0.35 + 0.35 * ruido(semilla * 31 + 3)),
        ];
        let fino = (r * 0.15).floor();
        for (grosor_g, color) in [(fino + 2.0 * g, ink), (fino, piel)] {
            for (k, &(dx, largo)) in goteos.iter().enumerate() {
                let largo = largo * (0.85 + 0.15 * (tiempo * 1.7 + k as f32 * 2.1 + c.fase).sin());
                let fin = u(dx, 0.95 + largo);
                malla.line(&[u(dx, 0.7), fin], grosor_g, con_alfa(color, al(255.0)))?;
                malla.circle(
                    DrawMode::fill(),
                    fin,
                    (grosor_g / 2.0).floor() + 1.0,
                    TOL,
                    con_alfa(color, al(255.0)),
                )?;
            }
        }
    }

    // Cara con contorno orgánico (respira) que se deforma con la mueca:
    // se alarga al abrir la boca y se ensancha al inflar las mejillas.
    let ancho_cara = 1.0 - 0.05 * ex.abierta + 0.07 * ex.mejillas;
    let alto_cara = 1.0 + 0.12 * ex.abierta - 0.03 * ex.mejillas;
    let pts: [Vec2; 36] = std::array::from_fn(|i| {
        let p = punto_organico(
            Vec2::ZERO,
            r,
            i as f32 / 36.0 * TAU,
            tiempo,
            fase,
            0.05 + 0.035 * e + 0.2 * distorsion,
            0.05 + 0.03 * e + 0.18 * distorsion,
        );
        local(p.x * ancho_cara, p.y * alto_cara)
    });
    malla.polygon(DrawMode::fill(), &pts, con_alfa(piel, al(255.0)))?;

    // Sombreado cel-shading: sombra en el borde inferior y brillo arriba.
    let sombra: Vec<Vec2> = (0..=14)
        .map(|k| {
            let a = 0.05 * PI + k as f32 / 14.0 * 0.80 * PI;
            u(a.cos() * 0.84 * ancho_cara, a.sin() * 0.84 * alto_cara)
        })
        .collect();
    malla.line(
        &sombra,
        g * 1.6,
        con_alfa(mezclar(piel, ink, 0.28), al(120.0)),
    )?;
    if detalle {
        let brillo: Vec<Vec2> = (0..=8)
            .map(|k| {
                let a = 1.12 * PI + k as f32 / 8.0 * 0.40 * PI;
                u(a.cos() * 0.82 * ancho_cara, a.sin() * 0.82 * alto_cara)
            })
            .collect();
        malla.line(&brillo, g, con_alfa(blanco, al(120.0)))?;
    }
    malla.polygon(DrawMode::stroke(g), &pts, con_alfa(ink, al(255.0)))?;

    // Mejillas de color complementario (se suben e hinchan al sonreír).
    for dx in [-0.62, 0.66].into_iter().filter(|_| !atrapada) {
        malla.circle(
            DrawMode::fill(),
            u(dx, 0.28 - 0.10 * ex.mejillas),
            (r * 0.2 * (1.0 + 0.6 * ex.mejillas)).floor().max(2.0),
            TOL,
            con_alfa(pop, al(110.0 + 60.0 * ex.mejillas)),
        )?;
    }

    // Nariz (se arruga y sube con el asco o la rabia).
    if detalle {
        let nz = ex.nariz;
        let ny = 0.10 - 0.05 * nz;
        malla.line(
            &[
                u(0.01, ny - 0.10),
                u(-0.07 - 0.04 * nz, ny + 0.10),
                u(0.07 + 0.04 * nz, ny + 0.12),
            ],
            borde,
            con_alfa(ink, al(210.0)),
        )?;
        if nz > 0.05 {
            for k in 0..3 {
                let y = -0.32 + 0.07 * k as f32;
                malla.line(
                    &[u(-0.09, y), u(0.0, y + 0.05), u(0.09, y)],
                    2.0,
                    con_alfa(ink, al(230.0 * nz.min(1.0))),
                )?;
            }
        }
    }

    // Ojos asimétricos con párpado, iris y mirada.
    let ojos = [(-0.36, -0.10, 0.23), (0.38, -0.16, 0.29)];
    for (indice, &(dx0, dy0, rel)) in ojos.iter().enumerate() {
        let lado = if indice == 0 { -1.0 } else { 1.0 };
        let idx = indice as f32;
        let dx = dx0 + lado * (fase + idx).sin() * 0.14 * distorsion;
        let dy = dy0 + (fase * 1.3 + idx).cos() * 0.12 * distorsion;
        let agrandado = if atrapada { 1.05 } else { 1.0 };
        let er = (rel * agrandado * r * (1.0 + lado * 0.25 * distorsion))
            .floor()
            .max(3.0);
        let (ox, oy) = (dx * r, dy * r);
        let abre = ex.apertura[indice].max(0.0);
        // Alto del ojo: el párpado "aplasta" la elipse; abierto del todo, un círculo.
        let ry = er * abre.max(0.07);

        // Contorno del ojo: el párpado inferior sube con `feliz` (ojo de risa).
        let forma: Vec<Vec2> = (0..24)
            .map(|i| {
                let a = i as f32 * TAU / 24.0;
                let (s, co) = a.sin_cos();
                let y = if s > 0.0 {
                    s * ry * (1.0 - 0.85 * ex.feliz)
                } else {
                    s * ry
                };
                local(ox + co * er, oy + y)
            })
            .collect();
        if atrapada {
            // Ojos completamente negros, con un punto de brillo y llanto oscuro.
            let negro = con_alfa(Color::BLACK, al(255.0));
            malla.polygon(DrawMode::fill(), &forma, negro)?;
            malla.circle(
                DrawMode::fill(),
                local(ox - lado * er * 0.2, oy - er * 0.2),
                (er * 0.13).max(1.0),
                TOL,
                con_alfa(blanco, al(230.0)),
            )?;
            let fin = 0.55 + 0.20 * (tiempo * 0.8 + c.fase + idx).sin();
            malla.line(
                &[
                    local(ox, oy + ry * 0.8),
                    local(ox * 1.12, 0.35 * r),
                    local(ox * 1.04, fin * r),
                ],
                (r * 0.06).max(1.0),
                negro,
            )?;
            let caida = (tiempo * 0.7 + c.fase + idx * 0.4).rem_euclid(1.0);
            malla.circle(
                DrawMode::fill(),
                local(ox * 1.08, (0.15 + caida * (fin - 0.15)) * r),
                (r * 0.09).max(1.0),
                TOL,
                negro,
            )?;
            continue;
        }
        malla.polygon(DrawMode::fill(), &forma, con_alfa(blanco, al(255.0)))?;

        // Pupila: sigue la mirada y converge hacia la nariz si hay bizquera.
        if ex.feliz < 0.6 {
            let sq = abre.clamp(0.12, 1.0);
            let mx = ex.mirada[0] * (1.0 - ex.bizco) - lado * 0.85 * ex.bizco;
            let my = ex.mirada[1] * (1.0 - ex.bizco);
            let (px, py) = (ox + mx * er * 0.36, oy + my * er * 0.36 * sq);
            let pupila = local(px, py);
            let ri = er * 0.62;
            let pr = er * 0.34;
            if estilo == 0 {
                malla.polygon(
                    DrawMode::fill(),
                    &elip(pupila, ri, ri * sq),
                    con_alfa(iris, al(255.0)),
                )?;
                malla.polygon(
                    DrawMode::stroke(1.5),
                    &elip(pupila, ri, ri * sq),
                    con_alfa(ink, al(200.0)),
                )?;
                malla.polygon(
                    DrawMode::fill(),
                    &elip(pupila, pr, pr * sq),
                    con_alfa(ink, al(255.0)),
                )?;
                malla.circle(
                    DrawMode::fill(),
                    local(px - pr * 0.45, py - pr * 0.45 * sq),
                    (pr * 0.35).max(1.0),
                    TOL,
                    con_alfa(blanco, al(255.0)),
                )?;
            } else {
                // Anillos hipnóticos que laten.
                let anillos = if estilo == 1 { 3 } else { 4 };
                for j in 0..anillos {
                    let color = if j % 2 == 0 { pop } else { ink };
                    let latido = 1.0 + 0.08 * (tiempo * 5.0 + j as f32 * 1.3 + c.fase).sin();
                    let radio = (ri * (1.0 - j as f32 / anillos as f32) * latido).max(1.0);
                    malla.polygon(
                        DrawMode::fill(),
                        &elip(pupila, radio, radio * sq),
                        con_alfa(color, al(255.0)),
                    )?;
                }
            }
        }
        malla.polygon(DrawMode::stroke(borde), &forma, con_alfa(ink, al(255.0)))?;

        // Pestañas en la esquina exterior.
        if detalle && abre > 0.3 {
            for k in 0..3 {
                let a = -PI * 0.5 + lado * (0.35 + 0.30 * k as f32);
                let (s, co) = a.sin_cos();
                let ini = local(ox + co * er, oy + s * ry);
                let fin = local(ox + co * er * 1.28, oy + s * ry * 1.0 - er * 0.18);
                malla.line(&[ini, fin], 2.0, con_alfa(ink, al(255.0)))?;
            }
        }

        // Lágrima de pintura: gota que resbala y se desvanece.
        if estilo >= 1 {
            let largo_lagrima = (r * 0.5).floor();
            let avance = (tiempo * 0.6 + c.fase * 0.3 + idx * 0.5).rem_euclid(1.0);
            let base = local(ox, oy + ry);
            let punta = local(ox, oy + ry + largo_lagrima * (0.25 + 0.9 * avance));
            let alfa_lagrima = 220.0 * (1.0 - avance * avance);
            malla.line(&[base, punta], borde, con_alfa(pop, al(alfa_lagrima)))?;
            malla.circle(
                DrawMode::fill(),
                punta,
                g.max(2.0),
                TOL,
                con_alfa(pop, al(alfa_lagrima)),
            )?;
        }
    }

    // Tercer ojo: se abre y cierra con los otros dos y mira alrededor.
    if estilo >= 2 {
        let er = (r * 0.11).floor().max(3.0);
        let ap = ((ex.apertura[0] + ex.apertura[1]) * 0.5).clamp(0.1, 1.2);
        let tercero = u(0.0, -0.80);
        let forma = elip(tercero, er, er * ap.min(1.0));
        malla.polygon(DrawMode::fill(), &forma, con_alfa(blanco, al(255.0)))?;
        let pupila = local(
            ex.mirada[0] * er * 0.3,
            -0.80 * r + ex.mirada[1] * er * 0.3 * ap.min(1.0),
        );
        malla.polygon(
            DrawMode::fill(),
            &elip(
                pupila,
                (er / 2.0).max(1.0),
                (er / 2.0).max(1.0) * ap.min(1.0),
            ),
            con_alfa(pop, al(255.0)),
        )?;
        malla.polygon(DrawMode::stroke(2.0), &forma, con_alfa(ink, al(255.0)))?;
    }

    // Cejas independientes: altura e inclinación vienen de la expresión.
    let grosor_ceja = (r / 9.0).floor().max(2.0);
    for lado_ceja in 0..2usize {
        let h = ex.ceja_h[lado_ceja];
        let k = ex.ceja_k[lado_ceja];
        let interior_y = h + k * 0.12;
        let exterior_y = h - k * 0.12;
        let (x_ext, x_int) = if lado_ceja == 0 {
            (-0.62, -0.12)
        } else {
            (0.68, 0.10)
        };
        let medio = Vec2::new(
            (x_ext + x_int) * 0.5,
            (interior_y + exterior_y) * 0.5 - 0.035,
        );
        malla.line(
            &[
                u(x_ext, exterior_y),
                u(medio.x, medio.y),
                u(x_int, interior_y),
            ],
            grosor_ceja,
            con_alfa(ink, al(255.0)),
        )?;
    }
    // Arrugas de la frente al subir las cejas (sorpresa).
    let levantada = ((-(ex.ceja_h[0] + ex.ceja_h[1]) * 0.5 - 0.58) / 0.22).clamp(0.0, 1.0);
    if detalle && estilo < 2 && levantada > 0.05 {
        for y in [-0.88, -0.94] {
            malla.line(
                &[u(-0.30, y), u(0.0, y - 0.03), u(0.30, y)],
                2.0,
                con_alfa(ink, al(200.0 * levantada)),
            )?;
        }
    }

    // Boca: labios con curvatura, interior, dientes y lengua.
    {
        const N: usize = 12;
        let w = ex.ancho;
        let cx = 0.12 + ex.lado * 0.20;
        let cy = 0.38;
        let tiembla = ex.temblor * 0.012 * (tiempo * 45.0 + c.fase).sin();
        let amp_serp = (0.03 + 0.06 * distorsion)
            * (1.0 - ex.abierta.min(1.0))
            * (1.0 - ex.sonrisa.abs().min(1.0));
        let s_de = |t: f32| 4.0 * t * (1.0 - t);
        // Labio superior: comisuras suben con la sonrisa y se inclinan con `lado`.
        let superior = |t: f32| {
            let esquina = cy - ex.sonrisa * 0.12 + (t * 2.0 - 1.0) * ex.lado * 0.10;
            esquina
                + s_de(t) * ex.sonrisa * 0.12
                + amp_serp * (t * TAU * 1.5 + fase + tiempo * 2.0).sin()
                + tiembla
        };
        let apertura_en = |t: f32| {
            ex.abierta * 0.42 * s_de(t).sqrt()
                + ex.sonrisa.max(0.0) * 0.05 * s_de(t) * ex.abierta.min(1.0)
        };
        let punto_sup = |t: f32| u(cx + (t * 2.0 - 1.0) * w, superior(t));
        let punto_inf = |t: f32| u(cx + (t * 2.0 - 1.0) * w, superior(t) + apertura_en(t));

        let sup: Vec<Vec2> = (0..=N).map(|i| punto_sup(i as f32 / N as f32)).collect();
        if ex.abierta < 0.02 {
            malla.line(&sup, g, con_alfa(ink, al(255.0)))?;
        } else {
            let mut contorno = sup.clone();
            contorno.extend((0..=N).rev().map(|i| punto_inf(i as f32 / N as f32)));
            malla.polygon(DrawMode::fill(), &contorno, con_alfa(interior, al(255.0)))?;

            // Dientes superiores, con separaciones en las caras grandes.
            if ex.dientes > 0.05 {
                let alto_diente = |t: f32| (0.14 * ex.dientes).min(apertura_en(t) * 0.6);
                let (t0, t1) = (0.10, 0.90);
                let tramo = 8;
                let ts: Vec<f32> = (0..=tramo)
                    .map(|i| t0 + (t1 - t0) * i as f32 / tramo as f32)
                    .collect();
                let mut dientes: Vec<Vec2> = ts.iter().map(|&t| punto_sup(t)).collect();
                dientes.extend(
                    ts.iter()
                        .rev()
                        .map(|&t| u(cx + (t * 2.0 - 1.0) * w, superior(t) + alto_diente(t))),
                );
                malla.polygon(DrawMode::fill(), &dientes, con_alfa(blanco, al(255.0)))?;
                if detalle {
                    for k in 1..4 {
                        let t = 0.10 + 0.20 * k as f32;
                        malla.line(
                            &[
                                u(cx + (t * 2.0 - 1.0) * w, superior(t)),
                                u(cx + (t * 2.0 - 1.0) * w, superior(t) + alto_diente(t)),
                            ],
                            1.5,
                            con_alfa(ink, al(150.0)),
                        )?;
                    }
                }
            }
            malla.polygon(DrawMode::stroke(g), &contorno, con_alfa(ink, al(255.0)))?;

            // Lengua: asoma por debajo del labio inferior.
            let lengua = ex.lengua * (ex.abierta * 5.0).min(1.0);
            if lengua > 0.05 {
                let base_y = superior(0.5) + apertura_en(0.5) - 0.03 + 0.10 * lengua;
                let centro_lengua = u(cx + 0.03, base_y);
                let forma = elip(
                    centro_lengua,
                    r * (0.10 + 0.05 * lengua),
                    r * (0.07 + 0.11 * lengua),
                );
                malla.polygon(DrawMode::fill(), &forma, con_alfa(rosa_lengua, al(255.0)))?;
                malla.polygon(DrawMode::stroke(borde), &forma, con_alfa(ink, al(255.0)))?;
                malla.line(
                    &[centro_lengua, u(cx + 0.03, base_y + 0.06 + 0.08 * lengua)],
                    2.0,
                    con_alfa(ink, al(200.0)),
                )?;
            }
        }
    }

    // Las atrapadas no posan ni piensan: sin mano ni burbujas.
    if atrapada {
        return Ok(());
    }

    // Mano en la barbilla: acompaña a la mandíbula cuando se abre.
    let mano = u(0.26, 0.95 + mandibula);
    let mr = (r * 0.32).floor();
    malla.circle(
        DrawMode::fill(),
        mano,
        mr,
        TOL,
        con_alfa(mezclar(piel, ink, 0.10), al(255.0)),
    )?;
    malla.circle(
        DrawMode::stroke(borde),
        mano,
        mr,
        TOL,
        con_alfa(ink, al(255.0)),
    )?;
    for dx in [-0.12, 0.0, 0.12] {
        let (mx, my) = (0.26 * r + dx * r, (0.95 + mandibula) * r);
        malla.line(
            &[local(mx, my - r * 0.30), local(mx, my - r * 0.08)],
            2.0,
            con_alfa(ink, al(255.0)),
        )?;
    }

    // Burbujas de pensamiento que flotan y laten.
    for (k, (dx, dy, rel)) in [(0.95, -1.05, 0.09), (1.15, -1.32, 0.13)]
        .into_iter()
        .enumerate()
    {
        let flota = (tiempo * 1.2 + c.fase + k as f32).sin() * 0.05;
        let burbuja = u(dx, dy + flota);
        let latido = 1.0 + 0.10 * (tiempo * 2.0 + k as f32 * 1.7 + c.fase).sin();
        let br = (rel * r * latido).floor().max(2.0);
        malla.circle(
            DrawMode::fill(),
            burbuja,
            br,
            TOL,
            con_alfa(blanco, al(235.0)),
        )?;
        malla.circle(
            DrawMode::stroke(2.0),
            burbuja,
            br,
            TOL,
            con_alfa(ink, al(255.0)),
        )?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Espiral de caras sollozando (nivel 20 en adelante)
// ---------------------------------------------------------------------------

/// Las caras de la lluvia, ahora atrapadas en brazos logarítmicos que giran y
/// se hunden. El tamaño es proporcional a la distancia al centro.
fn dibujar_espiral_llanto(
    malla: &mut MeshBuilder,
    tiempo: f32,
    nivel: u32,
    gris: f32,
) -> GameResult {
    // 0.65 al entrar en el nivel 20; 1.0 a partir del 30.
    let fuerza = 0.65 + 0.35 * (nivel.saturating_sub(NIVEL_ESPIRAL) as f32 / 10.0).min(1.0);
    let centro = centro_pantalla();
    let radio_max = ancho().hypot(alto()) * 0.5 * 1.15;

    // Velo oscuro que apaga el resto del fondo.
    malla.rectangle(
        DrawMode::fill(),
        Rect::new(0.0, 0.0, ancho(), alto()),
        Color::new(0.0, 0.0, a255(8.0), 0.45 * fuerza),
    )?;

    let avance = tiempo * VELOCIDAD_ESPIRAL;
    let paso = avance.floor();
    let frac = avance - paso;
    let filas = ((radio_max / RADIO_VACIO_ESPIRAL).ln() / PASO_RADIAL_ESPIRAL).ceil() as u32;

    // De fuera hacia dentro: cada cara tapa la barbilla de la anterior, no sus ojos.
    for j in 0..filas {
        let s = j as f32 + frac;
        let distancia = radio_max * (-PASO_RADIAL_ESPIRAL * s).exp();
        if distancia < RADIO_VACIO_ESPIRAL {
            continue;
        }
        let cercania = suave((distancia - RADIO_VACIO_ESPIRAL) / 170.0);
        // Identidad estable: la cara conserva color y ritmo mientras avanza.
        let id = j.wrapping_sub(paso as u32);

        for brazo in 0..BRAZOS_ESPIRAL {
            let angulo = brazo as f32 * TAU / BRAZOS_ESPIRAL as f32
                + s * PASO_ANGULAR_ESPIRAL
                + tiempo * 0.08;
            let fuera = Vec2::new(angulo.cos(), angulo.sin());
            let posicion = centro + fuera * distancia;
            let r = distancia * TAMANO_ESPIRAL;
            if !area_visible(posicion, r * 2.0) {
                continue;
            }
            let semilla = id
                .wrapping_mul(BRAZOS_ESPIRAL as u32)
                .wrapping_add(brazo as u32);
            let n = |k: u32| ruido(semilla.wrapping_mul(16).wrapping_add(k + 500_000));
            let cara = CaraLluvia {
                tam: ((n(0) * 3.0) as usize).min(2),
                k6: ((n(1) * NUM_HUES_CARA as f32) as usize).min(NUM_HUES_CARA - 1),
                centro: posicion,
                r,
                alto_sprite: r * 3.7,
                vy: 0.0,
                // La barbilla apunta al centro.
                grados: (-fuera.x).atan2(-fuera.y).to_degrees(),
                indiv: semilla,
                fase: n(2) * TAU,
                hundida: Some(cercania),
            };
            dibujar_cara(malla, &cara, tiempo, 0, 0.2, gris)?;
        }
    }

    // Vacío central: discos negros superpuestos, con borde difuso.
    let latido = 1.0 + 0.08 * (tiempo * 2.2).sin();
    for k in 0..6 {
        malla.circle(
            DrawMode::fill(),
            centro,
            RADIO_VACIO_ESPIRAL * (1.9 - 0.22 * k as f32) * latido,
            TOL,
            Color::new(0.0, 0.0, 0.0, 0.35),
        )?;
    }
    Ok(())
}

fn centro_pantalla() -> Vec2 {
    Vec2::new(ancho() * 0.5, alto() * 0.5)
}

/// Deforma un punto de una cara atrapada: lo que está más cerca del centro
/// que la propia cara se estira hacia dentro y se adelanta en el giro.
fn torcer(punto: Vec2, cara: Vec2) -> Vec2 {
    let centro = centro_pantalla();
    let d_cara = (cara - centro).length().max(1.0);
    let v = punto - centro;
    let proporcion = (v.length() / d_cara).max(0.05);
    let angulo = v.y.atan2(v.x) - TORSION_ESPIRAL * proporcion.ln();
    centro + Vec2::new(angulo.cos(), angulo.sin()) * d_cara * proporcion.powf(ESTIRON_ESPIRAL)
}

/// Mueca de las caras atrapadas: sorpresa y sollozo, con cejas de angustia.
fn expresion_sollozo(tiempo: f32, fase: f32) -> Expresion {
    let espasmo = (tiempo * 3.0 + fase).sin() * 0.5 + 0.5;
    Expresion {
        abierta: 0.55 + 0.45 * espasmo,
        ancho: 0.20,
        sonrisa: -0.8,
        ceja_h: [-0.66 - 0.08 * espasmo; 2],
        ceja_k: [-1.0, -1.0],
        apertura: [1.25, 1.25],
        temblor: 0.8,
        ..Expresion::NEUTRA
    }
}

// ---------------------------------------------------------------------------
// Modo azul (nivel 30 en adelante)
// ---------------------------------------------------------------------------

fn tono_azul(factor: f32) -> Color {
    Color::new(
        (AZUL_FONDO[0] * factor).min(255.0) / 255.0,
        (AZUL_FONDO[1] * factor).min(255.0) / 255.0,
        (AZUL_FONDO[2] * factor).min(255.0) / 255.0,
        1.0,
    )
}

fn dibujar_azul(malla: &mut MeshBuilder, tiempo: f32, gris: f32, nivel: u32) -> GameResult {
    // 0 en el nivel 30 -> 1 al cabo de NIVELES_TENSION_AZUL niveles.
    let tension = (nivel.saturating_sub(NIVEL_AZUL) as f32 / NIVELES_TENSION_AZUL).clamp(0.0, 1.0);
    let ancho = ancho();
    let alto = alto();

    franjas(malla, 40, |t| desaturar(tono_azul(1.0 - 0.42 * t), gris))?;

    // Formas enormes, planas y lentas; alternan tonos claros y oscuros de azul.
    let deriva = 1.0 + 0.6 * tension;
    for i in 0..6 {
        let f = i as f32;
        let t_forma = tiempo * deriva;
        // Cada forma respira con su propio periodo: nunca laten a la vez.
        let radio = alto
            * (0.28 + 0.06 * (i % 3) as f32)
            * (1.0 + 0.05 * (tiempo * (0.33 + f * 0.07) + f * 1.9).sin());
        let cx = ancho * (0.12 + 0.76 * (f * 0.37).rem_euclid(1.0))
            + (t_forma * 0.07 + f * 2.3).sin() * ancho * 0.04;
        let cy = alto * (0.15 + 0.70 * (f * 0.53 + 0.1).rem_euclid(1.0))
            + (t_forma * 0.05 + f * 1.7).cos() * alto * 0.04;
        let pts = contorno_organico(
            Vec2::new(cx, cy),
            radio,
            tiempo * 0.3,
            f * 1.7,
            28,
            0.12,
            0.06,
        );
        let color = if i % 2 == 0 {
            con_alfa(tono_azul(1.35), a255(20.0))
        } else {
            con_alfa(tono_azul(0.22), a255(36.0))
        };
        malla.polygon(DrawMode::fill(), &pts, desaturar(color, gris * 0.25))?;
    }

    // Luz que respira lentamente, con un parpadeo casi imperceptible.
    let respiracion = 14.0 + 12.0 * (tiempo * 0.35).sin();
    let parpadeo = (1.0 + 3.0 * tension) * (tiempo * 7.3).sin() * (tiempo * 2.9).sin();
    malla.rectangle(
        DrawMode::fill(),
        Rect::new(0.0, 0.0, ancho, alto),
        Color::new(
            a255(1.0),
            a255(8.0),
            a255(24.0),
            a255((respiracion + parpadeo).clamp(0.0, 45.0)),
        ),
    )?;

    // Viñeta con latido (lub-dub) muy lento; se cierra un poco más con el nivel.
    let fase = (tiempo * 1.5).rem_euclid(TAU);
    let latido = fase.sin().max(0.0).powi(16) + 0.55 * (fase - 1.1).sin().max(0.0).powi(16);
    let alfa = 150.0 + 70.0 * tension + (28.0 + 30.0 * tension) * latido;
    vineta_radial(
        malla,
        Color::from_rgb(2, 12, 30),
        a255(alfa.clamp(0.0, 255.0)),
        0.30,
        1.5,
    )
}

// ---------------------------------------------------------------------------
// Modo infinito: estelas de velocidad
// ---------------------------------------------------------------------------

fn dibujar_estelas_infinito(malla: &mut MeshBuilder, tiempo: f32, gris: f32) -> GameResult {
    for i in 0..ESTELAS_INFINITO {
        let f = i as f32;
        let velocidad = 520.0 + ((i * 97) % 420) as f32;
        let largo = 90.0 + ((i * 53) % 170) as f32;
        let ciclo = ancho() + largo * 2.0;
        let x = (tiempo * velocidad + f * 211.0).rem_euclid(ciclo) - largo;
        let y = (f * 67.0 + (tiempo * 0.9 + f).sin() * 14.0).rem_euclid(alto());
        let color = hsv(
            HUE_FONDO_INFINITO + f / ESTELAS_INFINITO as f32 * 0.5 + tiempo * 0.04,
            0.75,
            1.0,
            gris,
        );
        malla.line(
            &[Vec2::new(x, y), Vec2::new(x - largo, y + largo * 0.28)],
            2.0 + (i % 3) as f32,
            con_alfa(color, a255(70.0)),
        )?;
    }
    Ok(())
}

/// Hash determinista -> [0, 1]. (El LCG anterior daba valores casi idénticos
/// para semillas consecutivas; este mezcla bien los bits.)
fn ruido(semilla: u32) -> f32 {
    let mut x = semilla.wrapping_add(0x9E37_79B9);
    x ^= x >> 16;
    x = x.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 13;
    x = x.wrapping_mul(0xC2B2_AE35);
    x ^= x >> 16;
    (x >> 8) as f32 / 16_777_215.0
}
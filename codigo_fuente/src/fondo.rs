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
    if infinito {
        // Igual que dibujar_fondo_infinito: etapa fija, matiz fijo y tiempo acelerado;
        // las estelas usan el tiempo sin acelerar.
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
        vineta_radial(malla, Color::from_rgb(24, 0, 48), a255(170.0) * p, 0.35, 1.6)?;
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
    desaturar(color_hsv(h.rem_euclid(1.0), s, v), gris)
}

/// Tinta de cómic (18, 14, 28), el color de los contornos oscuros.
fn tinta(gris: f32) -> Color {
    desaturar(Color::from_rgb(18, 14, 28), gris)
}

fn mezclar(a: Color, b: Color, t: f32) -> Color {
    Color::new(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
        1.0,
    )
}

/// Franjas horizontales que forman un degradado vertical (como `pygame.draw.rect`
/// por franja en Python).
fn franjas(
    malla: &mut MeshBuilder,
    cantidad: usize,
    color: impl Fn(f32) -> Color,
) -> GameResult {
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
    centro + Vec2::new(angulo.cos(), angulo.sin()) * r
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

fn dibujar_parallax(
    malla: &mut MeshBuilder,
    tiempo: f32,
    hue_base: f32,
    gris: f32,
) -> GameResult {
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

fn dibujar_halftone(
    malla: &mut MeshBuilder,
    tiempo: f32,
    hue_base: f32,
    gris: f32,
) -> GameResult {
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

    for (fila, y) in (-PASO..ALTO as i32 + PASO).step_by(PASO as usize).enumerate() {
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

fn dibujar_remolinos(
    malla: &mut MeshBuilder,
    tiempo: f32,
    hue_base: f32,
    gris: f32,
) -> GameResult {
    for i in 0..3 {
        let f = i as f32;
        let hue = hue_base + 0.18 + f * 0.16 + tiempo * 0.035;
        let radio = 160.0 + f * 40.0;
        // En Python (x, y) es la esquina de la capa de lado 2*radio.
        let esquina = Vec2::new(
            (ANCHO / 3) as f32 * (f + 1.0) - 80.0,
            (ALTO / 2) as f32 - 100.0,
        );
        dibujar_remolino(malla, esquina + Vec2::splat(radio), radio, hue, tiempo, i, gris)?;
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
            let grosor =
                ((6.0 * (1.0 - ts[inicio]) + 2.0 * (tiempo * 3.0 + h).sin()).trunc() + 1.0).max(1.0);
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
    let paleta: [Color; 12] = std::array::from_fn(|k| {
        hsv(hue_base + k as f32 / 12.0 + tiempo * 0.05, 0.8, 1.0, gris)
    });

    // Tope de caras según la calidad gráfica (bandas).
    let max_caras = if bandas <= 16 {
        24
    } else if bandas <= 32 {
        44
    } else {
        CARAS_MAX as usize
    };
    let cantidad = ((CARAS_MIN + p * (CARAS_MAX - CARAS_MIN)) as usize).min(max_caras);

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
            &[Vec2::new(x, y), Vec2::new(x - 5.0 * largo / 34.0, y + largo)],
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
            dibujar_cara(malla, c, estilo, distorsion, gris)?;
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
                let alfa = a255(ALFA_CARA[c.tam])
                    * a255(110.0 + 100.0 * frac)
                    * (-atras / tau_eco).exp();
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

/// Cara pensativa (ceja alzada, mirada arriba, mano en la barbilla y burbujas
/// de pensamiento). Réplica de `_crear_cara`:
/// estilo 0: cartoon sencillo.
/// estilo 1: pupilas hipnóticas, lágrimas de pintura y aura.
/// estilo 2: además se derrite por abajo y le sale un tercer ojo.
fn dibujar_cara(
    malla: &mut MeshBuilder,
    c: &CaraLluvia,
    estilo: usize,
    distorsion: f32,
    gris: f32,
) -> GameResult {
    let r = c.r;
    let semilla = semilla_sprite(c.tam, c.k6);
    let fase = fase_sprite(semilla);
    let hue = hue_sprite(semilla);
    let alfa_g = a255(ALFA_CARA[c.tam]);
    // Alpha de cada elemento = su alpha propio x alpha de profundidad.
    let al = |v: f32| a255(v) * alfa_g;
    let (sin_r, cos_r) = c.grados.to_radians().sin_cos();
    let local = |x: f32, y: f32| {
        c.centro + Vec2::new(x * cos_r + y * sin_r, -x * sin_r + y * cos_r)
    };
    let u = |dx: f32, dy: f32| local(dx * r, dy * r);

    let g = (r / 11.0).floor().max(2.0);
    let piel = hsv(hue, 0.62, 0.98, gris);
    let pop = hsv(hue + 0.5, 0.9, 1.0, gris);
    let ink = tinta(gris);
    let blanco = desaturar(Color::from_rgb(255, 255, 255), gris);
    let e = estilo as f32;

    // Aura psicodélica.
    if estilo >= 1 {
        malla.circle(
            DrawMode::stroke((r / 9.0).floor().max(2.0)),
            u(0.0, 0.0),
            r * 1.16,
            TOL,
            con_alfa(pop, al(90.0)),
        )?;
    }

    // Chorreones de la cara derritiéndose.
    if estilo >= 2 {
        let goteos = [
            (-0.62, 0.35 + 0.35 * ruido(semilla * 31 + 1)),
            (-0.15, 0.35 + 0.35 * ruido(semilla * 31 + 2)),
            (0.62, 0.35 + 0.35 * ruido(semilla * 31 + 3)),
        ];
        let fino = (r * 0.15).floor();
        for (grosor_g, color) in [(fino + 2.0 * g, ink), (fino, piel)] {
            for &(dx, largo) in &goteos {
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

    // Cara con contorno orgánico y borde de tinta.
    let pts: [Vec2; 36] = std::array::from_fn(|i| {
            let p = punto_organico(
                Vec2::ZERO,
                r,
                i as f32 / 36.0 * TAU,
                0.0,
                fase,
                0.05 + 0.035 * e + 0.2 * distorsion,
                0.05 + 0.03 * e + 0.18 * distorsion,
            );
            local(p.x, p.y)
        });
    malla.polygon(DrawMode::fill(), &pts, con_alfa(piel, al(255.0)))?;
    malla.polygon(DrawMode::stroke(g), &pts, con_alfa(ink, al(255.0)))?;

    // Mejillas de color complementario.
    for dx in [-0.62, 0.66] {
        malla.circle(
            DrawMode::fill(),
            u(dx, 0.28),
            (r * 0.2).floor().max(2.0),
            TOL,
            con_alfa(pop, al(110.0)),
        )?;
    }

    // Ojos asimétricos mirando hacia arriba.
    let ojos = [(-0.36, -0.10, 0.23), (0.38, -0.16, 0.29)];
    for (indice, &(dx0, dy0, rel)) in ojos.iter().enumerate() {
        let lado = if indice == 0 { -1.0 } else { 1.0 };
        let idx = indice as f32;
        let dx = dx0 + lado * (fase + idx).sin() * 0.14 * distorsion;
        let dy = dy0 + (fase * 1.3 + idx).cos() * 0.12 * distorsion;
        let er = (rel * r * (1.0 + lado * 0.25 * distorsion)).floor().max(3.0);
        let (ox, oy) = (dx * r, dy * r);
        let ojo = local(ox, oy);
        let borde = (g - 1.0).max(2.0);

        malla.circle(DrawMode::fill(), ojo, er, TOL, con_alfa(blanco, al(255.0)))?;
        malla.circle(DrawMode::stroke(borde), ojo, er, TOL, con_alfa(ink, al(255.0)))?;

        let (px, py) = (ox + (er * 0.22).floor(), oy - (er * 0.28).floor());
        let pupila = local(px, py);
        let pr = (er * 0.5).floor().max(2.0);
        if estilo == 0 {
            malla.circle(DrawMode::fill(), pupila, pr, TOL, con_alfa(ink, al(255.0)))?;
            let reflejo = local(px - (pr / 3.0).floor(), py - (pr / 3.0).floor());
            malla.circle(
                DrawMode::fill(),
                reflejo,
                (pr / 3.0).floor().max(1.0),
                TOL,
                con_alfa(blanco, al(255.0)),
            )?;
        } else {
            // Anillos hipnóticos.
            let anillos = if estilo == 1 { 3 } else { 4 };
            for j in 0..anillos {
                let color = if j % 2 == 0 { pop } else { ink };
                let radio_anillo = (pr * (1.0 - j as f32 / anillos as f32)).floor().max(1.0);
                malla.circle(
                    DrawMode::fill(),
                    pupila,
                    radio_anillo,
                    TOL,
                    con_alfa(color, al(255.0)),
                )?;
            }
        }

        // Lágrima de pintura.
        if estilo >= 1 {
            let largo_lagrima = (r * 0.5).floor();
            let base = local(ox, oy + er);
            let punta = local(ox, oy + er + largo_lagrima);
            malla.line(&[base, punta], borde, con_alfa(pop, al(220.0)))?;
            malla.circle(
                DrawMode::fill(),
                punta,
                g.max(2.0),
                TOL,
                con_alfa(pop, al(220.0)),
            )?;
        }
    }

    // Tercer ojo.
    if estilo >= 2 {
        let tercero = u(0.0, -0.80);
        let er = (r * 0.11).floor().max(3.0);
        malla.circle(DrawMode::fill(), tercero, er, TOL, con_alfa(blanco, al(255.0)))?;
        malla.circle(DrawMode::stroke(2.0), tercero, er, TOL, con_alfa(ink, al(255.0)))?;
        malla.circle(
            DrawMode::fill(),
            tercero,
            (er / 2.0).floor().max(1.0),
            TOL,
            con_alfa(pop, al(255.0)),
        )?;
    }

    // Cejas: una alzada y otra más baja ("hmmm...").
    let grosor_ceja = (r / 9.0).floor().max(2.0);
    malla.line(&[u(-0.62, -0.50), u(-0.12, -0.66)], grosor_ceja, con_alfa(ink, al(255.0)))?;
    malla.line(&[u(0.10, -0.60), u(0.68, -0.54)], grosor_ceja, con_alfa(ink, al(255.0)))?;

    // Boquita torcida de duda.
    let boca: [Vec2; 9] = std::array::from_fn(|k| {
            let t = k as f32 / 8.0;
            u(
                -0.05 + 0.45 * t,
                0.40 + (0.05 + 0.14 * distorsion) * (t * TAU * 1.5 + fase).sin(),
            )
        });
    malla.line(&boca, g, con_alfa(ink, al(255.0)))?;

    // Mano en la barbilla.
    let mano = u(0.26, 0.95);
    let mr = (r * 0.32).floor();
    malla.circle(
        DrawMode::fill(),
        mano,
        mr,
        TOL,
        con_alfa(mezclar(piel, ink, 0.10), al(255.0)),
    )?;
    malla.circle(
        DrawMode::stroke((g - 1.0).max(2.0)),
        mano,
        mr,
        TOL,
        con_alfa(ink, al(255.0)),
    )?;
    for dx in [-0.12, 0.0, 0.12] {
        let (mx, my) = (0.26 * r + dx * r, 0.95 * r);
        malla.line(
            &[local(mx, my - r * 0.30), local(mx, my - r * 0.08)],
            2.0,
            con_alfa(ink, al(255.0)),
        )?;
    }

    // Burbujas de pensamiento.
    for (dx, dy, rel) in [(0.95, -1.05, 0.09), (1.15, -1.32, 0.13)] {
        let burbuja = u(dx, dy);
        let br = (rel * r).floor().max(2.0);
        malla.circle(DrawMode::fill(), burbuja, br, TOL, con_alfa(blanco, al(235.0)))?;
        malla.circle(DrawMode::stroke(2.0), burbuja, br, TOL, con_alfa(ink, al(255.0)))?;
    }
    Ok(())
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
    let tension =
        (nivel.saturating_sub(NIVEL_AZUL) as f32 / NIVELES_TENSION_AZUL).clamp(0.0, 1.0);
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
        let pts = contorno_organico(Vec2::new(cx, cy), radio, tiempo * 0.3, f * 1.7, 28, 0.12, 0.06);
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
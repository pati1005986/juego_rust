//! Escena final «Al fin» (migrada de `alfin.py`): el personaje cruza un vacío
//! negro, se desintegra y despierta.
//!
//! Estilo pixel art: toda la escena se dibuja en una resolución baja (cada
//! "píxel" mide `PIXEL` píxeles reales), con paleta reducida, bordes duros y
//! animaciones a pocos cuadros por segundo, y luego se amplía sin suavizado.
//!
//! Línea de tiempo:
//!   1. El personaje camina cansado hacia la derecha entre espirales (parallax).
//!   2. Poco a poco el mundo se frena y el personaje se desintegra píxel a
//!      píxel en motas de polvo que flotan hacia arriba.
//!   3. El polvo se reúne y forma la silueta de un hombre tumbado.
//!   4. La silueta despierta: respira, intenta incorporarse, se deja caer, y al
//!      final se sienta, se frota la cara y abre los ojos. Sale un resplandor
//!      de amanecer a su espalda.
//!
//! Cómo está hecho: el fotograma se pinta por software en un búfer RGB de
//! `ANCHO/PIXEL x ALTO/PIXEL` (lo que en Python era la `Surface` pequeña), se
//! sube como una `Image` de ggez y se dibuja ampliada con muestreo
//! `nearest`. No hace falta ninguna textura ni shader.
//!
//! Uso (igual que antes):
//!
//! ```ignore
//! despertar::dibujar(ctx, &mut lienzo, tiempo)?;          // tiempo en segundos
//! if tiempo >= despertar::DURACION_ANIMACION { /* fin */ }
//! ```
//!
//! Diferencias respecto a `alfin.py`:
//!   * El personaje se dibuja aquí mismo (bloques de 4 px, la misma anatomía
//!     que el resto de animaciones) porque `PersonajeHumanoide` es de Python.
//!     Su color se cambia con [`dibujar_con_color`].
//!   * El sonido NO está migrado: este archivo solo dibuja. Los instantes de
//!     los efectos siguen siendo los de la línea de tiempo de abajo
//!     (`INICIO_*`, `FRENADO_*`) por si quieres dispararlos desde tu módulo de
//!     audio.

use crate::game::{ALTO, ANCHO};
use ggez::graphics::{Canvas, DrawParam, Image, ImageFormat, Sampler};
use ggez::{Context, GameResult};
use std::f32::consts::{PI, TAU};

type Rgb = [u8; 3];

/// Duración total de la escena, en segundos.
pub const DURACION_ANIMACION: f32 = 14.5;

// --- Línea de tiempo (segundos) ------------------------------------------
pub const INICIO_DESINTEGRA: f32 = 3.2; // empieza a desintegrarse el personaje
pub const DURACION_DESINTEGRA: f32 = 3.4; // tiempo en que se pierden todos sus píxeles
pub const INICIO_SILUETA: f32 = 6.4; // el polvo empieza a formar la silueta
pub const DURACION_SILUETA: f32 = 2.4; // tiempo en que se completa la silueta
pub const INICIO_DESPERTAR: f32 = 8.8; // empieza a moverse
pub const DURACION_DESPERTAR: f32 = 5.0; // hasta quedar sentado con los ojos abiertos
pub const FRENADO_INICIO: f32 = 3.0; // el mundo empieza a frenarse
pub const FRENADO_DURACION: f32 = 3.2;
const FRENADO_FUERZA: f32 = 0.85; // 0 = no frena, 1 = se detiene del todo
const VIDA_PARTICULA: f32 = 1.2; // segundos que vive cada mota de polvo

// --- Estilo pixel art ----------------------------------------------------
const PIXEL: i32 = 4; // tamaño de cada píxel (más alto = más grueso)
const NIVELES_COLOR: u32 = 6; // niveles por canal (menos = paleta más pobre)
const FPS_PERSONAJE: f32 = 12.0; // cuadros por segundo de la animación del personaje
const FPS_GIRO: f32 = 10.0; // cuadros por segundo del giro de las espirales

// --- Personaje cansado ---------------------------------------------------
const COLOR_PERSONAJE: Rgb = [90, 170, 255];
const VELOCIDAD_PASO: f32 = 4.2; // ritmo de pasos (más bajo = más lento)
const AMPLITUD_PASO: f32 = 0.45; // zancada corta
const INCLINACION: f32 = 5.0; // cuerpo encorvado hacia delante
const OPACIDAD_GRIS: f32 = 120.0; // cuánto se "apaga" el color (0-255)
const ESCALA_ALTURA: f32 = 0.46; // alto del lienzo del personaje respecto a la pantalla
const ESCALA_CUERPO: f32 = 1.6; // tamaño del dibujo del personaje dentro de su lienzo
const POSICION_X: f32 = 0.36; // posición horizontal del personaje (fracción)
const POSICION_SILUETA: f32 = 0.50; // posición horizontal de la cadera de la silueta
const VELOCIDAD_FONDO: f32 = 70.0; // píxeles reales por segundo de la capa del personaje
const LIENZO_W: i32 = 140;
const LIENZO_H: i32 = 180;
const PIES_Y: i32 = 150; // fila de los pies dentro del lienzo

// --- Integración con el entorno -----------------------------------------
const LUZ_BASE: f32 = 105.0; // brillo del personaje sin ninguna espiral cerca
const LUZ_MAXIMA: f32 = 115.0; // brillo extra cuando pasa junto a una espiral
const INTENSIDAD_REFLEJO: f32 = 70.0; // opacidad del reflejo en el suelo (0 = sin reflejo)

// --- Silueta ---------------------------------------------------------------
const ANGULO_SENTADO: f32 = 1.35; // inclinación del torso al sentarse (rad, 1.57 = recto)

/// Capa de espirales con parallax. Periodo y radio en píxeles reales, grosor
/// en píxeles pixel-art.
struct Capa {
    paralaje: f32,
    periodo: f32,
    radio: f32,
    brillo: f32,
    grosor: i32,
    giro: f32,
    y_min: f32,
    y_rango: f32,
    glow: bool,
}

const CAPA_LEJANA: Capa = Capa { paralaje: 0.25, periodo: 260.0, radio: 38.0, brillo: 70.0, grosor: 1, giro: 0.20, y_min: 0.18, y_rango: 0.55, glow: false };
const CAPA_MEDIA: Capa = Capa { paralaje: 0.50, periodo: 380.0, radio: 70.0, brillo: 135.0, grosor: 1, giro: -0.30, y_min: 0.15, y_rango: 0.55, glow: true };
const CAPA_CERCANA: Capa = Capa { paralaje: 1.00, periodo: 640.0, radio: 105.0, brillo: 215.0, grosor: 1, giro: 0.45, y_min: 0.20, y_rango: 0.45, glow: true };
const CAPA_PRIMER_PLANO: Capa = Capa { paralaje: 1.60, periodo: 1000.0, radio: 200.0, brillo: 38.0, grosor: 3, giro: -0.25, y_min: 0.10, y_rango: 0.65, glow: false };

// ---------------------------------------------------------------------------
// Superficies de píxeles y primitivas de dibujo
// ---------------------------------------------------------------------------

/// Algo donde se puede poner un píxel (con recorte automático).
trait Pintable {
    type C: Copy;
    fn poner(&mut self, x: i32, y: i32, c: Self::C);
}

/// Pantalla de baja resolución (RGB opaco).
struct Pantalla {
    w: i32,
    h: i32,
    px: Vec<Rgb>,
}

impl Pantalla {
    fn nueva(w: i32, h: i32) -> Self {
        Self { w, h, px: vec![[0; 3]; (w * h).max(0) as usize] }
    }

    fn indice(&self, x: i32, y: i32) -> Option<usize> {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            Some((y * self.w + x) as usize)
        } else {
            None
        }
    }

    /// Mezcla `c` con opacidad `a` (0..1) sobre lo que ya hay.
    fn mezclar(&mut self, x: i32, y: i32, c: Rgb, a: f32) {
        if a <= 0.0 {
            return;
        }
        if let Some(i) = self.indice(x, y) {
            let a = a.min(1.0);
            let p = &mut self.px[i];
            for k in 0..3 {
                p[k] = (p[k] as f32 + (c[k] as f32 - p[k] as f32) * a).round() as u8;
            }
        }
    }

    /// Se queda con el más claro de cada canal (motas de polvo).
    fn aclarar(&mut self, x: i32, y: i32, c: Rgb) {
        if let Some(i) = self.indice(x, y) {
            let p = &mut self.px[i];
            for k in 0..3 {
                p[k] = p[k].max(c[k]);
            }
        }
    }
}

impl Pintable for Pantalla {
    type C = Rgb;
    fn poner(&mut self, x: i32, y: i32, c: Rgb) {
        if let Some(i) = self.indice(x, y) {
            self.px[i] = c;
        }
    }
}

/// Figura con transparencia (el "lienzo" del personaje y de la silueta).
#[derive(Clone)]
struct Sprite {
    w: i32,
    h: i32,
    px: Vec<[u8; 4]>,
}

impl Sprite {
    fn nuevo(w: i32, h: i32) -> Self {
        let (w, h) = (w.max(1), h.max(1));
        Self { w, h, px: vec![[0; 4]; (w * h) as usize] }
    }

    fn en(&self, x: i32, y: i32) -> [u8; 4] {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.px[(y * self.w + x) as usize]
        } else {
            [0; 4]
        }
    }

    fn opaco(&self, x: i32, y: i32, umbral: u8) -> bool {
        self.en(x, y)[3] > umbral
    }

    /// Pega el sprite en `p` con su alfa por píxel.
    fn pegar(&self, p: &mut Pantalla, x0: i32, y0: i32) {
        for y in 0..self.h {
            for x in 0..self.w {
                let c = self.px[(y * self.w + x) as usize];
                if c[3] > 0 {
                    p.mezclar(x0 + x, y0 + y, [c[0], c[1], c[2]], c[3] as f32 / 255.0);
                }
            }
        }
    }
}

impl Pintable for Sprite {
    type C = [u8; 4];
    fn poner(&mut self, x: i32, y: i32, c: [u8; 4]) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.px[(y * self.w + x) as usize] = c;
        }
    }
}

/// Línea de Bresenham con pincel cuadrado de `grosor` píxeles.
fn linea<L: Pintable>(l: &mut L, a: (i32, i32), b: (i32, i32), grosor: i32, c: L::C) {
    let grosor = grosor.max(1);
    let (x0, y0, x1, y1) = (a.0, a.1, b.0, b.1);
    let dx = (x1 - x0).abs();
    let dy = -(y1 - y0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let sy = if y0 < y1 { 1 } else { -1 };
    let (mut x, mut y, mut err) = (x0, y0, dx + dy);
    let ini = -(grosor - 1) / 2;
    loop {
        for oy in 0..grosor {
            for ox in 0..grosor {
                l.poner(x + ini + ox, y + ini + oy, c);
            }
        }
        if x == x1 && y == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
    }
}

fn rect_lleno<L: Pintable>(l: &mut L, x: i32, y: i32, w: i32, h: i32, c: L::C) {
    for j in 0..h.max(0) {
        for i in 0..w.max(0) {
            l.poner(x + i, y + j, c);
        }
    }
}

fn circulo_lleno<L: Pintable>(l: &mut L, cx: i32, cy: i32, r: i32, c: L::C) {
    for j in -r..=r {
        for i in -r..=r {
            if i * i + j * j <= r * r {
                l.poner(cx + i, cy + j, c);
            }
        }
    }
}

fn redondear(p: (f32, f32)) -> (i32, i32) {
    (p.0.round() as i32, p.1.round() as i32)
}

// ---------------------------------------------------------------------------
// Utilidades
// ---------------------------------------------------------------------------

/// Suavizado 0..1 (smoothstep) con recorte.
fn suave(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Tiempo "del mundo": avanza normal y se frena mientras el personaje se apaga.
fn tiempo_fondo(t: f32) -> f32 {
    let (a, b, k) = (FRENADO_INICIO, FRENADO_DURACION, FRENADO_FUERZA);
    if t <= a {
        return t;
    }
    let x = ((t - a) / b).min(1.0);
    let integral = b * (x.powi(3) - x.powi(4) / 2.0) + (t - a - b).max(0.0);
    t - k * integral
}

/// Aleatorio determinista 0..1 por píxel (sustituye al `RandomState` de numpy).
fn azar(x: i32, y: i32, semilla: u32, k: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1)
        ^ (y as u32).wrapping_mul(0x85EB_CA6B)
        ^ semilla.wrapping_mul(0xC2B2_AE35)
        ^ k.wrapping_mul(0x27D4_EB2F);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h >> 8) as f32 / 16_777_216.0
}

fn tono(c: Rgb, f: f32) -> Rgb {
    [
        (c[0] as f32 * f).clamp(0.0, 255.0) as u8,
        (c[1] as f32 * f).clamp(0.0, 255.0) as u8,
        (c[2] as f32 * f).clamp(0.0, 255.0) as u8,
    ]
}

fn con_alfa(c: Rgb) -> [u8; 4] {
    [c[0], c[1], c[2], 255]
}

// ---------------------------------------------------------------------------
// Resplandores, viñeta y reflejos
// ---------------------------------------------------------------------------

/// Opacidad (0..1) del círculo de luz en anillos escalonados a distancia `d`
/// del centro: gana el anillo más pequeño que cubre el punto.
fn glow_alfa(radio: i32, d: f32) -> f32 {
    let rf = radio as f32;
    if d > rf {
        return 0.0;
    }
    let k = ((rf - d) / 2.0).floor();
    let r = rf - 2.0 * k;
    if r < 1.0 {
        return 0.0;
    }
    (70.0 * (1.0 - r / rf).powi(2)).floor() / 255.0
}

/// Pinta un resplandor de `radio` con su esquina en (`x0`, `y0`).
fn resplandor(p: &mut Pantalla, x0: i32, y0: i32, radio: i32, color: Rgb, alfa_total: f32) {
    for j in 0..radio * 2 {
        for i in 0..radio * 2 {
            let (dx, dy) = ((i - radio) as f32, (j - radio) as f32);
            let a = glow_alfa(radio, (dx * dx + dy * dy).sqrt()) * alfa_total;
            if a > 0.0 {
                p.mezclar(x0 + i, y0 + j, color, a);
            }
        }
    }
}

fn vineta(p: &mut Pantalla) {
    let (w, h) = (p.w, p.h);
    let pasos = 14;
    let grosor = (w / (pasos * 2)).max(1);
    let mut alfa = vec![0u8; (w * h) as usize];
    for i in 0..pasos {
        let a = (150.0 * (1.0 - i as f32 / pasos as f32).powi(2)) as u8;
        let (dw, dh) = (i * w / (pasos * 2), i * h / (pasos * 2));
        let (rx, ry, rw, rh) = (dw / 2, dh / 2, w - dw, h - dh);
        for y in ry..ry + rh {
            for x in rx..rx + rw {
                let borde = x < rx + grosor || x >= rx + rw - grosor || y < ry + grosor || y >= ry + rh - grosor;
                if borde && x >= 0 && y >= 0 && x < w && y < h {
                    alfa[(y * w + x) as usize] = a;
                }
            }
        }
    }
    for y in 0..h {
        for x in 0..w {
            let a = alfa[(y * w + x) as usize];
            if a > 0 {
                p.mezclar(x, y, [0, 0, 0], a as f32 / 255.0);
            }
        }
    }
}

/// Reproduce, volteadas hacia abajo, `n` filas de `spr` (la primera, `src_y0`,
/// justo bajo el suelo) con un degradado de opacidad.
fn reflejo(p: &mut Pantalla, spr: &Sprite, left: i32, top_dest: i32, src_y0: i32, n: i32) {
    if INTENSIDAD_REFLEJO <= 0.0 || n <= 0 {
        return;
    }
    let den = (n - 1).max(1) as f32;
    for j in 0..n {
        let sy = src_y0 - j;
        if sy < 0 {
            break;
        }
        let t = j as f32 / den;
        let ga = (INTENSIDAD_REFLEJO * (1.0 - t).powf(1.6)).floor() / 255.0;
        for x in 0..spr.w {
            let c = spr.px[(sy * spr.w + x) as usize];
            if c[3] > 0 {
                p.mezclar(left + x, top_dest + j, [c[0], c[1], c[2]], c[3] as f32 / 255.0 * ga);
            }
        }
    }
}

/// Resplandor aplastado bajo los pies: da peso a lo que pisa el suelo invisible.
fn charco_de_luz(p: &mut Pantalla, centro_x: i32, pie_y: i32, escala: f32, luz: f32, intensidad: f32) {
    let ancho_luz = ((300.0 * escala) as i32).max(4);
    let alto_luz = ((46.0 * escala) as i32).max(2);
    let alfa = (((70.0 + 150.0 * luz) * intensidad.max(0.0)) as i32).clamp(0, 255) as f32 / 255.0;
    let (x0, y0) = (centro_x - ancho_luz / 2, pie_y - alto_luz / 2);
    for j in 0..alto_luz {
        for i in 0..ancho_luz {
            let sx = (i * 60 / ancho_luz) as f32 - 30.0;
            let sy = (j * 60 / alto_luz) as f32 - 30.0;
            let a = glow_alfa(30, (sx * sx + sy * sy).sqrt()) * alfa;
            if a > 0.0 {
                p.mezclar(x0 + i, y0 + j, [255, 255, 255], a);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Espirales con parallax
// ---------------------------------------------------------------------------

struct Espiral {
    cx: f32,
    cy: f32,
    radio: f32,
    numero: i32,
}

/// Espirales visibles de una capa.
fn espirales(capa: &Capa, tiempo: f32, ancho: i32, alto: i32) -> Vec<Espiral> {
    let pix = PIXEL as f32;
    let periodo = capa.periodo / pix;
    let radio_base = capa.radio / pix;
    let desplazamiento = tiempo * VELOCIDAD_FONDO / pix * capa.paralaje;
    let primero = (desplazamiento / periodo).floor() as i32;
    let mut x = -(desplazamiento.rem_euclid(periodo)) - periodo;
    let mut indice = 0;
    let mut v = Vec::new();
    while x < ancho as f32 + periodo {
        let numero = primero + indice - 1;
        let n = numero as f32;
        v.push(Espiral {
            cx: x + periodo * 0.5,
            cy: alto as f32 * (capa.y_min + capa.y_rango * (n * 0.618_033).rem_euclid(1.0)),
            radio: radio_base * (0.75 + 0.5 * (n * 0.37).rem_euclid(1.0)),
            numero,
        });
        x += periodo;
        indice += 1;
    }
    v
}

fn dibujar_espiral(p: &mut Pantalla, centro: (f32, f32), radio: f32, brillo: f32, grosor: i32, angulo0: f32) {
    let (vueltas, pasos) = (3.0, 60);
    let b = brillo.clamp(0.0, 255.0) as u8;
    let mut previo: Option<(i32, i32)> = None;
    for i in 0..=pasos {
        let ang = angulo0 + i as f32 * TAU * vueltas / pasos as f32;
        let dist = radio * i as f32 / pasos as f32;
        let pt = ((centro.0 + ang.cos() * dist) as i32, (centro.1 + ang.sin() * dist) as i32);
        if let Some(a) = previo {
            linea(p, a, pt, grosor, [b, b, b]);
        }
        previo = Some(pt);
    }
}

fn pulso_de(tiempo: f32, numero: i32) -> f32 {
    0.8 + 0.2 * (tiempo * 1.6 + numero as f32).sin()
}

fn dibujar_capa(p: &mut Pantalla, capa: &Capa, tiempo: f32, t_giro: f32, progreso: f32) {
    for e in espirales(capa, tiempo, p.w, p.h) {
        let pulso = pulso_de(tiempo, e.numero);
        let brillo = capa.brillo * pulso * (0.85 + 0.15 * progreso);
        let sentido = if e.numero.rem_euclid(2) == 0 { 1.0 } else { -1.0 };
        let angulo0 = t_giro * capa.giro * sentido + e.numero as f32;
        if capa.glow {
            let r_glow = (((e.radio * 1.8) as i32) / 4 * 4).max(8);
            let alfa = ((255.0 * pulso * capa.brillo / 215.0) as i32).clamp(0, 255) as f32 / 255.0;
            resplandor(p, e.cx as i32 - r_glow, e.cy as i32 - r_glow, r_glow, [255, 255, 255], alfa);
        }
        dibujar_espiral(p, (e.cx, e.cy), e.radio, brillo, capa.grosor, angulo0);
    }
}

/// Vacío negro con espirales blancas (lejanas, medias y cercanas).
fn dibujar_fondo(p: &mut Pantalla, tiempo: f32, t_giro: f32) {
    p.px.iter_mut().for_each(|c| *c = [0, 0, 0]);
    let progreso = (tiempo / DURACION_ANIMACION).clamp(0.0, 1.0);
    for capa in [&CAPA_LEJANA, &CAPA_MEDIA, &CAPA_CERCANA] {
        dibujar_capa(p, capa, tiempo, t_giro, progreso);
    }
}

/// Cuánta luz de espirales llega a la posición `x` (0..1).
fn luz_en(x: f32, tiempo: f32, ancho: i32, alto: i32) -> f32 {
    let mut luz = 0.0;
    for capa in [&CAPA_MEDIA, &CAPA_CERCANA] {
        for e in espirales(capa, tiempo, ancho, alto) {
            let cercania = (1.0 - (e.cx - x).abs() / (e.radio * 3.2)).max(0.0);
            luz += cercania * cercania * (capa.brillo / 215.0) * pulso_de(tiempo, e.numero);
        }
    }
    luz.min(1.0)
}

// ---------------------------------------------------------------------------
// Desintegración / materialización píxel a píxel
// ---------------------------------------------------------------------------

struct Mota {
    x: i32,
    y: i32,
    c: Rgb,
}

/// Quita (o devuelve) píxeles de `fig`, modificando su alfa en sitio, y
/// devuelve las motas de polvo (relativas a la figura).
///
/// Los píxeles de la izquierda y de arriba se sueltan antes, con algo de azar,
/// como ceniza arrastrada por el viento.
/// - `aparecer == false`: los píxeles se sueltan y flotan hacia arriba/derecha.
/// - `aparecer == true`: las motas caen desde arriba/izquierda y se posan.
fn disolver(fig: &mut Sprite, tiempo_rel: f32, duracion: f32, aparecer: bool, semilla: u32) -> Vec<Mota> {
    let (w, h) = (fig.w, fig.h);
    let mut umbral = vec![0.0f32; (w * h) as usize];
    let (mut mn, mut mx) = (f32::MAX, f32::MIN);
    for y in 0..h {
        for x in 0..w {
            let xs = if w > 1 { x as f32 / (w - 1) as f32 } else { 0.0 };
            let ys = if h > 1 { y as f32 / (h - 1) as f32 } else { 0.0 };
            let u = 0.5 * azar(x, y, semilla, 0) + 0.5 * (0.7 * xs + 0.3 * ys);
            umbral[(y * w + x) as usize] = u;
            mn = mn.min(u);
            mx = mx.max(u);
        }
    }
    let rango = (mx - mn).max(1e-6);

    let mut motas = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize;
            let d = tiempo_rel - (umbral[i] - mn) / rango * duracion;
            let (solido, flota) = if aparecer {
                (d >= 0.0, d < 0.0 && d > -VIDA_PARTICULA)
            } else {
                (d < 0.0, d >= 0.0 && d < VIDA_PARTICULA)
            };
            let c = fig.px[i];
            if !solido {
                fig.px[i][3] = 0;
            }
            if flota && c[3] > 0 {
                let vx = 5.0 + 14.0 * azar(x, y, semilla, 1);
                let mut vy = -(3.0 + 12.0 * azar(x, y, semilla, 2));
                if aparecer {
                    vy = -vy;
                }
                let brillo = 1.0 - d.abs() / VIDA_PARTICULA;
                let col = |k: usize| ((c[k] as f32 * 0.5 + 120.0) * brillo).clamp(0.0, 255.0) as u8;
                motas.push(Mota { x: x + (vx * d) as i32, y: y + (vy * d) as i32, c: [col(0), col(1), col(2)] });
            }
        }
    }
    motas
}

/// Pinta las motas de polvo (1 píxel cada una, con luz máxima).
fn dibujar_particulas(p: &mut Pantalla, motas: &[Mota], origen: (i32, i32)) {
    for m in motas {
        p.aclarar(m.x + origen.0, m.y + origen.1, m.c);
    }
}

// ---------------------------------------------------------------------------
// Personaje que camina cansado
// ---------------------------------------------------------------------------

/// Fase de la zancada. Cada múltiplo de pi es un pie tocando el suelo.
fn fase_paso(tiempo: f32) -> f32 {
    // Ritmo irregular: arrastra los pies y casi se detiene a ratos.
    tiempo * VELOCIDAD_PASO + 0.9 * (tiempo * 1.1).sin()
}

/// Bloque con contorno de 2 px (coordenadas locales: origen en el centro del
/// cuerpo, los pies en y = 35, hacia arriba es y negativa). `lean` inclina el
/// cuerpo hacia delante según la altura.
fn bloque_local(s: &mut Sprite, lean: f32, x: f32, y: f32, w: f32, h: f32, c: Rgb, contorno: Option<Rgb>) {
    let k = ESCALA_CUERPO;
    let mut pintar = |x: f32, y: f32, w: f32, h: f32, c: Rgb| {
        let sh = lean * ((35.0 - (y + h / 2.0)) / 88.0).max(0.0);
        let px = (LIENZO_W as f32 / 2.0 + (x + sh) * k).round() as i32;
        let py = (PIES_Y as f32 + (y - 35.0) * k).round() as i32;
        rect_lleno(s, px, py, (w * k).round().max(1.0) as i32, (h * k).round().max(1.0) as i32, con_alfa(c));
    };
    if let Some(ct) = contorno {
        pintar(x - 2.0, y - 2.0, w + 4.0, h + 4.0, ct);
    }
    pintar(x, y, w, h, c);
}

fn dibujar_caminante(s: &mut Sprite, tiempo: f32, fatiga: f32, base: Rgb) {
    let fase = fase_paso(tiempo);
    let paso = fase.sin();
    let amp = 1.0 - 0.45 * fatiga; // zancada que se acorta con el cansancio
    let _ = AMPLITUD_PASO; // la amplitud base queda fijada por las constantes de abajo
    let bob = paso.abs() * 1.2;
    let lean = INCLINACION + 3.0 * fatiga + 1.5 * (fase * 0.5).sin();

    let claro = tono(base, 1.45);
    let brillo = tono(base, 1.75);
    let oscuro = tono(base, 0.62);
    let muy_oscuro = tono(base, 0.35);
    let contorno = tono(base, 0.16);
    let blanco: Rgb = [245, 245, 245];

    let encorvado = 0.96 - 0.04 * fatiga; // cada vez más encorvado
    let alto_pierna = 24.0;
    let alto_torso = (26.0 * encorvado).round();
    let lado_cabeza = 26.0;
    let base_y = 35.0 - bob;
    let pierna_y = base_y - alto_pierna;
    let torso_y = pierna_y - alto_torso;
    // Cabeza caída, con un cabeceo lento.
    let cabeza_y = torso_y - lado_cabeza + 3.0 + 3.0 * fatiga + 1.2 * (fase * 0.5).sin();

    // Piernas: una se adelanta mientras la otra se levanta.
    let desfase = (paso * 7.0 * amp).round();
    for (lado, elevar) in [(-1.0_f32, paso.max(0.0) * 6.0 * amp), (1.0, (-paso).max(0.0) * 6.0 * amp)] {
        let alto = (alto_pierna - elevar).max(4.0).round();
        let x = if lado < 0.0 { -12.0 - desfase } else { 3.0 + desfase };
        bloque_local(s, lean, x, pierna_y, 9.0, alto, oscuro, Some(contorno));
        bloque_local(s, lean, x - 1.0, pierna_y + alto - 4.0, 13.0, 4.0, muy_oscuro, Some(contorno));
    }

    // Torso.
    bloque_local(s, lean, -14.0, torso_y, 28.0, alto_torso, base, Some(contorno));
    bloque_local(s, lean, 10.0, torso_y, 4.0, alto_torso, oscuro, None);
    bloque_local(s, lean, -14.0, torso_y + alto_torso - 4.0, 28.0, 4.0, muy_oscuro, None);

    // Brazos colgando que se balancean al revés que las piernas.
    let balanceo = (paso * 5.0 * amp).round();
    bloque_local(s, lean, -22.0 + balanceo, torso_y + 4.0, 7.0, 22.0, claro, Some(contorno));
    bloque_local(s, lean, 15.0 - balanceo, torso_y + 4.0, 7.0, 22.0, oscuro, Some(contorno));

    // Cabeza y pelo.
    bloque_local(s, lean, -lado_cabeza / 2.0, cabeza_y, lado_cabeza, lado_cabeza, claro, Some(contorno));
    bloque_local(s, lean, -lado_cabeza / 2.0 + 4.0, cabeza_y + 4.0, 8.0, 4.0, brillo, None);
    for (desp, alto) in [(-8.0_f32, 4.0_f32), (0.0, 8.0), (8.0, 4.0)] {
        let niveles = (alto / 4.0) as i32;
        for n in 0..niveles {
            bloque_local(s, lean, desp - 2.0, cabeza_y - (n + 1) as f32 * 4.0, 4.0, 4.0, contorno, None);
        }
    }

    // Cara agotada: ojos entrecerrados y boca entreabierta (jadeo).
    let ojo_y = cabeza_y + lado_cabeza * 0.46;
    for lado in [-1.0_f32, 1.0] {
        let ex = lado * lado_cabeza * 0.34 - 4.0;
        bloque_local(s, lean, ex, ojo_y, 8.0, 6.0, blanco, None);
        bloque_local(s, lean, ex + 2.0, ojo_y + 2.0, 4.0, 4.0, contorno, None);
        bloque_local(s, lean, ex - 1.0, ojo_y - 1.0, 10.0, 3.0, contorno, None); // párpado caído
    }
    let abre = 4.0 + 2.0 * (fase * 0.5).sin().abs();
    bloque_local(s, lean, -4.0, cabeza_y + lado_cabeza * 0.78, 8.0, abre, contorno, None);
}

/// Desatura el personaje y lo ilumina según la luz de las espirales.
fn apagar_color(s: &mut Sprite, luz: f32) {
    let gris = [95.0, 95.0, 105.0];
    let a = OPACIDAD_GRIS / 255.0;
    let v = LUZ_BASE + LUZ_MAXIMA * luz;
    let mult = [v / 255.0, v / 255.0, (v + 10.0).min(255.0) / 255.0];
    for p in s.px.iter_mut().filter(|p| p[3] > 127) {
        for k in 0..3 {
            let c = p[k] as f32 + (gris[k] - p[k] as f32) * a;
            p[k] = (c * mult[k]).clamp(0.0, 255.0) as u8;
        }
    }
}

/// Reduce `src` a `nw x nh` promediando cajas (como `smoothscale`).
fn escalar(src: &Sprite, nw: i32, nh: i32) -> Sprite {
    let mut d = Sprite::nuevo(nw, nh);
    let (sw, sh) = (src.w as f32, src.h as f32);
    for j in 0..d.h {
        let y0 = (j as f32 * sh / d.h as f32).floor() as i32;
        let y1 = (((j + 1) as f32 * sh / d.h as f32).ceil() as i32).max(y0 + 1).min(src.h);
        for i in 0..d.w {
            let x0 = (i as f32 * sw / d.w as f32).floor() as i32;
            let x1 = (((i + 1) as f32 * sw / d.w as f32).ceil() as i32).max(x0 + 1).min(src.w);
            let (mut r, mut g, mut b, mut a, mut n) = (0.0, 0.0, 0.0, 0.0, 0.0);
            for y in y0..y1 {
                for x in x0..x1 {
                    let p = src.en(x, y);
                    let al = p[3] as f32 / 255.0;
                    r += p[0] as f32 * al;
                    g += p[1] as f32 * al;
                    b += p[2] as f32 * al;
                    a += al;
                    n += 1.0;
                }
            }
            if a > 0.0 && n > 0.0 {
                d.px[(j * d.w + i) as usize] = [(r / a) as u8, (g / a) as u8, (b / a) as u8, (a / n * 255.0) as u8];
            }
        }
    }
    d
}

/// Quita el suavizado: cada píxel es opaco o transparente.
fn endurecer_bordes(f: &mut Sprite) {
    for p in f.px.iter_mut() {
        if p[3] > 110 {
            p[3] = 255;
        } else {
            *p = [0; 4];
        }
    }
}

/// Píxeles opacos que tocan uno transparente (el contorno de la figura).
fn contorno_de(s: &Sprite, umbral: u8) -> Vec<(i32, i32)> {
    let mut v = Vec::new();
    for y in 0..s.h {
        for x in 0..s.w {
            if s.opaco(x, y, umbral)
                && [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(dx, dy)| !s.opaco(x + dx, y + dy, umbral))
            {
                v.push((x, y));
            }
        }
    }
    v
}

/// Contorno de 1 píxel que se enciende cerca de una espiral.
fn luz_de_borde(f: &mut Sprite, luz: f32) {
    if luz < 0.15 {
        return;
    }
    let n = (110.0 + 145.0 * luz) as u8;
    for (x, y) in contorno_de(f, 110) {
        f.poner(x, y, [n, n, n, 255]);
    }
}

fn dibujar_sudor(p: &mut Pantalla, tiempo: f32, cabeza: (i32, i32), escala: f32) {
    for i in 0..3 {
        let ciclo = (tiempo * 0.9 + i as f32 * 0.33).rem_euclid(1.0);
        let x = (cabeza.0 as f32 + (10 + i * 4) as f32 * escala + (i as f32 * 2.0).sin() * 2.0) as i32;
        let y = (cabeza.1 as f32 + ciclo * 38.0 * escala) as i32;
        let t = 1.0 - ciclo;
        rect_lleno(p, x, y, 1, 2, [(150.0 * t) as u8, (170.0 * t) as u8, (190.0 * t) as u8]);
    }
}

/// Pequeñas nubes de vaho cuadradas por el jadeo.
fn dibujar_aliento(p: &mut Pantalla, tiempo: f32, boca: (i32, i32), escala: f32) {
    let ciclo = (tiempo * 0.7).rem_euclid(1.0);
    for i in 0..3 {
        let t = (ciclo + i as f32 * 0.25).rem_euclid(1.0);
        let lado = 2 + (t * 4.0) as i32;
        let a = 90.0 * (1.0 - t) / 255.0;
        let (x0, y0) = ((boca.0 as f32 + t * 34.0 * escala) as i32, (boca.1 as f32 - t * 12.0 * escala) as i32);
        for j in 0..lado {
            for k in 0..lado {
                p.mezclar(x0 + k, y0 + j, [170, 170, 185], a);
            }
        }
    }
}

/// El personaje camina cansado y luego se desintegra.
fn escena_personaje(p: &mut Pantalla, color: Rgb, tiempo: f32, t_personaje: f32, tiempo_mundo: f32, pie_y: i32) {
    let rel = tiempo - INICIO_DESINTEGRA;
    if rel > DURACION_DESINTEGRA + VIDA_PARTICULA {
        return; // ya no queda nada de él
    }
    let (ancho, alto) = (p.w, p.h);
    let centro_x = (ancho as f32 * POSICION_X) as i32;
    let luz = luz_en(centro_x as f32, tiempo_mundo, ancho, alto);
    let fatiga = (tiempo / INICIO_DESINTEGRA).min(1.0);

    let mut lienzo = Sprite::nuevo(LIENZO_W, LIENZO_H);
    dibujar_caminante(&mut lienzo, t_personaje, fatiga, color);
    apagar_color(&mut lienzo, luz);

    let escala = alto as f32 * ESCALA_ALTURA / lienzo.h as f32;
    let mut figura = escalar(
        &lienzo,
        ((lienzo.w as f32 * escala) as i32).max(1),
        ((lienzo.h as f32 * escala) as i32).max(1),
    );
    endurecer_bordes(&mut figura);
    luz_de_borde(&mut figura, luz);

    let left = centro_x - figura.w / 2;
    let top = pie_y - (PIES_Y as f32 * escala) as i32; // los pies están en y=150 del lienzo

    // Desintegración: la figura pierde píxeles y estos se convierten en polvo.
    let motas = if rel >= 0.0 { disolver(&mut figura, rel, DURACION_DESINTEGRA, false, 11) } else { Vec::new() };
    let vivo = 1.0 - suave(rel / (DURACION_DESINTEGRA + 0.5));

    // Resplandor bajo los pies y reflejo en el suelo invisible.
    charco_de_luz(p, centro_x, pie_y, escala, luz, vivo);
    let n_refl = figura.h - (figura.h - (PIES_Y as f32 * escala) as i32);
    reflejo(p, &figura, left, pie_y, n_refl - 1, n_refl);

    // Sombra de contacto bajo los pies.
    let (sw, sh) = (((90.0 * escala) as i32).max(4), ((14.0 * escala) as i32).max(2));
    for j in 0..sh {
        for i in 0..sw {
            let (dx, dy) = ((i as f32 + 0.5) / sw as f32 * 2.0 - 1.0, (j as f32 + 0.5) / sh as f32 * 2.0 - 1.0);
            if dx * dx + dy * dy <= 1.0 {
                p.mezclar(centro_x - sw / 2 + i, pie_y - sh / 2 + j, [0, 0, 0], 170.0 * vivo / 255.0);
            }
        }
    }

    figura.pegar(p, left, top);
    dibujar_particulas(p, &motas, (left, top));

    // Detalles de cansancio (cabeza aprox. en el tercio superior del lienzo).
    if tiempo < INICIO_DESINTEGRA {
        let cabeza = (centro_x, top + (32.0 * escala) as i32);
        dibujar_sudor(p, t_personaje, cabeza, escala);
        dibujar_aliento(p, t_personaje, (centro_x + (14.0 * escala) as i32, cabeza.1 + (10.0 * escala) as i32), escala);
    }
}

// ---------------------------------------------------------------------------
// Silueta de un hombre despertando
// ---------------------------------------------------------------------------

/// Cuánto se ha incorporado (0 tumbado, 1 sentado) según el progreso `t`.
fn elevacion(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.16 {
        return 0.0; // respira dormido
    }
    if t < 0.34 {
        return 0.20 * ((t - 0.16) / 0.18 * PI).sin(); // primer intento: se alza un poco...
    }
    if t < 0.46 {
        return 0.0; // ...y se deja caer
    }
    let x = (t - 0.46) / 0.54; // se incorpora de verdad
    suave(x) + 0.05 * (x * PI).sin()
}

/// Punto a `largo` de `origen` en la dirección `angulo` (y hacia arriba).
fn punto(origen: (f32, f32), angulo: f32, largo: f32) -> (f32, f32) {
    (origen.0 + angulo.cos() * largo, origen.1 - angulo.sin() * largo)
}

fn linea_f(s: &mut Sprite, color: [u8; 4], a: (f32, f32), b: (f32, f32), grosor: i32) {
    linea(s, redondear(a), redondear(b), grosor, color);
}

/// Hombre visto de lado: `t = 0` tumbado boca arriba, `t = 1` sentado.
///
/// Devuelve (sprite, (x_cadera, y_suelo)) en coordenadas del sprite. Se ve
/// oscuro con un contorno claro (luz de borde), como una silueta.
fn silueta(alto: i32, t: f32, tiempo: f32, luz: f32, alba: f32) -> (Sprite, (i32, i32)) {
    let altof = alto as f32;
    let (ancho_s, alto_s) = ((altof * 0.95) as i32, (altof * 0.52) as i32);
    let mut s = Sprite::nuevo(ancho_s, alto_s);
    let suelo = alto_s - 2;

    let grosor_torso = ((altof * 0.05) as i32).max(3);
    let grosor_miembro = ((altof * 0.028) as i32).max(2);
    let radio_cabeza = ((altof * 0.036) as i32).max(3);
    let (largo_torso, largo_muslo, largo_pierna) = (altof * 0.15, altof * 0.10, altof * 0.10);
    let (largo_brazo, largo_antebrazo) = (altof * 0.07, altof * 0.07);

    let cadera = ((ancho_s as f32 * 0.40).floor(), (suelo - grosor_torso / 2 - 1) as f32);
    let e = elevacion(t);
    let ec = e.clamp(0.0, 1.0);
    let respiracion = 0.03 * (tiempo * 2.4).sin() * (1.0 - ec);
    let a = PI - (PI - ANGULO_SENTADO) * e + respiracion;
    let hombro = punto(cadera, a, largo_torso);

    let v = (70.0 + 50.0 * luz + 25.0 * alba) as i32;
    let c8 = |x: i32| x.clamp(0, 255) as u8;
    let claro = [c8(v), c8(v + 3), c8(v + 14), 255];
    let oscuro = [c8(v - 28), c8(v - 25), c8(v - 12), 255];
    let limite_pie = (suelo - grosor_miembro / 2 - 1) as f32;

    // Piernas extendidas hacia la derecha; las rodillas se flexionan al incorporarse.
    let flex = (ec * PI).sin();
    let muslo_a = 0.06 + 0.32 * flex + 0.12 * ec;
    let pierna_a = -(0.05 + 0.18 * flex + 0.12 * ec);
    let pierna = |s: &mut Sprite, extra: f32, color: [u8; 4]| {
        let rodilla = punto(cadera, muslo_a + extra, largo_muslo);
        let mut pie = punto(rodilla, pierna_a + extra, largo_pierna);
        pie.1 = pie.1.min(limite_pie);
        linea_f(s, color, cadera, rodilla, grosor_miembro);
        linea_f(s, color, rodilla, pie, grosor_miembro);
    };

    // Brazo de apoyo: tumbado junto al cuerpo, luego se apoya hacia atrás.
    let u1 = -2.3 * ec;
    let f1 = -0.12 - 1.5 * ec;
    let codo = punto(hombro, u1, largo_brazo);
    let mano = punto(codo, f1, largo_antebrazo);

    // Brazo que se frota la cara al final.
    let g = suave((t - 0.72) / 0.2);
    let u2 = u1 * (1.0 - g) + 0.55 * g;
    let f2 = f1 * (1.0 - g) + (1.75 + 0.18 * (tiempo * 14.0).sin()) * g;
    let codo2 = punto(hombro, u2, largo_brazo);
    let mano2 = punto(codo2, f2, largo_antebrazo);

    pierna(&mut s, 0.07, oscuro);
    linea_f(&mut s, oscuro, hombro, codo, grosor_miembro);
    linea_f(&mut s, oscuro, codo, mano, grosor_miembro);
    linea_f(&mut s, claro, cadera, hombro, grosor_torso);
    circulo_lleno(&mut s, cadera.0 as i32, cadera.1 as i32, grosor_torso / 2 + 1, claro);
    pierna(&mut s, 0.0, claro);

    // Cabeza: algo caída hacia delante al sentarse, apoyada en el suelo al tumbarse.
    let ah = a - 0.22 * ec;
    let mut centro = punto(hombro, ah, (radio_cabeza + 1) as f32);
    centro.1 -= ((radio_cabeza - grosor_torso / 2 - 1).max(0)) as f32 * (1.0 - ec);
    let (ccx, ccy) = redondear(centro);
    circulo_lleno(&mut s, ccx, ccy, radio_cabeza, claro);

    linea_f(&mut s, claro, hombro, codo2, grosor_miembro);
    linea_f(&mut s, claro, codo2, mano2, grosor_miembro);

    // Contorno claro de 1 píxel: lo que lo separa del vacío negro.
    let borde = (150.0 + 70.0 * luz.max(alba)).min(255.0) as u8;
    for (x, y) in contorno_de(&s, 40) {
        s.poner(x, y, [borde, borde, borde.saturating_add(10), 255]);
    }

    // Abre los ojos: un destello al final.
    if suave((t - 0.86) / 0.1) > 0.5 {
        let ex = (centro.0 + radio_cabeza as f32 * 0.45) as i32;
        let ey = (centro.1 - radio_cabeza as f32 * 0.2) as i32;
        rect_lleno(&mut s, ex, ey, 2, 1, [240, 240, 250, 255]);
    }
    (s, (cadera.0 as i32, suelo))
}

/// El polvo se reúne y forma un hombre que va despertando.
fn escena_silueta(p: &mut Pantalla, tiempo: f32, t_cuadro: f32, tiempo_mundo: f32, pie_y: i32) {
    let rel = tiempo - INICIO_SILUETA;
    if rel < -VIDA_PARTICULA {
        return;
    }
    let (ancho, alto) = (p.w, p.h);
    let centro_x = (ancho as f32 * POSICION_SILUETA) as i32;
    let luz = luz_en(centro_x as f32, tiempo_mundo, ancho, alto);
    let escala_ref = alto as f32 * ESCALA_ALTURA / LIENZO_H as f32;
    let t_despertar = (t_cuadro - INICIO_DESPERTAR) / DURACION_DESPERTAR;
    let alba = suave((t_despertar - 0.30) / 0.70);

    // Amanecer: un resplandor cálido que crece detrás de él.
    if alba > 0.0 {
        let radio = (alto as f32 * 0.55) as i32 / 2 * 2;
        let origen = (centro_x - radio, pie_y - (alto as f32 * 0.12) as i32 - radio);
        for _ in 0..2 {
            resplandor(p, origen.0, origen.1, radio, [255, 240, 215], alba);
        }
    }

    charco_de_luz(p, centro_x, pie_y, escala_ref, luz, suave(rel / DURACION_SILUETA));

    let (mut sil, (hx, suelo)) = silueta(alto, t_despertar, t_cuadro, luz, alba);
    let motas = if rel < DURACION_SILUETA { disolver(&mut sil, rel, DURACION_SILUETA, true, 23) } else { Vec::new() };

    let pos = (centro_x - hx, pie_y - suelo);
    // Reflejo de la silueta en el suelo invisible.
    let n = suelo.min((alto as f32 * 0.25) as i32);
    reflejo(p, &sil, pos.0, pos.1 + suelo, suelo - 1, n);
    sil.pegar(p, pos.0, pos.1);
    dibujar_particulas(p, &motas, pos);
}

// ---------------------------------------------------------------------------
// Escena completa
// ---------------------------------------------------------------------------

/// Reduce la paleta a unos pocos niveles por canal (look pixel art).
fn posterizar(p: &mut Pantalla, niveles: u32) {
    if niveles < 2 {
        return;
    }
    let n1 = niveles - 1;
    for c in p.px.iter_mut() {
        for k in 0..3 {
            let q = (c[k] as u32 * n1 + 127) / 255;
            c[k] = (q * 255 / n1) as u8;
        }
    }
}

/// Compone el fotograma completo en la pantalla de baja resolución.
fn componer(tiempo: f32, ancho: i32, alto: i32, color: Rgb) -> Pantalla {
    let tiempo = tiempo.max(0.0);
    let mut p = Pantalla::nueva(ancho, alto);

    // El mundo se frena mientras el personaje se apaga (y con él sus pasos).
    let tiempo_mundo = tiempo_fondo(tiempo);

    // Animaciones a pocos cuadros por segundo: sensación de sprite animado.
    let t_personaje = (tiempo_mundo * FPS_PERSONAJE).floor() / FPS_PERSONAJE;
    let t_cuadro = (tiempo * FPS_PERSONAJE).floor() / FPS_PERSONAJE;
    let t_giro = (tiempo * FPS_GIRO).floor() / FPS_GIRO;

    let suelo_y = (alto as f32 * 0.74) as i32;
    let pie_y = suelo_y + (alto as f32 * 0.07) as i32;
    dibujar_fondo(&mut p, tiempo_mundo, t_giro);

    escena_personaje(&mut p, color, tiempo, t_personaje, tiempo_mundo, pie_y);
    escena_silueta(&mut p, tiempo, t_cuadro, tiempo_mundo, pie_y);

    // Espirales enormes y apagadas que pasan por delante de la escena.
    let progreso = (tiempo_mundo / DURACION_ANIMACION).clamp(0.0, 1.0);
    dibujar_capa(&mut p, &CAPA_PRIMER_PLANO, tiempo_mundo, t_giro, progreso);

    // Viñeta y fundido de entrada.
    vineta(&mut p);
    if tiempo < 0.8 {
        let a = 1.0 - tiempo / 0.8;
        for y in 0..alto {
            for x in 0..ancho {
                p.mezclar(x, y, [0, 0, 0], a);
            }
        }
    }

    posterizar(&mut p, NIVELES_COLOR);
    p
}

/// Dibuja la escena: camina, se desintegra y despierta como silueta.
/// `tiempo` son los segundos desde que empezó la animación.
pub fn dibujar(ctx: &mut Context, lienzo: &mut Canvas, tiempo: f32) -> GameResult {
    dibujar_con_color(ctx, lienzo, tiempo, COLOR_PERSONAJE)
}

/// Igual que [`dibujar`], con el color del personaje (RGB, 0-255).
pub fn dibujar_con_color(ctx: &mut Context, lienzo: &mut Canvas, tiempo: f32, color: [u8; 3]) -> GameResult {
    // Resolución baja (redondeo hacia arriba).
    let ancho = (ANCHO as i32 + PIXEL - 1) / PIXEL;
    let alto = (ALTO as i32 + PIXEL - 1) / PIXEL;
    let pantalla = componer(tiempo, ancho, alto, color);

    let mut bytes = Vec::with_capacity(pantalla.px.len() * 4);
    for c in &pantalla.px {
        bytes.extend_from_slice(&[c[0], c[1], c[2], 255]);
    }
    let imagen = Image::from_pixels(ctx, &bytes, ImageFormat::Rgba8UnormSrgb, ancho as u32, alto as u32);

    // Ampliación sin suavizado: píxeles grandes y nítidos.
    lienzo.set_sampler(Sampler::nearest_clamp());
    lienzo.draw(&imagen, DrawParam::new().scale([PIXEL as f32, PIXEL as f32]));
    lienzo.set_default_sampler();
    Ok(())
}

// ---------------------------------------------------------------------------
// Pruebas
// ---------------------------------------------------------------------------

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_mundo_se_frena_pero_nunca_retrocede() {
        let mut previo = 0.0;
        let mut t = 0.0;
        while t < DURACION_ANIMACION {
            let m = tiempo_fondo(t);
            assert!(m >= previo - 1e-4, "t = {t}");
            previo = m;
            t += 0.05;
        }
        assert!(tiempo_fondo(FRENADO_INICIO - 0.1) < FRENADO_INICIO);
    }

    #[test]
    fn todos_los_fotogramas_se_componen_sin_fallar() {
        let (w, h) = ((960 + PIXEL - 1) / PIXEL, (720 + PIXEL - 1) / PIXEL);
        let mut t = 0.0;
        while t <= DURACION_ANIMACION + 0.5 {
            let p = componer(t, w, h, COLOR_PERSONAJE);
            assert_eq!(p.px.len(), (w * h) as usize);
            t += 0.2;
        }
    }

    #[test]
    fn el_personaje_desaparece_y_la_silueta_aparece() {
        let (w, h) = (240, 180);
        let fin_personaje = INICIO_DESINTEGRA + DURACION_DESINTEGRA + VIDA_PARTICULA + 0.1;
        // Con la figura ya disuelta la escena del personaje no pinta nada.
        let mut p = Pantalla::nueva(w, h);
        escena_personaje(&mut p, COLOR_PERSONAJE, fin_personaje, 0.0, 0.0, 135);
        assert!(p.px.iter().all(|c| *c == [0, 0, 0]));
        // La silueta sentada tiene píxeles opacos.
        let (s, _) = silueta(h, 1.0, 12.0, 0.0, 1.0);
        assert!(s.px.iter().any(|c| c[3] > 0));
    }

    #[test]
    fn la_desintegracion_no_deja_motas_antes_de_empezar() {
        let mut f = Sprite::nuevo(20, 20);
        rect_lleno(&mut f, 0, 0, 20, 20, [200, 200, 200, 255]);
        assert!(disolver(&mut f, -0.1, 2.0, false, 1).is_empty());
        assert!(f.px.iter().all(|c| c[3] == 255));
        let motas = disolver(&mut f, 1.0, 2.0, false, 1);
        assert!(!motas.is_empty());
        assert!(f.px.iter().any(|c| c[3] == 0));
    }

    #[test]
    fn posterizar_deja_solo_los_niveles_pedidos() {
        let mut p = Pantalla::nueva(4, 1);
        p.px = vec![[0, 0, 0], [60, 120, 180], [200, 10, 255], [255, 255, 255]];
        posterizar(&mut p, 6);
        for c in &p.px {
            for v in c {
                assert!([0u8, 51, 102, 153, 204, 255].contains(v), "{v}");
            }
        }
    }
}
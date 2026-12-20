//! Caída al vacío psicodélico (pixel art), migrada de `vacio.py`: alternativa
//! a la pantalla de Game Over del modo infinito.
//!
//! El personaje (en su versión eufórica) es succionado por un túnel de
//! espirales de colores que cambia de paleta al ritmo de un latido cada vez
//! más rápido, mientras la pantalla tiembla, se rompe en tiras (glitch) y el
//! mundo del juego se desvanece en un iris que se abre desde el personaje. Al
//! final: onda de choque y cierre de iris en negro. Cuando termina,
//! [`AnimacionCaleidoscopio::terminada`] pasa a `true`.
//!
//! Cómo consigue el look pixel art (y sigue siendo barato):
//!
//! * El túnel se pinta en un búfer diminuto (~256 px de ancho) y se amplía con
//!   muestreo `nearest` por un factor entero: píxeles gordos y uniformes.
//! * El túnel es un mapa de índices con tramado ordenado (dither de Bayer)
//!   pintado con una paleta de bandas planas, con línea oscura entre bandas y
//!   dos tonos por banda. Se anima rotando la paleta (palette cycling): el
//!   mapa se calcula una sola vez por tamaño y por fotograma solo cambia el
//!   desplazamiento de la paleta.
//! * Cada 2 latidos se cambia de paleta (arcoíris, ácido, CGA, fuego,
//!   vaporwave) y cada 4 se alterna entre dos túneles de giro opuesto.
//! * El personaje es una malla de ggez (bloques de 4 px, como `player.rs`)
//!   con rotación en pasos de 15°, escala en pasos y posición pegada a la
//!   rejilla del fondo, contorno negro y estela de siluetas de colores.
//! * Las transiciones (iris de entrada y de salida) son circulares y
//!   "escalonadas", como en las consolas clásicas, en vez de fundidos.
//!
//! Uso típico:
//!
//! ```ignore
//! // game.rs:  mod caleidoscopio;  (o `pub mod` en main.rs / lib.rs)
//! let mut anim = AnimacionCaleidoscopio::nueva(rng.gen(), jugador.color)
//!     .con_posicion(pos_jugador_en_pantalla);      // opcional (con cámara, ya convertida)
//! // cada paso de física (1/60 s):
//! anim.actualizar(DT);
//! // al dibujar (el mundo del juego ya pintado debajo):
//! anim.dibujar(ctx, lienzo, Vec2::new(ANCHO as f32 / 2.0, ALTO as f32 / 2.0))?;
//! if anim.terminada() { /* volver al juego */ }
//! ```
//!
//! Diferencias respecto a `vacio.py`:
//!   * Sin captura de pantalla: el iris de entrada deja ver lo que el juego
//!     haya dibujado ANTES de llamar a `dibujar` (pinta el mundo y luego esta
//!     animación). Con `.con_captura(false)` el vórtice sale a pantalla
//!     completa desde el primer fotograma.
//!   * El silbido descendente (sonido) no está migrado: este archivo no toca
//!     audio.
//!   * El tamaño se deduce de `centro` (la pantalla mide `2 * centro`).
//!
//! Este archivo es independiente: solo usa `ggez`. No lee teclado ni toca el
//! `StdRng` del juego; avanza con `actualizar(dt)`.

use ggez::glam::Vec2;
use ggez::graphics::{Canvas, Color, DrawParam, Image, ImageFormat, Mesh, MeshBuilder, Sampler};
use ggez::{Context, GameResult};
use std::cell::RefCell;
use std::collections::HashSet;
use std::f32::consts::{PI, TAU};

type Rgb = [u8; 3];

// ---------------------------------------------------------------------------
// Ajustes (todo afinable desde aquí)
// ---------------------------------------------------------------------------

/// Segundos que tarda en tragárselo el vacío.
pub const DURACION_CAIDA: f32 = 2.8;
/// Segundos de onda de choque + cierre de iris.
pub const DURACION_FINAL: f32 = 0.7;
/// Segundos que tarda el iris en abrirse y revelar el vórtice.
pub const DURACION_ENTRADA: f32 = 0.5;
/// Duración de una pasada completa de la animación, en segundos.
pub const DURACION_S: f32 = DURACION_CAIDA + DURACION_FINAL;

const ANCHO_BAJO: f32 = 256.0; // resolución interna (más bajo = píxeles más gordos)
const MARGEN: i32 = 4; // px extra por lado en el búfer interno (sacudida)
const BRAZOS: f32 = 6.0; // brazos de la espiral principal
const TORSION: f32 = 1.5; // cuánto se enrosca la espiral
const NUM_CHISPAS: usize = 64; // chispas que se precipitan al centro
const NUM_RAYAS: usize = 12; // rayas de velocidad oscuras que giran
const NUM_ANILLOS: usize = 6; // anillos poligonales del túnel
const HISTORIAL_ESTELA: usize = 7; // siluetas de la estela del personaje
const LATIDO_INICIAL: f32 = 0.46; // s entre latidos al empezar...
const LATIDO_FINAL: f32 = 0.26; // ...y al final de la caída (más rápido = más frenético)
const REDUCIR_PARPADEO: bool = false; // true: sin flashes blancos y paleta más pausada

const P_ACERCAR: f32 = 0.22; // fracción de la caída en que el personaje viaja al centro
const PX: f32 = 4.0; // rejilla pixel-art del personaje (igual que `player.rs`)
const NEON_N: usize = 14;
const BLANCO: Rgb = [255, 255, 255];

const BAYER: [[f32; 4]; 4] = [
    [0.5 / 16.0, 8.5 / 16.0, 2.5 / 16.0, 10.5 / 16.0],
    [12.5 / 16.0, 4.5 / 16.0, 14.5 / 16.0, 6.5 / 16.0],
    [3.5 / 16.0, 11.5 / 16.0, 1.5 / 16.0, 9.5 / 16.0],
    [15.5 / 16.0, 7.5 / 16.0, 13.5 / 16.0, 5.5 / 16.0],
];
const COLORES_VINETA: [Rgb; 3] = [[70, 0, 110], [26, 0, 58], [0, 0, 0]];

// ---------------------------------------------------------------------------
// Paletas: bandas planas, línea oscura entre bandas y dos tonos por banda
// ---------------------------------------------------------------------------

struct Tema {
    colores: &'static [Rgb],
    separador: Rgb,
}

const TEMAS: [Tema; 5] = [
    // arcoíris
    Tema {
        colores: &[[255, 40, 70], [255, 150, 0], [255, 235, 0], [70, 235, 70], [0, 225, 255], [50, 90, 255], [160, 60, 255], [255, 50, 200]],
        separador: [24, 0, 48],
    },
    // ácido
    Tema {
        colores: &[[190, 255, 0], [255, 0, 140], [0, 255, 200], [255, 120, 0], [120, 0, 255], [255, 255, 120]],
        separador: [0, 18, 30],
    },
    // CGA
    Tema { colores: &[[85, 255, 255], [255, 85, 255], [255, 255, 255]], separador: [0, 0, 0] },
    // fuego
    Tema {
        colores: &[[255, 0, 60], [255, 110, 0], [255, 200, 0], [255, 255, 160], [200, 0, 120], [110, 0, 160]],
        separador: [30, 0, 20],
    },
    // vaporwave
    Tema {
        colores: &[[255, 113, 206], [1, 205, 254], [5, 255, 161], [185, 103, 255], [255, 251, 150]],
        separador: [20, 0, 60],
    },
];

/// 256 colores: dos vueltas por la lista de colores; cada banda lleva una
/// línea oscura al principio y su mitad final sombreada.
fn crear_paleta(colores: &[Rgb], separador: Rgb) -> Vec<Rgb> {
    let n = colores.len() * 2;
    let ancho = 256.0 / n as f32;
    (0..256)
        .map(|i| {
            let banda = ((i as f32 / ancho) as usize).min(n - 1);
            let pos = (i as f32 - banda as f32 * ancho) / ancho;
            let base = colores[banda % colores.len()];
            if pos < 0.12 {
                separador
            } else if pos < 0.62 {
                base
            } else {
                [(base[0] as f32 * 0.72) as u8, (base[1] as f32 * 0.72) as u8, (base[2] as f32 * 0.72) as u8]
            }
        })
        .collect()
}

fn hsv_rgb(h: f32, s: f32, v: f32) -> Rgb {
    let c = hsv(h, s, v, 1.0);
    [(c.r * 255.0) as u8, (c.g * 255.0) as u8, (c.b * 255.0) as u8]
}

/// Colores vivos para chispas, anillos y estela.
fn neon_tabla() -> [Rgb; NEON_N] {
    let mut t = [BLANCO; NEON_N];
    for (i, c) in t.iter_mut().take(12).enumerate() {
        *c = hsv_rgb(i as f32 / 12.0, 0.9, 1.0);
    }
    t
}

// ---------------------------------------------------------------------------
// Datos precalculados (una sola vez por tamaño)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct Cache {
    dim: (i32, i32),
    /// Dos túneles de índices de paleta (0-255).
    mapas: [Vec<u8>; 2],
    /// Nivel de la viñeta por píxel (0 = transparente, 1..=3 = color).
    vineta: Vec<u8>,
    paletas: Vec<Vec<Rgb>>,
}

impl Cache {
    fn nuevo(w: i32, h: i32) -> Self {
        Self {
            dim: (w, h),
            mapas: [crear_mapa(w, h, 0), crear_mapa(w, h, 1)],
            vineta: crear_vineta(w, h),
            paletas: TEMAS.iter().map(|t| crear_paleta(t.colores, t.separador)).collect(),
        }
    }
}

/// Índices de paleta de un túnel en espiral con tramado de Bayer.
///
/// variante 0: espiral de `BRAZOS` brazos, giro a la derecha.
/// variante 1: 4 brazos, giro contrario y más alabeada.
fn crear_mapa(w: i32, h: i32, variante: usize) -> Vec<u8> {
    let (brazos, torsion, alabeo, lobulos) = if variante == 0 { (BRAZOS, TORSION, 0.10, 3.0) } else { (4.0, -1.2, 0.17, 5.0) };
    let (cx, cy) = ((w - 1) as f32 / 2.0, (h - 1) as f32 / 2.0);
    let k_ang = brazos / TAU;
    let mut datos = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        let dy = y as f32 - cy;
        let bayer = BAYER[(y & 3) as usize];
        for x in 0..w {
            let dx = x as f32 - cx;
            let ang = dy.atan2(dx);
            let lr = (dx.hypot(dy) + 1.0).ln();
            let mut u = k_ang * ang + torsion * lr + alabeo * (lobulos * ang + 3.0 * lr).sin();
            u += (bayer[(x & 3) as usize] - 0.5) * 0.03; // tramado: bordes de banda "a cuadros"
            datos.push((u.rem_euclid(1.0) * 256.0) as u8);
        }
    }
    datos
}

/// Pozo oscuro en el centro y bordes sombreados, con tramado de Bayer y solo
/// 3 tonos (púrpura, oscuro, negro): nada de degradados suaves.
fn crear_vineta(w: i32, h: i32) -> Vec<u8> {
    let (cx, cy) = ((w - 1) as f32 / 2.0, (h - 1) as f32 / 2.0);
    let rmax = cx.hypot(cy).max(1.0);
    let mut v = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        let dy = y as f32 - cy;
        let bayer = BAYER[(y & 3) as usize];
        for x in 0..w {
            let d = (x as f32 - cx).hypot(dy) / rmax;
            let pozo = (1.0 - d / 0.15).max(0.0);
            let borde = ((d - 0.6) / 0.4).clamp(0.0, 1.0);
            let borde = borde * borde * (3.0 - 2.0 * borde);
            let densidad = (pozo + 0.30 * borde).min(1.0);
            v.push(((densidad * 3.0 + bayer[(x & 3) as usize]) as u8).min(3));
        }
    }
    v
}

// ---------------------------------------------------------------------------
// Búfer de baja resolución y primitivas
// ---------------------------------------------------------------------------

trait Pintable {
    fn poner(&mut self, x: i32, y: i32, c: Rgb);
}

struct Buf {
    w: i32,
    h: i32,
    px: Vec<Rgb>,
}

impl Buf {
    fn nuevo(w: i32, h: i32) -> Self {
        Self { w, h, px: vec![[0; 3]; (w * h).max(0) as usize] }
    }
}

impl Pintable for Buf {
    fn poner(&mut self, x: i32, y: i32, c: Rgb) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.px[(y * self.w + x) as usize] = c;
        }
    }
}

/// Línea de Bresenham con pincel cuadrado de `grosor` píxeles.
fn linea<L: Pintable>(l: &mut L, a: (i32, i32), b: (i32, i32), grosor: i32, c: Rgb) {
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

fn rect_lleno<L: Pintable>(l: &mut L, x: i32, y: i32, w: i32, h: i32, c: Rgb) {
    for j in 0..h.max(0) {
        for i in 0..w.max(0) {
            l.poner(x + i, y + j, c);
        }
    }
}

fn circulo_lleno<L: Pintable>(l: &mut L, cx: i32, cy: i32, r: i32, c: Rgb) {
    for j in -r..=r {
        for i in -r..=r {
            if i * i + j * j <= r * r {
                l.poner(cx + i, cy + j, c);
            }
        }
    }
}

/// Anillo de `grosor` píxeles que acaba en el radio `r` (hacia dentro).
fn circulo_anillo<L: Pintable>(l: &mut L, cx: i32, cy: i32, r: i32, grosor: i32, c: Rgb) {
    let interior = (r - grosor).max(0);
    for j in -r..=r {
        for i in -r..=r {
            let d2 = i * i + j * j;
            if d2 <= r * r && (grosor >= r || d2 > interior * interior) {
                l.poner(cx + i, cy + j, c);
            }
        }
    }
}

fn poligono<L: Pintable>(l: &mut L, pts: &[(i32, i32)], grosor: i32, c: Rgb) {
    for i in 0..pts.len() {
        linea(l, pts[i], pts[(i + 1) % pts.len()], grosor, c);
    }
}

// ---------------------------------------------------------------------------
// Tipos
// ---------------------------------------------------------------------------

/// Polígono convexo plano con su color (coordenadas en píxeles de pantalla).
#[derive(Clone, Debug)]
struct Forma {
    puntos: Vec<Vec2>,
    color: Color,
}

/// Generador xorshift64*: suficiente para esparcir chispas y glitches.
#[derive(Clone, Debug)]
struct Azar(u64);

impl Azar {
    fn nuevo(semilla: u64) -> Self {
        let mut e = semilla ^ 0x9E37_79B9_7F4A_7C15;
        if e == 0 {
            e = 0x1234_5678_9ABC_DEF1;
        }
        Self(e)
    }
    /// Uniforme en `[0, 1)`.
    fn f(&mut self) -> f32 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        let v = self.0.wrapping_mul(0x2545_F491_4F6C_DD1D);
        ((v >> 40) as f32) / ((1u64 << 24) as f32)
    }
    fn rango(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
    fn entero(&mut self, n: usize) -> usize {
        ((self.f() * n as f32) as usize).min(n.saturating_sub(1))
    }
    fn signo(&mut self) -> f32 {
        if self.f() < 0.5 {
            -1.0
        } else {
            1.0
        }
    }
}

/// Chispa que se precipita al centro (radio en fracciones de `rmax`).
#[derive(Clone, Copy, Debug)]
struct Chispa {
    ang: f32,
    r: f32,
    color: usize,
}

/// Dónde está el personaje en un instante (sin efectos de latido).
#[derive(Clone, Copy, Debug)]
struct Pose {
    x: f32,
    y: f32,
    escala: f32,
    /// Grados.
    giro: f32,
    /// Progreso dentro de la órbita (0 mientras se acerca).
    q: f32,
}

/// Tamaños derivados de la pantalla.
#[derive(Clone, Copy, Debug)]
struct Geo {
    /// Factor de ampliación entero.
    f: i32,
    /// Búfer interno con margen.
    ww: i32,
    hh: i32,
    /// Búfer interno sin margen.
    w: i32,
    h: i32,
}

fn geometria(ancho: f32, alto: f32) -> Geo {
    let f = ((ancho / ANCHO_BAJO).round() as i32).max(1);
    let w = (ancho / f as f32).ceil() as i32;
    let h = (alto / f as f32).ceil() as i32;
    Geo { f, w, h, ww: w + 2 * MARGEN, hh: h + 2 * MARGEN }
}

/// Animación completa. Se crea con [`AnimacionCaleidoscopio::nueva`].
#[derive(Clone, Debug)]
pub struct AnimacionCaleidoscopio {
    color: Color,
    t: f32,
    bucle: bool,
    duracion_caida: f32,
    euforico: bool,
    posicion: Option<Vec2>,
    captura: bool,
    semilla: u32,
    azar: Azar,
    cuadro: u32,
    fase: f32,
    giro: f32,
    anillos: f32,
    ang_orbita: f32,
    signo: f32,
    tema: usize,
    mapa: usize,
    cuenta_latido: f32,
    latidos: u32,
    pulso: f32,
    glitch: f32,
    /// (fila en fracción de la altura, alto en píxeles, desplazamiento).
    tiras: Vec<(f32, i32, i32)>,
    destello_sprite: i32,
    sacudida: (i32, i32),
    chispas: Vec<Chispa>,
    cache: RefCell<Option<Cache>>,
}

// ---------------------------------------------------------------------------
// API pública
// ---------------------------------------------------------------------------

/// Nombre original de la animación en `vacio.py`.
pub type AnimacionVacio = AnimacionCaleidoscopio;

impl AnimacionCaleidoscopio {
    /// `semilla` reparte paleta, chispas y sentido de giro (usa `rng.gen()`
    /// para variar o un número fijo para que siempre salga igual). `color` es
    /// el del personaje (`jugador.color`).
    pub fn nueva(semilla: u64, color: Color) -> Self {
        let mut azar = Azar::nuevo(semilla);
        let chispas = (0..NUM_CHISPAS)
            .map(|_| Chispa { ang: azar.rango(0.0, TAU), r: azar.rango(0.08, 1.2), color: azar.entero(NEON_N) })
            .collect();
        let fase = azar.rango(0.0, 256.0);
        let giro = azar.rango(0.0, TAU);
        let anillos = azar.f();
        let ang_orbita = azar.rango(0.0, TAU);
        let signo = azar.signo();
        let tema = azar.entero(TEMAS.len());
        Self {
            color,
            t: 0.0,
            bucle: false,
            duracion_caida: DURACION_CAIDA,
            euforico: true,
            posicion: None,
            captura: true,
            semilla: (semilla & 0xFFFF_FFFF) as u32,
            azar,
            cuadro: 0,
            fase,
            giro,
            anillos,
            ang_orbita,
            signo,
            tema,
            mapa: 0,
            cuenta_latido: 0.0, // el primer latido es inmediato
            latidos: 0,
            pulso: 0.0,
            glitch: 0.0,
            tiras: Vec::new(),
            destello_sprite: 0,
            sacudida: (0, 0),
            chispas,
            cache: RefCell::new(None),
        }
    }

    /// Si es `true`, al terminar vuelve a empezar (útil para previsualizar).
    pub fn con_bucle(mut self, bucle: bool) -> Self {
        self.bucle = bucle;
        self
    }

    /// Centro del personaje EN COORDENADAS DE PANTALLA (si tu juego usa
    /// cámara, pásalo ya convertido). Si se sale de la pantalla se acerca al
    /// borde más cercano. Por defecto, el centro de la pantalla.
    pub fn con_posicion(mut self, posicion: Vec2) -> Self {
        self.posicion = Some(posicion);
        self
    }

    /// `true` = cara del modo infinito (ojos locos, sonrisa). Es el valor por defecto.
    pub fn con_euforico(mut self, euforico: bool) -> Self {
        self.euforico = euforico;
        self
    }

    /// `true` (por defecto) = el vórtice se abre con un iris desde el
    /// personaje y deja ver lo que haya debajo. `false` = pantalla completa.
    pub fn con_captura(mut self, captura: bool) -> Self {
        self.captura = captura;
        self
    }

    /// Segundos de caída (la animación completa dura `duracion + DURACION_FINAL`).
    pub fn con_duracion(mut self, duracion: f32) -> Self {
        self.duracion_caida = duracion.max(0.5);
        self
    }

    /// Vuelve al primer fotograma.
    pub fn reiniciar(&mut self) {
        self.t = 0.0;
        self.cuenta_latido = 0.0;
        self.latidos = 0;
        self.pulso = 0.0;
        self.glitch = 0.0;
        self.destello_sprite = 0;
    }

    /// Segundos transcurridos desde el inicio.
    pub fn tiempo(&self) -> f32 {
        self.t
    }

    /// Duración total en segundos.
    pub fn duracion_total(&self) -> f32 {
        self.duracion_caida + DURACION_FINAL
    }

    /// De 0.0 a 1.0.
    pub fn progreso(&self) -> f32 {
        (self.t / self.duracion_total()).clamp(0.0, 1.0)
    }

    /// `true` cuando ya se cerró el iris (nunca con `con_bucle(true)`).
    pub fn terminada(&self) -> bool {
        !self.bucle && self.t >= self.duracion_total()
    }

    /// Salta al final (por ejemplo, si el jugador pulsa una tecla).
    pub fn omitir(&mut self) {
        self.t = self.duracion_total();
    }

    fn progreso_final(&self) -> f32 {
        ((self.t - self.duracion_caida) / DURACION_FINAL).clamp(0.0, 1.0)
    }

    /// Avanza `dt` segundos (por ejemplo `1.0 / 60.0` por paso de física).
    pub fn actualizar(&mut self, dt: f32) {
        let dt = dt.clamp(0.0, 0.05);
        if self.terminada() {
            return;
        }
        let total = self.duracion_total();
        self.t += dt;
        if self.bucle && self.t >= total {
            self.t -= total;
        }
        self.t = self.t.min(total);
        self.cuadro = self.cuadro.wrapping_add(1);

        let p = (self.t / self.duracion_caida).min(1.0);
        let qf = self.progreso_final();

        // Latido: cada vez más rápido. En cada uno, golpe, glitch y cambios.
        self.cuenta_latido -= dt;
        if self.cuenta_latido <= 0.0 {
            self.latido();
            let avance = (p + qf).min(1.0);
            self.cuenta_latido += LATIDO_INICIAL + (LATIDO_FINAL - LATIDO_INICIAL) * avance;
        }
        self.pulso = (self.pulso - dt * 4.5).max(0.0);
        self.glitch = (self.glitch - dt).max(0.0);
        if self.destello_sprite > 0 {
            self.destello_sprite -= 1;
        }

        // El vórtice se acelera durante la caída y se desboca en el final.
        self.fase = (self.fase + (70.0 + 330.0 * p.powf(1.4) + 700.0 * qf + 500.0 * self.pulso) * dt).rem_euclid(256.0);
        self.giro += (1.2 + 2.4 * p + 3.0 * qf) * dt;
        self.anillos += (0.35 + 1.1 * p + 1.5 * qf) * dt;

        // Chispas: convergen al centro girando.
        let k = (-(1.4 + 1.0 * p) * dt).exp();
        let giro_chispa = (0.9 + 1.0 * p) * dt;
        for c in self.chispas.iter_mut() {
            c.ang += giro_chispa;
            c.r *= k;
            if c.r < 0.07 {
                c.ang = self.azar.rango(0.0, TAU);
                c.r = self.azar.rango(0.9, 1.2);
                c.color = self.azar.entero(NEON_N);
            }
        }

        // Sacudida de cámara (en píxeles del búfer interno).
        let amp = ((MARGEN - 1) as f32).min(3.0 * self.pulso + 0.8 * p + 1.2 * qf);
        self.sacudida = (self.azar.rango(-amp, amp).round() as i32, self.azar.rango(-amp, amp).round() as i32);
    }

    /// Cada latido: golpe, y de vez en cuando nueva paleta / otro túnel.
    fn latido(&mut self) {
        self.latidos += 1;
        let n = self.latidos;
        self.pulso = 1.0;
        if n % (if REDUCIR_PARPADEO { 4 } else { 2 }) == 0 {
            self.tema = (self.tema + 1) % TEMAS.len();
        }
        if n % 4 == 2 {
            self.mapa = 1 - self.mapa;
        }
        if n > 1 {
            self.glitch = 0.12;
            let cuantas = 2 + self.azar.entero(4);
            self.tiras = (0..cuantas)
                .map(|_| {
                    let alto = 2 + self.azar.entero(6) as i32;
                    let desp = (3 + self.azar.entero(12) as i32) * if self.azar.f() < 0.5 { -1 } else { 1 };
                    (self.azar.f(), alto, desp)
                })
                .collect();
            if !REDUCIR_PARPADEO {
                self.destello_sprite = 2;
            }
        }
    }

    /// Dibuja la animación. `centro` es el centro de la pantalla en
    /// coordenadas lógicas (la pantalla mide `2 * centro`). Es a pantalla
    /// completa (con `con_captura(true)` el iris deja ver lo ya dibujado).
    pub fn dibujar(&self, ctx: &mut Context, lienzo: &mut Canvas, centro: Vec2) -> GameResult {
        let (ancho, alto) = (centro.x * 2.0, centro.y * 2.0);
        if ancho < 2.0 || alto < 2.0 {
            return Ok(());
        }
        let g = geometria(ancho, alto);

        // 1) El vórtice (búfer pequeño, ampliado sin suavizado).
        let rgba = {
            let mut guardado = self.cache.borrow_mut();
            if guardado.as_ref().map_or(true, |c| c.dim != (g.ww, g.hh)) {
                *guardado = Some(Cache::nuevo(g.ww, g.hh));
            }
            self.rgba(guardado.as_ref().expect("cache recién creada"), &g, ancho, alto)
        };
        let imagen = Image::from_pixels(ctx, &rgba, ImageFormat::Rgba8UnormSrgb, g.ww as u32, g.hh as u32);
        let (sx, sy) = self.sacudida;
        lienzo.set_sampler(Sampler::nearest_clamp());
        lienzo.draw(
            &imagen,
            DrawParam::new()
                .dest([((sx - MARGEN) * g.f) as f32, ((sy - MARGEN) * g.f) as f32])
                .scale([g.f as f32, g.f as f32]),
        );
        lienzo.set_default_sampler();

        // 2) El personaje, encima (una sola malla por fotograma).
        let formas = self.formas_personaje(&g, ancho, alto);
        let mut malla = MeshBuilder::new();
        if volcar(&formas, Vec2::ZERO, &mut malla)? > 0 {
            let malla = Mesh::from_data(ctx, malla.build());
            lienzo.draw(&malla, DrawParam::new());
        }
        Ok(())
    }

    fn inicio(&self, ancho: f32, alto: f32) -> Vec2 {
        let p = self.posicion.unwrap_or(Vec2::new(ancho / 2.0, alto / 2.0));
        Vec2::new(p.x.clamp(ancho * 0.1, ancho * 0.9), p.y.clamp(alto * 0.1, alto * 0.9))
    }
}

// ---------------------------------------------------------------------------
// Trayectoria del personaje
// ---------------------------------------------------------------------------

impl AnimacionCaleidoscopio {
    /// Trayectoria: viaja al centro (crece) y luego orbita en espiral,
    /// temblando, mientras se encoge y gira como loco hasta desaparecer.
    /// `None` cuando ya se lo ha tragado el vórtice. Es función pura del
    /// tiempo: la órbita se integra en forma cerrada.
    fn pose_en(&self, t: f32, ancho: f32, alto: f32, inicio: Vec2) -> Option<Pose> {
        let (cx, cy) = (ancho / 2.0, alto / 2.0);
        let p = t / self.duracion_caida;
        if p >= 1.0 {
            return None;
        }
        if p < P_ACERCAR {
            let q = p / P_ACERCAR;
            let e = q * q * (3.0 - 2.0 * q);
            return Some(Pose { x: inicio.x + (cx - inicio.x) * e, y: inicio.y + (cy - inicio.y) * e, escala: 1.0 + 0.9 * e, giro: 0.0, q: 0.0 });
        }
        let q = (p - P_ACERCAR) / (1.0 - P_ACERCAR);
        // Integral de (3 + 4q) dt con q = u / (duracion * (1 - P_ACERCAR)).
        let u = (t - P_ACERCAR * self.duracion_caida).max(0.0);
        let ang = self.ang_orbita + 3.0 * u + 4.0 * u * u / (2.0 * self.duracion_caida * (1.0 - P_ACERCAR));
        let mut radio = 0.2 * ancho.min(alto) * (PI * q).sin().max(0.0).powf(0.8);
        radio *= 1.0 + 0.12 * (t * 23.0).sin();
        Some(Pose {
            x: cx + ang.cos() * radio,
            y: cy + ang.sin() * radio * 0.75,
            escala: 1.9 * (1.0 - q.powf(1.3)).max(0.0).powf(1.2),
            giro: q.powf(1.3) * 1440.0 * self.signo,
            q,
        })
    }

    /// Últimas posiciones (de la más antigua a la más reciente, de dos en
    /// dos): la estela de siluetas. Mientras se oculta, la cola se va comiendo.
    fn historial(&self, t: f32, ancho: f32, alto: f32, inicio: Vec2) -> Vec<(f32, f32)> {
        let paso = 1.0 / 60.0;
        let (t_ref, quitar) = if t < self.duracion_caida {
            (t, 0)
        } else {
            ((self.duracion_caida - 1e-3).max(0.0), ((t - self.duracion_caida) / paso) as usize + 1)
        };
        let total = HISTORIAL_ESTELA * 2;
        let mut v = Vec::with_capacity(total);
        for k in 0..total {
            let tk = t_ref - (total - 1 - k) as f32 * paso;
            if tk < 0.0 {
                continue;
            }
            if let Some(p) = self.pose_en(tk, ancho, alto, inicio) {
                v.push((p.x, p.y));
            }
        }
        let q = quitar.min(v.len());
        v.drain(..q);
        v.into_iter().step_by(2).collect()
    }
}

// ---------------------------------------------------------------------------
// El vórtice (búfer de baja resolución)
// ---------------------------------------------------------------------------

impl AnimacionCaleidoscopio {
    /// Pinta el vórtice y devuelve los píxeles RGBA del búfer interno.
    fn rgba(&self, c: &Cache, g: &Geo, ancho: f32, alto: f32) -> Vec<u8> {
        let (w, h) = (g.ww, g.hh);
        let mut buf = Buf::nuevo(w, h);
        let (cx, cy) = (w / 2, h / 2);
        let rmax = (w as f32 / 2.0).hypot(h as f32 / 2.0);
        let neon = neon_tabla();
        let paleta = &c.paletas[self.tema];
        let oscuro = TEMAS[self.tema].separador;
        let cuadro = self.cuadro as usize;
        let (cxf, cyf) = (cx as f32, cy as f32);

        // 1) Túnel: solo se rota la paleta (palette cycling).
        let corte = (self.fase as usize) % 256;
        let mapa = &c.mapas[self.mapa];
        for (i, px) in buf.px.iter_mut().enumerate() {
            *px = paleta[(mapa[i] as usize + corte) % 256];
        }

        // 2) Rayas de velocidad oscuras, girando al revés.
        let (r0, r1) = (rmax * 0.08, rmax * 1.1);
        for k in 0..NUM_RAYAS {
            let a = -self.giro * 0.5 + k as f32 * TAU / NUM_RAYAS as f32;
            let (ca, sa) = (a.cos(), a.sin());
            linea(
                &mut buf,
                ((cxf + ca * r0) as i32, (cyf + sa * r0) as i32),
                ((cxf + ca * r1) as i32, (cyf + sa * r1) as i32),
                if k % 3 == 0 { 2 } else { 1 },
                oscuro,
            );
        }

        // 3) Anillos poligonales (cuadrados, hexágonos, octógonos) que se
        //    cierran hacia el centro girando a distinta velocidad.
        for k in 0..NUM_ANILLOS {
            let fase = (self.anillos + k as f32 / NUM_ANILLOS as f32).rem_euclid(1.0);
            let r = rmax * 1.1 * (1.0 - fase).powf(2.2);
            if r < 3.0 {
                continue;
            }
            let lados = [4, 6, 8, 4, 6, 8][k % 6];
            let a0 = self.giro * (1.0 + 0.15 * k as f32) * if k % 2 == 1 { 1.0 } else { -1.0 };
            let pts: Vec<(i32, i32)> = (0..lados)
                .map(|i| {
                    let a = a0 + TAU * i as f32 / lados as f32;
                    ((cxf + a.cos() * r) as i32, (cyf + a.sin() * r) as i32)
                })
                .collect();
            poligono(&mut buf, &pts, if r > rmax * 0.3 { 2 } else { 1 }, neon[(k * 3 + cuadro / 3) % NEON_N]);
        }

        // 4) Chispas que se precipitan al centro (estela + cabeza cuadrada o
        //    cruz de 5 píxeles cuando están cerca del borde).
        let (lejos, medio) = (rmax * 0.55, rmax * 0.28);
        for ch in &self.chispas {
            let r = ch.r * rmax;
            let color = neon[(ch.color + cuadro / 2) % NEON_N];
            let (x, y) = ((cxf + ch.ang.cos() * r) as i32, (cyf + ch.ang.sin() * r) as i32);
            let rc = r * 1.22;
            let cola = ((cxf + (ch.ang - 0.10).cos() * rc) as i32, (cyf + (ch.ang - 0.10).sin() * rc) as i32);
            linea(&mut buf, cola, (x, y), 1, color);
            if r > lejos {
                rect_lleno(&mut buf, x - 1, y, 3, 1, BLANCO);
                rect_lleno(&mut buf, x, y - 1, 1, 3, BLANCO);
            } else if r > medio {
                rect_lleno(&mut buf, x, y, 2, 2, color);
            } else {
                buf.poner(x, y, BLANCO);
            }
        }

        // 5) Glitch: tiras horizontales desplazadas en cada latido.
        if self.glitch > 0.0 && !self.tiras.is_empty() {
            let copia = buf.px.clone();
            for &(frac, alto_t, dx) in &self.tiras {
                let y0 = ((frac * h as f32) as i32).clamp(0, h - 1);
                for y in y0..(y0 + alto_t).min(h) {
                    for x in 0..w {
                        let nx = x + dx;
                        if nx >= 0 && nx < w {
                            buf.px[(y * w + nx) as usize] = copia[(y * w + x) as usize];
                        }
                    }
                }
            }
        }

        // 6) Viñeta con tramado: el centro se hunde en negro.
        for (px, &nivel) in buf.px.iter_mut().zip(c.vineta.iter()) {
            if nivel > 0 {
                *px = COLORES_VINETA[nivel as usize - 1];
            }
        }

        // 7) Pozo: núcleo negro con anillos que laten.
        let rp = ((rmax * 0.07 * (1.0 + 0.3 * self.pulso)) as i32).max(2);
        circulo_lleno(&mut buf, cx, cy, rp, [0, 0, 0]);
        circulo_anillo(&mut buf, cx, cy, rp + 1, 1, neon[(cuadro / 2) % NEON_N]);
        circulo_anillo(&mut buf, cx, cy, rp + 4, 1, neon[(cuadro / 2 + 5) % NEON_N]);

        // 8) Iris de entrada: el vórtice se abre desde el personaje y fuera de
        //    él queda lo que el juego ya hubiera dibujado.
        let mut iris: Option<(i32, i32, f32)> = None;
        if self.captura && self.t < DURACION_ENTRADA {
            let e = self.t / DURACION_ENTRADA;
            let inicio = self.inicio(ancho, alto);
            let (ix, iy) = ((inicio.x / g.f as f32) as i32 + MARGEN, (inicio.y / g.f as f32) as i32 + MARGEN);
            let esquinas = [(MARGEN, MARGEN), (MARGEN + g.w, MARGEN), (MARGEN, MARGEN + g.h), (MARGEN + g.w, MARGEN + g.h)];
            let iris_max = esquinas.iter().map(|&(ex, ey)| ((ix - ex) as f32).hypot((iy - ey) as f32)).fold(0.0_f32, f32::max) + 4.0;
            let rad = (iris_max * e.powf(0.85)) as i32;
            circulo_anillo(&mut buf, ix, iy, rad + 1, 2, neon[(cuadro * 2) % NEON_N]);
            iris = Some((ix, iy, (rad + 2) as f32));
        }

        // 9) Final: onda de choque, destello y cierre de iris en negro.
        let qf = self.progreso_final();
        if qf > 0.0 {
            for k in 0..3 {
                let rad = (qf * rmax * (1.25 - 0.22 * k as f32)) as i32;
                if rad > 1 {
                    let color = if k % 2 == 0 { BLANCO } else { neon[(cuadro + k * 4) % NEON_N] };
                    circulo_anillo(&mut buf, cx, cy, rad, if k == 0 { 3 } else { 2 }, color);
                }
            }
            if qf < 0.3 && !REDUCIR_PARPADEO {
                let r_flash = (rmax * 0.25 * (1.0 - qf / 0.3)) as i32;
                if r_flash > 0 {
                    circulo_lleno(&mut buf, cx, cy, r_flash, BLANCO);
                }
            }
            if qf > 0.4 {
                let e = ((qf - 0.4) / 0.6).min(1.0);
                let e = e * e * (3.0 - 2.0 * e);
                cerrar_iris(&mut buf, (rmax * 1.15 * (1.0 - e)) as i32, neon[(cuadro * 2) % NEON_N]);
            }
        }

        // A RGBA (con el hueco del iris de entrada transparente).
        let mut salida = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let p = buf.px[(y * w + x) as usize];
                let visible = match iris {
                    Some((ix, iy, r)) => (((x - ix) * (x - ix) + (y - iy) * (y - iy)) as f32) <= r * r,
                    None => true,
                };
                salida.extend_from_slice(&[p[0], p[1], p[2], if visible { 255 } else { 0 }]);
            }
        }
        salida
    }
}

/// Todo lo que queda fuera de `rad` píxeles del centro, en negro.
fn cerrar_iris(buf: &mut Buf, rad: i32, borde: Rgb) {
    if rad <= 0 {
        buf.px.iter_mut().for_each(|p| *p = [0, 0, 0]);
        return;
    }
    let (cx, cy) = (buf.w / 2, buf.h / 2);
    let limite = ((rad + 2) * (rad + 2)) as i64;
    for y in 0..buf.h {
        for x in 0..buf.w {
            let (dx, dy) = ((x - cx) as i64, (y - cy) as i64);
            if dx * dx + dy * dy > limite {
                buf.px[(y * buf.w + x) as usize] = [0, 0, 0];
            }
        }
    }
    circulo_anillo(buf, cx, cy, rad + 2, 2, borde);
}

// ---------------------------------------------------------------------------
// El personaje (malla de ggez, bloques de 4 px)
// ---------------------------------------------------------------------------

impl AnimacionCaleidoscopio {
    /// Todas las formas del personaje (estela, contorno y cuerpo) en píxeles
    /// de pantalla, ya en orden de pintado.
    fn formas_personaje(&self, g: &Geo, ancho: f32, alto: f32) -> Vec<Forma> {
        let f = g.f as f32;
        let unidad = (alto / 720.0).max(0.75);
        let inicio = self.inicio(ancho, alto);
        let neon = neon_tabla();
        let cuadro = self.cuadro as usize;
        let (dx, dy) = (self.sacudida.0 as f32 * f, self.sacudida.1 as f32 * f);
        // Pega la posición a la rejilla de píxeles gordos del fondo.
        let ajustar = |x: f32, y: f32| Vec2::new((x / f).round() * f + dx, (y / f).round() * f + dy);
        let color_de = |c: Rgb| Color::from_rgb(c[0], c[1], c[2]);
        let hist = self.historial(self.t, ancho, alto, inicio);
        let n = hist.len();

        let pose = self.pose_en(self.t, ancho, alto, inicio);
        let esc = pose.map(|p| p.escala * (1.0 + 0.16 * self.pulso));
        let visible = match (pose, esc) {
            (Some(p), Some(e)) => !(p.q > 0.8 && self.cuadro % 3 == 0) && e > 0.05,
            _ => false,
        };

        let mut salida: Vec<Forma> = Vec::with_capacity(if visible { 2400 } else { 16 });
        let (pose, esc) = match (pose, esc) {
            (Some(p), Some(e)) if visible => (p, e),
            _ => {
                // Quedan las cuentas de la estela encogiéndose.
                for (i, &(hx, hy)) in hist.iter().enumerate() {
                    let lado = (((18.0 * unidad * (i + 1) as f32 / (n + 1) as f32) as i32 / g.f) * g.f).max(g.f) as f32;
                    let color = color_de(neon[(cuadro * 2 + i * 3) % NEON_N]);
                    let c = ajustar(hx, hy);
                    salida.push(rect_esquina(c.x - (lado / 2.0).floor(), c.y - (lado / 2.0).floor(), lado, lado, color));
                }
                return salida;
            }
        };

        let escala = ((esc.max(0.02) * unidad * 12.0).round() / 12.0).max(1.0 / 12.0);
        let angulo = ((25.0 * (self.t * 9.0).sin() + pose.giro) / 15.0).round() * 15.0; // pasos de 15°
        let ang = angulo.to_radians();
        let local = self.construir_actor(self.t);
        let pos = ajustar(pose.x, pose.y);

        // Estela de siluetas de colores que se encogen hacia atrás.
        for (i, &(hx, hy)) in hist.iter().enumerate() {
            let k = 0.45 + 0.5 * (i + 1) as f32 / (n + 1) as f32;
            let color = color_de(neon[(cuadro * 2 + i * 3) % NEON_N]);
            salida.extend(transformar(&local, ajustar(hx, hy), escala * k, ang, Some(color)));
        }

        // Contorno negro grueso (un píxel gordo del fondo, o casi).
        let grosor = (f / 2.0).floor().max(1.0) + 1.0;
        let grosor = grosor.max(2.0);
        for (ox, oy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0), (-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            salida.extend(transformar(&local, pos + Vec2::new(ox, oy) * grosor, escala, ang, Some(Color::BLACK)));
        }

        // Cuerpo (o destello blanco del golpe).
        let destello = if self.destello_sprite > 0 { Some(Color::WHITE) } else { None };
        salida.extend(transformar(&local, pos, escala, ang, destello));
        salida
    }

    /// Personaje en caída libre. Coordenadas locales: origen en el centro del
    /// cuerpo de pie, hacia arriba es `y` negativa, todo alineado a la rejilla
    /// de 4 px. Brazos y piernas pedaleando, pelo al viento y la cara del modo
    /// infinito (ojos locos y sonrisa).
    fn construir_actor(&self, t: f32) -> Vec<Forma> {
        let mut o: Vec<Forma> = Vec::with_capacity(160);
        let base = self.color;
        let claro = tono(base, 1.45);
        let brillo = tono(base, 1.75);
        let oscuro = tono(base, 0.62);
        let muy_oscuro = tono(base, 0.35);
        let contorno = tono(base, 0.16);
        let blanco = Color::from_rgb(245, 245, 245);

        // Alternar "subiendo/bajando" cambia piernas, brazos y pelo: pedaleo.
        let pedal = if ((t / 0.10) as i32) % 2 == 0 { 1.0_f32 } else { -1.0 };
        let (alto_pierna, alto_torso, lado_cabeza) = (24.0_f32, 26.0_f32, 26.0_f32);
        let pierna_y = 35.0 - alto_pierna;
        let torso_y = pierna_y - alto_torso;
        let cabeza_y = torso_y - lado_cabeza;

        // Piernas: una encogida, otra estirada, y se turnan.
        for (lado, arriba) in [(-1.0_f32, pedal > 0.0), (1.0, pedal < 0.0)] {
            let alto = dim(if arriba { alto_pierna - 10.0 } else { alto_pierna });
            let x = if lado < 0.0 { -15.0 } else { 6.0 };
            bloque(&mut o, x, pierna_y, 9.0, alto, oscuro, contorno);
            bloque(&mut o, x - 1.0, pierna_y + alto - 4.0, 13.0, 4.0, muy_oscuro, contorno);
        }

        // Torso.
        bloque(&mut o, -14.0, torso_y, 28.0, alto_torso, base, contorno);
        bloque_simple(&mut o, 10.0, torso_y, 4.0, alto_torso, oscuro);
        bloque_simple(&mut o, -14.0, torso_y + alto_torso - 4.0, 28.0, 4.0, muy_oscuro);
        bloque_simple(&mut o, 0.0, torso_y + alto_torso - 4.0, 4.0, 4.0, claro);

        // Cabeza y pelo al viento.
        bloque(&mut o, -lado_cabeza / 2.0, cabeza_y, lado_cabeza, lado_cabeza, claro, contorno);
        bloque_simple(&mut o, -lado_cabeza / 2.0 + 4.0, cabeza_y + 4.0, 8.0, 4.0, brillo);
        for (indice, (desp, alto)) in [(-8.0_f32, 8.0_f32), (0.0, 12.0), (8.0, 8.0)].iter().enumerate() {
            let niveles = (alto / 4.0).floor() as i32;
            for nivel in 0..niveles {
                let ladeo = ((t * 14.0 + indice as f32).sin() * nivel as f32 * 0.9).round();
                bloque_simple(&mut o, desp - 2.0 + ladeo, cabeza_y - (nivel as f32 + 1.0) * 4.0, 4.0, 4.0, contorno);
            }
        }

        // Cara.
        let q = (t * 10.0) as i32;
        let sac = Vec2::new((ruido(q, self.semilla ^ 11) * 2.0).round(), (ruido(q + 31, self.semilla ^ 11) * 2.0).round());
        if self.euforico {
            // Ojos locos: muy abiertos, pupilas pequeñas que no paran.
            let ojo_y = cabeza_y + lado_cabeza * 0.25;
            for lado in [-1.0_f32, 1.0] {
                let ex = lado * lado_cabeza * 0.34 - 6.0;
                bloque_simple(&mut o, ex, ojo_y, 12.0, 12.0, blanco);
                bloque_simple(&mut o, ex + 4.0 + sac.x, ojo_y + 4.0 + sac.y, 4.0, 4.0, contorno);
            }
            // Sonrisa enorme con dientes.
            let boca_y = cabeza_y + lado_cabeza * 0.66;
            bloque_simple(&mut o, -8.0, boca_y, 16.0, 8.0, contorno);
            bloque_simple(&mut o, -6.0, boca_y, 12.0, 4.0, blanco);
        } else {
            let ojo_y = cabeza_y + lado_cabeza * 0.40;
            for lado in [-1.0_f32, 1.0] {
                let ex = lado * lado_cabeza * 0.34 - 4.0;
                bloque_simple(&mut o, ex, ojo_y, 8.0, 8.0, blanco);
                bloque_simple(&mut o, ex + 2.0 + sac.x, ojo_y + 2.0 + sac.y, 4.0, 4.0, contorno);
            }
            let boca_y = cabeza_y + lado_cabeza * 0.81;
            bloque_simple(&mut o, -6.0, boca_y, 12.0, 4.0, contorno);
            bloque_simple(&mut o, -6.0, boca_y - 4.0, 4.0, 4.0, contorno);
            bloque_simple(&mut o, 2.0, boca_y - 4.0, 4.0, 4.0, contorno);
        }

        // Brazos en alto, agitando las manos.
        for (indice, lado) in [-1.0_f32, 1.0].into_iter().enumerate() {
            let fase = indice as f32 * 1.9 + if pedal > 0.0 { 0.0 } else { 0.8 };
            let hombro = Vec2::new(lado * 18.0, torso_y + 6.0);
            let mano = Vec2::new(lado * 34.0 + (t * 13.0 + fase).sin() * 4.0, torso_y - 24.0 + (t * 11.0 + fase).cos() * 6.0);
            let d = mano - hombro;
            let mut nor = Vec2::new(-d.y, d.x);
            nor /= (nor.x * nor.x + nor.y * nor.y).sqrt().max(0.001);
            if nor.x * lado < 0.0 {
                nor = -nor;
            }
            let codo = (hombro + mano) / 2.0 + nor * 8.0;
            dibujar_brazo(&mut o, &[hombro, codo, mano], claro, oscuro, contorno);
            bloque(&mut o, mano.x - 5.0, mano.y - 5.0, 10.0, 10.0, claro, contorno);
        }

        // Estira y encoge el cuerpo (como el "squash" de la caída).
        let esc_y = 1.0 + 0.09 * (t * 12.0).sin();
        for f in o.iter_mut() {
            for p in f.puntos.iter_mut() {
                p.y *= esc_y;
            }
        }
        o
    }
}

/// Lleva las formas locales a la pantalla: centra el cuerpo, escala, gira
/// `ang` radianes y coloca en `pos`. Con `plano` todas salen de ese color.
fn transformar(local: &[Forma], pos: Vec2, escala: f32, ang: f32, plano: Option<Color>) -> Vec<Forma> {
    local
        .iter()
        .map(|f| Forma {
            puntos: f.puntos.iter().map(|p| pos + rotar((*p + Vec2::new(0.0, 9.0)) * escala, ang)).collect(),
            color: plano.unwrap_or(f.color),
        })
        .collect()
}

/// Brazo pixel-art: celdas de 4 px a lo largo de la polilínea, con contorno
/// y sombra en el borde derecho, igual que los brazos de `player.rs`.
fn dibujar_brazo(o: &mut Vec<Forma>, camino: &[Vec2], claro: Color, oscuro: Color, contorno: Color) {
    let mut celdas: HashSet<(i32, i32)> = HashSet::new();
    for par in camino.windows(2) {
        let (a, b) = (par[0], par[1]);
        let d = b - a;
        let largo = (d.x * d.x + d.y * d.y).sqrt();
        let pasos = (largo / 2.0).ceil().max(1.0) as i32;
        for i in 0..=pasos {
            let p = a + d * (i as f32 / pasos as f32);
            let cx = ((p.x - 4.0) / PX).round() as i32;
            let cy = ((p.y - 4.0) / PX).round() as i32;
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                celdas.insert((cx + dx, cy + dy));
            }
        }
    }
    let mut contorno_celdas: HashSet<(i32, i32)> = HashSet::new();
    for &(x, y) in &celdas {
        for dx in -1..=1 {
            for dy in -1..=1 {
                if !celdas.contains(&(x + dx, y + dy)) {
                    contorno_celdas.insert((x + dx, y + dy));
                }
            }
        }
    }
    let sombra: HashSet<(i32, i32)> = celdas.iter().copied().filter(|&(x, y)| !celdas.contains(&(x + 1, y))).collect();
    pintar_celdas(o, &contorno_celdas, contorno);
    pintar_celdas(o, &celdas, claro);
    pintar_celdas(o, &sombra, oscuro);
}

/// Funde celdas contiguas de una fila en un solo rectángulo.
fn pintar_celdas(o: &mut Vec<Forma>, celdas: &HashSet<(i32, i32)>, color: Color) {
    let mut lista: Vec<(i32, i32)> = celdas.iter().map(|&(x, y)| (y, x)).collect();
    lista.sort_unstable();
    let mut i = 0;
    while i < lista.len() {
        let (y, x) = lista[i];
        let mut fin = x;
        while i + 1 < lista.len() && lista[i + 1] == (y, fin + 1) {
            fin += 1;
            i += 1;
        }
        i += 1;
        o.push(rect_esquina(x as f32 * PX, y as f32 * PX, (fin - x + 1) as f32 * PX, PX, color));
    }
}

// ---------------------------------------------------------------------------
// Volcado a malla de ggez
// ---------------------------------------------------------------------------

/// Triangula cada polígono convexo en abanico, siempre con el mismo sentido
/// de giro, y lo añade a la malla. Devuelve cuántos polígonos se añadieron
/// (si es 0 no hay malla que dibujar).
fn volcar(formas: &[Forma], centro: Vec2, malla: &mut MeshBuilder) -> GameResult<usize> {
    let mut triangulos: Vec<[f32; 2]> = Vec::with_capacity(24);
    let mut cuantas = 0;
    for f in formas {
        let n = f.puntos.len();
        if n < 3 || f.color.a <= 0.003 {
            continue;
        }
        let pts: Vec<Vec2> = f.puntos.iter().map(|p| *p + centro).collect();
        let a = area(&pts);
        if a.abs() < 0.05 {
            continue;
        }
        triangulos.clear();
        for i in 1..n - 1 {
            let (p0, p1, p2) = if a > 0.0 { (pts[0], pts[i], pts[i + 1]) } else { (pts[0], pts[i + 1], pts[i]) };
            triangulos.push([p0.x, p0.y]);
            triangulos.push([p1.x, p1.y]);
            triangulos.push([p2.x, p2.y]);
        }
        malla.triangles(&triangulos, f.color)?;
        cuantas += 1;
    }
    Ok(cuantas)
}

// ---------------------------------------------------------------------------
// Primitivas geométricas
// ---------------------------------------------------------------------------

fn cruz(a: Vec2, b: Vec2) -> f32 {
    a.x * b.y - a.y * b.x
}

fn area(p: &[Vec2]) -> f32 {
    let n = p.len();
    (0..n).map(|i| cruz(p[i], p[(i + 1) % n])).sum::<f32>() * 0.5
}

fn rotar(v: Vec2, ang: f32) -> Vec2 {
    let (s, c) = ang.sin_cos();
    Vec2::new(c * v.x - s * v.y, s * v.x + c * v.y)
}

fn rect_esquina(x: f32, y: f32, ancho: f32, alto: f32, color: Color) -> Forma {
    Forma {
        puntos: vec![Vec2::new(x, y), Vec2::new(x + ancho, y), Vec2::new(x + ancho, y + alto), Vec2::new(x, y + alto)],
        color,
    }
}

// ---------------------------------------------------------------------------
// Pixel-art (rejilla de 4 px, igual que `player.rs`)
// ---------------------------------------------------------------------------

fn snap(v: f32) -> f32 {
    (v / PX).round() * PX
}

fn dim(v: f32) -> f32 {
    (v / PX).round().max(1.0) * PX
}

fn bloque_simple(o: &mut Vec<Forma>, x: f32, y: f32, ancho: f32, alto: f32, color: Color) {
    o.push(rect_esquina(snap(x), snap(y), dim(ancho), dim(alto), color));
}

/// Bloque con contorno de 2 px, como `bloque` de `player.rs`.
fn bloque(o: &mut Vec<Forma>, x: f32, y: f32, ancho: f32, alto: f32, color: Color, contorno: Color) {
    bloque_simple(o, x - 2.0, y - 2.0, ancho + 4.0, alto + 4.0, contorno);
    bloque_simple(o, x, y, ancho, alto, color);
}

// ---------------------------------------------------------------------------
// Color y utilidades numéricas
// ---------------------------------------------------------------------------

fn tono(c: Color, factor: f32) -> Color {
    Color::new((c.r * factor).clamp(0.0, 1.0), (c.g * factor).clamp(0.0, 1.0), (c.b * factor).clamp(0.0, 1.0), c.a)
}

fn hsv(h: f32, s: f32, v: f32, a: f32) -> Color {
    let h = h.rem_euclid(1.0) * 6.0;
    let i = h.floor();
    let f = h - i;
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    let (r, g, b) = match i as i32 {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    Color::new(r, g, b, a)
}

/// Ruido determinista en `[-1, 1]` a partir de un entero.
fn ruido(n: i32, semilla: u32) -> f32 {
    let mut h = (n as u32).wrapping_mul(0x9E37_79B1) ^ semilla.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h as f32 / u32::MAX as f32) * 2.0 - 1.0
}

// ---------------------------------------------------------------------------
// Pruebas
// ---------------------------------------------------------------------------

#[cfg(test)]
mod pruebas {
    use super::*;

    fn simular(anim: &mut AnimacionCaleidoscopio, segundos: f32) {
        for _ in 0..((segundos * 60.0) as usize) {
            anim.actualizar(1.0 / 60.0);
        }
    }

    #[test]
    fn termina_y_con_bucle_no_termina() {
        let mut anim = AnimacionCaleidoscopio::nueva(1, Color::WHITE);
        simular(&mut anim, DURACION_S + 0.1);
        assert!(anim.terminada());
        assert_eq!(anim.progreso(), 1.0);
        let mut bucle = AnimacionCaleidoscopio::nueva(1, Color::WHITE).con_bucle(true);
        simular(&mut bucle, DURACION_S * 2.0);
        assert!(!bucle.terminada());
        assert!(bucle.tiempo() < DURACION_S);
    }

    #[test]
    fn la_paleta_tiene_256_colores_y_separadores() {
        for t in TEMAS.iter() {
            let p = crear_paleta(t.colores, t.separador);
            assert_eq!(p.len(), 256);
            assert_eq!(p[0], t.separador);
        }
    }

    #[test]
    fn el_mapa_del_tunel_cubre_toda_la_paleta() {
        let m = crear_mapa(66, 40, 0);
        assert_eq!(m.len(), 66 * 40);
        assert!(m.iter().min().unwrap() < &16 && m.iter().max().unwrap() > &240);
    }

    #[test]
    fn el_personaje_acaba_tragado_por_el_vortice() {
        let anim = AnimacionCaleidoscopio::nueva(3, Color::from_rgb(90, 170, 255));
        let (ancho, alto) = (960.0, 720.0);
        let inicio = anim.inicio(ancho, alto);
        let ini = anim.pose_en(0.0, ancho, alto, inicio).unwrap();
        assert!((ini.x - inicio.x).abs() < 1e-3 && (ini.escala - 1.0).abs() < 1e-3);
        assert!(anim.pose_en(DURACION_CAIDA - 0.01, ancho, alto, inicio).unwrap().escala < 0.05);
        assert!(anim.pose_en(DURACION_CAIDA + 0.01, ancho, alto, inicio).is_none());
    }

    #[test]
    fn todos_los_fotogramas_son_finitos_y_del_tamano_correcto() {
        let mut anim = AnimacionCaleidoscopio::nueva(42, Color::from_rgb(120, 80, 200));
        let (ancho, alto) = (960.0, 720.0);
        let g = geometria(ancho, alto);
        let cache = Cache::nuevo(g.ww, g.hh);
        for _ in 0..((DURACION_S * 60.0) as usize + 2) {
            anim.actualizar(1.0 / 60.0);
            let rgba = anim.rgba(&cache, &g, ancho, alto);
            assert_eq!(rgba.len(), (g.ww * g.hh * 4) as usize);
            for f in anim.formas_personaje(&g, ancho, alto) {
                assert!(f.puntos.iter().all(|p| p.x.is_finite() && p.y.is_finite()));
            }
        }
    }

    #[test]
    fn con_iris_de_entrada_el_primer_fotograma_deja_ver_el_mundo() {
        let anim = AnimacionCaleidoscopio::nueva(9, Color::WHITE);
        let (ancho, alto) = (960.0, 720.0);
        let g = geometria(ancho, alto);
        let cache = Cache::nuevo(g.ww, g.hh);
        let rgba = anim.rgba(&cache, &g, ancho, alto);
        let transparentes = rgba.chunks(4).filter(|p| p[3] == 0).count();
        assert!(transparentes > rgba.len() / 8, "el iris debería estar casi cerrado");
        let sin = AnimacionCaleidoscopio::nueva(9, Color::WHITE).con_captura(false);
        assert!(sin.rgba(&cache, &g, ancho, alto).chunks(4).all(|p| p[3] == 255));
    }

    #[test]
    fn el_cierre_final_deja_la_pantalla_negra() {
        let mut anim = AnimacionCaleidoscopio::nueva(5, Color::WHITE).con_captura(false);
        simular(&mut anim, DURACION_S);
        let (ancho, alto) = (960.0, 720.0);
        let g = geometria(ancho, alto);
        let cache = Cache::nuevo(g.ww, g.hh);
        let rgba = anim.rgba(&cache, &g, ancho, alto);
        assert!(rgba.chunks(4).all(|p| p[0] == 0 && p[1] == 0 && p[2] == 0));
    }

    #[test]
    fn color_a_hsv_da_los_primarios() {
        assert_eq!(hsv_rgb(0.0, 1.0, 1.0), [255, 0, 0]);
        assert_eq!(hsv_rgb(1.0 / 3.0, 1.0, 1.0)[1], 255);
    }
}
//! Transición caricaturesca entre niveles, portada de `transicion.py` (pygame) a ggez.
//!
//! La cámara viaja con el personaje: el nivel viejo se desliza a la izquierda
//! mientras entra el nuevo, el personaje salta por la costura y cae con rebotes
//! sobre la primera plataforma. Un foco (iris) sigue al personaje y una cara
//! caricaturesca aparece encima, reaccionando a lo que ve.
//!
//! # Diferencias con la versión pygame
//!
//! * No hay supermuestreo, `smoothscale` ni `rotozoom`: la cara es un retrato
//!   dibujado a mano, pintado en píxeles gordos sobre un rectángulo centrado en
//!   el origen y colocado con `DrawParam` (posición, giro y squash & stretch).
//! * El contenido de la cara (trazo tembloroso, grano, parpadeo, gesto) se
//!   reconstruye cada `INTERVALO_PINTADO` ms ("animar a doses"); el
//!   movimiento, el temblor y la cámara van fluidos a todos los FPS.
//! * La cara tiene ocho paletas; la semilla elige una en cada transición.
//! * El iris se hace con anillos concéntricos de alfa decreciente.
//!
//! # Integración en el bucle del juego
//!
//! ```ignore
//! // Al salir por la derecha:
//! let mut t = Transicion::new(ParamsTransicion { /* ... */ });
//! // sonido (opcional): construir una vez y reproducir
//! let wav = t.sonido_wav(44_100);
//! let mut sonido = ggez::audio::Source::from_data(ctx, ggez::audio::SoundData::from_bytes(&wav))?;
//! sonido.play_detached(ctx)?;
//!
//! // update():
//! let s = t.actualizar(dt, jugador.alto());
//! jugador.centro = s.centro;
//! jugador.color = s.color;
//! if s.finalizada { jugador.vel_y = 0.0; /* devolver controles */ }
//! for fuerza in t.recoger_impactos() { camara.sacudir(fuerza); }
//!
//! // draw():
//! let d = t.desplazamiento_camara();
//! // 1) nivel viejo en x = -d, 2) nivel nuevo en x = ANCHO - d
//! t.dibujar(ctx, &mut canvas)?;   // foco + estallido + cara
//! // 3) dibujar al jugador DESPUÉS, para que quede sobre la oscuridad
//! ```

use crate::game::{ALTO, ANCHO};
use crate::physics::con_alfa;
use ggez::glam::Vec2;
use ggez::graphics::{
    Canvas, Color, DrawMode, DrawParam, Image, ImageFormat, Mesh, MeshBuilder, MeshData, Rect,
    Sampler, Vertex,
};
use ggez::{Context, GameResult};
use std::f32::consts::{PI, TAU};

// ----------------------------------------------------------------------
// Constantes de diseño
// ----------------------------------------------------------------------

/// Tamaño lógico de la cara. Se usa para colocarla y para el estallido.
const CARA_ANCHO: f32 = 200.0;
const CARA_ALTO: f32 = 196.0;
const RADIO_ESTALLIDO: f32 = 260.0;

const PANTALLA_ANCHO: f32 = ANCHO as f32;
const PANTALLA_ALTO: f32 = ALTO as f32;

const DURACION_SALIDA: f32 = 250.0;
const DURACION_ENTRADA: f32 = 550.0;
/// En el modo infinito la transición es más corta.
const FACTOR_DURACION_INFINITO: f32 = 0.72;

const NUM_PUNTAS: f32 = 9.0;
const ESCALA_CARA: f32 = 1.3;
const ESCALA_ESTALLIDO: f32 = 1.75;
/// Cada cuántos ms se reconstruye el mesh de la cara (33 ms = 30 por segundo).
const INTERVALO_PINTADO: f32 = 33.0;

const USAR_IRIS: bool = true;
/// Opacidad máxima de la oscuridad del iris (200/255 en la versión pygame).
const ALFA_CORTINA: f32 = 200.0 / 255.0;
const RADIO_IRIS_MIN: f32 = 120.0;

const CAMARA_INICIO: f32 = 0.00;
const CAMARA_FIN: f32 = 0.94;
/// Instante (fracción) en que el personaje termina el salto en arco.
const T_VUELO: f32 = 0.55;
const ALTURA_CAIDA: f32 = 170.0;
/// (fracción de la caída en que ocurre cada contacto, intensidad de la sacudida)
const IMPACTOS: [(f32, f32); 4] = [(1.0 / 2.75, 5.0), (2.0 / 2.75, 3.2), (2.5 / 2.75, 2.0), (1.0, 1.2)];

const NIVEL_INICIO_TRISTEZA: u32 = 10;
const NIVEL_TRISTEZA_MAXIMA: u32 = 18;
const NIVEL_CANSANCIO: u32 = 30;

const NIVEL_INICIO_EUFORIA: u32 = 1;
const NIVEL_EUFORIA_MAXIMA: u32 = 15;
const EUFORIA_MINIMA: f32 = 0.35;

const BLANCO: Color = Color::new(1.0, 1.0, 1.0, 1.0);

// ----------------------------------------------------------------------
// Utilidades
// ----------------------------------------------------------------------

fn limitar(valor: f32, minimo: f32, maximo: f32) -> f32 {
    valor.max(minimo).min(maximo)
}

fn l01(valor: f32) -> f32 {
    limitar(valor, 0.0, 1.0)
}

/// smoothstep
fn suave(t: f32) -> f32 {
    let t = l01(t);
    t * t * (3.0 - 2.0 * t)
}

/// easeOutBack: llega, se pasa un poco y vuelve.
fn sale_atras(t: f32, c1: f32) -> f32 {
    let t = l01(t);
    let c3 = c1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

/// easeInBack: primero toma impulso hacia atrás y luego se lanza.
fn entra_atras(t: f32, c1: f32) -> f32 {
    let t = l01(t);
    let c3 = c1 + 1.0;
    c3 * t.powi(3) - c1 * t.powi(2)
}

/// easeOutBounce.
fn rebote_suelo(t: f32) -> f32 {
    let t = l01(t);
    let (n1, d1) = (7.5625, 2.75);
    if t < 1.0 / d1 {
        n1 * t * t
    } else if t < 2.0 / d1 {
        let t = t - 1.5 / d1;
        n1 * t * t + 0.75
    } else if t < 2.5 / d1 {
        let t = t - 2.25 / d1;
        n1 * t * t + 0.9375
    } else {
        let t = t - 2.625 / d1;
        n1 * t * t + 0.984375
    }
}

fn mezclar(a: Color, b: Color, t: f32) -> Color {
    let t = l01(t);
    Color::new(a.r + (b.r - a.r) * t, a.g + (b.g - a.g) * t, a.b + (b.b - a.b) * t, 1.0)
}

/// Hash entero -> [0, 1]. Determinista: la misma semilla da la misma cara.
fn azar(semilla: u32, k: u32) -> f32 {
    let mut x = semilla ^ k.wrapping_mul(0x9E37_79B9);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    (x >> 8) as f32 / 16_777_215.0
}

fn punto_bezier(p0: Vec2, p1: Vec2, p2: Vec2, t: f32) -> Vec2 {
    p0 * ((1.0 - t) * (1.0 - t)) + p1 * (2.0 * (1.0 - t) * t) + p2 * (t * t)
}

// ----------------------------------------------------------------------
// Primitivas de dibujo sobre MeshBuilder
// ----------------------------------------------------------------------

/// Rellena una forma (posiblemente cóncava) como abanico desde `centro`.
fn abanico(m: &mut MeshBuilder, color: Color, centro: Vec2, borde: &[Vec2]) -> GameResult {
    let n = borde.len();
    if n < 3 {
        return Ok(());
    }
    let mut tris = Vec::with_capacity(n * 3);
    for i in 0..n {
        tris.push(centro);
        tris.push(borde[i]);
        tris.push(borde[(i + 1) % n]);
    }
    m.triangles(&tris, color)?;
    Ok(())
}

/// La cara: el retrato dibujado a mano, rasterizado en píxeles gordos con
/// grano y sombras tramadas. Fuera de la cabeza la imagen es transparente.
mod retrato {
    type P = (f32, f32);

    const NADA: u8 = 0;
    const PAPEL: u8 = 1;
    const TINTA: u8 = 2;
    const ROSA: u8 = 3;
    const MAGENTA: u8 = 4;
    const VINO: u8 = 5;
    const GRANO: u8 = 6;
    const IRIS: u8 = 7;
    const PELO: u8 = 8;
    const BLANCO_OJO: u8 = 9;

    pub const PALETAS: usize = 8;

    /// Colores de cada variante: piel, tinta, rubor, sombra, fondo, grano, iris y pelo.
    const VARIANTES: [[[u8; 3]; 8]; PALETAS] = [
        // coral
        [[255,190,160],[46,16,34],[255,112,128],[214,52,100],[112,20,66],[240,168,144],[38,190,180],[120,32,96]],
        // menta
        [[168,232,190],[12,38,40],[84,200,170],[20,140,138],[10,74,84],[146,212,172],[255,196,40],[28,92,80]],
        // lavanda
        [[210,190,255],[32,18,62],[176,132,250],[124,72,214],[66,30,130],[192,172,236],[255,120,170],[72,44,160]],
        // mostaza
        [[255,218,112],[54,28,12],[255,160,48],[224,96,24],[132,44,16],[236,196,94],[60,150,230],[150,64,20]],
        // cielo
        [[164,220,255],[14,28,58],[104,170,250],[52,106,220],[24,48,130],[144,200,238],[255,128,60],[30,62,150]],
        // chicle
        [[255,184,224],[44,12,40],[255,116,200],[222,36,146],[120,14,90],[238,164,206],[132,214,60],[80,30,130]],
        // lima
        [[216,240,110],[30,40,10],[168,210,40],[96,156,30],[44,90,26],[196,220,92],[210,70,220],[50,100,36]],
        // tomate
        [[255,146,110],[48,10,14],[245,80,62],[190,30,48],[100,8,36],[236,128,96],[255,224,70],[64,18,48]],
    ];

    /// Paleta lista para pintar; la tristeza y el cansancio la agrisan.
    pub fn paleta(variante: usize, apagado: f32) -> [[u8; 3]; 10] {
        let v = VARIANTES[variante % PALETAS];
        let gris = |c: [u8; 3]| {
            let l = 0.3 * c[0] as f32 + 0.59 * c[1] as f32 + 0.11 * c[2] as f32;
            c.map(|x| (x as f32 + (l - x as f32) * 0.6 * apagado.clamp(0.0, 1.0)) as u8)
        };
        [
            [0, 0, 0], gris(v[0]), v[1], gris(v[2]), gris(v[3]), gris(v[4]),
            gris(v[5]), gris(v[6]), gris(v[7]), [252, 250, 244],
        ]
    }

    /// Unidades de la cara (las de la transición) que mide cada píxel gordo.
    pub const PIXEL: f32 = 1.8;
    pub const W: i32 = 202;
    pub const H: i32 = 180;
    /// Unidades de la cara por cada unidad del escaneo.
    const K: f32 = 0.222;
    const CENTRO: P = (462.0, 510.0);

    /// Lo que la transición le pide a la cara en cada repintado.
    #[derive(Debug, Clone, Copy, Default)]
    pub struct Expresion {
        pub ms: f32,
        pub gesto: f32,
        pub cierre: f32,
        pub tristeza: f32,
        pub cansancio: f32,
        pub euforia: f32,
        pub mirada: (f32, f32),
        pub arrastre: f32,
        pub variante: usize,
    }

    fn azar(a: i32, b: i32, c: i32) -> f32 {
        let mut h = (a as u32).wrapping_mul(374_761_393)
            ^ (b as u32).wrapping_mul(668_265_263)
            ^ (c as u32).wrapping_mul(2_246_822_519);
        h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
        ((h ^ (h >> 16)) & 0xff_ffff) as f32 / 16_777_216.0
    }

    struct Lienzo {
        px: Vec<u8>,
    }

    impl Lienzo {
        fn pantalla(p: P) -> P {
            let s = K / PIXEL;
            ((p.0 - CENTRO.0) * s + W as f32 / 2.0, (p.1 - CENTRO.1) * s + H as f32 / 2.0)
        }

        fn punto(&mut self, x: i32, y: i32, color: u8) {
            if x >= 0 && y >= 0 && x < W && y < H {
                self.px[(y * W + x) as usize] = color;
            }
        }

        /// Trazo de borde duro; `grosor` va en unidades del escaneo.
        fn trazo(&mut self, pts: &[P], grosor: f32, color: u8) {
            let r = (grosor * K / PIXEL * 0.5).max(0.55);
            let q: Vec<P> = pts.iter().map(|&p| Self::pantalla(p)).collect();
            for par in q.windows(2) {
                let (a, b) = (par[0], par[1]);
                let pasos = (((b.0 - a.0).hypot(b.1 - a.1)) / 0.5).ceil().max(1.0) as i32;
                for k in 0..=pasos {
                    let t = k as f32 / pasos as f32;
                    let c = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                    for y in (c.1 - r).floor() as i32..=(c.1 + r).ceil() as i32 {
                        for x in (c.0 - r).floor() as i32..=(c.0 + r).ceil() as i32 {
                            if (x as f32 + 0.5 - c.0).hypot(y as f32 + 0.5 - c.1) <= r {
                                self.punto(x, y, color);
                            }
                        }
                    }
                }
            }
        }

        /// Relleno tramado (Bayer 4x4), de densidad `d0` arriba a `d1` abajo.
        fn trama(&mut self, pol: &[P], color: u8, d0: f32, d1: f32) {
            const BAYER: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
            let s: Vec<P> = pol.iter().map(|&p| Self::pantalla(p)).collect();
            let y0 = s.iter().fold(f32::MAX, |m, p| m.min(p.1));
            let y1 = s.iter().fold(f32::MIN, |m, p| m.max(p.1));
            for y in (y0.floor() as i32).max(0)..(y1.ceil() as i32).min(H) {
                let fy = y as f32 + 0.5;
                let mut cortes = Vec::new();
                for i in 0..s.len() {
                    let (a, b) = (s[i], s[(i + 1) % s.len()]);
                    if (a.1 > fy) != (b.1 > fy) {
                        cortes.push(a.0 + (fy - a.1) / (b.1 - a.1) * (b.0 - a.0));
                    }
                }
                cortes.sort_by(|a, b| a.total_cmp(b));
                let d = d0 + (d1 - d0) * ((fy - y0) / (y1 - y0).max(1.0));
                for par in cortes.chunks_exact(2) {
                    for x in (par[0].round() as i32).max(0)..(par[1].round() as i32).min(W) {
                        if d > (BAYER[((y & 3) * 4 + (x & 3)) as usize] as f32 + 0.5) / 16.0 {
                            self.punto(x, y, color);
                        }
                    }
                }
            }
        }

        fn relleno(&mut self, pol: &[P], color: u8) {
            self.trama(pol, color, 1.0, 1.0);
        }

        fn rayado(&mut self, a: P, paso: P, v: P, n: i32) {
            for i in 0..n {
                let p = (a.0 + paso.0 * i as f32, a.1 + paso.1 * i as f32);
                self.trazo(&[p, (p.0 + v.0, p.1 + v.1)], 6.0, TINTA);
            }
        }

        fn lineas(&mut self, grosor: f32, trazos: &[&[P]]) {
            for s in trazos {
                self.trazo(s, grosor, TINTA);
            }
        }
    }

    /// Suaviza un polígono cerrado (Catmull-Rom).
    fn redondear(p: &[P]) -> Vec<P> {
        let n = p.len();
        let mut out = Vec::with_capacity(n * 6);
        for i in 0..n {
            let (a, b, c, d) = (p[(i + n - 1) % n], p[i], p[(i + 1) % n], p[(i + 2) % n]);
            for k in 0..6 {
                let t = k as f32 / 6.0;
                let f = |a: f32, b: f32, c: f32, d: f32| {
                    0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t
                        + (3.0 * b - a - 3.0 * c + d) * t * t * t)
                };
                out.push((f(a.0, b.0, c.0, d.0), f(a.1, b.1, c.1, d.1)));
            }
        }
        out
    }

    /// Contorno continuo alrededor de todo lo dibujado: tinta y un filo blanco.
    fn perfilar(px: &mut [u8]) {
        let base: Vec<bool> = px.iter().map(|&c| c != NADA).collect();
        for y in 0..H {
            for x in 0..W {
                if base[(y * W + x) as usize] {
                    continue;
                }
                let mut cerca = i32::MAX;
                for dy in -3..=3 {
                    for dx in -3..=3 {
                        let (a, b) = (x + dx, y + dy);
                        if a >= 0 && b >= 0 && a < W && b < H && base[(b * W + a) as usize] {
                            cerca = cerca.min(dx * dx + dy * dy);
                        }
                    }
                }
                if cerca <= 5 {
                    px[(y * W + x) as usize] = TINTA;
                } else if cerca <= 10 {
                    px[(y * W + x) as usize] = BLANCO_OJO;
                }
            }
        }
    }

    fn ovalo(cx: f32, cy: f32, rx: f32, ry: f32) -> Vec<P> {
        (0..=20)
            .map(|i| {
                let a = i as f32 / 20.0 * std::f32::consts::TAU;
                (cx + rx * a.cos(), cy + ry * a.sin())
            })
            .collect()
    }

    fn ojos(l: &mut Lienzo, e: &Expresion) {
        let (g, tri, can, eu) = (e.gesto, e.tristeza, e.cansancio, e.euforia);
        let ojo_i: &[P] = &[(135.,330.),(160.,260.),(215.,210.),(300.,185.),(370.,195.),(415.,250.),(440.,330.),(452.,400.),(425.,445.),(380.,465.),(300.,485.),(210.,488.),(160.,460.),(140.,410.),(135.,330.)];
        let ojo_d: &[P] = &[(555.,370.),(575.,300.),(625.,250.),(710.,228.),(800.,245.),(850.,300.),(868.,380.),(850.,440.),(800.,492.),(730.,510.),(650.,490.),(590.,455.),(560.,420.),(555.,370.)];
        for (lado, ojo, cx, cy, radio) in [(-1.0f32, ojo_i, 290.0f32, 335.0f32, 90.0f32), (1.0, ojo_d, 715.0, 362.0, 72.0)] {
            // con el susto los ojos se abultan
            let bulto = 1.0 + 0.10 * g + 0.06 * eu;
            let forma: Vec<P> = ojo.iter().map(|p| (cx + (p.0 - cx) * bulto, cy + (p.1 - cy) * bulto)).collect();
            l.relleno(&forma, BLANCO_OJO);
            // rejilla: se encoge con el susto y la euforia, y sigue al jugador
            let r = radio * (1.0 - 0.22 * g) * (1.0 - 0.38 * eu);
            let tiembla = (e.ms * 0.09 + lado * 2.3).sin() * eu * 26.0;
            let px = cx - lado * 6.0 + e.mirada.0 * 42.0 + tiembla;
            let py = cy - 8.0 + e.mirada.1 * 36.0 + tri * 30.0 + can * 22.0;
            let iris = ovalo(px, py, r, r);
            l.relleno(&iris, IRIS);
            let paso = r / 2.8;
            for k in -2..=2 {
                let d = k as f32 * paso;
                let m = (r * r - d * d).max(0.0).sqrt();
                let q = std::f32::consts::FRAC_1_SQRT_2;
                for s in [1.0f32, -1.0] {
                    l.trazo(&[(px + (d - m) * q * s, py + (-d - m) * q), (px + (d + m) * q * s, py + (-d + m) * q)], 6.0, TINTA);
                }
            }
            l.trazo(&iris, 14.0, TINTA);
            l.relleno(&ovalo(px - r * 0.35, py - r * 0.35, r * 0.24, r * 0.24), BLANCO_OJO);
            if eu > 0.3 {
                for a in [0.5f32, 2.4, 3.9, 5.5] {
                    let p = |k: f32, giro: f32| (cx + (a + giro).cos() * radio * k, cy + (a + giro).sin() * radio * k);
                    l.trazo(&[p(1.3, 0.0), p(1.0, 0.15), p(0.95, 0.05)], 5.0, MAGENTA);
                }
            }
            // párpado: parpadeo, tristeza y cansancio bajan la piel desde arriba
            let caido = (0.40 * tri + 0.50 * can) * (1.0 - g);
            let cerrado = e.cierre.max(caido);
            if cerrado > 0.03 {
                let arriba = forma.iter().fold(f32::MAX, |m, p| m.min(p.1));
                let abajo = forma.iter().fold(f32::MIN, |m, p| m.max(p.1));
                let corte = arriba + (abajo - arriba) * cerrado;
                let parpado: Vec<P> = forma.iter().map(|p| (p.0, p.1.min(corte))).collect();
                l.relleno(&parpado, PAPEL);
                l.trama(&parpado, ROSA, 0.7, 0.35);
                let borde: Vec<P> = forma.iter().filter(|p| p.1 >= corte).map(|p| p.0).fold(
                    [(f32::MAX, corte), (f32::MIN, corte)],
                    |mut b, x| {
                        b[0].0 = b[0].0.min(x);
                        b[1].0 = b[1].0.max(x);
                        b
                    },
                ).to_vec();
                if borde[0].0 < borde[1].0 {
                    l.trazo(&borde, 13.0, TINTA);
                }
            }
            l.trazo(&forma, 14.0, TINTA);
        }
        l.lineas(13.0, &[&[(140.,465.),(190.,505.),(260.,515.),(340.,500.),(420.,460.),(445.,440.)], &[(575.,460.),(640.,505.),(720.,520.),(800.,510.),(835.,475.)]]);
        l.rayado((150.,485.), (20.,3.), (12.,75.), 6);
        l.rayado((268.,505.), (11.,14.), (16.,40.), 6);
        l.rayado((545.,495.), (15.,4.), (-2.,45.), 4);
        l.rayado((718.,545.), (21.,0.), (-10.,42.), 5);
        if can > 0.03 {
            l.trama(&[(150.,520.),(430.,500.),(370.,590.),(200.,590.)], VINO, can * 0.7, 0.1);
            l.trama(&[(580.,520.),(830.,520.),(790.,600.),(640.,600.)], VINO, can * 0.7, 0.1);
        }
    }

    fn cejas(l: &mut Lienzo, e: &Expresion) {
        let sube = -e.gesto * 30.0 - e.euforia * 18.0 + e.cansancio * 14.0;
        let salto = (e.ms * 0.04).sin() * e.euforia * 16.0;
        // con tristeza el extremo interior sube y el exterior cae
        let pena = e.tristeza * 55.0;
        let izq = [(110.,128. + pena * 0.6),(180.,88. + pena * 0.3),(270.,62.),(370.,75. - pena * 0.4),(445.,95. - pena)];
        let der = [(590.,105. - pena),(650.,85. - pena * 0.4),(740.,90.),(835.,115. + pena * 0.3),(895.,160. + pena * 0.6)];
        for (ceja, dy) in [(izq, sube + salto), (der, sube - salto)] {
            let movida: Vec<P> = ceja.iter().map(|p| (p.0, p.1 + dy)).collect();
            l.trazo(&movida, 30.0, TINTA);
        }
        l.rayado((122.,135.), (22.,-5.), (30.,100.), 8);
        l.rayado((285.,80.), (23.,2.), (14.,95.), 8);
        l.rayado((600.,125.), (24.,-3.), (-6.,110.), 10);
    }

    fn boca(l: &mut Lienzo, e: &Expresion) {
        let (g, tri, can, eu) = (e.gesto, e.tristeza, e.cansancio, e.euforia);
        if g > 0.3 {
            // la "O" de sorpresa
            let o = ovalo(487.0, 815.0, 28.0 + 52.0 * g, 10.0 + 68.0 * g);
            l.relleno(&o, VINO);
            l.trazo(&o, 17.0, TINTA);
            return;
        }
        let alegre = (1.0 - g) * (1.0 - tri) * (1.0 - can);
        let curva = -55.0 * alegre + 55.0 * tri * (1.0 - g);
        let labio: Vec<P> = [(360.,800.),(430.,780.),(490.,772.),(545.,778.),(615.,792.)]
            .iter()
            .map(|&(x, y): &P| {
                let u = (x - 488.0) / 128.0;
                (x, y + curva * (u * u - 0.35))
            })
            .collect();
        if eu > 0.0 {
            // sonrisa enorme con dientes
            let abre = 45.0 + 55.0 * eu;
            let mut forma = labio.clone();
            forma.extend(labio.iter().rev().map(|p| {
                let u = (p.0 - 488.0) / 128.0;
                (p.0, p.1 + abre * (1.0 - u * u).max(0.0))
            }));
            l.relleno(&forma, BLANCO_OJO);
            for x in [420.0f32, 460.0, 500.0, 540.0] {
                l.trazo(&[(x, 780.0), (x, 780.0 + abre * 0.8)], 5.0, TINTA);
            }
            forma.push(forma[0]);
            l.trazo(&forma, 17.0, TINTA);
        } else {
            l.trazo(&labio, 17.0, TINTA);
        }
        l.lineas(12.0, &[&[(450.,865.),(490.,860.),(548.,865.)]]);
        l.rayado((462.,872.), (17.,0.), (-4.,28.), 5);
    }

    fn gota(l: &mut Lienzo, x: f32, y: f32, r: f32) {
        let g = [(x, y - r * 2.2), (x + r, y), (x + r * 0.6, y + r * 0.8), (x - r * 0.6, y + r * 0.8), (x - r, y), (x, y - r * 2.2)];
        l.relleno(&g, PAPEL);
        l.trama(&g, ROSA, 0.0, 0.8);
        l.trazo(&g, 10.0, TINTA);
    }

    /// Imagen RGBA de W x H píxeles. `gotas` son (x, y, radio) en unidades de la cara.
    pub fn cuadro(e: &Expresion, gotas: &[(f32, f32, f32)]) -> Vec<u8> {
        let (tri, can, eu) = (e.tristeza, e.cansancio, e.euforia);
        let mut l = Lienzo { px: vec![NADA; (W * H) as usize] };

        let cara: &[P] = &[(20.,120.),(80.,60.),(200.,40.),(420.,50.),(520.,40.),(700.,55.),(830.,100.),(900.,190.),(920.,300.),(895.,560.),(870.,700.),(835.,790.),(760.,865.),(660.,935.),(580.,975.),(500.,990.),(400.,980.),(320.,940.),(215.,860.),(130.,775.),(95.,690.),(50.,450.),(10.,300.),(20.,120.)];
        for x in [38.0, 896.0] {
            let oreja = ovalo(x, 470.0, 55.0, 90.0);
            l.relleno(&oreja, PAPEL);
            l.trazo(&oreja, 12.0, TINTA);
        }
        let cara = redondear(&cara[..cara.len() - 1]);
        l.relleno(&cara, PAPEL);

        // rubor: se apaga con el cansancio y la tristeza, se enciende con la euforia
        let rubor = (1.0 - 0.8 * can) * (1.0 - 0.6 * tri) * (1.0 + 0.6 * eu);
        l.trama(&[(380.,110.),(560.,110.),(555.,300.),(580.,430.),(600.,620.),(580.,720.),(620.,900.),(520.,985.),(380.,970.),(300.,850.),(310.,720.),(400.,640.),(330.,520.),(380.,420.),(450.,300.)], ROSA, 0.2 * rubor, 0.6 * rubor);
        l.trama(&[(95.,640.),(130.,775.),(320.,940.),(260.,850.),(160.,720.)], MAGENTA, 0.2, 0.5);
        l.trama(&[(300.,880.),(420.,950.),(560.,950.),(660.,900.),(580.,975.),(400.,980.)], MAGENTA, 0.3, 0.8);
        if eu > 0.0 {
            for x in [190.0, 735.0] {
                l.trama(&ovalo(x, 660.0, 90.0, 55.0), MAGENTA, 0.6 * eu, 0.6 * eu);
            }
        }

        ojos(&mut l, e);
        cejas(&mut l, e);

        // tabique arrugado, mejillas y nariz
        for (i, (y, x0, x1)) in [(230.,465.,545.),(302.,450.,550.),(368.,455.,548.),(435.,450.,555.),(495.,390.,545.),(550.,350.,550.),(608.,410.,545.)].iter().enumerate() {
            let medio = (x0 + x1) / 2.0;
            let v = (e.ms * 0.012 + i as f32).sin() * 4.0;
            l.trazo(&[(*x0, *y + 14.0), (medio - 18.0, *y - 2.0 + v), (medio + 20.0, *y + 4.0), (*x1, *y - 10.0)], 7.0, TINTA);
        }
        l.lineas(10.0, &[&[(246.,605.),(252.,635.)], &[(228.,740.),(230.,775.)], &[(682.,725.),(677.,758.)], &[(725.,722.),(718.,765.)], &[(365.,690.),(330.,720.),(300.,770.),(285.,825.)]]);
        l.lineas(19.0, &[&[(418.,645.),(450.,652.),(490.,665.),(520.,650.),(550.,638.)]]);
        l.rayado((420.,660.), (20.,2.), (2.,46.), 6);

        boca(&mut l, e);

        // pelo: una sola masa de mechones que se retrasa respecto a la cabeza
        let mut pelo: Vec<P> = vec![(40.0, 300.0)];
        for i in 0..13 {
            let x = 40.0 + i as f32 * 71.0;
            let arco = ((x - 462.0) / 430.0).powi(2);
            let onda = (e.ms * 0.012 + i as f32 * 1.7).sin() * (6.0 + 14.0 * eu) * (1.0 - 0.7 * can);
            let punta = -35.0 - 55.0 * eu + 130.0 * arco + onda + e.arrastre * 30.0;
            pelo.push((x + 10.0, punta));
            pelo.push((x + 52.0, 40.0 + 90.0 * arco));
        }
        pelo.extend([(915.0, 300.0), (860.0, 190.0), (740.0, 72.0), (600.0, 58.0), (462.0, 90.0), (330.0, 50.0), (190.0, 70.0), (90.0, 170.0)]);
        l.relleno(&pelo, PELO);
        pelo.push(pelo[0]);
        l.trazo(&pelo, 14.0, TINTA);

        // lágrima en los niveles más tristes
        let llanto = ((tri - 0.6) / 0.4).clamp(0.0, 1.0);
        if llanto > 0.0 {
            let cae = (e.ms / 700.0).fract();
            gota(&mut l, 760.0, 540.0 + cae * 230.0, 22.0 + 18.0 * llanto);
        }
        for &(x, y, r) in gotas {
            gota(&mut l, CENTRO.0 + x / K, CENTRO.1 + y / K, r / K);
        }
        // rayitas de vibración de la euforia
        if eu > 0.0 {
            let c = (e.ms / 60.0) as i32;
            for i in 0..(8.0 + 10.0 * eu) as i32 {
                if (c + i) % 3 == 0 {
                    continue;
                }
                let a = i as f32 * 2.399 + azar(i, c, 6) * 0.3;
                let p = |k: f32| (462.0 + a.cos() * 525.0 * k, 510.0 + a.sin() * 530.0 * k);
                l.trazo(&[p(1.04), p(1.12 + 0.14 * eu)], 20.0, if i % 2 == 0 { ROSA } else { PAPEL });
            }
        }

        perfilar(&mut l.px);
        let colores = paleta(e.variante, tri.max(can));
        // grano animado sobre la piel
        let grano = (e.ms / 50.0) as i32;
        let mut rgba = Vec::with_capacity((W * H * 4) as usize);
        for y in 0..H {
            for x in 0..W {
                let mut c = l.px[(y * W + x) as usize];
                if c == PAPEL && azar(x, y, grano) < 0.05 {
                    c = GRANO;
                }
                let [r, g, b] = colores[c as usize];
                rgba.extend_from_slice(&[r, g, b, if c == NADA { 0 } else { 255 }]);
            }
        }
        rgba
    }
}

// ----------------------------------------------------------------------
// Tipos públicos
// ----------------------------------------------------------------------

/// Datos para crear la transición.
#[derive(Debug, Clone)]
pub struct ParamsTransicion {
    /// Colores del personaje antes y después (se mezclan al cruzar).
    pub color_origen: Color,
    pub color_destino: Color,
    /// Centro del personaje al salir del nivel viejo (coordenadas de pantalla).
    pub posicion_origen: Vec2,
    /// Centro del personaje en el nivel nuevo.
    pub posicion_spawn: Vec2,
    /// Número del nivel nuevo (define cuánta tristeza/cansancio muestra).
    pub nivel: u32,
    /// `y` de la parte alta de la plataforma donde aterriza el personaje.
    pub suelo_spawn: Option<f32>,
    /// Sin tristeza ni cansancio: la cara se vuelve cada vez más eufórica.
    pub modo_infinito: bool,
    /// Semilla del azar (matiz, temblor, estallido...). Usa algo cambiante.
    pub semilla: u32,
}

/// Lo que el juego debe aplicar al personaje en cada fotograma.
#[derive(Debug, Clone, Copy)]
pub struct SalidaJugador {
    /// Centro del personaje en coordenadas de pantalla.
    pub centro: Vec2,
    pub color: Color,
    /// `true` cuando terminó: el juego puede devolver los controles.
    pub finalizada: bool,
}

#[derive(Debug, Clone, Copy)]
struct Estado {
    escala: f32,
    /// >0 estira en vertical, <0 aplasta (conserva el volumen).
    estirar: f32,
    /// 1 = sorpresa, 0 = sonrisa (o puchero / cara cansada).
    gesto: f32,
    /// Grados de giro de la cabeza.
    inclinacion: f32,
    /// 1 = abierto (nivel visible), 0 = cerrado del todo.
    iris: f32,
    temblor: f32,
}

#[derive(Debug, Clone, Copy)]
struct Gota {
    lado: f32,
    vx: f32,
    vy: f32,
    retraso: f32,
    tamano: f32,
}

pub struct Transicion {
    color_origen: Color,
    color_destino: Color,
    posicion_origen: Vec2,
    posicion_spawn: Vec2,
    suelo_spawn: Option<f32>,

    tristeza: f32,
    cansancio: f32,
    euforia: f32,
    /// Falta de energía en la animación (tristeza y cansancio comparten "volumen bajo").
    apatia: f32,

    semilla: u32,
    variante: usize,
    dur_salida: f32,
    dur_entrada: f32,
    t_parpadeo: f32,
    gotas: Vec<Gota>,

    // Estado de ejecución.
    ms: f32,
    dt: f32,
    y_suelo: f32,
    impactos_vistos: usize,
    impactos_pendientes: Vec<f32>,
    pos_jugador: Vec2,
    pos_cara: Option<Vec2>,
    mirada: Vec2,
    finalizada: bool,

    // Cachés gráficos.
    cara: Option<(Mesh, Image)>,
    ms_cara: f32,
    estallido: Option<Mesh>,
}

impl Transicion {
    pub fn new(p: ParamsTransicion) -> Self {
        let nivel = p.nivel;
        let (mut tristeza, mut cansancio) = if nivel >= NIVEL_CANSANCIO {
            (0.0, 1.0)
        } else if nivel < NIVEL_INICIO_TRISTEZA {
            (0.0, 0.0)
        } else {
            let rango = (NIVEL_TRISTEZA_MAXIMA - NIVEL_INICIO_TRISTEZA).max(1) as f32;
            (l01((nivel - NIVEL_INICIO_TRISTEZA) as f32 / rango), 0.0)
        };

        let mut euforia = 0.0;
        let (mut dur_salida, mut dur_entrada) = (DURACION_SALIDA, DURACION_ENTRADA);
        if p.modo_infinito {
            tristeza = 0.0;
            cansancio = 0.0;
            let rango = (NIVEL_EUFORIA_MAXIMA - NIVEL_INICIO_EUFORIA).max(1) as f32;
            let avance = l01(nivel.saturating_sub(NIVEL_INICIO_EUFORIA) as f32 / rango);
            euforia = EUFORIA_MINIMA + (1.0 - EUFORIA_MINIMA) * avance;
            dur_salida = (dur_salida * FACTOR_DURACION_INFINITO).floor();
            dur_entrada = (dur_entrada * FACTOR_DURACION_INFINITO).floor();
        }
        let apatia = tristeza.max(cansancio * 0.7);

        let semilla = p.semilla;
        let t_parpadeo = dur_salida + dur_entrada * (0.38 + 0.14 * azar(semilla, 40));

        let mut gotas = vec![
            Gota { lado: -1.0, vx: 80.0, vy: -150.0, retraso: 0.00, tamano: 1.00 },
            Gota { lado: 1.0, vx: 95.0, vy: -130.0, retraso: 0.06, tamano: 1.15 },
            Gota { lado: 1.0, vx: 55.0, vy: -175.0, retraso: 0.14, tamano: 0.75 },
        ];
        if euforia > 0.0 {
            gotas.extend_from_slice(&[
                Gota { lado: -1.0, vx: 120.0, vy: -190.0, retraso: 0.03, tamano: 0.90 },
                Gota { lado: -1.0, vx: 60.0, vy: -120.0, retraso: 0.10, tamano: 0.80 },
                Gota { lado: 1.0, vx: 130.0, vy: -160.0, retraso: 0.20, tamano: 1.00 },
            ]);
        }

        Transicion {
            color_origen: p.color_origen,
            color_destino: p.color_destino,
            posicion_origen: p.posicion_origen,
            posicion_spawn: p.posicion_spawn,
            suelo_spawn: p.suelo_spawn,
            tristeza,
            cansancio,
            euforia,
            apatia,
            semilla,
            variante: semilla as usize % retrato::PALETAS,
            dur_salida,
            dur_entrada,
            t_parpadeo,
            gotas,
            ms: 0.0,
            dt: 0.0,
            y_suelo: p.posicion_spawn.y,
            impactos_vistos: 0,
            impactos_pendientes: Vec::new(),
            pos_jugador: p.posicion_origen,
            pos_cara: None,
            mirada: Vec2::ZERO,
            finalizada: false,
            cara: None,
            ms_cara: -1.0e9,
            estallido: None,
        }
    }

    pub fn duracion_total(&self) -> f32 {
        self.dur_salida + self.dur_entrada
    }

    pub fn finalizada(&self) -> bool {
        self.finalizada
    }

    // ------------------------------------------------------------------
    // Línea de tiempo
    // ------------------------------------------------------------------

    /// Estado de la animación en el instante `ms`. Función pura del tiempo.
    fn estado(&self, ms: f32) -> Estado {
        let tri = self.apatia;
        let eu = self.euforia;
        if ms < self.dur_salida {
            let u = ms / self.dur_salida;
            return Estado {
                escala: ESCALA_CARA * sale_atras(u, 2.6 * (1.0 - tri * 0.6) * (1.0 + eu * 0.6)),
                estirar: 0.30 * (1.0 - u).powi(2) * (1.0 - tri * 0.5) * (1.0 + eu * 0.9),
                gesto: suave(u),
                inclinacion: (u * PI).sin() * 9.0 * (1.0 - tri * 0.5) * (1.0 + eu * 1.2),
                iris: 1.0 - suave(u),
                temblor: eu * 0.6,
            };
        }

        let v = ((ms - self.dur_salida) / self.dur_entrada).min(1.0);
        let entrada = suave(v);
        // Resorte amortiguado: aplasta, estira, aplasta... cada vez menos.
        let resorte = (-(5.0 - 3.3 * eu) * v).exp() * (TAU * (2.2 + 3.3 * eu) * v).sin();
        let salida = (v - 0.62) / 0.38;
        // Risa nerviosa: la boca late entre la "O" y la sonrisa enorme.
        let risa = eu * 0.24 * (0.5 + 0.5 * (ms * 0.05).sin()) * suave((v - 0.2) / 0.2);
        Estado {
            escala: ESCALA_CARA * (1.0 - entra_atras(salida, 1.9 * (1.0 - tri * 0.8))),
            estirar: 0.32 * resorte * (1.0 - tri * 0.55) * (1.0 + eu * 0.8),
            gesto: l01(1.0 - suave((v - 0.10) / 0.45) + risa),
            inclinacion: (entrada * PI * 2.2).sin() * (1.0 - entrada) * 14.0 * (1.0 - tri * 0.6) * (1.0 + eu)
                + eu * 4.0 * (ms * 0.04).sin(),
            iris: suave((v - 0.06) / 0.74),
            temblor: (1.0 - v / (0.30 + 0.65 * eu)).max(0.0),
        }
    }

    // ------------------------------------------------------------------
    // Cámara y recorrido del personaje
    // ------------------------------------------------------------------

    fn progreso_camara_en(&self, ms: f32) -> f32 {
        let t = ms / self.duracion_total();
        if CAMARA_FIN <= CAMARA_INICIO {
            return 0.0;
        }
        let u = l01((t - CAMARA_INICIO) / (CAMARA_FIN - CAMARA_INICIO));
        // Smootherstep + un poco de lineal para no arrancar ni frenar en seco.
        let base = u * u * u * (u * (u * 6.0 - 15.0) + 10.0);
        base * 0.92 + u * 0.08
    }

    /// 0 a 1: cuánto se ha desplazado ya la cámara hacia el nivel nuevo.
    pub fn progreso_camara(&self) -> f32 {
        self.progreso_camara_en(self.ms)
    }

    /// Píxeles que se desplaza la cámara hacia la derecha (0 a ancho).
    /// El nivel viejo va en `x = -d` y el nuevo en `x = ANCHO - d`.
    pub fn desplazamiento_camara(&self) -> f32 {
        PANTALLA_ANCHO * self.progreso_camara_en(self.ms)
    }

    /// Posición del personaje en el "mundo" de dos niveles contiguos.
    fn posicion_mundo(&self, ms: f32) -> Vec2 {
        let t = l01(ms / self.duracion_total());
        let p0 = self.posicion_origen;
        let x1 = PANTALLA_ANCHO + self.posicion_spawn.x;
        let y_alto = self.y_suelo - ALTURA_CAIDA;
        if t < T_VUELO {
            let s = suave(t / T_VUELO);
            let control = Vec2::new(p0.x + 36.0, (p0.y.min(y_alto) - 82.0).max(30.0));
            return punto_bezier(p0, control, Vec2::new(x1, y_alto), s);
        }
        let ventana = (CAMARA_FIN - T_VUELO).max(0.08);
        let k = rebote_suelo((t - T_VUELO) / ventana);
        Vec2::new(x1, y_alto + (self.y_suelo - y_alto) * k)
    }

    fn registrar_impactos(&mut self, ms: f32) {
        let t = ms / self.duracion_total();
        while self.impactos_vistos < IMPACTOS.len() {
            let (fraccion, fuerza) = IMPACTOS[self.impactos_vistos];
            if t < T_VUELO + (CAMARA_FIN - T_VUELO) * fraccion {
                break;
            }
            self.impactos_pendientes
                .push(fuerza * (1.0 - self.apatia * 0.4) * (1.0 + self.euforia * 0.9));
            self.impactos_vistos += 1;
        }
    }

    /// Devuelve (y vacía) la fuerza de los rebotes ocurridos desde la última
    /// llamada. Sirve para sacudir la cámara en cada aterrizaje.
    pub fn recoger_impactos(&mut self) -> Vec<f32> {
        std::mem::take(&mut self.impactos_pendientes)
    }

    /// Avanza la transición `dt` segundos y devuelve qué hacer con el personaje.
    pub fn actualizar(&mut self, dt: f32, alto_jugador: f32) -> SalidaJugador {
        self.dt = dt.max(0.0);
        self.ms += self.dt * 1000.0;
        if let Some(suelo) = self.suelo_spawn {
            // Los pies quedan sobre la plataforma (1 px de aire).
            self.y_suelo = suelo - alto_jugador / 2.0 - 1.0;
        }

        let total = self.duracion_total();
        let salida = if self.ms < total {
            let ms = self.ms;
            let mundo = self.posicion_mundo(ms);
            let centro = Vec2::new(mundo.x - PANTALLA_ANCHO * self.progreso_camara_en(ms), mundo.y);
            let mezcla = suave(self.progreso_camara_en(ms));
            self.registrar_impactos(ms);
            SalidaJugador {
                centro,
                color: mezclar(self.color_origen, self.color_destino, mezcla),
                finalizada: false,
            }
        } else {
            self.registrar_impactos(total);
            self.finalizada = true;
            SalidaJugador {
                centro: Vec2::new(self.posicion_spawn.x, self.y_suelo),
                color: self.color_destino,
                finalizada: true,
            }
        };
        self.pos_jugador = salida.centro;
        salida
    }

    // ------------------------------------------------------------------
    // Dibujo general
    // ------------------------------------------------------------------

    /// Dibuja el foco, el estallido y la cara. Llamar con los dos niveles ya
    /// dibujados y **antes** de dibujar al personaje.
    pub fn dibujar(&mut self, ctx: &Context, canvas: &mut Canvas) -> GameResult {
        let ms = self.ms;
        let dt = self.dt;
        let est = self.estado(ms);

        if let Some(m) = self.cortina(est.iris)? {
            let mesh = Mesh::from_data(ctx, m.build());
            canvas.draw(&mesh, DrawParam::default());
        }
        if est.escala < 0.03 {
            return Ok(());
        }

        let centro = self.centro_cara(dt);
        self.actualizar_mirada(centro, dt);

        // Estallido detrás de la cabeza.
        if self.estallido.is_none() {
            self.estallido = Some(self.crear_estallido(ctx)?);
        }
        if let Some((escala, alfa)) = self.params_estallido(&est, ms) {
            if let Some(mesh) = &self.estallido {
                let giro = ms * 0.03 * (1.0 + self.euforia * 3.0);
                canvas.draw(
                    mesh,
                    DrawParam::new()
                        .dest(centro)
                        .rotation(-giro.to_radians())
                        .scale(Vec2::splat(escala))
                        .color(Color::new(1.0, 1.0, 1.0, alfa)),
                );
            }
        }

        // La cara: el contenido se rehace cada INTERVALO_PINTADO ms...
        if self.cara.is_none() || ms - self.ms_cara >= INTERVALO_PINTADO {
            self.ms_cara = ms;
            let anterior = self.estado((ms - 45.0).max(0.0));
            self.cara = Some(self.construir_cara(ctx, ms, &est, &anterior));
        }

        // ...pero su colocación va por fotograma (movimiento fluido).
        // Squash & stretch: el volumen se conserva (ancho * alto constante).
        let k = (1.0 + est.estirar).max(0.6);
        let (sx, sy) = (est.escala / k, est.escala * k);
        // Al estirarse la cara "se apoya" en su base; si está decaída, deja caer la cabeza.
        let apoyo = (est.escala - sy) * CARA_ALTO * 0.5 * 0.6;
        let caida_cabeza = self.apatia * CARA_ALTO * est.escala * 0.06;
        // Temblor de susto.
        let eu = self.euforia;
        let intensidad = est.temblor * (1.0 - self.apatia * 0.5);
        let tx = (ms * (0.11 + 0.10 * eu)).sin() * (3.0 + 6.0 * eu) * intensidad;
        let ty = (ms * (0.13 + 0.12 * eu)).cos() * (2.0 + 5.0 * eu) * intensidad;

        if let Some((mesh, imagen)) = &self.cara {
            canvas.set_sampler(Sampler::nearest_clamp());
            canvas.draw_textured_mesh(
                mesh.clone(),
                imagen.clone(),
                DrawParam::new()
                    .dest(centro + Vec2::new(tx, ty + apoyo + caida_cabeza))
                    .rotation(-est.inclinacion.to_radians())
                    .scale(Vec2::new(sx, sy)),
            );
            canvas.set_default_sampler();
        }
        Ok(())
    }

    /// Acerca `actual` a `objetivo` con retardo ~`tau` s (independiente de los FPS).
    fn suavizar(actual: Vec2, objetivo: Vec2, dt: f32, tau: f32) -> Vec2 {
        if dt > 0.0 {
            actual.lerp(objetivo, 1.0 - (-dt / tau).exp())
        } else {
            actual
        }
    }

    /// Dónde va la cara: justo encima del personaje (o debajo si está muy
    /// arriba), dentro de la pantalla y con un poco de retardo.
    fn centro_cara(&mut self, dt: f32) -> Vec2 {
        let p = self.pos_jugador;
        let radio = CARA_ANCHO * ESCALA_CARA / 2.0;
        let distancia = radio + 80.0;
        let y = if p.y > PANTALLA_ALTO * 0.42 { p.y - distancia } else { p.y + distancia };
        let margen = radio * 1.25 + 8.0;
        let objetivo = Vec2::new(
            limitar(p.x, margen, PANTALLA_ANCHO - margen),
            limitar(y, margen, PANTALLA_ALTO - margen),
        );
        let nuevo = match self.pos_cara {
            None => objetivo,
            Some(actual) => Self::suavizar(actual, objetivo, dt, 0.08),
        };
        self.pos_cara = Some(nuevo);
        nuevo
    }

    /// La cara sigue con los ojos al jugador (con un poco de retraso).
    fn actualizar_mirada(&mut self, centro: Vec2, dt: f32) {
        let mut objetivo = self.pos_jugador - centro;
        let distancia = objetivo.length();
        objetivo = if distancia > 1.0 {
            objetivo / distancia * (distancia / 260.0).min(1.0)
        } else {
            Vec2::ZERO
        };
        self.mirada = Self::suavizar(self.mirada, objetivo, dt, 0.05);
    }

    // ------------------------------------------------------------------
    // Iris
    // ------------------------------------------------------------------

    /// Foco que se cierra sobre el personaje y se abre para revelar el nivel.
    ///
    /// ggez no puede perforar una capa, así que la oscuridad se construye como
    /// anillos concéntricos alrededor del foco: el borde suave son cinco
    /// anillos de alfa creciente, y fuera del último la oscuridad es completa.
    fn cortina(&self, iris: f32) -> GameResult<Option<MeshBuilder>> {
        if iris >= 0.999 {
            return Ok(None);
        }
        let tinta = self.color_paleta(2);
        let mut m = MeshBuilder::new();

        if !USAR_IRIS {
            let alfa = ALFA_CORTINA * (1.0 - iris);
            if alfa <= 0.0 {
                return Ok(None);
            }
            m.rectangle(
                DrawMode::fill(),
                Rect::new(0.0, 0.0, PANTALLA_ANCHO, PANTALLA_ALTO),
                con_alfa(tinta, alfa),
            )?;
            return Ok(Some(m));
        }

        let diagonal = PANTALLA_ANCHO.hypot(PANTALLA_ALTO);
        let radio = RADIO_IRIS_MIN + (diagonal - RADIO_IRIS_MIN) * iris.powf(0.85);
        let c = self.pos_jugador;

        const SEGMENTOS: usize = 96;
        // Radio exterior que cubra la esquina más lejana (el polígono está inscrito).
        let esquinas = [
            Vec2::new(0.0, 0.0),
            Vec2::new(PANTALLA_ANCHO, 0.0),
            Vec2::new(0.0, PANTALLA_ALTO),
            Vec2::new(PANTALLA_ANCHO, PANTALLA_ALTO),
        ];
        let lejana = esquinas.iter().map(|e| (*e - c).length()).fold(0.0_f32, f32::max);
        let exterior = lejana / (PI / SEGMENTOS as f32).cos() + 4.0;

        // (radio interior, radio exterior, fracción de opacidad)
        let bandas = [
            (radio - 1.0, radio, 0.18),
            (radio, radio + 1.0, 0.30),
            (radio + 1.0, radio + 2.0, 0.52),
            (radio + 2.0, radio + 3.0, 0.72),
            (radio + 3.0, radio + 4.0, 0.95),
            (radio + 4.0, exterior, 1.0),
        ];
        for (r0, r1, fraccion) in bandas {
            if r1 <= r0 || r1 <= 0.0 {
                continue;
            }
            let r0 = r0.max(0.0);
            let mut tris = Vec::with_capacity(SEGMENTOS * 6);
            for i in 0..SEGMENTOS {
                let a0 = TAU * i as f32 / SEGMENTOS as f32;
                let a1 = TAU * (i + 1) as f32 / SEGMENTOS as f32;
                let (d0, d1) = (Vec2::new(a0.cos(), a0.sin()), Vec2::new(a1.cos(), a1.sin()));
                let (i0, i1, o0, o1) = (c + d0 * r0, c + d1 * r0, c + d0 * r1, c + d1 * r1);
                tris.extend_from_slice(&[i0, o0, i1, i1, o0, o1]);
            }
            m.triangles(&tris, con_alfa(tinta, ALFA_CORTINA * fraccion))?;
        }
        Ok(Some(m))
    }

    // ------------------------------------------------------------------
    // Estallido detrás de la cabeza
    // ------------------------------------------------------------------

    fn color_paleta(&self, i: usize) -> Color {
        let [r, g, b] = retrato::paleta(self.variante, self.tristeza.max(self.cansancio))[i];
        Color::from_rgb(r, g, b)
    }

    /// Estrella irregular con contorno de tinta, centrada en el origen.
    /// Con tristeza tiene menos puntas; con euforia, más.
    fn crear_estallido(&self, ctx: &Context) -> GameResult<Mesh> {
        let puntas = ((NUM_PUNTAS * (1.0 - self.apatia * 0.45) * (1.0 + self.euforia * 0.9)).round() as usize).max(6);
        let n = puntas * 2;
        let radios: Vec<f32> = (0..n)
            .map(|i| {
                let r = azar(self.semilla, 100 + i as u32);
                if i % 2 == 0 { 0.86 + 0.14 * r } else { 0.56 + 0.12 * r }
            })
            .collect();
        let giro = azar(self.semilla, 99) * TAU;
        let estrella = |escala: f32| -> Vec<Vec2> {
            (0..n)
                .map(|i| {
                    let a = giro + TAU * i as f32 / n as f32;
                    Vec2::new(a.cos(), a.sin()) * (RADIO_ESTALLIDO * radios[i] * escala)
                })
                .collect()
        };
        let mut m = MeshBuilder::new();
        abanico(&mut m, self.color_paleta(2), Vec2::ZERO, &estrella(1.0))?;
        abanico(&mut m, self.color_paleta(7), Vec2::ZERO, &estrella(0.95))?;
        Ok(Mesh::from_data(ctx, m.build()))
    }

    /// (escala, alfa) del estallido en este instante, o `None` si no se ve.
    fn params_estallido(&self, est: &Estado, ms: f32) -> Option<(f32, f32)> {
        let tri = self.apatia;
        let eu = self.euforia;
        let fuerza = suave(est.gesto * 1.25);
        if fuerza <= 0.02 {
            return None;
        }
        let radio_objetivo = CARA_ANCHO * 0.5 * ESCALA_ESTALLIDO * est.escala;
        let pulso = 1.0 + (0.04 + 0.12 * eu) * (ms * (0.03 + 0.05 * eu)).sin();
        let escala = radio_objetivo / RADIO_ESTALLIDO
            * (0.45 + 0.55 * fuerza)
            * pulso
            * (1.0 - tri * 0.2)
            * (1.0 + eu * 0.25);
        if escala <= 0.02 {
            return None;
        }
        Some((escala, (fuerza * 1.6).min(1.0) * (1.0 - tri * 0.4)))
    }

    // ------------------------------------------------------------------
    // La cara (imagen centrada en el origen)
    // ------------------------------------------------------------------

    fn construir_cara(&self, ctx: &Context, ms: f32, est: &Estado, anterior: &Estado) -> (Mesh, Image) {
        // Movimiento secundario: el pelo se retrasa respecto a la cabeza.
        let alto_ahora = est.escala * (1.0 + est.estirar);
        let alto_antes = anterior.escala * (1.0 + anterior.estirar);
        let expresion = retrato::Expresion {
            ms,
            gesto: l01(est.gesto),
            cierre: self.parpadeo(ms) * (1.0 - 0.9 * self.euforia),
            tristeza: self.tristeza,
            cansancio: self.cansancio,
            euforia: self.euforia,
            mirada: (self.mirada.x, self.mirada.y),
            variante: self.variante,
            arrastre: limitar((alto_ahora - alto_antes) * 3.0, -1.0, 1.0),
        };
        let rgba = retrato::cuadro(&expresion, &self.sudor(ms));
        let imagen = Image::from_pixels(
            ctx,
            &rgba,
            ImageFormat::Rgba8UnormSrgb,
            retrato::W as u32,
            retrato::H as u32,
        );

        let mitad_x = retrato::W as f32 * retrato::PIXEL / 2.0;
        let mitad_y = retrato::H as f32 * retrato::PIXEL / 2.0;
        let vertice = |u: f32, v: f32| Vertex {
            position: [(u * 2.0 - 1.0) * mitad_x, (v * 2.0 - 1.0) * mitad_y],
            uv: [u, v],
            color: [1.0; 4],
        };
        let vertices = [vertice(0.0, 0.0), vertice(1.0, 0.0), vertice(1.0, 1.0), vertice(0.0, 1.0)];
        let mesh = Mesh::from_data(
            ctx,
            MeshData {
                vertices: &vertices,
                indices: &[0, 1, 2, 0, 2, 3],
            },
        );
        (mesh, imagen)
    }

    /// 0 = ojo abierto, 1 = cerrado. Un solo parpadeo suave a destiempo.
    fn parpadeo(&self, ms: f32) -> f32 {
        let cercania = 1.0 - (ms - self.t_parpadeo).abs() / 70.0;
        suave(cercania.max(0.0) * 1.3)
    }

    /// Gotas de sudor que salen disparadas de las sienes con el susto, como
    /// (x, y, radio). Con tristeza o cansancio casi no hay.
    fn sudor(&self, ms: f32) -> Vec<(f32, f32, f32)> {
        let apagado = self.tristeza.max(self.cansancio);
        self.gotas
            .iter()
            .filter_map(|g| {
                let t = ms / 1000.0 - 0.23 - g.retraso;
                let vida = t / 0.75;
                if t <= 0.0 || vida >= 1.0 {
                    return None;
                }
                let radio = 8.0
                    * g.tamano
                    * (t * 9.0).min(1.0)
                    * (1.0 - suave((vida - 0.6) / 0.4))
                    * (1.0 - apagado * 0.9);
                (radio >= 0.8).then(|| {
                    (
                        g.lado * (CARA_ANCHO * 0.40 + g.vx * t),
                        -CARA_ALTO * 0.24 + g.vy * t + 0.5 * 550.0 * t * t,
                        radio,
                    )
                })
            })
            .collect()
    }
}

pub fn duracion(infinito: bool) -> f32 {
    let factor = if infinito {
        FACTOR_DURACION_INFINITO
    } else {
        1.0
    };
    (DURACION_SALIDA + DURACION_ENTRADA) * factor / 1000.0
}

pub fn progreso(tiempo: f32, duracion: f32) -> f32 {
    suave(tiempo / duracion.max(f32::EPSILON))
}

pub fn posicion_jugador(tiempo: f32, duracion: f32, origen: Vec2, destino: Vec2) -> Vec2 {
    let t = l01(tiempo / duracion.max(f32::EPSILON));
    let camara = PANTALLA_ANCHO * suave(t / CAMARA_FIN);
    let mundo = if t < T_VUELO {
        let u = suave(t / T_VUELO);
        let p0 = Vec2::new(PANTALLA_ANCHO + 20.0, origen.y);
        let control = Vec2::new(
            PANTALLA_ANCHO + 80.0,
            origen.y.min(destino.y) - ALTURA_CAIDA - 80.0,
        );
        punto_bezier(
            p0,
            control,
            Vec2::new(PANTALLA_ANCHO + destino.x, destino.y - ALTURA_CAIDA),
            u,
        )
    } else {
        let ventana = (CAMARA_FIN - T_VUELO).max(0.08);
        let caida = rebote_suelo((t - T_VUELO) / ventana);
        Vec2::new(
            PANTALLA_ANCHO + destino.x,
            destino.y - ALTURA_CAIDA + ALTURA_CAIDA * caida,
        )
    };
    Vec2::new(mundo.x - camara, mundo.y)
}

pub fn dibujar_cara(
    ctx: &mut Context,
    lienzo: &mut Canvas,
    tiempo: f32,
    duracion: f32,
    color: Color,
    jugador: Vec2,
    nivel: u32,
    modo_infinito: bool,
) -> GameResult {
    let semilla = nivel.wrapping_mul(0x9E37_79B9)
        ^ (if modo_infinito { 0xA511_E9B3 } else { 0 });
    let mut transicion = Transicion::new(ParamsTransicion {
        color_origen: color,
        color_destino: color,
        posicion_origen: jugador,
        posicion_spawn: jugador,
        nivel,
        suelo_spawn: None,
        modo_infinito,
        semilla,
    });
    transicion.ms = l01(tiempo / duracion.max(f32::EPSILON)) * transicion.duracion_total();
    transicion.pos_jugador = jugador;
    transicion.dibujar(ctx, lienzo)
}

/// Genera las muestras de un "boing" corto. Con más `tristeza` suena más
/// apagado (menos volumen, tono más grave); con más `euforia` es más suave,
/// con vibrato más lento y un temblor leve de volumen.
pub fn sintetizar_sonido(frecuencia_muestreo: u32, tristeza: f32, euforia: f32) -> Vec<i16> {
    let fs = frecuencia_muestreo as f32;
    let duracion = 0.42 * (1.0 - 0.30 * euforia);
    let total = (fs * duracion) as usize;
    let volumen_max = 0.30 * (1.0 - tristeza * 0.45) * (1.0 - euforia * 0.45);
    let factor_tono = (1.0 - tristeza * 0.25) * (1.0 - euforia * 0.18);
    // Filtro paso bajo de un polo: 1.0 = sin filtro, menor = más suave.
    let suavizado = 1.0 - 0.75 * euforia;
    let mut filtrada = 0.0_f32;
    let mut fase = 0.0_f32;
    let mut muestras = Vec::with_capacity(total);

    for indice in 0..total {
        let tiempo = indice as f32 / fs;
        let progreso = indice as f32 / total as f32;
        // Sube rápido y cae más despacio (continuo en el punto de giro).
        let base = if progreso < 0.62 {
            260.0 + 900.0 * (progreso / 0.62).powf(0.8)
        } else {
            1160.0 - 780.0 * ((progreso - 0.62) / 0.38).powf(1.2)
        };
        // Vibrato de resorte que se va apagando.
        let vibrato = 1.0
            + (0.045 + 0.01 * euforia) * (TAU * (22.0 + 6.0 * euforia) * tiempo).sin() * (1.0 - progreso * 0.6);
        let frecuencia = base * vibrato * factor_tono;
        // Se acumula la fase: así el barrido de frecuencia es limpio.
        fase += TAU * frecuencia / fs;
        let envolvente = (progreso / 0.03).min(1.0) * (1.0 - progreso).powf(0.7);
        let mut onda = fase.sin() + 0.22 * (1.0 - 0.85 * euforia) * (fase * 2.01).sin();
        onda *= 1.0 - 0.10 * euforia * (0.5 + 0.5 * (TAU * 18.0 * tiempo).sin());
        filtrada += suavizado * (onda - filtrada);
        let muestra = (32767.0 * volumen_max * envolvente * filtrada).round();
        muestras.push(muestra.clamp(-32767.0, 32767.0) as i16);
    }
    muestras
}

fn muestras_a_wav(muestras: &[i16], frecuencia_muestreo: u32) -> Vec<u8> {
    let datos = (muestras.len() * 2) as u32;
    let mut wav = Vec::with_capacity(44 + datos as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + datos).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16_u32.to_le_bytes()); // tamaño del bloque fmt
    wav.extend_from_slice(&1_u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1_u16.to_le_bytes()); // mono
    wav.extend_from_slice(&frecuencia_muestreo.to_le_bytes());
    wav.extend_from_slice(&(frecuencia_muestreo * 2).to_le_bytes()); // bytes por segundo
    wav.extend_from_slice(&2_u16.to_le_bytes()); // bytes por muestra
    wav.extend_from_slice(&16_u16.to_le_bytes()); // bits por muestra
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&datos.to_le_bytes());
    for m in muestras {
        wav.extend_from_slice(&m.to_le_bytes());
    }
    wav
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn easings_acotados_en_los_extremos() {
        assert!((suave(0.0)).abs() < 1e-6 && (suave(1.0) - 1.0).abs() < 1e-6);
        assert!((sale_atras(1.0, 1.7) - 1.0).abs() < 1e-4);
        assert!(entra_atras(0.0, 1.7).abs() < 1e-6);
        assert!((rebote_suelo(1.0) - 1.0).abs() < 1e-3);
    }

    #[test]
    fn adaptadores_de_transicion_conservan_duracion_y_recorrido() {
        let duracion_seg = duracion(false);
        assert!((duracion_seg - 0.80).abs() < 1e-6);
        assert!((duracion(true) - duracion_seg * FACTOR_DURACION_INFINITO).abs() < 1e-6);
        assert_eq!(progreso(0.0, duracion_seg), 0.0);
        assert_eq!(progreso(duracion_seg, duracion_seg), 1.0);

        let inicio = posicion_jugador(
            0.0,
            duracion_seg,
            Vec2::new(0.0, 400.0),
            Vec2::new(80.0, 420.0),
        );
        let final_pos = posicion_jugador(
            duracion_seg,
            duracion_seg,
            Vec2::new(0.0, 400.0),
            Vec2::new(80.0, 420.0),
        );
        assert!(inicio.x > PANTALLA_ANCHO);
        assert_eq!(final_pos, Vec2::new(80.0, 420.0));
    }

    #[test]
    fn expresion_de_transicion_progresa_con_el_nivel() {
        let crear = |nivel, modo_infinito| {
            Transicion::new(ParamsTransicion {
                color_origen: BLANCO,
                color_destino: BLANCO,
                posicion_origen: Vec2::ZERO,
                posicion_spawn: Vec2::ZERO,
                nivel,
                suelo_spawn: None,
                modo_infinito,
                semilla: nivel,
            })
        };

        let inicio = crear(1, false);
        assert_eq!(inicio.tristeza, 0.0);
        assert_eq!(inicio.cansancio, 0.0);
        assert_eq!(inicio.euforia, 0.0);

        let triste = crear(14, false);
        assert!((triste.tristeza - 0.5).abs() < 1e-6);
        assert_eq!(triste.cansancio, 0.0);

        let agotado = crear(NIVEL_CANSANCIO, false);
        assert_eq!(agotado.tristeza, 0.0);
        assert_eq!(agotado.cansancio, 1.0);

        let euforico = crear(NIVEL_EUFORIA_MAXIMA, true);
        assert_eq!(euforico.tristeza, 0.0);
        assert_eq!(euforico.cansancio, 0.0);
        assert_eq!(euforico.euforia, 1.0);
    }

    #[test]
    fn el_azar_es_determinista_y_esta_en_rango() {
        for k in 0..100 {
            let a = azar(7, k);
            assert!((0.0..=1.0).contains(&a));
            assert_eq!(a, azar(7, k));
        }
    }

    #[test]
    fn el_wav_tiene_cabecera_y_tamano_correctos() {
        let m = sintetizar_sonido(8_000, 0.0, 0.0);
        let wav = muestras_a_wav(&m, 8_000);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(wav.len(), 44 + m.len() * 2);
    }
}
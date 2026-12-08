//! Transición caricaturesca entre niveles, portada de `transicion.py` (pygame) a ggez.
//!
//! La cámara viaja con el personaje: el nivel viejo se desliza a la izquierda
//! mientras entra el nuevo, el personaje salta por la costura y cae con rebotes
//! sobre la primera plataforma. Un foco (iris) sigue al personaje y una cara
//! caricaturesca aparece encima, reaccionando a lo que ve.
//!
//! # Diferencias con la versión pygame
//!
//! * No hay supermuestreo, `smoothscale` ni `rotozoom`: la cara se construye
//!   como un `Mesh` en coordenadas lógicas (centrado en el origen) y se coloca
//!   con `DrawParam` (posición, giro y squash & stretch por fotograma).
//! * El contenido de la cara (contorno tembloroso, parpadeo, gesto) se
//!   reconstruye cada `INTERVALO_PINTADO` ms ("animar a doses"); el
//!   movimiento, el temblor y la cámara van fluidos a todos los FPS.
//! * ggez sí mezcla alfa, pero se conserva el look original: todo opaco.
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
use crate::physics::{color_hsv, con_alfa};
use ggez::glam::Vec2;
use ggez::graphics::{Canvas, Color, DrawMode, DrawParam, Mesh, MeshBuilder, Rect};
use ggez::{Context, GameResult};
use std::f32::consts::{PI, TAU};

// ----------------------------------------------------------------------
// Constantes de diseño
// ----------------------------------------------------------------------

/// Tamaño lógico de la cara. Todo se dibuja en estas unidades y luego se
/// escala, así el squash & stretch deforma también ojos, boca y nariz.
const CARA_ANCHO: f32 = 200.0;
const CARA_ALTO: f32 = 196.0;
const RADIO_ESTALLIDO: f32 = 260.0;

const PANTALLA_ANCHO: f32 = ANCHO as f32;
const PANTALLA_ALTO: f32 = ALTO as f32;

const DURACION_SALIDA: f32 = 380.0;
const DURACION_ENTRADA: f32 = 900.0;
/// En el modo infinito la transición es más corta.
const FACTOR_DURACION_INFINITO: f32 = 0.55;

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

fn bezier(p0: Vec2, p1: Vec2, p2: Vec2, pasos: usize) -> Vec<Vec2> {
    (0..=pasos)
        .map(|i| {
            let t = i as f32 / pasos as f32;
            p0 * ((1.0 - t) * (1.0 - t)) + p1 * (2.0 * (1.0 - t) * t) + p2 * (t * t)
        })
        .collect()
}

fn punto_bezier(p0: Vec2, p1: Vec2, p2: Vec2, t: f32) -> Vec2 {
    p0 * ((1.0 - t) * (1.0 - t)) + p1 * (2.0 * (1.0 - t) * t) + p2 * (t * t)
}

// ----------------------------------------------------------------------
// Primitivas de dibujo sobre MeshBuilder
// ----------------------------------------------------------------------

fn elipse(m: &mut MeshBuilder, color: Color, centro: Vec2, ancho: f32, alto: f32) -> GameResult {
    if ancho < 0.1 || alto < 0.1 {
        return Ok(());
    }
    m.ellipse(DrawMode::fill(), centro, ancho / 2.0, alto / 2.0, 0.3, color)?;
    Ok(())
}

fn circulo(m: &mut MeshBuilder, color: Color, centro: Vec2, radio: f32) -> GameResult {
    if radio < 0.15 {
        return Ok(());
    }
    m.circle(DrawMode::fill(), centro, radio, 0.3, color)?;
    Ok(())
}

fn poligono(m: &mut MeshBuilder, color: Color, puntos: &[Vec2]) -> GameResult {
    if puntos.len() < 3 {
        return Ok(());
    }
    m.polygon(DrawMode::fill(), puntos, color)?;
    Ok(())
}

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

/// Pincelada con extremos redondeados y grosor variable.
///
/// `g0`/`g1` son los diámetros en cada punta y `panza` engorda el centro
/// (0.5 = un 50 % más grueso a mitad). Se construye como una cinta de
/// triángulos más un círculo en cada punta.
fn trazo(m: &mut MeshBuilder, color: Color, puntos: &[Vec2], g0: f32, g1: f32, panza: f32) -> GameResult {
    let n = puntos.len();
    if n < 2 {
        return Ok(());
    }
    let mut acum = Vec::with_capacity(n);
    acum.push(0.0_f32);
    for w in puntos.windows(2) {
        let ultimo = *acum.last().unwrap();
        acum.push(ultimo + (w[1] - w[0]).length());
    }
    let total = acum[n - 1].max(1e-3);
    let grosor_en = |t: f32| (g0 + (g1 - g0) * t) * (1.0 + panza * (PI * t).sin());

    let mut izq = Vec::with_capacity(n);
    let mut der = Vec::with_capacity(n);
    for i in 0..n {
        let previo = puntos[i.saturating_sub(1)];
        let siguiente = puntos[(i + 1).min(n - 1)];
        let mut dir = siguiente - previo;
        dir = if dir.length() < 1e-4 { Vec2::X } else { dir.normalize() };
        let normal = Vec2::new(-dir.y, dir.x);
        let mitad = grosor_en(acum[i] / total) * 0.5;
        izq.push(puntos[i] + normal * mitad);
        der.push(puntos[i] - normal * mitad);
    }
    let mut tris = Vec::with_capacity((n - 1) * 6);
    for i in 0..n - 1 {
        tris.extend_from_slice(&[izq[i], der[i], izq[i + 1], der[i], der[i + 1], izq[i + 1]]);
    }
    m.triangles(&tris, color)?;
    circulo(m, color, puntos[0], grosor_en(0.0) * 0.5)?;
    circulo(m, color, puntos[n - 1], grosor_en(1.0) * 0.5)?;
    Ok(())
}

// ----------------------------------------------------------------------
// Paleta
// ----------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
struct Paleta {
    tinta: Color,
    sombra: Color,
    piel: Color,
    piel_luz: Color,
    rubor: Color,
    brillo: Color,
    rayo: Color,
    lengua: Color,
    pelo: Color,
}

/// Deriva toda la paleta de un único matiz: solo varían saturación y brillo.
/// `tristeza` apaga, `cansancio` desvanece y `euforia` satura casi a fluorescente.
fn generar_paleta(tono: f32, tristeza: f32, cansancio: f32, euforia: f32) -> Paleta {
    let color = |saturacion: f32, valor: f32| -> Color {
        let s = saturacion * (1.0 - tristeza * 0.6) * (1.0 - cansancio * 0.72) * (1.0 + euforia * 0.45);
        let v = valor * (1.0 - tristeza * 0.35) * (1.0 - cansancio * 0.24) * (1.0 + euforia * 0.08);
        color_hsv(tono.rem_euclid(1.0), s.min(1.0), v.min(1.0))
    };
    Paleta {
        tinta: color(0.62, 0.16),
        sombra: color(0.55, 0.42),
        piel: color(0.38, 0.93),
        piel_luz: color(0.20, 1.0),
        rubor: color(0.70, 0.97),
        brillo: color(0.06, 1.0),
        rayo: color(0.12, 1.0),
        lengua: color(0.80, 0.55),
        pelo: color(0.60, 0.14),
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
    tono: f32,
    paleta: Paleta,
    dur_salida: f32,
    dur_entrada: f32,
    boil: [[f32; 3]; 5],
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
    cara: Option<Mesh>,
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
        let tono = azar(semilla, 1);
        let paleta = generar_paleta(tono, tristeza, cansancio, euforia);

        let mut boil = [[0.0; 3]; 5];
        for (i, fila) in boil.iter_mut().enumerate() {
            for (j, v) in fila.iter_mut().enumerate() {
                *v = azar(semilla, 10 + (i * 3 + j) as u32) * TAU;
            }
        }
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
            tono,
            paleta,
            dur_salida,
            dur_entrada,
            boil,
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
            self.cara = Some(self.construir_cara(ctx, ms, &est, &anterior)?);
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

        if let Some(mesh) = &self.cara {
            canvas.draw(
                mesh,
                DrawParam::new()
                    .dest(centro + Vec2::new(tx, ty + apoyo + caida_cabeza))
                    .rotation(-est.inclinacion.to_radians())
                    .scale(Vec2::new(sx, sy)),
            );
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
        let tinta = self.paleta.tinta;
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

    /// Estrella irregular con contorno de tinta, centrada en el origen.
    /// Con tristeza tiene menos puntas; con euforia, más.
    fn crear_estallido(&self, ctx: &Context) -> GameResult<Mesh> {
        let paleta = &self.paleta;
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
        abanico(&mut m, paleta.tinta, Vec2::ZERO, &estrella(1.0))?;
        abanico(&mut m, paleta.rayo, Vec2::ZERO, &estrella(0.95))?;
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
    // La cara (se construye en unidades lógicas, centrada en el origen)
    // ------------------------------------------------------------------

    fn construir_cara(&self, ctx: &Context, ms: f32, est: &Estado, anterior: &Estado) -> GameResult<Mesh> {
        let eu = self.euforia;
        // Con euforia el color se desplaza de matiz a toda velocidad.
        let paleta = if eu > 0.0 {
            let tono = (self.tono + 0.16 * eu * (ms * 0.018).sin()).rem_euclid(1.0);
            generar_paleta(tono, 0.0, 0.0, eu)
        } else {
            self.paleta
        };
        let tri = self.tristeza;
        let gesto = l01(est.gesto);
        let grosor = CARA_ANCHO * 0.045;

        // Movimiento secundario: el pelo se retrasa respecto a la cabeza.
        let alto_ahora = est.escala * (1.0 + est.estirar);
        let alto_antes = anterior.escala * (1.0 + anterior.estirar);
        let arrastre = limitar((alto_ahora - alto_antes) * 3.0, -1.0, 1.0);

        let mut m = MeshBuilder::new();
        self.dibujar_vibracion(&mut m, ms, &paleta, grosor)?;
        self.dibujar_pelo(&mut m, ms, arrastre, &paleta)?;
        self.dibujar_cabeza(&mut m, ms, &paleta, grosor)?;
        self.dibujar_mejillas(&mut m, &paleta, tri)?;
        self.dibujar_ojos(&mut m, ms, gesto, &paleta, grosor, tri)?;
        self.dibujar_cejas(&mut m, ms, gesto, &paleta, grosor, tri)?;
        self.dibujar_nariz(&mut m, &paleta, grosor)?;
        self.dibujar_boca(&mut m, gesto, &paleta, grosor, tri)?;
        self.dibujar_lagrima(&mut m, ms, &paleta, tri)?;
        self.dibujar_sudor(&mut m, ms, &paleta, tri)?;
        Ok(Mesh::from_data(ctx, m.build()))
    }

    /// Cabeza irregular: óvalo con mandíbula algo más ancha y borde que
    /// ondula muy poco, como trazado a mano.
    fn contorno_cabeza(fase: [f32; 3], expansion: f32, escala: f32, desplazo: Vec2) -> Vec<Vec2> {
        let n = 56;
        (0..n)
            .map(|i| {
                let a = TAU * i as f32 / n as f32;
                let onda = 1.0
                    + 0.016 * (3.0 * a + fase[0]).sin()
                    + 0.011 * (5.0 * a + fase[1]).sin()
                    + 0.007 * (8.0 * a + fase[2]).sin();
                let mandibula = 1.0 + 0.07 * a.sin();
                let rx = (CARA_ANCHO / 2.0 * mandibula * escala + expansion) * onda;
                let ry = (CARA_ALTO / 2.0 * escala + expansion) * onda;
                desplazo + Vec2::new(rx * a.cos(), ry * a.sin())
            })
            .collect()
    }

    fn dibujar_cabeza(&self, m: &mut MeshBuilder, ms: f32, p: &Paleta, grosor: f32) -> GameResult {
        // Contorno que cambia ~11 veces por segundo (line boil).
        let idx = (ms / (90.0 - 50.0 * self.euforia)) as usize % self.boil.len();
        let fase = self.boil[idx];
        poligono(m, p.tinta, &Self::contorno_cabeza(fase, grosor, 1.0, Vec2::ZERO))?;
        poligono(m, p.sombra, &Self::contorno_cabeza(fase, 0.0, 1.0, Vec2::ZERO))?;
        poligono(m, p.piel, &Self::contorno_cabeza(fase, 0.0, 0.93, Vec2::new(-7.0, -7.0)))?;
        elipse(
            m,
            p.piel_luz,
            Vec2::new(-CARA_ANCHO * 0.17, -CARA_ALTO * 0.27),
            CARA_ANCHO * 0.42,
            CARA_ALTO * 0.26,
        )
    }

    /// Mechones puntiagudos y curvados que ondean y reaccionan al movimiento.
    fn dibujar_pelo(&self, m: &mut MeshBuilder, ms: f32, arrastre: f32, p: &Paleta) -> GameResult {
        let base_y = -CARA_ALTO * 0.42;
        let mut posiciones = vec![-0.22_f32, 0.0, 0.22];
        let mut largos = vec![0.16_f32, 0.24, 0.14];
        let eu = self.euforia;
        if eu > 0.3 {
            // Con euforia salen dos mechones más y todos se disparan.
            posiciones.extend_from_slice(&[-0.36, 0.36]);
            largos.extend_from_slice(&[0.10, 0.11]);
        }
        for (i, (desplazo, largo)) in posiciones.iter().zip(largos.iter()).enumerate() {
            let largo = largo * (1.0 + eu * 0.5);
            let bx = CARA_ANCHO * desplazo;
            let by = base_y + if desplazo.abs() > 0.3 { CARA_ALTO * 0.08 } else { 0.0 };
            let aleteo = (ms * (0.028 + 0.045 * eu) + i as f32 * 1.9).sin()
                * CARA_ANCHO
                * 0.022
                * (1.0 - self.cansancio * 0.7)
                * (1.0 + eu * 2.2);
            let punta_x = bx + CARA_ANCHO * desplazo * 0.45 + aleteo;
            let punta_y = by - CARA_ALTO * largo * (1.0 - 0.25 * arrastre.abs()) * (1.0 - self.cansancio * 0.4)
                + arrastre * CARA_ALTO * 0.10;
            let curva = CARA_ANCHO * 0.035 * if i % 2 == 0 { 1.0 } else { -1.0 };
            let control = Vec2::new(bx + (punta_x - bx) * 0.2 + curva, by + (punta_y - by) * 0.55);
            let puntos = bezier(Vec2::new(bx, by), control, Vec2::new(punta_x, punta_y), 9);
            trazo(m, p.pelo, &puntos, CARA_ANCHO * 0.10, 2.0, 0.0)?;
        }
        Ok(())
    }

    /// Rayitas de vibración alrededor de la cabeza (solo con euforia).
    /// Cambian de sitio ~16 veces por segundo para que parpadeen.
    fn dibujar_vibracion(&self, m: &mut MeshBuilder, ms: f32, p: &Paleta, grosor: f32) -> GameResult {
        let eu = self.euforia;
        if eu <= 0.0 {
            return Ok(());
        }
        let n = (6.0 + 8.0 * eu).round() as i32;
        let cuadro = (ms / 60.0) as i32;
        for i in 0..n {
            if (cuadro + i) % 3 == 0 {
                continue;
            }
            let (cf, i_f, nf) = (cuadro as f32, i as f32, n as f32);
            let a = TAU * i_f / nf + 0.35 * (cf * 1.7 + i_f * 2.3).sin();
            let k0 = 1.14 + 0.05 * (cf * 0.9 + i_f).sin();
            let k1 = k0 + 0.10 + 0.14 * eu;
            let dir = Vec2::new(a.cos(), a.sin());
            let radios = Vec2::new(CARA_ANCHO / 2.0, CARA_ALTO / 2.0);
            let p0 = dir * radios * k0;
            let p1 = dir * radios * k1;
            trazo(m, p.tinta, &[p0, p1], grosor * 0.55, grosor * 0.2, 0.0)?;
        }
        Ok(())
    }

    fn dibujar_mejillas(&self, m: &mut MeshBuilder, p: &Paleta, tri: f32) -> GameResult {
        let intensidad =
            (0.6 * (1.0 - tri * 0.85) * (1.0 - self.cansancio) * (1.0 + self.euforia * 0.7)).min(1.0);
        if intensidad <= 0.03 {
            return Ok(());
        }
        let color = mezclar(p.piel, p.rubor, intensidad);
        for lado in [-1.0_f32, 1.0] {
            elipse(
                m,
                color,
                Vec2::new(lado * CARA_ANCHO * 0.34, CARA_ALTO * 0.14),
                CARA_ANCHO * 0.20,
                CARA_ALTO * 0.12,
            )?;
        }
        Ok(())
    }

    /// Cejas finas y muy arqueadas. Con tristeza el arco se invierte hacia la
    /// ceja de preocupación; cansada, bajas y casi planas; eufórica, altísimas.
    fn dibujar_cejas(&self, m: &mut MeshBuilder, ms: f32, gesto: f32, p: &Paleta, grosor: f32, tri: f32) -> GameResult {
        let separacion = CARA_ANCHO * 0.26;
        let can = self.cansancio;
        let eu = self.euforia;
        let mut y = -CARA_ALTO * 0.31 - gesto * CARA_ALTO * 0.11 + can * CARA_ALTO * 0.06 * (1.0 - gesto);
        let largo = CARA_ANCHO * 0.24;
        y -= eu * CARA_ALTO * 0.07;
        let arco = largo
            * (0.45 + gesto * 0.35)
            * (1.0 - tri * 0.55 - can * 0.75 * (1.0 - gesto))
            * (1.0 + eu * 0.4);
        let inclinacion_triste = tri * largo * 0.30;
        for lado in [-1.0_f32, 1.0] {
            let asimetria = if lado < 0.0 { 1.0 } else { 1.06 };
            let x = lado * separacion;
            let y_l = y + eu * CARA_ALTO * (0.035 * lado + 0.035 * (ms * 0.04 + lado * 2.1).sin());
            let p0 = Vec2::new(x - lado * largo / 2.0, y_l + arco * 0.22 - inclinacion_triste);
            let p1 = Vec2::new(x + lado * largo * 0.05, y_l - arco * asimetria);
            let p2 = Vec2::new(x + lado * largo * 0.75, y_l + arco * 0.16 + inclinacion_triste);
            trazo(m, p.tinta, &bezier(p0, p1, p2, 8), grosor * 0.55, grosor * 0.42, 0.7)?;
        }
        Ok(())
    }

    /// 0 = ojo abierto, 1 = cerrado. Un solo parpadeo suave a destiempo.
    fn parpadeo(&self, ms: f32) -> f32 {
        let cercania = 1.0 - (ms - self.t_parpadeo).abs() / 70.0;
        suave(cercania.max(0.0) * 1.3)
    }

    /// Párte alta de un círculo cortada por la cuerda `y = y0 + pendiente * (x - cx)`.
    /// Devuelve el arco y los extremos de la cuerda, o `None` si no se cortan.
    fn parte_alta_del_circulo(cx: f32, cy: f32, r: f32, y0: f32, pendiente: f32) -> Option<(Vec<Vec2>, (Vec2, Vec2))> {
        let pasos = 12;
        let d = y0 - cy;
        let m = pendiente;
        let a = 1.0 + m * m;
        let disc = r * r * a - d * d;
        if disc <= 0.0 {
            return None;
        }
        let raiz = disc.sqrt();
        let u1 = (-d * m - raiz) / a;
        let u2 = (-d * m + raiz) / a;
        let p1 = Vec2::new(cx + u1, y0 + m * u1);
        let p2 = Vec2::new(cx + u2, y0 + m * u2);
        let mut a1 = (p1.y - cy).atan2(u1);
        if a1 > 0.0 {
            a1 -= TAU;
        }
        let mut a2 = (p2.y - cy).atan2(u2);
        if a2 < a1 {
            a2 += TAU;
        }
        let arco = (0..=pasos)
            .map(|i| {
                let ang = a1 + (a2 - a1) * i as f32 / pasos as f32;
                Vec2::new(cx + r * ang.cos(), cy + r * ang.sin())
            })
            .collect();
        Some((arco, (p1, p2)))
    }

    /// Ojos enormes y ligeramente asimétricos. Con el susto se abultan y las
    /// pupilas se encogen; luego siguen al jugador. Con euforia no parpadean:
    /// mirada fija, venitas y pupilas diminutas que se sacuden.
    fn dibujar_ojos(&self, m: &mut MeshBuilder, ms: f32, gesto: f32, p: &Paleta, grosor: f32, tri: f32) -> GameResult {
        let eu = self.euforia;
        let can = self.cansancio;
        let cierre = self.parpadeo(ms) * (1.0 - 0.9 * eu);
        let abierto = 1.0 - 0.94 * cierre;
        let desanimo = tri.max(can);
        let y = -CARA_ALTO * 0.16 + desanimo * CARA_ALTO * 0.03;
        let separacion = CARA_ANCHO * 0.25;
        let radio_base = CARA_ANCHO * 0.165 * (1.0 + 0.14 * gesto) * (1.0 + 0.12 * eu);
        let borde = (grosor * 0.45).max(3.0);
        // Un sobresalto se ve igual sea cual sea el humor: el párpado solo
        // actúa cuando ya no hay susto.
        let parpado = (0.42 * tri + 0.50 * can) * (1.0 - gesto);
        let blanco = mezclar(BLANCO, p.piel, 0.40 * can);
        let color_ojera = mezclar(p.piel, p.tinta, 0.32 * can);

        for lado in [-1.0_f32, 1.0] {
            let x = lado * separacion;
            let radio = radio_base * if lado < 0.0 { 0.92 } else { 1.0 };
            elipse(m, p.tinta, Vec2::new(x, y), (radio + borde) * 2.0, (radio + borde) * 2.0 * abierto)?;
            elipse(m, blanco, Vec2::new(x, y), radio * 2.0, radio * 2.0 * abierto)?;

            if can > 0.03 {
                // Ojeras: dos pinceladas curvas bajo cada ojo.
                for (k, (caida, anchura)) in [(1.34_f32, 0.95_f32), (1.62, 0.70)].iter().enumerate() {
                    let arco = bezier(
                        Vec2::new(x - radio * anchura, y + radio * (caida - 0.12)),
                        Vec2::new(x, y + radio * (caida + 0.38)),
                        Vec2::new(x + radio * anchura, y + radio * (caida - 0.12)),
                        8,
                    );
                    let g = (grosor * (0.62 - 0.22 * k as f32) * can).max(2.0);
                    trazo(m, color_ojera, &arco, g * 0.6, g * 0.6, 0.5)?;
                }
            }
            if cierre >= 0.85 {
                continue;
            }

            if eu > 0.3 {
                // Venitas rojizas que invaden el ojo.
                let venas = l01((eu - 0.3) / 0.7);
                let color_vena = mezclar(blanco, p.rubor, 0.75);
                for (k, ang) in [0.45_f32, 2.35, 3.95, 5.45].iter().enumerate() {
                    let ang = ang + lado * 0.4 + k as f32 * 0.07;
                    let p_ini = Vec2::new(x + ang.cos() * radio * 0.97, y + ang.sin() * radio * 0.97 * abierto);
                    let r_fin = radio * (0.95 - 0.5 * venas);
                    let p_fin = Vec2::new(
                        x + (ang + 0.15).cos() * r_fin,
                        y + (ang + 0.15).sin() * r_fin * abierto,
                    );
                    trazo(m, color_vena, &[p_ini, p_fin], (grosor * 0.16).max(1.2), 1.0, 0.0)?;
                }
            }

            // Pupilas: pequeñas con el susto, diminutas con euforia.
            let radio_pupila = radio * (0.34 + 0.24 * (1.0 - gesto)) * (1.0 - 0.45 * eu);
            let mut desplazo = Vec2::new(self.mirada.x, self.mirada.y + tri * 0.9 + can * 0.6);
            let mut largo = desplazo.length();
            let maximo = (radio - radio_pupila) * 0.85 * (1.0 - 0.35 * eu);
            if largo > 1.0 {
                desplazo /= largo;
                largo = 1.0;
            }
            desplazo *= largo * maximo;
            desplazo.x += (ms * 0.13 + lado).sin() * gesto * 0.8;
            // Euforia: cada pupila se sacude por su cuenta, a destiempo.
            desplazo.x += (ms * 0.09 + lado * 2.3).sin() * eu * radio * 0.30;
            desplazo.y += (ms * 0.11 + lado * 1.7).cos() * eu * radio * 0.25;
            let pupila = Vec2::new(x + desplazo.x + lado * radio * 0.04, y + desplazo.y * abierto);
            elipse(m, p.tinta, pupila, radio_pupila * 2.0, radio_pupila * 2.0 * abierto)?;

            if abierto > 0.6 {
                // Brillos: se achican con el desánimo (ojo apagado).
                circulo(
                    m,
                    p.brillo,
                    pupila + Vec2::new(-radio * 0.22, -radio * 0.24),
                    (radio * (0.24 - desanimo * 0.14)).max(2.0),
                )?;
                circulo(
                    m,
                    p.brillo,
                    pupila + Vec2::new(radio * 0.28, radio * 0.20),
                    (radio * (0.10 - desanimo * 0.06)).max(1.5),
                )?;
            }

            if parpado > 0.02 {
                // Párpado caído: parte alta del círculo cortada por una cuerda inclinada.
                let y0 = y - radio + 2.0 * radio * parpado;
                let pendiente = tri * 0.28 * lado;
                if let Some((arco, (a, b))) = Self::parte_alta_del_circulo(x, y, radio, y0, pendiente) {
                    let aplastar = |v: Vec2| Vec2::new(v.x, y + (v.y - y) * abierto);
                    let poli: Vec<Vec2> = arco.into_iter().map(aplastar).collect();
                    poligono(m, p.piel, &poli)?;
                    trazo(m, p.tinta, &[aplastar(a), aplastar(b)], grosor * 0.7, grosor * 0.7, 0.0)?;
                }
            }
        }
        Ok(())
    }

    /// Nariz larga y redondeada con un ligero gancho: baja desde el entrecejo
    /// casi hasta la sonrisa.
    fn dibujar_nariz(&self, m: &mut MeshBuilder, p: &Paleta, grosor: f32) -> GameResult {
        let y_arriba = -CARA_ALTO * 0.10;
        let y_abajo = CARA_ALTO * 0.05;
        let gancho = CARA_ANCHO * 0.05;
        let p0 = Vec2::new(-CARA_ANCHO * 0.015, y_arriba);
        let p1 = Vec2::new(gancho, CARA_ALTO * 0.08);
        let p2 = Vec2::new(gancho * 0.6, y_abajo);
        let puntos = bezier(p0, p1, p2, 10);

        let grosor_nariz = (CARA_ANCHO * 0.055).max(6.0);
        trazo(
            m,
            p.tinta,
            &puntos,
            grosor_nariz + grosor * 0.4 + 1.0,
            grosor_nariz * 1.15 + grosor * 0.4 + 1.0,
            0.0,
        )?;
        trazo(m, p.sombra, &puntos, grosor_nariz, grosor_nariz * 1.15, 0.0)?;

        // Bulbo redondeado en la punta, con su propio brillo.
        let radio_bulbo = (CARA_ANCHO * 0.045).max(5.0);
        circulo(m, p.tinta, p2, radio_bulbo + (grosor * 0.35).max(2.0))?;
        circulo(m, p.rubor, p2, radio_bulbo)?;
        circulo(
            m,
            p.brillo,
            p2 + Vec2::new(-radio_bulbo * 0.35, -radio_bulbo * 0.4),
            (radio_bulbo * 0.32).max(1.5),
        )
    }

    // ------------------------------------------------------------------
    // Boca
    // ------------------------------------------------------------------

    /// Altura del borde superior e inferior de la boca en la columna `u`
    /// (-1 = comisura izquierda, 1 = derecha). Con `apertura` = 0 es una
    /// sonrisa en "D"; con 1, un óvalo (la "O"). En medio se mezclan punto a punto.
    fn bordes_boca(y: f32, alto: f32, apertura: f32, u: f32) -> (f32, f32) {
        let u2 = 1.0 - u * u;
        let mitad = alto / 2.0 * u2.max(0.0).sqrt();
        let sup_d = y - alto * 0.5 + alto * 0.30 * u2;
        let inf_d = y - alto * 0.5 + alto * u2.max(0.0).powf(0.7);
        (
            sup_d + (y - mitad - sup_d) * apertura,
            inf_d + (y + mitad - inf_d) * apertura,
        )
    }

    fn contorno_boca(x: f32, y: f32, ancho: f32, alto: f32, apertura: f32, expansion: f32) -> Vec<Vec2> {
        let n = 24;
        let mut inf_pts = Vec::with_capacity(n + 1);
        let mut sup_pts = Vec::with_capacity(n + 1);
        for i in 0..=n {
            let u = (PI * i as f32 / n as f32).cos(); // 1 -> -1, más denso en las comisuras
            let (sup, inf) = Self::bordes_boca(y, alto, apertura, u);
            inf_pts.push(Vec2::new(x + u * ancho / 2.0, inf));
            sup_pts.push(Vec2::new(x + u * ancho / 2.0, sup));
        }
        let mut puntos = inf_pts;
        puntos.extend(sup_pts.into_iter().rev());
        if expansion != 0.0 {
            let kx = 1.0 + expansion / (ancho / 2.0).max(1.0);
            let ky = 1.0 + expansion / (alto / 2.0).max(1.0);
            for q in puntos.iter_mut() {
                *q = Vec2::new(x + (q.x - x) * kx, y + (q.y - y) * ky);
            }
        }
        puntos
    }

    /// Boca única que se transforma sin cortes entre la "O" de sorpresa y la
    /// sonrisa amplia (`gesto` 1 = sorpresa, 0 = sonrisa). En reposo reparte
    /// entre sonrisa con dientes, puchero (tristeza) y línea plana (cansancio).
    fn dibujar_boca(&self, m: &mut MeshBuilder, gesto: f32, p: &Paleta, grosor: f32, tri: f32) -> GameResult {
        let apertura = l01(gesto);
        let factor_sonrisa = 1.0 - apertura;
        let can = self.cansancio;
        let eu = self.euforia;
        let factor_alegre = factor_sonrisa * (1.0 - tri) * (1.0 - can);
        let factor_triste = factor_sonrisa * tri;
        let factor_cansada = factor_sonrisa * can;
        let x = 0.0;
        let y = CARA_ALTO * (0.27 + apertura * 0.05);

        let radio_o = CARA_ANCHO * 0.11;
        let ancho_boca = CARA_ANCHO * (0.70 * factor_alegre * (1.0 + 0.22 * eu) + 0.40 * factor_triste)
            + radio_o * 2.0 * apertura;
        let alto_boca = CARA_ALTO * (0.36 * factor_alegre * (1.0 + 0.25 * eu) + 0.16 * factor_triste)
            + radio_o * 2.0 * apertura;
        // En el puchero la cavidad desaparece: solo queda la línea.
        let presencia = ((apertura + factor_alegre) * 1.25).min(1.0);

        if presencia > 0.04 {
            let (ancho_e, alto_e) = (ancho_boca * presencia, alto_boca * presencia);
            let borde = grosor * 0.9;
            poligono(m, p.tinta, &Self::contorno_boca(x, y, ancho_e, alto_e, apertura, borde))?;
            // Comisuras redondeadas en vez de picos (solo en la sonrisa).
            if factor_alegre > 0.05 {
                for lado in [-1.0_f32, 1.0] {
                    let (sup, _) = Self::bordes_boca(y, alto_e, apertura, lado);
                    let radio = borde * 0.95 * (factor_alegre * 2.0).min(1.0);
                    circulo(m, p.tinta, Vec2::new(x + lado * (ancho_e / 2.0 + borde * 0.35), sup - borde * 0.35), radio)?;
                }
            }
            // La cavidad pasa de tono lengua ("O") a fondo oscuro (sonrisa).
            let cavidad = mezclar(p.tinta, p.lengua, apertura);
            poligono(m, cavidad, &Self::contorno_boca(x, y, ancho_e, alto_e, apertura, 0.0))?;

            if factor_alegre > 0.03 {
                let a = (factor_alegre * 1.3).min(1.0);
                let (_, fondo) = Self::bordes_boca(y, alto_e, apertura, 0.0);
                elipse(
                    m,
                    mezclar(cavidad, p.lengua, a),
                    Vec2::new(x, fondo - alto_e * 0.17),
                    ancho_e * 0.52,
                    alto_e * 0.27,
                )?;
                let color_diente = mezclar(cavidad, p.brillo, a);
                let color_linea = mezclar(color_diente, p.tinta, a);
                // Dientes: siguen la curva del labio superior.
                let divisiones = 6;
                let grosor_linea = (grosor * 0.25).max(1.4);
                let limites = |u: f32| -> (f32, f32) {
                    let (sup, inf) = Self::bordes_boca(y, alto_e, apertura, u);
                    let y_alto = sup + 1.5;
                    let y_bajo = (sup + alto_e * 0.30).min(inf - 1.0).max(y_alto + 1.0);
                    (y_alto, y_bajo)
                };
                let mut arriba = Vec::with_capacity(17);
                let mut abajo = Vec::with_capacity(17);
                for i in 0..17 {
                    let u = -0.94 + 1.88 * i as f32 / 16.0;
                    let (y_alto, y_bajo) = limites(u);
                    arriba.push(Vec2::new(x + u * ancho_e / 2.0, y_alto));
                    abajo.push(Vec2::new(x + u * ancho_e / 2.0, y_bajo));
                }
                let mut poli = arriba;
                poli.extend(abajo.iter().rev().copied());
                poligono(m, color_diente, &poli)?;
                trazo(m, color_linea, &abajo, grosor_linea, grosor_linea, 0.0)?;
                for i in 1..divisiones {
                    let u = -0.94 + 1.88 * i as f32 / divisiones as f32;
                    let (y_alto, y_bajo) = limites(u);
                    let xx = x + u * ancho_e / 2.0;
                    trazo(
                        m,
                        color_linea,
                        &[Vec2::new(xx, y_alto), Vec2::new(xx, y_bajo)],
                        grosor_linea * 0.8,
                        grosor_linea * 0.8,
                        0.0,
                    )?;
                }
            }

            if factor_alegre > 0.25 {
                // Hoyuelos: pequeños paréntesis junto a las comisuras.
                let grosor_h = grosor * 0.6 * ((factor_alegre - 0.25) * 2.0).min(1.0);
                for lado in [-1.0_f32, 1.0] {
                    let (sup, _) = Self::bordes_boca(y, alto_e, apertura, lado);
                    let xe = x + lado * (ancho_e / 2.0 + borde + 5.0);
                    let puntos = bezier(
                        Vec2::new(xe - lado * 3.0, sup - alto_e * 0.06),
                        Vec2::new(xe + lado * 8.0, sup + alto_e * 0.16),
                        Vec2::new(xe - lado * 3.0, sup + alto_e * 0.38),
                        6,
                    );
                    trazo(m, p.tinta, &puntos, grosor_h, grosor_h * 0.5, 0.0)?;
                }
            }
        }

        if factor_cansada > 0.03 {
            // Cansada: línea corta y casi plana, con las comisuras apenas caídas.
            let mitad = CARA_ANCHO * 0.13 * (factor_cansada * 1.4).min(1.0);
            let puntos = bezier(
                Vec2::new(x - mitad, y + 4.0),
                Vec2::new(x, y - 1.0),
                Vec2::new(x + mitad, y + 4.0),
                8,
            );
            let g = (grosor * 0.75 * (factor_cansada * 1.4).min(1.0)).max(2.5);
            trazo(m, p.tinta, &puntos, g, g * 0.8, 0.3)?;
        }

        if factor_triste > 0.03 {
            // Comisuras hacia abajo: el clásico puchero.
            let ancho_puchero = ancho_boca * 0.85;
            let caida = alto_boca * 0.55;
            let puntos = bezier(
                Vec2::new(x - ancho_puchero / 2.0, y + caida),
                Vec2::new(x, y - alto_boca * 0.10),
                Vec2::new(x + ancho_puchero / 2.0, y + caida),
                10,
            );
            let g = (grosor * 0.75 * (factor_triste * 1.4).min(1.0)).max(2.0);
            trazo(m, p.tinta, &puntos, g, g * 0.6, 0.5)?;
        }
        Ok(())
    }

    // ------------------------------------------------------------------
    // Lágrima y sudor
    // ------------------------------------------------------------------

    /// Gota con forma de lágrima (punta arriba) y contorno de tinta.
    fn gota(m: &mut MeshBuilder, pos: Vec2, radio: f32, p: &Paleta) -> GameResult {
        for (r, color) in [(radio + 2.5, p.tinta), (radio, p.brillo)] {
            poligono(
                m,
                color,
                &[
                    Vec2::new(pos.x, pos.y - r * 2.2),
                    Vec2::new(pos.x - r * 0.9, pos.y - r * 0.3),
                    Vec2::new(pos.x + r * 0.9, pos.y - r * 0.3),
                ],
            )?;
            circulo(m, color, pos, r)?;
        }
        Ok(())
    }

    /// Una lagrimita que solo aparece en los niveles más tristes (tristeza > 0.6).
    fn dibujar_lagrima(&self, m: &mut MeshBuilder, ms: f32, p: &Paleta, tri: f32) -> GameResult {
        let aparicion = l01((tri - 0.6) / 0.4);
        if aparicion <= 0.0 {
            return Ok(());
        }
        let avance = l01((ms - self.dur_salida) / self.dur_entrada);
        let pos = Vec2::new(
            CARA_ANCHO * 0.25,
            CARA_ALTO * 0.04 + avance * CARA_ALTO * 0.20 * aparicion,
        );
        Self::gota(m, pos, (4.5 + 3.0 * aparicion) * (ms / 300.0).min(1.0), p)
    }

    /// Gotas de sudor que salen disparadas de las sienes con el susto.
    /// Con tristeza o cansancio casi no hay.
    fn dibujar_sudor(&self, m: &mut MeshBuilder, ms: f32, p: &Paleta, tri: f32) -> GameResult {
        for g in &self.gotas {
            let t = ms / 1000.0 - 0.23 - g.retraso;
            if t <= 0.0 {
                continue;
            }
            let vida = t / 0.75;
            if vida >= 1.0 {
                continue;
            }
            let radio = 8.0
                * g.tamano
                * (t * 9.0).min(1.0)
                * (1.0 - suave((vida - 0.6) / 0.4))
                * (1.0 - tri.max(self.cansancio) * 0.9);
            if radio < 0.8 {
                continue;
            }
            let pos = Vec2::new(
                g.lado * (CARA_ANCHO * 0.40 + g.vx * t),
                -CARA_ALTO * 0.24 + g.vy * t + 0.5 * 550.0 * t * t,
            );
            Self::gota(m, pos, radio, p)?;
        }
        Ok(())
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
        muestras.push(muestra.max(-32767.0).min(32767.0) as i16);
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
        assert!((duracion_seg - 1.28).abs() < 1e-6);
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
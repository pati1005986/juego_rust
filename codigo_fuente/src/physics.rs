//! Física del mundo: rectángulos AABB con la semántica de `pygame.Rect`,
//! utilidades matemáticas y de color, y las plataformas (normales, móviles y
//! trampa) contra las que colisionan jugador y enemigos.
//!
//! Las posiciones de colisión son enteras (como en la versión Pygame) y los
//! restos subpíxel se guardan aparte en cada cuerpo. Así la simulación es
//! idéntica en cualquier máquina para una misma semilla y paso fijo.

use ggez::glam::Vec2;
use ggez::graphics::{self, Color, DrawMode, MeshBuilder};
use ggez::GameResult;
use rand::Rng;
use std::f32::consts::{PI, TAU};

// ---------------------------------------------------------------------------
// Rectángulo AABB
// ---------------------------------------------------------------------------

/// Caja alineada a los ejes con coordenadas enteras.
///
/// Reproduce la semántica de `pygame.Rect`: `derecha` y `abajo` son
/// exclusivos y dos rectángulos que solo se tocan por el borde **no**
/// colisionan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rectangulo {
    pub x: i32,
    pub y: i32,
    pub ancho: i32,
    pub alto: i32,
}

impl Rectangulo {
    pub const fn nuevo(x: i32, y: i32, ancho: i32, alto: i32) -> Self {
        Self { x, y, ancho, alto }
    }

    #[inline]
    pub fn izquierda(&self) -> i32 {
        self.x
    }
    #[inline]
    pub fn derecha(&self) -> i32 {
        self.x + self.ancho
    }
    #[inline]
    pub fn arriba(&self) -> i32 {
        self.y
    }
    #[inline]
    pub fn abajo(&self) -> i32 {
        self.y + self.alto
    }
    #[inline]
    pub fn centro_x(&self) -> i32 {
        self.x + self.ancho / 2
    }
    #[inline]
    pub fn centro_y(&self) -> i32 {
        self.y + self.alto / 2
    }
    pub fn centro(&self) -> Vec2 {
        Vec2::new(self.centro_x() as f32, self.centro_y() as f32)
    }

    pub fn fijar_derecha(&mut self, valor: i32) {
        self.x = valor - self.ancho;
    }
    pub fn fijar_abajo(&mut self, valor: i32) {
        self.y = valor - self.alto;
    }
    pub fn fijar_centro_x(&mut self, valor: i32) {
        self.x = valor - self.ancho / 2;
    }
    pub fn fijar_centro(&mut self, x: i32, y: i32) {
        self.x = x - self.ancho / 2;
        self.y = y - self.alto / 2;
    }

    /// Copia desplazada (equivale a `Rect.move`).
    pub fn desplazado(&self, dx: i32, dy: i32) -> Self {
        Self::nuevo(self.x + dx, self.y + dy, self.ancho, self.alto)
    }

    /// Prueba de solape AABB estricta (equivale a `Rect.colliderect`).
    #[inline]
    pub fn colisiona(&self, otro: &Rectangulo) -> bool {
        self.ancho > 0
            && self.alto > 0
            && otro.ancho > 0
            && otro.alto > 0
            && self.x < otro.derecha()
            && otro.x < self.derecha()
            && self.y < otro.abajo()
            && otro.y < self.abajo()
    }

    /// `true` si el segmento `a -> b` atraviesa el rectángulo
    /// (recorte de Liang–Barsky; equivale a `Rect.clipline` no vacío).
    pub fn corta_segmento(&self, a: Vec2, b: Vec2) -> bool {
        if self.ancho <= 0 || self.alto <= 0 {
            return false;
        }
        let (x_min, x_max) = (self.x as f32, (self.derecha() - 1) as f32);
        let (y_min, y_max) = (self.y as f32, (self.abajo() - 1) as f32);
        let d = b - a;
        let mut t0 = 0.0_f32;
        let mut t1 = 1.0_f32;
        let pruebas = [
            (-d.x, a.x - x_min),
            (d.x, x_max - a.x),
            (-d.y, a.y - y_min),
            (d.y, y_max - a.y),
        ];
        for (p, q) in pruebas {
            if p == 0.0 {
                if q < 0.0 {
                    return false;
                }
                continue;
            }
            let r = q / p;
            if p < 0.0 {
                if r > t1 {
                    return false;
                }
                t0 = t0.max(r);
            } else {
                if r < t0 {
                    return false;
                }
                t1 = t1.min(r);
            }
        }
        t0 <= t1
    }

    pub fn a_ggez(&self) -> graphics::Rect {
        graphics::Rect::new(self.x as f32, self.y as f32, self.ancho as f32, self.alto as f32)
    }
}

// ---------------------------------------------------------------------------
// Utilidades matemáticas
// ---------------------------------------------------------------------------

#[inline]
pub fn interpolar(actual: f32, objetivo: f32, factor: f32) -> f32 {
    actual + (objetivo - actual) * factor
}

/// Mueve `valor` hacia `objetivo` como mucho `paso` unidades.
#[inline]
pub fn acercar(valor: f32, objetivo: f32, paso: f32) -> f32 {
    if valor < objetivo {
        (valor + paso).min(objetivo)
    } else {
        (valor - paso).max(objetivo)
    }
}

/// Signo entero de un valor (−1, 0 ó 1).
#[inline]
pub fn signo(valor: f32) -> i32 {
    if valor > 0.0 {
        1
    } else if valor < 0.0 {
        -1
    } else {
        0
    }
}

/// Curva suave 0..1 (smoothstep).
#[inline]
pub fn suavizar(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// ---------------------------------------------------------------------------
// Color
// ---------------------------------------------------------------------------

/// HSV -> RGB con la misma fórmula que `colorsys.hsv_to_rgb`.
pub fn color_hsv(hue: f32, saturacion: f32, valor: f32) -> Color {
    let h = hue.rem_euclid(1.0);
    let i = (h * 6.0).floor();
    let f = h * 6.0 - i;
    let p = valor * (1.0 - saturacion);
    let q = valor * (1.0 - saturacion * f);
    let t = valor * (1.0 - saturacion * (1.0 - f));
    let (r, g, b) = match (i as i32).rem_euclid(6) {
        0 => (valor, t, p),
        1 => (q, valor, p),
        2 => (p, valor, t),
        3 => (p, q, valor),
        4 => (t, p, valor),
        _ => (valor, p, q),
    };
    Color::new(r, g, b, 1.0)
}

/// Color vivo a partir de un matiz (equivale a `color_desde_hue`).
pub fn color_desde_hue(hue: f32) -> Color {
    color_hsv(hue, 0.65, 0.95)
}

/// RGB -> (matiz, saturación, valor) en 0..1.
pub fn color_a_hsv(color: Color) -> (f32, f32, f32) {
    let (r, g, b) = (color.r, color.g, color.b);
    let maximo = r.max(g).max(b);
    let minimo = r.min(g).min(b);
    let valor = maximo;
    if maximo == minimo {
        return (0.0, 0.0, valor);
    }
    let saturacion = (maximo - minimo) / maximo;
    let rc = (maximo - r) / (maximo - minimo);
    let gc = (maximo - g) / (maximo - minimo);
    let bc = (maximo - b) / (maximo - minimo);
    let h = if r == maximo {
        bc - gc
    } else if g == maximo {
        2.0 + rc - bc
    } else {
        4.0 + gc - rc
    };
    ((h / 6.0).rem_euclid(1.0), saturacion, valor)
}

/// Multiplica el brillo de un color (las sombras y luces del pixel-art).
pub fn tono(color: Color, factor: f32) -> Color {
    Color::new(
        (color.r * factor).clamp(0.0, 1.0),
        (color.g * factor).clamp(0.0, 1.0),
        (color.b * factor).clamp(0.0, 1.0),
        color.a,
    )
}

/// Interpola linealmente entre dos colores.
pub fn mezclar(a: Color, b: Color, factor: f32) -> Color {
    let f = factor.clamp(0.0, 1.0);
    Color::new(
        a.r + (b.r - a.r) * f,
        a.g + (b.g - a.g) * f,
        a.b + (b.b - a.b) * f,
        a.a + (b.a - a.a) * f,
    )
}

/// Alinea una figura a la grilla común de 4 píxeles usada por personajes,
/// enemigos y plataformas.
pub fn rect_pixel(x: f32, y: f32, ancho: f32, alto: f32) -> graphics::Rect {
    const PIXEL: f32 = 4.0;
    graphics::Rect::new(
        (x / PIXEL).round() * PIXEL,
        (y / PIXEL).round() * PIXEL,
        (ancho / PIXEL).round().max(1.0) * PIXEL,
        (alto / PIXEL).round().max(1.0) * PIXEL,
    )
}

/// Mezcla un color con su gris de luminancia (`factor` 0 = color pleno,
/// 1 = gris total). Sustituye a `escala_grises` de la versión Pygame:
/// en vez de desaturar la superficie completa cada fotograma, cada objeto
/// desatura su propio color al dibujarse.
pub fn desaturar(color: Color, factor: f32) -> Color {
    if factor <= 0.0 {
        return color;
    }
    let gris = 0.299 * color.r + 0.587 * color.g + 0.114 * color.b;
    mezclar(color, Color::new(gris, gris, gris, color.a), factor)
}

pub fn con_alfa(color: Color, alfa: f32) -> Color {
    Color::new(color.r, color.g, color.b, alfa.clamp(0.0, 1.0))
}

pub fn invertir(color: Color) -> Color {
    Color::new(1.0 - color.r, 1.0 - color.g, 1.0 - color.b, color.a)
}

// ---------------------------------------------------------------------------
// Pixel-art: pincel de bloques, cinemática inversa y cadenas
// ---------------------------------------------------------------------------

/// Lado del píxel lógico: toda la figura se alinea a esta grilla.
pub const PIXEL: f32 = 4.0;

/// Redondea un valor a la grilla de píxeles.
#[inline]
pub fn cuadricula(valor: f32) -> f32 {
    // Redondeo "hacia arriba en los empates": invariante a traslaciones de
    // múltiplos de 4, así un bloque nunca cambia de ancho por un empate.
    (valor / PIXEL + 0.5).floor() * PIXEL
}

/// Cinemática inversa de dos huesos (hombro-codo-mano, cadera-rodilla-pie).
///
/// Devuelve `(articulación, extremo)`. Si el objetivo queda fuera de alcance
/// el extremo se queda en el máximo estirado. `sesgo` elige hacia qué lado
/// se dobla la articulación (la rodilla hacia delante, el codo hacia fuera).
pub fn ik_dos_huesos(origen: Vec2, objetivo: Vec2, l1: f32, l2: f32, sesgo: Vec2) -> (Vec2, Vec2) {
    let delta = objetivo - origen;
    let distancia = delta.length().max(0.001);
    let direccion = delta / distancia;
    let d = distancia.min(l1 + l2 - 0.5);
    let a = (l1 * l1 - l2 * l2 + d * d) / (2.0 * d);
    let h = (l1 * l1 - a * a).max(0.0).sqrt();
    let mut normal = Vec2::new(-direccion.y, direccion.x);
    if normal.dot(sesgo) < 0.0 {
        normal = -normal;
    }
    (origen + direccion * a + normal * h, origen + direccion * d)
}

/// Pincel de bloques de 4 px con contorno de 2 px. Las coordenadas son
/// locales; opcionalmente giran en cuartos de vuelta alrededor de un pivote
/// (un giro de 90° no rompe la grilla, así el pixel-art no se emborrona).
pub struct Pincel<'a> {
    pub malla: &'a mut MeshBuilder,
    pub cuartos: u8,
    pub pivote: Vec2,
    /// Multiplicador de opacidad (siluetas fantasma).
    pub alfa: f32,
}

impl<'a> Pincel<'a> {
    pub fn nuevo(malla: &'a mut MeshBuilder) -> Self {
        Self { malla, cuartos: 0, pivote: Vec2::ZERO, alfa: 1.0 }
    }

    #[allow(dead_code)]
    pub fn con_giro(mut self, cuartos: u8, pivote: Vec2) -> Self {
        self.cuartos = cuartos % 4;
        self.pivote = pivote;
        self
    }

    /// Gira un punto con el mismo giro que usan las cajas.
    pub fn gira(&self, p: Vec2) -> Vec2 {
        let mut d = p - self.pivote;
        for _ in 0..self.cuartos {
            d = Vec2::new(-d.y, d.x);
        }
        self.pivote + d
    }

    /// Caja alineada a la grilla por sus dos bordes (las cajas contiguas
    /// comparten borde y nunca dejan costuras).
    pub fn caja(&self, x: f32, y: f32, ancho: f32, alto: f32) -> graphics::Rect {
        let a = self.gira(Vec2::new(x, y));
        let b = self.gira(Vec2::new(x + ancho, y + alto));
        let (x0, x1) = (cuadricula(a.x.min(b.x)), cuadricula(a.x.max(b.x)));
        let (y0, y1) = (cuadricula(a.y.min(b.y)), cuadricula(a.y.max(b.y)));
        graphics::Rect::new(x0, y0, (x1 - x0).max(PIXEL), (y1 - y0).max(PIXEL))
    }

    fn tinta(&self, color: Color) -> Color {
        Color::new(color.r, color.g, color.b, color.a * self.alfa)
    }

    pub fn relleno(&mut self, x: f32, y: f32, ancho: f32, alto: f32, color: Color) -> GameResult {
        let r = self.caja(x, y, ancho, alto);
        self.malla.rectangle(DrawMode::fill(), r, self.tinta(color))?;
        Ok(())
    }

    /// Bloque con contorno de 2 px.
    pub fn bloque(&mut self, x: f32, y: f32, ancho: f32, alto: f32, color: Color, contorno: Color) -> GameResult {
        let r = self.caja(x, y, ancho, alto);
        let borde = graphics::Rect::new(r.x - 2.0, r.y - 2.0, r.w + 4.0, r.h + 4.0);
        self.malla.rectangle(DrawMode::fill(), borde, self.tinta(contorno))?;
        self.malla.rectangle(DrawMode::fill(), r, self.tinta(color))?;
        Ok(())
    }

    /// Silueta de varias piezas con un único contorno (primero todos los
    /// contornos y luego todos los rellenos).
    pub fn figura(&mut self, piezas: &[(f32, f32, f32, f32)], x: f32, y: f32, color: Color, contorno: Color) -> GameResult {
        for &(px, py, pw, ph) in piezas {
            let r = self.caja(x + px, y + py, pw, ph);
            let borde = graphics::Rect::new(r.x - 2.0, r.y - 2.0, r.w + 4.0, r.h + 4.0);
            self.malla.rectangle(DrawMode::fill(), borde, self.tinta(contorno))?;
        }
        for &(px, py, pw, ph) in piezas {
            self.relleno(x + px, y + py, pw, ph, color)?;
        }
        Ok(())
    }

    /// Tramado en damero de celdas de 4 px: pinta solo la mitad de las
    /// celdas (la transición clásica entre dos tonos del pixel-art).
    pub fn tramado(&mut self, x: f32, y: f32, ancho: f32, alto: f32, color: Color, fase: i32) -> GameResult {
        let columnas = (ancho / PIXEL).round() as i32;
        let filas = (alto / PIXEL).round() as i32;
        for j in 0..filas {
            for i in 0..columnas {
                if (i + j + fase).rem_euclid(2) == 0 {
                    self.relleno(x + i as f32 * PIXEL, y + j as f32 * PIXEL, PIXEL, PIXEL, color)?;
                }
            }
        }
        Ok(())
    }

    /// Extremidad o cinta: sella bloques de `grosor` a lo largo de una
    /// poligonal. Todos los contornos primero y los rellenos después;
    /// `color` recibe el índice del tramo.
    pub fn miembro(&mut self, puntos: &[Vec2], grosor: f32, color: &dyn Fn(usize) -> Color, contorno: Color) -> GameResult {
        let mut cajas: Vec<(graphics::Rect, usize)> = Vec::with_capacity(24);
        for (tramo, par) in puntos.windows(2).enumerate() {
            let pasos = (par[0].distance(par[1]) / 3.0).ceil().max(1.0) as i32;
            for i in 0..=pasos {
                let p = par[0].lerp(par[1], i as f32 / pasos as f32);
                let r = self.caja(p.x - grosor / 2.0, p.y - grosor / 2.0, grosor, grosor);
                if !cajas.iter().any(|(b, _)| b.x == r.x && b.y == r.y) {
                    cajas.push((r, tramo));
                }
            }
        }
        for (r, _) in &cajas {
            let borde = graphics::Rect::new(r.x - 2.0, r.y - 2.0, r.w + 4.0, r.h + 4.0);
            self.malla.rectangle(DrawMode::fill(), borde, self.tinta(contorno))?;
        }
        for (r, tramo) in &cajas {
            self.malla.rectangle(DrawMode::fill(), *r, self.tinta(color(*tramo)))?;
        }
        Ok(())
    }
}

/// Cadena de verlet anclada (bufandas, trapos): cada eslabón arrastra al
/// siguiente con inercia real, así los giros y las caídas se leen en la tela.
#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
pub struct Cadena<const N: usize> {
    pub p: [Vec2; N],
    previo: [Vec2; N],
    lista: bool,
}

#[allow(dead_code)]
impl<const N: usize> Cadena<N> {
    pub const fn vacia() -> Self {
        Self { p: [Vec2::ZERO; N], previo: [Vec2::ZERO; N], lista: false }
    }

    /// Fuerza una recolocación en reposo la próxima vez que se actualice.
    pub fn olvidar(&mut self) {
        self.lista = false;
    }

    pub fn colocar(&mut self, ancla: Vec2, paso: Vec2) {
        for i in 0..N {
            self.p[i] = ancla + paso * (i as f32 + 1.0);
            self.previo[i] = self.p[i];
        }
        self.lista = true;
    }

    /// Un paso: `aceleracion` (gravedad + viento) se aplica a todos los
    /// eslabones y `onda(i)` añade el aleteo propio de cada uno.
    pub fn paso(&mut self, ancla: Vec2, largo: f32, aceleracion: Vec2, amortiguacion: f32, suelo_y: f32, onda: &dyn Fn(usize) -> Vec2) {
        if !self.lista || self.p[0].distance(ancla) > largo * 6.0 {
            self.colocar(ancla, Vec2::new(0.0, largo));
        }
        let mut anterior = ancla;
        for i in 0..N {
            let velocidad = (self.p[i] - self.previo[i]) * amortiguacion;
            self.previo[i] = self.p[i];
            self.p[i] += velocidad + aceleracion + onda(i);
            let delta = self.p[i] - anterior;
            let d = delta.length();
            if d > largo {
                self.p[i] = anterior + delta / d * largo;
            }
            // La tela se apoya en el suelo en vez de atravesarlo.
            if self.p[i].y > suelo_y {
                self.p[i].y = suelo_y;
                self.previo[i].y = self.previo[i].y.min(suelo_y);
                self.previo[i].x = self.p[i].x - (self.p[i].x - self.previo[i].x) * 0.5;
            }
            anterior = self.p[i];
        }
    }
}

// ---------------------------------------------------------------------------
// Plataformas
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatronMovimiento {
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone)]
struct ParticulaImpacto {
    posicion: Vec2,
    velocidad: Vec2,
    vida: f32,
    vida_total: f32,
    color: Color,
    radio: f32,
}

/// Plataforma sólida, opcionalmente móvil o disfrazada de trampa.
#[derive(Debug, Clone)]
pub struct Plataforma {
    pub rect: Rectangulo,
    pub hue: f32,
    pub es_trampa: bool,
    pub trampa_activada: bool,
    pub progreso_trampa: f32,
    pub tiempo_desde_activacion: f32,
    pub patron_movimiento: Option<PatronMovimiento>,
    /// Píxeles que se desplazó en el último paso (para arrastrar cuerpos).
    pub desplazamiento_reciente: (i32, i32),
    amplitud_movimiento: f32,
    velocidad_movimiento: f32,
    origen: (i32, i32),
    fase_movimiento: f32,
    reloj_movimiento: f32,
    fase: f32,
    squash: f32,
    squash_velocidad: f32,
    particulas: Vec<ParticulaImpacto>,
}

#[inline]
fn semilla_granulada(x: i32, y: i32, columna: i32, fila: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(73856093);
    h ^= (y as u32).wrapping_mul(19349663);
    h ^= (columna as u32).wrapping_mul(83492791);
    h ^= (fila as u32).wrapping_mul(29943829);
    h ^= h >> 16;
    h = h.wrapping_mul(2246822519);
    h ^= h >> 13;
    h
}

#[inline]
fn aleatorio_granulado(semilla: u32) -> f32 {
    let h = semilla
        .wrapping_mul(3266489917)
        .wrapping_add(1013904223);
    (h >> 8) as f32 / 16_777_216.0
}

impl Plataforma {
    pub const TIEMPO_AVISO_TRAMPA: f32 = 0.65;
    const GRAVEDAD_PARTICULAS: f32 = 260.0;
    const RIGIDEZ_RESORTE: f32 = 120.0;
    const AMORTIGUACION_RESORTE: f32 = 12.0;

    /// Crea una plataforma. Si no es trampa, se vuelve móvil con
    /// probabilidad `probabilidad_movimiento`.
    #[allow(clippy::too_many_arguments)]
    pub fn nueva(
        rng: &mut impl Rng,
        x: i32,
        y: i32,
        ancho: i32,
        alto: i32,
        hue: f32,
        es_trampa: bool,
        probabilidad_movimiento: f32,
    ) -> Self {
        let patron_movimiento = if !es_trampa && rng.gen::<f32>() < probabilidad_movimiento {
            Some(if rng.gen_bool(0.5) {
                PatronMovimiento::Horizontal
            } else {
                PatronMovimiento::Vertical
            })
        } else {
            None
        };
        Self {
            rect: Rectangulo::nuevo(x, y, ancho, alto),
            hue,
            es_trampa,
            trampa_activada: false,
            progreso_trampa: 0.0,
            tiempo_desde_activacion: 0.0,
            patron_movimiento,
            desplazamiento_reciente: (0, 0),
            amplitud_movimiento: rng.gen_range(35.0..70.0),
            velocidad_movimiento: rng.gen_range(0.5..0.9),
            origen: (x, y),
            fase_movimiento: rng.gen_range(0.0..TAU),
            reloj_movimiento: 0.0,
            fase: rng.gen_range(0.0..TAU),
            squash: 0.0,
            squash_velocidad: 0.0,
            particulas: Vec::new(),
        }
    }

    /// Caja de colisión usada por la física. Las trampas usan un soporte más
    /// estrecho para poder aterrizar desde las esquinas sin ser empujado.
    pub fn rect_colision(&self) -> Rectangulo {
        let mut rect = self.rect;
        if !self.es_trampa {
            return rect;
        }
        let margen_x = 6.max((rect.ancho as f32 * 0.12) as i32);
        let altura_soporte = 8.max((rect.alto as f32 * 0.7) as i32);
        rect.x += margen_x;
        rect.ancho = 8.max(rect.ancho - margen_x * 2);
        rect.alto = altura_soporte;
        rect.y = self.rect.abajo() - rect.alto;
        rect
    }

    pub fn activar_trampa(&mut self) {
        if self.es_trampa && !self.trampa_activada {
            self.trampa_activada = true;
        }
    }

    pub fn lista_para_caer(&self) -> bool {
        self.trampa_activada && self.tiempo_desde_activacion >= Self::TIEMPO_AVISO_TRAMPA
    }

    /// Remezón elástico y salpicadura al aterrizar encima (solo visual).
    pub fn notificar_aterrizaje(&mut self, rng: &mut impl Rng, intensidad: f32) {
        let intensidad = intensidad.clamp(0.2, 2.2);
        self.squash_velocidad -= 16.0 * intensidad;
        let color_a = color_hsv(self.hue + 0.18, 0.75, 0.95);
        let color_b = color_hsv(self.hue, 0.6, 1.0);
        let cantidad = (5.0 + 4.0 * intensidad) as usize;
        for _ in 0..cantidad {
            let angulo = rng.gen_range(PI * 0.15..PI * 0.85);
            let rapidez = rng.gen_range(40.0..110.0) * intensidad;
            let vida = rng.gen_range(0.35..0.7);
            let lado = if rng.gen_bool(0.5) { -1.0 } else { 1.0 };
            let dispersion = self.rect.ancho as f32 * 0.3;
            self.particulas.push(ParticulaImpacto {
                posicion: Vec2::new(
                    self.rect.centro_x() as f32 + rng.gen_range(-dispersion..=dispersion),
                    self.rect.arriba() as f32,
                ),
                velocidad: Vec2::new(angulo.cos() * rapidez * lado, -angulo.sin() * rapidez),
                vida,
                vida_total: vida,
                color: if rng.gen_bool(0.5) { color_a } else { color_b },
                radio: rng.gen_range(1.5..3.5),
            });
        }
    }

    /// Avanza trampa, movimiento, resorte de squash y partículas.
    pub fn actualizar(&mut self, dt: f32) {
        let factor_fotograma = dt * 60.0;
        if self.trampa_activada {
            self.tiempo_desde_activacion += dt;
            self.progreso_trampa = (self.progreso_trampa + 0.045 * factor_fotograma).min(1.0);
        }

        if let Some(patron) = self.patron_movimiento {
            self.reloj_movimiento += dt;
            let angulo = self.reloj_movimiento * self.velocidad_movimiento + self.fase_movimiento;
            let desplazamiento = (angulo.sin() * self.amplitud_movimiento).round() as i32;
            let anterior = (self.rect.x, self.rect.y);
            match patron {
                PatronMovimiento::Horizontal => self.rect.x = self.origen.0 + desplazamiento,
                PatronMovimiento::Vertical => self.rect.y = self.origen.1 + desplazamiento,
            }
            self.desplazamiento_reciente = (self.rect.x - anterior.0, self.rect.y - anterior.1);
        } else {
            self.desplazamiento_reciente = (0, 0);
        }

        let aceleracion =
            -Self::RIGIDEZ_RESORTE * self.squash - Self::AMORTIGUACION_RESORTE * self.squash_velocidad;
        self.squash_velocidad += aceleracion * dt;
        self.squash += self.squash_velocidad * dt;
        if self.squash.abs() < 0.002 && self.squash_velocidad.abs() < 0.01 {
            self.squash = 0.0;
            self.squash_velocidad = 0.0;
        }

        self.particulas.retain_mut(|p| {
            p.vida -= dt;
            if p.vida <= 0.0 {
                return false;
            }
            p.velocidad.x *= 0.98;
            p.velocidad.y += Self::GRAVEDAD_PARTICULAS * dt;
            p.posicion += p.velocidad * dt;
            true
        });
    }

    /// Dibuja la plataforma en el lote de mallas del mundo.
    ///
    /// `gris` es la desaturación acumulada del nivel (0 = color pleno).
    ///
    /// Es una pieza de roca por estratos: casquete claro, tramado entre
    /// capas, venas de energía por las que viaja un pulso, runas talladas,
    /// raíces que cuelgan y remaches en los extremos. Todo el diseño sale de
    /// la posición *de origen* de la plataforma (no de la actual) para que
    /// las móviles no hagan "reptar" la textura. Las trampas llevan las
    /// mismas piezas con detalles casi imperceptibles fuera de lugar.
    pub fn dibujar(&self, malla: &mut MeshBuilder, tiempo: f32, gris: f32) -> GameResult {
        let rect = self.rect;
        let (ancho, alto) = (rect.ancho as f32, rect.alto as f32);

        // Squash & stretch: se aplasta y ensancha conservando el centro.
        let escala_y = (1.0 + self.squash).clamp(0.55, 1.45);
        let escala_x = 1.0 - (escala_y - 1.0) * 0.75 * 0.5;
        let ancho_v = ancho * escala_x;
        let alto_v = alto * escala_y;
        let x = rect.centro_x() as f32 - ancho_v / 2.0;
        let y = rect.centro_y() as f32 - alto_v / 2.0;
        let x0 = cuadricula(x);
        let y0 = cuadricula(y);
        let w = (cuadricula(x + ancho_v) - x0).max(2.0 * PIXEL);
        let h = (cuadricula(y + alto_v) - y0).max(2.0 * PIXEL);
        let columnas = (w / PIXEL) as i32;
        let filas = (h / PIXEL) as i32;

        // --- Paleta ---------------------------------------------------------
        let oscilacion = (tiempo * 1.3 + self.fase).sin() * 0.01;
        let mut base = color_hsv(self.hue + oscilacion, 0.62, 0.88);
        let peligro = Color::from_rgb(235, 60, 55);
        if self.es_trampa && self.trampa_activada {
            base = mezclar(base, peligro, 0.35 + 0.65 * self.progreso_trampa);
        }
        let negro = Color::new(0.025, 0.018, 0.035, 1.0);
        let luz = color_hsv(self.hue, 0.45, 1.0);
        let acento = color_hsv(self.hue + 0.18, 0.7, 0.9);
        let brillo = color_hsv(self.hue + 0.18, 0.25, 1.0);
        let casquete = mezclar(base, luz, 0.55);
        let sombra = tono(base, 0.55);
        let profundo = mezclar(tono(base, 0.34), negro, 0.35);
        let contorno = Color::new(0.05, 0.03, 0.08, 1.0);
        let d = |c: Color| desaturar(c, gris);
        let (base, luz, acento, brillo, casquete, sombra, profundo, contorno) =
            (d(base), d(luz), d(acento), d(brillo), d(casquete), d(sombra), d(profundo), d(contorno));

        // Azar estable por plataforma.
        let (ox, oy) = self.origen;
        let az = |k: i32| aleatorio_granulado(semilla_granulada(ox, oy, k, 13));
        let celda = |malla: &mut MeshBuilder, cx: f32, cy: f32, ancho: f32, alto: f32, color: Color| -> GameResult {
            malla.rectangle(DrawMode::fill(), graphics::Rect::new(cx, cy, ancho, alto), color)?;
            Ok(())
        };

        // Guía punteada del recorrido de las plataformas móviles.
        if let Some(patron) = self.patron_movimiento {
            let guia = con_alfa(luz, 0.22);
            let pasos = 8;
            for i in 0..=pasos {
                let t = i as f32 / pasos as f32 * 2.0 - 1.0;
                let desplazamiento = t * self.amplitud_movimiento;
                let punto = match patron {
                    PatronMovimiento::Horizontal => Vec2::new(
                        self.origen.0 as f32 + ancho / 2.0 + desplazamiento,
                        self.origen.1 as f32 + alto + 6.0,
                    ),
                    PatronMovimiento::Vertical => Vec2::new(
                        self.origen.0 as f32 - 6.0,
                        self.origen.1 as f32 + alto / 2.0 + desplazamiento,
                    ),
                };
                let r = rect_pixel(punto.x - 2.0, punto.y - 2.0, PIXEL, PIXEL);
                malla.rectangle(DrawMode::fill(), r, guia)?;
            }
        }

        // --- Sombra de contacto en dos escalones ----------------------------
        celda(malla, x0 + 4.0, y0 + h, w - 8.0, PIXEL, Color::new(0.0, 0.0, 0.0, 0.22))?;
        celda(malla, x0 + 12.0, y0 + h + PIXEL, (w - 24.0).max(PIXEL), PIXEL, Color::new(0.0, 0.0, 0.0, 0.12))?;

        // --- Raíces que cuelgan (se dibujan antes: el marco las recubre) ----
        let n_raices = (columnas / 7).max(1);
        let mut raices: Vec<(f32, f32, Color)> = Vec::new();
        for k in 0..n_raices {
            let a = az(k * 3 + 1);
            let b = az(k * 3 + 2);
            let rx = x0 + 8.0 + cuadricula((w - 20.0).max(0.0) * (k as f32 + a * 0.8) / n_raices as f32);
            let largo = 1 + (b * 3.0) as i32;
            let aleteo = (tiempo * 1.3 + k as f32 * 1.7 + self.fase).sin();
            for j in 0..largo {
                let ultimo = j == largo - 1;
                let desvio = if ultimo && aleteo > 0.55 {
                    PIXEL
                } else if j >= 1 && aleteo < -0.7 {
                    -PIXEL
                } else {
                    0.0
                };
                let tono_raiz = if ultimo && a > 0.6 {
                    con_alfa(acento, 0.55 + 0.45 * (0.5 + 0.5 * (tiempo * 3.0 + k as f32).sin()))
                } else {
                    profundo
                };
                raices.push((rx + desvio, y0 + h - PIXEL + j as f32 * PIXEL, tono_raiz));
            }
        }
        for (rx, ry, _) in &raices {
            celda(malla, rx - 2.0, ry - 2.0, PIXEL + 4.0, PIXEL + 4.0, contorno)?;
        }
        for (rx, ry, c) in &raices {
            celda(malla, *rx, *ry, PIXEL, PIXEL, *c)?;
        }

        // --- Silueta: contorno de 4 px con las esquinas escalonadas ---------
        let piezas = [(x0 + PIXEL, y0, w - 2.0 * PIXEL, h), (x0, y0 + PIXEL, w, h - 2.0 * PIXEL)];
        for &(px, py, pw, ph) in &piezas {
            celda(malla, px - PIXEL, py - PIXEL, pw + 2.0 * PIXEL, ph + 2.0 * PIXEL, contorno)?;
        }
        for &(px, py, pw, ph) in &piezas {
            celda(malla, px, py, pw, ph, base)?;
        }

        // --- Estratos: casquete claro, base, sombra y fondo, con tramado ----
        let escalera = [casquete, base, sombra, profundo];
        for fila in 0..filas {
            let yy = y0 + fila as f32 * PIXEL;
            let borde_fila = fila == 0 || fila == filas - 1;
            let (xa, wa) = if borde_fila { (x0 + PIXEL, w - 2.0 * PIXEL) } else { (x0, w) };
            let t = if filas > 1 { fila as f32 / (filas - 1) as f32 } else { 0.0 };
            let p = t * 3.0;
            let tramo = (p.floor() as usize).min(2);
            let f = p - tramo as f32;
            if f < 0.34 {
                celda(malla, xa, yy, wa, PIXEL, escalera[tramo])?;
            } else if f < 0.67 {
                celda(malla, xa, yy, wa, PIXEL, escalera[tramo])?;
                let siguiente = escalera[tramo + 1];
                for c in 0..columnas {
                    let cx = x0 + c as f32 * PIXEL;
                    if (c + fila) % 2 == 0 && cx >= xa && cx + PIXEL <= xa + wa {
                        celda(malla, cx, yy, PIXEL, PIXEL, siguiente)?;
                    }
                }
            } else {
                celda(malla, xa, yy, wa, PIXEL, escalera[tramo + 1])?;
            }
            // Juntas de ladrillo escalonadas, un poco más oscuras que su capa.
            if fila >= 1 && fila < filas - 1 {
                let junta = tono(escalera[if f < 0.67 { tramo } else { tramo + 1 }], 0.7);
                let desfase = if fila % 2 == 0 { 0 } else { 6 };
                let mut c = 3 + desfase + (az(200 + fila) * 4.0) as i32;
                while c < columnas - 1 {
                    celda(malla, x0 + c as f32 * PIXEL, yy, PIXEL, PIXEL, junta)?;
                    c += 12;
                }
            }
        }
        // Reflejo que recorre el borde superior cada cierto tiempo.
        let recorrido = ((tiempo * 0.25 + self.fase * 0.3).fract()) * (w + 48.0) - 24.0;
        let brillo_x = cuadricula(x0 + recorrido).clamp(x0 + PIXEL, x0 + w - 3.0 * PIXEL);
        if recorrido > 0.0 && recorrido < w {
            celda(malla, brillo_x, y0, 2.0 * PIXEL, PIXEL, con_alfa(brillo, 0.9))?;
        }

        // --- Venas de energía con un pulso viajero --------------------------
        if filas >= 4 {
            let mut fy = 1 + (az(0) * (filas - 3) as f32) as i32;
            let mut cx = x0 + 2.0 * PIXEL;
            let mut tramos: Vec<(f32, f32, f32)> = Vec::new();
            let mut k = 20;
            while cx < x0 + w - 3.0 * PIXEL {
                let corrida = (2.0 + (az(k) * 4.0).floor()) * PIXEL;
                k += 1;
                let corrida = corrida.min(x0 + w - 2.0 * PIXEL - cx);
                tramos.push((cx, y0 + fy as f32 * PIXEL, corrida));
                cx += corrida;
                let paso = az(k);
                k += 1;
                let antes = fy;
                if paso < 0.33 && fy > 1 {
                    fy -= 1;
                } else if paso > 0.66 && fy < filas - 3 {
                    fy += 1;
                }
                if fy != antes {
                    let ya = y0 + antes.min(fy) as f32 * PIXEL;
                    tramos.push((cx - PIXEL, ya, -1.0 - (antes - fy).abs() as f32 * PIXEL));
                }
            }
            let color_vena = if self.es_trampa && self.trampa_activada {
                con_alfa(peligro, 0.55 + 0.35 * (tiempo * 12.0).sin().abs())
            } else {
                con_alfa(acento, 0.5)
            };
            let mut largo_total = 0.0;
            for &(vx, vy, vl) in &tramos {
                if vl > 0.0 {
                    celda(malla, vx, vy, vl, PIXEL, color_vena)?;
                    largo_total += vl;
                } else {
                    celda(malla, vx, vy, PIXEL, -vl + PIXEL, color_vena)?;
                }
            }
            if largo_total > 0.0 {
                let mut pos = (tiempo * 0.45 + self.fase * 0.7).fract() * largo_total;
                for &(vx, vy, vl) in &tramos {
                    if vl <= 0.0 {
                        continue;
                    }
                    if pos < vl {
                        let px = cuadricula(vx + pos).min(vx + vl - PIXEL);
                        celda(malla, px, vy, PIXEL, PIXEL, con_alfa(brillo, 0.95))?;
                        if px - PIXEL >= vx {
                            celda(malla, px - PIXEL, vy, PIXEL, PIXEL, con_alfa(brillo, 0.45))?;
                        }
                        break;
                    }
                    pos -= vl;
                }
            }
        }

        // --- Runas talladas -------------------------------------------------
        if filas >= 4 && w >= 72.0 {
            let n_runas = ((w - 24.0) / 56.0).floor().max(1.0) as i32;
            let ry = y0 + if filas >= 5 { 2.0 * PIXEL } else { h - 3.0 * PIXEL };
            for g in 0..n_runas {
                let gx = x0 + 3.0 * PIXEL + cuadricula((w - 9.0 * PIXEL).max(0.0) * (g as f32 + 0.5) / n_runas as f32);
                let bits = 1 + (az(60 + g) * 15.0) as u32;
                let izq = [bits & 1 != 0, bits & 2 != 0];
                let centro = [bits & 4 != 0, bits & 8 != 0];
                // Las trampas llevan la runa con un trazo del lado derecho cambiado.
                let der = if self.es_trampa { [izq[0], !izq[1]] } else { izq };
                let encendidas = izq.iter().chain(&centro).chain(&der).filter(|b| **b).count().max(1);
                let latido = ((tiempo * 0.8 + g as f32).floor() as usize) % encendidas;
                let mut cuenta = 0;
                for fila_r in 0..2 {
                    for col_r in 0..3 {
                        let activa = match col_r {
                            0 => izq[fila_r],
                            1 => centro[fila_r],
                            _ => der[fila_r],
                        };
                        if !activa {
                            continue;
                        }
                        let color = if cuenta == latido { brillo } else { tono(profundo, 0.55) };
                        cuenta += 1;
                        celda(malla, gx + col_r as f32 * PIXEL, ry + fila_r as f32 * PIXEL, PIXEL, PIXEL, color)?;
                    }
                }
            }
        }

        // --- Remaches en los extremos --------------------------------------
        if filas >= 3 && columnas >= 6 {
            let mitad = y0 + cuadricula(h / 2.0 - 2.0);
            celda(malla, x0 + PIXEL, mitad, PIXEL, PIXEL, profundo)?;
            celda(malla, x0 + PIXEL, mitad - PIXEL, PIXEL, PIXEL, casquete)?;
            // La trampa "olvida" el remache de la derecha.
            if !self.es_trampa {
                celda(malla, x0 + w - 2.0 * PIXEL, mitad, PIXEL, PIXEL, profundo)?;
                celda(malla, x0 + w - 2.0 * PIXEL, mitad - PIXEL, PIXEL, PIXEL, casquete)?;
            }
        }

        // --- Chevrones de dirección en las móviles -------------------------
        if let Some(patron) = self.patron_movimiento {
            if filas >= 4 && w >= 56.0 {
                let angulo = self.reloj_movimiento * self.velocidad_movimiento + self.fase_movimiento;
                let sentido = if angulo.cos() >= 0.0 { 1.0_f32 } else { -1.0 };
                let n = ((w - 16.0) / 32.0).floor().max(1.0) as i32;
                for k in 0..n {
                    let cx = x0 + 16.0 + (w - 32.0) * (k as f32 + 0.5) / n as f32;
                    let ola = ((tiempo * 5.0 - k as f32 * 1.1 * sentido).sin() * 0.5 + 0.5).powi(2);
                    let color = con_alfa(brillo, 0.18 + 0.6 * ola);
                    let cy = y0 + PIXEL;
                    let celdas: [(f32, f32); 3] = match patron {
                        PatronMovimiento::Horizontal => {
                            if sentido > 0.0 {
                                [(0.0, 0.0), (PIXEL, PIXEL), (0.0, 2.0 * PIXEL)]
                            } else {
                                [(PIXEL, 0.0), (0.0, PIXEL), (PIXEL, 2.0 * PIXEL)]
                            }
                        }
                        PatronMovimiento::Vertical => {
                            if sentido > 0.0 {
                                [(0.0, PIXEL), (PIXEL, 2.0 * PIXEL), (2.0 * PIXEL, PIXEL)]
                            } else {
                                [(0.0, PIXEL), (PIXEL, 0.0), (2.0 * PIXEL, PIXEL)]
                            }
                        }
                    };
                    for (dx, dy) in celdas {
                        celda(malla, cuadricula(cx) + dx, cy + dy, PIXEL, PIXEL, color)?;
                    }
                }
            }
        }

        // --- Motas de cristal sobre el borde -------------------------------
        let n_motas = (columnas / 6).max(1);
        for k in 0..n_motas {
            if az(80 + k) < 0.5 {
                continue;
            }
            let mx = x0 + 2.0 * PIXEL + cuadricula((w - 6.0 * PIXEL).max(0.0) * (k as f32 + az(100 + k)) / n_motas as f32);
            let ladeo = if (tiempo * 2.0 + k as f32 + self.fase).sin() > 0.6 { PIXEL } else { 0.0 };
            let color = if az(120 + k) > 0.5 { acento } else { luz };
            let alto_cristal = if az(140 + k) > 0.8 { 2.0 * PIXEL } else { PIXEL };
            // Base fija y punta que se ladea con la brisa.
            celda(malla, mx - 2.0, y0 - PIXEL - 2.0, PIXEL + 4.0, PIXEL + 4.0, contorno)?;
            celda(malla, mx, y0 - PIXEL, PIXEL, PIXEL, tono(color, 0.7))?;
            celda(malla, mx - 2.0 + ladeo, y0 - PIXEL - alto_cristal - 2.0, PIXEL + 4.0, alto_cristal + 4.0, contorno)?;
            celda(malla, mx + ladeo, y0 - PIXEL - alto_cristal, PIXEL, alto_cristal, color)?;
            celda(malla, mx + ladeo, y0 - PIXEL - alto_cristal, PIXEL, PIXEL, con_alfa(brillo, 0.8))?;
        }

        if self.es_trampa {
            self.dibujar_trampa(malla, x0, y0, w, h, tiempo, contorno, profundo)?;
        }

        for p in &self.particulas {
            let factor = (p.vida / p.vida_total).clamp(0.0, 1.0);
            let lado = if p.radio * factor > 2.2 { 8.0 } else { PIXEL };
            let r = rect_pixel(p.posicion.x - lado / 2.0, p.posicion.y - lado / 2.0, lado, lado);
            malla.rectangle(DrawMode::fill(), r, con_alfa(desaturar(p.color, gris), factor.sqrt()))?;
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn dibujar_trampa(
        &self,
        malla: &mut MeshBuilder,
        x0: f32,
        y0: f32,
        w: f32,
        h: f32,
        tiempo: f32,
        contorno: Color,
        profundo: Color,
    ) -> GameResult {
        // Rayas de peligro sutiles: un observador atento puede leerlas.
        let pulso = 0.5 + 0.5 * (tiempo * 6.0 + self.fase).sin();
        let raya = Color::new(0.92, 0.24, 0.22, 0.16 + 0.12 * pulso);
        let mut rx = x0 + 3.0 * PIXEL;
        while rx < x0 + w - 2.0 * PIXEL {
            malla.rectangle(DrawMode::fill(), graphics::Rect::new(rx, y0 + PIXEL, PIXEL, (h - 2.0 * PIXEL).max(PIXEL)), raya)?;
            rx += 4.0 * PIXEL;
        }
        if !self.trampa_activada {
            return Ok(());
        }
        let progreso = self.progreso_trampa;
        let centro = cuadricula(x0 + w / 2.0);

        // Grietas que se abren en zigzag desde el centro.
        let pasos = (progreso * (w / PIXEL / 2.0)) as i32;
        for i in 0..pasos {
            let desvio = if i % 2 == 0 { 0.0 } else { PIXEL };
            let fila = (i % 3) as f32 * PIXEL;
            for lado in [-1.0_f32, 1.0] {
                let gx = centro + lado * (i as f32 * PIXEL + 2.0 * PIXEL);
                if gx > x0 + 2.0 * PIXEL && gx < x0 + w - 2.0 * PIXEL {
                    malla.rectangle(
                        DrawMode::fill(),
                        graphics::Rect::new(gx, y0 + PIXEL + fila + desvio, PIXEL, PIXEL),
                        contorno,
                    )?;
                }
            }
        }

        // Al activarse se abre una boca oscura con dientes y ojos rojos.
        let abertura = cuadricula(w * 0.75 * progreso);
        if abertura >= PIXEL {
            let boca_x = centro - cuadricula(abertura / 2.0);
            let boca_alto = cuadricula((h * 0.7).max(2.0 * PIXEL));
            malla.rectangle(
                DrawMode::fill(),
                graphics::Rect::new(boca_x, y0 + PIXEL, abertura, boca_alto),
                Color::from_rgb(22, 13, 35),
            )?;
            let blanco = Color::from_rgb(240, 236, 228);
            let dientes = (abertura / PIXEL) as i32;
            let (ox, oy) = self.origen;
            for i in 0..dientes {
                let dx = boca_x + i as f32 * PIXEL;
                let azar = aleatorio_granulado(semilla_granulada(ox, oy, i, 99));
                if i % 2 == 0 && azar > 0.18 {
                    let largo = if azar > 0.7 { 2.0 * PIXEL } else { PIXEL };
                    malla.rectangle(
                        DrawMode::fill(),
                        graphics::Rect::new(dx, y0 + PIXEL, PIXEL, (largo * progreso).max(PIXEL)),
                        blanco,
                    )?;
                } else if i % 2 == 1 && progreso > 0.5 && azar > 0.4 {
                    malla.rectangle(
                        DrawMode::fill(),
                        graphics::Rect::new(dx, y0 + PIXEL + boca_alto - PIXEL, PIXEL, PIXEL),
                        blanco,
                    )?;
                }
            }
        }
        let ojo = Color::new(1.0, 0.2, 0.15, progreso);
        for lado in [-1.0_f32, 1.0] {
            let ex = centro + lado * 3.0 * PIXEL - if lado < 0.0 { PIXEL } else { 0.0 };
            malla.rectangle(DrawMode::fill(), graphics::Rect::new(ex - 2.0, y0 - 2.0 * PIXEL - 2.0, PIXEL + 4.0, PIXEL + 4.0), con_alfa(contorno, progreso))?;
            malla.rectangle(DrawMode::fill(), graphics::Rect::new(ex, y0 - 2.0 * PIXEL, PIXEL, PIXEL), ojo)?;
        }

        // Cascotes que se desprenden por debajo.
        for k in 0..3 {
            let cae = (tiempo * 40.0 + k as f32 * 13.0 + self.fase * 9.0) % 28.0;
            let px = cuadricula(x0 + w * (0.2 + 0.3 * k as f32)) + if k == 1 { PIXEL } else { 0.0 };
            malla.rectangle(
                DrawMode::fill(),
                graphics::Rect::new(px, y0 + h + PIXEL + cuadricula(cae), PIXEL, PIXEL),
                con_alfa(profundo, progreso * (1.0 - cae / 28.0)),
            )?;
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Pruebas
// ---------------------------------------------------------------------------

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn colision_estricta_como_pygame() {
        let a = Rectangulo::nuevo(0, 0, 10, 10);
        assert!(a.colisiona(&Rectangulo::nuevo(9, 9, 5, 5)));
        assert!(!a.colisiona(&Rectangulo::nuevo(10, 0, 5, 5)), "tocar el borde no es colisión");
        assert!(!a.colisiona(&Rectangulo::nuevo(0, 0, 0, 5)), "rectángulo vacío");
    }

    #[test]
    fn segmento_atraviesa_caja() {
        let caja = Rectangulo::nuevo(10, 10, 10, 10);
        assert!(caja.corta_segmento(Vec2::new(0.0, 15.0), Vec2::new(30.0, 15.0)));
        assert!(!caja.corta_segmento(Vec2::new(0.0, 0.0), Vec2::new(30.0, 0.0)));
    }

    #[test]
    fn hsv_ida_y_vuelta() {
        let color = color_hsv(0.78, 0.65, 0.95);
        let (h, s, v) = color_a_hsv(color);
        assert!((h - 0.78).abs() < 0.01 && (s - 0.65).abs() < 0.01 && (v - 0.95).abs() < 0.01);
    }

    #[test]
    fn soporte_de_trampa_es_mas_estrecho() {
        let mut rng = rand::thread_rng();
        let trampa = Plataforma::nueva(&mut rng, 100, 300, 100, 20, 0.3, true, 0.0);
        let soporte = trampa.rect_colision();
        assert_eq!(soporte.x, 112);
        assert_eq!(soporte.ancho, 76);
        assert_eq!(soporte.abajo(), trampa.rect.abajo());
    }
}
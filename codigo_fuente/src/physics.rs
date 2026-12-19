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

        let oscilacion = (tiempo * 1.3 + self.fase).sin() * 0.01;
        let mut base = desaturar(color_hsv(self.hue + oscilacion, 0.62, 0.88), gris);
        if self.es_trampa && self.trampa_activada {
            let peligro = Color::from_rgb(235, 60, 55);
            base = mezclar(base, peligro, 0.35 + 0.65 * self.progreso_trampa);
        }
        let sombra = tono(base, 0.55);
        let luz = desaturar(color_hsv(self.hue, 0.45, 1.0), gris);
        let acento = desaturar(color_hsv(self.hue + 0.18, 0.7, 0.9), gris);
        let contorno = Color::new(0.05, 0.03, 0.08, 1.0);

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
                malla.circle(DrawMode::fill(), punto, 1.6, 0.5, guia)?;
            }
        }

        // Sombra de contacto.
        malla.rectangle(
            DrawMode::fill(),
            graphics::Rect::new(x + 4.0, y + alto_v, ancho_v - 8.0, 4.0),
            Color::new(0.0, 0.0, 0.0, 0.25),
        )?;
        // Cuerpo redondeado estilo caricatura: esquinas suaves y contorno fino.
        let radio = (alto_v * 0.24).clamp(5.0, 9.0);
        let grosor = 2.0;

        malla.rectangle(
            DrawMode::fill(),
            graphics::Rect::new(x - grosor + radio, y - grosor,
                (ancho_v + grosor * 2.0 - radio * 2.0).max(1.0),
                alto_v + grosor * 2.0),
            contorno,
        )?;
        malla.rectangle(
            DrawMode::fill(),
            graphics::Rect::new(x - grosor, y - grosor + radio,
                ancho_v + grosor * 2.0,
                (alto_v + grosor * 2.0 - radio * 2.0).max(1.0)),
            contorno,
        )?;
        for (cx, cy) in [
            (x - grosor + radio, y - grosor + radio),
            (x + ancho_v + grosor - radio, y - grosor + radio),
            (x - grosor + radio, y + alto_v + grosor - radio),
            (x + ancho_v + grosor - radio, y + alto_v + grosor - radio),
        ] {
            malla.circle(DrawMode::fill(), Vec2::new(cx, cy), radio, 12.0, contorno)?;
        }

        let radio_interno = (radio - grosor).max(3.0);
        malla.rectangle(
            DrawMode::fill(),
            graphics::Rect::new(x + radio_interno, y,
                (ancho_v - radio_interno * 2.0).max(1.0), alto_v),
            base,
        )?;
        malla.rectangle(
            DrawMode::fill(),
            graphics::Rect::new(x, y + radio_interno,
                ancho_v, (alto_v - radio_interno * 2.0).max(1.0)),
            base,
        )?;
        for (cx, cy) in [
            (x + radio_interno, y + radio_interno),
            (x + ancho_v - radio_interno, y + radio_interno),
            (x + radio_interno, y + alto_v - radio_interno),
            (x + ancho_v - radio_interno, y + alto_v - radio_interno),
        ] {
            malla.circle(DrawMode::fill(), Vec2::new(cx, cy), radio_interno, 12.0, base)?;
        }
        self.dibujar_textura_granulada(
            malla,
            x,
            y,
            ancho_v,
            alto_v,
            radio_interno,
            base,
            sombra,
            acento,
            gris,
        )?;
        malla.rectangle(
            DrawMode::fill(),
            graphics::Rect::new(x + 3.0, y + 2.0, (ancho_v - 6.0).max(1.0), 3.0),
            con_alfa(luz, 0.8),
        )?;
        // Acento pictórico: una pincelada corta que respira con el tiempo.
        let largo = (ancho_v * 0.28).max(6.0);
        let desplaz = ((tiempo * 0.7 + self.fase).sin() * 0.5 + 0.5) * (ancho_v - largo - 8.0).max(0.0);
        malla.rectangle(
            DrawMode::fill(),
            graphics::Rect::new(x + 4.0 + desplaz, y + alto_v * 0.4, largo, 3.0),
            con_alfa(acento, 0.75),
        )?;

        if self.es_trampa {
            self.dibujar_trampa(malla, x, y, ancho_v, alto_v, tiempo)?;
        }

        for p in &self.particulas {
            let factor = (p.vida / p.vida_total).clamp(0.0, 1.0);
            malla.circle(
                DrawMode::fill(),
                p.posicion,
                (p.radio * factor).max(0.6),
                0.5,
                con_alfa(desaturar(p.color, gris), factor),
            )?;
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn dibujar_textura_granulada(
        &self,
        malla: &mut MeshBuilder,
        x: f32,
        y: f32,
        ancho: f32,
        alto: f32,
        radio: f32,
        base: Color,
        sombra: Color,
        acento: Color,
        gris: f32,
    ) -> GameResult {
        let negro = desaturar(Color::new(0.025, 0.018, 0.035, 1.0), gris);
        let izquierda = x + radio * 0.35;
        let derecha = x + ancho - radio * 0.35;
        let arriba = y + 3.0;
        let abajo = y + alto - 3.0;

        // Bandas finas dan un degradado vertical continuo. La textura usa una
        // semilla estable por posición, por lo que no parpadea al mover el nivel.
        let mut fila = 0;
        let mut py = arriba;
        while py < abajo {
            let t = ((py - y) / alto.max(1.0)).clamp(0.0, 1.0);
            let semilla = semilla_granulada(
                self.rect.x,
                self.rect.y,
                0,
                fila,
            );
            let variacion = aleatorio_granulado(semilla);
            let profundidad = (t * 0.58 + variacion * 0.12).clamp(0.04, 0.72);
            let mut tono_banda = mezclar(base, negro, profundidad);
            if variacion > 0.76 {
                tono_banda = mezclar(tono_banda, acento, 0.12 + variacion * 0.16);
            }
            let alto_banda = ((abajo - py).min(3.0)).max(1.0);
            malla.rectangle(
                DrawMode::fill(),
                graphics::Rect::new(izquierda, py, (derecha - izquierda).max(1.0), alto_banda),
                con_alfa(desaturar(tono_banda, gris), 0.92),
            )?;
            py += 3.0;
            fila += 1;
        }

        // Granos irregulares y vetas cortas dentro del cuerpo redondeado.
        let semilla_base = semilla_granulada(self.rect.x, self.rect.y, 31, 17);
        let mut cy = y + 5.0;
        let mut fila = 0;
        while cy < y + alto - 4.0 {
            let mut cx = x + 6.0;
            let mut columna = 0;
            while cx < x + ancho - 5.0 {
                let semilla = semilla_base
                    ^ semilla_granulada(
                        self.rect.x,
                        self.rect.y,
                        columna,
                        fila,
                    );
                let n1 = aleatorio_granulado(semilla);
                let n2 = aleatorio_granulado(semilla.rotate_left(7));
                let n3 = aleatorio_granulado(semilla.rotate_left(13));

                if n1 > 0.48 {
                    let px = cx + n2 * 3.0;
                    let py = cy + n3 * 2.5;
                    let esquinas = [
                        (x + radio, y + radio),
                        (x + ancho - radio, y + radio),
                        (x + radio, y + alto - radio),
                        (x + ancho - radio, y + alto - radio),
                    ];
                    let mut fuera = false;
                    for (centro_x, centro_y) in esquinas {
                        let cerca_horizontal = (px - centro_x).abs() < radio;
                        let cerca_vertical = (py - centro_y).abs() < radio;
                        if cerca_horizontal
                            && cerca_vertical
                            && ((px - centro_x).powi(2) + (py - centro_y).powi(2)).sqrt()
                                > radio
                        {
                            fuera = true;
                        }
                    }
                    let dentro_esquina = !fuera;
                    if dentro_esquina {
                        let t = ((py - y) / alto.max(1.0)).clamp(0.0, 1.0);
                        let profundidad = (0.24 + t * 0.48 + n2 * 0.18).clamp(0.12, 0.82);
                        let mut color_grano = mezclar(sombra, negro, profundidad);
                        if n3 > 0.72 {
                            color_grano = mezclar(acento, negro, 0.42 + n1 * 0.28);
                        }
                        let tam = if n2 > 0.82 { 2.6 } else { 1.2 };
                        malla.rectangle(
                            DrawMode::fill(),
                            graphics::Rect::new(px, py, tam, if n3 > 0.66 { 2.0 } else { 1.0 }),
                            con_alfa(desaturar(color_grano, gris), 0.48 + n1 * 0.42),
                        )?;
                    }
                }
                cx += 6.0;
                columna += 1;
            }
            cy += 4.5;
            fila += 1;
        }

        Ok(())
    }

    fn dibujar_trampa(
        &self,
        malla: &mut MeshBuilder,
        x: f32,
        y: f32,
        ancho: f32,
        alto: f32,
        tiempo: f32,
    ) -> GameResult {
        // Rayas de peligro sutiles: un observador atento puede leerlas.
        let pulso = 0.5 + 0.5 * (tiempo * 6.0 + self.fase).sin();
        let raya = Color::new(0.92, 0.24, 0.22, 0.18 + 0.12 * pulso);
        let mut rx = x + 4.0;
        while rx < x + ancho - 6.0 {
            malla.rectangle(DrawMode::fill(), graphics::Rect::new(rx, y + 1.0, 3.0, alto - 2.0), raya)?;
            rx += 12.0;
        }
        if !self.trampa_activada {
            return Ok(());
        }
        // Al activarse se abre una boca oscura con ojos rojos.
        let progreso = self.progreso_trampa;
        let abertura = ancho * 0.75 * progreso;
        let centro_x = x + ancho / 2.0;
        malla.rectangle(
            DrawMode::fill(),
            graphics::Rect::new(centro_x - abertura / 2.0, y + 2.0, abertura, alto * 0.7),
            Color::from_rgb(22, 13, 35),
        )?;
        // Dientes.
        let dientes = 8;
        for i in 0..dientes {
            let dx = centro_x - abertura / 2.0 + (i as f32 + 0.5) * abertura / dientes as f32;
            malla.polygon(
                DrawMode::fill(),
                &[
                    Vec2::new(dx - 2.5, y + 2.0),
                    Vec2::new(dx + 2.5, y + 2.0),
                    Vec2::new(dx, y + 2.0 + 5.0 * progreso),
                ],
                Color::from_rgb(240, 236, 228),
            )
            .ok();
        }
        let ojo = Color::new(1.0, 0.2, 0.15, progreso);
        malla.circle(DrawMode::fill(), Vec2::new(centro_x - 9.0, y - 6.0), 2.5, 0.4, ojo)?;
        malla.circle(DrawMode::fill(), Vec2::new(centro_x + 9.0, y - 6.0), 2.5, 0.4, ojo)?;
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

//! "Los ojos de las manos": animación de caleidoscopio para el game over del
//! modo infinito.
//!
//! El personaje (el mismo humanoide pixel-art de `player.rs`) levanta las
//! manos; en cada palma se abre un ojo. Con esos dos ojos se tapa la cara y
//! entonces te mira desde donde estaban los suyos. Todo ocurre dentro de un
//! caleidoscopio de verdad: la escena se recorta en una cuña y se repite
//! con espejos a su alrededor, así que al personaje se le ve moverse
//! multiplicado en una flor de cuerpos.
//!
//! Cómo funciona el caleidoscopio (sin shaders ni texturas):
//!
//! 1. Se construye la escena como polígonos planos en coordenadas del lente
//!    (origen en el centro): fondo de pétalos y figuras flotantes + personaje.
//! 2. Cada polígono se recorta (Sutherland-Hodgman) contra una cuña de
//!    `TAU / n` radianes: la "ventana" del caleidoscopio.
//! 3. Lo que queda dentro de la cuña se copia `n` veces, girando las cuñas
//!    pares y reflejando las impares, de modo que las costuras encajan.
//! 4. Todo se vuelca en un único `MeshBuilder` (una sola malla por fotograma,
//!    igual que `Jugador::dibujar`).
//!
//! Este archivo es independiente: solo usa `ggez`. No lee teclado, no toca
//! audio ni el `StdRng` del juego; avanza con `actualizar(dt)`.
//!
//! Uso típico:
//!
//! ```ignore
//! // game.rs:  mod caleidoscopio;  (o `pub mod` en main.rs / lib.rs)
//! let mut anim = AnimacionCaleidoscopio::nueva(rng.gen(), jugador.color);
//! // cada paso de física (1/60 s):
//! anim.actualizar(DT);
//! // al dibujar:
//! anim.dibujar(ctx, lienzo, Vec2::new(ANCHO as f32 / 2.0, ALTO as f32 / 2.0))?;
//! if anim.terminada() { /* volver al juego */ }
//! ```

use ggez::glam::Vec2;
use ggez::graphics::{Canvas, Color, DrawParam, Mesh, MeshBuilder};
use ggez::{Context, GameResult};
use std::collections::HashSet;
use std::f32::consts::{PI, TAU};

/// Duración de una pasada completa de la animación, en segundos.
pub const DURACION_S: f32 = 9.5;

/// Radio del lente (la parte circular visible) con la animación abierta.
const RADIO_LENTE: f32 = 296.0;
/// Aumento del personaje respecto a su tamaño en el juego.
const ESCALA: f32 = 2.1;
/// Distancia del centro del lente a la que "está de pie" el personaje.
const RADIO_PERSONAJE: f32 = 180.0;
/// Tamaño de la rejilla pixel-art del personaje (igual que `player.rs`).
const PX: f32 = 4.0;
/// Segmentos con los que se aproxima cualquier círculo.
const SEGMENTOS_CIRCULO: usize = 64;
/// Desplazamientos de matiz respecto al color del personaje (análogos y complementarios).
const ACENTOS: [f32; 5] = [0.0, 0.08, -0.08, 0.5, 0.58];

// ---------------------------------------------------------------------------
// Tipos básicos
// ---------------------------------------------------------------------------

/// Polígono convexo plano con su color (coordenadas relativas al centro).
#[derive(Clone, Debug)]
struct Forma {
    puntos: Vec<Vec2>,
    color: Color,
}

/// Todo lo que cambia con el tiempo, calculado de una vez desde `t`.
#[derive(Clone, Copy, Debug)]
struct Estado {
    t: f32,
    /// 0 = lente cerrado, 1 = abierto del todo.
    abertura: f32,
    /// Manos subiendo hasta los lados de la cabeza (0..1).
    alzar: f32,
    /// Manos tapando la cara (0..1).
    cubrir: f32,
    /// Miedo / histeria creciente (0..1).
    tension: f32,
    /// Copias del caleidoscopio (siempre par para que las costuras casen).
    segmentos: usize,
    /// Cuánto se bambolea la ventana alrededor del personaje (radianes).
    desvio: f32,
    /// Giro global del dibujo (radianes).
    giro: f32,
    /// Párpados de las manos cerrados (0..1).
    ojos_cerrados: f32,
    /// Apertura del ojo grande del centro (0..1).
    ojo_central: f32,
    /// Fogonazo blanco en los cambios de fase (0..1).
    destello: f32,
}

/// Figura que orbita por el fondo del caleidoscopio.
#[derive(Clone, Copy, Debug)]
struct Flotante {
    radio: f32,
    angulo: f32,
    omega: f32,
    amp_radio: f32,
    fase: f32,
    tam: f32,
    tipo: u8,
    matiz: f32,
    saturacion: f32,
    valor: f32,
    alfa: f32,
}

/// Animación completa. Se crea con [`AnimacionCaleidoscopio::nueva`].
#[derive(Clone, Debug)]
pub struct AnimacionCaleidoscopio {
    color: Color,
    t: f32,
    bucle: bool,
    flotantes: Vec<Flotante>,
    semilla: u32,
}

// ---------------------------------------------------------------------------
// API pública
// ---------------------------------------------------------------------------

impl AnimacionCaleidoscopio {
    /// `semilla` reparte las figuras del fondo (usa `rng.gen()` para variar
    /// o un número fijo para que siempre salga igual). `color` es el del
    /// personaje (`jugador.color`).
    pub fn nueva(semilla: u64, color: Color) -> Self {
        let mut estado = semilla ^ 0x9E37_79B9_7F4A_7C15;
        if estado == 0 {
            estado = 0x1234_5678_9ABC_DEF1;
        }
        let mut azar = move || {
            // xorshift64*: suficiente para esparcir figuras.
            estado ^= estado >> 12;
            estado ^= estado << 25;
            estado ^= estado >> 27;
            let v = estado.wrapping_mul(0x2545_F491_4F6C_DD1D);
            ((v >> 40) as f32) / ((1u64 << 24) as f32)
        };

        let mut flotantes = Vec::with_capacity(72);
        for i in 0..72 {
            let tipo = match i % 6 {
                0 | 3 => 2, // ojos: el tema de la animación
                1 => 0,
                2 => 1,
                4 => 3,
                _ => 4,
            };
            let tam = if tipo == 2 { 12.0 + azar() * 12.0 } else { 8.0 + azar() * 18.0 };
            let signo = if azar() < 0.5 { -1.0 } else { 1.0 };
            flotantes.push(Flotante {
                radio: 40.0 + azar().sqrt() * 270.0,
                angulo: azar() * TAU,
                omega: signo * (0.10 + azar() * 0.45),
                amp_radio: 6.0 + azar() * 26.0,
                fase: azar() * TAU,
                tam,
                tipo,
                matiz: azar(),
                saturacion: 0.6 + azar() * 0.4,
                valor: 0.85 + azar() * 0.15,
                alfa: 0.75 + azar() * 0.25,
            });
        }
        Self { color, t: 0.0, bucle: false, flotantes, semilla: (semilla & 0xFFFF_FFFF) as u32 }
    }

    /// Si es `true`, al terminar vuelve a empezar (útil para previsualizar).
    pub fn con_bucle(mut self, bucle: bool) -> Self {
        self.bucle = bucle;
        self
    }

    /// Vuelve al primer fotograma.
    pub fn reiniciar(&mut self) {
        self.t = 0.0;
    }

    /// Avanza `dt` segundos (por ejemplo `1.0 / 60.0` por paso de física).
    pub fn actualizar(&mut self, dt: f32) {
        self.t += dt.max(0.0);
        if self.bucle && self.t >= DURACION_S {
            self.t -= DURACION_S;
        }
    }

    /// Segundos transcurridos desde el inicio.
    pub fn tiempo(&self) -> f32 {
        self.t
    }

    /// De 0.0 a 1.0.
    pub fn progreso(&self) -> f32 {
        (self.t / DURACION_S).clamp(0.0, 1.0)
    }

    /// `true` cuando ya se cerró el lente (nunca con `con_bucle(true)`).
    pub fn terminada(&self) -> bool {
        !self.bucle && self.t >= DURACION_S
    }

    /// Dibuja la animación centrada en `centro` (en coordenadas lógicas).
    /// Pinta un fondo negro alrededor del lente: es a pantalla completa.
    pub fn dibujar(&self, ctx: &mut Context, lienzo: &mut Canvas, centro: Vec2) -> GameResult {
        let formas = self.geometria();
        let mut malla = MeshBuilder::new();
        volcar(&formas, centro, &mut malla)?;
        let malla = Mesh::from_data(ctx, malla.build());
        lienzo.draw(&malla, DrawParam::new());
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Línea de tiempo
// ---------------------------------------------------------------------------

fn estado_en(t: f32) -> Estado {
    let t = t.clamp(0.0, DURACION_S);
    let cierre = suave(8.4, DURACION_S, t);
    let abertura = suave(0.0, 1.0, t) * (1.0 - cierre);
    let alzar = suave(1.0, 2.5, t);
    let cubrir = suave(2.7, 3.8, t);
    let tension = suave(3.6, 7.0, t) * (1.0 - 0.6 * cierre);

    let segmentos = if t < 3.6 {
        6
    } else if t < 5.4 {
        8
    } else {
        12
    };
    let destello = [3.6_f32, 5.4]
        .iter()
        .filter(|&&c| t >= c)
        .map(|&c| (-(t - c) * 8.0).exp())
        .fold(0.0_f32, f32::max);

    // Al principio la ventana vaga libre; al alzar las manos se centra en el
    // personaje para que se vean los ojos; con el pánico vuelve a bambolearse.
    let desvio = (0.50 * (1.0 - alzar) + 0.08 * alzar + 0.16 * tension).clamp(0.0, 0.8);
    let giro = 0.12 * t + 0.10 * (t - 5.4).max(0.0).powi(2);

    Estado {
        t,
        abertura,
        alzar,
        cubrir,
        tension,
        segmentos,
        desvio,
        giro,
        ojos_cerrados: suave(8.0, 8.6, t),
        ojo_central: suave(3.8, 4.8, t) * (1.0 - suave(8.2, 8.9, t)),
        destello,
    }
}

// ---------------------------------------------------------------------------
// Composición del fotograma
// ---------------------------------------------------------------------------

impl AnimacionCaleidoscopio {
    /// Todas las formas del fotograma actual, ya en orden de pintado.
    fn geometria(&self) -> Vec<Forma> {
        let e = estado_en(self.t);
        let (h0, s0, _) = a_hsv(self.color);
        let matiz = if s0 < 0.2 { 0.76 } else { h0 };
        let radio_lente = RADIO_LENTE * ease_salida(e.abertura);
        let mut salida: Vec<Forma> = Vec::with_capacity(2400);

        if radio_lente < 3.0 {
            // Lente cerrado: pantalla negra.
            salida.push(rect_centrado(Vec2::ZERO, 2400.0, 2400.0, Color::BLACK));
            return salida;
        }

        // 1) Fondo del lente (disco oscuro que se tiñe con la tensión).
        salida.push(circulo(
            Vec2::ZERO,
            RADIO_LENTE + 6.0,
            hsv(matiz, 0.55, 0.09 + 0.07 * e.tension, 1.0),
            SEGMENTOS_CIRCULO,
        ));

        // 2) Escena -> recorte en cuña -> copias en espejo.
        let mut escena = Vec::with_capacity(512);
        self.fondo(&e, matiz, &mut escena);
        self.colocar_personaje(&e, &mut escena);

        let n = e.segmentos;
        let zeta = TAU / n as f32;
        // El bamboleo nunca saca al personaje de la cuña (que se estrecha con más copias).
        let desvio = e.desvio.min(0.25 * zeta);
        let centro_ventana = -PI / 2.0
            + desvio * (0.7 * (1.1 * e.t).sin() + 0.3 * (2.9 * e.t + 1.0).sin());
        let a = centro_ventana - zeta / 2.0;
        plegar(&escena, n, a, e.giro, &mut salida);

        // 3) Viñeta de profundidad en el borde interior del lente.
        for i in 0..6 {
            let f = i as f32 / 6.0;
            salida.extend(anillo(
                radio_lente - 30.0 + 5.0 * i as f32,
                radio_lente - 25.0 + 5.0 * i as f32,
                Color::new(0.0, 0.0, 0.02, 0.05 + 0.22 * f * f),
                SEGMENTOS_CIRCULO,
            ));
        }

        // 4) Ojo grande del centro (donde se juntan todos los pies).
        if e.ojo_central > 0.01 {
            self.ojo_central(&e, matiz, &mut salida);
        }

        // 5) Máscara negra fuera del lente + marco de bloques que giran.
        salida.extend(anillo(radio_lente, 900.0, Color::BLACK, SEGMENTOS_CIRCULO));
        salida.extend(anillo(
            radio_lente - 2.0,
            radio_lente + 3.0,
            hsv(matiz, 0.5, 0.18 + 0.22 * e.tension, 1.0),
            SEGMENTOS_CIRCULO,
        ));
        let bloques = 44;
        for i in 0..bloques {
            let ang = i as f32 / bloques as f32 * TAU - e.t * 0.25 * (1.0 + e.tension);
            let latido = 0.5 + 0.5 * (e.t * 3.0 + i as f32 * 0.7).sin();
            let lado = 4.0 + 4.0 * latido * (0.4 + e.tension);
            let c = Vec2::new(ang.cos(), ang.sin()) * (radio_lente + 7.0);
            let color = hsv(matiz + 0.55 * (i % 2) as f32 + 0.1 * latido, 0.7, 0.55 + 0.4 * latido, 0.9);
            salida.push(rect_rot(c, lado, lado, ang + e.t, color));
        }

        // 6) Fogonazo en los cambios de fase.
        if e.destello > 0.01 {
            salida.push(rect_centrado(
                Vec2::ZERO,
                2400.0,
                2400.0,
                Color::new(1.0, 1.0, 1.0, 0.55 * e.destello),
            ));
        }
        salida
    }

    /// Pétalos y figuras flotantes: la "materia" que el caleidoscopio multiplica.
    fn fondo(&self, e: &Estado, matiz: f32, salida: &mut Vec<Forma>) {
        let t = e.t;
        // El tiempo "fluido" se acelera con la tensión sin dar saltos.
        let tf = t + 0.08 * (t - 3.6).max(0.0).powi(2);

        // Ondas que se expanden desde el centro (círculos concéntricos).
        for k in 0..3 {
            let fase = (t * 0.22 + k as f32 / 3.0).fract();
            let radio = 40.0 + fase * 260.0;
            let color = hsv(matiz + 0.5 + 0.04 * k as f32, 0.65, 0.95, 0.30 * (1.0 - fase) * (0.5 + e.tension));
            salida.extend(anillo(radio, radio + 3.0 + 5.0 * e.tension, color, SEGMENTOS_CIRCULO));
        }

        // Pétalos largos y translúcidos que dan campos de color.
        for i in 0..10 {
            let fi = i as f32;
            let sentido = if i % 2 == 0 { 1.0 } else { -0.7 };
            let ang = fi * TAU / 10.0 + tf * 0.09 * sentido;
            let largo = 250.0 + 40.0 * (t * 0.8 + fi).sin();
            let ancho = 36.0 + 12.0 * (t * 1.3 + fi * 1.7).sin();
            let dir = Vec2::new(ang.cos(), ang.sin());
            let nor = Vec2::new(-dir.y, dir.x);
            let acento = ACENTOS[i % 3];
            salida.push(Forma {
                puntos: vec![
                    dir * 24.0,
                    dir * (largo * 0.38) + nor * ancho,
                    dir * largo,
                    dir * (largo * 0.38) - nor * ancho,
                ],
                color: hsv(matiz + acento + 0.03 * (t * 0.4 + fi).sin(), 0.80, 0.80 + 0.2 * e.tension, 0.30),
            });
            // Nervio claro en el centro del pétalo.
            salida.push(Forma {
                puntos: vec![
                    dir * 30.0,
                    dir * (largo * 0.38) + nor * (ancho * 0.18),
                    dir * (largo * 0.86),
                    dir * (largo * 0.38) - nor * (ancho * 0.18),
                ],
                color: hsv(matiz + acento + 0.5, 0.45, 1.0, 0.28),
            });
        }

        // Anillos de cuentas que giran cada uno a su ritmo.
        for (j, (radio, cuentas)) in [(96.0_f32, 10), (150.0, 14), (206.0, 18), (262.0, 22)].into_iter().enumerate() {
            let sentido = if j % 2 == 0 { 1.0 } else { -1.0 };
            for c in 0..cuentas {
                let ang = c as f32 / cuentas as f32 * TAU + sentido * tf * (0.35 - 0.05 * j as f32);
                let latido = 0.5 + 0.5 * (t * 3.0 + c as f32 * 0.9 + j as f32).sin();
                let lado = 5.0 + 4.0 * latido;
                let p = Vec2::new(ang.cos(), ang.sin()) * (radio + 5.0 * (t * 1.1 + c as f32).sin());
                let color = hsv(matiz + ACENTOS[(c + j) % 5], 0.7, 1.0, 0.55 + 0.4 * latido);
                salida.push(rect_rot(p, lado, lado, ang + PI / 4.0, color));
            }
        }

        // Figuras que orbitan.
        for f in &self.flotantes {
            let ang = f.angulo + f.omega * tf;
            let radio = f.radio + f.amp_radio * (f.fase + t * 1.3).sin();
            let c = Vec2::new(ang.cos(), ang.sin()) * radio;
            let giro = f.fase + tf * f.omega * 2.0;
            let tono_h = matiz + ACENTOS[(f.matiz * 4.99) as usize] + 0.03 * (t * 0.6 + f.fase).sin();
            let color = hsv(tono_h, f.saturacion, f.valor, f.alfa);
            let tam = f.tam * (1.0 + 0.18 * (t * 2.2 + f.fase).sin());
            match f.tipo {
                0 => salida.push(rect_rot(c, tam, tam, giro, color)),
                1 => salida.push(rect_rot(c, tam, tam, giro + PI / 4.0, color)),
                2 => {
                    // Ojito suelto orientado como la figura.
                    let mira = Vec2::new((t * 1.4 + f.fase).sin(), (t * 1.1 + f.fase * 2.0).cos());
                    let desv = rotar(mira * (tam * 0.12), giro);
                    salida.push(rect_rot(c, tam * 1.9, tam * 1.2, giro, tono(color, 0.15)));
                    salida.push(rect_rot(c, tam * 1.7, tam * 1.0, giro, Color::new(0.96, 0.96, 0.92, 0.95)));
                    salida.push(rect_rot(c + desv, tam * 0.75, tam * 0.75, giro, color));
                    salida.push(rect_rot(c + desv, tam * 0.34, tam * 0.34, giro, Color::new(0.03, 0.0, 0.05, 1.0)));
                }
                3 => {
                    let g = tam * 0.28;
                    for (dx, dy, w, h) in [
                        (0.0, -tam / 2.0, tam, g),
                        (0.0, tam / 2.0, tam, g),
                        (-tam / 2.0, 0.0, g, tam),
                        (tam / 2.0, 0.0, g, tam),
                    ] {
                        salida.push(rect_rot(c + rotar(Vec2::new(dx, dy), giro), w, h, giro, color));
                    }
                }
                _ => {
                    salida.push(rect_rot(c, tam * 1.4, tam * 0.4, giro, color));
                    salida.push(rect_rot(c, tam * 0.4, tam * 1.4, giro, color));
                }
            }
        }
    }

    /// Convierte el personaje (coordenadas locales de `player.rs`) a escena.
    fn colocar_personaje(&self, e: &Estado, escena: &mut Vec<Forma>) {
        // Temblor: ruido a 30 Hz, más fuerte con la tensión.
        let cuadro = (e.t * 30.0) as i32;
        let sacudida = Vec2::new(
            ruido(cuadro, self.semilla) * 1.6 * e.tension,
            ruido(cuadro + 977, self.semilla) * 1.2 * e.tension,
        );
        let local = self.construir_personaje(e);
        let origen = Vec2::new(0.0, -RADIO_PERSONAJE);
        for mut f in local {
            for p in &mut f.puntos {
                *p = origen + (*p + sacudida) * ESCALA;
            }
            escena.push(f);
        }
    }

    /// Ojo enorme del centro, con iris que sigue una órbita lenta.
    fn ojo_central(&self, e: &Estado, matiz: f32, salida: &mut Vec<Forma>) {
        let abierto = e.ojo_central;
        let parpadeo = 1.0 - 0.95 * onda_parpadeo(e.t, 0.0, 3.1, 0.30).max(e.ojos_cerrados);
        let ancho = 84.0 * ease_salida(abierto);
        let alto = 34.0 * ease_salida(abierto) * parpadeo;
        if alto < 0.8 {
            return;
        }
        let n = 28;
        let mut almendra: Vec<Vec2> = Vec::with_capacity(n * 2);
        for i in 0..=n {
            let x = -ancho + 2.0 * ancho * i as f32 / n as f32;
            let u = x / ancho;
            almendra.push(Vec2::new(x, -alto * (1.0 - u * u)));
        }
        for i in (1..n).rev() {
            let x = -ancho + 2.0 * ancho * i as f32 / n as f32;
            let u = x / ancho;
            almendra.push(Vec2::new(x, alto * (1.0 - u * u)));
        }
        // Reborde oscuro + blanco del ojo.
        let borde: Vec<Vec2> = almendra.iter().map(|p| *p * 1.12 + Vec2::new(0.0, 0.0)).collect();
        salida.push(Forma { puntos: borde, color: Color::new(0.03, 0.0, 0.05, 1.0) });
        salida.push(Forma { puntos: almendra.clone(), color: Color::new(0.96, 0.95, 0.90, 1.0) });

        // Iris y pupila, recortados por la almendra.
        let mira = Vec2::new((e.t * 0.9).sin() * ancho * 0.30, (e.t * 1.3).cos() * alto * 0.15);
        let r_iris = (alto * 0.95).min(ancho * 0.36);
        let dilatacion = 0.40 + 0.20 * e.tension;
        for (radio, color) in [
            (r_iris, hsv(matiz + 0.12, 0.85, 0.85, 1.0)),
            (r_iris * 0.78, hsv(matiz + 0.08, 0.9, 0.55, 1.0)),
            (r_iris * dilatacion, Color::new(0.02, 0.0, 0.04, 1.0)),
        ] {
            let disco = circulo(mira, radio, color, 20);
            let recorte = recortar_convexo(&disco.puntos, &almendra);
            if recorte.len() >= 3 {
                salida.push(Forma { puntos: recorte, color });
            }
        }
        let brillo = circulo(mira + Vec2::new(-r_iris * 0.32, -r_iris * 0.32), r_iris * 0.16, Color::WHITE, 10);
        let recorte = recortar_convexo(&brillo.puntos, &almendra);
        if recorte.len() >= 3 {
            salida.push(Forma { puntos: recorte, color: Color::WHITE });
        }
    }
}

// ---------------------------------------------------------------------------
// El personaje (misma anatomía que `Jugador::construir_cuerpo`)
// ---------------------------------------------------------------------------

impl AnimacionCaleidoscopio {
    /// Coordenadas locales: origen en el centro del cuerpo de pie, y
    /// hacia arriba es `y` negativa. Todo alineado a la rejilla de 4 px.
    fn construir_personaje(&self, e: &Estado) -> Vec<Forma> {
        let mut o: Vec<Forma> = Vec::with_capacity(160);
        let t = e.t;
        let base = self.color;
        let claro = tono(base, 1.45);
        let brillo = tono(base, 1.75);
        let oscuro = tono(base, 0.62);
        let muy_oscuro = tono(base, 0.35);
        let contorno = tono(base, 0.16);
        let blanco = Color::from_rgb(245, 245, 245);

        // --- Ritmo: sigue "andando" aunque suba las manos, cada vez más asustado.
        let actividad = mezcla(1.0, 0.35, e.alzar);
        let paso = (t * (9.0 + 6.0 * e.tension)).sin();
        let bob = (paso.abs() * 3.0 * actividad).round();
        let agachado = 0.35 * e.cubrir;
        let alto_pierna = dim(24.0 - 12.0 * agachado);
        let alto_torso = dim(26.0 - 8.0 * agachado);
        let lado_cabeza = dim(26.0 - 4.0 * agachado);
        let base_y = 35.0 - bob;

        // --- Piernas
        let pierna_y = base_y - alto_pierna;
        let desfase = (paso * actividad * 2.0).round();
        for (lado, elevar) in [
            (-1.0_f32, paso.max(0.0) * actividad * 8.0),
            (1.0, (-paso).max(0.0) * actividad * 8.0),
        ] {
            let alto = dim((alto_pierna - elevar).max(4.0));
            let x = if lado < 0.0 { -12.0 - desfase } else { 3.0 + desfase };
            bloque(&mut o, x, pierna_y, 9.0, alto, oscuro, contorno);
            bloque(&mut o, x - 1.0, pierna_y + alto - 4.0, 13.0, 4.0, muy_oscuro, contorno);
        }

        // --- Torso
        let torso_y = pierna_y - alto_torso;
        bloque(&mut o, -14.0, torso_y, 28.0, alto_torso, base, contorno);
        bloque_simple(&mut o, 10.0, torso_y, 4.0, alto_torso, oscuro);
        bloque_simple(&mut o, -14.0, torso_y + alto_torso - 4.0, 28.0, 4.0, muy_oscuro);
        bloque_simple(&mut o, 0.0, torso_y + alto_torso - 4.0, 4.0, 4.0, claro);

        // --- Cabeza, pelo y cara
        let cabeza_y = torso_y - lado_cabeza;
        let centro_cabeza_y = cabeza_y + lado_cabeza / 2.0;
        bloque(&mut o, -lado_cabeza / 2.0, cabeza_y, lado_cabeza, lado_cabeza, claro, contorno);
        bloque_simple(&mut o, -lado_cabeza / 2.0 + 4.0, cabeza_y + 4.0, 8.0, 4.0, brillo);

        // Pelo: se eriza con el miedo.
        let erizado = (e.tension * 3.0).floor();
        for (indice, (desp, alto)) in [(-8.0_f32, 4.0_f32), (0.0, 8.0), (8.0, 4.0)].iter().enumerate() {
            let extra = erizado * 4.0 * if indice == 1 { 1.0 } else { 0.5 };
            let niveles = ((alto + extra) / 4.0).floor().max(1.0) as i32;
            for nivel in 0..niveles {
                let ladeo = ((t * 14.0 + indice as f32).sin() * e.tension * nivel as f32 * 0.8).round();
                bloque_simple(&mut o, desp - 2.0 + ladeo, cabeza_y - (nivel as f32 + 1.0) * 4.0, 4.0, 4.0, contorno);
            }
        }

        // Cara (se verá solo mientras las manos no la tapen).
        let sac = {
            let q = (t * 10.0) as i32;
            Vec2::new(
                (ruido(q, self.semilla ^ 11) * (0.4 + e.tension) * 2.0).round(),
                (ruido(q + 31, self.semilla ^ 11) * (0.4 + e.tension) * 2.0).round(),
            )
        };
        let tam_ojo = if e.alzar > 0.2 { 12.0 } else { 8.0 };
        let ojo_y = cabeza_y + lado_cabeza * 0.40;
        let blink = onda_parpadeo(t, 0.0, 2.6, 0.2) * (1.0 - e.alzar);
        for lado in [-1.0_f32, 1.0] {
            let x = lado * lado_cabeza * 0.34;
            let ex = x - tam_ojo / 2.0;
            if blink > 0.5 {
                bloque_simple(&mut o, ex, ojo_y + 4.0, tam_ojo, 4.0, contorno);
                continue;
            }
            bloque_simple(&mut o, ex, ojo_y, tam_ojo, tam_ojo, blanco);
            let px = (tam_ojo - 4.0) / 2.0 + sac.x;
            let py = (tam_ojo - 4.0) / 2.0 + sac.y;
            bloque_simple(&mut o, ex + px, ojo_y + py, 4.0, 4.0, contorno);
        }
        let boca_y = cabeza_y + lado_cabeza * 0.81;
        if e.alzar > 0.25 {
            let abierta = 8.0 + 4.0 * e.tension * (0.5 + 0.5 * (t * 17.0).sin().abs());
            bloque_simple(&mut o, -abierta / 2.0, boca_y - 2.0, abierta, abierta * 0.75, contorno);
        } else {
            bloque_simple(&mut o, -6.0, boca_y, 12.0, 4.0, contorno);
            bloque_simple(&mut o, -6.0, boca_y - 4.0, 4.0, 4.0, contorno);
            bloque_simple(&mut o, 2.0, boca_y - 4.0, 4.0, 4.0, contorno);
        }

        // --- Brazos y manos
        let mut manos = [Vec2::ZERO; 2];
        for (indice, lado) in [-1.0_f32, 1.0].into_iter().enumerate() {
            let hombro = Vec2::new(lado * 18.0, torso_y + 6.0);
            let reposo = Vec2::new(lado * 22.0, torso_y + 22.0);
            let abierto = Vec2::new(lado * 36.0, centro_cabeza_y - 10.0);
            let cubierto = Vec2::new(lado * 9.0, centro_cabeza_y + 3.0);

            let mut mano = lerp2(lerp2(reposo, abierto, e.alzar), cubierto, e.cubrir);
            // Manos nerviosas mientras suben; temblorosas cuando tapan.
            let fase = indice as f32 * 1.9;
            let nervios = 1.0 - 0.8 * e.cubrir;
            mano += Vec2::new(
                (t * 5.0 + fase).sin() * 3.0 * e.alzar * nervios,
                (t * 4.3 + fase).cos() * 2.0 * e.alzar * nervios,
            );
            mano += Vec2::new((t * 40.0 + fase).sin(), (t * 33.0 + fase).cos()) * 0.9 * e.tension * e.cubrir;
            manos[indice] = mano;

            // Codo hacia fuera: con las manos en la cara los codos quedan abiertos.
            let flexion = 2.0 + 10.0 * e.alzar.max(e.cubrir);
            let d = mano - hombro;
            let mut nor = Vec2::new(-d.y, d.x);
            nor /= (nor.x * nor.x + nor.y * nor.y).sqrt().max(0.001);
            if nor.x * lado < 0.0 {
                nor = -nor;
            }
            let codo = (hombro + mano) / 2.0 + nor * flexion;
            dibujar_brazo(&mut o, &[hombro, codo, mano], claro, oscuro, contorno);
        }
        // Las manos van después: tapan la cara y los brazos.
        for (indice, lado) in [-1.0_f32, 1.0].into_iter().enumerate() {
            self.mano_con_ojo(&mut o, manos[indice], lado, indice as f32, e, [claro, oscuro, contorno, blanco]);
        }
        o
    }

    /// Una mano con su ojo en la palma: dedos, pulgar, órbita, iris,
    /// pupila, venitas rojas y párpado.
    fn mano_con_ojo(&self, o: &mut Vec<Forma>, c: Vec2, lado: f32, idx: f32, e: &Estado, colores: [Color; 4]) {
        let [claro, oscuro, contorno, blanco] = colores;
        let t = e.t;
        let (ancho, alto) = (18.0, 22.0);
        let (x0, y0) = (c.x - ancho / 2.0, c.y - alto / 2.0);

        // Dedos (se abren en abanico al alzarlas y se cierran sobre la frente).
        let abanico = 1.0 - 0.6 * e.cubrir;
        for j in 0..4 {
            let fj = j as f32;
            let largo = 8.0 + if j == 1 || j == 2 { 4.0 } else { 0.0 } + (t * 6.0 + fj + idx).sin().round() * e.tension;
            let dx = x0 + fj * 5.0 - 1.0 + (fj - 1.5) * 1.5 * abanico;
            bloque(o, dx, y0 - largo, 4.0, largo + 2.0, claro, contorno);
        }
        // Mano y pulgar.
        bloque(o, lado_pulgar_x(x0, lado, ancho), c.y - 2.0, 4.0, 10.0, claro, contorno);
        bloque(o, x0, y0, ancho, alto, claro, contorno);
        bloque_simple(o, x0 + ancho - 4.0, y0, 4.0, alto, oscuro);
        bloque_simple(o, x0, y0 + alto - 4.0, ancho, 4.0, oscuro);

        // Ojo de la palma.
        let socket = 14.0;
        let (ex, ey) = (c.x - socket / 2.0, c.y - socket / 2.0 - 1.0);
        bloque(o, ex, ey, socket, socket, blanco, contorno);

        // Mirada: busca por la habitación; al taparse la cara te mira a ti.
        let busca = Vec2::new(
            (t * 1.7 + idx * 2.3).sin() * (t * 0.9 + idx).cos(),
            (t * 1.3 + idx * 1.1).sin() * 0.6,
        ) * 2.5;
        let q = (t * 9.0) as i32;
        let sacada = Vec2::new(
            ruido(q + idx as i32 * 13, self.semilla ^ 77),
            ruido(q + idx as i32 * 29 + 5, self.semilla ^ 77),
        ) * (0.5 + 1.2 * e.tension);
        let mirada = lerp2(busca, sacada, e.cubrir);
        let mirada = Vec2::new(mirada.x.round(), mirada.y.round());

        let (cx, cy) = (c.x, c.y - 1.0);
        let iris = 8.0;
        let dilatada = 4.0 + 2.0 * e.tension * e.cubrir;
        bloque_libre(o, cx - iris / 2.0 + mirada.x, cy - iris / 2.0 + mirada.y, iris, iris, Color::from_rgb(214, 150, 40));
        bloque_libre(
            o,
            cx - dilatada / 2.0 + mirada.x,
            cy - dilatada / 2.0 + mirada.y,
            dilatada,
            dilatada,
            Color::from_rgb(20, 8, 24),
        );
        bloque_libre(o, cx - iris / 2.0 + mirada.x + 1.0, cy - iris / 2.0 + mirada.y + 1.0, 2.0, 2.0, Color::WHITE);

        // Venitas rojas desde los bordes del ojo: aparecen con la histeria.
        if e.tension > 0.15 {
            let rojo = Color::from_rgb(200, 36, 40);
            let n = 1 + (e.tension * 2.0) as i32;
            for k in 0..n {
                let vk = k as f32;
                let y = ey + 2.0 + vk * 4.0 + (idx * 2.0);
                bloque_libre(o, ex, y, 4.0 + 2.0 * vk, 2.0, rojo);
                bloque_libre(o, ex + socket - 4.0 - 2.0 * vk, y + 4.0, 4.0 + 2.0 * vk, 2.0, rojo);
            }
        }

        // Párpado: parpadeo independiente en cada mano + cierre final.
        let cierre = onda_parpadeo(t, idx * 0.83, 2.3, 0.22).max(e.ojos_cerrados);
        if cierre > 0.05 {
            let tapa = (socket * cierre).round();
            bloque_libre(o, ex - 1.0, ey - 1.0, socket + 2.0, tapa + 1.0, oscuro);
            if cierre > 0.9 {
                bloque_libre(o, ex - 1.0, ey + socket / 2.0 - 2.0, socket + 2.0, 4.0, contorno);
            } else {
                bloque_libre(o, ex - 1.0, ey + tapa - 1.0, socket + 2.0, 2.0, contorno);
            }
        }
    }
}

fn lado_pulgar_x(x0: f32, lado: f32, ancho: f32) -> f32 {
    if lado < 0.0 {
        x0 - 6.0
    } else {
        x0 + ancho + 2.0
    }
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
// Caleidoscopio: recorte en cuña + espejos
// ---------------------------------------------------------------------------

/// Recorta cada forma contra la cuña `[a, a + TAU/n]` y la repite `n` veces.
/// Las copias pares giran; las impares se reflejan, para que las costuras
/// encajen como en un caleidoscopio real. `giro` rota todo el conjunto.
fn plegar(escena: &[Forma], n: usize, a: f32, giro: f32, salida: &mut Vec<Forma>) {
    let zeta = TAU / n as f32;
    let d0 = Vec2::new(a.cos(), a.sin());
    let d1 = Vec2::new((a + zeta).cos(), (a + zeta).sin());

    // Transformaciones precalculadas por cuña: (es_reflejo, cos, sen).
    let mut mapas: Vec<(bool, f32, f32)> = Vec::with_capacity(n);
    for k in 0..n {
        if k % 2 == 0 {
            let d = k as f32 * zeta + giro - a;
            mapas.push((false, d.cos(), d.sin()));
        } else {
            let c = (k as f32 + 1.0) * zeta + giro + a;
            mapas.push((true, c.cos(), c.sin()));
        }
    }

    for forma in escena {
        let dentro = recortar(&forma.puntos, |p| cruz(d0, p));
        if dentro.len() < 3 {
            continue;
        }
        let dentro = recortar(&dentro, |p| -cruz(d1, p));
        if dentro.len() < 3 {
            continue;
        }
        for &(reflejo, co, si) in &mapas {
            let puntos: Vec<Vec2> = dentro
                .iter()
                .map(|p| {
                    if reflejo {
                        Vec2::new(co * p.x + si * p.y, si * p.x - co * p.y)
                    } else {
                        Vec2::new(co * p.x - si * p.y, si * p.x + co * p.y)
                    }
                })
                .collect();
            salida.push(Forma { puntos, color: forma.color });
        }
    }
}

/// Sutherland-Hodgman contra un semiplano: se conserva donde `dentro >= 0`.
fn recortar(poligono: &[Vec2], dentro: impl Fn(Vec2) -> f32) -> Vec<Vec2> {
    let n = poligono.len();
    let mut salida = Vec::with_capacity(n + 2);
    for i in 0..n {
        let a = poligono[i];
        let b = poligono[(i + 1) % n];
        let (da, db) = (dentro(a), dentro(b));
        if da >= 0.0 {
            salida.push(a);
        }
        if (da >= 0.0) != (db >= 0.0) {
            let s = da / (da - db);
            salida.push(a + (b - a) * s);
        }
    }
    salida
}

/// Recorta `sujeto` contra otro polígono convexo.
fn recortar_convexo(sujeto: &[Vec2], recorte: &[Vec2]) -> Vec<Vec2> {
    let signo = if area(recorte) >= 0.0 { 1.0 } else { -1.0 };
    let mut actual = sujeto.to_vec();
    for i in 0..recorte.len() {
        let a = recorte[i];
        let b = recorte[(i + 1) % recorte.len()];
        let borde = b - a;
        actual = recortar(&actual, |p| signo * cruz(borde, p - a));
        if actual.len() < 3 {
            return Vec::new();
        }
    }
    actual
}

// ---------------------------------------------------------------------------
// Volcado a malla de ggez
// ---------------------------------------------------------------------------

/// Triangula cada polígono convexo en abanico, siempre con el mismo sentido
/// de giro (los reflejos del caleidoscopio lo invierten), y lo añade a la malla.
fn volcar(formas: &[Forma], centro: Vec2, malla: &mut MeshBuilder) -> GameResult {
    let mut triangulos: Vec<[f32; 2]> = Vec::with_capacity(24);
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
            let (p0, p1, p2) = if a > 0.0 {
                (pts[0], pts[i], pts[i + 1])
            } else {
                (pts[0], pts[i + 1], pts[i])
            };
            triangulos.push([p0.x, p0.y]);
            triangulos.push([p1.x, p1.y]);
            triangulos.push([p2.x, p2.y]);
        }
        malla.triangles(&triangulos, f.color)?;
    }
    Ok(())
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

fn lerp2(a: Vec2, b: Vec2, t: f32) -> Vec2 {
    a + (b - a) * t
}

fn rect_rot(c: Vec2, ancho: f32, alto: f32, ang: f32, color: Color) -> Forma {
    let (hw, hh) = (ancho / 2.0, alto / 2.0);
    let puntos = [(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)]
        .iter()
        .map(|&(x, y)| c + rotar(Vec2::new(x, y), ang))
        .collect();
    Forma { puntos, color }
}

fn rect_centrado(c: Vec2, ancho: f32, alto: f32, color: Color) -> Forma {
    rect_rot(c, ancho, alto, 0.0, color)
}

fn rect_esquina(x: f32, y: f32, ancho: f32, alto: f32, color: Color) -> Forma {
    Forma {
        puntos: vec![
            Vec2::new(x, y),
            Vec2::new(x + ancho, y),
            Vec2::new(x + ancho, y + alto),
            Vec2::new(x, y + alto),
        ],
        color,
    }
}

fn circulo(c: Vec2, radio: f32, color: Color, segmentos: usize) -> Forma {
    let puntos = (0..segmentos)
        .map(|i| {
            let a = i as f32 / segmentos as f32 * TAU;
            c + Vec2::new(a.cos(), a.sin()) * radio
        })
        .collect();
    Forma { puntos, color }
}

/// Corona circular entre dos radios, hecha de cuadriláteros.
fn anillo(r0: f32, r1: f32, color: Color, segmentos: usize) -> Vec<Forma> {
    (0..segmentos)
        .map(|i| {
            let a = i as f32 / segmentos as f32 * TAU;
            let b = (i + 1) as f32 / segmentos as f32 * TAU;
            let (da, db) = (Vec2::new(a.cos(), a.sin()), Vec2::new(b.cos(), b.sin()));
            Forma { puntos: vec![da * r0, da * r1, db * r1, db * r0], color }
        })
        .collect()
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

/// Sin ajustar a la rejilla: para los detalles finos del ojo (rejilla de 2 px).
fn bloque_libre(o: &mut Vec<Forma>, x: f32, y: f32, ancho: f32, alto: f32, color: Color) {
    let f = |v: f32| (v / 2.0).round() * 2.0;
    o.push(rect_esquina(f(x), f(y), f(ancho).max(2.0), f(alto).max(2.0), color));
}

// ---------------------------------------------------------------------------
// Color y utilidades numéricas
// ---------------------------------------------------------------------------

fn tono(c: Color, factor: f32) -> Color {
    Color::new(
        (c.r * factor).clamp(0.0, 1.0),
        (c.g * factor).clamp(0.0, 1.0),
        (c.b * factor).clamp(0.0, 1.0),
        c.a,
    )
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

fn a_hsv(c: Color) -> (f32, f32, f32) {
    let max = c.r.max(c.g).max(c.b);
    let min = c.r.min(c.g).min(c.b);
    let d = max - min;
    let h = if d < 1e-6 {
        0.0
    } else if max == c.r {
        ((c.g - c.b) / d).rem_euclid(6.0)
    } else if max == c.g {
        (c.b - c.r) / d + 2.0
    } else {
        (c.r - c.g) / d + 4.0
    } / 6.0;
    (h, if max <= 0.0 { 0.0 } else { d / max }, max)
}

fn mezcla(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn rampa(e0: f32, e1: f32, x: f32) -> f32 {
    ((x - e0) / (e1 - e0)).clamp(0.0, 1.0)
}

/// Smoothstep entre `e0` y `e1`.
fn suave(e0: f32, e1: f32, x: f32) -> f32 {
    let t = rampa(e0, e1, x);
    t * t * (3.0 - 2.0 * t)
}

/// Frena al final (el lente se abre rápido y se asienta despacio).
fn ease_salida(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

/// Pulso de parpadeo 0 -> 1 -> 0 de `duracion` s, cada `ciclo` s.
fn onda_parpadeo(t: f32, fase: f32, ciclo: f32, duracion: f32) -> f32 {
    let x = (t + fase).rem_euclid(ciclo) / duracion;
    if x < 1.0 {
        (x * PI).sin()
    } else {
        0.0
    }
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

    #[test]
    fn el_recorte_deja_los_puntos_dentro_de_la_cuna() {
        let cuadrado = rect_centrado(Vec2::new(0.0, -100.0), 300.0, 300.0, Color::WHITE);
        let zeta = TAU / 8.0;
        let a = -PI / 2.0 - zeta / 2.0;
        let (d0, d1) = (Vec2::new(a.cos(), a.sin()), Vec2::new((a + zeta).cos(), (a + zeta).sin()));
        let r = recortar(&cuadrado.puntos, |p| cruz(d0, p));
        let r = recortar(&r, |p| -cruz(d1, p));
        assert!(r.len() >= 3);
        for p in r {
            assert!(cruz(d0, p) >= -1e-3 && cruz(d1, p) <= 1e-3, "{p:?} fuera de la cuña");
        }
    }

    #[test]
    fn plegar_genera_n_copias() {
        let f = rect_centrado(Vec2::new(0.0, -150.0), 20.0, 20.0, Color::WHITE);
        let mut salida = Vec::new();
        plegar(&[f], 8, -PI / 2.0 - PI / 8.0, 0.0, &mut salida);
        assert_eq!(salida.len(), 8);
    }

    #[test]
    fn todas_las_fases_generan_geometria_finita() {
        let mut anim = AnimacionCaleidoscopio::nueva(42, Color::from_rgb(120, 80, 200));
        let mut t = 0.0;
        while t <= DURACION_S {
            anim.t = t;
            let formas = anim.geometria();
            assert!(!formas.is_empty(), "t = {t}");
            for f in &formas {
                assert!(f.puntos.iter().all(|p| p.x.is_finite() && p.y.is_finite()), "t = {t}");
            }
            t += 0.25;
        }
    }

    #[test]
    fn termina_y_con_bucle_no_termina() {
        let mut anim = AnimacionCaleidoscopio::nueva(1, Color::WHITE);
        for _ in 0..((DURACION_S * 60.0) as usize + 2) {
            anim.actualizar(1.0 / 60.0);
        }
        assert!(anim.terminada());
        let mut bucle = AnimacionCaleidoscopio::nueva(1, Color::WHITE).con_bucle(true);
        for _ in 0..((DURACION_S * 120.0) as usize) {
            bucle.actualizar(1.0 / 60.0);
        }
        assert!(!bucle.terminada());
        assert!(bucle.tiempo() < DURACION_S);
    }

    #[test]
    fn color_a_hsv_y_vuelta() {
        let c = Color::from_rgb(200, 60, 90);
        let (h, s, v) = a_hsv(c);
        let r = hsv(h, s, v, 1.0);
        assert!((r.r - c.r).abs() < 1e-3 && (r.g - c.g).abs() < 1e-3 && (r.b - c.b).abs() < 1e-3);
    }
}

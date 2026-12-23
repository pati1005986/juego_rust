//! Intro del modo infinito: negro, una esnifada fuerte y, de golpe, el
//! personaje corriendo como loco por un pasillo hacia la cámara.

use crate::assets::Recursos;
use crate::game::{ALTO, ANCHO};
use crate::player::Jugador;
use ggez::audio::{SoundData, SoundSource, Source};
use ggez::glam::Vec2;
use ggez::graphics::{self, Canvas, Color, DrawMode, DrawParam, Mesh, MeshBuilder, TextLayout};
use ggez::{Context, GameResult};
use rand::rngs::StdRng;
use rand::SeedableRng;
use std::cell::Cell;

pub const DURACION_S: f32 = 5.0;

/// Momento en que se corta el negro y aparece el pasillo.
const CORTE_S: f32 = 1.55;
/// Momento en que el personaje se lanza contra la cámara.
const EMBESTIDA_S: f32 = 4.35;
/// Color del personaje en la intro.
const COLOR_PERSONAJE: (u8, u8, u8) = (170, 70, 235);

const MUESTREO: u32 = 44_100;

thread_local! {
    /// Último instante dibujado: si el tiempo retrocede, es una intro nueva.
    static ULTIMO_T: Cell<f32> = const { Cell::new(f32::MAX) };
}

#[derive(Debug, Clone, Copy, Default)]
pub struct IntroInfinito {
    tiempo: f32,
}

impl IntroInfinito {
    pub fn actualizar(&mut self, dt: f32) {
        self.tiempo = (self.tiempo + dt.max(0.0)).min(DURACION_S);
    }

    pub fn terminada(&self) -> bool {
        self.tiempo >= DURACION_S
    }

    pub fn dibujar(
        &self,
        ctx: &mut Context,
        lienzo: &mut Canvas,
        recursos: &Recursos,
    ) -> GameResult {
        let t = self.tiempo;
        let anterior = ULTIMO_T.with(|u| u.replace(t));
        if t < anterior && t < 0.5 {
            reproducir_esnifada(ctx);
        }

        let (ancho, alto) = (ANCHO as f32, ALTO as f32);
        let pantalla = graphics::Rect::new(0.0, 0.0, ancho, alto);

        // 1) Negro absoluto: solo se oye la esnifada.
        let mut fondo = MeshBuilder::new();
        fondo.rectangle(DrawMode::fill(), pantalla, Color::BLACK)?;
        if t < CORTE_S {
            lienzo.draw(&Mesh::from_data(ctx, fondo.build()), DrawParam::new());
            return Ok(());
        }

        // 2) Pasillo y carrera. `c` es el tiempo desde el corte.
        let c = t - CORTE_S;
        let embestida = ((t - EMBESTIDA_S) / (DURACION_S - EMBESTIDA_S)).clamp(0.0, 1.0);
        let golpe = (1.0 - c / 0.45).clamp(0.0, 1.0);
        let fuerza = 5.0 + golpe * 18.0 + embestida * 22.0;
        let temblor = Vec2::new((c * 71.0).sin() * fuerza, (c * 93.0).cos() * fuerza * 0.7);
        let centro = Vec2::new(ancho * 0.5, alto * 0.44) + temblor;

        dibujar_pasillo(&mut fondo, centro, c)?;
        dibujar_lineas_velocidad(&mut fondo, centro, c)?;
        lienzo.draw(&Mesh::from_data(ctx, fondo.build()), DrawParam::new());

        // El personaje viene desde el fondo, zigzagueando de pared a pared.
        let avance = (c / (EMBESTIDA_S - CORTE_S)).clamp(0.0, 1.0);
        let cercania = 0.11 + 0.28 * avance * avance;
        let escala = alto / 600.0 * (cercania * 9.5 + embestida.powi(3) * 22.0);
        let zigzag = (c * 5.3).sin() * ancho * 0.24 * (1.0 - embestida);
        let brinco = (c * 8.5).sin().abs() * 70.0 * cercania;
        let pies = Vec2::new(
            centro.x + zigzag,
            centro.y + alto * 0.5 * (cercania * 2.1) - brinco + embestida.powi(2) * alto * 1.1,
        );
        let giro = (c * 5.3).cos() * 0.28 * (1.0 - embestida) + (c * 31.0).sin() * 0.05;

        let (r, g, b) = COLOR_PERSONAJE;
        let mut rng = StdRng::seed_from_u64(1);
        let mut jugador = Jugador::nuevo(&mut rng, 0, 0, Color::from_rgb(r, g, b), false);
        // Estelas: copias atrasadas y transparentes.
        for i in (1..=3).rev() {
            let atraso = i as f32 * 0.07;
            let x = centro.x + ((c - atraso) * 5.3).sin() * ancho * 0.24 * (1.0 - embestida);
            jugador.dibujar_cinematica(
                ctx,
                lienzo,
                Vec2::new(x, pies.y - i as f32 * 6.0),
                escala * (1.0 - i as f32 * 0.06),
                giro,
                c - atraso,
                0.28 - i as f32 * 0.07,
            )?;
        }
        jugador.dibujar_cinematica(ctx, lienzo, pies, escala, giro, c, 1.0)?;

        // 3) Título que cae de golpe, con doble impresión desalineada.
        let entrada = ((c - 0.55) / 0.18).clamp(0.0, 1.0);
        if entrada > 0.0 && embestida < 0.35 {
            let tam = 96.0 * (1.0 + (1.0 - entrada) * 2.0);
            let mut titulo = recursos.texto("INFINITO", tam);
            titulo.set_layout(TextLayout::center());
            let base = Vec2::new(ancho / 2.0, alto * 0.14) - temblor * 0.5;
            let desfase = 5.0 + (c * 40.0).sin() * 3.0;
            for (dx, color) in [
                (-desfase, Color::new(1.0, 0.1, 0.55, 0.85)),
                (desfase, Color::new(0.1, 0.95, 1.0, 0.85)),
                (0.0, Color::new(1.0, 0.92, 0.2, 1.0)),
            ] {
                lienzo.draw(
                    &titulo,
                    DrawParam::new()
                        .dest(base + Vec2::new(dx, 0.0))
                        .rotation((c * 11.0).sin() * 0.04)
                        .color(Color::new(color.r, color.g, color.b, color.a * entrada)),
                );
            }
        }

        // 4) Grano, líneas de barrido, destello del corte y fundido final.
        let mut capa = MeshBuilder::new();
        dibujar_grunge(&mut capa, t)?;
        let destello = (1.0 - c / 0.22).clamp(0.0, 1.0);
        if destello > 0.0 {
            capa.rectangle(DrawMode::fill(), pantalla, Color::new(1.0, 1.0, 1.0, destello))?;
        }
        let fundido = ((embestida - 0.65) / 0.3).clamp(0.0, 1.0);
        if fundido > 0.0 {
            capa.rectangle(DrawMode::fill(), pantalla, Color::new(0.0, 0.0, 0.0, fundido))?;
        }
        lienzo.draw(&Mesh::from_data(ctx, capa.build()), DrawParam::new());
        Ok(())
    }
}

fn cuadrilatero(malla: &mut MeshBuilder, puntos: [Vec2; 4], color: Color) -> GameResult {
    malla.polygon(DrawMode::fill(), &puntos, color)?;
    Ok(())
}

/// Pasillo en perspectiva que corre hacia la cámara, tramo a tramo.
fn dibujar_pasillo(malla: &mut MeshBuilder, centro: Vec2, c: f32) -> GameResult {
    const TRAMOS: i32 = 16;
    let medio = Vec2::new(ANCHO as f32 * 0.62, ALTO as f32 * 0.62);
    let recorrido = c * 7.0;
    let fase = recorrido.fract();
    let primero = recorrido.floor() as i32;
    // El pasillo se retuerce un poco: más lejos, más desviado.
    let eje = |z: f32| centro + Vec2::new((c * 2.1 + z * 0.22).sin() * 6.0 * z.min(10.0), 0.0);
    let esquina = |z: f32, x: f32, y: f32| eje(z) + Vec2::new(x * medio.x, y * medio.y) / z;
    let luz = |r: f32, g: f32, b: f32, z: f32| {
        let k = (1.35 / (1.0 + z * 0.17)).min(1.0);
        Color::new(r * k, g * k, b * k, 1.0)
    };

    for k in (0..TRAMOS).rev() {
        let cerca = (k as f32 + 1.0 - fase).max(0.45);
        let lejos = k as f32 + 2.0 - fase;
        let n = k + primero;
        let par = n.rem_euclid(2) == 0;

        // Suelo ajedrezado.
        for col in 0..6 {
            let x0 = -1.0 + col as f32 / 3.0;
            let x1 = x0 + 1.0 / 3.0;
            let (r, g, b) = if (n + col).rem_euclid(2) == 0 {
                (0.93, 0.88, 0.80)
            } else {
                (0.13, 0.06, 0.18)
            };
            cuadrilatero(
                malla,
                [
                    esquina(lejos, x0, 1.0),
                    esquina(lejos, x1, 1.0),
                    esquina(cerca, x1, 1.0),
                    esquina(cerca, x0, 1.0),
                ],
                luz(r, g, b, cerca),
            )?;
        }
        // Techo.
        let (r, g, b) = if par { (0.16, 0.05, 0.28) } else { (0.11, 0.03, 0.20) };
        cuadrilatero(
            malla,
            [
                esquina(cerca, -1.0, -1.0),
                esquina(cerca, 1.0, -1.0),
                esquina(lejos, 1.0, -1.0),
                esquina(lejos, -1.0, -1.0),
            ],
            luz(r, g, b, cerca),
        )?;
        // Paredes, puertas y contorno de cómic.
        for lado in [-1.0_f32, 1.0] {
            let (r, g, b) = if par { (0.55, 0.12, 0.62) } else { (0.12, 0.52, 0.58) };
            let pared = [
                esquina(cerca, lado, -1.0),
                esquina(lejos, lado, -1.0),
                esquina(lejos, lado, 1.0),
                esquina(cerca, lado, 1.0),
            ];
            cuadrilatero(malla, pared, luz(r, g, b, cerca))?;
            malla.line(&[pared[0], pared[3]], (7.0 / cerca).max(1.0), Color::BLACK)?;
            if (n + (lado > 0.0) as i32 * 2).rem_euclid(4) == 0 {
                let a = cerca + (lejos - cerca) * 0.2;
                let z = cerca + (lejos - cerca) * 0.8;
                cuadrilatero(
                    malla,
                    [
                        esquina(a, lado, -0.35),
                        esquina(z, lado, -0.35),
                        esquina(z, lado, 1.0),
                        esquina(a, lado, 1.0),
                    ],
                    luz(0.95, 0.35, 0.12, cerca),
                )?;
            }
        }
        // Lámparas que parpadean.
        if n.rem_euclid(3) == 0 {
            let viva = if (n * 7 + (c * 18.0) as i32).rem_euclid(5) == 0 { 0.25 } else { 1.0 };
            cuadrilatero(
                malla,
                [
                    esquina(cerca, -0.28, -0.985),
                    esquina(cerca, 0.28, -0.985),
                    esquina(lejos, 0.28, -0.985),
                    esquina(lejos, -0.28, -0.985),
                ],
                Color::new(1.0, 0.96, 0.62, viva),
            )?;
        }
    }
    // Boca oscura al fondo.
    let z = TRAMOS as f32;
    cuadrilatero(
        malla,
        [
            esquina(z, -1.0, -1.0),
            esquina(z, 1.0, -1.0),
            esquina(z, 1.0, 1.0),
            esquina(z, -1.0, 1.0),
        ],
        Color::from_rgb(8, 2, 16),
    )
}
fn dibujar_lineas_velocidad(malla: &mut MeshBuilder, centro: Vec2, c: f32) -> GameResult {
    for i in 0..34 {
        let angulo = i as f32 * 2.399;
        let avance = (c * 2.4 + azar(i, 3)).fract();
        let direccion = Vec2::new(angulo.cos(), angulo.sin());
        let inicio = 120.0 + avance * ANCHO as f32 * 0.6;
        malla.line(
            &[
                centro + direccion * inicio,
                centro + direccion * (inicio + 30.0 + avance * 90.0),
            ],
            1.0 + avance * 3.0,
            Color::new(1.0, 1.0, 1.0, 0.45 * avance),
        )?;
    }
    Ok(())
}

/// Valor pseudoaleatorio estable en [0, 1).
fn azar(a: i32, b: i32) -> f32 {
    let mut h = (a as u32).wrapping_mul(374_761_393) ^ (b as u32).wrapping_mul(668_265_263);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) % 10_000) as f32 / 10_000.0
}

fn dibujar_grunge(malla: &mut MeshBuilder, t: f32) -> GameResult {
    let (ancho, alto) = (ANCHO as f32, ALTO as f32);
    let cuadro = (t * 24.0) as i32;
    for i in 0..420 {
        let x = azar(i, cuadro) * ancho;
        let y = azar(i + 1000, cuadro) * alto;
        let tam = 1.0 + azar(i + 2000, cuadro) * 3.0;
        let color = if i % 3 == 0 {
            Color::new(1.0, 1.0, 1.0, 0.28)
        } else {
            Color::new(0.0, 0.0, 0.0, 0.55)
        };
        malla.rectangle(DrawMode::fill(), graphics::Rect::new(x, y, tam, tam), color)?;
    }
    let mut y = 0.0;
    while y < alto {
        malla.rectangle(
            DrawMode::fill(),
            graphics::Rect::new(0.0, y, ancho, 1.0),
            Color::new(0.0, 0.0, 0.0, 0.22),
        )?;
        y += 4.0;
    }
    Ok(())
}

/// Sintetiza la esnifada (WAV mono de 16 bits), sin archivos externos:
/// ruido filtrado que sube de tono, con el aleteo de la nariz, y un resoplido
/// corto al final.
fn wav_esnifada() -> Vec<u8> {
    let total = (MUESTREO as f32 * 1.45) as usize;
    let mut semilla: u32 = 0x9E37_79B9;
    let (mut bajo, mut banda) = (0.0_f32, 0.0_f32);
    let (mut bajo2, mut banda2) = (0.0_f32, 0.0_f32);
    let mut muestras = Vec::with_capacity(total);

    for i in 0..total {
        let t = i as f32 / MUESTREO as f32;
        semilla ^= semilla << 13;
        semilla ^= semilla >> 17;
        semilla ^= semilla << 5;
        let ruido = semilla as f32 / u32::MAX as f32 * 2.0 - 1.0;

        // (inicio, duración, volumen) de cada inhalación.
        let mut envolvente = 0.0_f32;
        let mut progreso = 0.0_f32;
        for (inicio, duracion, volumen) in
            [(0.12_f32, 0.85_f32, 1.0_f32), (1.08_f32, 0.24_f32, 0.7_f32)]
        {
            let p = (t - inicio) / duracion;
            if (0.0_f32..1.0_f32).contains(&p) {
                let ataque = (p / 0.12_f32).min(1.0_f32);
                let corte = ((1.0_f32 - p) / 0.08_f32).min(1.0_f32);
                envolvente = volumen * ataque * corte * (0.65_f32 + 0.35_f32 * p);
                progreso = p;
            }
        }

        // Dos filtros pasa-banda: el silbido que sube y el cuerpo nasal.
        let filtrar = |frecuencia: f32, q: f32, bajo: &mut f32, banda: &mut f32| {
            let f = 2.0 * (std::f32::consts::PI * frecuencia / MUESTREO as f32).sin();
            *bajo += f * *banda;
            let alta = ruido - *bajo - q * *banda;
            *banda += f * alta;
            *banda
        };
        let silbido = filtrar(1400.0 + 2800.0 * progreso, 0.35, &mut bajo, &mut banda);
        let nasal = filtrar(520.0 + 260.0 * progreso, 0.22, &mut bajo2, &mut banda2);

        let aleteo = 0.68 + 0.32 * (std::f32::consts::TAU * (38.0 + 22.0 * progreso) * t).sin();
        let valor = (silbido * 0.8 + nasal * 0.55) * envolvente * aleteo;
        muestras.push((valor * 1.8).tanh());
    }

    let pico = muestras.iter().fold(0.001_f32, |m, v| m.max(v.abs()));
    let datos = (total * 2) as u32;
    let mut wav = Vec::with_capacity(44 + total * 2);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + datos).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16_u32.to_le_bytes());
    wav.extend_from_slice(&1_u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1_u16.to_le_bytes()); // mono
    wav.extend_from_slice(&MUESTREO.to_le_bytes());
    wav.extend_from_slice(&(MUESTREO * 2).to_le_bytes());
    wav.extend_from_slice(&2_u16.to_le_bytes());
    wav.extend_from_slice(&16_u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&datos.to_le_bytes());
    for v in muestras {
        wav.extend_from_slice(&((v / pico * 0.97 * i16::MAX as f32) as i16).to_le_bytes());
    }
    wav
}

/// Si no hay dispositivo de audio, la intro sigue sin sonido.
fn reproducir_esnifada(ctx: &mut Context) {
    let datos = SoundData::from_bytes(&wav_esnifada());
    if let Ok(mut fuente) = Source::from_data(ctx, datos) {
        let _ = fuente.play_detached(ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::{wav_esnifada, IntroInfinito, DURACION_S};

    #[test]
    fn intro_runs_for_the_source_timeline_duration() {
        let mut intro = IntroInfinito::default();
        intro.actualizar(DURACION_S - 0.01);
        assert!(!intro.terminada());

        intro.actualizar(0.02);
        assert!(intro.terminada());
    }

    #[test]
    fn la_esnifada_es_un_wav_que_suena() {
        let wav = wav_esnifada();
        assert_eq!(&wav[0..4], b"RIFF");
        let pico = wav[44..]
            .chunks_exact(2)
            .map(|m| i16::from_le_bytes([m[0], m[1]]).unsigned_abs())
            .max()
            .unwrap();
        assert!(pico > 25_000, "pico {pico}");
    }
}

//! Salto de cámara y rostro caricaturesco entre niveles.

use crate::physics::tono;
use ggez::glam::Vec2;
use ggez::graphics::{Canvas, Color, DrawMode, DrawParam, Mesh, MeshBuilder};
use ggez::{Context, GameResult};
use std::f32::consts::TAU;

pub const DURACION: f32 = 1.28;
pub const FACTOR_DURACION_INFINITO: f32 = 0.55;
const ANCHO_PANTALLA: f32 = 800.0;
const ALTO_PANTALLA: f32 = 600.0;

pub fn duracion(infinito: bool) -> f32 {
    if infinito {
        DURACION * FACTOR_DURACION_INFINITO
    } else {
        DURACION
    }
}

pub fn progreso(tiempo: f32, duracion: f32) -> f32 {
    suavizar((tiempo / duracion.max(f32::EPSILON)).clamp(0.0, 1.0))
}

pub fn posicion_jugador(tiempo: f32, duracion: f32, origen: Vec2, destino: Vec2) -> Vec2 {
    let t = (tiempo / duracion.max(f32::EPSILON)).clamp(0.0, 1.0);
    let camara = ANCHO_PANTALLA * suavizar((t / 0.94).clamp(0.0, 1.0));
    let punto = if t < 0.55 {
        let u = (t / 0.55).clamp(0.0, 1.0);
        let p0 = Vec2::new(ANCHO_PANTALLA + 20.0, origen.y);
        let p1 = Vec2::new(ANCHO_PANTALLA + 80.0, origen.y.min(destino.y) - 250.0);
        let p2 = Vec2::new(ANCHO_PANTALLA + destino.x, destino.y - 170.0);
        bezier_cuadratica(p0, p1, p2, u)
    } else {
        let caida = ((t - 0.55) / 0.45).clamp(0.0, 1.0);
        Vec2::new(
            ANCHO_PANTALLA + destino.x,
            destino.y - 170.0 + 170.0 * rebote_suelo(caida),
        )
    };
    Vec2::new(punto.x - camara, punto.y)
}

pub fn dibujar_cara(
    ctx: &mut Context,
    lienzo: &mut Canvas,
    tiempo: f32,
    duracion: f32,
    color: Color,
    jugador: Vec2,
) -> GameResult {
    let t = (tiempo / duracion.max(f32::EPSILON)).clamp(0.0, 1.0);
    let pop = ease_out_back((t / 0.24).clamp(0.0, 1.0));
    let salida = if t > 0.78 {
        ((1.0 - t) / 0.22).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let escala = pop * salida;
    let alfa = (0.78 - (t - 0.46).abs() * 1.45).clamp(0.0, 0.72) * salida;
    if escala <= 0.01 || alfa <= 0.01 {
        return Ok(());
    }

    let radio = 112.0 * escala;
    let distancia = 210.0 * escala;
    let objetivo_y = if jugador.y > ALTO_PANTALLA * 0.42 {
        jugador.y - distancia
    } else {
        jugador.y + distancia
    };
    let centro = Vec2::new(
        jugador.x.clamp(radio + 8.0, ANCHO_PANTALLA - radio - 8.0),
        objetivo_y.clamp(radio + 8.0, ALTO_PANTALLA - radio - 8.0),
    );
    let sorpresa = (1.0 - t * 1.45).clamp(0.0, 1.0);
    let tinta = Color::new(0.035, 0.018, 0.055, alfa);
    let piel = Color::new(color.r, color.g, color.b, alfa);
    let sombra = Color::new(
        tono(color, 0.55).r,
        tono(color, 0.55).g,
        tono(color, 0.55).b,
        alfa,
    );
    let luz = Color::new(
        (color.r * 1.25 + 0.12).min(1.0),
        (color.g * 1.25 + 0.12).min(1.0),
        (color.b * 1.25 + 0.12).min(1.0),
        alfa,
    );
    let mut malla = MeshBuilder::new();

    let puntas = 18;
    let mut estallido = Vec::with_capacity(puntas * 2);
    for i in 0..puntas * 2 {
        let angulo = i as f32 * TAU / (puntas * 2) as f32 - std::f32::consts::FRAC_PI_2;
        let factor = if i % 2 == 0 { 1.0 } else { 0.64 };
        estallido.push(
            centro
                + Vec2::new(
                    angulo.cos() * radio * 1.85 * factor,
                    angulo.sin() * radio * 1.72 * factor,
                ),
        );
    }
    malla.polygon(
        DrawMode::fill(),
        &estallido,
        Color::new(0.04, 0.015, 0.07, alfa * sorpresa * 0.75),
    )?;
    let interior: Vec<Vec2> = estallido
        .iter()
        .map(|punto| centro + (*punto - centro) * 0.91)
        .collect();
    malla.polygon(
        DrawMode::fill(),
        &interior,
        Color::new(luz.r, luz.g, luz.b, alfa * sorpresa * 0.72),
    )?;

    let cabeza = ovalo(centro, radio * 0.91, radio * 0.88, 32, 0.0);
    malla.polygon(DrawMode::fill(), &cabeza, tinta)?;
    let cara = ovalo(
        centro + Vec2::new(-radio * 0.025, -radio * 0.035),
        radio * 0.82,
        radio * 0.79,
        32,
        0.0,
    );
    malla.polygon(DrawMode::fill(), &cara, sombra)?;
    let luz_cara = ovalo(
        centro + Vec2::new(-radio * 0.12, -radio * 0.17),
        radio * 0.72,
        radio * 0.69,
        32,
        0.0,
    );
    malla.polygon(DrawMode::fill(), &luz_cara, piel)?;
    malla.ellipse(
        DrawMode::fill(),
        centro - Vec2::new(radio * 0.23, radio * 0.31),
        radio * 0.40,
        radio * 0.20,
        0.8,
        Color::new(luz.r, luz.g, luz.b, alfa * 0.65),
    )?;

    for i in 0..5 {
        let fraccion = (i as f32 - 2.0) * 0.30;
        let base = centro + Vec2::new(radio * fraccion, -radio * (0.68 - fraccion.abs() * 0.05));
        let punta = base
            + Vec2::new(
                radio * (fraccion * 0.36),
                -radio * (0.19 + 0.07 * (i % 2) as f32),
            );
        malla.polygon(
            DrawMode::fill(),
            &[
                base - Vec2::new(radio * 0.17, 0.0),
                punta,
                base + Vec2::new(radio * 0.18, radio * 0.03),
            ],
            tinta,
        )?;
    }

    let mirada = (jugador - centro).normalize_or_zero() * radio * 0.035;
    let ojos_y = centro.y - radio * 0.16;
    let tam_ojo = radio * (0.20 + sorpresa * 0.05);
    for lado in [-1.0, 1.0] {
        let ojo = Vec2::new(centro.x + lado * radio * 0.34, ojos_y);
        malla.ellipse(
            DrawMode::fill(),
            ojo,
            tam_ojo,
            radio * (0.20 + sorpresa * 0.08),
            0.7,
            Color::new(1.0, 0.96, 0.82, alfa),
        )?;
        malla.ellipse(
            DrawMode::fill(),
            ojo + mirada,
            radio * 0.065,
            radio * 0.09,
            0.6,
            tinta,
        )?;
        malla.line(
            &[
                ojo + Vec2::new(-tam_ojo * 0.85, -radio * 0.25),
                ojo + Vec2::new(-tam_ojo * 0.20, -radio * (0.32 + sorpresa * 0.05)),
                ojo + Vec2::new(tam_ojo * 0.85, -radio * 0.22),
            ],
            radio * 0.055,
            tinta,
        )?;
    }

    malla.line(
        &[
            centro + Vec2::new(-radio * 0.05, -radio * 0.07),
            centro + Vec2::new(-radio * 0.13, radio * 0.17),
            centro + Vec2::new(radio * 0.03, radio * 0.21),
        ],
        radio * 0.045,
        tinta,
    )?;
    malla.ellipse(
        DrawMode::fill(),
        centro + Vec2::new(0.0, radio * 0.47),
        radio * (0.21 + sorpresa * 0.06),
        radio * (0.10 + sorpresa * 0.13),
        0.7,
        tinta,
    )?;
    malla.ellipse(
        DrawMode::fill(),
        centro + Vec2::new(0.0, radio * 0.40),
        radio * 0.13,
        radio * 0.025,
        0.7,
        Color::new(1.0, 0.94, 0.78, alfa * (0.4 + sorpresa * 0.6)),
    )?;
    for lado in [-1.0, 1.0] {
        malla.ellipse(
            DrawMode::fill(),
            centro + Vec2::new(lado * radio * 0.59, radio * 0.25),
            radio * 0.13,
            radio * 0.06,
            0.8,
            Color::new(1.0, 0.46, 0.56, alfa * 0.52),
        )?;
    }
    if sorpresa > 0.35 {
        let sudor = centro + Vec2::new(radio * 1.05, -radio * 0.72);
        malla.ellipse(
            DrawMode::fill(),
            sudor + Vec2::new(0.0, (tiempo * 18.0).sin() * radio * 0.04),
            radio * 0.07,
            radio * 0.12,
            0.7,
            Color::new(0.60, 0.88, 1.0, alfa * sorpresa),
        )?;
    }

    lienzo.draw(&Mesh::from_data(ctx, malla.build()), DrawParam::new());
    Ok(())
}

fn ovalo(centro: Vec2, radio_x: f32, radio_y: f32, pasos: usize, fase: f32) -> Vec<Vec2> {
    (0..pasos)
        .map(|i| {
            let angulo = i as f32 * TAU / pasos as f32 + fase;
            let irregular = 1.0 + 0.018 * (angulo * 3.0).sin() + 0.012 * (angulo * 5.0).cos();
            centro
                + Vec2::new(
                    angulo.cos() * radio_x * irregular,
                    angulo.sin() * radio_y * irregular,
                )
        })
        .collect()
}

fn bezier_cuadratica(p0: Vec2, p1: Vec2, p2: Vec2, t: f32) -> Vec2 {
    p0 * (1.0 - t).powi(2) + p1 * (2.0 * (1.0 - t) * t) + p2 * t.powi(2)
}

fn suavizar(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

fn ease_out_back(t: f32) -> f32 {
    let c1 = 2.6;
    let c3 = c1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

fn rebote_suelo(mut t: f32) -> f32 {
    let n1 = 7.5625;
    let d1 = 2.75;
    if t < 1.0 / d1 {
        n1 * t * t
    } else if t < 2.0 / d1 {
        t -= 1.5 / d1;
        n1 * t * t + 0.75
    } else if t < 2.5 / d1 {
        t -= 2.25 / d1;
        n1 * t * t + 0.9375
    } else {
        t -= 2.625 / d1;
        n1 * t * t + 0.984375
    }
}

#[cfg(test)]
mod tests {
    use super::{duracion, posicion_jugador, progreso, DURACION};
    use ggez::glam::Vec2;

    #[test]
    fn camera_progress_and_modes_have_expected_durations() {
        assert_eq!(duracion(false), DURACION);
        assert_eq!(duracion(true), DURACION * 0.55);
        assert_eq!(progreso(0.0, DURACION), 0.0);
        assert!((progreso(DURACION / 2.0, DURACION) - 0.5).abs() < 0.001);
        assert_eq!(progreso(DURACION, DURACION), 1.0);
    }

    #[test]
    fn character_crosses_into_the_new_scene_without_a_second_sprite() {
        let duration = duracion(false);
        let start = posicion_jugador(0.0, duration, Vec2::new(0.0, 400.0), Vec2::new(80.0, 420.0));
        let end = posicion_jugador(
            duration,
            duration,
            Vec2::new(0.0, 400.0),
            Vec2::new(80.0, 420.0),
        );

        assert!(start.x > 800.0);
        assert_eq!(end.x, 80.0);
        assert_eq!(end.y, 420.0);
        assert!(
            posicion_jugador(
                duration * 0.25,
                duration,
                Vec2::new(0.0, 400.0),
                Vec2::new(80.0, 420.0)
            )
            .y < 400.0
        );
    }
}

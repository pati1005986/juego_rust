//! Movimiento de cámara caricaturesco entre niveles.

use ggez::glam::Vec2;
use ggez::graphics::{self, Canvas, Color, DrawMode, DrawParam, Mesh, MeshBuilder};
use ggez::{Context, GameResult};

pub const DURACION: f32 = 1.28;

pub fn progreso(tiempo: f32) -> f32 {
    let t = (tiempo / DURACION).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn altura_jugador(tiempo: f32) -> f32 {
    let avance = progreso(tiempo);
    if avance < 0.55 {
        let vuelo = avance / 0.55;
        -170.0 * 4.0 * vuelo * (1.0 - vuelo)
    } else {
        let aterrizaje = (avance - 0.55) / 0.45;
        -12.0 * (1.0 - aterrizaje) * (aterrizaje * std::f32::consts::PI * 4.0).sin().abs()
    }
}

pub fn dibujar_cara(
    ctx: &mut Context,
    lienzo: &mut Canvas,
    tiempo: f32,
    color: Color,
) -> GameResult {
    let t = (tiempo / DURACION).clamp(0.0, 1.0);
    let alfa = (0.75 - (t - 0.5).abs() * 1.5).clamp(0.0, 0.65);
    if alfa <= 0.0 {
        return Ok(());
    }

    let pulso = 1.0 + (tiempo * 26.0).sin().abs() * 0.035;
    let centro = Vec2::new(400.0, 150.0);
    let mut malla = MeshBuilder::new();
    malla.circle(
        DrawMode::fill(),
        centro,
        49.0 * pulso,
        0.8,
        Color::new(0.07, 0.035, 0.1, alfa * 0.9),
    )?;
    malla.circle(
        DrawMode::fill(),
        centro,
        42.0 * pulso,
        0.8,
        Color::new(color.r, color.g, color.b, alfa),
    )?;
    for x in [-15.0, 15.0] {
        malla.rectangle(
            DrawMode::fill(),
            graphics::Rect::new(centro.x + x - 4.0, centro.y - 7.0, 8.0, 13.0),
            Color::new(0.06, 0.035, 0.1, alfa),
        )?;
    }
    malla.ellipse(
        DrawMode::fill(),
        Vec2::new(centro.x, centro.y + 17.0),
        9.0,
        12.0,
        0.8,
        Color::new(0.06, 0.035, 0.1, alfa),
    )?;
    lienzo.draw(&Mesh::from_data(ctx, malla.build()), DrawParam::new());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{altura_jugador, progreso, DURACION};

    #[test]
    fn progreso_de_camara_va_de_cero_a_uno_suavemente() {
        assert_eq!(progreso(0.0), 0.0);
        assert!((progreso(DURACION / 2.0) - 0.5).abs() < 0.001);
        assert_eq!(progreso(DURACION), 1.0);
        assert_eq!(progreso(DURACION * 2.0), 1.0);
        assert_eq!(altura_jugador(0.0), 0.0);
        assert!(altura_jugador(DURACION * 0.25) < 0.0);
        assert_eq!(altura_jugador(DURACION), 0.0);
    }
}

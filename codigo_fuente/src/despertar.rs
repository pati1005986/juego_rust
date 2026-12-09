use crate::game::{ALTO, ANCHO};
use ggez::glam::Vec2;
use ggez::graphics::{self, Canvas, Color, DrawMode, DrawParam, Mesh, MeshBuilder};
use ggez::{Context, GameResult};

const CICLO_S: f32 = 0.9;

pub fn dibujar(ctx: &mut Context, lienzo: &mut Canvas, tiempo: f32) -> GameResult {
    let fase = tiempo.rem_euclid(CICLO_S) / CICLO_S;
    let cuadro = (fase * 4.0) as u32;
    let tonos = [
        Color::from_rgb(25, 22, 24),
        Color::from_rgb(43, 38, 37),
        Color::from_rgb(31, 29, 30),
        Color::from_rgb(52, 45, 41),
    ];
    let tinta = tonos[cuadro as usize];
    let papel = Color::from_rgb(190, 179, 157);
    let centro = Vec2::new(ANCHO as f32 * 0.5, ALTO as f32 * 0.49);
    let temblor = Vec2::new((tiempo * 28.0).sin() * 2.0, (tiempo * 31.0).cos() * 2.0);
    let mut malla = MeshBuilder::new();

    malla.rectangle(
        DrawMode::fill(),
        graphics::Rect::new(0.0, 0.0, ANCHO as f32, ALTO as f32),
        Color::from_rgb(8, 7, 9),
    )?;
    malla.rectangle(
        DrawMode::fill(),
        graphics::Rect::new(28.0, 20.0, ANCHO as f32 - 56.0, ALTO as f32 - 40.0),
        Color::new(papel.r, papel.g, papel.b, 0.92),
    )?;

    for i in 0..96_u32 {
        let seed = cuadro
            .wrapping_mul(2_246_822_519)
            .wrapping_add(i.wrapping_mul(3_266_489_917));
        let x = 36.0 + (seed % (ANCHO as u32 - 72)) as f32;
        let y = 28.0 + (seed.rotate_left(11) % (ALTO as u32 - 56)) as f32;
        let length = 2.0 + (seed % 18) as f32;
        let alpha = 0.08 + (seed.rotate_left(5) % 17) as f32 / 100.0;
        malla.line(
            &[Vec2::new(x, y), Vec2::new(x + length, y + 1.0)],
            1.0,
            Color::new(tinta.r, tinta.g, tinta.b, alpha),
        )?;
    }

    let cabeza = centro + temblor + Vec2::new(0.0, -58.0);
    malla.ellipse(
        DrawMode::fill(),
        centro + temblor + Vec2::new(0.0, 145.0),
        164.0,
        160.0,
        0.4,
        Color::new(tinta.r * 0.66, tinta.g * 0.66, tinta.b * 0.66, 0.9),
    )?;
    malla.ellipse(
        DrawMode::fill(),
        cabeza,
        104.0,
        132.0,
        0.35,
        Color::from_rgb(135, 125, 111),
    )?;
    malla.ellipse(
        DrawMode::fill(),
        cabeza + Vec2::new(0.0, -20.0),
        112.0,
        62.0,
        0.35,
        tinta,
    )?;

    let mirada = (fase * std::f32::consts::TAU).sin() * 1.6;
    for lado in [-1.0, 1.0] {
        let ojo = cabeza + Vec2::new(lado * 30.0 + mirada, 3.0);
        malla.line(
            &[ojo + Vec2::new(-12.0, 0.0), ojo + Vec2::new(12.0, 1.0)],
            4.0,
            Color::from_rgb(20, 18, 19),
        )?;
        malla.circle(
            DrawMode::fill(),
            ojo + Vec2::new(0.0, 1.0),
            3.0,
            0.3,
            Color::from_rgb(12, 12, 13),
        )?;
    }
    malla.line(
        &[
            cabeza + Vec2::new(-8.0, 14.0),
            cabeza + Vec2::new(0.0, 38.0),
            cabeza + Vec2::new(9.0, 15.0),
        ],
        3.0,
        Color::from_rgb(57, 51, 49),
    )?;
    malla.line(
        &[
            cabeza + Vec2::new(-18.0, 54.0),
            cabeza + Vec2::new(0.0, 59.0 + mirada),
            cabeza + Vec2::new(18.0, 53.0),
        ],
        4.0,
        Color::from_rgb(34, 30, 30),
    )?;

    for i in 0..20 {
        let x = 240.0 + i as f32 * 16.0;
        let y = 470.0 + (i as f32 * 2.7 + tiempo * 12.0).sin() * 5.0;
        malla.line(
            &[Vec2::new(x, y), Vec2::new(x + 10.0, y - 28.0)],
            1.0 + (i % 3) as f32,
            Color::new(0.08, 0.07, 0.07, 0.25),
        )?;
    }

    lienzo.draw(&Mesh::from_data(ctx, malla.build()), DrawParam::new());
    Ok(())
}

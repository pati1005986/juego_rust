//! Fondo segmentado, orgánico y con parallax inspirado en la versión Pygame.

use crate::physics::{color_hsv, con_alfa, desaturar};
use ggez::glam::Vec2;
use ggez::graphics::{Color, DrawMode, MeshBuilder};
use ggez::GameResult;
use std::f32::consts::TAU;

#[derive(Debug, Clone, Copy)]
pub struct ParticulaAbstracta {
    pub posicion: Vec2,
    pub velocidad: Vec2,
    pub radio: f32,
    pub hue: f32,
    pub fase: f32,
}

pub fn dibujar(
    malla: &mut MeshBuilder,
    tiempo: f32,
    hue: f32,
    gris: f32,
    nivel: u32,
    infinito: bool,
    bandas: usize,
    cantidad_particulas: usize,
    particulas: &[ParticulaAbstracta],
) -> GameResult {
    let bandas = bandas.max(2);
    let alto_banda = 600.0 / bandas as f32;
    for i in 0..bandas {
        let t = i as f32 / (bandas - 1) as f32;
        let base = if infinito { hue + 0.08 } else { hue };
        let color = color_hsv(base + t * 0.08, 0.58 - t * 0.18, 0.83 - t * 0.23);
        malla.rectangle(
            DrawMode::fill(),
            ggez::graphics::Rect::new(0.0, i as f32 * alto_banda, 800.0, alto_banda + 1.0),
            desaturar(color, gris),
        )?;
    }

    let capas = [
        (0.18, 0.18, 0.022),
        (0.29, 0.26, 0.045),
        (0.40, 0.34, 0.072),
    ];
    let formas_por_capa = if bandas <= 8 {
        2
    } else if bandas <= 16 {
        3
    } else {
        4
    };
    for (indice, (radio_base, alfa, velocidad)) in capas.iter().enumerate() {
        for forma in 0..formas_por_capa {
            let radio = 800.0 * radio_base * (0.72 + (forma % 3) as f32 * 0.22);
            let paso = 800.0 + radio * 2.0;
            let x = (forma as f32 * 800.0 / formas_por_capa as f32 - tiempo * 800.0 * velocidad)
                .rem_euclid(paso)
                - radio;
            let y = 600.0 * (0.18 + (forma as f32 * 0.29 + indice as f32 * 0.17).rem_euclid(0.68));
            for centro_x in [x - paso, x, x + paso] {
                if centro_x + radio * 1.7 < 0.0 || centro_x - radio * 1.7 > 800.0 {
                    continue;
                }
                let centro = Vec2::new(centro_x, y);
                let tono = hue + indice as f32 * 0.19 + 0.5;
                let relleno = desaturar(
                    color_hsv(
                        tono + tiempo * 0.006,
                        0.45 + indice as f32 * 0.08,
                        0.42 + indice as f32 * 0.06,
                    ),
                    gris,
                );
                let contorno = desaturar(color_hsv(tono + 0.12, 0.72, 0.24), gris);
                let puntos_externos =
                    contorno_organico(centro, radio * 1.08, tiempo, forma as f32, 18);
                let puntos_internos = contorno_organico(centro, radio, tiempo, forma as f32, 18);
                malla.polygon(
                    DrawMode::fill(),
                    &puntos_externos,
                    con_alfa(contorno, *alfa * 0.75),
                )?;
                malla.polygon(DrawMode::fill(), &puntos_internos, con_alfa(relleno, *alfa))?;

                let brillo = desaturar(color_hsv(tono + 0.18, 0.7, 0.98), gris);
                malla.ellipse(
                    DrawMode::fill(),
                    Vec2::new(centro_x - radio * 0.22, y - radio * 0.26),
                    radio * 0.34,
                    radio * 0.13,
                    0.8,
                    con_alfa(brillo, *alfa * 0.4),
                )?;
            }
        }
    }

    for particula in particulas.iter().take(cantidad_particulas) {
        let pulso = 0.5 + 0.5 * (tiempo * 0.6 + particula.fase).sin();
        let color = desaturar(color_hsv(hue + particula.hue * 0.3, 0.55, 0.98), gris);
        malla.circle(
            DrawMode::fill(),
            particula.posicion,
            particula.radio * (0.85 + 0.15 * pulso),
            1.0,
            con_alfa(color, 0.035 + 0.025 * pulso),
        )?;
    }

    let paso_puntos = if bandas <= 8 { 64.0 } else { 42.0 };
    let puntos = if bandas <= 8 { 7 } else { 11 };
    for y in (18..600).step_by(puntos) {
        let desfase = if y / puntos % 2 == 0 {
            0.0
        } else {
            paso_puntos / 2.0
        };
        for x in (0..800).step_by(paso_puntos as usize) {
            let pulso = 0.5 + 0.5 * (tiempo * 0.5 + x as f32 * 0.015 + y as f32 * 0.01).sin();
            let tono = desaturar(
                color_hsv(hue + 0.12 + x as f32 / 800.0 * 0.15, 0.48, 0.42),
                gris,
            );
            malla.circle(
                DrawMode::fill(),
                Vec2::new(x as f32 + desfase, y as f32),
                1.4 + pulso * 1.2,
                0.7,
                con_alfa(tono, 0.12),
            )?;
        }
    }

    let caras = if infinito {
        (nivel / 2).clamp(2, 8)
    } else {
        ((nivel.saturating_sub(5) + 3) / 4).min(8)
    };
    let caras = if bandas <= 8 {
        (caras + 2) / 3
    } else if bandas <= 16 {
        (caras + 1) / 2
    } else {
        caras
    };
    for indice in 0..caras {
        let x = (indice as f32 * 137.0 + tiempo * (12.0 + indice as f32 * 2.0)).rem_euclid(980.0)
            - 90.0;
        let y = 105.0 + (indice as f32 * 97.0).rem_euclid(430.0);
        let r = 16.0 + (indice % 3) as f32 * 4.0;
        let color = desaturar(color_hsv(hue + indice as f32 * 0.13, 0.6, 0.9), gris);
        malla.circle(
            DrawMode::fill(),
            Vec2::new(x, y),
            r,
            1.0,
            con_alfa(color, 0.12),
        )?;
        for ojo in [-1.0, 1.0] {
            malla.rectangle(
                DrawMode::fill(),
                ggez::graphics::Rect::new(x + ojo * r * 0.38 - 2.0, y - r * 0.12, 4.0, 5.0),
                con_alfa(Color::from_rgb(25, 16, 36), 0.35),
            )?;
        }
        malla.rectangle(
            DrawMode::fill(),
            ggez::graphics::Rect::new(x - r * 0.22, y + r * 0.4, r * 0.44, 2.5),
            con_alfa(Color::from_rgb(25, 16, 36), 0.3),
        )?;
    }

    if infinito {
        let lineas = if bandas <= 8 {
            3
        } else if bandas <= 16 {
            6
        } else {
            9
        };
        for indice in 0..lineas {
            let y = (indice as f32 * 83.0 + tiempo * 90.0).rem_euclid(700.0) - 50.0;
            let color = desaturar(color_hsv(hue + indice as f32 * 0.07, 0.82, 1.0), gris);
            malla.rectangle(
                DrawMode::fill(),
                ggez::graphics::Rect::new(0.0, y, 800.0, 2.0),
                con_alfa(color, 0.18),
            )?;
        }
    }
    Ok(())
}

fn contorno_organico(
    centro: Vec2,
    radio: f32,
    tiempo: f32,
    fase: f32,
    cantidad: usize,
) -> Vec<Vec2> {
    (0..cantidad)
        .map(|i| {
            let angulo = i as f32 * TAU / cantidad as f32;
            let onda = (angulo * 3.0 + fase).sin() * 0.16
                + (angulo * 7.0 - fase + tiempo * 0.4).sin() * 0.07
                + (angulo * 1.5 + tiempo * 0.2 + fase).sin() * 0.09;
            let r = radio * (1.0 + onda).max(0.55);
            Vec2::new(centro.x + angulo.cos() * r, centro.y + angulo.sin() * r)
        })
        .collect()
}

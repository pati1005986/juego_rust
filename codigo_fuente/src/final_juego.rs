use crate::assets::Recursos;
use crate::game::{ALTO, ANCHO};
use ggez::glam::Vec2;
use ggez::graphics::{self, Canvas, Color, DrawMode, DrawParam, Mesh, MeshBuilder, TextLayout};
use ggez::{Context, GameResult};
use std::f32::consts::TAU;

pub const DURACION_ANIMACION_S: f32 = 14.5;
const DURACION_GIF_S: f32 = 3.5;
const RECUERDOS: [u32; 22] = [
    1, 2, 3, 4, 12, 13, 7, 8, 9, 20, 21, 22, 23, 24, 25, 26, 15, 6, 5, 14, 18, 16,
];
const CREDITOS: [(&str, &str); 6] = [
    ("DISEÑO Y PROGRAMACIÓN", "MR PATI"),
    ("ARTE Y ANIMACIÓN", "MR PATI"),
    ("HISTORIA Y CONCEPTO", "MR PATI"),
    ("DISEÑO DE NIVELES", "MR PATI"),
    ("HECHO CON", "Rust · ggez"),
    ("GRACIAS POR JUGAR", "Gracias por llegar hasta el final"),
];

pub fn dibujar(
    ctx: &mut Context,
    lienzo: &mut Canvas,
    recursos: &Recursos,
    tiempo: f32,
    color_personaje: Color,
) -> GameResult {
    if tiempo < DURACION_ANIMACION_S {
        dibujar_despertar(ctx, lienzo, tiempo, color_personaje)
    } else {
        dibujar_creditos(ctx, lienzo, recursos, tiempo - DURACION_ANIMACION_S)
    }
}

fn dibujar_despertar(
    ctx: &mut Context,
    lienzo: &mut Canvas,
    tiempo: f32,
    color_personaje: Color,
) -> GameResult {
    let t_mundo = if tiempo <= 3.0 {
        tiempo
    } else {
        3.0 + (tiempo - 3.0) * (1.0 - 0.85 * ((tiempo - 3.0) / 3.2).clamp(0.0, 1.0))
    };
    let mut malla = MeshBuilder::new();
    malla.rectangle(
        DrawMode::fill(),
        graphics::Rect::new(0.0, 0.0, ANCHO as f32, ALTO as f32),
        Color::from_rgb(5, 4, 15),
    )?;

    for capa in 0..3 {
        let radio_base = 130.0 + capa as f32 * 105.0;
        for espiral in 0..5 {
            let vueltas = 30;
            let mut puntos = Vec::with_capacity(vueltas + 1);
            for paso in 0..=vueltas {
                let f = paso as f32 / vueltas as f32;
                let angulo = f * TAU * 1.4
                    + tiempo * (0.18 + capa as f32 * 0.07)
                    + espiral as f32 * TAU / 5.0;
                let radio = radio_base * (0.12 + f * 0.9);
                puntos.push(
                    Vec2::new(ANCHO as f32 * 0.5, ALTO as f32 * 0.5)
                        + Vec2::new(angulo.cos(), angulo.sin()) * radio,
                );
            }
            let matiz = (0.72 + capa as f32 * 0.06 + espiral as f32 * 0.015) % 1.0;
            let color = Color::new(
                0.35 + matiz * 0.45,
                0.16 + capa as f32 * 0.11,
                0.74 - espiral as f32 * 0.07,
                0.55,
            );
            malla.line(&puntos, 2.0 + capa as f32, color)?;
        }
    }

    let disolver = smooth((tiempo - 3.2) / 3.4);
    if tiempo < 6.6 {
        let alfa = 1.0 - disolver;
        let x = 225.0 + (t_mundo * 10.0).sin() * 18.0;
        let y = 418.0 + (t_mundo * 5.5).sin() * 4.0;
        dibujar_personaje(&mut malla, x, y, color_personaje, alfa)?;
    }

    let fotograma = (tiempo * 12.0) as u32;
    for i in 0..180_u32 {
        let seed = i
            .wrapping_mul(2_246_822_519)
            .wrapping_add(fotograma.wrapping_mul(3_266_489_917));
        let fase = (seed % 10_000) as f32 / 10_000.0;
        if tiempo < 3.2 || fase > disolver {
            continue;
        }
        let x = 210.0 + (seed.rotate_left(9) % 240) as f32;
        let y =
            405.0 - ((tiempo - 3.2) * (16.0 + (seed % 20) as f32) + fase * 120.0).rem_euclid(230.0);
        let tam = 2.0 + (seed % 4) as f32;
        let alpha = (1.0 - disolver * 0.55).clamp(0.1, 0.9);
        malla.rectangle(
            DrawMode::fill(),
            graphics::Rect::new(x, y, tam, tam),
            Color::new(0.72, 0.62, 0.9, alpha),
        )?;
    }

    let aparece_silueta = smooth((tiempo - 6.4) / 2.4);
    if tiempo >= 6.4 {
        let centro = Vec2::new(ANCHO as f32 * 0.56, 410.0);
        let reposo = (1.0 - aparece_silueta) * 18.0;
        let luz = smooth((tiempo - 8.8) / 5.0);
        let sombra = Color::new(
            0.28 + luz * 0.40,
            0.24 + luz * 0.35,
            0.42 + luz * 0.32,
            aparece_silueta,
        );
        malla.ellipse(
            DrawMode::fill(),
            centro + Vec2::new(0.0, 74.0 + reposo),
            126.0,
            49.0,
            0.5,
            sombra,
        )?;
        malla.ellipse(
            DrawMode::fill(),
            centro + Vec2::new(-15.0, 10.0 + reposo),
            67.0,
            40.0,
            0.4,
            sombra,
        )?;
        malla.circle(
            DrawMode::fill(),
            centro + Vec2::new(-75.0, -6.0 + reposo),
            35.0,
            0.4,
            sombra,
        )?;
        malla.line(
            &[
                centro + Vec2::new(48.0, 88.0 + reposo),
                centro + Vec2::new(100.0, 120.0 + reposo),
                centro + Vec2::new(134.0, 118.0 + reposo),
            ],
            8.0,
            sombra,
        )?;
        if luz > 0.0 {
            let brillo = 0.18 * luz * (0.5 + 0.5 * (tiempo * 2.4).sin());
            malla.ellipse(
                DrawMode::fill(),
                centro + Vec2::new(-80.0, -25.0 + reposo),
                100.0 + 80.0 * luz,
                50.0 + 35.0 * luz,
                0.4,
                Color::new(0.95, 0.72, 0.40, brillo),
            )?;
            if tiempo >= 13.35 {
                malla.line(
                    &[
                        centro + Vec2::new(-87.0, -7.0 + reposo),
                        centro + Vec2::new(-69.0, -7.0 + reposo),
                    ],
                    4.0,
                    Color::new(1.0, 0.92, 0.74, luz),
                )?;
            }
        }
    }

    let viñeta = 0.72 * (1.0 - smooth((tiempo - 13.2) / 1.3));
    if viñeta > 0.0 {
        malla.rectangle(
            DrawMode::fill(),
            graphics::Rect::new(0.0, 0.0, ANCHO as f32, ALTO as f32),
            Color::new(0.0, 0.0, 0.0, viñeta),
        )?;
    }
    lienzo.draw(&Mesh::from_data(ctx, malla.build()), DrawParam::new());
    Ok(())
}

fn dibujar_personaje(
    malla: &mut MeshBuilder,
    x: f32,
    y: f32,
    color: Color,
    alfa: f32,
) -> GameResult {
    let tinta = Color::new(color.r * 0.35, color.g * 0.35, color.b * 0.38, alfa);
    malla.ellipse(
        DrawMode::fill(),
        Vec2::new(x, y - 100.0),
        38.0,
        48.0,
        0.4,
        tinta,
    )?;
    malla.line(
        &[
            Vec2::new(x, y - 55.0),
            Vec2::new(x - 5.0, y + 13.0),
            Vec2::new(x + 24.0, y + 44.0),
        ],
        22.0,
        tinta,
    )?;
    malla.line(
        &[
            Vec2::new(x - 4.0, y - 22.0),
            Vec2::new(x + 38.0, y + 4.0),
            Vec2::new(x + 52.0, y + 42.0),
        ],
        9.0,
        tinta,
    )?;
    malla.line(
        &[
            Vec2::new(x - 4.0, y + 4.0),
            Vec2::new(x - 35.0, y + 35.0),
            Vec2::new(x - 55.0, y + 70.0),
        ],
        10.0,
        tinta,
    )?;
    Ok(())
}

fn dibujar_creditos(
    ctx: &mut Context,
    lienzo: &mut Canvas,
    recursos: &Recursos,
    tiempo: f32,
) -> GameResult {
    let indice = (tiempo / DURACION_GIF_S) as usize % RECUERDOS.len();
    let turno = tiempo % DURACION_GIF_S;
    let mut malla = MeshBuilder::new();
    malla.rectangle(
        DrawMode::fill(),
        graphics::Rect::new(0.0, 0.0, ANCHO as f32, ALTO as f32),
        Color::from_rgb(7, 9, 22),
    )?;

    for i in 0..90_u32 {
        let seed = i.wrapping_mul(2_246_822_519);
        let x = (seed % ANCHO as u32) as f32;
        let y = (seed.rotate_left(11) % ALTO as u32) as f32;
        let brillo = 0.3 + 0.7 * (tiempo * 1.4 + i as f32 * 0.73).sin().abs();
        malla.circle(
            DrawMode::fill(),
            Vec2::new(x, y),
            1.0 + (i % 3) as f32 * 0.5,
            0.4,
            Color::new(0.45, 0.58, 0.85, brillo),
        )?;
    }
    malla.rectangle(
        DrawMode::fill(),
        graphics::Rect::new(0.0, 0.0, ANCHO as f32, 24.0),
        Color::from_rgb(0, 0, 0),
    )?;
    malla.rectangle(
        DrawMode::fill(),
        graphics::Rect::new(0.0, ALTO as f32 - 24.0, ANCHO as f32, 24.0),
        Color::from_rgb(0, 0, 0),
    )?;
    let marco = graphics::Rect::new(175.0, 118.0, 450.0, 300.0);
    malla.rectangle(DrawMode::fill(), marco, Color::from_rgb(30, 29, 42))?;
    malla.rectangle(DrawMode::stroke(5.0), marco, Color::from_rgb(201, 168, 112))?;
    lienzo.draw(&Mesh::from_data(ctx, malla.build()), DrawParam::new());

    let id = RECUERDOS[indice];
    if let Some(imagen) = recursos.imagen_evento(id, tiempo as f64 * 1000.0) {
        let escala = (440.0 / imagen.width() as f32).min(290.0 / imagen.height() as f32);
        let tamaño = Vec2::new(
            imagen.width() as f32 * escala,
            imagen.height() as f32 * escala,
        );
        let destino = Vec2::new(
            marco.x + (marco.w - tamaño.x) * 0.5,
            marco.y + (marco.h - tamaño.y) * 0.5,
        );
        let fundido = if turno < 0.45 {
            (turno / 0.45).clamp(0.0, 1.0)
        } else if turno > DURACION_GIF_S - 0.45 {
            ((DURACION_GIF_S - turno) / 0.45).clamp(0.0, 1.0)
        } else {
            1.0
        };
        lienzo.draw(
            imagen,
            DrawParam::new()
                .dest(destino)
                .scale(Vec2::splat(escala))
                .color(Color::new(1.0, 1.0, 1.0, fundido)),
        );
    }

    let (rol, nombre) = CREDITOS[indice % CREDITOS.len()];
    dibujar_texto(
        lienzo,
        recursos,
        "UNA PRODUCCIÓN INDEPENDIENTE",
        18.0,
        38.0,
        Color::from_rgb(153, 126, 83),
    );
    dibujar_texto(
        lienzo,
        recursos,
        "MR PATI",
        32.0,
        72.0,
        Color::from_rgb(247, 242, 230),
    );
    dibujar_texto(
        lienzo,
        recursos,
        rol,
        22.0,
        464.0,
        Color::from_rgb(232, 205, 153),
    );
    dibujar_texto(
        lienzo,
        recursos,
        nombre,
        25.0,
        500.0,
        Color::from_rgb(247, 242, 230),
    );
    dibujar_texto(
        lienzo,
        recursos,
        format!("RECUERDO {:02} / {:02}", indice + 1, RECUERDOS.len()),
        14.0,
        552.0,
        Color::from_rgb(153, 126, 83),
    );

    let mut progreso = MeshBuilder::new();
    let ancho_total = 420.0;
    let ancho_segmento = ancho_total / RECUERDOS.len() as f32;
    for i in 0..RECUERDOS.len() {
        let color = if i < indice {
            Color::from_rgb(126, 104, 68)
        } else if i == indice {
            Color::from_rgb(232, 205, 153)
        } else {
            Color::from_rgb(40, 44, 66)
        };
        progreso.rectangle(
            DrawMode::fill(),
            graphics::Rect::new(
                (ANCHO as f32 - ancho_total) / 2.0 + i as f32 * ancho_segmento,
                574.0,
                ancho_segmento - 3.0,
                8.0,
            ),
            color,
        )?;
    }
    lienzo.draw(&Mesh::from_data(ctx, progreso.build()), DrawParam::new());
    Ok(())
}

fn dibujar_texto(
    lienzo: &mut Canvas,
    recursos: &Recursos,
    contenido: impl Into<String>,
    tamano: f32,
    y: f32,
    color: Color,
) {
    let mut texto = recursos.texto(contenido, tamano);
    texto.set_layout(TextLayout::center());
    lienzo.draw(
        &texto,
        DrawParam::new()
            .dest(Vec2::new(ANCHO as f32 / 2.0, y))
            .color(color),
    );
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

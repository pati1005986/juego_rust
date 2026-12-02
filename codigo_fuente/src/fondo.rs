//! Fondo psicodélico por etapas, inspirado en `fondo.py`.

use crate::physics::{color_hsv, con_alfa, desaturar};
use ggez::glam::Vec2;
use ggez::graphics::{Color, DrawMode, MeshBuilder};
use ggez::GameResult;
use std::f32::consts::TAU;

use crate::game::{ALTO, ANCHO};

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
    if infinito {
        dibujar_psicodelico(
            malla,
            tiempo * 2.4,
            0.83,
            gris,
            5,
            true,
            bandas,
            cantidad_particulas,
            particulas,
        )?;
        dibujar_estelas_infinito(malla, tiempo, gris)?;
    } else if nivel >= 30 {
        dibujar_azul(malla, tiempo, gris, nivel)?;
    } else {
        dibujar_psicodelico(
            malla,
            tiempo,
            hue,
            gris,
            nivel.max(1),
            false,
            bandas,
            cantidad_particulas,
            particulas,
        )?;
    }
    Ok(())
}

fn dibujar_psicodelico(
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
    let progreso = ((nivel.saturating_sub(1)) as f32 / 9.0).clamp(0.0, 1.0);
    let hue_base = if infinito {
        hue
    } else {
        hue + (tiempo * 0.35).sin() * (0.05 + 0.07 * progreso) + progreso * tiempo * 0.02
    };
    let bandas = bandas.clamp(2, 48);
    let alto_banda = ALTO as f32 / bandas as f32;
    for i in 0..bandas {
        let t = i as f32 / (bandas - 1) as f32;
        let pulso = (tiempo * (0.18 + progreso * 0.12) + t * TAU * 2.0).sin() * 0.035;
        let color = color_hsv(
            hue_base + t * 0.13 + pulso,
            (0.82 - t * 0.12).clamp(0.58, 0.82),
            (0.98 - t * 0.18).clamp(0.68, 0.98),
        );
        malla.rectangle(
            DrawMode::fill(),
            ggez::graphics::Rect::new(0.0, i as f32 * alto_banda, ANCHO as f32, alto_banda + 1.0),
            desaturar(color, gris),
        )?;
    }

    dibujar_plasma(malla, tiempo, hue_base, progreso, gris)?;
    dibujar_nebulosas_neon(malla, tiempo, hue_base, progreso, gris)?;
    dibujar_rejilla_crt(malla, tiempo, hue_base, progreso, gris)?;
    dibujar_parallax(malla, tiempo, hue_base, progreso, gris)?;
    dibujar_caleidoscopio(malla, tiempo, hue_base, progreso, gris)?;
    dibujar_halftone(malla, tiempo, hue_base, gris)?;
    dibujar_anillos(malla, tiempo, hue_base, progreso, gris)?;
    dibujar_manchas(malla, tiempo, hue_base, progreso, gris)?;
    dibujar_remolinos(malla, tiempo, hue_base, gris)?;
    dibujar_lluvia(malla, tiempo, hue_base, nivel, progreso, gris, bandas)?;

    for particula in particulas.iter().take(cantidad_particulas) {
        let pulso = 0.5 + 0.5 * (tiempo * 0.6 + particula.fase).sin();
        let color = desaturar(color_hsv(hue_base + particula.hue * 0.3, 0.55, 0.98), gris);
        malla.circle(
            DrawMode::fill(),
            particula.posicion,
            particula.radio * (0.85 + 0.15 * pulso),
            1.0,
            con_alfa(color, 0.08 + 0.05 * pulso),
        )?;
    }

    if progreso > 0.0 {
        dibujar_vineta(malla, progreso * 0.55)?;
    }
    Ok(())
}

fn dibujar_plasma(
    malla: &mut MeshBuilder,
    tiempo: f32,
    hue: f32,
    p: f32,
    gris: f32,
) -> GameResult {
    let franjas = 7 + (p * 5.0).round() as usize;
    let amplitud = 34.0 + p * 28.0;
    for i in 0..franjas {
        let fase = i as f32 * 1.31;
        let mut puntos = Vec::with_capacity(35);
        for paso in 0..35 {
            let u = paso as f32 / 34.0;
            let x = u * ANCHO as f32;
            let y = ALTO as f32 * (0.12 + i as f32 / franjas as f32 * 0.76)
                + (u * TAU * (2.1 + i as f32 * 0.13) + tiempo * (0.38 + i as f32 * 0.025) + fase).sin()
                    * amplitud
                + (u * TAU * 5.3 - tiempo * 0.21 + fase).cos() * 12.0;
            puntos.push(Vec2::new(x, y));
        }

        let color = desaturar(
            color_hsv(hue + i as f32 / franjas as f32 * 0.38 + tiempo * 0.018, 0.9, 1.0),
            gris,
        );
        malla.line(
            &puntos,
            10.0 + p * 9.0,
            con_alfa(color, 0.030 + p * 0.018),
        )?;
        malla.line(
            &puntos,
            1.2 + p * 1.8,
            con_alfa(color, 0.38),
        )?;
    }
    Ok(())
}

fn dibujar_nebulosas_neon(
    malla: &mut MeshBuilder,
    tiempo: f32,
    hue: f32,
    p: f32,
    gris: f32,
) -> GameResult {
    for i in 0..5 {
        let f = i as f32;
        let centro = Vec2::new(
            ANCHO as f32 * (0.16 + (i % 3) as f32 * 0.34)
                + (tiempo * (0.12 + f * 0.018) + f).sin() * 42.0,
            ALTO as f32 * (0.20 + (i % 2) as f32 * 0.52)
                + (tiempo * (0.09 + f * 0.013) + f * 1.7).cos() * 36.0,
        );
        let radio = 130.0 + f * 33.0 + (tiempo * 0.31 + f).sin() * 16.0;
        let puntos = contorno_organico(centro, radio, tiempo, f * 2.4, 30);
        let tono = desaturar(
            color_hsv(hue + f * 0.19 + 0.52 + tiempo * 0.012, 0.86, 0.92),
            gris,
        );
        let sombra = desaturar(
            color_hsv(hue + f * 0.19 + 0.82, 0.78, 0.34),
            gris,
        );
        malla.polygon(DrawMode::fill(), &puntos, con_alfa(sombra, 0.11 + p * 0.07))?;
        malla.polygon(
            DrawMode::stroke(3.0 + p * 2.5),
            &puntos,
            con_alfa(tono, 0.20 + p * 0.13),
        )?;

        let nucleo = centro
            + Vec2::new(
                (tiempo * 0.27 + f).cos() * radio * 0.18,
                (tiempo * 0.23 + f).sin() * radio * 0.14,
            );
        malla.circle(
            DrawMode::fill(),
            nucleo,
            5.0 + (tiempo * 0.9 + f).sin().abs() * 7.0,
            1.0,
            con_alfa(tono, 0.32),
        )?;
    }
    Ok(())
}

fn dibujar_rejilla_crt(
    malla: &mut MeshBuilder,
    tiempo: f32,
    hue: f32,
    p: f32,
    gris: f32,
) -> GameResult {
    let color = desaturar(color_hsv(hue + 0.14, 0.62, 0.82), gris);
    let paso_x = 64.0;
    let paso_y = 64.0;
    let desplazamiento = (tiempo * 9.0).rem_euclid(paso_x);

    for x in (-64..ANCHO + 64).step_by(paso_x as usize) {
        let x = x as f32 + desplazamiento;
        let curva = (tiempo * 0.20 + x * 0.008).sin() * 18.0 * p;
        malla.line(
            &[
                Vec2::new(x - curva, 0.0),
                Vec2::new(x + curva, ALTO as f32),
            ],
            1.0,
            con_alfa(color, 0.055 + p * 0.025),
        )?;
    }

    for y in (0..ALTO).step_by(paso_y as usize) {
        let y = y as f32;
        let mut puntos = Vec::with_capacity(19);
        for i in 0..19 {
            let x = i as f32 * ANCHO as f32 / 18.0;
            let onda = (x * 0.012 - tiempo * 0.5 + y * 0.025).sin() * 7.0 * p;
            puntos.push(Vec2::new(x, y + onda));
        }
        malla.line(
            &puntos,
            1.0,
            con_alfa(color, 0.070 + p * 0.035),
        )?;
    }

    for y in (0..ALTO).step_by(4) {
        malla.line(
            &[Vec2::new(0.0, y as f32), Vec2::new(ANCHO as f32, y as f32)],
            1.0,
            Color::new(0.02, 0.005, 0.04, 0.025),
        )?;
    }
    Ok(())
}

fn dibujar_parallax(
    malla: &mut MeshBuilder,
    tiempo: f32,
    hue: f32,
    p: f32,
    gris: f32,
) -> GameResult {
    for capa in 0..3 {
        let profundidad = capa as f32;
        let cantidad = 3 + capa;
        for forma in 0..cantidad {
            let radio = 115.0 + profundidad * 52.0 + (forma % 3) as f32 * 36.0;
            let ciclo = ANCHO as f32 + radio * 2.0;
            let velocidad = 9.0 + profundidad * 14.0;
            let x = (forma as f32 * ANCHO as f32 / cantidad as f32 - tiempo * velocidad)
                .rem_euclid(ciclo)
                - radio;
            let y =
                ALTO as f32 * (0.15 + (forma as f32 * 0.29 + profundidad * 0.17).rem_euclid(0.7));
            let centro = Vec2::new(x, y);
            let tono = hue + profundidad * 0.19 + 0.5;
            let color = desaturar(color_hsv(tono + tiempo * 0.006, 0.55, 0.45), gris);
            let puntos = contorno_organico(centro, radio, tiempo, forma as f32, 18);
            for dx in [-radio * 2.0, 0.0, radio * 2.0] {
                let desplazados: Vec<Vec2> = puntos
                    .iter()
                    .map(|punto| *punto + Vec2::new(dx, 0.0))
                    .collect();
                malla.polygon(
                    DrawMode::fill(),
                    &desplazados,
                    con_alfa(color, (0.10 + profundidad * 0.025) * (1.0 - p * 0.25)),
                )?;
            }
        }
    }
    Ok(())
}

fn dibujar_caleidoscopio(
    malla: &mut MeshBuilder,
    tiempo: f32,
    hue: f32,
    p: f32,
    gris: f32,
) -> GameResult {
    let brazos = 6 + 2 * (p * 3.99) as usize;
    let centro = Vec2::new(ANCHO as f32 * 0.5, ALTO as f32 * 0.5);
    let radio = ANCHO.max(ALTO) as f32 * 0.65;
    let rotacion = tiempo * (0.025 + p * 0.04);
    for i in 0..brazos {
        let a0 = rotacion + i as f32 * TAU / brazos as f32;
        let a1 = a0 + TAU / brazos as f32 * 0.42;
        let punta0 = centro + Vec2::new(a0.cos(), a0.sin()) * radio;
        let punta1 = centro + Vec2::new(a1.cos(), a1.sin()) * radio;
        let color = desaturar(
            color_hsv(hue + i as f32 / brazos as f32 + tiempo * 0.025, 0.85, 0.95),
            gris,
        );
        malla.polygon(
            DrawMode::fill(),
            &[centro, punta0, punta1],
            con_alfa(color, 0.035 + p * 0.04),
        )?;
        malla.line(
            &[centro, punta0],
            1.0 + p * 1.5,
            con_alfa(color, 0.12 + p * 0.10),
        )?;
    }
    Ok(())
}

fn dibujar_halftone(malla: &mut MeshBuilder, tiempo: f32, hue: f32, gris: f32) -> GameResult {
    for y in (18..ALTO).step_by(13) {
        let fila = y / 13;
        let desfase = if fila % 2 == 0 { 0.0 } else { 21.0 };
        for x in (0..ANCHO).step_by(42) {
            let pulso = 0.5 + 0.5 * (tiempo * 0.5 + x as f32 * 0.015 + y as f32 * 0.01).sin();
            let color = desaturar(
                color_hsv(hue + 0.12 + x as f32 / ANCHO as f32 * 0.15, 0.55, 0.46),
                gris,
            );
            malla.circle(
                DrawMode::fill(),
                Vec2::new(x as f32 + desfase, y as f32),
                1.3 + pulso * 1.3,
                0.7,
                con_alfa(color, 0.18),
            )?;
        }
    }
    Ok(())
}

fn dibujar_anillos(
    malla: &mut MeshBuilder,
    tiempo: f32,
    hue: f32,
    p: f32,
    gris: f32,
) -> GameResult {
    let intensidad = ((p - 0.15) / 0.85).clamp(0.0, 1.0);
    if intensidad == 0.0 {
        return Ok(());
    }
    let centro = Vec2::new(ANCHO as f32 * 0.5, ALTO as f32 * 0.5);
    let radio_max = (ANCHO as f32).hypot(ALTO as f32) * 0.5;
    let cantidad = 8 + (4.0 * intensidad) as usize;
    for i in 0..cantidad {
        let u = (tiempo * 0.30 + i as f32 / cantidad as f32).rem_euclid(1.0);
        let alfa = 0.35 * intensidad * (u * std::f32::consts::PI).sin().max(0.0);
        let radio = radio_max * u.powf(1.5);
        if radio < 4.0 {
            continue;
        }
        let color = desaturar(color_hsv(hue + u * 0.45 + tiempo * 0.05, 0.85, 1.0), gris);
        malla.circle(
            DrawMode::stroke(2.0 + 4.0 * u),
            centro,
            radio,
            1.0,
            con_alfa(color, alfa),
        )?;
    }
    Ok(())
}

fn dibujar_manchas(
    malla: &mut MeshBuilder,
    tiempo: f32,
    hue: f32,
    p: f32,
    gris: f32,
) -> GameResult {
    let visible = 1.0 - 0.3 * p;
    for i in 0..6 {
        let base_hue = hue + i as f32 / 6.0 + tiempo * 0.025;
        let radio_base = 150.0 + i as f32 * 42.0;
        let radio = radio_base
            * (1.0 + 0.05 * p * (tiempo * (0.4 + i as f32 * 0.09) + i as f32 * 1.9).sin());
        let centro = Vec2::new(
            ANCHO as f32 * (0.18 + (i % 3) as f32 * 0.24),
            ALTO as f32 * (0.22 + (i % 2) as f32 * 0.28),
        );
        let forma = contorno_organico(centro, radio, tiempo, i as f32 * 1.7, 24);
        let relleno = desaturar(color_hsv(base_hue, 0.75, 0.85), gris);
        let acento = desaturar(color_hsv(base_hue + 0.5, 0.85, 0.95), gris);
        malla.polygon(DrawMode::fill(), &forma, con_alfa(relleno, 0.23 * visible))?;
        malla.polygon(
            DrawMode::stroke(3.0),
            &forma,
            con_alfa(acento, 0.32 * visible),
        )?;

        let brillo = centro + Vec2::new(-radio * 0.2, -radio * 0.24);
        malla.ellipse(
            DrawMode::fill(),
            brillo,
            radio * 0.34,
            radio * 0.12,
            0.8,
            con_alfa(acento, 0.20 * visible),
        )?;

        if i % 2 == 0 {
            let inicio = centro + Vec2::new(radio * 0.30, radio * 0.50);
            let longitud = 55.0 + i as f32 * 10.0;
            let onda = (tiempo * 2.0 + i as f32 * 2.1).sin() * 5.0;
            malla.line(
                &[
                    inicio,
                    inicio + Vec2::new(3.0, longitud * 0.55),
                    inicio + Vec2::new(onda, longitud),
                ],
                5.0,
                con_alfa(acento, 0.38 * visible),
            )?;
        }
    }
    Ok(())
}

fn dibujar_remolinos(malla: &mut MeshBuilder, tiempo: f32, hue: f32, gris: f32) -> GameResult {
    for i in 0..3 {
        let centro = Vec2::new(
            ANCHO as f32 * (i as f32 + 1.0) / 3.0 - 80.0,
            ALTO as f32 * 0.5 - 100.0,
        );
        let radio = 160.0 + i as f32 * 40.0;
        let mut puntos = Vec::with_capacity(42);
        for paso in 0..42 {
            let t = paso as f32 / 41.0;
            let angulo = tiempo * 0.8 + t * TAU * 2.8 + i as f32;
            let distancia = 6.0 + t * radio;
            puntos.push(centro + Vec2::new(angulo.cos(), angulo.sin()) * distancia);
        }
        for segmento in 0..puntos.len() - 1 {
            let tono = hue + 0.18 + i as f32 * 0.16 + segmento as f32 / puntos.len() as f32 * 0.24;
            let color = desaturar(color_hsv(tono + tiempo * 0.035, 0.88, 1.0), gris);
            malla.line(
                &puntos[segmento..=segmento + 1],
                1.6 + segmento as f32 / puntos.len() as f32 * 2.0,
                con_alfa(color, 0.48),
            )?;
        }
    }
    Ok(())
}

fn dibujar_lluvia(
    malla: &mut MeshBuilder,
    tiempo: f32,
    hue: f32,
    nivel: u32,
    p: f32,
    gris: f32,
    bandas: usize,
) -> GameResult {
    let max_caras = if bandas <= 8 {
        24
    } else if bandas <= 16 {
        44
    } else {
        68
    };
    let cantidad = (6.0 + p * 62.0).round() as usize;
    let cantidad = cantidad.min(max_caras);
    for i in 0..cantidad {
        dibujar_cara_lluvia(malla, tiempo, hue, nivel, p, gris, i)?;
    }

    let gotas = (12.0 + p * 44.0) as usize;
    for i in 0..gotas {
        let semilla = ruido(i as u32 * 17 + 5);
        let x = semilla * ANCHO as f32;
        let largo = 10.0 + ruido(i as u32 * 31 + 9) * 30.0;
        let y = (ruido(i as u32 * 43 + 3) * (ALTO as f32 + largo) + tiempo * (65.0 + p * 150.0))
            .rem_euclid(ALTO as f32 + largo)
            - largo;
        let tono = desaturar(
            color_hsv(hue + i as f32 / 12.0 + tiempo * 0.05, 0.8, 1.0),
            gris,
        );
        malla.line(
            &[Vec2::new(x, y), Vec2::new(x - 1.0, y + largo)],
            1.0 + (i % 3) as f32,
            con_alfa(tono, 0.18 + p * 0.12),
        )?;
    }
    Ok(())
}

fn dibujar_cara_lluvia(
    malla: &mut MeshBuilder,
    tiempo: f32,
    hue: f32,
    nivel: u32,
    p: f32,
    gris: f32,
    indice: usize,
) -> GameResult {
    let semilla = indice as u32;
    let fase = ruido(semilla * 29 + 7);
    let velocidad = 38.0 + ruido(semilla * 13 + 19) * (50.0 + nivel as f32 * 3.0);
    let tamano = 16.0 + ruido(semilla * 41 + 2) * 28.0;
    let x_base = (fase * ANCHO as f32 + indice as f32 * 131.0).rem_euclid(ANCHO as f32);
    let x = x_base + (tiempo * 1.1 + fase * TAU).sin() * 10.0;
    let y = (ruido(semilla * 37 + 11) * (ALTO as f32 + tamano * 4.0) + tiempo * velocidad)
        .rem_euclid(ALTO as f32 + tamano * 4.0)
        - tamano * 2.0;
    let centro = Vec2::new(x, y);
    let color = desaturar(
        color_hsv(hue + fase * 0.5 + tiempo * 0.05, 0.72, 0.98),
        gris,
    );
    let tinta = desaturar(color_hsv(hue + fase * 0.5, 0.58, 0.14), gris);
    let alfa = 0.48 + p * 0.18;
    let ancho = tamano * 0.78;
    let alto = tamano;

    malla.line(
        &[
            centro - Vec2::new(0.0, alto * 1.7),
            centro - Vec2::new(0.0, alto * 0.7),
        ],
        1.0 + tamano * 0.04,
        con_alfa(color, alfa * 0.36),
    )?;

    let puntos_externos = contorno_organico(centro, tamano * 0.64, tiempo, fase * TAU, 12);
    let puntos = puntos_externos
        .iter()
        .map(|punto| {
            Vec2::new(
                centro.x + (punto.x - centro.x) * 1.13,
                centro.y + (punto.y - centro.y) * 1.16,
            )
        })
        .collect::<Vec<_>>();
    malla.polygon(DrawMode::fill(), &puntos, con_alfa(tinta, alfa * 0.9))?;
    malla.polygon(DrawMode::fill(), &puntos_externos, con_alfa(color, alfa))?;

    let ojos_y = centro.y - alto * 0.13;
    for lado in [-1.0, 1.0] {
        let ojo_x = centro.x + lado * ancho * 0.24;
        malla.ellipse(
            DrawMode::fill(),
            Vec2::new(ojo_x, ojos_y),
            ancho * 0.13,
            alto * 0.12,
            0.7,
            con_alfa(Color::from_rgb(255, 246, 224), alfa * 0.92),
        )?;
        malla.circle(
            DrawMode::fill(),
            Vec2::new(ojo_x + (tiempo * 0.8 + fase).sin() * 1.6, ojos_y),
            (tamano * 0.055).max(1.4),
            0.6,
            con_alfa(tinta, alfa),
        )?;
        let ceja_inicio = Vec2::new(ojo_x - ancho * 0.15, ojos_y - alto * 0.16);
        let ceja_fin = Vec2::new(ojo_x + ancho * 0.15, ojos_y - alto * (0.20 + fase * 0.04));
        malla.line(
            &[ceja_inicio, ceja_fin],
            (tamano * 0.07).max(1.4),
            con_alfa(tinta, alfa),
        )?;
    }
    malla.line(
        &[
            Vec2::new(centro.x, centro.y - alto * 0.03),
            Vec2::new(centro.x - ancho * 0.05, centro.y + alto * 0.12),
            Vec2::new(centro.x + ancho * 0.06, centro.y + alto * 0.15),
        ],
        (tamano * 0.055).max(1.0),
        con_alfa(tinta, alfa * 0.8),
    )?;
    malla.ellipse(
        DrawMode::fill(),
        Vec2::new(centro.x, centro.y + alto * 0.30),
        ancho * 0.18,
        alto * (0.09 + 0.05 * (tiempo * 3.0 + fase * TAU).sin().abs()),
        0.6,
        con_alfa(tinta, alfa * 0.9),
    )?;
    Ok(())
}

fn dibujar_vineta(malla: &mut MeshBuilder, fuerza: f32) -> GameResult {
    for i in 0..8 {
        let margen = i as f32 * 18.0;
        let alfa = fuerza * (0.035 + i as f32 * 0.012);
        malla.rectangle(
            DrawMode::stroke(17.0),
            ggez::graphics::Rect::new(
                margen,
                margen,
                ANCHO as f32 - margen * 2.0,
                ALTO as f32 - margen * 2.0,
            ),
            Color::new(0.02, 0.005, 0.035, alfa),
        )?;
    }
    Ok(())
}

fn dibujar_azul(malla: &mut MeshBuilder, tiempo: f32, gris: f32, nivel: u32) -> GameResult {
    let tension = (nivel.saturating_sub(30) as f32 / 20.0).clamp(0.0, 1.0);
    let bandas = 40;
    for i in 0..bandas {
        let t = i as f32 / (bandas - 1) as f32;
        let color = desaturar(
            Color::new(
                0.078 * (1.0 - 0.42 * t),
                0.447 * (1.0 - 0.42 * t),
                0.871 * (1.0 - 0.42 * t),
                1.0,
            ),
            gris,
        );
        let alto_banda = ALTO as f32 / bandas as f32;
        malla.rectangle(
            DrawMode::fill(),
            ggez::graphics::Rect::new(0.0, i as f32 * alto_banda, ANCHO as f32, alto_banda + 1.0),
            color,
        )?;
    }

    let deriva = 1.0 + 0.6 * tension;
    for i in 0..6 {
        let f = i as f32;
        let radio = ALTO as f32
            * (0.28 + 0.06 * (i % 3) as f32)
            * (1.0 + 0.05 * (tiempo * (0.33 + f * 0.07) + f * 1.9).sin());
        let cx = ANCHO as f32 * (0.12 + 0.76 * ((f * 0.37).rem_euclid(1.0)))
            + (tiempo * deriva * 0.07 + f * 2.3).sin() * ANCHO as f32 * 0.04;
        let cy = ALTO as f32 * (0.15 + 0.70 * ((f * 0.53 + 0.1).rem_euclid(1.0)))
            + (tiempo * deriva * 0.05 + f * 1.7).cos() * ALTO as f32 * 0.04;
        let centro = Vec2::new(cx, cy);
        let puntos = contorno_organico(centro, radio, tiempo * 0.3, f * 1.7, 28);
        let color = if i % 2 == 0 {
            Color::new(0.105, 0.604, 1.0, 0.09)
        } else {
            Color::new(0.017, 0.098, 0.20, 0.15)
        };
        malla.polygon(DrawMode::fill(), &puntos, desaturar(color, gris * 0.25))?;
    }

    let respiracion = 0.045 + 0.025 * (tiempo * 0.35).sin();
    let parpadeo = (1.0 + 3.0 * tension) * (tiempo * 7.3).sin() * (tiempo * 2.9).sin() * 0.008;
    malla.rectangle(
        DrawMode::fill(),
        ggez::graphics::Rect::new(0.0, 0.0, ANCHO as f32, ALTO as f32),
        Color::new(
            0.004,
            0.031,
            0.094,
            (respiracion + parpadeo).clamp(0.0, 0.18),
        ),
    )?;
    dibujar_vineta(malla, (0.55 + tension * 0.20).clamp(0.0, 0.8))
}

fn dibujar_estelas_infinito(malla: &mut MeshBuilder, tiempo: f32, gris: f32) -> GameResult {
    for i in 0..16 {
        let indice = i as f32;
        let velocidad = 520.0 + ((i * 97) % 420) as f32;
        let largo = 90.0 + ((i * 53) % 170) as f32;
        let ciclo = ANCHO as f32 + largo * 2.0;
        let x = (tiempo * velocidad + indice * 211.0).rem_euclid(ciclo) - largo;
        let y = (indice * 67.0 + (tiempo * 0.9 + indice).sin() * 14.0).rem_euclid(ALTO as f32);
        let color = desaturar(
            color_hsv(0.83 + indice / 16.0 * 0.5 + tiempo * 0.04, 0.75, 1.0),
            gris,
        );
        malla.line(
            &[Vec2::new(x, y), Vec2::new(x - largo, y + largo * 0.28)],
            2.0 + (i % 3) as f32,
            con_alfa(color, 0.28),
        )?;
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

fn ruido(semilla: u32) -> f32 {
    let valor = semilla.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    (valor >> 8) as f32 / 16_777_215.0
}

//! Final del juego: "El despertar".
//!
//! Mezcla tres lenguajes visuales, los mismos del resto del juego:
//!
//! * **Psicodelia**: el sueño es un caleidoscopio de verdad (el fondo se
//!   recorta en una cuña y se repite en espejo), con ojos flotantes, pétalos
//!   y anillos de cuentas que giran. Al despertar queda un sol-mandala en la
//!   ventana y un haz de luz que se descompone como un prisma.
//! * **Pixel-art**: el personaje (el mismo humanoide de `player.rs`, con un
//!   ojo en cada mano), la cama, la colcha y el marco de los recuerdos se
//!   dibujan en una rejilla de 6 px.
//! * **Impresionismo**: cielos, paredes y suelo no son planos, sino miles de
//!   pinceladas sueltas que siguen un campo de remolinos (noche tipo
//!   "Noche estrellada") y se vuelven pasteles de amanecer.
//!
//! La idea del final se mantiene: el personaje se tapa la cara con las manos
//! y por fin las baja, se disuelve en polvo de pintura, y alguien despierta
//! en una cama a medida que entra la luz; al final abre un ojo. Después van
//! los créditos con los recuerdos.
//!
//! Todo se dibuja como polígonos planos en una sola malla por fotograma
//! (`MeshBuilder::triangles`), salvo las imágenes de los recuerdos y los
//! textos. Es un módulo sin estado: el fotograma depende solo de `tiempo`.

use crate::assets::Recursos;
use crate::game::{ALTO, ANCHO};
use ggez::glam::Vec2;
use ggez::graphics::{self, Canvas, Color, DrawParam, Mesh, MeshBuilder, TextLayout};
use ggez::{Context, GameResult};
use std::f32::consts::{PI, TAU};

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

/// Tamaño del "píxel" del pixel-art en pantalla.
const PX: f32 = 6.0;
/// Aumento del personaje: 2 px de juego = 1 píxel de pantalla (6 px).
const ESC: f32 = 3.0;
const SEG_CIRC: usize = 64;
/// Desplazamientos de matiz respecto al color base (análogos y complementarios).
const ACENTOS: [f32; 5] = [0.0, 0.08, -0.08, 0.5, 0.58];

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
        dibujar_creditos(ctx, lienzo, recursos, tiempo - DURACION_ANIMACION_S, color_personaje)
    }
}

// ===========================================================================
// Línea de tiempo del despertar
// ===========================================================================

/// Todo lo que cambia con el tiempo. Los tiempos coinciden con los del final
/// original: disolución 3,2-6,6 s, aparece la cama ~6,4 s, luz 8,8-13,8 s,
/// el ojo se abre a los 13,35 s y la viñeta se levanta 13,2-14,5 s.
#[derive(Clone, Copy)]
struct Fase {
    t: f32,
    /// Fuerza del caleidoscopio (1 = pleno sueño, 0 = ya despierto).
    sueno: f32,
    /// Paleta de amanecer (0 = noche violeta, 1 = oro y rosa).
    alba: f32,
    /// Visibilidad de la habitación.
    cuarto: f32,
    /// Luz dentro de la habitación (de silueta a color).
    luz: f32,
    /// Apertura del ojo (0 = cerrado, 1 = abierto).
    ojo: f32,
    matiz: f32,
}

fn fase_en(t: f32, matiz: f32) -> Fase {
    Fase {
        t,
        sueno: smooth(t / 0.8) * (1.0 - smooth((t - 5.0) / 3.5)),
        alba: smooth((t - 6.0) / 6.0),
        cuarto: smooth((t - 6.4) / 2.4),
        luz: smooth((t - 8.8) / 5.0),
        ojo: smooth((t - 13.2) / 0.8),
        matiz,
    }
}

fn matiz_de(color: Color) -> f32 {
    let (h, s, _) = a_hsv(color);
    if s < 0.2 {
        0.76
    } else {
        h
    }
}

fn dibujar_despertar(ctx: &mut Context, lienzo: &mut Canvas, tiempo: f32, color_personaje: Color) -> GameResult {
    let formas = geometria_despertar(tiempo, color_personaje);
    let mut malla = MeshBuilder::new();
    volcar(&formas, &mut malla)?;
    lienzo.draw(&Mesh::from_data(ctx, malla.build()), DrawParam::new());
    Ok(())
}

/// Todas las formas del fotograma, en orden de pintado (de atrás adelante).
fn geometria_despertar(tiempo: f32, color_personaje: Color) -> Vec<Forma> {
    let f = fase_en(tiempo, matiz_de(color_personaje));
    let (w, h) = (ANCHO as f32, ALTO as f32);
    let centro_lente = Vec2::new(w * 0.5, h * 0.46);
    let mut v: Vec<Forma> = Vec::with_capacity(9000);

    fondo_base(&mut v, &f, w, h);
    cielo_impresionista(&mut v, &f, w, h, centro_lente, 1.0);
    lente(&mut v, &f, centro_lente, 290.0, f.sueno, f.matiz, 0.6 + 0.4 * f.sueno, plegado_sueno(tiempo));
    sol(&mut v, &f);
    cuarto(&mut v, &f, color_personaje);
    personaje_sueno(&mut v, &f, color_personaje, w, h);
    vineta(&mut v, &f, w, h);
    v
}

// ===========================================================================
// Fondo: base + pinceladas
// ===========================================================================

fn fondo_base(v: &mut Vec<Forma>, f: &Fase, w: f32, h: f32) {
    let noche_arriba = Color::from_rgb(6, 5, 20);
    let noche_abajo = Color::from_rgb(26, 12, 52);
    let lila = Color::from_rgb(96, 92, 160);
    let rosa = Color::from_rgb(218, 142, 164);
    let oro = Color::from_rgb(248, 198, 124);
    let bandas = 12;
    for i in 0..bandas {
        let u = (i as f32 + 0.5) / bandas as f32;
        let noche = mezcla_c(noche_arriba, noche_abajo, u);
        let dia = if u < 0.5 {
            mezcla_c(lila, rosa, u / 0.5)
        } else {
            mezcla_c(rosa, oro, (u - 0.5) / 0.5)
        };
        let y0 = h * i as f32 / bandas as f32;
        v.push(rect_esq(0.0, y0, w, h / bandas as f32 + 1.0, mezcla_c(noche, dia, f.alba)));
    }
}

/// Parámetros de una capa de pinceladas.
struct Pinceladas {
    celda: f32,
    largo: f32,
    ancho: f32,
    opacidad: f32,
    semilla: u32,
}

/// Campo de pinceladas: una por celda, con la posición, el ángulo y el color
/// ligeramente alterados. `flujo` da la dirección del trazo en cada punto y
/// `color` el color (según la posición y un azar propio de la pincelada).
#[allow(clippy::too_many_arguments)]
fn capa_pinceladas(
    v: &mut Vec<Forma>,
    p: &Pinceladas,
    area: (f32, f32, f32, f32),
    excluir: Option<(f32, f32, f32, f32)>,
    t: f32,
    flujo: &dyn Fn(Vec2) -> f32,
    color: &dyn Fn(Vec2, f32) -> Color,
) {
    let (x0, y0, x1, y1) = area;
    let cols = ((x1 - x0) / p.celda).ceil() as i32;
    let filas = ((y1 - y0) / p.celda).ceil() as i32;
    for j in 0..filas {
        for i in 0..cols {
            let a1 = hash2(i, j, p.semilla);
            let a2 = hash2(i, j, p.semilla ^ 0x51);
            let a3 = hash2(i, j, p.semilla ^ 0xA7);
            let mut pos = Vec2::new(
                x0 + (i as f32 + 0.5 + (a1 - 0.5) * 0.9) * p.celda,
                y0 + (j as f32 + 0.5 + (a2 - 0.5) * 0.9) * p.celda,
            );
            if let Some((ex, ey, ew, eh)) = excluir {
                if pos.x > ex && pos.x < ex + ew && pos.y > ey && pos.y < ey + eh {
                    continue;
                }
            }
            let ang = flujo(pos) + (a3 - 0.5) * 0.55;
            let latido = 0.85 + 0.3 * (t * 1.6 + a1 * 9.0).sin();
            pos += Vec2::new(ang.cos(), ang.sin()) * (t * 0.9 + a2 * 6.0).sin() * p.celda * 0.18;
            let mut c = color(pos, a3);
            c.a *= p.opacidad * (0.8 + 0.2 * (t * 1.3 + a2 * 7.0).sin());
            v.push(pincelada(pos, p.largo * latido, p.ancho * (0.8 + 0.4 * a1), ang, c));
        }
    }
}

/// Cielo tipo "Noche estrellada" que se vuelve amanecer: remolinos de
/// pinceladas alrededor de `centro` y unas pocas estrellas con halo.
fn cielo_impresionista(v: &mut Vec<Forma>, f: &Fase, w: f32, h: f32, centro: Vec2, fuerza: f32) {
    let t = f.t;
    let flujo = move |p: Vec2| {
        let d = p - centro;
        let ang = d.y.atan2(d.x);
        let r = (d.x * d.x + d.y * d.y).sqrt();
        ang + PI / 2.0 + 0.9 * (r * 0.012 - t * 0.35).sin() + 0.5 * (p.x * 0.011 + t * 0.2).sin() * (p.y * 0.009).cos()
    };
    let color = |p: Vec2, a: f32| color_cielo(p, a, f, h);
    let capas = [
        Pinceladas { celda: 40.0, largo: 64.0, ancho: 20.0, opacidad: 0.80, semilla: 11 },
        Pinceladas { celda: 28.0, largo: 42.0, ancho: 13.0, opacidad: 0.75, semilla: 23 },
        Pinceladas { celda: 20.0, largo: 28.0, ancho: 8.0, opacidad: 0.70, semilla: 37 },
    ];
    for c in &capas {
        let cap = Pinceladas { opacidad: c.opacidad * fuerza, ..*c };
        capa_pinceladas(v, &cap, (-20.0, -20.0, w + 20.0, h + 20.0), None, t, &flujo, &color);
    }
    // Estrellas: desaparecen con el amanecer.
    let brillo = 1.0 - f.alba;
    if brillo > 0.01 {
        for (i, (x, y, r)) in [
            (88.0, 84.0, 34.0),
            (716.0, 70.0, 28.0),
            (52.0, 330.0, 24.0),
            (748.0, 352.0, 30.0),
            (112.0, 540.0, 26.0),
            (700.0, 540.0, 32.0),
        ]
        .into_iter()
        .enumerate()
        {
            estrella(v, Vec2::new(x * w / 800.0, y * h / 600.0), r, t + i as f32 * 1.3, brillo * fuerza);
        }
    }
}

fn color_cielo(p: Vec2, azar: f32, f: &Fase, alto: f32) -> Color {
    let v = (p.y / alto).clamp(0.0, 1.0);
    let (hn, sn, vn) = if azar < 0.40 {
        (f.matiz, 0.70, 0.58)
    } else if azar < 0.65 {
        (0.62, 0.75, 0.62)
    } else if azar < 0.82 {
        (0.85, 0.65, 0.60)
    } else if azar < 0.93 {
        (0.50, 0.60, 0.58)
    } else {
        (0.12, 0.55, 0.95)
    };
    let brillo = 0.75 + 0.5 * (azar * 7.3).fract();
    let noche = hsv(hn, sn, (vn * brillo).min(1.0), 1.0);
    let (hd, sd) = if v < 0.35 {
        if azar < 0.5 { (0.72, 0.35) } else { (0.53, 0.38) }
    } else if v < 0.65 {
        if azar < 0.5 { (0.96, 0.42) } else { (0.04, 0.45) }
    } else if azar < 0.5 {
        (0.11, 0.55)
    } else {
        (0.07, 0.58)
    };
    let dia = hsv(hd, sd, 0.82 + 0.18 * (azar * 5.3).fract(), 1.0);
    mezcla_c(noche, dia, f.alba)
}

/// Estrella con halo de pinceladas en anillos que giran.
fn estrella(v: &mut Vec<Forma>, c: Vec2, radio: f32, t: f32, alfa_g: f32) {
    let titileo = 0.75 + 0.25 * (t * 2.1).sin();
    for (anillo_i, (r, n)) in [(radio * 0.55, 8), (radio * 0.95, 12), (radio * 1.45, 16)].into_iter().enumerate() {
        let sentido = if anillo_i % 2 == 0 { 1.0 } else { -1.0 };
        for k in 0..n {
            let ang = k as f32 / n as f32 * TAU + sentido * t * 0.25;
            let p = c + Vec2::new(ang.cos(), ang.sin()) * r;
            let tono_h = 0.12 - 0.02 * anillo_i as f32;
            let col = hsv(tono_h, 0.55 - 0.12 * anillo_i as f32, 1.0, (0.85 - 0.2 * anillo_i as f32) * titileo * alfa_g);
            v.push(pincelada(p, radio * 0.42, radio * 0.17, ang + PI / 2.0, col));
        }
    }
    let nucleo = Color::new(1.0, 0.95, 0.7, titileo * alfa_g);
    v.push(rect_rot(c, radio * 0.36, radio * 0.36, PI / 4.0, nucleo));
    v.push(rect_rot(c, radio * 0.18, radio * 0.18, PI / 4.0, Color::new(1.0, 1.0, 0.95, titileo * alfa_g)));
}

// ===========================================================================
// Caleidoscopio
// ===========================================================================

/// Número de copias, giro global y ángulo de la ventana en el sueño: el
/// caleidoscopio se aquieta a medida que el personaje se disuelve.
fn plegado_sueno(t: f32) -> (usize, f32, f32) {
    let n = if t < 2.6 {
        12
    } else if t < 4.2 {
        8
    } else if t < 5.8 {
        6
    } else {
        4
    };
    let giro = 0.9 * (0.35 * t).sin() + 0.25 * t * (1.0 - 0.7 * smooth((t - 3.0) / 3.0));
    let ventana = 0.9 * (0.7 * t).sin() + 0.4 * (1.9 * t + 1.0).sin();
    (n, giro, ventana)
}

/// Lente circular con el fondo plegado en espejo. `alfa_g` lo desvanece.
fn lente(v: &mut Vec<Forma>, f: &Fase, centro: Vec2, radio: f32, alfa_g: f32, matiz: f32, vivo: f32, plegado: (usize, f32, f32)) {
    if alfa_g < 0.01 {
        return;
    }
    let (n, giro, ventana) = plegado;
    let t = f.t;
    v.push(circulo(centro, radio + 4.0, hsv(matiz, 0.55, 0.08, 0.86 * alfa_g), SEG_CIRC));

    let escena = escena_caleidoscopio(t, matiz, radio, vivo);
    let zeta = TAU / n as f32;
    plegar(&escena, n, ventana - zeta / 2.0, giro, alfa_g, centro, v);

    // Viñeta interior y marco de bloques que giran.
    for i in 0..6 {
        let u = i as f32 / 6.0;
        v.extend(anillo(
            centro,
            radio - 30.0 + 5.0 * i as f32,
            radio - 25.0 + 5.0 * i as f32,
            Color::new(0.0, 0.0, 0.02, (0.05 + 0.22 * u * u) * alfa_g),
            SEG_CIRC,
        ));
    }
    v.extend(anillo(centro, radio - 2.0, radio + 3.0, hsv(matiz, 0.5, 0.35, alfa_g), SEG_CIRC));
    let bloques = 44;
    for i in 0..bloques {
        let ang = i as f32 / bloques as f32 * TAU - t * 0.25;
        let latido = 0.5 + 0.5 * (t * 3.0 + i as f32 * 0.7).sin();
        let lado = 4.0 + 4.0 * latido;
        let c = centro + Vec2::new(ang.cos(), ang.sin()) * (radio + 7.0);
        let color = hsv(matiz + 0.55 * (i % 2) as f32 + 0.1 * latido, 0.7, 0.55 + 0.4 * latido, 0.9 * alfa_g);
        v.push(rect_rot(c, lado, lado, ang + t, color));
    }
}

/// La materia que el caleidoscopio multiplica: ondas, pétalos, anillos de
/// cuentas y figuras flotantes (muchas son ojos). Coordenadas centradas en 0.
fn escena_caleidoscopio(t: f32, matiz: f32, radio: f32, vivo: f32) -> Vec<Forma> {
    let k = radio / 296.0;
    let mut s: Vec<Forma> = Vec::with_capacity(260);
    let tf = t;

    for i in 0..3 {
        let fase = (t * 0.22 + i as f32 / 3.0).fract();
        let r = (40.0 + fase * 260.0) * k;
        let c = hsv(matiz + 0.5 + 0.04 * i as f32, 0.65, 0.95, 0.30 * (1.0 - fase) * (0.5 + 0.5 * vivo));
        s.extend(anillo(Vec2::ZERO, r, r + (3.0 + 5.0 * vivo) * k, c, SEG_CIRC));
    }

    for i in 0..10 {
        let fi = i as f32;
        let sentido = if i % 2 == 0 { 1.0 } else { -0.7 };
        let ang = fi * TAU / 10.0 + tf * 0.09 * sentido;
        let largo = (250.0 + 40.0 * (t * 0.8 + fi).sin()) * k;
        let ancho = (36.0 + 12.0 * (t * 1.3 + fi * 1.7).sin()) * k;
        let dir = Vec2::new(ang.cos(), ang.sin());
        let nor = Vec2::new(-dir.y, dir.x);
        let acento = ACENTOS[i % 3];
        s.push(Forma {
            puntos: vec![dir * 24.0 * k, dir * (largo * 0.38) + nor * ancho, dir * largo, dir * (largo * 0.38) - nor * ancho],
            color: hsv(matiz + acento + 0.03 * (t * 0.4 + fi).sin(), 0.80, 0.85, 0.42),
        });
        s.push(Forma {
            puntos: vec![
                dir * 30.0 * k,
                dir * (largo * 0.38) + nor * (ancho * 0.18),
                dir * (largo * 0.86),
                dir * (largo * 0.38) - nor * (ancho * 0.18),
            ],
            color: hsv(matiz + acento + 0.5, 0.45, 1.0, 0.28),
        });
    }

    for (j, (r, cuentas)) in [(96.0_f32, 10), (150.0, 14), (206.0, 18), (262.0, 22)].into_iter().enumerate() {
        let sentido = if j % 2 == 0 { 1.0 } else { -1.0 };
        for c in 0..cuentas {
            let ang = c as f32 / cuentas as f32 * TAU + sentido * tf * (0.35 - 0.05 * j as f32);
            let latido = 0.5 + 0.5 * (t * 3.0 + c as f32 * 0.9 + j as f32).sin();
            let lado = (5.0 + 4.0 * latido) * k;
            let p = Vec2::new(ang.cos(), ang.sin()) * (r + 5.0 * (t * 1.1 + c as f32).sin()) * k;
            let color = hsv(matiz + ACENTOS[(c + j) % 5], 0.7, 1.0, 0.55 + 0.4 * latido);
            s.push(rect_rot(p, lado, lado, ang + PI / 4.0, color));
        }
    }

    for i in 0..110_u32 {
        let h = |n: u32| hash(i.wrapping_mul(7919).wrapping_add(n));
        let tipo = match i % 6 {
            0 | 3 => 2,
            1 => 0,
            2 => 1,
            4 => 3,
            _ => 4,
        };
        let tam = if tipo == 2 { 16.0 + h(1) * 16.0 } else { 10.0 + h(1) * 26.0 } * k;
        let signo = if h(2) < 0.5 { -1.0 } else { 1.0 };
        let omega = signo * (0.10 + h(3) * 0.45);
        let ang = h(4) * TAU + omega * tf;
        let radio_i = (40.0 + h(5).sqrt() * 250.0 + (6.0 + h(6) * 26.0) * (h(7) * TAU + t * 1.3).sin()) * k;
        let c = Vec2::new(ang.cos(), ang.sin()) * radio_i;
        let fase = h(7) * TAU;
        let giro = fase + tf * omega * 2.0;
        let color = hsv(
            matiz + ACENTOS[(h(8) * 4.99) as usize] + 0.03 * (t * 0.6 + fase).sin(),
            0.6 + h(9) * 0.4,
            0.85 + h(10) * 0.15,
            0.75 + h(11) * 0.25,
        );
        let tam = tam * (1.0 + 0.18 * (t * 2.2 + fase).sin());
        match tipo {
            0 => s.push(rect_rot(c, tam, tam, giro, color)),
            1 => s.push(rect_rot(c, tam, tam, giro + PI / 4.0, color)),
            2 => {
                let mira = Vec2::new((t * 1.4 + fase).sin(), (t * 1.1 + fase * 2.0).cos());
                let desv = rotar(mira * (tam * 0.12), giro);
                s.push(rect_rot(c, tam * 1.9, tam * 1.2, giro, tono(color, 0.15)));
                s.push(rect_rot(c, tam * 1.7, tam * 1.0, giro, Color::new(0.96, 0.96, 0.92, 0.95)));
                s.push(rect_rot(c + desv, tam * 0.75, tam * 0.75, giro, color));
                s.push(rect_rot(c + desv, tam * 0.34, tam * 0.34, giro, Color::new(0.03, 0.0, 0.05, 1.0)));
            }
            3 => {
                let g = tam * 0.28;
                for (dx, dy, ww, hh) in [(0.0, -tam / 2.0, tam, g), (0.0, tam / 2.0, tam, g), (-tam / 2.0, 0.0, g, tam), (tam / 2.0, 0.0, g, tam)] {
                    s.push(rect_rot(c + rotar(Vec2::new(dx, dy), giro), ww, hh, giro, color));
                }
            }
            _ => {
                s.push(rect_rot(c, tam * 1.4, tam * 0.4, giro, color));
                s.push(rect_rot(c, tam * 0.4, tam * 1.4, giro, color));
            }
        }
    }
    s
}

/// Recorta cada forma contra la cuña `[a, a + TAU/n]` y la repite `n` veces
/// (las pares giran, las impares se reflejan para que las costuras encajen).
fn plegar(escena: &[Forma], n: usize, a: f32, giro: f32, alfa_g: f32, centro: Vec2, salida: &mut Vec<Forma>) {
    let zeta = TAU / n as f32;
    let d0 = Vec2::new(a.cos(), a.sin());
    let d1 = Vec2::new((a + zeta).cos(), (a + zeta).sin());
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
        let color = con_alfa(forma.color, alfa_g);
        for &(reflejo, co, si) in &mapas {
            let puntos = dentro
                .iter()
                .map(|p| {
                    centro
                        + if reflejo {
                            Vec2::new(co * p.x + si * p.y, si * p.x - co * p.y)
                        } else {
                            Vec2::new(co * p.x - si * p.y, si * p.x + co * p.y)
                        }
                })
                .collect();
            salida.push(Forma { puntos, color });
        }
    }
}

/// Sol-mandala de la ventana: un caleidoscopio pequeño y cálido.
fn sol(v: &mut Vec<Forma>, f: &Fase) {
    if f.cuarto < 0.01 {
        return;
    }
    let c = Vec2::new(610.0, 180.0);
    let a = f.cuarto;
    for (r, al) in [(150.0, 0.10), (112.0, 0.14), (80.0, 0.20)] {
        v.push(circulo(c, r, Color::new(1.0, 0.82, 0.5, al * a), SEG_CIRC));
    }
    let mut escena = escena_caleidoscopio(f.t * 0.6, 0.10, 110.0, 0.8);
    for forma in &mut escena {
        for p in &mut forma.puntos {
            *p *= 0.9;
        }
    }
    plegar(&escena, 12, 0.0, f.t * 0.12, a, c, v);
    v.push(circulo(c, 30.0, Color::new(1.0, 0.93, 0.66, a), 32));
    v.push(circulo(c, 20.0, Color::new(1.0, 0.99, 0.9, a), 32));
}

// ===========================================================================
// Personaje pixel-art (mismo humanoide de player.rs, sobre una rejilla de 2 px)
// ===========================================================================

const GX0: f32 = -60.0;
const GY0: f32 = -72.0;
const GNX: usize = 60;
const GNY: usize = 64;

/// Rejilla de celdas de 2 px de juego (1 celda = 6 px de pantalla con `ESC`).
struct Rejilla {
    celdas: Vec<Option<Color>>,
}

impl Rejilla {
    fn nueva() -> Self {
        Self { celdas: vec![None; GNX * GNY] }
    }

    fn get(&self, cx: usize, cy: usize) -> Option<Color> {
        self.celdas[cy * GNX + cx]
    }

    /// Pinta un rectángulo en coordenadas de juego, ajustado a la rejilla.
    fn rect(&mut self, x: f32, y: f32, ancho: f32, alto: f32, c: Color) {
        let c0 = ((x - GX0) / 2.0).round() as i32;
        let c1 = (((x + ancho - GX0) / 2.0).round() as i32).max(c0 + 1);
        let r0 = ((y - GY0) / 2.0).round() as i32;
        let r1 = (((y + alto - GY0) / 2.0).round() as i32).max(r0 + 1);
        for r in r0.max(0)..r1.min(GNY as i32) {
            for k in c0.max(0)..c1.min(GNX as i32) {
                self.celdas[r as usize * GNX + k as usize] = Some(c);
            }
        }
    }

    /// Bloque con contorno de 1 celda, como `bloque` de `player.rs`.
    fn bloque(&mut self, x: f32, y: f32, ancho: f32, alto: f32, c: Color, contorno: Color) {
        self.rect(x - 2.0, y - 2.0, ancho + 4.0, alto + 4.0, contorno);
        self.rect(x, y, ancho, alto, c);
    }
}

#[derive(Clone, Copy)]
struct Pose {
    t: f32,
    /// Brazos levantados a los lados de la cabeza.
    alzar: f32,
    /// Manos tapando la cara.
    cubrir: f32,
    temblor: f32,
    /// Párpados de los ojos de las manos.
    manos_cerradas: f32,
    /// Párpados de los ojos de la cara.
    cara_cerrada: f32,
    sonrisa: f32,
    /// 0 = quieto, 1 = andando en el sitio.
    paso: f32,
    /// Si es `Some`, las pupilas miran a esa dirección (-1..1).
    mirada: Option<Vec2>,
}

fn pose_sueno(t: f32) -> Pose {
    Pose {
        t,
        cubrir: 1.0 - smooth((t - 1.8) / 1.0),
        alzar: 1.0 - smooth((t - 2.5) / 1.2),
        temblor: 0.9 * (1.0 - smooth((t - 1.4) / 1.2)),
        manos_cerradas: smooth((t - 2.0) / 0.6),
        cara_cerrada: smooth((t - 2.3) / 0.5),
        sonrisa: smooth((t - 2.6) / 0.6),
        paso: 0.9 * (1.0 - smooth((t - 2.0) / 1.0)),
        mirada: None,
    }
}

/// Dibuja el personaje en la rejilla. Coordenadas locales: origen en el
/// centro del cuerpo, `y` negativa hacia arriba.
fn construir_personaje(g: &mut Rejilla, p: &Pose, base: Color, semilla: u32) {
    let t = p.t;
    let claro = tono(base, 1.45);
    let brillo = tono(base, 1.75);
    let oscuro = tono(base, 0.62);
    let muy_oscuro = tono(base, 0.35);
    let contorno = tono(base, 0.16);
    let blanco = Color::from_rgb(245, 245, 245);

    let paso = (t * (9.0 + 6.0 * p.temblor)).sin() * p.paso;
    let bob = (paso.abs() * 3.0).round();
    let agachado = 0.35 * p.cubrir;
    let alto_pierna = (24.0 - 12.0 * agachado).round();
    let alto_torso = (26.0 - 8.0 * agachado).round();
    let lado_cabeza = (26.0 - 4.0 * agachado).round();
    let base_y = 35.0 - bob;

    // Piernas
    let pierna_y = base_y - alto_pierna;
    let desfase = (paso * 2.0).round();
    for (lado, elevar) in [(-1.0_f32, paso.max(0.0) * 8.0), (1.0, (-paso).max(0.0) * 8.0)] {
        let alto = (alto_pierna - elevar).max(4.0).round();
        let x = if lado < 0.0 { -12.0 - desfase } else { 3.0 + desfase };
        g.bloque(x, pierna_y, 9.0, alto, oscuro, contorno);
        g.bloque(x - 1.0, pierna_y + alto - 4.0, 13.0, 4.0, muy_oscuro, contorno);
    }

    // Torso
    let torso_y = pierna_y - alto_torso;
    g.bloque(-14.0, torso_y, 28.0, alto_torso, base, contorno);
    g.rect(10.0, torso_y, 4.0, alto_torso, oscuro);
    g.rect(-14.0, torso_y + alto_torso - 4.0, 28.0, 4.0, muy_oscuro);
    g.rect(0.0, torso_y + alto_torso - 4.0, 4.0, 4.0, claro);

    // Cabeza y pelo
    let cabeza_y = torso_y - lado_cabeza;
    let centro_cabeza_y = cabeza_y + lado_cabeza / 2.0;
    g.bloque(-lado_cabeza / 2.0, cabeza_y, lado_cabeza, lado_cabeza, claro, contorno);
    g.rect(-lado_cabeza / 2.0 + 4.0, cabeza_y + 4.0, 8.0, 4.0, brillo);
    let erizado = (p.temblor * 3.0).floor();
    for (indice, (desp, alto)) in [(-8.0_f32, 4.0_f32), (0.0, 8.0), (8.0, 4.0)].iter().enumerate() {
        let extra = erizado * 4.0 * if indice == 1 { 1.0 } else { 0.5 };
        let niveles = ((alto + extra) / 4.0).floor().max(1.0) as i32;
        for nivel in 0..niveles {
            let ladeo = ((t * 14.0 + indice as f32).sin() * p.temblor * nivel as f32 * 0.8).round();
            g.rect(desp - 2.0 + ladeo * 2.0, cabeza_y - (nivel as f32 + 1.0) * 4.0, 4.0, 4.0, contorno);
        }
    }

    // Cara: se ve cuando las manos no la tapan.
    let sac = {
        let q = (t * 10.0) as i32;
        Vec2::new(
            (ruido(q, semilla ^ 11) * (0.4 + p.temblor) * 2.0).round(),
            (ruido(q + 31, semilla ^ 11) * (0.4 + p.temblor) * 2.0).round(),
        )
    };
    let tam_ojo = if p.alzar > 0.2 && p.cara_cerrada < 0.5 { 12.0 } else { 8.0 };
    let ojo_y = cabeza_y + lado_cabeza * 0.40;
    let guino = onda_parpadeo(t, 0.0, 2.6, 0.2) * (1.0 - p.alzar);
    let desv = p.mirada.map(|m| Vec2::new((m.x * 2.0).round(), (m.y * 2.0).round())).unwrap_or(sac);
    for lado in [-1.0_f32, 1.0] {
        let x = lado * lado_cabeza * 0.34;
        let ex = x - tam_ojo / 2.0;
        if p.cara_cerrada > 0.5 || guino > 0.5 {
            // Ojo cerrado: línea con pestañas hacia abajo.
            g.rect(ex, ojo_y + 4.0, tam_ojo, 2.0, contorno);
            g.rect(ex, ojo_y + 6.0, 2.0, 2.0, contorno);
            g.rect(ex + tam_ojo - 2.0, ojo_y + 6.0, 2.0, 2.0, contorno);
            continue;
        }
        g.rect(ex, ojo_y, tam_ojo, tam_ojo, blanco);
        let px = (tam_ojo - 4.0) / 2.0 + desv.x;
        let py = (tam_ojo - 4.0) / 2.0 + desv.y;
        g.rect(ex + px, ojo_y + py, 4.0, 4.0, contorno);
    }
    let boca_y = cabeza_y + lado_cabeza * 0.81;
    if p.sonrisa > 0.5 {
        g.rect(-6.0, boca_y, 12.0, 2.0, contorno);
        g.rect(-8.0, boca_y - 2.0, 2.0, 2.0, contorno);
        g.rect(6.0, boca_y - 2.0, 2.0, 2.0, contorno);
    } else if p.alzar > 0.25 {
        let abierta = 8.0 + 4.0 * p.temblor * (0.5 + 0.5 * (t * 17.0).sin().abs());
        g.rect(-abierta / 2.0, boca_y - 2.0, abierta, abierta * 0.75, contorno);
    } else {
        g.rect(-6.0, boca_y, 12.0, 4.0, contorno);
        g.rect(-6.0, boca_y - 4.0, 4.0, 4.0, contorno);
        g.rect(2.0, boca_y - 4.0, 4.0, 4.0, contorno);
    }

    // Brazos (caminos de celdas) y manos con ojo.
    let mut manos = [Vec2::ZERO; 2];
    for (indice, lado) in [-1.0_f32, 1.0].into_iter().enumerate() {
        let hombro = Vec2::new(lado * 18.0, torso_y + 6.0);
        let reposo = Vec2::new(lado * 22.0, torso_y + 22.0);
        let abierto = Vec2::new(lado * 36.0, centro_cabeza_y - 10.0);
        let cubierto = Vec2::new(lado * 9.0, centro_cabeza_y + 3.0);
        let mut mano = lerp2(lerp2(reposo, abierto, p.alzar), cubierto, p.cubrir);
        let fase = indice as f32 * 1.9;
        let nervios = 1.0 - 0.8 * p.cubrir;
        mano += Vec2::new(
            (t * 5.0 + fase).sin() * 3.0 * p.alzar * nervios,
            (t * 4.3 + fase).cos() * 2.0 * p.alzar * nervios,
        );
        mano += Vec2::new((t * 40.0 + fase).sin(), (t * 33.0 + fase).cos()) * 0.9 * p.temblor * p.cubrir;
        manos[indice] = mano;

        let flexion = 2.0 + 10.0 * p.alzar.max(p.cubrir);
        let d = mano - hombro;
        let mut nor = Vec2::new(-d.y, d.x);
        nor /= (nor.x * nor.x + nor.y * nor.y).sqrt().max(0.001);
        if nor.x * lado < 0.0 {
            nor = -nor;
        }
        let codo = (hombro + mano) / 2.0 + nor * flexion;
        brazo(g, &[hombro, codo, mano], claro, contorno);
    }
    for (indice, lado) in [-1.0_f32, 1.0].into_iter().enumerate() {
        mano_con_ojo(g, manos[indice], lado, indice as f32, p, semilla, [claro, oscuro, contorno, blanco]);
    }
}

/// Brazo: bloques de 8x8 a lo largo de la polilínea, primero el contorno.
fn brazo(g: &mut Rejilla, camino: &[Vec2], claro: Color, contorno: Color) {
    let mut puntos: Vec<Vec2> = Vec::new();
    for par in camino.windows(2) {
        let d = par[1] - par[0];
        let largo = (d.x * d.x + d.y * d.y).sqrt();
        let pasos = largo.ceil().max(1.0) as i32;
        for i in 0..=pasos {
            puntos.push(par[0] + d * (i as f32 / pasos as f32));
        }
    }
    for q in &puntos {
        g.rect(q.x - 6.0, q.y - 6.0, 12.0, 12.0, contorno);
    }
    for q in &puntos {
        g.rect(q.x - 4.0, q.y - 4.0, 8.0, 8.0, claro);
    }
}

/// Mano con dedos, pulgar y un ojo en la palma (como en la animación del
/// caleidoscopio): párpado, iris, pupila y brillo.
fn mano_con_ojo(g: &mut Rejilla, c: Vec2, lado: f32, idx: f32, p: &Pose, semilla: u32, colores: [Color; 4]) {
    let [claro, oscuro, contorno, blanco] = colores;
    let t = p.t;
    let (ancho, alto) = (18.0, 22.0);
    let (x0, y0) = (c.x - ancho / 2.0, c.y - alto / 2.0);
    let abanico = 1.0 - 0.6 * p.cubrir;
    for j in 0..4 {
        let fj = j as f32;
        let largo = 8.0 + if j == 1 || j == 2 { 4.0 } else { 0.0 } + (t * 6.0 + fj + idx).sin().round() * p.temblor;
        let dx = x0 + fj * 5.0 - 1.0 + (fj - 1.5) * 1.5 * abanico;
        g.bloque(dx, y0 - largo, 4.0, largo + 2.0, claro, contorno);
    }
    let pulgar_x = if lado < 0.0 { x0 - 6.0 } else { x0 + ancho + 2.0 };
    g.bloque(pulgar_x, c.y - 2.0, 4.0, 10.0, claro, contorno);
    g.bloque(x0, y0, ancho, alto, claro, contorno);
    g.rect(x0 + ancho - 4.0, y0, 4.0, alto, oscuro);
    g.rect(x0, y0 + alto - 4.0, ancho, 4.0, oscuro);

    let socket = 14.0;
    let (ex, ey) = (c.x - socket / 2.0, c.y - socket / 2.0 - 1.0);
    g.bloque(ex, ey, socket, socket, blanco, contorno);

    let mirada = if let Some(m) = p.mirada {
        m * 3.0
    } else {
        let busca = Vec2::new((t * 1.7 + idx * 2.3).sin() * (t * 0.9 + idx).cos(), (t * 1.3 + idx * 1.1).sin() * 0.6) * 2.5;
        let q = (t * 9.0) as i32;
        let sacada = Vec2::new(
            ruido(q + idx as i32 * 13, semilla ^ 77),
            ruido(q + idx as i32 * 29 + 5, semilla ^ 77),
        ) * (0.5 + 1.2 * p.temblor);
        lerp2(busca, sacada, p.cubrir)
    };
    let mirada = Vec2::new(mirada.x.round(), mirada.y.round());
    let (cx, cy) = (c.x, c.y - 1.0);
    let iris = 8.0;
    let dilatada = 4.0 + 2.0 * p.temblor * p.cubrir;
    g.rect(cx - iris / 2.0 + mirada.x, cy - iris / 2.0 + mirada.y, iris, iris, Color::from_rgb(214, 150, 40));
    g.rect(cx - dilatada / 2.0 + mirada.x, cy - dilatada / 2.0 + mirada.y, dilatada, dilatada, Color::from_rgb(20, 8, 24));
    g.rect(cx - iris / 2.0 + mirada.x + 1.0, cy - iris / 2.0 + mirada.y + 1.0, 2.0, 2.0, Color::WHITE);

    // Párpado: parpadeo independiente en cada mano y cierre al relajarse.
    let cierre = onda_parpadeo(t, idx * 0.83, 2.3, 0.22).max(p.manos_cerradas);
    if cierre > 0.05 {
        let tapa = (socket * cierre).round();
        g.rect(ex - 1.0, ey - 1.0, socket + 2.0, tapa + 1.0, oscuro);
        if cierre > 0.9 {
            g.rect(ex - 1.0, ey + socket / 2.0 - 2.0, socket + 2.0, 2.0, contorno);
            g.rect(ex - 1.0, ey + socket / 2.0, 2.0, 2.0, contorno);
            g.rect(ex + socket - 1.0, ey + socket / 2.0, 2.0, 2.0, contorno);
        } else {
            g.rect(ex - 1.0, ey + tapa - 1.0, socket + 2.0, 2.0, contorno);
        }
    }
}

/// Vuelca la rejilla como rectángulos (fundiendo celdas contiguas del mismo color).
fn dibujar_rejilla(v: &mut Vec<Forma>, g: &Rejilla, origen: Vec2, escala: f32, espejo: bool, alfa_g: f32) {
    let celda = 2.0 * escala;
    for cy in 0..GNY {
        let mut cx = 0;
        while cx < GNX {
            if let Some(c) = g.get(cx, cy) {
                let mut fin = cx + 1;
                while fin < GNX && g.get(fin, cy) == Some(c) {
                    fin += 1;
                }
                let x = if espejo {
                    origen.x - (GX0 + fin as f32 * 2.0) * escala
                } else {
                    origen.x + (GX0 + cx as f32 * 2.0) * escala
                };
                let y = origen.y + (GY0 + cy as f32 * 2.0) * escala;
                v.push(rect_esq(x, y, (fin - cx) as f32 * celda, celda, con_alfa(c, alfa_g)));
                cx = fin;
            } else {
                cx += 1;
            }
        }
    }
}

/// El personaje del sueño: aparece como píxeles, se tapa la cara con las
/// manos-ojo, las baja y se disuelve en pinceladas doradas que suben.
fn personaje_sueno(v: &mut Vec<Forma>, f: &Fase, color: Color, w: f32, h: f32) {
    let t = f.t;
    if t > 9.0 {
        return;
    }
    let pose = pose_sueno(t);
    let mut g = Rejilla::nueva();
    construir_personaje(&mut g, &pose, color, 7);
    let origen = Vec2::new(w * 0.5, h * 0.5 + 9.0 * ESC);
    let celda = 2.0 * ESC;
    let aparece = smooth(t / 0.9);

    for cy in 0..GNY {
        let mut cx = 0;
        while cx < GNX {
            let Some(c) = g.get(cx, cy) else {
                cx += 1;
                continue;
            };
            let hs = hash2(cx as i32, cy as i32, 3);
            // De arriba abajo: la cabeza se va primero.
            let fila = ((cy as f32 - 8.0) / 46.0).clamp(0.0, 1.0);
            let libera = 3.1 + 2.6 * fila + 0.7 * hs;
            let dt = t - libera;
            let visible = hs < aparece || t > 0.9;
            if !visible {
                cx += 1;
                continue;
            }
            let x = origen.x + (GX0 + cx as f32 * 2.0) * ESC;
            let y = origen.y + (GY0 + cy as f32 * 2.0) * ESC;
            if dt <= 0.0 {
                // Celdas que siguen en su sitio: se funden en tiras.
                let mut fin = cx + 1;
                while fin < GNX && g.get(fin, cy) == Some(c) && {
                    let hs2 = hash2(fin as i32, cy as i32, 3);
                    t - (3.1 + 2.6 * fila + 0.7 * hs2) <= 0.0 && (hs2 < aparece || t > 0.9)
                } {
                    fin += 1;
                }
                v.push(rect_esq(x, y, (fin - cx) as f32 * celda, celda, c));
                cx = fin;
            } else {
                let vida = dt / 2.7;
                if vida < 1.0 {
                    let centro = Vec2::new(x + celda / 2.0, y + celda / 2.0);
                    let sube = dt * (30.0 + hs * 50.0);
                    let desvio = (hs - 0.5) * 24.0 * dt + (dt * 3.0 + hs * 6.0).sin() * 8.0 * dt.min(1.5);
                    let pos = centro + Vec2::new(desvio, -sube);
                    let ang = -PI / 2.0 + (dt * 2.0 + hs * 6.0).sin() * 0.8 + hs * 0.5;
                    let dorado = if hs > 0.6 { hsv(0.97, 0.45, 1.0, 1.0) } else { hsv(0.08 + 0.05 * hs, 0.5, 1.0, 1.0) };
                    let mut col = mezcla_c(c, dorado, smooth(dt / 1.0));
                    col.a = (1.0 - vida).clamp(0.0, 1.0);
                    v.push(pincelada(pos, celda + dt * 8.0, (celda - dt * 1.5).max(2.5), ang, col));
                }
                cx += 1;
            }
        }
    }
}

// ===========================================================================
// Habitación (pixel-art + pinceladas)
// ===========================================================================

/// Pintor con transparencia global, para fundir la habitación con el sueño.
struct Capa<'a> {
    v: &'a mut Vec<Forma>,
    a: f32,
}

fn s6(x: f32) -> f32 {
    (x / PX).round() * PX
}

impl Capa<'_> {
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Color) {
        self.v.push(rect_esq(x, y, w, h, con_alfa(c, self.a)));
    }
    /// Rectángulo ajustado a la rejilla de 6 px.
    fn px(&mut self, x: f32, y: f32, w: f32, h: f32, c: Color) {
        let (x0, y0) = (s6(x), s6(y));
        let (x1, y1) = (s6(x + w).max(x0 + PX), s6(y + h).max(y0 + PX));
        self.rect(x0, y0, x1 - x0, y1 - y0, c);
    }
    fn poli(&mut self, pts: Vec<Vec2>, c: Color) {
        self.v.push(Forma { puntos: pts, color: con_alfa(c, self.a) });
    }
}

/// Color de algo "en sombra": silueta indigo antes de que entre la luz.
fn en_sombra(c: Color) -> Color {
    Color::new(c.r * 0.22 + 0.10, c.g * 0.20 + 0.085, c.b * 0.24 + 0.19, 1.0)
}

fn iluminar(c: Color, luz: f32) -> Color {
    mezcla_c(en_sombra(c), c, luz)
}

const VENTANA: (f32, f32, f32, f32) = (520.0, 70.0, 180.0, 220.0);
const SUELO_Y: f32 = 492.0;
const CABEZA: Vec2 = Vec2::new(206.0, 392.0);
const OJO: Vec2 = Vec2::new(222.0, 386.0);

fn cuarto(v: &mut Vec<Forma>, f: &Fase, color_pj: Color) {
    if f.cuarto < 0.001 {
        return;
    }
    let t = f.t;
    let l = f.luz;
    let (w, _h) = (ANCHO as f32, ALTO as f32);
    let (vx, vy, vw, vh) = VENTANA;

    // --- Pared: cuatro rectángulos alrededor de la ventana + pinceladas.
    let pared = iluminar(Color::from_rgb(214, 170, 160), l);
    {
        let mut c = Capa { v, a: f.cuarto };
        c.rect(0.0, 0.0, w, vy, pared);
        c.rect(0.0, vy + vh, w, SUELO_Y - (vy + vh), pared);
        c.rect(0.0, vy, vx, vh, pared);
        c.rect(vx + vw, vy, w - (vx + vw), vh, pared);
    }
    {
        let calida = iluminar(Color::from_rgb(244, 206, 150), l);
        let color = move |_p: Vec2, a: f32| {
            let base = if a > 0.72 { mezcla_c(pared, calida, 0.6) } else { pared };
            tono(base, 0.82 + 0.36 * (a * 3.7).fract())
        };
        let flujo = move |p: Vec2| PI / 2.0 + 0.45 * (p.x * 0.02 + t * 0.5).sin() + 0.3;
        for (celda, largo, ancho, sem) in [(36.0, 56.0, 18.0, 5), (22.0, 30.0, 10.0, 9)] {
            let cap = Pinceladas { celda, largo, ancho, opacidad: 0.8 * f.cuarto, semilla: sem };
            capa_pinceladas(v, &cap, (0.0, 0.0, w, SUELO_Y), Some((vx - 8.0, vy - 8.0, vw + 16.0, vh + 16.0)), t, &flujo, &color);
        }
    }

    // --- Suelo de tablas.
    {
        let mut c = Capa { v, a: f.cuarto };
        let tabla_a = iluminar(Color::from_rgb(158, 104, 84), l);
        let tabla_b = iluminar(Color::from_rgb(134, 86, 72), l);
        let mut y = SUELO_Y;
        let mut i = 0;
        while y < ALTO as f32 {
            c.rect(0.0, y, w, 24.0, if i % 2 == 0 { tabla_a } else { tabla_b });
            c.rect(0.0, y, w, PX / 2.0, tono(tabla_b, 0.7));
            y += 24.0;
            i += 1;
        }
    }
    {
        let tabla = iluminar(Color::from_rgb(170, 116, 90), l);
        let color = move |_p: Vec2, a: f32| tono(tabla, 0.8 + 0.4 * a);
        let flujo = |_p: Vec2| 0.06;
        let cap = Pinceladas { celda: 28.0, largo: 54.0, ancho: 9.0, opacidad: 0.55 * f.cuarto, semilla: 17 };
        capa_pinceladas(v, &cap, (0.0, SUELO_Y, w, ALTO as f32), None, t, &flujo, &color);
    }

    // --- Ventana (marco pixel-art).
    {
        let mut c = Capa { v, a: f.cuarto };
        let madera = iluminar(Color::from_rgb(112, 74, 62), 0.3 + 0.7 * l);
        let borde = tono(madera, 0.6);
        c.rect(vx - 12.0, vy - 12.0, vw + 24.0, 12.0, madera);
        c.rect(vx - 12.0, vy + vh, vw + 24.0, 12.0, madera);
        c.rect(vx - 12.0, vy, 12.0, vh, madera);
        c.rect(vx + vw, vy, 12.0, vh, madera);
        c.rect(vx + vw / 2.0 - 6.0, vy, 12.0, vh, madera);
        c.rect(vx, vy + vh * 0.45 - 6.0, vw, 12.0, madera);
        c.rect(vx - 24.0, vy + vh + 12.0, vw + 48.0, 12.0, borde);
        c.rect(vx - 12.0, vy - 12.0, vw + 24.0, 3.0, tono(madera, 1.3));
    }

    cama(v, f, color_pj);
    haz_de_luz(v, f);
    ojo_final(v, f);
}

fn cama(v: &mut Vec<Forma>, f: &Fase, color_pj: Color) {
    let t = f.t;
    let l = f.luz;
    let mut c = Capa { v, a: f.cuarto };
    let (madera, sabana, almohada) = (
        iluminar(Color::from_rgb(124, 80, 62), l),
        iluminar(Color::from_rgb(244, 234, 220), l),
        iluminar(Color::from_rgb(252, 248, 240), l),
    );
    let piel = iluminar(Color::from_rgb(238, 188, 154), l);
    let pelo = iluminar(Color::from_rgb(70, 42, 38), l);

    // Estructura de la cama.
    c.px(118.0, 340.0, 30.0, 136.0, madera);
    c.px(118.0, 340.0, 30.0, PX, tono(madera, 1.3));
    c.px(566.0, 410.0, 26.0, 66.0, madera);
    c.px(566.0, 410.0, 26.0, PX, tono(madera, 1.3));
    c.px(118.0, 452.0, 474.0, 24.0, tono(madera, 0.85));
    c.px(118.0, 476.0, 18.0, 18.0, tono(madera, 0.7));
    c.px(574.0, 476.0, 18.0, 18.0, tono(madera, 0.7));
    c.px(148.0, 430.0, 418.0, 24.0, sabana);
    c.px(148.0, 430.0, 418.0, PX, tono(sabana, 1.05));

    // Almohada y cabeza (círculo de píxeles).
    c.px(160.0, 410.0, 96.0, 30.0, almohada);
    c.px(160.0, 434.0, 96.0, PX, tono(almohada, 0.82));
    let mut y = CABEZA.y - 30.0;
    while y < CABEZA.y + 30.0 {
        let mut x = CABEZA.x - 30.0;
        while x < CABEZA.x + 30.0 {
            let p = Vec2::new(x + PX / 2.0, y + PX / 2.0);
            let d = p - CABEZA;
            if d.x * d.x + d.y * d.y < 30.0 * 30.0 {
                let es_pelo = d.x < -8.0 || d.y < -20.0;
                let col = if es_pelo { pelo } else { piel };
                c.px(x, y, PX, PX, col);
            }
            x += PX;
        }
        y += PX;
    }
    c.px(CABEZA.x + 24.0, CABEZA.y + 2.0, 12.0, 12.0, piel);
    c.px(CABEZA.x + 14.0, CABEZA.y + 18.0, 18.0, PX, tono(piel, 0.7));

    // Colcha de parches simétricos, con respiración suave.
    let respira = if l > 0.0 { (t * 1.6).sin() * 3.0 * l } else { 0.0 };
    let (x0, x1) = (232.0, 566.0);
    let matiz = f.matiz;
    let mut x = x0;
    while x < x1 {
        let u = (x - x0 + PX / 2.0) / (x1 - x0);
        let perfil = (u * PI).sin().powf(0.7);
        let alto = 46.0 * perfil + respira * perfil;
        let top = s6(436.0 - alto);
        let ix = ((x - x0) / 24.0) as i32;
        let ix = ix.min(13 - ix);
        let mut ys = top;
        while ys < 452.0 {
            let iy = ((ys - 380.0) / 24.0).floor() as i32;
            let fin = (s6(380.0 + (iy + 1) as f32 * 24.0)).min(452.0).max(ys + PX);
            let a = hash2(ix, iy, 71);
            let col = iluminar(hsv(matiz + ACENTOS[(a * 4.99) as usize], 0.55, 0.78 + 0.2 * (a * 9.0).fract(), 1.0), l);
            c.rect(x, ys, PX, fin - ys, col);
            ys = fin;
        }
        c.rect(x, top, PX, 3.0, tono(iluminar(hsv(matiz + 0.58, 0.3, 1.0, 1.0), l), 1.0));
        x += PX;
    }
    // Cruces en el centro de cada parche.
    for ix in 0..14 {
        let cx = x0 + ix as f32 * 24.0 + 12.0;
        let u = (cx - x0) / (x1 - x0);
        let top = 436.0 - 46.0 * (u * PI).sin().powf(0.7);
        for iy in 0..2 {
            let cy = 380.0 + iy as f32 * 24.0 + 12.0;
            if cy > top + 14.0 && cy < 446.0 {
                let a = hash2(ix.min(13 - ix), iy, 71);
                let col = iluminar(hsv(matiz + ACENTOS[(a * 4.99) as usize] + 0.5, 0.4, 1.0, 1.0), l);
                c.px(cx - 3.0, cy - 9.0, 6.0, 18.0, col);
                c.px(cx - 9.0, cy - 3.0, 18.0, 6.0, col);
            }
        }
    }
    c.px(x0, 446.0, x1 - x0 + 6.0, PX, tono(iluminar(hsv(matiz, 0.5, 0.5, 1.0), l), 0.8));

    // Brazo sobre la colcha.
    c.px(270.0, 400.0 - respira * 0.4, 54.0, 12.0, piel);
    c.px(324.0, 394.0 - respira * 0.4, 18.0, 18.0, piel);
    c.px(270.0, 406.0 - respira * 0.4, 54.0, 6.0, tono(piel, 0.8));
    let _ = color_pj;
}

/// Haz de luz que baja de la ventana y se descompone como un prisma, con
/// motas de polvo que brillan.
fn haz_de_luz(v: &mut Vec<Forma>, f: &Fase) {
    if f.luz <= 0.0 {
        return;
    }
    let t = f.t;
    let mut c = Capa { v, a: f.cuarto };
    let a = (0.10 + 0.04 * (t * 1.7).sin()) * f.luz;
    let (s0, s1) = (Vec2::new(528.0, 150.0), Vec2::new(700.0, 250.0));
    let (i0, i1) = (Vec2::new(120.0, 420.0), Vec2::new(380.0, 500.0));
    c.poli(vec![s0, s1, i1, i0], Color::new(1.0, 0.88, 0.6, a * 0.9));
    let franjas = 6;
    for i in 0..franjas {
        let (u0, u1) = (i as f32 / franjas as f32, (i + 1) as f32 / franjas as f32);
        c.poli(
            vec![lerp2(s0, s1, u0), lerp2(s0, s1, u1), lerp2(i0, i1, u1), lerp2(i0, i1, u0)],
            hsv(u0 * 0.78 + 0.02 * t, 0.6, 1.0, a * 0.8),
        );
    }
    for i in 0..40_u32 {
        let s = hash(i + 500);
        let u = (hash(i) + t * 0.02 * (0.5 + hash(i + 77))).fract();
        let p = lerp2(lerp2(s0, s1, s), lerp2(i0, i1, s), u) + Vec2::new((t * 0.8 + i as f32).sin() * 6.0, (t * 0.6 + i as f32).cos() * 4.0);
        let brillo = (0.5 + 0.5 * (t * 3.0 + i as f32).sin()) * f.luz;
        let lado = 3.0 + 3.0 * hash(i + 900);
        c.rect(p.x, p.y, lado, lado, hsv(0.1 + 0.8 * hash(i + 11) * 0.3, 0.35, 1.0, 0.85 * brillo));
    }
    // Resplandor cálido sobre la cabeza.
    let pulso = 0.5 + 0.5 * (t * 2.4).sin();
    for k in 0..5 {
        let r = 60.0 + 24.0 * k as f32 + 30.0 * f.luz;
        c.v.push(circulo(CABEZA + Vec2::new(-6.0, -14.0), r, Color::new(1.0, 0.76, 0.42, 0.05 * f.luz * (0.6 + 0.4 * pulso) * f.cuarto), 40));
    }
}

/// Ojo de la cara: línea cerrada que se abre al final, con destello.
fn ojo_final(v: &mut Vec<Forma>, f: &Fase) {
    let mut c = Capa { v, a: f.cuarto };
    let l = f.luz;
    let o = f.ojo;
    let tinta = iluminar(Color::from_rgb(40, 22, 28), l);
    let (ex, ey) = (OJO.x - 18.0, OJO.y);
    if o < 0.12 {
        c.px(ex, ey + 3.0, 36.0, PX, tinta);
        c.px(ex, ey + 9.0, PX, PX, tinta);
        c.px(ex + 30.0, ey + 9.0, PX, PX, tinta);
        return;
    }
    let alto = (PX + 18.0 * o).min(24.0);
    let cy = ey + 6.0 - alto / 2.0;
    c.px(ex - PX, cy - PX, 36.0 + 2.0 * PX, PX, tinta);
    c.px(ex, cy, 36.0, alto, Color::new(0.97, 0.95, 0.9, 1.0));
    c.px(ex, cy + alto, 36.0, PX, tono(tinta, 1.1));
    let iris = hsv(f.matiz + 0.05, 0.6, 0.75, 1.0);
    let ih = alto.min(18.0);
    c.px(ex + 9.0, cy + (alto - ih) / 2.0, 18.0, ih, iris);
    c.px(ex + 15.0, cy + (alto - 6.0) / 2.0, 6.0, 6.0, Color::new(0.06, 0.02, 0.08, 1.0));
    if o > 0.6 {
        c.px(ex + 10.0, cy + (alto - ih) / 2.0, PX, PX, Color::WHITE);
        // Destello de cuatro puntas.
        let pulso = 0.6 + 0.4 * (f.t * 7.0).sin();
        let largo = 44.0 * o * pulso;
        let col = Color::new(1.0, 0.95, 0.75, 0.9 * o);
        let cc = Vec2::new(ex + 18.0, cy + alto / 2.0);
        c.v.push(rect_rot(cc, largo * 2.0, 4.0, 0.0, con_alfa(col, c.a)));
        c.v.push(rect_rot(cc, 4.0, largo * 2.0, 0.0, con_alfa(col, c.a)));
        c.v.push(rect_rot(cc, largo * 1.1, 3.0, PI / 4.0, con_alfa(col, c.a * 0.7)));
        c.v.push(rect_rot(cc, largo * 1.1, 3.0, -PI / 4.0, con_alfa(col, c.a * 0.7)));
    }
}

/// Viñeta redonda que se abre al final, como un párpado.
fn vineta(v: &mut Vec<Forma>, f: &Fase, w: f32, h: f32) {
    let k = 0.72 * (1.0 - smooth((f.t - 13.2) / 1.3));
    if k <= 0.0 {
        return;
    }
    v.push(rect_esq(0.0, 0.0, w, h, Color::new(0.0, 0.0, 0.0, 0.30 * k)));
    let c = Vec2::new(w / 2.0, h / 2.0);
    for i in 0..8 {
        v.extend(anillo(c, 230.0 + 38.0 * i as f32, 1000.0, Color::new(0.0, 0.0, 0.0, 0.11 * k), SEG_CIRC));
    }
}

// ===========================================================================
// Créditos
// ===========================================================================

fn dibujar_creditos(ctx: &mut Context, lienzo: &mut Canvas, recursos: &Recursos, tiempo: f32, color_personaje: Color) -> GameResult {
    let indice = (tiempo / DURACION_GIF_S) as usize % RECUERDOS.len();
    let turno = tiempo % DURACION_GIF_S;
    let marco = graphics::Rect::new(175.0, 118.0, 450.0, 300.0);
    let (w, h) = (ANCHO as f32, ALTO as f32);
    let matiz = (0.72 + indice as f32 * 0.043) % 1.0;
    let centro_marco = Vec2::new(marco.x + marco.w / 2.0, marco.y + marco.h / 2.0);

    let (fondo, frente) = geometria_creditos(tiempo, indice, turno, matiz, color_personaje, w, h, centro_marco, marco);
    let mut malla = MeshBuilder::new();
    volcar(&fondo, &mut malla)?;
    lienzo.draw(&Mesh::from_data(ctx, malla.build()), DrawParam::new());

    let id = RECUERDOS[indice];
    if let Some(imagen) = recursos.imagen_evento(id, tiempo as f64 * 1000.0) {
        let escala = (440.0 / imagen.width() as f32).min(290.0 / imagen.height() as f32);
        let tamaño = Vec2::new(imagen.width() as f32 * escala, imagen.height() as f32 * escala);
        let destino = Vec2::new(marco.x + (marco.w - tamaño.x) * 0.5, marco.y + (marco.h - tamaño.y) * 0.5);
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

    let mut malla = MeshBuilder::new();
    volcar(&frente, &mut malla)?;
    lienzo.draw(&Mesh::from_data(ctx, malla.build()), DrawParam::new());

    let (rol, nombre) = CREDITOS[indice % CREDITOS.len()];
    dibujar_texto(lienzo, recursos, "UNA PRODUCCIÓN INDEPENDIENTE", 18.0, 38.0, Color::from_rgb(190, 160, 110));
    dibujar_texto(lienzo, recursos, "MR PATI", 32.0, 72.0, Color::from_rgb(247, 242, 230));
    dibujar_texto(lienzo, recursos, rol, 22.0, 464.0, Color::from_rgb(232, 205, 153));
    dibujar_texto(lienzo, recursos, nombre, 25.0, 500.0, Color::from_rgb(247, 242, 230));
    dibujar_texto(
        lienzo,
        recursos,
        format!("RECUERDO {:02} / {:02}", indice + 1, RECUERDOS.len()),
        14.0,
        552.0,
        Color::from_rgb(190, 160, 110),
    );
    Ok(())
}

/// Devuelve (formas que van detrás de la imagen, formas que van delante).
#[allow(clippy::too_many_arguments)]
fn geometria_creditos(
    tiempo: f32,
    indice: usize,
    turno: f32,
    matiz: f32,
    color_personaje: Color,
    w: f32,
    h: f32,
    centro_marco: Vec2,
    marco: graphics::Rect,
) -> (Vec<Forma>, Vec<Forma>) {
    // Fase "de noche" con el matiz del recuerdo actual.
    let f = Fase { t: tiempo, sueno: 1.0, alba: 0.0, cuarto: 0.0, luz: 0.0, ojo: 0.0, matiz };
    let mut v: Vec<Forma> = Vec::with_capacity(5000);

    fondo_base(&mut v, &f, w, h);
    cielo_impresionista(&mut v, &f, w, h, centro_marco, 0.9);
    let ventana = 0.9 * (0.5 * tiempo).sin() + 0.4 * (1.3 * tiempo + 1.0).sin();
    lente(&mut v, &f, centro_marco, 330.0, 0.42, matiz, 0.7, (8, 0.3 * tiempo, ventana));

    // Onda dorada al cambiar de recuerdo.
    if turno < 0.7 {
        let u = turno / 0.7;
        let r = 40.0 + u * 330.0;
        v.extend(anillo(centro_marco, r, r + 5.0, Color::new(0.93, 0.78, 0.45, 0.55 * (1.0 - u)), SEG_CIRC));
    }

    // Bandas oscuras tras los textos, para que se lean sobre las pinceladas.
    v.push(rect_esq(0.0, 24.0, w, 82.0, Color::new(0.02, 0.01, 0.06, 0.62)));
    v.push(rect_esq(0.0, 440.0, w, 124.0, Color::new(0.02, 0.01, 0.06, 0.66)));
    for i in 0..(w / PX) as i32 {
        let c = hsv(matiz + 0.02 * (i % 7) as f32, 0.5, 0.45 + 0.25 * (0.5 + 0.5 * (tiempo * 2.0 + i as f32 * 0.4).sin()), 0.8);
        v.push(rect_esq(i as f32 * PX, 106.0, PX, PX / 2.0, c));
        v.push(rect_esq(i as f32 * PX, 440.0 - PX / 2.0, PX, PX / 2.0, c));
    }

    // Dos guardianes a los lados del marco, como un espejo (a escala 2 para no tocarlo).
    for (x, espejo) in [(88.0_f32, false), (w - 88.0, true)] {
        let pose = Pose {
            t: tiempo,
            alzar: 0.0,
            cubrir: 0.0,
            temblor: 0.0,
            manos_cerradas: 0.0,
            cara_cerrada: 0.0,
            sonrisa: 1.0,
            paso: 0.5,
            mirada: Some(Vec2::new(1.0, 0.0)),
        };
        let mut g = Rejilla::nueva();
        construir_personaje(&mut g, &pose, color_personaje, 7);
        // Sombra en el suelo.
        v.push(elipse(Vec2::new(x, 420.0), 34.0, 7.0, Color::new(0.0, 0.0, 0.0, 0.35)));
        dibujar_rejilla(&mut v, &g, Vec2::new(x, 350.0), 2.0, espejo, 1.0);
    }

    // Barras superior e inferior en bloques de píxeles.
    v.push(rect_esq(0.0, 0.0, w, 24.0, Color::from_rgb(0, 0, 0)));
    v.push(rect_esq(0.0, h - 24.0, w, 24.0, Color::from_rgb(0, 0, 0)));
    for i in 0..(w / PX) as i32 {
        let c = hsv(matiz + 0.5 * (i % 2) as f32, 0.6, 0.30 + 0.25 * (0.5 + 0.5 * (tiempo * 2.0 + i as f32 * 0.5).sin()), 1.0);
        v.push(rect_esq(i as f32 * PX, 24.0 - PX, PX, PX, c));
        v.push(rect_esq(i as f32 * PX, h - 24.0, PX, PX, c));
    }

    // Fondo del marco con sombra.
    v.push(rect_esq(marco.x - 8.0, marco.y - 8.0 + 6.0, marco.w + 16.0, marco.h + 16.0, Color::new(0.0, 0.0, 0.0, 0.5)));
    v.push(rect_esq(marco.x, marco.y, marco.w, marco.h, Color::from_rgb(30, 29, 42)));

    // ---- Delante de la imagen: marco pixel-art, ojos de las esquinas y progreso.
    let mut f2: Vec<Forma> = Vec::with_capacity(600);
    let grosor = 12.0;
    let (x0, y0, x1, y1) = (marco.x - grosor, marco.y - grosor, marco.x + marco.w, marco.y + marco.h);
    let mut bloque_marco = |x: f32, y: f32, i: i32| {
        let par = i % 2 == 0;
        let base = if par { Color::from_rgb(201, 168, 112) } else { hsv(matiz, 0.55, 0.45, 1.0) };
        let brillo = 0.5 + 0.5 * (tiempo * 2.5 + i as f32 * 0.6).sin();
        f2.push(rect_esq(x, y, grosor, grosor, mezcla_c(base, Color::new(1.0, 0.95, 0.8, 1.0), 0.18 * brillo)));
        f2.push(rect_esq(x, y, grosor, 3.0, Color::new(1.0, 1.0, 1.0, 0.18)));
    };
    let mut i = 0;
    let mut x = x0;
    while x <= x1 {
        bloque_marco(x, y0, i);
        bloque_marco(x, y1, i + 1);
        x += grosor;
        i += 1;
    }
    let mut y = y0 + grosor;
    while y < y1 {
        bloque_marco(x0, y, i);
        bloque_marco(x1, y, i + 1);
        y += grosor;
        i += 1;
    }
    // Un ojo en cada esquina, mirando a la imagen.
    for (cx, cy) in [(x0 + grosor / 2.0, y0 + grosor / 2.0), (x1 + grosor / 2.0, y0 + grosor / 2.0), (x0 + grosor / 2.0, y1 + grosor / 2.0), (x1 + grosor / 2.0, y1 + grosor / 2.0)] {
        let hacia = Vec2::new(centro_marco.x - cx, centro_marco.y - cy);
        let hacia = hacia / (hacia.x * hacia.x + hacia.y * hacia.y).sqrt();
        f2.push(rect_esq(cx - 15.0, cy - 9.0, 30.0, 18.0, Color::from_rgb(20, 10, 30)));
        f2.push(rect_esq(cx - 12.0, cy - 6.0, 24.0, 12.0, Color::from_rgb(245, 242, 232)));
        f2.push(rect_esq(cx - 4.0 + hacia.x * 5.0, cy - 5.0 + hacia.y * 2.0, 8.0, 10.0, hsv(matiz + 0.1, 0.7, 0.8, 1.0)));
        f2.push(rect_esq(cx - 2.0 + hacia.x * 5.0, cy - 3.0 + hacia.y * 2.0, 4.0, 6.0, Color::from_rgb(10, 4, 16)));
    }

    // Progreso: un bloque por recuerdo, el actual late.
    let ancho_total = 420.0;
    let ancho_segmento = ancho_total / RECUERDOS.len() as f32;
    for i in 0..RECUERDOS.len() {
        let color = if i < indice {
            Color::from_rgb(126, 104, 68)
        } else if i == indice {
            let latido = 0.5 + 0.5 * (tiempo * 6.0).sin();
            mezcla_c(Color::from_rgb(232, 205, 153), Color::from_rgb(255, 245, 210), latido)
        } else {
            Color::from_rgb(40, 44, 66)
        };
        let x = (w - ancho_total) / 2.0 + i as f32 * ancho_segmento;
        f2.push(rect_esq(x, 574.0, ancho_segmento - 3.0, 8.0, color));
        if i == indice {
            f2.push(rect_esq(x, 568.0, ancho_segmento - 3.0, 4.0, Color::new(1.0, 0.9, 0.6, 0.6)));
        }
    }
    (v, f2)
}

/// Texto con una sombra suave para leerlo sobre las pinceladas.
fn dibujar_texto(lienzo: &mut Canvas, recursos: &Recursos, contenido: impl Into<String>, tamano: f32, y: f32, color: Color) {
    let contenido: String = contenido.into();
    let mut sombra = recursos.texto(contenido.clone(), tamano);
    sombra.set_layout(TextLayout::center());
    lienzo.draw(&sombra, DrawParam::new().dest(Vec2::new(ANCHO as f32 / 2.0 + 2.0, y + 2.0)).color(Color::new(0.0, 0.0, 0.0, 0.7)));
    let mut texto = recursos.texto(contenido, tamano);
    texto.set_layout(TextLayout::center());
    lienzo.draw(&texto, DrawParam::new().dest(Vec2::new(ANCHO as f32 / 2.0, y)).color(color));
}

// ===========================================================================
// Geometría y utilidades
// ===========================================================================

/// Polígono convexo plano con su color.
#[derive(Clone, Debug)]
struct Forma {
    puntos: Vec<Vec2>,
    color: Color,
}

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

fn rect_esq(x: f32, y: f32, ancho: f32, alto: f32, color: Color) -> Forma {
    Forma {
        puntos: vec![Vec2::new(x, y), Vec2::new(x + ancho, y), Vec2::new(x + ancho, y + alto), Vec2::new(x, y + alto)],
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

fn elipse(c: Vec2, rx: f32, ry: f32, color: Color) -> Forma {
    let puntos = (0..32)
        .map(|i| {
            let a = i as f32 / 32.0 * TAU;
            c + Vec2::new(a.cos() * rx, a.sin() * ry)
        })
        .collect();
    Forma { puntos, color }
}

/// Corona circular entre dos radios, hecha de cuadriláteros.
fn anillo(c: Vec2, r0: f32, r1: f32, color: Color, segmentos: usize) -> Vec<Forma> {
    (0..segmentos)
        .map(|i| {
            let a = i as f32 / segmentos as f32 * TAU;
            let b = (i + 1) as f32 / segmentos as f32 * TAU;
            let (da, db) = (Vec2::new(a.cos(), a.sin()), Vec2::new(b.cos(), b.sin()));
            Forma { puntos: vec![c + da * r0, c + da * r1, c + db * r1, c + db * r0], color }
        })
        .collect()
}

/// Pincelada: hexágono alargado, más fino en la cola que en la cabeza.
fn pincelada(c: Vec2, largo: f32, ancho: f32, ang: f32, color: Color) -> Forma {
    let (l, a) = (largo / 2.0, ancho / 2.0);
    let puntos = [(-l, 0.0), (-l * 0.55, -a * 0.7), (l * 0.4, -a), (l, -a * 0.1), (l * 0.4, a), (-l * 0.55, a * 0.7)]
        .iter()
        .map(|&(x, y)| c + rotar(Vec2::new(x, y), ang))
        .collect();
    Forma { puntos, color }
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

/// Triangula cada polígono convexo en abanico, siempre con el mismo sentido
/// de giro (los espejos del caleidoscopio lo invierten), y lo añade a la malla.
fn volcar(formas: &[Forma], malla: &mut MeshBuilder) -> GameResult {
    let mut triangulos: Vec<[f32; 2]> = Vec::with_capacity(24);
    for f in formas {
        let n = f.puntos.len();
        if n < 3 || f.color.a <= 0.003 {
            continue;
        }
        let a = area(&f.puntos);
        if a.abs() < 0.05 {
            continue;
        }
        triangulos.clear();
        for i in 1..n - 1 {
            let (p0, p1, p2) = if a > 0.0 {
                (f.puntos[0], f.puntos[i], f.puntos[i + 1])
            } else {
                (f.puntos[0], f.puntos[i + 1], f.puntos[i])
            };
            triangulos.push([p0.x, p0.y]);
            triangulos.push([p1.x, p1.y]);
            triangulos.push([p2.x, p2.y]);
        }
        malla.triangles(&triangulos, f.color)?;
    }
    Ok(())
}

// ---- Color y números ------------------------------------------------------

fn con_alfa(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, c.a * a)
}

fn tono(c: Color, factor: f32) -> Color {
    Color::new((c.r * factor).clamp(0.0, 1.0), (c.g * factor).clamp(0.0, 1.0), (c.b * factor).clamp(0.0, 1.0), c.a)
}

fn mezcla_c(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color::new(a.r + (b.r - a.r) * t, a.g + (b.g - a.g) * t, a.b + (b.b - a.b) * t, a.a + (b.a - a.a) * t)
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

/// Pulso de parpadeo 0 -> 1 -> 0 de `duracion` s, cada `ciclo` s.
fn onda_parpadeo(t: f32, fase: f32, ciclo: f32, duracion: f32) -> f32 {
    let x = (t + fase).rem_euclid(ciclo) / duracion;
    if x < 1.0 {
        (x * PI).sin()
    } else {
        0.0
    }
}

fn hash(mut n: u32) -> f32 {
    n ^= n >> 16;
    n = n.wrapping_mul(0x7FEB_352D);
    n ^= n >> 15;
    n = n.wrapping_mul(0x846C_A68B);
    n ^= n >> 16;
    (n >> 8) as f32 / 16_777_216.0
}

fn hash2(a: i32, b: i32, semilla: u32) -> f32 {
    hash((a as u32).wrapping_mul(0x9E37_79B1) ^ (b as u32).wrapping_mul(0x85EB_CA6B) ^ semilla.wrapping_mul(0xC2B2_AE35))
}

/// Ruido determinista en `[-1, 1]`.
fn ruido(n: i32, semilla: u32) -> f32 {
    hash2(n, 0, semilla) * 2.0 - 1.0
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// ===========================================================================
// Pruebas
// ===========================================================================

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_despertar_genera_geometria_finita_en_todo_momento() {
        let color = Color::from_rgb(120, 80, 200);
        let mut t = 0.0;
        while t <= DURACION_ANIMACION_S {
            let formas = geometria_despertar(t, color);
            assert!(!formas.is_empty(), "t = {t}");
            for f in &formas {
                assert!(f.puntos.iter().all(|p| p.x.is_finite() && p.y.is_finite()), "t = {t}");
                assert!(f.color.a.is_finite(), "t = {t}");
            }
            t += 0.25;
        }
    }

    #[test]
    fn plegar_genera_n_copias() {
        let f = rect_rot(Vec2::new(0.0, -150.0), 20.0, 20.0, 0.0, Color::WHITE);
        let mut salida = Vec::new();
        plegar(&[f], 8, -PI / 2.0 - PI / 8.0, 0.0, 1.0, Vec2::ZERO, &mut salida);
        assert_eq!(salida.len(), 8);
    }

    #[test]
    fn el_personaje_llena_la_rejilla_sin_salirse() {
        let mut g = Rejilla::nueva();
        let pose = pose_sueno(1.0);
        construir_personaje(&mut g, &pose, Color::from_rgb(120, 80, 200), 7);
        let usadas = g.celdas.iter().filter(|c| c.is_some()).count();
        assert!(usadas > 300, "{usadas}");
        // Nada en los bordes de la rejilla: el personaje cabe entero.
        for cy in 0..GNY {
            assert!(g.get(0, cy).is_none() && g.get(GNX - 1, cy).is_none());
        }
    }

    #[test]
    fn el_hash_esta_en_rango() {
        for i in 0..1000 {
            let h = hash(i);
            assert!((0.0..1.0).contains(&h));
        }
    }
}
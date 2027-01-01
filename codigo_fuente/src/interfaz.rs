//! Funciones para la interfaz del juego.
//! se ecuentran aquí los elementos gráficos que se dibujan encima de la escena, como paneles, iconos y textos.


use crate::assets::Recursos;
use crate::estilo_ui::{EstiloUi, PIXEL};
use crate::physics::con_alfa;
use ggez::glam::Vec2;
use ggez::graphics::{
    self, Canvas, Color, DrawMode, DrawParam, MeshBuilder, Text, TextAlign, TextLayout,
};
use ggez::{Context, GameResult};

fn texto_ajustado(
    ctx: &Context,
    recursos: &Recursos,
    contenido: impl Into<String>,
    tamano: f32,
    ancho_maximo: f32,
    alto_maximo: f32,
    alineacion: TextLayout,
) -> GameResult<Text> {
    let contenido = contenido.into();
    let minimo = (tamano * 0.65).max(10.0);
    let mut tamano_actual = tamano;

    loop {
        let mut texto = recursos.texto(contenido.clone(), tamano_actual);
        texto.set_bounds([ancho_maximo, alto_maximo]);
        texto.set_layout(alineacion);
        let medidas = texto.measure(ctx)?;
        if (medidas.x <= ancho_maximo && medidas.y <= alto_maximo) || tamano_actual <= minimo {
            return Ok(texto);
        }
        tamano_actual = (tamano_actual - 1.0).max(minimo);
    }
}

/// Opacidad del relleno de los paneles de menú, que ya tienen un velo detrás.
pub const OPACIDAD_PANEL: f32 = 0.25;
/// El HUD va directamente sobre la partida: necesita más fondo para leerse.
pub const OPACIDAD_PANEL_HUD: f32 = 0.62;
/// La opción elegida va algo más opaca para que se distinga del resto.
pub const OPACIDAD_PANEL_ELEGIDO: f32 = 0.5;

pub fn agregar_panel_plataforma(
    malla: &mut MeshBuilder,
    rect: graphics::Rect,
    relleno: Color,
    estilo: &EstiloUi,
    tiempo: f32,
    fase: f32,
    seleccionado: bool,
) -> GameResult {
    let pixel = PIXEL;
    let (x, y, w, h) = (rect.x, rect.y, rect.w, rect.h);
    let base = estilo.base(tiempo, fase);
    let luz = estilo.luz();
    let acento = estilo.acento();
    let profundo = estilo.profundo();
    let pulso = estilo.pulso(tiempo, fase, seleccionado);

    // Contorno negro solo en el borde; el centro queda libre para que el
    // relleno pueda ser translúcido.
    let borde = 2.0 * pixel;
    for (px, py, pw, ph) in [
        (x + pixel, y, w - 2.0 * pixel, borde),
        (x + pixel, y + h - borde, w - 2.0 * pixel, borde),
        (x, y + pixel, borde, h - 2.0 * pixel),
        (x + w - borde, y + pixel, borde, h - 2.0 * pixel),
    ] {
        malla.rectangle(
            DrawMode::fill(),
            graphics::Rect::new(px, py, pw, ph),
            Color::new(0.025, 0.018, 0.035, 1.0),
        )?;
    }

    malla.rectangle(
        DrawMode::fill(),
        graphics::Rect::new(x + pixel, y + pixel, w - 2.0 * pixel, h - 2.0 * pixel),
        relleno,
    )?;
    malla.rectangle(
        DrawMode::fill(),
        graphics::Rect::new(x + pixel, y + pixel, w - 2.0 * pixel, pixel),
        con_alfa(luz, pulso),
    )?;
    malla.rectangle(
        DrawMode::fill(),
        graphics::Rect::new(x + pixel, y + h - 2.0 * pixel, w - 2.0 * pixel, pixel),
        profundo,
    )?;
    malla.rectangle(
        DrawMode::fill(),
        graphics::Rect::new(x + pixel, y + 2.0 * pixel, pixel, h - 4.0 * pixel),
        base,
    )?;
    malla.rectangle(
        DrawMode::fill(),
        graphics::Rect::new(x + w - 2.0 * pixel, y + 2.0 * pixel, pixel, h - 4.0 * pixel),
        profundo,
    )?;

    for (px, py) in [
        (x + pixel, y + pixel),
        (x + w - 2.0 * pixel, y + pixel),
        (x + pixel, y + h - 2.0 * pixel),
        (x + w - 2.0 * pixel, y + h - 2.0 * pixel),
    ] {
        malla.rectangle(
            DrawMode::fill(),
            graphics::Rect::new(px, py, pixel, pixel),
            con_alfa(acento, pulso),
        )?;
    }

    let recorrido = (tiempo * 0.25 + fase * 0.3).fract() * (w - 4.0 * pixel);
    let brillo_x = (x + 2.0 * pixel + recorrido).min(x + w - 4.0 * pixel);
    malla.rectangle(
        DrawMode::fill(),
        graphics::Rect::new(brillo_x, y + pixel, 2.0 * pixel, pixel),
        con_alfa(estilo.brillo(), 0.95),
    )?;

    estilo.adornar(malla, rect, tiempo, fase)
}

// ---------------------------------------------------------------------------
// Piezas pixeladas del HUD
// ---------------------------------------------------------------------------

/// Negro del contorno de paneles, letras e iconos.
pub const CONTORNO: Color = Color::new(0.025, 0.018, 0.035, 1.0);

const RAYO: [&str; 9] = [
    "...XXX.", "..XXX..", ".XXX...", "XXXXXX.", "...XXX.", "..XXX..", ".XXX...", ".XX....", "X......",
];

/// Cifras propias: en la fuente del juego el 5 se confunde con una S.
const CIFRAS: [[&str; 7]; 10] = [
    [".XXX.", "XX.XX", "XX.XX", "XX.XX", "XX.XX", "XX.XX", ".XXX."],
    ["..XX.", ".XXX.", "..XX.", "..XX.", "..XX.", "..XX.", ".XXXX"],
    ["XXXX.", "...XX", "...XX", ".XXX.", "XX...", "XX...", "XXXXX"],
    ["XXXX.", "...XX", "...XX", ".XXX.", "...XX", "...XX", "XXXX."],
    ["XX.XX", "XX.XX", "XX.XX", "XXXXX", "...XX", "...XX", "...XX"],
    ["XXXXX", "XX...", "XX...", "XXXX.", "...XX", "...XX", "XXXX."],
    [".XXX.", "XX...", "XX...", "XXXX.", "XX.XX", "XX.XX", ".XXX."],
    ["XXXXX", "...XX", "...XX", "..XX.", ".XX..", ".XX..", ".XX.."],
    [".XXX.", "XX.XX", "XX.XX", ".XXX.", "XX.XX", "XX.XX", ".XXX."],
    [".XXX.", "XX.XX", "XX.XX", ".XXXX", "...XX", "...XX", ".XXX."],
];

fn agregar_patron(
    malla: &mut MeshBuilder,
    patron: &[&str],
    x: f32,
    y: f32,
    celda: f32,
    color: Color,
) -> GameResult {
    // Primero todo el contorno y después el color, para que no se pisen.
    for (borde, tinta) in [(celda, CONTORNO), (0.0, color)] {
        for (fila, linea) in patron.iter().enumerate() {
            for (columna, _) in linea.bytes().enumerate().filter(|(_, b)| *b == b'X') {
                malla.rectangle(
                    DrawMode::fill(),
                    graphics::Rect::new(
                        x + columna as f32 * celda - borde,
                        y + fila as f32 * celda - borde,
                        celda + 2.0 * borde,
                        celda + 2.0 * borde,
                    ),
                    tinta,
                )?;
            }
        }
    }
    Ok(())
}

/// Icono del dash: 7x9 celdas.
pub fn agregar_rayo(malla: &mut MeshBuilder, x: f32, y: f32, celda: f32, color: Color) -> GameResult {
    agregar_patron(malla, &RAYO, x, y, celda, color)
}

const FLECHA: [&str; 7] = ["X...", "XX..", "XXX.", "XXXX", "XXX.", "XX..", "X..."];
const FLECHA_IZQUIERDA: [&str; 7] = ["...X", "..XX", ".XXX", "XXXX", ".XXX", "..XX", "...X"];

/// Flecha de 4x7 celdas centrada en `centro`.
pub fn agregar_flecha(
    malla: &mut MeshBuilder,
    centro: Vec2,
    celda: f32,
    derecha: bool,
    color: Color,
) -> GameResult {
    let patron = if derecha { &FLECHA } else { &FLECHA_IZQUIERDA };
    agregar_patron(malla, patron, centro.x - 2.0 * celda, centro.y - 3.5 * celda, celda, color)
}

/// Ancho de una cifra con su separación, en celdas.
const PASO_CIFRA: f32 = 7.0;

pub fn ancho_numero(cifras: &str, celda: f32) -> f32 {
    (cifras.len() as f32 * PASO_CIFRA - 2.0).max(0.0) * celda
}

/// Dibuja un número con las cifras pixeladas (7 celdas de alto).
pub fn agregar_numero(
    malla: &mut MeshBuilder,
    cifras: &str,
    x: f32,
    y: f32,
    celda: f32,
    color: Color,
) -> GameResult {
    for (i, cifra) in cifras.bytes().filter(u8::is_ascii_digit).enumerate() {
        let patron = &CIFRAS[usize::from(cifra - b'0')];
        agregar_patron(malla, patron, x + i as f32 * PASO_CIFRA * celda, y, celda, color)?;
    }
    Ok(())
}

pub fn agregar_barra(
    malla: &mut MeshBuilder,
    rect: graphics::Rect,
    fraccion: f32,
    color: Color,
) -> GameResult {
    let borde = 3.0;
    let lleno = rect.w * fraccion.clamp(0.0, 1.0);
    for (r, tinta) in [
        (
            graphics::Rect::new(rect.x - borde, rect.y - borde, rect.w + 2.0 * borde, rect.h + 2.0 * borde),
            CONTORNO,
        ),
        (rect, Color::from_rgb(42, 32, 56)),
        (graphics::Rect::new(rect.x, rect.y, lleno, rect.h), color),
    ] {
        if r.w > 0.0 {
            malla.rectangle(DrawMode::fill(), r, tinta)?;
        }
    }
    Ok(())
}

/// Una línea de texto de la interfaz. Se centra en vertical sobre `pos` y se
/// encoge si no cabe en `ancho` x `alto`.
#[derive(Debug, Clone, Copy)]
pub struct Linea {
    pub pos: Vec2,
    pub tamano: f32,
    /// Su alfa es la opacidad de todo el texto, contorno incluido.
    pub color: Color,
    pub alineacion: TextAlign,
    pub ancho: f32,
    pub alto: f32,
}

/// Punto único por el que pasan los textos de menús, ajustes y carteles.
pub fn dibujar_linea(
    ctx: &Context,
    lienzo: &mut Canvas,
    recursos: &Recursos,
    contenido: impl Into<String>,
    linea: Linea,
) -> GameResult {
    let texto = texto_ajustado(
        ctx,
        recursos,
        contenido,
        linea.tamano,
        linea.ancho,
        linea.alto,
        TextLayout {
            h_align: linea.alineacion,
            v_align: TextAlign::Middle,
        },
    )?;
    dibujar_texto_contorno(lienzo, &texto, linea.pos, linea.color);
    Ok(())
}

/// Texto con contorno negro, legible sobre cualquier fondo. El alfa del color
/// es la opacidad del conjunto.
pub fn dibujar_texto_contorno(lienzo: &mut Canvas, texto: &Text, pos: Vec2, color: Color) {
    let opacidad = color.a;
    let color = con_alfa(color, 1.0);
    // ggez mezcla el texto como alfa premultiplicada: para atenuarlo hay
    // que bajar también el RGB, no solo la opacidad.
    let atenuar = |c: Color| Color::new(c.r * opacidad, c.g * opacidad, c.b * opacidad, c.a * opacidad);
    for (dx, dy) in [(-2.0, 0.0), (2.0, 0.0), (0.0, -2.0), (0.0, 2.0), (-2.0, -2.0), (2.0, -2.0), (-2.0, 2.0), (2.0, 2.0)] {
        lienzo.draw(texto, DrawParam::new().dest(pos + Vec2::new(dx, dy)).color(atenuar(CONTORNO)));
    }
    lienzo.draw(texto, DrawParam::new().dest(pos).color(atenuar(color)));
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_patrones_son_rectangulares_y_las_cifras_distintas() {
        assert!(RAYO.iter().all(|l| l.len() == 7));
        for (derecha, izquierda) in FLECHA.iter().zip(FLECHA_IZQUIERDA) {
            assert_eq!(derecha.chars().rev().collect::<String>(), izquierda);
        }
        for (i, cifra) in CIFRAS.iter().enumerate() {
            assert!(cifra.iter().all(|l| l.len() == 5));
            assert!(!CIFRAS[..i].contains(cifra));
        }
    }
}

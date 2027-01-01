use crate::assets::Recursos;
use ggez::graphics::{Text, TextLayout};
use ggez::{Context, GameResult};

pub fn texto_ajustado(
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

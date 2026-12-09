use crate::assets::Recursos;
use crate::game::{ALTO, ANCHO};
use ggez::glam::Vec2;
use ggez::graphics::{self, Canvas, Color, DrawMode, DrawParam, Mesh, MeshBuilder, TextLayout};
use ggez::{Context, GameResult};

pub const DURACION_S: f32 = 5.0;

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
        let mut malla = MeshBuilder::new();
        let sombreado = (0.32 * (1.0 - t / DURACION_S)).max(0.0);
        malla.rectangle(
            DrawMode::fill(),
            graphics::Rect::new(0.0, 0.0, ANCHO as f32, ALTO as f32),
            Color::new(0.015, 0.0, 0.035, sombreado),
        )?;

        let aparicion_barras = (t / 0.15).clamp(0.0, 1.0);
        let salida_barras = ((DURACION_S - t) / 1.0).clamp(0.0, 1.0);
        let alto_barra = 58.0 * aparicion_barras.min(salida_barras);
        malla.rectangle(
            DrawMode::fill(),
            graphics::Rect::new(0.0, 0.0, ANCHO as f32, alto_barra),
            Color::BLACK,
        )?;
        malla.rectangle(
            DrawMode::fill(),
            graphics::Rect::new(0.0, ALTO as f32 - alto_barra, ANCHO as f32, alto_barra),
            Color::BLACK,
        )?;

        let entrada_lineas = (1.0 - t / 3.8).clamp(0.0, 1.0);
        for i in 0..12 {
            let y = (i as f32 * 53.0 + t * (70.0 + i as f32 * 4.0)).rem_euclid(ALTO as f32);
            let x = (i as f32 * 97.0 + t * 170.0).rem_euclid(ANCHO as f32);
            let largo = 18.0 + (i % 4) as f32 * 15.0;
            malla.line(
                &[Vec2::new(x, y), Vec2::new(x + largo, y - largo * 0.18)],
                2.0,
                Color::new(0.8, 0.6, 1.0, 0.14 * entrada_lineas),
            )?;
        }

        let destello_t = t - 1.0;
        if (0.0..0.25).contains(&destello_t) {
            let alfa = 0.65 * (1.0 - destello_t / 0.25);
            malla.rectangle(
                DrawMode::fill(),
                graphics::Rect::new(0.0, 0.0, ANCHO as f32, ALTO as f32),
                Color::new(1.0, 1.0, 1.0, alfa),
            )?;
        }
        lienzo.draw(&Mesh::from_data(ctx, malla.build()), DrawParam::new());

        let desde_titulo = t - 1.0;
        if (0.0..3.0).contains(&desde_titulo) {
            let entrada = (desde_titulo / 0.8).clamp(0.0, 1.0);
            let salida = ((3.0 - desde_titulo) / 0.8).clamp(0.0, 1.0);
            let mut titulo = recursos.texto("INFINITO", 60.0);
            titulo.set_layout(TextLayout::center());
            lienzo.draw(
                &titulo,
                DrawParam::new()
                    .dest(Vec2::new(ANCHO as f32 / 2.0, 110.0))
                    .color(Color::new(1.0, 0.92, 0.55, entrada.min(salida))),
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{IntroInfinito, DURACION_S};

    #[test]
    fn intro_runs_for_the_source_timeline_duration() {
        let mut intro = IntroInfinito::default();
        intro.actualizar(DURACION_S - 0.01);
        assert!(!intro.terminada());

        intro.actualizar(0.02);
        assert!(intro.terminada());
    }
}

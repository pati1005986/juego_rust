//! Aspecto de la interfaz según el tramo de la partida.
//!
//! Cada tramo acompaña a lo que pasa en el juego: el mundo se vuelve extraño
//! (10-20), se agota (21-30) y despierta en el azul (31-40). El modo infinito
//! tiene el suyo. Además, `energia` hace reaccionar los paneles al momento:
//! enemigos alerta en la historia, combo en el infinito.

use crate::physics::{color_hsv, con_alfa, mezclar};
use ggez::graphics::{Color, DrawMode, MeshBuilder, Rect};
use ggez::GameResult;

/// Lado del píxel con el que se dibujan los bordes de los paneles.
pub const PIXEL: f32 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tramo {
    /// Niveles 1-9: la interfaz toma el color de las plataformas.
    Inicio,
    /// Niveles 10-20: pierde color y sufre interferencias.
    Extrano,
    /// Niveles 21-30: tonos gastados y paneles que lloran.
    Agotamiento,
    /// Niveles 31-40: azul frío, escarcha y latido.
    Azul,
    Infinito,
}

impl Tramo {
    pub fn de(nivel: u32, infinito: bool) -> Self {
        match nivel {
            _ if infinito => Self::Infinito,
            0..=9 => Self::Inicio,
            10..=20 => Self::Extrano,
            21..=30 => Self::Agotamiento,
            _ => Self::Azul,
        }
    }

    /// Título del cartel con el que se presenta, si `nivel` es donde empieza.
    pub fn titulo_al_entrar(nivel: u32, infinito: bool) -> Option<&'static str> {
        match nivel {
            _ if infinito => None,
            10 => Some("LO EXTRAÑO"),
            21 => Some("EL CANSANCIO"),
            31 => Some("EL DESPERTAR"),
            _ => None,
        }
    }

    /// Avance dentro del tramo: 0 en su primer nivel, 1 en el último.
    fn avance(self, nivel: u32) -> f32 {
        let (desde, hasta) = match self {
            Self::Inicio => (1, 9),
            Self::Extrano => (10, 20),
            Self::Agotamiento => (21, 30),
            Self::Azul => (31, 40),
            Self::Infinito => (1, 20),
        };
        (nivel.saturating_sub(desde) as f32 / (hasta - desde) as f32).min(1.0)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct EstiloUi {
    pub tramo: Tramo,
    avance: f32,
    energia: f32,
    hue: f32,
    saturacion: f32,
    valor: f32,
    /// Distancia en el círculo cromático entre el borde y sus detalles.
    desfase_acento: f32,
    /// Espacio libre bajo el panel, para lo que cuelga de él.
    holgura: f32,
}

impl EstiloUi {
    pub fn nuevo(nivel: u32, infinito: bool, hue_plataformas: f32, energia: f32) -> Self {
        let tramo = Tramo::de(nivel, infinito);
        let avance = tramo.avance(nivel);
        let (hue, saturacion, valor, desfase_acento) = match tramo {
            Tramo::Inicio => (hue_plataformas, 0.62, 0.88, 0.18),
            Tramo::Extrano => (0.80, 0.62 - 0.34 * avance, 0.86, 0.68),
            Tramo::Agotamiento => (0.09, 0.34 - 0.12 * avance, 0.80 - 0.08 * avance, 0.48),
            Tramo::Azul => (0.589, 0.72, 0.90, -0.09),
            Tramo::Infinito => (0.83, 0.70, 0.95, 0.30),
        };
        Self {
            tramo,
            avance,
            energia: energia.clamp(0.0, 1.0),
            hue,
            saturacion,
            valor,
            desfase_acento,
            holgura: 2.0 * PIXEL,
        }
    }

    pub fn con_holgura(mut self, holgura: f32) -> Self {
        self.holgura = holgura;
        self
    }

    /// En la historia, la alerta enemiga tiñe los bordes de rojo.
    fn alertar(&self, color: Color) -> Color {
        if self.tramo == Tramo::Infinito {
            color
        } else {
            mezclar(color, Color::new(0.95, 0.16, 0.18, color.a), self.energia * 0.7)
        }
    }

    pub fn base(&self, tiempo: f32, fase: f32) -> Color {
        let oscilacion = (tiempo * 1.3 + fase).sin() * 0.01;
        self.alertar(color_hsv(self.hue + oscilacion, self.saturacion, self.valor))
    }

    pub fn luz(&self) -> Color {
        let valor = (self.valor + 0.12).min(1.0);
        self.alertar(color_hsv(self.hue, self.saturacion * 0.726, valor))
    }

    pub fn acento(&self) -> Color {
        color_hsv(self.hue + self.desfase_acento, (self.saturacion * 1.13).min(1.0), 0.9)
    }

    pub fn brillo(&self) -> Color {
        color_hsv(self.hue + self.desfase_acento, 0.25, 1.0)
    }

    pub fn profundo(&self) -> Color {
        color_hsv(self.hue, self.saturacion, 0.22)
    }

    /// Opacidad de la línea de luz: cada tramo tiene su propio pulso.
    pub fn pulso(&self, tiempo: f32, fase: f32, seleccionado: bool) -> f32 {
        let (minimo, rango) = if seleccionado { (0.75, 0.25) } else { (0.55, 0.15) };
        let onda = match self.tramo {
            // Respiración lenta, sin fuerzas.
            Tramo::Agotamiento => 0.5 + 0.5 * (tiempo * 0.9 + fase).sin(),
            Tramo::Azul => latido(tiempo),
            _ if seleccionado => (tiempo * 4.0 + fase).sin().abs(),
            _ => (tiempo * 2.0 + fase).sin().abs(),
        };
        (minimo + rango * onda + 0.2 * self.energia).min(1.0)
    }

    /// Relleno translúcido de paneles y opciones.
    pub fn relleno(&self, elegido: bool) -> Color {
        if elegido {
            con_alfa(
                color_hsv(self.hue, (self.saturacion * 1.1).min(1.0), 0.50),
                crate::interfaz::OPACIDAD_PANEL_ELEGIDO,
            )
        } else {
            con_alfa(
                color_hsv(self.hue, self.saturacion * 0.8, 0.17),
                crate::interfaz::OPACIDAD_PANEL,
            )
        }
    }

    /// Relleno más opaco, para el HUD y el panel de ajustes.
    pub fn relleno_hud(&self) -> Color {
        con_alfa(self.relleno(false), crate::interfaz::OPACIDAD_PANEL_HUD)
    }

    pub fn texto(&self) -> Color {
        match self.tramo {
            Tramo::Inicio | Tramo::Infinito => Color::from_rgb(255, 245, 255),
            Tramo::Extrano => Color::from_rgb(238, 226, 246),
            Tramo::Agotamiento => Color::from_rgb(236, 224, 204),
            Tramo::Azul => Color::from_rgb(222, 240, 255),
        }
    }

    /// Títulos, puntaje y valor elegido.
    pub fn destacado(&self) -> Color {
        match self.tramo {
            Tramo::Inicio | Tramo::Infinito => Color::from_rgb(255, 220, 120),
            Tramo::Extrano => Color::from_rgb(240, 176, 255),
            Tramo::Agotamiento => Color::from_rgb(232, 190, 128),
            Tramo::Azul => Color::from_rgb(140, 206, 255),
        }
    }

    /// Dash cargado y valores de los ajustes.
    pub fn listo(&self) -> Color {
        match self.tramo {
            Tramo::Inicio => Color::from_rgb(140, 255, 220),
            Tramo::Extrano => Color::from_rgb(170, 236, 200),
            Tramo::Agotamiento => Color::from_rgb(168, 204, 214),
            Tramo::Azul => Color::from_rgb(150, 244, 255),
            Tramo::Infinito => Color::from_rgb(120, 255, 236),
        }
    }

    pub fn combo(&self) -> Color {
        match self.tramo {
            Tramo::Inicio | Tramo::Infinito => Color::from_rgb(255, 150, 230),
            Tramo::Extrano => Color::from_rgb(255, 160, 212),
            Tramo::Agotamiento => Color::from_rgb(240, 164, 132),
            Tramo::Azul => Color::from_rgb(178, 196, 255),
        }
    }

    /// Detalles propios del tramo, encima del panel ya dibujado. Se quedan en
    /// el borde para no tapar los textos.
    pub fn adornar(
        &self,
        malla: &mut MeshBuilder,
        rect: Rect,
        tiempo: f32,
        fase: f32,
    ) -> GameResult {
        match self.tramo {
            Tramo::Inicio => Ok(()),
            Tramo::Extrano => self.interferencias(malla, rect, tiempo, fase),
            Tramo::Agotamiento => self.lagrimas(malla, rect, tiempo, fase),
            Tramo::Azul => self.escarcha(malla, rect, tiempo),
            Tramo::Infinito => self.arcoiris(malla, rect, tiempo, fase),
        }
    }

    /// Muescas fijas en el borde y trozos que se desplazan de vez en cuando.
    fn interferencias(&self, malla: &mut MeshBuilder, r: Rect, tiempo: f32, fase: f32) -> GameResult {
        let semilla = (fase * 100.0) as u32;
        let muescas = 2 + (self.avance * 4.0) as u32;
        for i in 0..muescas {
            let x = r.x + rejilla(azar(semilla, i) * (r.w - 10.0 * PIXEL)) + 3.0 * PIXEL;
            let y = if i % 2 == 0 { r.y + PIXEL } else { r.y + r.h - 2.0 * PIXEL };
            bloque(malla, x, y, 2.0 * PIXEL, PIXEL, crate::interfaz::CONTORNO)?;
        }
        // Cinco cambios por segundo como mucho, y solo en trozos del borde.
        let cuadro = (tiempo * 5.0) as u32;
        let probabilidad = 0.18 + 0.22 * self.avance + 0.4 * self.energia;
        for i in 0..4 {
            let s = semilla.wrapping_add(cuadro.wrapping_mul(31));
            if azar(s, i) > probabilidad {
                continue;
            }
            let ancho = rejilla(r.w * (0.12 + 0.25 * azar(s, i + 10)));
            let x = r.x + rejilla(azar(s, i + 20) * (r.w - ancho));
            let salto = if azar(s, i + 30) < 0.5 { -2.0 } else { 2.0 } * PIXEL;
            let y = if i % 2 == 0 { r.y } else { r.y + r.h - PIXEL };
            let color = if i < 2 { self.acento() } else { self.luz() };
            bloque(malla, x + salto, y, ancho, PIXEL, con_alfa(color, 0.85))?;
        }
        Ok(())
    }

    /// Gotas que se forman en el borde inferior, se estiran y se secan.
    fn lagrimas(&self, malla: &mut MeshBuilder, r: Rect, tiempo: f32, fase: f32) -> GameResult {
        let semilla = (fase * 100.0) as u32 + 7;
        let cantidad = (r.w / 70.0).ceil() as u32 + (self.avance * 3.0) as u32;
        let color = self.acento();
        for i in 0..cantidad {
            let x = r.x
                + rejilla((i as f32 + 0.2 + 0.6 * azar(semilla, i)) * r.w / cantidad as f32)
                    .clamp(PIXEL, r.w - 2.0 * PIXEL);
            let ciclo = (tiempo * (0.16 + 0.12 * azar(semilla, i + 40)) + azar(semilla, i + 80)).fract();
            let largo = rejilla(self.holgura * (ciclo * 1.4).min(1.0));
            let alfa = 0.9 * ((1.0 - ciclo) * 4.0).min(1.0);
            if largo > 0.0 {
                bloque(malla, x, r.y + r.h - PIXEL, PIXEL, largo + PIXEL, con_alfa(color, alfa * 0.7))?;
                bloque(malla, x, r.y + r.h + largo - PIXEL, PIXEL, PIXEL, con_alfa(self.brillo(), alfa))?;
            }
        }
        Ok(())
    }

    /// Escarcha escalonada en las esquinas; crece con el nivel y con el latido
    /// se enciende.
    fn escarcha(&self, malla: &mut MeshBuilder, r: Rect, tiempo: f32) -> GameResult {
        let pasos = 3 + (self.avance * 3.0) as i32;
        let color = con_alfa(self.brillo(), 0.45 + 0.4 * latido(tiempo));
        for i in 0..pasos {
            let largo = (pasos - i) as f32 * PIXEL;
            let y = i as f32 * PIXEL;
            // Arriba a la izquierda y abajo a la derecha, como hielo que avanza.
            bloque(malla, r.x + PIXEL, r.y + PIXEL + y, largo, PIXEL, con_alfa(color, color.a / (1.0 + i as f32 * 0.5)))?;
            bloque(
                malla,
                r.x + r.w - PIXEL - largo,
                r.y + r.h - 2.0 * PIXEL - y,
                largo,
                PIXEL,
                con_alfa(color, color.a / (1.0 + i as f32 * 0.5)),
            )?;
        }
        Ok(())
    }

    /// Bloques de colores que recorren el borde; el combo los enciende.
    fn arcoiris(&self, malla: &mut MeshBuilder, r: Rect, tiempo: f32, fase: f32) -> GameResult {
        let paso = 4.0 * PIXEL;
        let interior = r.w - 2.0 * PIXEL;
        let cantidad = (interior / paso).ceil() as u32;
        let alfa = 0.55 + 0.45 * self.energia;
        for i in 0..cantidad {
            let x = i as f32 * paso;
            let ancho = paso.min(interior - x);
            let hue = self.hue + fase + i as f32 * 0.035;
            for (y, giro) in [(r.y + PIXEL, -0.22), (r.y + r.h - 2.0 * PIXEL, 0.22)] {
                let color = color_hsv(hue + tiempo * giro, 0.55 + 0.25 * self.energia, 1.0);
                bloque(malla, r.x + PIXEL + x, y, ancho, PIXEL, con_alfa(color, alfa))?;
            }
        }
        Ok(())
    }
}

/// Mismo latido doble que el fondo azul (`fondo::dibujar_azul`), de 0 a 1.
fn latido(tiempo: f32) -> f32 {
    let fase = (tiempo * 1.5).rem_euclid(std::f32::consts::TAU);
    (fase.sin().max(0.0).powi(16) + 0.55 * (fase - 1.1).sin().max(0.0).powi(16)).min(1.0)
}

fn rejilla(valor: f32) -> f32 {
    (valor / PIXEL).floor() * PIXEL
}

fn bloque(malla: &mut MeshBuilder, x: f32, y: f32, w: f32, h: f32, color: Color) -> GameResult {
    if w > 0.0 && h > 0.0 {
        malla.rectangle(DrawMode::fill(), Rect::new(x, y, w, h), color)?;
    }
    Ok(())
}

/// Ruido determinista en [0, 1): no consume el azar de la partida.
fn azar(semilla: u32, k: u32) -> f32 {
    let mut n = semilla.wrapping_mul(0x9E37_79B9) ^ k.wrapping_mul(0x85EB_CA6B);
    n = (n ^ (n >> 15)).wrapping_mul(0x2C1B_3C6D);
    n = (n ^ (n >> 12)).wrapping_mul(0x297A_2D39);
    ((n ^ (n >> 15)) >> 8) as f32 / (1 << 24) as f32
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const TRAMOS: [(u32, bool); 5] = [(5, false), (15, false), (25, false), (35, false), (25, true)];

    #[test]
    fn los_tramos_cambian_en_sus_niveles() {
        for (nivel, tramo) in [
            (1, Tramo::Inicio),
            (9, Tramo::Inicio),
            (10, Tramo::Extrano),
            (20, Tramo::Extrano),
            (21, Tramo::Agotamiento),
            (30, Tramo::Agotamiento),
            (31, Tramo::Azul),
            (40, Tramo::Azul),
        ] {
            assert_eq!(Tramo::de(nivel, false), tramo, "nivel {nivel}");
            assert_eq!(Tramo::de(nivel, true), Tramo::Infinito);
        }
    }

    #[test]
    fn el_titulo_aparece_justo_al_cambiar_de_tramo() {
        for nivel in 2..=40 {
            let cambia = Tramo::de(nivel, false) != Tramo::de(nivel - 1, false);
            assert_eq!(Tramo::titulo_al_entrar(nivel, false).is_some(), cambia, "nivel {nivel}");
            assert_eq!(Tramo::titulo_al_entrar(nivel, true), None);
        }
    }

    #[test]
    fn los_textos_son_claros_en_todos_los_tramos() {
        for (nivel, infinito) in TRAMOS {
            let e = EstiloUi::nuevo(nivel, infinito, 0.4, 0.0);
            for c in [e.texto(), e.destacado(), e.listo(), e.combo()] {
                let luz = 0.299 * c.r + 0.587 * c.g + 0.114 * c.b;
                assert!(luz > 0.65, "{:?}: {c:?}", e.tramo);
            }
        }
    }

    #[test]
    fn la_alerta_enrojece_la_historia_pero_no_el_infinito() {
        for (nivel, infinito) in TRAMOS {
            let calma = EstiloUi::nuevo(nivel, infinito, 0.4, 0.0).luz();
            let alerta = EstiloUi::nuevo(nivel, infinito, 0.4, 1.0).luz();
            assert_eq!(alerta.g < calma.g, !infinito);
        }
    }

    #[test]
    fn los_adornos_se_dibujan_en_cualquier_momento() {
        for (nivel, infinito) in TRAMOS {
            let e = EstiloUi::nuevo(nivel, infinito, 0.4, 0.5).con_holgura(18.0);
            for cuadro in 0..600 {
                let mut malla = MeshBuilder::new();
                for (w, h) in [(132.0, 50.0), (660.0, 492.0), (105.0, 33.0)] {
                    e.adornar(&mut malla, Rect::new(24.0, 16.0, w, h), cuadro as f32 / 20.0, 0.6)
                        .unwrap();
                }
            }
        }
    }
}

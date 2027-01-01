//! Animaciones de la interfaz: entrada de los menús, salto del dash, cartel de
//! tramo y barra de récord.
//!
//! Solo afectan al dibujo. Los menús responden al teclado desde el primer
//! instante, aunque todavía estén entrando.

use crate::game::EstadoJuego;

const ENTRADA_MS: f64 = 260.0;
const SALTO_DASH_MS: f64 = 320.0;
/// Parte del recorrido pendiente que avanza la barra en cada paso de física.
const SUAVIZADO_BARRA: f32 = 0.06;

pub struct AnimacionUi {
    estado: EstadoJuego,
    estado_desde_ms: f64,
    dash_listo: bool,
    dash_listo_desde_ms: f64,
    barra_record: f32,
}

impl Default for AnimacionUi {
    fn default() -> Self {
        Self {
            estado: EstadoJuego::AdvertenciaFotosensibilidad,
            estado_desde_ms: 0.0,
            dash_listo: true,
            dash_listo_desde_ms: f64::NEG_INFINITY,
            barra_record: 0.0,
        }
    }
}

impl AnimacionUi {
    /// Al empezar una partida: dash cargado, sin salto, y barra vacía.
    pub fn reiniciar_partida(&mut self) {
        self.dash_listo = true;
        self.dash_listo_desde_ms = f64::NEG_INFINITY;
        self.barra_record = 0.0;
    }

    pub fn actualizar(
        &mut self,
        ahora_ms: f64,
        estado: EstadoJuego,
        dash_listo: bool,
        avance_record: f32,
    ) {
        if estado != self.estado {
            self.estado = estado;
            self.estado_desde_ms = ahora_ms;
        }
        if estado == EstadoJuego::Jugando {
            if dash_listo && !self.dash_listo {
                self.dash_listo_desde_ms = ahora_ms;
            }
            self.dash_listo = dash_listo;
        }
        self.barra_record += (avance_record - self.barra_record) * SUAVIZADO_BARRA;
    }

    /// Cuánto ha entrado el menú de `estado` (0 fuera, 1 en su sitio). La pieza
    /// `indice` sale un poco después que la anterior.
    pub fn entrada(&self, ahora_ms: f64, estado: EstadoJuego, indice: usize) -> f32 {
        // Se acaba de cambiar de estado y aún no ha pasado un paso de física.
        if estado != self.estado {
            return 0.0;
        }
        let edad = ahora_ms - self.estado_desde_ms - indice as f64 * 45.0;
        frenar((edad / ENTRADA_MS) as f32)
    }

    /// Altura del salto del icono al recargarse el dash (0 a 1).
    pub fn salto_dash(&self, ahora_ms: f64) -> f32 {
        let avance = ((ahora_ms - self.dash_listo_desde_ms) / SALTO_DASH_MS).clamp(0.0, 1.0) as f32;
        (avance * std::f32::consts::PI).sin().max(0.0)
    }

    pub fn barra_record(&self) -> f32 {
        self.barra_record
    }
}

/// Apertura del cartel de tramo (0 a 1): se abre, se mantiene y se cierra.
pub fn apertura_cartel(restante: i32, duracion: i32) -> f32 {
    let transcurrido = (duracion - restante) as f32;
    frenar(transcurrido / 16.0).min(frenar(restante as f32 / 16.0))
}

/// Sale rápido y frena al llegar.
fn frenar(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use EstadoJuego::{Ajustes, Jugando, Pausa};

    #[test]
    fn el_menu_entra_al_abrirse_sin_mostrarse_antes_de_tiempo() {
        let mut a = AnimacionUi::default();
        a.actualizar(1000.0, Jugando, true, 0.0);
        // Recién pulsada la pausa, antes del siguiente paso de física.
        assert_eq!(a.entrada(5000.0, Pausa, 0), 0.0);
        a.actualizar(5000.0, Pausa, true, 0.0);
        assert_eq!(a.entrada(5000.0, Pausa, 0), 0.0);
        let (primera, segunda) = (a.entrada(5100.0, Pausa, 0), a.entrada(5100.0, Pausa, 1));
        assert!(primera > segunda && segunda > 0.0);
        assert_eq!(a.entrada(6000.0, Pausa, 3), 1.0);
        a.actualizar(6000.0, Ajustes, true, 0.0);
        assert_eq!(a.entrada(6000.0, Ajustes, 0), 0.0);
    }

    #[test]
    fn el_dash_salta_solo_al_recargarse() {
        let mut a = AnimacionUi::default();
        a.actualizar(0.0, Jugando, true, 0.0);
        assert_eq!(a.salto_dash(50.0), 0.0);
        a.actualizar(100.0, Jugando, false, 0.0);
        assert_eq!(a.salto_dash(150.0), 0.0);
        a.actualizar(200.0, Jugando, true, 0.0);
        assert!(a.salto_dash(200.0 + SALTO_DASH_MS / 2.0) > 0.99);
        assert!(a.salto_dash(200.0 + SALTO_DASH_MS) < 0.001);
    }

    #[test]
    fn el_cartel_se_abre_y_se_cierra_del_todo() {
        assert_eq!(apertura_cartel(150, 150), 0.0);
        assert_eq!(apertura_cartel(75, 150), 1.0);
        assert_eq!(apertura_cartel(0, 150), 0.0);
    }

    #[test]
    fn la_barra_llega_a_su_valor() {
        let mut a = AnimacionUi::default();
        for paso in 0..200 {
            a.actualizar(paso as f64 * 16.0, Jugando, true, 0.5);
        }
        assert!((a.barra_record() - 0.5).abs() < 0.001);
        a.reiniciar_partida();
        assert_eq!(a.barra_record(), 0.0);
    }
}

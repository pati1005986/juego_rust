//! Efectos psicodélicos de pantalla completa (solo con gráficos altos).
//!
//! Aquí se decide *cuánto* se deforma la pantalla en cada paso de física; el
//! *cómo* está en `assets/shaders/crt.wgsl`. Con todos los parámetros a cero
//! el shader produce la misma imagen que sin efectos.
//!
//! No hay destellos ni cambios bruscos de brillo, y mientras se juega el
//! desplazamiento no pasa de [`LIMITE_JUGANDO`]: lo que se ve sigue
//! coincidiendo con las colisiones.

use ggez::glam::Vec2;

/// Desplazamiento máximo en píxeles lógicos mientras se controla al jugador.
pub const LIMITE_JUGANDO: f32 = 4.0;
/// Ídem en muertes y transiciones, donde no hay nada que esquivar.
pub const LIMITE_CINEMATICA: f32 = 14.0;

const ONDULACION_JUGANDO: f32 = 2.5;
const ONDULACION_TRANSICION: f32 = 7.0;
/// Giro de tono máximo (radianes). Oscila en vez de dar la vuelta completa
/// para que enemigos, trampas y personaje sigan siendo reconocibles.
const TONO_MAXIMO: f32 = 0.7;
const VELOCIDAD_TONO: f32 = 0.5;
const ABERRACION_MAXIMA: f32 = 7.0;
const DURACION_ONDA: f32 = 0.7;
const RADIO_ONDA: f32 = 620.0;
const SUAVIZADO: f32 = 0.06;

/// Situación del juego que fija el nivel base de los efectos.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Escena {
    /// Cinemáticas y textos que hay que leer: sin ondulación ni tono.
    Quieta,
    Jugando { nivel: u32, infinito: bool },
    Transicion,
    GameOver,
    /// Menú y ajustes: vista previa suave.
    Menu,
}

/// Valores que recibe el shader (distancias en píxeles lógicos).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Deformacion {
    pub tiempo: f32,
    pub ondulacion: f32,
    pub limite: f32,
    pub tono: f32,
    pub aberracion_radial: f32,
    pub choque_centro: Vec2,
    pub choque_radio: f32,
    pub choque_fuerza: f32,
    pub choque_aberracion: f32,
}

#[derive(Debug, Clone, Copy)]
struct Onda {
    centro: Vec2,
    tiempo: f32,
    fuerza: f32,
}

#[derive(Debug, Clone, Default)]
pub struct Psicodelia {
    tiempo: f32,
    ondulacion: f32,
    tono: f32,
    limite: f32,
    golpe: f32,
    onda: Option<Onda>,
}

impl Psicodelia {
    /// Olvida golpes y ondas pendientes (al empezar una partida).
    pub fn reiniciar(&mut self) {
        self.golpe = 0.0;
        self.onda = None;
    }

    /// Separa los colores de golpe; `fuerza` va de 0 a 1.
    pub fn golpear(&mut self, fuerza: f32) {
        self.golpe = self.golpe.max(fuerza.clamp(0.0, 1.0));
    }

    /// Lanza un anillo que deforma la pantalla desde `centro`.
    pub fn lanzar_onda(&mut self, centro: Vec2, fuerza: f32) {
        self.onda = Some(Onda {
            centro,
            tiempo: 0.0,
            fuerza,
        });
    }

    pub fn actualizar(&mut self, dt: f32, escena: Escena) {
        self.tiempo += dt;
        self.golpe *= 0.92;
        if self.golpe < 0.01 {
            self.golpe = 0.0;
        }
        if let Some(onda) = &mut self.onda {
            onda.tiempo += dt;
            if onda.tiempo >= DURACION_ONDA {
                self.onda = None;
            }
        }

        let (ondulacion, tono, limite) = match escena {
            Escena::Quieta => (0.0, 0.0, LIMITE_JUGANDO),
            Escena::Jugando { infinito: true, .. } => {
                (ONDULACION_JUGANDO, 1.0, LIMITE_JUGANDO)
            }
            Escena::Jugando { nivel, .. } => {
                let avance = (nivel as f32 / crate::game::NIVEL_FINAL as f32).min(1.0);
                (ONDULACION_JUGANDO * (0.2 + 0.8 * avance), 0.3 * avance, LIMITE_JUGANDO)
            }
            Escena::Transicion => (ONDULACION_TRANSICION, 0.6, LIMITE_CINEMATICA),
            Escena::GameOver => (ONDULACION_JUGANDO, 0.6, LIMITE_CINEMATICA),
            Escena::Menu => (ONDULACION_JUGANDO, 0.6, LIMITE_JUGANDO),
        };
        self.ondulacion += (ondulacion - self.ondulacion) * SUAVIZADO;
        self.tono += (tono - self.tono) * SUAVIZADO;
        // El límite no se suaviza: al recuperar el control debe regir ya.
        self.limite = limite;
    }

    /// `intensidad` es la del ajuste: 0 desactiva todos los efectos.
    pub fn deformacion(&self, intensidad: f32) -> Deformacion {
        if intensidad <= 0.0 {
            return Deformacion::default();
        }
        let mut salida = Deformacion {
            tiempo: self.tiempo,
            ondulacion: self.ondulacion * intensidad,
            limite: self.limite * intensidad,
            tono: (self.tiempo * VELOCIDAD_TONO).sin() * TONO_MAXIMO * self.tono * intensidad,
            aberracion_radial: self.golpe * ABERRACION_MAXIMA * intensidad,
            ..Deformacion::default()
        };
        if let Some(onda) = self.onda {
            let avance = (onda.tiempo / DURACION_ONDA).clamp(0.0, 1.0);
            let apagado = (1.0 - avance) * intensidad;
            salida.choque_centro = onda.centro;
            // Sale rápido y frena.
            salida.choque_radio = RADIO_ONDA * (1.0 - (1.0 - avance).powi(2));
            salida.choque_fuerza = onda.fuerza * apagado;
            salida.choque_aberracion = onda.fuerza * 0.6 * apagado;
        }
        salida
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn avanzar(p: &mut Psicodelia, pasos: usize, escena: Escena) {
        for _ in 0..pasos {
            p.actualizar(DT, escena);
        }
    }

    #[test]
    fn intensidad_cero_no_deforma_nada() {
        let mut p = Psicodelia::default();
        p.golpear(1.0);
        p.lanzar_onda(Vec2::new(400.0, 300.0), 14.0);
        avanzar(&mut p, 10, Escena::Transicion);
        assert_eq!(p.deformacion(0.0), Deformacion::default());
    }

    #[test]
    fn la_ondulacion_crece_con_el_nivel() {
        let ondulacion = |nivel| {
            let mut p = Psicodelia::default();
            avanzar(&mut p, 300, Escena::Jugando { nivel, infinito: false });
            p.deformacion(1.0).ondulacion
        };
        assert!(ondulacion(1) < ondulacion(20));
        assert!(ondulacion(20) < ondulacion(40));
        assert!(ondulacion(40) <= ONDULACION_JUGANDO);
    }

    #[test]
    fn al_recuperar_el_control_rige_el_limite_de_juego() {
        let mut p = Psicodelia::default();
        avanzar(&mut p, 120, Escena::Transicion);
        assert_eq!(p.deformacion(1.0).limite, LIMITE_CINEMATICA);
        avanzar(&mut p, 1, Escena::Jugando { nivel: 5, infinito: true });
        assert_eq!(p.deformacion(1.0).limite, LIMITE_JUGANDO);
    }

    #[test]
    fn golpes_y_ondas_se_apagan_solos() {
        let mut p = Psicodelia::default();
        p.golpear(1.0);
        p.lanzar_onda(Vec2::ZERO, 10.0);
        avanzar(&mut p, 5, Escena::Quieta);
        let d = p.deformacion(1.0);
        assert!(d.aberracion_radial > 0.0 && d.choque_fuerza > 0.0);
        avanzar(&mut p, 120, Escena::Quieta);
        let d = p.deformacion(1.0);
        assert_eq!((d.aberracion_radial, d.choque_fuerza), (0.0, 0.0));
    }
}

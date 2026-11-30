//! Enemigos y su IA.
//!
//! * [`EntidadGris`]: presencia gris con percepción (vista con línea de
//!   visión real y oído), memoria y una máquina de estados legible:
//!   `Patrulla -> Sospecha -> Persecucion -> Busqueda -> Espera -> Patrulla`.
//!   Salta huecos al patrullar y al perseguir.
//! * [`PerseguidorSepia`]: desde el nivel 30, un clon en negativo del
//!   jugador que lo persigue usando la **misma física** que el jugador
//!   (lo pilota una IA a través de [`EntradaJugador`]). Si lo alcanza, se le
//!   sube encima, lo vuelve pesado y, si no se libra a tiempo, la partida
//!   termina. En el modo infinito el agarre otorga un potenciador.

use crate::game::{ALTO, ANCHO};
use crate::physics::{con_alfa, desaturar, suavizar, Plataforma, Rectangulo};
use crate::player::{EntradaJugador, Jugador, Sonido};
use ggez::glam::Vec2;
use ggez::graphics::{self, Canvas, Color, DrawMode, MeshBuilder};
use ggez::{Context, GameResult};
use rand::seq::SliceRandom;
use rand::Rng;
use std::f32::consts::TAU;

// ---------------------------------------------------------------------------
// Entidad gris
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoIA {
    Patrulla,
    Sospecha,
    Persecucion,
    Busqueda,
    Espera,
}

#[derive(Debug, Clone, Copy)]
struct Polvo {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    vida: i32,
}

#[derive(Debug, Clone)]
pub struct EntidadGris {
    pub rect: Rectangulo,
    vel_x: f32,
    vel_y: f32,
    resto_x: f32,
    velocidad_patrulla: f32,
    velocidad_persecucion: f32,
    rango_deteccion: f32,
    pub en_suelo: bool,
    pub plataforma_actual: Option<usize>,
    direccion: i32,
    fase: f32,
    pub activa: bool,
    derrotado: bool,
    reloj: u32,
    enfriamiento_grunido: i32,

    // --- IA ---
    pub estado: EstadoIA,
    sospecha: f32,
    cuadros_estado: i32,
    direccion_siguiente: i32,
    memoria: Option<(i32, i32)>,
    cuadros_memoria: i32,
    cuadros_exclamacion: i32,
    mirada_x: f32,
    mirada_y: f32,
    intensidad_alerta: f32,

    // --- Salto ---
    temporizador_salto: i32,
    cuadros_anticipacion: i32,
    saltando_hacia: i32,
    cuadros_aterrizaje: i32,
    polvo: Vec<Polvo>,
    fase_paso: f32,

    pub sonidos: Vec<Sonido>,
}

impl EntidadGris {
    const ANCHO: i32 = 32;
    const ALTO: i32 = 58;
    const TIEMPO_REACCION: f32 = 14.0;
    const TIEMPO_MEMORIA: i32 = 100;
    const TOLERANCIA_CONO: i32 = 26;
    const RADIO_OIDO: f32 = 70.0;
    const DISTANCIA_ALERTA_MAXIMA: f32 = 45.0;
    const FUERZA_SALTO: f32 = -11.5;
    const ENFRIAMIENTO_SALTO: i32 = 30;
    const DISTANCIA_MAX_SALTO_PATRULLA: i32 = 78;
    const ALTURA_MIN_SALTO_PERSECUCION: i32 = 42;
    const ALTURA_MAX_SALTO_PERSECUCION: i32 = 160;
    const ANTICIPACION_TOTAL: i32 = 7;
    const ATERRIZAJE_TOTAL: i32 = 9;

    pub fn nueva(
        rng: &mut impl Rng,
        x: i32,
        y: i32,
        velocidad_patrulla: f32,
        velocidad_persecucion: f32,
        rango_deteccion: f32,
    ) -> Self {
        let direccion = if rng.gen_bool(0.5) { 1 } else { -1 };
        Self {
            rect: Rectangulo::nuevo(x, y, Self::ANCHO, Self::ALTO),
            vel_x: 0.0,
            vel_y: 0.0,
            resto_x: 0.0,
            velocidad_patrulla,
            velocidad_persecucion,
            rango_deteccion,
            en_suelo: false,
            plataforma_actual: None,
            direccion,
            fase: rng.gen_range(0.0..TAU),
            activa: true,
            derrotado: false,
            reloj: 0,
            enfriamiento_grunido: rng.gen_range(144..288),
            estado: EstadoIA::Patrulla,
            sospecha: 0.0,
            cuadros_estado: 0,
            direccion_siguiente: direccion,
            memoria: None,
            cuadros_memoria: 0,
            cuadros_exclamacion: 0,
            mirada_x: direccion as f32,
            mirada_y: 0.0,
            intensidad_alerta: 0.0,
            temporizador_salto: 0,
            cuadros_anticipacion: 0,
            saltando_hacia: direccion,
            cuadros_aterrizaje: 0,
            polvo: Vec::new(),
            fase_paso: 0.0,
            sonidos: Vec::new(),
        }
    }

    pub fn nivel_alerta(&self) -> f32 {
        self.intensidad_alerta
    }

    /// Lanza al enemigo fuera de la pantalla tras recibir un golpe.
    pub fn derrotar(&mut self, direccion: i32) -> bool {
        if !self.activa || self.derrotado {
            return false;
        }
        self.derrotado = true;
        self.estado = EstadoIA::Patrulla;
        self.sospecha = 0.0;
        self.intensidad_alerta = 0.0;
        self.vel_x = 8.0 * if direccion >= 0 { 1.0 } else { -1.0 };
        self.vel_y = -9.0;
        self.resto_x = 0.0;
        self.en_suelo = false;
        self.plataforma_actual = None;
        true
    }

    fn grunir(&mut self) {
        if self.enfriamiento_grunido <= 0 {
            self.sonidos.push(Sonido::Grunido);
            self.enfriamiento_grunido = 60;
        }
    }

    // --- Percepción ---------------------------------------------------

    /// `false` si alguna plataforma sólida corta la línea ojos -> jugador.
    fn linea_de_vision(&self, objetivo: &Rectangulo, plataformas: &[Plataforma]) -> bool {
        let ojos = Vec2::new(self.rect.centro_x() as f32, (self.rect.arriba() + 14) as f32);
        let blanco = objetivo.centro();
        !plataformas
            .iter()
            .filter(|p| !p.es_trampa)
            .any(|p| p.rect_colision().corta_segmento(ojos, blanco))
    }

    fn percibir(&self, objetivo: &Rectangulo, plataformas: &[Plataforma]) -> (bool, bool, f32) {
        let dx = objetivo.centro_x() - self.rect.centro_x();
        let dy = objetivo.centro_y() - self.rect.centro_y();
        let distancia = ((dx * dx + dy * dy) as f32).sqrt();
        let en_rango = (dx.abs() as f32) < self.rango_deteccion && dy.abs() < 80;
        let de_frente = dx * self.direccion >= -Self::TOLERANCIA_CONO || self.estado == EstadoIA::Persecucion;
        let ve = en_rango && de_frente && self.linea_de_vision(objetivo, plataformas);
        let oye = !ve && distancia < Self::RADIO_OIDO;
        (ve, oye, distancia)
    }

    fn destino(&self, objetivo: Option<&Rectangulo>, ve: bool) -> Option<(i32, i32)> {
        match objetivo {
            Some(o) if ve => Some((o.centro_x(), o.centro_y())),
            _ => self.memoria,
        }
    }

    // --- Cognición ----------------------------------------------------

    fn cambiar(&mut self, rng: &mut impl Rng, nuevo: EstadoIA, siguiente: Option<i32>) {
        let anterior = self.estado;
        self.estado = nuevo;
        match nuevo {
            EstadoIA::Espera => {
                self.cuadros_estado = rng.gen_range(40..=70);
                self.direccion_siguiente = siguiente.unwrap_or(-self.direccion);
            }
            EstadoIA::Busqueda => {
                self.cuadros_estado = 81;
                self.sospecha = 0.5;
            }
            EstadoIA::Persecucion if anterior != EstadoIA::Persecucion => {
                if anterior != EstadoIA::Busqueda {
                    self.cuadros_exclamacion = 30;
                }
                self.cuadros_memoria = Self::TIEMPO_MEMORIA;
                self.grunir();
            }
            EstadoIA::Patrulla => self.sospecha = 0.0,
            _ => {}
        }
    }

    fn pensar(&mut self, rng: &mut impl Rng, ve: bool, oye: bool, objetivo: &Rectangulo, dx_real: i32) {
        use EstadoIA::*;
        let paso = 1.0 / Self::TIEMPO_REACCION;
        if ve {
            self.memoria = Some((objetivo.centro_x(), objetivo.centro_y()));
            self.cuadros_memoria = Self::TIEMPO_MEMORIA;
            self.sospecha = (self.sospecha + paso).min(1.0);
        } else if oye {
            self.memoria = Some((objetivo.centro_x(), objetivo.centro_y()));
            self.cuadros_memoria = self.cuadros_memoria.max(Self::TIEMPO_MEMORIA / 2);
            self.sospecha = (self.sospecha + paso * 0.5).min(1.0);
            if matches!(self.estado, Patrulla | Espera) {
                self.direccion = if dx_real > 0 { 1 } else { -1 };
            }
        } else if !matches!(self.estado, Persecucion | Busqueda) {
            self.sospecha = (self.sospecha - paso * 0.5).max(0.0);
        }

        match self.estado {
            Patrulla | Espera | Sospecha if self.sospecha >= 1.0 => self.cambiar(rng, Persecucion, None),
            Patrulla | Espera if self.sospecha > 0.25 && (ve || oye) => self.cambiar(rng, Sospecha, None),
            Sospecha if self.sospecha <= 0.05 => self.cambiar(rng, Patrulla, None),
            Persecucion if !ve => {
                self.cuadros_memoria -= 1;
                let llego = self.memoria.is_some_and(|(mx, _)| (mx - self.rect.centro_x()).abs() < 10);
                if llego || self.cuadros_memoria <= 0 {
                    self.cambiar(rng, Busqueda, None);
                }
            }
            Busqueda if self.sospecha >= 1.0 => self.cambiar(rng, Persecucion, None),
            _ => {}
        }
    }

    /// Dirección a la que saltar si el suelo se acaba y hay otra plataforma
    /// alcanzable; si no, `None`.
    fn buscar_salto_de_borde(&self, plataformas: &[Plataforma]) -> Option<i32> {
        let actual = self.plataforma_actual?;
        let borde = plataformas[actual].rect;
        let cerca_del_borde = (self.direccion > 0 && self.rect.derecha() >= borde.derecha() - 4)
            || (self.direccion < 0 && self.rect.izquierda() <= borde.izquierda() + 4);
        if !cerca_del_borde {
            return None;
        }
        plataformas
            .iter()
            .enumerate()
            .filter(|(i, p)| *i != actual && !p.es_trampa)
            .any(|(_, p)| {
                let hueco = if self.direccion > 0 {
                    p.rect.izquierda() - borde.derecha()
                } else {
                    borde.izquierda() - p.rect.derecha()
                };
                let diferencia_altura = p.rect.arriba() - borde.arriba();
                0 < hueco && hueco <= Self::DISTANCIA_MAX_SALTO_PATRULLA && (-70..=34).contains(&diferencia_altura)
            })
            .then_some(self.direccion)
    }

    fn actualizar_mirada(&mut self, destino: Option<(i32, i32)>) {
        use EstadoIA::*;
        let (obj_x, obj_y) = match (self.estado, destino) {
            (Persecucion | Sospecha, Some((x, y))) => (
                ((x - self.rect.centro_x()) as f32 / 50.0).clamp(-1.0, 1.0),
                ((y - self.rect.centro_y()) as f32 / 50.0).clamp(-1.0, 1.0),
            ),
            (Espera | Busqueda, _) => ((self.reloj as f32 * 0.09 + self.fase).sin(), 0.0),
            _ => (self.direccion as f32, 0.0),
        };
        self.mirada_x += (obj_x - self.mirada_x) * 0.25;
        self.mirada_y += (obj_y - self.mirada_y) * 0.25;
    }

    // --- Movimiento ---------------------------------------------------

    /// Percibe, decide y se mueve (un paso de física).
    pub fn mover(&mut self, plataformas: &[Plataforma], objetivo: Option<&Rectangulo>, rng: &mut impl Rng) {
        use EstadoIA::*;
        if !self.activa {
            return;
        }
        if self.derrotado {
            self.rect.x += self.vel_x.round() as i32;
            self.rect.y += self.vel_y.round() as i32;
            self.vel_y += 0.65;
            self.vel_x *= 0.985;
            if self.rect.derecha() < -50 || self.rect.izquierda() > ANCHO + 50 || self.rect.arriba() > ALTO + 50 {
                self.activa = false;
            }
            return;
        }

        self.reloj += 1;
        self.temporizador_salto = (self.temporizador_salto - 1).max(0);
        self.cuadros_exclamacion = (self.cuadros_exclamacion - 1).max(0);
        self.enfriamiento_grunido -= 1;

        // 1. Percepción.
        let (mut ve, mut oye, mut distancia, mut dx_real) = (false, false, f32::INFINITY, 0);
        if let Some(o) = objetivo {
            dx_real = o.centro_x() - self.rect.centro_x();
            (ve, oye, distancia) = self.percibir(o, plataformas);
        }

        // 2. Cognición.
        if let Some(o) = objetivo {
            self.pensar(rng, ve, oye, o, dx_real);
            if self.estado == Persecucion && self.enfriamiento_grunido <= 0 {
                self.grunir();
                self.enfriamiento_grunido = rng.gen_range(168..312);
            }
            let rango_aviso = self.rango_deteccion.max(Self::DISTANCIA_ALERTA_MAXIMA + 1.0);
            let crudo = (rango_aviso - distancia) / (rango_aviso - Self::DISTANCIA_ALERTA_MAXIMA);
            self.intensidad_alerta = crudo.clamp(0.0, 1.0);
        } else {
            self.intensidad_alerta = 0.0;
        }
        let destino = self.destino(objetivo, ve);
        self.actualizar_mirada(destino);

        // 3. Qué quiere hacer este cuadro.
        let mut moviendo = false;
        let mut velocidad = self.velocidad_patrulla;
        let mut dy = 0;
        match self.estado {
            Patrulla => {
                moviendo = true;
                if self.en_suelo && self.cuadros_anticipacion == 0 && rng.gen::<f32>() < 0.0015 {
                    let siguiente = if rng.gen_bool(0.5) { 1 } else { -1 };
                    self.cambiar(rng, Espera, Some(siguiente));
                    moviendo = false;
                }
            }
            Persecucion => {
                velocidad = self.velocidad_persecucion;
                if let Some((x, y)) = destino {
                    let dx = x - self.rect.centro_x();
                    dy = y - self.rect.centro_y();
                    if dx.abs() > 6 {
                        self.direccion = if dx > 0 { 1 } else { -1 };
                        moviendo = true;
                    }
                }
            }
            Sospecha => {
                if let Some((x, _)) = destino {
                    self.direccion = if x > self.rect.centro_x() { 1 } else { -1 };
                }
            }
            Espera => {
                self.cuadros_estado -= 1;
                if self.cuadros_estado == 30 {
                    self.direccion = self.direccion_siguiente;
                }
                if self.cuadros_estado <= 0 {
                    self.cambiar(rng, Patrulla, None);
                }
            }
            Busqueda => {
                self.cuadros_estado -= 1;
                if self.cuadros_estado % 27 == 0 {
                    self.direccion *= -1;
                }
                if self.cuadros_estado <= 0 {
                    self.cambiar(rng, Espera, None);
                }
            }
        }

        // 4. Salto (anticipación -> impulso).
        if self.cuadros_anticipacion > 0 {
            self.cuadros_anticipacion -= 1;
            moviendo = false;
            self.vel_x = 0.0;
            if self.cuadros_anticipacion == 0 && self.en_suelo {
                self.vel_y = Self::FUERZA_SALTO;
                self.en_suelo = false;
                self.direccion = self.saltando_hacia;
                self.temporizador_salto = Self::ENFRIAMIENTO_SALTO;
                let velocidad_salto =
                    if self.estado == Persecucion { self.velocidad_persecucion } else { self.velocidad_patrulla };
                self.vel_x = self.direccion as f32 * velocidad_salto;
            }
        } else if self.en_suelo && self.temporizador_salto <= 0 {
            let candidato = match self.estado {
                Persecucion => {
                    let cerca = destino.is_some_and(|(x, _)| (x - self.rect.centro_x()).abs() < 140);
                    if (-Self::ALTURA_MAX_SALTO_PERSECUCION..=-Self::ALTURA_MIN_SALTO_PERSECUCION).contains(&dy) && cerca {
                        Some(self.direccion)
                    } else if dy <= 60 {
                        self.buscar_salto_de_borde(plataformas)
                    } else {
                        None
                    }
                }
                Patrulla => self.buscar_salto_de_borde(plataformas),
                _ => None,
            };
            if let Some(direccion) = candidato {
                self.cuadros_anticipacion = Self::ANTICIPACION_TOTAL;
                self.saltando_hacia = direccion;
            }
        }

        // 5. Velocidad con inercia.
        let objetivo_vx = if moviendo { velocidad * self.direccion as f32 } else { 0.0 };
        if self.en_suelo {
            let acel = if objetivo_vx == 0.0 {
                0.45
            } else if objetivo_vx * self.vel_x < 0.0 {
                0.55
            } else {
                0.3
            };
            self.vel_x += (objetivo_vx - self.vel_x).clamp(-acel, acel);
        } else if moviendo {
            self.vel_x = objetivo_vx;
        }
        if self.en_suelo && self.vel_x.abs() > 0.05 {
            self.fase_paso += self.vel_x.abs() * 0.17;
        }
        if self.en_suelo {
            if let Some(indice) = self.plataforma_actual {
                let (dx, dy) = plataformas[indice].desplazamiento_reciente;
                self.rect.x += dx;
                self.rect.y += dy;
            }
        }

        // 6. Física.
        self.vel_y += 0.6;
        let dy_mov = self.vel_y;
        self.resto_x += self.vel_x;
        let paso = self.resto_x as i32;
        self.resto_x -= paso as f32;
        self.rect.x += paso;
        for (indice, plataforma) in plataformas.iter().enumerate() {
            let hitbox = plataforma.rect_colision();
            if !self.rect.colisiona(&hitbox) || (self.en_suelo && self.plataforma_actual == Some(indice)) {
                continue;
            }
            if paso > 0 {
                self.rect.fijar_derecha(hitbox.izquierda());
            } else if paso < 0 {
                self.rect.x = hitbox.derecha();
            }
            self.vel_x = 0.0;
            self.resto_x = 0.0;
            if self.estado != Persecucion {
                self.direccion *= -1;
            }
        }

        let estaba_en_suelo = self.en_suelo;
        self.rect.y += dy_mov as i32;
        self.en_suelo = false;
        self.plataforma_actual = None;
        for (indice, plataforma) in plataformas.iter().enumerate() {
            let hitbox = plataforma.rect_colision();
            if !self.rect.colisiona(&hitbox) {
                continue;
            }
            if dy_mov > 0.0 {
                self.rect.fijar_abajo(hitbox.arriba());
                self.vel_y = 0.0;
                self.en_suelo = true;
                self.plataforma_actual = Some(indice);
            } else if dy_mov < 0.0 {
                self.rect.y = hitbox.abajo();
                self.vel_y = 0.0;
            }
        }
        if !self.en_suelo && self.vel_y >= 0.0 {
            let sonda = self.rect.desplazado(0, 1);
            if let Some((indice, hitbox)) = plataformas
                .iter()
                .enumerate()
                .map(|(i, p)| (i, p.rect_colision()))
                .find(|(_, hb)| sonda.colisiona(hb))
            {
                self.rect.fijar_abajo(hitbox.arriba());
                self.vel_y = 0.0;
                self.en_suelo = true;
                self.plataforma_actual = Some(indice);
            }
        }

        if self.en_suelo && !estaba_en_suelo {
            self.cuadros_aterrizaje = Self::ATERRIZAJE_TOTAL;
            for desplazamiento in [-10.0, 0.0, 10.0] {
                self.polvo.push(Polvo {
                    x: self.rect.centro_x() as f32 + desplazamiento,
                    y: self.rect.abajo() as f32,
                    vx: desplazamiento * 0.15,
                    vy: -1.2,
                    vida: 14,
                });
            }
        } else if self.cuadros_aterrizaje > 0 {
            self.cuadros_aterrizaje -= 1;
        }
        self.polvo.retain_mut(|p| {
            p.x += p.vx;
            p.y += p.vy;
            p.vy += 0.15;
            p.vida -= 1;
            p.vida > 0
        });

        // 7. En el borde, en vez de girar de golpe, se detiene a mirar.
        if self.en_suelo && self.estado == Patrulla && self.cuadros_anticipacion == 0 {
            if let Some(indice) = self.plataforma_actual {
                let borde = plataformas[indice].rect;
                if (self.rect.derecha() >= borde.derecha() && self.direccion > 0)
                    || (self.rect.izquierda() <= borde.izquierda() && self.direccion < 0)
                {
                    self.cambiar(rng, Espera, None);
                }
            }
        }
    }

    // --- Dibujo -------------------------------------------------------

    pub fn dibujar(&self, malla: &mut MeshBuilder, tiempo: f32) -> GameResult {
        if !self.activa {
            return Ok(());
        }
        let gris = |f: f32| {
            let v = (132.0 * f / 255.0).clamp(0.0, 1.0);
            Color::new(v, v, v, 1.0)
        };
        let (medio, oscuro, claro, contorno) = (gris(1.0), gris(0.62), gris(1.35), gris(0.18));
        let persiguiendo = self.estado == EstadoIA::Persecucion;
        let cx = self.rect.centro_x() as f32;
        let pie_y = self.rect.abajo() as f32;

        // Halo de amenaza: late más rápido cuanto más cerca está el jugador.
        if self.intensidad_alerta > 0.05 && !self.derrotado {
            let pulso = 0.5 + 0.5 * (tiempo * (4.0 + 6.0 * self.intensidad_alerta)).sin();
            malla.circle(
                DrawMode::fill(),
                Vec2::new(cx, self.rect.centro_y() as f32),
                34.0 + 6.0 * pulso,
                1.0,
                Color::new(0.85, 0.85, 0.85, 0.10 * self.intensidad_alerta),
            )?;
        }
        // Sombra.
        malla.rectangle(
            DrawMode::fill(),
            graphics::Rect::new(cx - 13.0, pie_y - 2.0, 26.0, 4.0),
            Color::new(0.0, 0.0, 0.0, 0.3),
        )?;

        // Anticipación del salto: se agacha; al aterrizar, se aplasta.
        let agache = if self.cuadros_anticipacion > 0 {
            6.0
        } else {
            self.cuadros_aterrizaje as f32 / Self::ATERRIZAJE_TOTAL as f32 * 5.0
        };
        let corriendo = self.en_suelo && self.vel_x.abs() > 0.3;
        let zancada = if corriendo { self.fase_paso.sin() * 5.0 } else { 0.0 };
        let rebote = if corriendo { self.fase_paso.sin().abs() * 2.0 } else { 0.0 };
        let inclinacion = if persiguiendo { self.direccion as f32 * 3.0 } else { 0.0 };

        // Piernas.
        let en_aire = if self.en_suelo { 0.0 } else { 4.0 };
        caja(malla, cx - 10.0 + zancada, pie_y - 14.0 - en_aire, 8.0, 14.0, oscuro, contorno)?;
        caja(malla, cx + 2.0 - zancada, pie_y - 14.0 - en_aire, 8.0, 14.0, oscuro, contorno)?;
        // Cuerpo.
        let cuerpo_y = pie_y - 38.0 + agache - rebote;
        caja(malla, cx - 13.0 + inclinacion * 0.5, cuerpo_y, 26.0, 24.0 - agache * 0.5, medio, contorno)?;
        // Brazos: adelantados al correr tras el jugador.
        let brazo = if persiguiendo { self.direccion as f32 * 6.0 } else { zancada * 0.6 };
        caja(malla, cx - 18.0 + brazo, cuerpo_y + 4.0, 5.0, 14.0, oscuro, contorno)?;
        caja(malla, cx + 13.0 + brazo, cuerpo_y + 4.0, 5.0, 14.0, oscuro, contorno)?;
        // Grano de puntillismo.
        for i in 0..6 {
            let semilla = (i as f32 * 12.9898 + self.fase).sin() * 43758.547;
            let fx = semilla.fract().abs();
            let fy = (semilla * 1.7).fract().abs();
            malla.rectangle(
                DrawMode::fill(),
                graphics::Rect::new(cx - 11.0 + fx * 20.0, cuerpo_y + 2.0 + fy * 16.0, 2.0, 2.0),
                claro,
            )?;
        }
        // Cabeza.
        let cabeza_y = cuerpo_y - 20.0 - rebote * 0.5;
        let cabeza_x = cx - 12.0 + inclinacion;
        caja(malla, cabeza_x, cabeza_y, 24.0, 20.0, medio, contorno)?;
        // Cresta que se eriza con la sospecha.
        let cresta = 3.0 + self.sospecha * 7.0;
        for i in 0..3 {
            malla.rectangle(
                DrawMode::fill(),
                graphics::Rect::new(cabeza_x + 5.0 + i as f32 * 6.0, cabeza_y - cresta, 4.0, cresta),
                oscuro,
            )?;
        }
        // Cuencas oscuras con pupilas pálidas que siguen al jugador.
        for desfase in [4.0_f32, 14.0] {
            let ox = cabeza_x + desfase;
            let oy = cabeza_y + 6.0;
            malla.rectangle(DrawMode::fill(), graphics::Rect::new(ox, oy, 6.0, 6.0), contorno)?;
            malla.rectangle(
                DrawMode::fill(),
                graphics::Rect::new(ox + 2.0 + self.mirada_x * 1.5, oy + 2.0 + self.mirada_y * 1.5, 2.0, 2.0),
                Color::from_rgb(238, 238, 238),
            )?;
        }
        if persiguiendo {
            // Ceño fruncido.
            malla.line(
                &[Vec2::new(cabeza_x + 3.0, cabeza_y + 3.0), Vec2::new(cabeza_x + 11.0, cabeza_y + 6.0)],
                2.0,
                contorno,
            )?;
            malla.line(
                &[Vec2::new(cabeza_x + 21.0, cabeza_y + 3.0), Vec2::new(cabeza_x + 13.0, cabeza_y + 6.0)],
                2.0,
                contorno,
            )?;
        }

        // Señal sobre la cabeza: "!" al detectar, "?" al sospechar o buscar.
        let senal_y = cabeza_y - cresta - 16.0 + (tiempo * 6.0).sin() * 1.5;
        if self.cuadros_exclamacion > 0 {
            caja(malla, cx - 2.0, senal_y, 4.0, 9.0, Color::WHITE, contorno)?;
            caja(malla, cx - 2.0, senal_y + 12.0, 4.0, 3.0, Color::WHITE, contorno)?;
        } else if matches!(self.estado, EstadoIA::Sospecha | EstadoIA::Busqueda) {
            caja(malla, cx - 4.0, senal_y, 8.0, 3.0, claro, contorno)?;
            caja(malla, cx + 2.0, senal_y + 3.0, 3.0, 4.0, claro, contorno)?;
            caja(malla, cx - 1.0, senal_y + 7.0, 3.0, 3.0, claro, contorno)?;
            caja(malla, cx - 1.0, senal_y + 12.0, 3.0, 3.0, claro, contorno)?;
        }

        // Glitch horizontal al perseguir.
        if persiguiendo && ((tiempo * 17.0 + self.fase).sin() > 0.93) {
            malla.rectangle(
                DrawMode::fill(),
                graphics::Rect::new(cx - 16.0 + 4.0 * self.direccion as f32, cabeza_y + 10.0, 32.0, 3.0),
                con_alfa(claro, 0.7),
            )?;
        }

        for p in &self.polvo {
            let alfa = p.vida as f32 / 14.0;
            malla.rectangle(
                DrawMode::fill(),
                graphics::Rect::new(p.x - 1.5, p.y - 1.5, 3.0, 3.0),
                Color::new(0.6, 0.6, 0.6, alfa * 0.8),
            )?;
        }
        Ok(())
    }
}

fn caja(malla: &mut MeshBuilder, x: f32, y: f32, ancho: f32, alto: f32, color: Color, contorno: Color) -> GameResult {
    malla.rectangle(DrawMode::fill(), graphics::Rect::new(x - 2.0, y - 2.0, ancho + 4.0, alto + 4.0), contorno)?;
    malla.rectangle(DrawMode::fill(), graphics::Rect::new(x, y, ancho.max(1.0), alto.max(1.0)), color)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Perseguidor sepia (clon en negativo)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct PerseguidorSepia {
    pub clon: Jugador,
    pub activa: bool,
    manteniendo_salto: bool,
    destino_salto: Option<usize>,
    posicion_inicial: (i32, i32),
    plataforma_inicial: Option<usize>,
    reaparicion_frames: i32,
    agarrado: bool,
    frames_agarre: i32,
    frames_trepamiento: i32,
    desfase_inicio_x: i32,
    desfase_inicio_pies: i32,
    fase_trepamiento: f32,
    agarre_modo_infinito: bool,
    pub agarre_expirado: bool,
    pub powerup_otorgado: bool,
    enfriamiento_rugido: i32,
    pub sonidos: Vec<Sonido>,
}

impl PerseguidorSepia {
    const DURACION_REAPARICION: i32 = 24;
    const DURACION_AGARRE: i32 = 180;
    const DURACION_TREPAMIENTO: i32 = 42;

    pub fn nuevo(rng: &mut impl Rng, x: i32, y: i32) -> Self {
        let mut clon = Jugador::nuevo(rng, x, y, Color::from_rgb(156, 112, 66), false);
        clon.silencioso = true;
        clon.negativo = true;
        Self {
            clon,
            activa: true,
            manteniendo_salto: false,
            destino_salto: None,
            posicion_inicial: (x, y),
            plataforma_inicial: None,
            reaparicion_frames: 0,
            agarrado: false,
            frames_agarre: 0,
            frames_trepamiento: 0,
            desfase_inicio_x: 0,
            desfase_inicio_pies: 0,
            fase_trepamiento: 0.0,
            agarre_modo_infinito: false,
            agarre_expirado: false,
            powerup_otorgado: false,
            enfriamiento_rugido: rng.gen_range(150..300),
            sonidos: Vec::new(),
        }
    }

    /// Mantiene velocidad, física y color del clon al ritmo del jugador.
    fn sincronizar_jugador(&mut self, jugador: &Jugador) {
        let factor = if jugador.potenciador_infinito { 0.82 } else { 1.0 };
        let clon = &mut self.clon;
        clon.velocidad = jugador.velocidad * factor;
        clon.gravedad = jugador.gravedad;
        clon.fuerza_salto = jugador.fuerza_salto;
        clon.acel_suelo = jugador.acel_suelo * factor;
        clon.friccion_suelo = jugador.friccion_suelo;
        clon.acel_aire = jugador.acel_aire * factor;
        clon.acel_aire_doble_salto = jugador.acel_aire_doble_salto * factor;
        clon.friccion_aire = jugador.friccion_aire;
        clon.factor_giro = jugador.factor_giro;
        clon.color = jugador.color;
    }

    /// Plataforma más cercana, alcanzable de un salto y que acerca al objetivo.
    fn plataforma_siguiente(&self, plataformas: &[Plataforma], direccion: i32, objetivo: &Rectangulo) -> Option<usize> {
        let actual = self.clon.plataforma_actual?;
        let hb_actual = plataformas[actual].rect;
        let altura_salto = Jugador::altura_maxima_salto(self.clon.gravedad);
        let fuerza = self.clon.fuerza_salto.abs();
        let gravedad = self.clon.gravedad.max(0.01);
        plataformas
            .iter()
            .enumerate()
            .filter(|(i, p)| *i != actual && !p.es_trampa)
            .filter(|(_, p)| {
                let hb = p.rect;
                let avance = (hb.centro_x() - hb_actual.centro_x()) * direccion;
                let diferencia_altura = hb_actual.arriba() - hb.arriba();
                let discriminante = fuerza * fuerza - 2.0 * gravedad * diferencia_altura as f32;
                if discriminante < 0.0 {
                    return false;
                }
                let tiempo_salto = (fuerza + discriminante.sqrt()) / gravedad;
                let alcance = self.clon.velocidad * tiempo_salto * 0.75;
                let hueco = if direccion < 0 {
                    (hb_actual.izquierda() - hb.derecha()).max(0)
                } else {
                    (hb.izquierda() - hb_actual.derecha()).max(0)
                };
                0 < avance
                    && avance <= 300
                    && (-180..=altura_salto - 20).contains(&diferencia_altura)
                    && hueco as f32 <= alcance
                    && (hb.centro_x() - objetivo.centro_x()).abs() < (hb_actual.centro_x() - objetivo.centro_x()).abs()
            })
            .min_by_key(|(_, p)| (p.rect.centro_x() - hb_actual.centro_x()).abs())
            .map(|(i, _)| i)
    }

    pub fn mover(&mut self, plataformas: &[Plataforma], jugador: &mut Jugador, rng: &mut impl Rng) {
        if !self.activa {
            return;
        }
        self.sincronizar_jugador(jugador);
        self.actualizar_audio(&jugador.rect, rng);

        if self.agarrado {
            self.mover_agarrado(jugador, rng);
            return;
        }

        if self.reaparicion_frames > 0 {
            self.reaparicion_frames -= 1;
            self.clon.opacidad = 1.0 - self.reaparicion_frames as f32 / Self::DURACION_REAPARICION as f32;
            self.clon.mover(plataformas, EntradaJugador::default(), rng);
            return;
        }
        self.clon.opacidad = 1.0;

        let objetivo = jugador.rect;
        let clon = &self.clon;
        if clon.en_suelo && self.destino_salto.is_some() && clon.plataforma_actual == self.destino_salto {
            self.destino_salto = None;
        }
        let destino = if clon.en_suelo { None } else { self.destino_salto };
        let referencia_x = destino.map_or(objetivo.centro_x(), |i| plataformas[i].rect.centro_x());
        let diferencia_x = referencia_x - clon.rect.centro_x();
        let mut direccion = if diferencia_x > 12 {
            1
        } else if diferencia_x < -12 {
            -1
        } else {
            0
        };
        if destino.is_some() && direccion != 0 {
            // Frena a tiempo para no pasarse de la plataforma destino.
            let aceleracion_frenado = (clon.acel_aire * clon.factor_giro).max(0.1);
            let distancia_frenado = clon.vel_x * clon.vel_x / (2.0 * aceleracion_frenado);
            if (diferencia_x.abs() as f32) <= distancia_frenado + clon.rect.ancho as f32 / 2.0 {
                direccion = crate::physics::signo(-clon.vel_x);
            }
        }

        let siguiente =
            if direccion != 0 && clon.en_suelo { self.plataforma_siguiente(plataformas, direccion, &objetivo) } else { None };

        let mut pulsar_salto = false;
        match (clon.en_suelo, clon.plataforma_actual) {
            (true, Some(actual)) if direccion != 0 => {
                let rect_actual = plataformas[actual].rect;
                let distancia_borde = if direccion > 0 {
                    rect_actual.derecha() - clon.rect.derecha()
                } else {
                    clon.rect.izquierda() - rect_actual.izquierda()
                };
                let necesita_salto = siguiente.is_some_and(|i| {
                    let r = plataformas[i].rect;
                    r.arriba() < rect_actual.arriba() - 15
                        || if direccion > 0 { r.izquierda() > rect_actual.derecha() } else { r.derecha() < rect_actual.izquierda() }
                });
                let margen = (clon.velocidad * 4.0).max(20.0);
                if necesita_salto && distancia_borde as f32 <= margen {
                    pulsar_salto = true;
                } else if siguiente.is_some() && distancia_borde as f32 <= margen {
                    self.destino_salto = siguiente;
                } else if siguiente.is_none() && distancia_borde as f32 <= (clon.vel_x.abs() * 4.0).max(24.0) {
                    // No hay a dónde saltar: se queda en el borde acechando.
                    direccion = 0;
                    self.clon.vel_x = 0.0;
                    self.clon.resto_x = 0.0;
                }
            }
            (true, None) => direccion = 0,
            _ => {}
        }

        if self.clon.en_suelo || self.clon.vel_y >= 0.0 {
            self.manteniendo_salto = false;
        }
        if pulsar_salto && !self.manteniendo_salto {
            self.clon.solicitar_salto();
            self.manteniendo_salto = true;
            self.destino_salto = siguiente;
        }

        let entrada = EntradaJugador {
            izquierda: direccion < 0,
            derecha: direccion > 0,
            abajo: false,
            // Igual que el original: la tecla solo cuenta como mantenida una
            // vez que el clon ya sube, así que su salto es siempre corto.
            salto_mantenido: self.manteniendo_salto && self.clon.vel_y < 0.0,
        };
        self.clon.mover(plataformas, entrada, rng);

        // Si cae al vacío, reaparece en su plataforma inicial.
        if self.clon.rect.arriba() >= ALTO - 40 {
            let (x, y) = self.posicion_inicial;
            self.clon.rect.x = x;
            self.clon.rect.y = y;
            self.clon.reiniciar_movimiento();
            self.clon.plataforma_actual = self.plataforma_inicial;
            self.clon.en_suelo = true;
            let (cx, abajo) = (self.clon.rect.centro_x() as f32, self.clon.rect.abajo() as f32);
            self.clon.emitir_particulas(rng, 12, cx, abajo - 20.0, 18.0, 0.0);
            self.manteniendo_salto = false;
            self.destino_salto = None;
            self.reaparicion_frames = Self::DURACION_REAPARICION;
        }
    }

    fn mover_agarrado(&mut self, jugador: &mut Jugador, rng: &mut impl Rng) {
        let clon = &mut self.clon;
        clon.vel_x = 0.0;
        clon.vel_y = 0.0;
        clon.en_suelo = true;
        if self.frames_trepamiento > 0 {
            // Trepa por la espalda del jugador hasta sus hombros.
            self.frames_trepamiento -= 1;
            let progreso = 1.0 - self.frames_trepamiento as f32 / Self::DURACION_TREPAMIENTO as f32;
            let suave = suavizar(progreso);
            let inicio_x = (jugador.rect.centro_x() + self.desfase_inicio_x) as f32;
            let final_x = (jugador.rect.centro_x() - jugador.direccion * 5) as f32;
            let inicio_pies = (jugador.rect.abajo() + self.desfase_inicio_pies) as f32;
            let final_pies = (jugador.rect.arriba() + 16) as f32;
            let vaiven = self.fase_trepamiento.sin() * 3.0 * (1.0 - suave);
            clon.rect.fijar_centro_x((inicio_x + (final_x - inicio_x) * suave + vaiven).round() as i32);
            clon.rect.fijar_abajo((inicio_pies + (final_pies - inicio_pies) * suave).round() as i32);
            self.fase_trepamiento += 0.32;
        } else {
            clon.rect.fijar_centro_x(jugador.rect.centro_x() - jugador.direccion * 5);
            let balanceo = ((self.frames_agarre as f32 * 0.22).sin() * 2.0).round() as i32;
            clon.rect.fijar_abajo(jugador.rect.arriba() + 16 + balanceo);
        }
        clon.direccion = jugador.direccion;

        if self.frames_trepamiento == 0 && self.agarre_modo_infinito {
            jugador.activar_potenciador_infinito(rng);
            self.powerup_otorgado = true;
            self.soltar_jugador(jugador);
            self.activa = false;
            return;
        }
        self.frames_agarre -= 1;
        if self.frames_agarre <= 0 {
            self.agarre_expirado = true;
        }
    }

    fn actualizar_audio(&mut self, objetivo: &Rectangulo, rng: &mut impl Rng) {
        self.enfriamiento_rugido -= 1;
        let distancia = (self.clon.rect.centro() - objetivo.centro()).length();
        if distancia < 360.0 && self.enfriamiento_rugido <= 0 {
            self.sonidos.push(Sonido::Rugido);
            self.enfriamiento_rugido = rng.gen_range(270..480);
        }
    }

    pub fn nivel_alerta(&self) -> f32 {
        if self.agarrado {
            1.0
        } else {
            0.0
        }
    }

    /// Intenta subirse al jugador. Devuelve `true` si lo tiene agarrado.
    pub fn agarrar_jugador(&mut self, jugador: &mut Jugador, modo_infinito: bool) -> bool {
        if !self.activa || self.reaparicion_frames > 0 || jugador.dash_restante > 0 {
            return false;
        }
        if self.agarrado {
            return true;
        }
        self.agarrado = true;
        self.frames_agarre = Self::DURACION_AGARRE;
        self.frames_trepamiento = Self::DURACION_TREPAMIENTO;
        self.desfase_inicio_x = self.clon.rect.centro_x() - jugador.rect.centro_x();
        self.desfase_inicio_pies = self.clon.rect.abajo() - jugador.rect.abajo();
        self.fase_trepamiento = 0.0;
        self.agarre_modo_infinito = modo_infinito;
        self.agarre_expirado = false;
        jugador.pesado = !modo_infinito;
        self.clon.vel_x = 0.0;
        self.clon.vel_y = 0.0;
        self.enfriamiento_rugido = 0;
        true
    }

    pub fn soltar_jugador(&mut self, jugador: &mut Jugador) {
        if self.agarrado {
            jugador.pesado = false;
        }
        self.agarrado = false;
        self.frames_agarre = 0;
        self.frames_trepamiento = 0;
        self.agarre_expirado = false;
        self.agarre_modo_infinito = false;
    }

    pub fn derrotar(&mut self) -> bool {
        if !self.activa || self.agarrado {
            return false;
        }
        self.activa = false;
        true
    }
}

// ---------------------------------------------------------------------------
// Entidad (polimorfismo cerrado)
// ---------------------------------------------------------------------------

/// Cualquier enemigo del nivel. Un `enum` en lugar de objetos dinámicos:
/// sin asignaciones por entidad ni `getattr`, y el compilador comprueba que
/// cada tipo responda a todas las operaciones.
#[derive(Debug, Clone)]
pub enum Entidad {
    Gris(EntidadGris),
    Perseguidor(Box<PerseguidorSepia>),
}

impl Entidad {
    pub fn activa(&self) -> bool {
        match self {
            Entidad::Gris(e) => e.activa,
            Entidad::Perseguidor(p) => p.activa,
        }
    }

    pub fn rect(&self) -> Rectangulo {
        match self {
            Entidad::Gris(e) => e.rect,
            Entidad::Perseguidor(p) => p.clon.rect,
        }
    }

    pub fn mover(&mut self, plataformas: &[Plataforma], jugador: &mut Jugador, rng: &mut impl Rng) {
        match self {
            Entidad::Gris(e) => e.mover(plataformas, Some(&jugador.rect), rng),
            Entidad::Perseguidor(p) => p.mover(plataformas, jugador, rng),
        }
    }

    pub fn nivel_alerta(&self) -> f32 {
        match self {
            Entidad::Gris(e) => e.nivel_alerta(),
            Entidad::Perseguidor(p) => p.nivel_alerta(),
        }
    }

    pub fn derrotar(&mut self, direccion: i32) -> bool {
        match self {
            Entidad::Gris(e) => e.derrotar(direccion),
            Entidad::Perseguidor(p) => p.derrotar(),
        }
    }

    /// `Some(agarrado)` si la entidad sabe agarrar; `None` si solo daña.
    pub fn agarrar_jugador(&mut self, jugador: &mut Jugador, modo_infinito: bool) -> Option<bool> {
        match self {
            Entidad::Gris(_) => None,
            Entidad::Perseguidor(p) => Some(p.agarrar_jugador(jugador, modo_infinito)),
        }
    }

    pub fn soltar_jugador(&mut self, jugador: &mut Jugador) {
        if let Entidad::Perseguidor(p) = self {
            p.soltar_jugador(jugador);
        }
    }

    pub fn agarre_expirado(&self) -> bool {
        matches!(self, Entidad::Perseguidor(p) if p.agarre_expirado)
    }

    /// Consume la marca de potenciador otorgado (modo infinito).
    pub fn tomar_powerup(&mut self) -> bool {
        match self {
            Entidad::Perseguidor(p) => std::mem::take(&mut p.powerup_otorgado),
            Entidad::Gris(_) => false,
        }
    }

    pub fn tomar_sonidos(&mut self, destino: &mut Vec<Sonido>) {
        match self {
            Entidad::Gris(e) => destino.append(&mut e.sonidos),
            Entidad::Perseguidor(p) => destino.append(&mut p.sonidos),
        }
    }

    /// Parte que va al lote de mallas del mundo.
    pub fn dibujar_en_lote(&self, malla: &mut MeshBuilder, tiempo: f32, gris: f32) -> GameResult {
        match self {
            Entidad::Gris(e) => e.dibujar(malla, tiempo),
            Entidad::Perseguidor(p) if p.activa => p.clon.dibujar_efectos(malla, gris),
            Entidad::Perseguidor(_) => Ok(()),
        }
    }

    /// Cuerpos con transformación propia (el clon).
    pub fn dibujar_cuerpo(&self, ctx: &mut Context, lienzo: &mut Canvas, desplazamiento: Vec2, gris: f32) -> GameResult {
        match self {
            Entidad::Perseguidor(p) if p.activa => {
                // Halo sepia alrededor del clon.
                let mut malla = MeshBuilder::new();
                malla.circle(
                    DrawMode::fill(),
                    p.clon.rect.centro() + desplazamiento,
                    46.0,
                    1.0,
                    con_alfa(desaturar(Color::from_rgb(156, 112, 66), gris), 0.16 * p.clon.opacidad),
                )?;
                lienzo.draw(&graphics::Mesh::from_data(ctx, malla.build()), graphics::DrawParam::new());
                p.clon.dibujar(ctx, lienzo, desplazamiento, gris)
            }
            _ => Ok(()),
        }
    }
}

// ---------------------------------------------------------------------------
// Generación por nivel
// ---------------------------------------------------------------------------

/// Crea las entidades grises para un nivel (desde el nivel 3).
#[allow(clippy::too_many_arguments)]
pub fn generar_entidades(
    rng: &mut impl Rng,
    nivel: u32,
    plataformas: &[Plataforma],
    punto_a_evitar: Vec2,
    velocidad_patrulla: f32,
    velocidad_persecucion: f32,
    rango_deteccion: f32,
    cantidad_maxima: usize,
) -> Vec<Entidad> {
    if nivel < 3 {
        return Vec::new();
    }
    let cantidad = (1 + (nivel as usize - 3) / 4).min(cantidad_maxima);
    let (ancho, alto) = (EntidadGris::ANCHO, EntidadGris::ALTO);
    let mut candidatas: Vec<usize> = plataformas
        .iter()
        .enumerate()
        .filter(|(_, p)| {
            !p.es_trampa
                && p.rect.ancho >= 40
                && p.rect.centro().distance(punto_a_evitar) > 90.0
                && p.rect.derecha() >= ancho
                && p.rect.izquierda() <= ANCHO - ancho
                && p.rect.arriba() >= alto
        })
        .map(|(i, _)| i)
        .collect();
    candidatas.shuffle(rng);

    candidatas
        .into_iter()
        .take(cantidad)
        .map(|indice| {
            let r = plataformas[indice].rect;
            let x_min = r.izquierda().max(0);
            let x_max = (ANCHO - ancho).min(r.derecha() - ancho);
            let x = (r.centro_x() - ancho / 2).min(x_max).max(x_min);
            let mut entidad = EntidadGris::nueva(
                rng,
                x,
                r.arriba() - alto,
                velocidad_patrulla,
                velocidad_persecucion,
                rango_deteccion,
            );
            entidad.en_suelo = true;
            entidad.plataforma_actual = Some(indice);
            Entidad::Gris(entidad)
        })
        .collect()
}

/// Coloca el clon apoyado sobre una plataforma, en el extremo más lejano.
pub fn crear_perseguidor(rng: &mut impl Rng, plataformas: &[Plataforma], indice: usize, punto: Vec2) -> Entidad {
    let plataforma = &plataformas[indice];
    let x = if punto.x < plataforma.rect.centro_x() as f32 {
        plataforma.rect.derecha() - 40
    } else {
        plataforma.rect.izquierda()
    };
    let y = plataforma.rect_colision().arriba() - 70;
    let mut perseguidor = PerseguidorSepia::nuevo(rng, x, y);
    perseguidor.clon.plataforma_actual = Some(indice);
    perseguidor.clon.en_suelo = true;
    perseguidor.plataforma_inicial = Some(indice);
    Entidad::Perseguidor(Box::new(perseguidor))
}

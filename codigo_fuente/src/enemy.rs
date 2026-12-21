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
use crate::physics::{
    con_alfa, cuadricula, desaturar, ik_dos_huesos, rect_pixel, suavizar, tono, Pincel, Plataforma, Rectangulo,
};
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
    cuadros_aterrizaje: i32,
    polvo: Vec<Polvo>,
    fase_paso: f32,

    /// Salto en vuelo: velocidad horizontal que se mantiene hasta aterrizar.
    vuelo: Option<f32>,
    /// Salto elegido durante la anticipación: (impulso, velocidad horizontal).
    salto_planeado: (f32, f32),
    /// Se detuvo ante un vacío.
    al_borde: bool,

    // --- Gestos ---
    inclinacion: f32,
    estirado: f32,
    cabeza: Vec2,
    manos: [Vec2; 2],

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
    const ENFRIAMIENTO_SALTO: i32 = 18;
    const GRAVEDAD: f32 = 0.6;
    /// Impulsos que sabe dar: saltito, salto normal y salto largo.
    const IMPULSOS: [f32; 3] = [-8.5, Self::FUERZA_SALTO, -13.5];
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
            cuadros_aterrizaje: 0,
            polvo: Vec::new(),
            fase_paso: 0.0,
            vuelo: None,
            salto_planeado: (Self::FUERZA_SALTO, 0.0),
            al_borde: false,
            inclinacion: 0.0,
            estirado: 0.0,
            cabeza: Vec2::ZERO,
            manos: [Vec2::new(-16.0, 15.0), Vec2::new(16.0, 15.0)],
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
        self.vuelo = None;
        self.cuadros_anticipacion = 0;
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
        // Mientras persigue levanta y baja la vista: no te pierde por un salto.
        let alto_vision = if self.estado == EstadoIA::Persecucion { 170 } else { 80 };
        let en_rango = (dx.abs() as f32) < self.rango_deteccion && dy.abs() < alto_vision;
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

    /// Ensaya un salto (o una caída, con `impulso` 0) con la misma física de
    /// `mover` y devuelve dónde aterrizaría: (plataforma, centro, pies).
    /// `None` si acaba en el vacío, en una trampa o donde empezó.
    fn simular(&self, plataformas: &[Plataforma], impulso: f32, vx: f32) -> Option<(usize, i32, i32)> {
        let origen = self.plataforma_actual;
        let mut rect = self.rect;
        let (mut vy, mut resto) = (impulso, 0.0_f32);
        let mut apoyado = impulso == 0.0;
        for _ in 0..110 {
            vy += Self::GRAVEDAD;
            let dy = vy as i32;
            resto += vx;
            let paso = resto as i32;
            resto -= paso as f32;
            rect.x += paso;
            for (i, p) in plataformas.iter().enumerate() {
                let hb = p.rect_colision();
                if !rect.colisiona(&hb) || (apoyado && origen == Some(i)) {
                    continue;
                }
                if paso > 0 {
                    rect.fijar_derecha(hb.izquierda());
                } else if paso < 0 {
                    rect.x = hb.derecha();
                }
                resto = 0.0;
            }
            rect.y += dy;
            apoyado = false;
            let mut suelo = None;
            for (i, p) in plataformas.iter().enumerate() {
                let hb = p.rect_colision();
                if !rect.colisiona(&hb) {
                    continue;
                }
                if vy > 0.0 {
                    rect.fijar_abajo(hb.arriba());
                    suelo = Some(i);
                } else if vy < 0.0 {
                    rect.y = hb.abajo();
                    vy = 0.0;
                }
            }
            if suelo.is_none() && vy >= 0.0 {
                let sonda = rect.desplazado(0, 1);
                suelo = plataformas.iter().position(|p| sonda.colisiona(&p.rect_colision()));
                if let Some(i) = suelo {
                    rect.fijar_abajo(plataformas[i].rect_colision().arriba());
                }
            }
            if let Some(i) = suelo {
                vy = 0.0;
                apoyado = true;
                if origen != Some(i) {
                    return (!plataformas[i].es_trampa).then(|| (i, rect.centro_x(), rect.abajo()));
                }
                if impulso != 0.0 {
                    return None;
                }
            }
            if rect.arriba() > ALTO || rect.derecha() < 0 || rect.izquierda() > ANCHO {
                return None;
            }
        }
        None
    }

    /// Qué tan lejos queda un punto del destino; la altura pesa el doble.
    fn coste(x: i32, pies: i32, destino: (i32, i32)) -> i32 {
        // El destino es el centro del objetivo: sus pies quedan más abajo.
        (destino.0 - x).abs() + 2 * (destino.1 + 35 - pies).abs()
    }

    /// El salto que mejor acerca al destino, si alguno merece la pena.
    fn salto_hacia(&self, plataformas: &[Plataforma], destino: (i32, i32)) -> Option<(f32, f32)> {
        let actual = Self::coste(self.rect.centro_x(), self.rect.abajo(), destino);
        let tope = self.velocidad_persecucion.max(3.0);
        let mut mejor: Option<(i32, f32, f32)> = None;
        for impulso in Self::IMPULSOS {
            for factor in [-1.6_f32, -1.2, -0.8, -0.4, 0.4, 0.8, 1.2, 1.6] {
                let vx = factor * tope;
                if let Some((_, x, pies)) = self.simular(plataformas, impulso, vx) {
                    let coste = Self::coste(x, pies, destino);
                    if coste + 40 < actual && mejor.is_none_or(|(c, _, _)| coste < c) {
                        mejor = Some((coste, impulso, vx));
                    }
                }
            }
        }
        mejor.map(|(_, impulso, vx)| (impulso, vx))
    }

    /// Salto de patrulla: desde el borde hacia otra plataforma.
    fn salto_de_patrulla(&self, plataformas: &[Plataforma]) -> Option<(f32, f32)> {
        if !self.en_el_borde(plataformas, 4) {
            return None;
        }
        let dir = self.direccion as f32;
        [1.0_f32, 1.4, 1.8].into_iter().find_map(|factor| {
            let vx = dir * self.velocidad_patrulla.max(2.0) * factor;
            Self::IMPULSOS.into_iter().find(|&i| self.simular(plataformas, i, vx).is_some()).map(|i| (i, vx))
        })
    }

    fn en_el_borde(&self, plataformas: &[Plataforma], margen: i32) -> bool {
        let Some(actual) = self.plataforma_actual else { return false };
        let borde = plataformas[actual].rect;
        (self.direccion > 0 && self.rect.derecha() >= borde.derecha() - margen)
            || (self.direccion < 0 && self.rect.izquierda() <= borde.izquierda() + margen)
    }

    fn actualizar_mirada(&mut self, destino: Option<(i32, i32)>) {
        use EstadoIA::*;
        let objetivo_fijado = matches!((self.estado, destino), (Persecucion | Sospecha, Some(_)));
        let (obj_x, obj_y) = match (self.estado, destino) {
            (Persecucion | Sospecha, Some((x, y))) => (
                ((x - self.rect.centro_x()) as f32 / 50.0).clamp(-1.0, 1.0),
                ((y - self.rect.centro_y()) as f32 / 50.0).clamp(-1.0, 1.0),
            ),
            _ => {
                // Sin objetivo, barre la mirada en horizontal y vertical; búsqueda
                // acelera el barrido para que parezca que revisa todo el entorno.
                let rapidez = if self.estado == Busqueda { 0.075 } else { 0.043 };
                let t = self.reloj as f32;
                (
                    (t * rapidez + self.fase).sin(),
                    (t * rapidez * 0.67 + self.fase * 1.37).sin() * 0.85,
                )
            }
        };
        let seguimiento = if objetivo_fijado { 0.58 } else { 0.14 };
        self.mirada_x += (obj_x - self.mirada_x) * seguimiento;
        self.mirada_y += (obj_y - self.mirada_y) * seguimiento;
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
            self.reloj += 1;
            self.animar(None);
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
                if let Some((x, _)) = destino {
                    let dx = x - self.rect.centro_x();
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
        self.al_borde = false;
        if self.cuadros_anticipacion > 0 {
            self.cuadros_anticipacion -= 1;
            moviendo = false;
            self.vel_x = 0.0;
            if self.cuadros_anticipacion == 0 && self.en_suelo {
                let (impulso, vx) = self.salto_planeado;
                self.vel_y = impulso;
                self.vel_x = vx;
                self.resto_x = 0.0;
                self.vuelo = Some(vx);
                self.en_suelo = false;
                self.direccion = if vx > 0.0 { 1 } else { -1 };
                self.temporizador_salto = Self::ENFRIAMIENTO_SALTO;
                self.estirado = 1.0;
            }
        } else if self.en_suelo {
            // Se evalúa cada pocos cuadros: ensayar saltos no es gratis.
            if self.temporizador_salto <= 0 && self.reloj.is_multiple_of(4) {
                let plan = match (self.estado, destino) {
                    (Persecucion, Some(meta)) => self.salto_hacia(plataformas, meta),
                    (Patrulla, _) => self.salto_de_patrulla(plataformas),
                    _ => None,
                };
                if let Some(plan) = plan {
                    self.salto_planeado = plan;
                    self.cuadros_anticipacion = Self::ANTICIPACION_TOTAL;
                    self.direccion = if plan.1 > 0.0 { 1 } else { -1 };
                    moviendo = false;
                }
            }
            // Persiguiendo no se tira al vacío; solo baja si debajo hay suelo.
            if moviendo && self.estado == Persecucion && self.en_el_borde(plataformas, 2) {
                let paso = self.direccion as f32 * velocidad;
                let baja = destino.is_some_and(|(_, y)| y > self.rect.centro_y() + 30);
                let seguro = self.simular(plataformas, 0.0, paso).is_some_and(|(_, _, pies)| {
                    baja || pies <= self.rect.abajo() + 4
                });
                if !seguro {
                    moviendo = false;
                    self.vel_x = 0.0;
                    self.resto_x = 0.0;
                    self.al_borde = true;
                }
            }
        }
        if let Some(vx) = self.vuelo {
            // En el aire respeta la trayectoria ensayada.
            self.vel_x = vx;
            self.direccion = if vx > 0.0 { 1 } else { -1 };
            moviendo = false;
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
            if self.estado != Persecucion && self.vuelo.is_none() {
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
            self.vuelo = None;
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

        self.animar(destino);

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

    // --- Gestos -------------------------------------------------------

    /// Lleva cabeza, torso y manos hacia la pose del momento. Todo se
    /// interpola, así que los cambios de estado no producen tirones.
    fn animar(&mut self, destino: Option<(i32, i32)>) {
        use EstadoIA::*;
        let dir = self.direccion as f32;
        let t = self.reloj as f32;
        let andando = self.en_suelo && self.vel_x.abs() > 0.3;
        let paso = if andando { self.fase_paso.sin() } else { 0.0 };
        let respira = (t * 0.06 + self.fase).sin();
        let alerta = self.intensidad_alerta;
        let temblor_x = (t * 1.73 + self.fase).sin() * 0.75
            + (t * 2.91 + self.fase * 1.63).sin() * 0.35;
        let temblor_y = (t * 2.17 + self.fase * 0.71).sin() * 0.65
            + (t * 3.37 + self.fase * 1.91).sin() * 0.3;
        let amplitud_temblor = if self.derrotado { 0.0 } else { 1.0 + alerta * 0.6 };

        let mut manos = [
            Vec2::new(-16.0 + paso * 7.0, 15.0 + respira)
                + Vec2::new(temblor_x, -temblor_y) * amplitud_temblor,
            Vec2::new(16.0 - paso * 7.0, 15.0 + respira)
                + Vec2::new(-temblor_x, temblor_y) * amplitud_temblor,
        ];
        let mut cabeza = Vec2::new(self.mirada_x * 3.0, respira * 0.8 + self.mirada_y)
            + Vec2::new(temblor_x, temblor_y) * amplitud_temblor;
        let mut inclinacion = self.vel_x * 0.9 + temblor_x * 0.7 * amplitud_temblor;
        // El brazo del lado al que mira (0 = izquierdo, 1 = derecho).
        let delante = usize::from(self.direccion > 0);

        match self.estado {
            Patrulla => {}
            // Mano a la barbilla y cuello estirado hacia lo que oyó.
            Sospecha => {
                manos[delante] = Vec2::new(dir * 9.0, -3.0 + (t * 0.3).sin());
                cabeza += Vec2::new(dir * 4.0, -1.0);
                inclinacion += dir * 2.0;
            }
            // Brazos tendidos hacia el jugador, más ansiosos cuanto más cerca.
            Persecucion => {
                let hacia = destino
                    .map(|(x, y)| Vec2::new(x as f32, y as f32) - self.rect.centro())
                    .map_or(Vec2::new(dir, 0.0), Vec2::normalize_or_zero);
                for (i, mano) in manos.iter_mut().enumerate() {
                    let zarpazo = (t * 0.35 + i as f32 * 3.1).sin() * (2.0 + 5.0 * alerta);
                    *mano = Vec2::new(dir * 8.0 + i as f32 * 8.0 - 4.0, 4.0) + hacia * (15.0 + zarpazo);
                }
                cabeza += Vec2::new(dir * 3.0, 2.0);
                inclinacion += dir * (3.0 + 2.0 * alerta);
            }
            // Mano de visera mientras barre con la mirada.
            Busqueda => {
                manos[delante] = Vec2::new(self.mirada_x * 13.0, -17.0);
                cabeza.x = self.mirada_x * 5.0;
                inclinacion += self.mirada_x * 2.0;
            }
            // Se rasca la cabeza, desorientado.
            Espera => {
                if self.cuadros_estado < 34 {
                    manos[delante] = Vec2::new(dir * 12.0 + (t * 0.9).sin() * 3.0, -22.0);
                    cabeza.y += 2.0;
                }
            }
        }

        if self.cuadros_exclamacion > 18 {
            // Sobresalto al descubrirte.
            manos = [Vec2::new(-21.0, -12.0), Vec2::new(21.0, -12.0)];
            cabeza.y -= 5.0;
            inclinacion = -dir * 3.0;
        }
        if self.al_borde {
            // Molinetes para no caerse.
            for (i, mano) in manos.iter_mut().enumerate() {
                let angulo = t * 0.45 + i as f32 * 3.1;
                *mano = Vec2::new(i as f32 * 36.0 - 18.0, 0.0) + Vec2::new(angulo.cos(), angulo.sin()) * 8.0;
            }
            inclinacion = -dir * 4.0;
        }
        if self.cuadros_anticipacion > 0 {
            // Echa los brazos atrás para tomar impulso.
            manos = [Vec2::new(-16.0 - dir * 9.0, 8.0), Vec2::new(16.0 - dir * 9.0, 8.0)];
            cabeza = Vec2::new(dir * 2.0, 4.0);
        } else if !self.en_suelo {
            let sube = self.vel_y < 0.0;
            let y = if sube { -14.0 } else { -2.0 };
            manos = [Vec2::new(-20.0, y), Vec2::new(20.0, y)];
            cabeza.y = if sube { -2.0 } else { 2.0 };
        }
        if self.derrotado {
            for (i, mano) in manos.iter_mut().enumerate() {
                let angulo = t * 0.8 + i as f32 * 2.0;
                *mano = Vec2::new(angulo.cos() * 22.0, angulo.sin() * 18.0);
            }
        }

        for (actual, meta) in self.manos.iter_mut().zip(manos) {
            *actual += (meta - *actual) * 0.28;
        }
        self.cabeza += (cabeza - self.cabeza) * 0.22;
        self.inclinacion += (inclinacion.clamp(-6.0, 6.0) - self.inclinacion) * 0.18;
        self.estirado *= 0.86;
    }

    // --- Dibujo -------------------------------------------------------

    /// Dibujo en bloques de 4 px, con la misma gramática que el jugador
    /// (cabeza enorme, ojos cuadrados, tres tonos, contorno de 2 px) pero
    /// pensado como su reverso: es una percha con ropa, no un cuerpo.
    ///
    /// * Cabeza partida en dos mitades que se desajustan con la alerta.
    /// * Cuello que se estira al sospechar y "ojo del vacío" en la frente.
    /// * Código de barras en el pecho que corre más rápido al perseguir.
    /// * Extremidades con cinemática inversa y manos de dedos largos.
    /// * Trapos en el dobladillo y restos que se desprenden del cuerpo.
    pub fn dibujar(&self, malla: &mut MeshBuilder, tiempo: f32) -> GameResult {
        if !self.activa {
            return Ok(());
        }
        let gris = |f: f32| {
            let v = (132.0 * f / 255.0).clamp(0.0, 1.0);
            Color::new(v, v, v, 1.0)
        };
        let (medio, oscuro, claro, contorno) = (gris(1.0), gris(0.62), gris(1.35), gris(0.18));
        let (piel, piel_sombra, muy_oscuro) = (claro, gris(1.12), gris(0.40));
        let (camisa, pantalon, pelo) = (medio, gris(0.34), gris(0.48));
        let blanco = Color::from_rgb(240, 240, 240);
        let negro = Color::new(0.0, 0.0, 0.0, 1.0);
        let persiguiendo = self.estado == EstadoIA::Persecucion;
        let vigilando = matches!(self.estado, EstadoIA::Sospecha | EstadoIA::Busqueda);
        let alerta = self.intensidad_alerta;
        let dir = self.direccion as f32;
        let mut cx = self.rect.centro_x() as f32;
        let pie_y = cuadricula(self.rect.abajo() as f32);
        let mut p = Pincel::nuevo(malla);

        // Radar de amenaza: dos anillos de bloques que se expanden más rápido
        // cuanto más cerca está el jugador.
        if alerta > 0.05 && !self.derrotado {
            let (ox, oy) = (cx, self.rect.centro_y() as f32);
            for k in 0..2 {
                let f = (tiempo * (0.7 + 1.5 * alerta) + k as f32 * 0.5).fract();
                let radio = 18.0 + 30.0 * f;
                p.alfa = ((1.0 - f) * 0.5 * alerta.min(1.0)).clamp(0.0, 1.0);
                for i in 0..16 {
                    let a = i as f32 / 16.0 * TAU;
                    p.relleno(ox + a.cos() * radio - 2.0, oy + a.sin() * radio - 2.0, 4.0, 4.0, claro)?;
                }
            }
            p.alfa = 1.0;
        }
        // Sombra en dos escalones.
        p.alfa = 0.18;
        p.relleno(cx - 16.0, pie_y - 2.0, 32.0, 4.0, negro)?;
        p.alfa = 0.25;
        p.relleno(cx - 8.0, pie_y - 2.0, 16.0, 4.0, negro)?;
        p.alfa = 1.0;

        // Temblor breve e irregular, que aumenta al entrar en alerta.
        let temblor = if self.derrotado { 0.0 } else { 1.0 + alerta * 0.6 };
        cx += ((tiempo * 31.0 + self.fase).sin() * 0.65 + (tiempo * 47.0 + self.fase * 1.7).sin() * 0.35) * temblor;
        cx = cuadricula(cx);

        // Anticipación: se agacha; al saltar se estira; al caer se aplasta.
        let agache = if self.cuadros_anticipacion > 0 {
            3.0 + 5.0 * (1.0 - self.cuadros_anticipacion as f32 / Self::ANTICIPACION_TOTAL as f32)
        } else {
            self.cuadros_aterrizaje as f32 / Self::ATERRIZAJE_TOTAL as f32 * 7.0
        };
        let estira = self.estirado * 5.0;
        let corriendo = self.en_suelo && self.vel_x.abs() > 0.3;
        let rebote = if corriendo { self.fase_paso.cos().abs() * 2.5 } else { 0.0 };
        let incl = self.inclinacion;
        let cadera_y = pie_y - 21.0 + agache * 0.7 - rebote - estira * 0.5;

        let alto_cuerpo = 14.0 - agache * 0.6 + estira;
        let torso_x = cuadricula(cx + incl * 0.6);
        let torso_y = cuadricula(cadera_y + 4.0 - alto_cuerpo);
        // Dobladillo deshilachado: tres trapos que se arrastran con la carrera.
        let base_trapo = torso_y + alto_cuerpo;
        for k in 0..2 {
            let x0 = torso_x - 6.0 + k as f32 * 8.0;
            let largo = 2;
            let mut pts = vec![Vec2::new(x0, base_trapo - 2.0)];
            for j in 0..largo {
                let arrastre = -self.vel_x * (j as f32 + 1.0) * 0.9;
                let aleteo = (tiempo * 6.0 + k as f32 * 1.7 + j as f32).sin() * 1.5;
                pts.push(Vec2::new(x0 + arrastre + aleteo, base_trapo + 2.0 + j as f32 * 5.0));
            }
            p.miembro(&pts, 4.0, &|s| if s == 0 { camisa } else { oscuro }, contorno)?;
        }

        // --- Piernas flacas: cadera -> rodilla -> tobillo con IK -------------
        for (i, lado) in [-1.0_f32, 1.0].into_iter().enumerate() {
            let fase = self.fase_paso + i as f32 * std::f32::consts::PI;
            let mut pie = Vec2::new(cx + lado * 8.0, pie_y - 4.0);
            if corriendo {
                pie.x += fase.sin() * 7.0 * dir;
                pie.y -= fase.cos().max(0.0) * 6.0;
            } else if !self.en_suelo {
                let sube = self.vel_y < 0.0;
                pie.x += if sube { -dir * 4.0 } else { lado * 3.0 };
                pie.y -= if sube { 6.0 + i as f32 * 4.0 } else { 1.0 };
            }
            let cadera = Vec2::new(cx + lado * 8.0 + incl * 0.2, cadera_y);
            let (rodilla, tobillo) = ik_dos_huesos(cadera, pie, 11.0, 11.0, Vec2::new(dir, -0.3));
            p.miembro(&[cadera, rodilla, tobillo], 8.0, &|s| if s == 0 { pantalon } else { tono(pantalon, 1.25) }, contorno)?;
            // Zapato que apenas asoma, con la punta hacia donde mira.
            p.bloque(tobillo.x - 6.0 + dir * 3.0, tobillo.y, 12.0, 4.0, oscuro, contorno)?;
        }
        p.relleno(cx - 12.0, cadera_y - 2.0, 24.0, 4.0, pantalon)?;

        // --- Torso en percha: barra de hombros y pecho estrecho --------------
        p.figura(
            &[(-16.0, 0.0, 32.0, 4.0), (-8.0, 4.0, 16.0, (alto_cuerpo - 4.0).max(4.0))],
            torso_x,
            torso_y,
            camisa,
            contorno,
        )?;
        let sombra_x = if dir > 0.0 { torso_x + 4.0 } else { torso_x - 8.0 };
        p.relleno(sombra_x, torso_y + 4.0, 4.0, (alto_cuerpo - 4.0).max(4.0), oscuro)?;
        p.relleno(torso_x - 16.0 + if dir > 0.0 { 24.0 } else { 0.0 }, torso_y, 8.0, 4.0, oscuro)?;

        // Código de barras: dos filas de celdas que corren (y se aceleran al
        // perseguir). Es a la vez adorno y medidor de alerta.
        let velocidad = 2.0 + 14.0 * alerta + if persiguiendo { 6.0 } else { 0.0 };
        let paso_codigo = (tiempo * velocidad) as i32;
        for fila in 0..2 {
            for i in 0..4 {
                let v = azar_u((i + paso_codigo * if fila == 0 { 1 } else { -1 } + fila * 17).rem_euclid(1000) as u32) % 4;
                let color = match v {
                    0 => muy_oscuro,
                    1 => oscuro,
                    2 => piel_sombra,
                    _ => if persiguiendo { blanco } else { claro },
                };
                if torso_y + 4.0 + fila as f32 * 4.0 < torso_y + alto_cuerpo {
                    p.relleno(torso_x - 8.0 + i as f32 * 4.0, torso_y + 4.0 + fila as f32 * 4.0, 4.0, 4.0, color)?;
                }
            }
        }

        // --- Brazos flacos con IK, manga arremangada y dedos largos ----------
        let hombro_y = torso_y + 4.0;
        for (i, lado) in [-1.0_f32, 1.0].into_iter().enumerate() {
            let hombro = Vec2::new(torso_x + lado * 16.0, hombro_y);
            let mano = Vec2::new(torso_x, hombro_y) + self.manos[i];
            let (codo, muneca) = ik_dos_huesos(hombro, mano, 10.0, 10.0, Vec2::new(lado, 0.6));
            p.miembro(&[hombro, codo], 8.0, &|_| camisa, contorno)?;
            p.miembro(&[codo, muneca], 4.0, &|_| piel, contorno)?;
            p.bloque(codo.x - 4.0, codo.y - 2.0, 8.0, 4.0, claro, contorno)?;
            let marca = codo.lerp(muneca, 0.6);
            p.relleno(marca.x - 2.0, marca.y - 2.0, 4.0, 4.0, muy_oscuro)?;
            // Dedos: se abren en abanico cuanto más ansioso está.
            let eje = (muneca - codo).normalize_or_zero();
            let eje = if eje == Vec2::ZERO { Vec2::new(dir, 0.0) } else { eje };
            let normal = Vec2::new(-eje.y, eje.x);
            let abierta = if persiguiendo { 0.6 + 0.4 * alerta } else if self.derrotado { 1.0 } else { 0.25 };
            let apertura = 3.0 + 6.0 * abierta;
            p.bloque(muneca.x - 4.0, muneca.y - 4.0, 8.0, 8.0, piel, contorno)?;
            for k in [-1.0_f32, 0.0, 1.0] {
                let base = muneca + eje * 5.0 + normal * k * apertura * 0.5;
                let punta = muneca + eje * 10.0 + normal * k * apertura;
                p.miembro(&[base, punta], 4.0, &|_| piel_sombra, contorno)?;
            }
        }

        // --- Cuello (se estira al sospechar) y cabeza partida ----------------
        let tic = if (self.reloj + (self.fase * 50.0) as u32) % 110 < 3 { 4.0 * dir } else { 0.0 };
        let cuello = 4.0 + if vigilando { 4.0 } else { 0.0 };
        let cabeza_x = cuadricula(cx + incl + self.cabeza.x + tic);
        let cabeza_y = cuadricula(torso_y - 28.0 - cuello + self.cabeza.y - estira * 0.4);
        let hx = cabeza_x - 16.0;
        let cuello_alto = torso_y - (cabeza_y + 20.0);
        p.bloque(torso_x - 4.0, cabeza_y + 20.0, 8.0, cuello_alto.max(4.0), piel_sombra, contorno)?;
        p.tramado(torso_x - 4.0, cabeza_y + 20.0, 8.0, cuello_alto.max(4.0), oscuro, 0)?;

        // La mitad derecha se desplaza: una grieta que se abre con la alerta.
        let quiebre = if self.derrotado {
            8.0
        } else if persiguiendo {
            4.0 + if (tiempo * 9.0 + self.fase).sin() > 0.6 { 4.0 } else { 0.0 }
        } else if vigilando {
            4.0
        } else {
            0.0
        };
        let qd = quiebre;
        p.figura(&[(4.0, 0.0, 12.0, 4.0), (0.0, 4.0, 16.0, 20.0), (4.0, 24.0, 12.0, 4.0)], hx, cabeza_y, piel, contorno)?;
        p.figura(&[(0.0, 0.0, 12.0, 4.0), (0.0, 4.0, 16.0, 20.0), (0.0, 24.0, 12.0, 4.0)], hx + 16.0, cabeza_y + qd, piel, contorno)?;
        p.relleno(hx + 28.0, cabeza_y + qd + 4.0, 4.0, 20.0, piel_sombra)?;
        if quiebre > 0.0 {
            // Hueco oscuro entre las dos mitades.
            p.relleno(hx + 12.0, cabeza_y + 4.0, 4.0, 4.0, muy_oscuro)?;
        }

        // Ojos cuadrados y enormes como los del jugador, hundidos entre
        // ojeras oscuras; se abren de par en par al verte.
        let parpadeo = !persiguiendo && (self.reloj + (self.fase * 30.0) as u32) % 170 < 7;
        let sobresalto = self.cuadros_exclamacion > 18;
        let pupila_x = ((self.mirada_x + 1.0) * 0.5).round() * 4.0;
        for (i, ex) in [hx + 4.0, hx + 20.0].into_iter().enumerate() {
            let signo_ojo = if i == 0 { -1.0_f32 } else { 1.0 };
            let dy = if i == 1 { qd } else { 0.0 };
            p.relleno(ex, cabeza_y + 20.0 + dy, 8.0, 4.0, muy_oscuro)?;
            if parpadeo {
                p.relleno(ex, cabeza_y + 16.0 + dy, 8.0, 4.0, contorno)?;
                continue;
            }
            let (y0, alto) = if sobresalto {
                (cabeza_y + 8.0 + dy, 12.0)
            } else if self.estado == EstadoIA::Sospecha && signo_ojo == -dir {
                (cabeza_y + 16.0 + dy, 4.0)
            } else {
                (cabeza_y + 12.0 + dy, 8.0)
            };
            p.bloque(ex, y0, 8.0, alto, blanco, contorno)?;
            let huecos = (alto - 4.0) / 4.0;
            let (mut px_, mut py_) = (pupila_x, ((self.mirada_y + 1.0) * 0.5 * huecos).round() * 4.0);
            if self.derrotado {
                // Mareado: la pupila da vueltas.
                let giro = (tiempo * 8.0 + i as f32) as i32 % 4;
                px_ = [0.0, 4.0, 4.0, 0.0][giro as usize];
                py_ = [0.0_f32, 0.0, 4.0, 4.0][giro as usize].min(huecos * 4.0);
            }
            p.relleno(ex + px_, y0 + py_, 4.0, 4.0, contorno)?;
        }

        // Nariz larga y caída que apunta hacia donde mira.
        p.relleno(hx + 12.0, cabeza_y + 12.0, 4.0, 8.0, piel_sombra)?;
        let punta_x = if self.direccion > 0 { hx + 12.0 } else { hx + 8.0 };
        p.bloque(punta_x, cabeza_y + 20.0, 8.0, 4.0, piel_sombra, contorno)?;

        // Mejillas chupadas y boca floja con un solo diente.
        let boca_y = cabeza_y + 24.0;
        p.relleno(hx + 4.0, boca_y, 4.0, 4.0, oscuro)?;
        p.relleno(hx + 24.0, boca_y + qd, 4.0, 4.0, oscuro)?;
        if persiguiendo {
            let abierta = (self.reloj as f32 * 0.3).sin().abs() > 0.5 || alerta > 0.6;
            p.relleno(hx + 8.0, boca_y, 16.0, if abierta { 8.0 } else { 4.0 }, contorno)?;
            for dx in [8.0, 14.0, 20.0] {
                p.relleno(hx + dx, boca_y, 4.0, 4.0, blanco)?;
            }
        } else if sobresalto || self.estado == EstadoIA::Busqueda {
            p.relleno(hx + 12.0, boca_y, 4.0, 4.0, contorno)?;
        } else if self.estado == EstadoIA::Sospecha {
            let x = if self.direccion > 0 { hx + 12.0 } else { hx + 8.0 };
            p.relleno(x, boca_y, 8.0, 4.0, contorno)?;
        } else {
            p.relleno(hx + 8.0, boca_y, 16.0, 4.0, contorno)?;
            let diente = if self.direccion > 0 { hx + 16.0 } else { hx + 8.0 };
            p.relleno(diente, boca_y, 4.0, 4.0, blanco)?;
        }

        // Cejas en escalón: preocupadas, y furiosas al perseguir.
        let (baja, alta) = (cabeza_y + 8.0, cabeza_y + 4.0);
        for (i, (x_ext, x_int)) in [(hx + 4.0, hx + 8.0), (hx + 24.0, hx + 20.0)].into_iter().enumerate() {
            let lado = if i == 0 { -1.0_f32 } else { 1.0 };
            let dy = if i == 1 { qd } else { 0.0 };
            let (y_ext, y_int) = if persiguiendo {
                (alta, baja)
            } else if sobresalto || (self.estado == EstadoIA::Sospecha && lado == dir) {
                (alta, alta)
            } else {
                (baja, alta)
            };
            p.relleno(x_ext, y_ext + dy, 4.0, 4.0, contorno)?;
            p.relleno(x_int, y_int + dy, 4.0, 4.0, contorno)?;
        }

        // Pelo hecho un nido: melena, patillas desiguales, flequillo mellado
        // y mechones que se erizan cuanto más sospecha.
        p.relleno(hx - 4.0, cabeza_y - 4.0, 40.0, 8.0, pelo)?;
        p.relleno(hx - 4.0, cabeza_y + 4.0, 4.0, 16.0, pelo)?;
        p.relleno(hx + 32.0, cabeza_y + 4.0 + qd, 4.0, 12.0, pelo)?;
        p.relleno(hx, cabeza_y + 4.0, 8.0, 4.0, pelo)?;
        p.relleno(hx + 24.0, cabeza_y + 4.0 + qd, 8.0, 4.0, pelo)?;
        let viento = (-self.vel_x / self.velocidad_persecucion.max(1.0)).clamp(-1.0, 1.0);
        let extra = (self.sospecha * 2.0).round();
        for (i, base) in [1.0_f32, 2.0, 1.0, 2.0, 1.0, 2.0, 1.0, 2.0].into_iter().enumerate() {
            let sacudida = if self.sospecha > 0.4 && (tiempo * 14.0 + i as f32 * 1.7).sin() > 0.6 { 4.0 } else { 0.0 };
            for nivel in 0..(base + extra) as i32 {
                let desplaza = (viento * nivel as f32 * 3.0).round();
                p.relleno(hx + i as f32 * 4.0 + desplaza + sacudida, cabeza_y - 8.0 - nivel as f32 * 4.0, 4.0, 4.0, pelo)?;
            }
        }

        // Ojo del vacío: una ranura en la frente que se abre con la alerta y
        // sigue al jugador. Hace de indicador mudo de que ya te ha visto.
        let ojo_abierto = alerta > 0.35 || persiguiendo || sobresalto;
        if ojo_abierto {
            p.bloque(hx + 12.0, cabeza_y, 8.0, 4.0, blanco, contorno)?;
            let px3 = ((self.mirada_x + 1.0) * 0.5).round() * 4.0;
            p.relleno(hx + 12.0 + px3, cabeza_y, 4.0, 4.0, contorno)?;
        } else {
            p.relleno(hx + 12.0, cabeza_y, 8.0, 4.0, muy_oscuro)?;
        }

        // Cuello abierto: solapas de la camisa.
        p.relleno(torso_x - 12.0, torso_y, 4.0, 4.0, claro)?;
        p.relleno(torso_x + 8.0, torso_y, 4.0, 4.0, claro)?;

        // Señal sobre la cabeza: "!" al detectar, "?" al sospechar o buscar.
        let alto_pelo = 8.0 + (2.0 + extra) * 4.0;
        let senal_x = cabeza_x;
        let senal_y = cabeza_y - alto_pelo - 24.0 + (tiempo * 6.0).sin() * 1.5;
        if self.cuadros_exclamacion > 0 {
            let piezas = [(0.0, 0.0, 4.0, 12.0), (0.0, 16.0, 4.0, 4.0)];
            p.figura(&piezas, senal_x - 2.0, senal_y, Color::WHITE, contorno)?;
        } else if vigilando {
            let piezas = [(0.0, 0.0, 12.0, 4.0), (8.0, 4.0, 4.0, 4.0), (4.0, 8.0, 8.0, 4.0), (4.0, 16.0, 4.0, 4.0)];
            p.figura(&piezas, senal_x - 6.0, senal_y, claro, contorno)?;
        }

        // Glitch horizontal al perseguir.
        if persiguiendo && ((tiempo * 17.0 + self.fase).sin() > 0.93) {
            p.alfa = 0.7;
            p.relleno(cx - 16.0 + 4.0 * dir, cabeza_y + 12.0, 32.0, 4.0, claro)?;
            p.alfa = 1.0;
        }

        // Restos que se desprenden del cuerpo, se alejan y se disuelven.
        let n = if self.derrotado { 8 } else { 2 + (alerta * 4.0) as usize };
        let centro = Vec2::new(cx, torso_y + 4.0);
        for k in 0..n {
            let fase = (tiempo * 0.5 + k as f32 * 0.37 + self.fase).fract();
            let ang = k as f32 * 2.399 + tiempo * 0.6;
            let radio = 14.0 + 26.0 * fase;
            let pos = centro + Vec2::new(ang.cos() * radio, ang.sin() * radio * 0.8 - fase * 10.0);
            p.alfa = (1.0 - fase).clamp(0.0, 1.0) * 0.9;
            let color = [claro, medio, oscuro][k % 3];
            let lado = if k % 4 == 0 && fase < 0.4 { 8.0 } else { 4.0 };
            p.relleno(pos.x - lado / 2.0, pos.y - lado / 2.0, lado, lado, color)?;
        }
        p.alfa = 1.0;

        for q in &self.polvo {
            p.alfa = (q.vida as f32 / 14.0 * 0.8).clamp(0.0, 1.0);
            p.relleno(q.x - 2.0, q.y - 2.0, 4.0, 4.0, gris(1.1))?;
        }
        Ok(())
    }
}

fn azar_u(n: u32) -> u32 {
    let mut h = n.wrapping_mul(0x9E37_79B1);
    h ^= h >> 15;
    h = h.wrapping_mul(0x85EB_CA77);
    h ^ (h >> 13)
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
                let centro = p.clon.rect.centro() + desplazamiento;
                malla.rectangle(
                    DrawMode::fill(),
                    rect_pixel(centro.x - 48.0, centro.y - 48.0, 96.0, 96.0),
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

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    fn enemigo() -> EntidadGris {
        let mut rng = rand::rngs::StdRng::seed_from_u64(7);
        EntidadGris::nueva(&mut rng, 100, 100, 1.0, 2.0, 200.0)
    }

    #[test]
    fn mirada_explora_horizontal_y_vertical_sin_objetivo() {
        let mut enemigo = enemigo();
        let (mut min_x, mut max_x, mut min_y, mut max_y) = (1.0_f32, -1.0_f32, 1.0_f32, -1.0_f32);
        for cuadro in 0..900 {
            enemigo.reloj = cuadro;
            enemigo.actualizar_mirada(None);
            min_x = min_x.min(enemigo.mirada_x);
            max_x = max_x.max(enemigo.mirada_x);
            min_y = min_y.min(enemigo.mirada_y);
            max_y = max_y.max(enemigo.mirada_y);
        }
        assert!(min_x < -0.7 && max_x > 0.7);
        assert!(min_y < -0.6 && max_y > 0.6);
    }

    #[test]
    fn mirada_se_fija_y_se_reorienta_hacia_el_objetivo() {
        let mut enemigo = enemigo();
        enemigo.estado = EstadoIA::Persecucion;
        let centro = (enemigo.rect.centro_x(), enemigo.rect.centro_y());

        for _ in 0..12 {
            enemigo.actualizar_mirada(Some((centro.0 + 100, centro.1 + 100)));
        }
        assert!(enemigo.mirada_x > 0.9 && enemigo.mirada_y > 0.9);

        for _ in 0..12 {
            enemigo.actualizar_mirada(Some((centro.0 - 100, centro.1 - 100)));
        }
        assert!(enemigo.mirada_x < -0.9 && enemigo.mirada_y < -0.9);
    }
}


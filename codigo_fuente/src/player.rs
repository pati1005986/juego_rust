//! El personaje controlable: física con inercia, coyote time, buffer de
//! salto, salto variable, doble salto con giro, dash, agacharse y caída
//! rápida; más su dibujo pixel-art procedural con squash & stretch.
//!
//! El personaje no lee el teclado ni reproduce audio por su cuenta: recibe
//! una [`EntradaJugador`] por paso de física y deja los efectos de sonido en
//! una cola ([`Jugador::sonidos`]) que el juego vacía. Así el mismo código
//! sirve para el jugador y para el clon perseguidor (que lo "pilota" una IA),
//! y la simulación es reproducible con una entrada grabada.

use crate::physics::{
    acercar, color_a_hsv, con_alfa, desaturar, interpolar, invertir, tono, Plataforma, Rectangulo,
};
use ggez::glam::Vec2;
use ggez::graphics::{self, Canvas, Color, DrawMode, DrawParam, Mesh, MeshBuilder};
use ggez::{Context, GameResult};
use rand::Rng;
use std::f32::consts::{PI, TAU};

/// Duración de un paso de física fijo, en milisegundos (60 Hz).
pub const MS_POR_PASO: f32 = 1000.0 / 60.0;

/// Efectos de sonido que puede pedir cualquier entidad.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sonido {
    Salto,
    DobleSalto,
    Paso,
    Aterrizaje,
    Dash,
    Grunido,
    Rugido,
    Transicion,
    GameOver,
    Flashback,
    Victoria,
}

/// Estado de los controles durante un paso de física.
#[derive(Debug, Clone, Copy, Default)]
pub struct EntradaJugador {
    pub izquierda: bool,
    pub derecha: bool,
    pub abajo: bool,
    /// Si la tecla de salto sigue pulsada (salto variable).
    pub salto_mantenido: bool,
}

/// Ajustes de agarre del modo infinito. `None` = constantes por defecto.
#[derive(Debug, Clone, Copy)]
pub struct Agarre {
    pub aceleracion_suelo: f32,
    pub friccion_suelo: f32,
    pub factor_giro: f32,
    pub aceleracion_aire: f32,
    pub friccion_aire: f32,
    pub deriva: f32,
}

#[derive(Debug, Clone, Copy)]
struct Particula {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    vida: i32,
    tam: f32,
}

#[derive(Debug, Clone, Copy)]
struct Rastro {
    rect: Rectangulo,
    vida: i32,
}

/// Personaje humanoide controlable.
#[derive(Debug, Clone)]
pub struct Jugador {
    pub rect: Rectangulo,
    pub color: Color,
    altura_normal: i32,
    altura_agachado: i32,

    // --- Física ---
    pub vel_x: f32,
    pub vel_y: f32,
    pub velocidad: f32,
    pub gravedad: f32,
    pub fuerza_salto: f32,
    pub pesado: bool,
    pub potenciador_infinito: bool,
    potenciador_infinito_frames: i32,
    pub acel_suelo: f32,
    pub friccion_suelo: f32,
    pub acel_aire: f32,
    pub acel_aire_doble_salto: f32,
    pub friccion_aire: f32,
    pub factor_giro: f32,
    deriva: f32,
    fase_deriva: f32,
    frames_deriva: u32,
    pub en_suelo: bool,
    /// Índice de la plataforma pisada en el vector del nivel.
    pub plataforma_actual: Option<usize>,
    pub resto_x: f32,
    pub resto_y: f32,

    // --- Salto justo ---
    coyote_restante: i32,
    buffer_salto_restante: i32,
    pub salto_ejecutado_este_frame: bool,
    /// Se usó el doble salto; el juego lo consume para sumar al combo.
    /// (En la versión Pygame la bandera equivalente se borraba dentro de
    /// `mover` antes de que el juego la leyera, así que los saltos aéreos
    /// nunca sumaban al combo.)
    pub doble_salto_ejecutado: bool,
    salto_sostenido: bool,
    tecla_salto_soltada: bool,
    saltos_maximos: i32,
    saltos_restantes: i32,
    girando: bool,
    angulo_giro: f32,
    doble_salto_activo: bool,

    // --- Dash ---
    pub dash_habilitado: bool,
    dashes_maximos: i32,
    dashes_disponibles: i32,
    pub dash_restante: i32,
    dash_enfriamiento: i32,
    dash_direccion: i32,
    pub dash_ejecutado_este_frame: bool,
    rastro: Vec<Rastro>,
    factor_particulas: f32,

    // --- Postura ---
    pub direccion: i32,
    agachado: bool,
    agachado_animacion: f32,

    // --- Muerte por trampa ---
    pub muriendo: bool,
    tiempo_muerte: f32,
    plataforma_devora: Option<usize>,

    // --- Animación ---
    reloj_ms: f32,
    tiempo_animacion: f32,
    balanceo: f32,
    bob: f32,
    bob_cabeza: f32,
    inclinacion: f32,
    tiempo_idle: f32,
    amplitud_paso: f32,
    pose_aire: f32,
    derrapando: bool,
    acel_x_suave: f32,
    vel_x_previa: f32,
    cabeza_retraso: f32,
    direccion_previa: i32,
    giro_frames: i32,
    escala_y: f32,
    escala_y_objetivo: f32,
    vel_escala: f32,
    aterrizaje_ms: Option<f32>,
    despegue_ms: Option<f32>,
    compresion_aterrizaje: f32,
    contador_particulas_caida: i32,
    contador_derrape: i32,
    parpadeando: bool,
    proximo_parpadeo_ms: f32,
    fin_parpadeo_ms: f32,
    mirada_invertida: bool,
    proxima_mirada_ms: f32,
    particulas: Vec<Particula>,

    // --- Expresión según el nivel ---
    euforico: bool,
    paranoico: bool,
    desesperado: bool,
    cansado: bool,

    // --- Integración con el juego ---
    /// Sonidos pedidos durante el último paso; el juego los reproduce.
    pub sonidos: Vec<Sonido>,
    /// Si es `true` no encola sonidos (lo usa el clon).
    pub silencioso: bool,
    /// Dibuja los colores en negativo (el clon perseguidor).
    pub negativo: bool,
    /// Opacidad extra al dibujar (reaparición del clon).
    pub opacidad: f32,
    /// Última plataforma sobre la que aterrizó y con qué fuerza.
    pub aterrizaje_reciente: Option<(usize, f32)>,
}

impl Jugador {
    pub const COYOTE_FRAMES: i32 = 12;
    pub const BUFFER_SALTO_FRAMES: i32 = 8;
    pub const ACEL_SUELO: f32 = 1.15;
    pub const FRICCION_SUELO: f32 = 0.95;
    pub const ACEL_AIRE: f32 = 0.65;
    pub const ACEL_AIRE_DOBLE_SALTO: f32 = 0.80;
    pub const FRICCION_AIRE: f32 = 0.25;
    pub const FACTOR_GIRO: f32 = 1.8;
    pub const VEL_AGACHADO: f32 = 0.55;
    pub const FACTOR_CAIDA: f32 = 1.2;
    pub const FACTOR_SALTO_CORTO: f32 = 2.4;
    pub const VEL_CAIDA_MAX: f32 = 16.0;
    pub const FACTOR_CAIDA_RAPIDA: f32 = 2.2;
    pub const VEL_CAIDA_RAPIDA_MAX: f32 = 22.0;
    pub const AJUSTE_ESQUINA: i32 = 10;
    pub const FUERZA_SALTO: f32 = -13.0;
    pub const FACTOR_DOBLE_SALTO: f32 = 0.88;
    pub const ENERGIA_EUFORIA: f32 = 1.4;
    pub const ESTIRAR_MAX: f32 = 0.18;
    pub const FRAMES_GIRO: i32 = 5;
    pub const INCLINACION_MAX: f32 = 7.0;
    pub const DASH_FRAMES: i32 = 9;
    pub const DASH_VELOCIDAD: f32 = 15.0;
    pub const DASH_ENFRIAMIENTO: i32 = 24;
    pub const RASTRO_FRAMES: i32 = 8;
    pub const FACTOR_PESO_MOVIMIENTO: f32 = 0.52;
    pub const FACTOR_PESO_SALTO: f32 = 0.72;
    pub const DURACION_POTENCIADOR_INFINITO: i32 = 480;
    pub const FACTOR_VELOCIDAD_POTENCIADA: f32 = 1.4;
    pub const FACTOR_DASH_POTENCIADO: f32 = 1.6;
    const VIDA_PARTICULA: i32 = 18;
    const VIDA_ESTELA: i32 = 14;
    const MAX_PARTICULAS: usize = 120;
    /// Mitad del alto de pie: el dibujo usa el centro del cuerpo como origen.
    const MEDIO_ALTO: f32 = 35.0;

    pub fn nuevo(rng: &mut impl Rng, x: i32, y: i32, color: Color, dash_habilitado: bool) -> Self {
        Self {
            rect: Rectangulo::nuevo(x, y, 40, 70),
            color,
            altura_normal: 70,
            altura_agachado: 44,
            vel_x: 0.0,
            vel_y: 0.0,
            velocidad: 6.0,
            gravedad: 0.6,
            fuerza_salto: Self::FUERZA_SALTO,
            pesado: false,
            potenciador_infinito: false,
            potenciador_infinito_frames: 0,
            acel_suelo: Self::ACEL_SUELO,
            friccion_suelo: Self::FRICCION_SUELO,
            acel_aire: Self::ACEL_AIRE,
            acel_aire_doble_salto: Self::ACEL_AIRE_DOBLE_SALTO,
            friccion_aire: Self::FRICCION_AIRE,
            factor_giro: Self::FACTOR_GIRO,
            deriva: 0.0,
            fase_deriva: rng.gen_range(0.0..TAU),
            frames_deriva: 0,
            en_suelo: false,
            plataforma_actual: None,
            resto_x: 0.0,
            resto_y: 0.0,
            coyote_restante: 0,
            buffer_salto_restante: 0,
            salto_ejecutado_este_frame: false,
            doble_salto_ejecutado: false,
            salto_sostenido: false,
            tecla_salto_soltada: false,
            saltos_maximos: 2,
            saltos_restantes: 2,
            girando: false,
            angulo_giro: 0.0,
            doble_salto_activo: false,
            dash_habilitado,
            dashes_maximos: 1,
            dashes_disponibles: 1,
            dash_restante: 0,
            dash_enfriamiento: 0,
            dash_direccion: 1,
            dash_ejecutado_este_frame: false,
            rastro: Vec::new(),
            factor_particulas: 1.0,
            direccion: 1,
            agachado: false,
            agachado_animacion: 0.0,
            muriendo: false,
            tiempo_muerte: 0.0,
            plataforma_devora: None,
            reloj_ms: 0.0,
            tiempo_animacion: 0.0,
            balanceo: 0.0,
            bob: 0.0,
            bob_cabeza: 0.0,
            inclinacion: 0.0,
            tiempo_idle: 0.0,
            amplitud_paso: 0.0,
            pose_aire: 0.0,
            derrapando: false,
            acel_x_suave: 0.0,
            vel_x_previa: 0.0,
            cabeza_retraso: 0.0,
            direccion_previa: 1,
            giro_frames: 0,
            escala_y: 1.0,
            escala_y_objetivo: 1.0,
            vel_escala: 0.0,
            aterrizaje_ms: None,
            despegue_ms: None,
            compresion_aterrizaje: 0.76,
            contador_particulas_caida: 0,
            contador_derrape: 0,
            parpadeando: false,
            proximo_parpadeo_ms: rng.gen_range(1200.0..3000.0),
            fin_parpadeo_ms: 0.0,
            mirada_invertida: false,
            proxima_mirada_ms: rng.gen_range(1500.0..3500.0),
            particulas: Vec::new(),
            euforico: false,
            paranoico: false,
            desesperado: false,
            cansado: false,
            sonidos: Vec::new(),
            silencioso: false,
            negativo: false,
            opacidad: 1.0,
            aterrizaje_reciente: None,
        }
    }

    // ------------------------------------------------------------------
    // Configuración
    // ------------------------------------------------------------------

    /// Ajusta cuánto agarre tiene el personaje. `None` = valores de historia.
    pub fn aplicar_agarre(&mut self, agarre: Option<&Agarre>) {
        match agarre {
            Some(a) => {
                self.acel_suelo = a.aceleracion_suelo;
                self.friccion_suelo = a.friccion_suelo;
                self.acel_aire = a.aceleracion_aire;
                self.friccion_aire = a.friccion_aire;
                self.factor_giro = a.factor_giro;
                self.deriva = a.deriva;
            }
            None => {
                self.acel_suelo = Self::ACEL_SUELO;
                self.friccion_suelo = Self::FRICCION_SUELO;
                self.acel_aire = Self::ACEL_AIRE;
                self.friccion_aire = Self::FRICCION_AIRE;
                self.factor_giro = Self::FACTOR_GIRO;
                self.deriva = 0.0;
            }
        }
        // El doble salto conserva su bonus de control sobre el aire base.
        self.acel_aire_doble_salto =
            self.acel_aire + (Self::ACEL_AIRE_DOBLE_SALTO - Self::ACEL_AIRE);
    }

    /// Expresión según el nivel (paranoia, desesperación, cansancio).
    pub fn actualizar_nivel(&mut self, nivel: u32) {
        if self.euforico {
            self.paranoico = false;
            self.desesperado = false;
            self.cansado = false;
            return;
        }
        self.paranoico = (10..30).contains(&nivel);
        self.desesperado = (21..30).contains(&nivel);
        self.cansado = nivel >= 30;
    }

    /// Modo infinito: eufórico e inquieto (solo cambia el aspecto).
    pub fn fijar_euforico(&mut self, valor: bool) {
        if valor == self.euforico {
            return;
        }
        self.euforico = valor;
        if valor {
            self.paranoico = false;
            self.desesperado = false;
            self.cansado = false;
        } else {
            self.rastro.clear();
        }
    }

    fn energia(&self) -> f32 {
        if self.euforico {
            Self::ENERGIA_EUFORIA
        } else {
            1.0
        }
    }

    /// `true` si el color del personaje es morado (huevo de pascua del baile).
    pub fn es_morado(&self) -> bool {
        let (matiz, saturacion, valor) = color_a_hsv(self.color);
        saturacion >= 0.35 && valor >= 0.2 && (0.70..=0.86).contains(&matiz)
    }

    /// Elimina el impulso y las acciones pendientes entre niveles.
    pub fn reiniciar_movimiento(&mut self) {
        self.pesado = false;
        self.potenciador_infinito = false;
        self.potenciador_infinito_frames = 0;
        self.vel_x = 0.0;
        self.vel_y = 0.0;
        self.resto_x = 0.0;
        self.resto_y = 0.0;
        self.en_suelo = false;
        self.plataforma_actual = None;
        self.coyote_restante = 0;
        self.buffer_salto_restante = 0;
        self.salto_ejecutado_este_frame = false;
        self.salto_sostenido = false;
        self.tecla_salto_soltada = false;
        self.saltos_restantes = self.saltos_maximos;
        self.girando = false;
        self.angulo_giro = 0.0;
        self.doble_salto_activo = false;
        self.dashes_disponibles = self.dashes_maximos;
        self.dash_restante = 0;
        self.dash_enfriamiento = 0;
        self.dash_ejecutado_este_frame = false;
        self.rastro.clear();
        self.derrapando = false;
        self.acel_x_suave = 0.0;
        self.vel_x_previa = 0.0;
        self.cabeza_retraso = 0.0;
        self.giro_frames = 0;
    }

    fn sonar(&mut self, sonido: Sonido) {
        if !self.silencioso {
            self.sonidos.push(sonido);
        }
    }

    // ------------------------------------------------------------------
    // Física
    // ------------------------------------------------------------------

    /// Un paso de física de 1/60 s: entrada -> velocidad -> colisiones.
    pub fn mover(
        &mut self,
        plataformas: &[Plataforma],
        entrada: EntradaJugador,
        rng: &mut impl Rng,
    ) {
        self.reloj_ms += MS_POR_PASO;
        if self.muriendo {
            self.actualizar_particulas();
            return;
        }

        if self.potenciador_infinito_frames > 0 {
            self.potenciador_infinito_frames -= 1;
            if self.potenciador_infinito_frames == 0 {
                self.potenciador_infinito = false;
            }
        }

        let estaba_en_suelo_antes = self.en_suelo;

        if self.coyote_restante > 0 {
            self.coyote_restante -= 1;
            if self.coyote_restante == 0 {
                // Caminar fuera de un borde ya gasta el salto "de suelo".
                self.saltos_restantes = self.saltos_restantes.min(self.saltos_maximos - 1);
            }
        }
        if self.buffer_salto_restante > 0 {
            self.buffer_salto_restante -= 1;
        }
        if self.dash_enfriamiento > 0 {
            self.dash_enfriamiento -= 1;
        }

        if !entrada.salto_mantenido {
            self.tecla_salto_soltada = true;
            self.salto_sostenido = false;
        }

        // --- Agacharse ---
        let quiere_agacharse = entrada.abajo;
        if quiere_agacharse && !self.agachado {
            self.cambiar_altura(self.altura_agachado);
            self.agachado = true;
        } else if !quiere_agacharse && self.agachado && self.puede_estar_de_pie(plataformas) {
            self.cambiar_altura(self.altura_normal);
            self.agachado = false;
        }
        let objetivo_agachado = if self.agachado { 1.0 } else { 0.0 };
        self.agachado_animacion = interpolar(self.agachado_animacion, objetivo_agachado, 0.28);

        // --- Movimiento horizontal con inercia ---
        let dir_input: i32 = if entrada.derecha {
            1
        } else if entrada.izquierda {
            -1
        } else {
            0
        };
        let en_dash = self.dash_restante > 0;
        if dir_input != 0 && !en_dash {
            self.direccion = dir_input;
        }

        if en_dash {
            let factor_dash = if self.potenciador_infinito {
                Self::FACTOR_DASH_POTENCIADO
            } else {
                1.0
            };
            self.vel_x = self.dash_direccion as f32 * Self::DASH_VELOCIDAD * factor_dash;
            self.vel_y = 0.0;
            self.dash_restante -= 1;
            if self.rastro.len() < 12 {
                self.rastro.push(Rastro {
                    rect: self.rect,
                    vida: Self::RASTRO_FRAMES,
                });
            }
            if self.dash_restante == 0 {
                self.vel_escala = 0.08; // rebote al frenar
                // Sale del dash conservando algo de impulso.
                let factor_velocidad = if self.potenciador_infinito {
                    Self::FACTOR_VELOCIDAD_POTENCIADA
                } else {
                    1.0
                };
                self.vel_x = self.dash_direccion as f32 * self.velocidad * 1.3 * factor_velocidad;
                let factor = if self.potenciador_infinito { 0.65 } else { 1.0 };
                self.dash_enfriamiento = (Self::DASH_ENFRIAMIENTO as f32 * factor).round() as i32;
            }
        } else {
            let factor_peso = if self.pesado {
                Self::FACTOR_PESO_MOVIMIENTO
            } else {
                1.0
            };
            let factor_velocidad = if self.potenciador_infinito {
                Self::FACTOR_VELOCIDAD_POTENCIADA
            } else {
                1.0
            };
            let vel_max = self.velocidad
                * if self.agachado {
                    Self::VEL_AGACHADO
                } else {
                    1.0
                }
                * factor_peso
                * factor_velocidad;
            let (mut aceleracion, mut friccion) = if self.en_suelo {
                self.doble_salto_activo = false;
                (self.acel_suelo, self.friccion_suelo)
            } else {
                let acel = if self.doble_salto_activo {
                    self.acel_aire_doble_salto
                } else {
                    self.acel_aire
                };
                (acel, self.friccion_aire)
            };
            aceleracion *= factor_peso;
            friccion *= factor_peso;
            if dir_input != 0 {
                if self.vel_x * (dir_input as f32) < 0.0 {
                    // Invertir el sentido frena más rápido.
                    aceleracion *= self.factor_giro;
                }
                self.vel_x = acercar(self.vel_x, dir_input as f32 * vel_max, aceleracion);
            } else {
                self.vel_x = acercar(self.vel_x, 0.0, friccion);
            }

            // Tambaleo: dos senos de frecuencias distintas, legible y compensable.
            if self.deriva > 0.0 && (dir_input != 0 || !self.en_suelo) {
                self.frames_deriva += 1;
                let t = self.frames_deriva as f32;
                let onda = ((t * 0.11 + self.fase_deriva).sin()
                    + 0.7 * (t * 0.047 + 1.3 * self.fase_deriva).sin())
                    / 1.7;
                self.vel_x += onda * self.deriva;
            }
        }

        // Salto "guardado" en el buffer: se ejecuta en cuanto es válido.
        if self.buffer_salto_restante > 0 {
            let salto_de_suelo = self.en_suelo || self.coyote_restante > 0;
            if salto_de_suelo
                || (self.saltos_restantes > 0 && !self.aterrizaje_inminente(plataformas))
            {
                self.saltar(rng);
                self.salto_sostenido = !self.tecla_salto_soltada;
                self.buffer_salto_restante = 0;
            }
        }

        // Arrastre por plataformas móviles.
        if self.en_suelo {
            if let Some(indice) = self.plataforma_actual {
                let (dx, dy) = plataformas[indice].desplazamiento_reciente;
                self.rect.x += dx;
                self.rect.y += dy;
            }
        }

        // --- Gravedad: más ligera subiendo, más firme bajando ---
        if !en_dash {
            let mut gravedad = self.gravedad;
            if self.pesado {
                gravedad *= 1.25;
            }
            let mut vel_caida_max = Self::VEL_CAIDA_MAX;
            if self.vel_y > 0.0 {
                gravedad *= Self::FACTOR_CAIDA;
                if quiere_agacharse && !self.en_suelo {
                    gravedad *= Self::FACTOR_CAIDA_RAPIDA;
                    vel_caida_max = Self::VEL_CAIDA_RAPIDA_MAX;
                }
            } else if self.vel_y < 0.0 && !self.salto_sostenido {
                gravedad *= Self::FACTOR_SALTO_CORTO;
            }
            self.vel_y = (self.vel_y + gravedad).min(vel_caida_max);
        }

        // --- Eje X ---
        self.resto_x += self.vel_x;
        let paso_x = self.resto_x as i32;
        self.resto_x -= paso_x as f32;
        self.rect.x += paso_x;
        for (indice, plataforma) in plataformas.iter().enumerate() {
            let hitbox = plataforma.rect_colision();
            if !self.rect.colisiona(&hitbox) {
                continue;
            }
            if self.en_suelo && self.plataforma_actual == Some(indice) {
                continue;
            }
            if paso_x > 0 {
                self.rect.fijar_derecha(hitbox.izquierda());
                self.vel_x = 0.0;
                self.resto_x = 0.0;
            } else if paso_x < 0 {
                self.rect.x = hitbox.derecha();
                self.vel_x = 0.0;
                self.resto_x = 0.0;
            }
        }

        // --- Eje Y ---
        self.resto_y += self.vel_y;
        let paso_y = self.resto_y as i32;
        self.resto_y -= paso_y as f32;
        self.rect.y += paso_y;
        let estaba_en_aire = !self.en_suelo;
        self.en_suelo = false;
        self.plataforma_actual = None;
        let mut impacto: f32 = 0.0;
        for (indice, plataforma) in plataformas.iter().enumerate() {
            let hitbox = plataforma.rect_colision();
            if !self.rect.colisiona(&hitbox) {
                continue;
            }
            if self.vel_y > 0.0 {
                if self.en_suelo && self.plataforma_actual == Some(indice) {
                    continue;
                }
                impacto = impacto.max(self.vel_y);
                self.rect.fijar_abajo(hitbox.arriba());
                self.vel_y = 0.0;
                self.en_suelo = true;
                self.plataforma_actual = Some(indice);
            } else if self.vel_y < 0.0 && !self.esquivar_esquina(&hitbox, plataformas) {
                // Golpe de cabeza (si no basta un empujoncito lateral).
                self.rect.y = hitbox.abajo();
                self.vel_y = 0.0;
            }
        }

        // Sonda de suelo: si hay suelo a 1 px, se pega a él (evita parpadeos).
        if !self.en_suelo && self.vel_y >= 0.0 {
            let sonda = self.rect.desplazado(0, 1);
            if let Some((indice, hitbox)) = plataformas
                .iter()
                .enumerate()
                .map(|(i, p)| (i, p.rect_colision()))
                .find(|(_, hitbox)| sonda.colisiona(hitbox))
            {
                impacto = impacto.max(self.vel_y);
                self.rect.fijar_abajo(hitbox.arriba());
                self.vel_y = 0.0;
                self.en_suelo = true;
                self.plataforma_actual = Some(indice);
            }
        }
        if self.en_suelo {
            self.resto_y = 0.0;
            self.salto_sostenido = false;
        }

        let aterrizando_ahora = self.en_suelo && estaba_en_aire;
        let ahora = self.reloj_ms;

        // Se perdió el suelo caminando hacia un borde: margen de coyote.
        if estaba_en_suelo_antes && !self.en_suelo && !self.salto_ejecutado_este_frame && !en_dash {
            self.coyote_restante = Self::COYOTE_FRAMES;
        }
        if self.en_suelo {
            self.coyote_restante = 0;
        }
        self.salto_ejecutado_este_frame = false;

        if self.en_suelo && self.dash_restante == 0 {
            self.dashes_disponibles = self.dashes_maximos;
        }
        if aterrizando_ahora {
            self.saltos_restantes = self.saltos_maximos;
            self.girando = false;
            self.angulo_giro = 0.0;
        }
        if self.girando {
            self.angulo_giro += 28.0;
            if self.angulo_giro >= 360.0 {
                self.angulo_giro = 0.0;
                self.girando = false;
            }
        }

        self.animar(dir_input, en_dash, aterrizando_ahora, impacto, ahora, rng);

        for rastro in &mut self.rastro {
            rastro.vida -= 1;
        }
        self.rastro.retain(|r| r.vida > 0);
        self.actualizar_particulas();
    }

    /// Animación suavizada, partículas de pasos/derrape y expresividad.
    fn animar(
        &mut self,
        dir_input: i32,
        en_dash: bool,
        aterrizando_ahora: bool,
        impacto: f32,
        ahora: f32,
        rng: &mut impl Rng,
    ) {
        self.acel_x_suave = interpolar(self.acel_x_suave, self.vel_x - self.vel_x_previa, 0.35);
        self.vel_x_previa = self.vel_x;
        let caminando = self.vel_x.abs() > 0.4 && self.en_suelo;
        let intensidad = (self.vel_x.abs() / self.velocidad.max(0.01)).min(1.0);
        let energia = self.energia();
        let fase_previa = self.tiempo_animacion;
        if caminando {
            self.tiempo_animacion += 0.20 * intensidad.max(0.6) * energia;
        }
        self.amplitud_paso = interpolar(
            self.amplitud_paso,
            if caminando { intensidad } else { 0.0 },
            0.25,
        );
        self.pose_aire = interpolar(self.pose_aire, if self.en_suelo { 0.0 } else { 1.0 }, 0.30);

        let objetivo_balanceo = if caminando {
            self.tiempo_animacion.sin() * 8.0 * self.amplitud_paso * energia
        } else {
            0.0
        };
        self.balanceo = interpolar(self.balanceo, objetivo_balanceo, 0.22);
        let objetivo_bob = if caminando {
            self.tiempo_animacion.sin().abs() * 4.5 * self.amplitud_paso * energia
        } else {
            0.0
        };
        self.bob = interpolar(self.bob, objetivo_bob, 0.22);
        self.bob_cabeza = interpolar(self.bob_cabeza, self.bob, 0.14);

        let objetivo_inclinacion = if en_dash {
            9.0 * self.dash_direccion as f32
        } else if caminando || !self.en_suelo {
            let mut objetivo = (self.vel_x / self.velocidad.max(0.01)).clamp(-1.3, 1.3) * 3.5;
            objetivo += self.acel_x_suave.clamp(-1.5, 1.5) * 1.8;
            if self.derrapando {
                objetivo -= if self.vel_x > 0.0 { 2.0 } else { -2.0 };
            }
            objetivo.clamp(-Self::INCLINACION_MAX, Self::INCLINACION_MAX)
        } else if self.euforico {
            (ahora * 0.014).sin() * 2.5
        } else {
            0.0
        };
        self.inclinacion = interpolar(self.inclinacion, objetivo_inclinacion, 0.15);
        let objetivo_retraso = (-self.acel_x_suave * 3.0).clamp(-8.0, 8.0);
        self.cabeza_retraso = interpolar(self.cabeza_retraso, objetivo_retraso, 0.2);

        if self.direccion != self.direccion_previa {
            self.direccion_previa = self.direccion;
            self.giro_frames = Self::FRAMES_GIRO;
        } else if self.giro_frames > 0 {
            self.giro_frames -= 1;
        }
        self.tiempo_idle = if !caminando && self.en_suelo {
            self.tiempo_idle + 0.05
        } else {
            0.0
        };

        // Rebote elástico al aterrizar, proporcional al impacto.
        if aterrizando_ahora {
            let fuerza = ((impacto - 4.0) / 12.0).clamp(0.0, 1.0);
            self.compresion_aterrizaje = 0.88 - 0.14 * fuerza;
            self.aterrizaje_ms = Some(ahora);
            let (cx, abajo, ancho) = (
                self.rect.centro_x() as f32,
                self.rect.abajo() as f32,
                self.rect.ancho as f32,
            );
            self.emitir_particulas(
                rng,
                5 + (fuerza * 8.0) as usize,
                cx,
                abajo,
                ancho * 0.5,
                0.0,
            );
            self.sonar(Sonido::Aterrizaje);
            if let Some(indice) = self.plataforma_actual {
                self.aterrizaje_reciente = Some((indice, impacto / 10.0));
            }
        }

        if !self.en_suelo && !en_dash && self.vel_y > 7.0 {
            self.contador_particulas_caida += 1;
            if self.contador_particulas_caida >= 4 {
                let x = (self.rect.centro_x() - self.direccion * 10) as f32;
                let y = (self.rect.abajo() - 4) as f32;
                self.emitir_particulas(rng, 2, x, y, 5.0, -self.direccion as f32 * 1.2);
                self.contador_particulas_caida = 0;
            }
        } else {
            self.contador_particulas_caida = 0;
        }

        // Squash & stretch según despegue/aterrizaje.
        self.escala_y_objetivo = if en_dash {
            0.76 // aplastado y alargado mientras dura el impulso
        } else if let Some(inicio) = self.aterrizaje_ms {
            let transcurrido = ahora - inicio;
            if transcurrido < 80.0 {
                self.compresion_aterrizaje
            } else if transcurrido < 170.0 {
                1.08
            } else if transcurrido < 260.0 {
                0.97
            } else {
                self.aterrizaje_ms = None;
                1.0
            }
        } else if let (Some(inicio), false) = (self.despegue_ms, self.en_suelo) {
            let transcurrido = ahora - inicio;
            if transcurrido < 110.0 {
                1.14
            } else {
                self.despegue_ms = None;
                self.estiramiento_aire()
            }
        } else if !self.en_suelo {
            self.estiramiento_aire()
        } else if self.euforico {
            1.0 + (0.5 + 0.5 * (self.tiempo_idle * 5.0).sin()) * 0.06
        } else {
            1.0 + self.tiempo_idle.sin() * 0.015
        };
        // Resorte amortiguado: se pasa un poco del objetivo y rebota.
        self.vel_escala = (self.vel_escala + (self.escala_y_objetivo - self.escala_y) * 0.35) * 0.6;
        self.escala_y += self.vel_escala;

        if !caminando && self.amplitud_paso < 0.03 {
            self.tiempo_animacion = 0.0;
        }

        // Pasos (cuando el pie toca el suelo) y derrape.
        let pisada = (fase_previa / PI).floor() != (self.tiempo_animacion / PI).floor();
        if caminando && pisada {
            self.sonar(Sonido::Paso);
            let x = (self.rect.centro_x() - self.direccion * 10) as f32;
            let y = self.rect.abajo() as f32;
            self.emitir_particulas(rng, 3, x, y, 6.0, 0.0);
        }
        let derrapando = self.en_suelo
            && ((dir_input != 0 && self.vel_x * (dir_input as f32) < -2.5)
                || (dir_input == 0 && self.vel_x.abs() > 4.5));
        self.derrapando = derrapando;
        if derrapando {
            self.contador_derrape += 1;
            if self.contador_derrape % 3 == 0 {
                let sesgo = if self.vel_x > 0.0 { 1.4 } else { -1.4 };
                let x = (self.rect.centro_x() - self.direccion * 6) as f32;
                let y = self.rect.abajo() as f32;
                self.emitir_particulas(rng, 2, x, y, 5.0, sesgo);
            }
        } else {
            self.contador_derrape = 0;
        }

        // Estela retro: una "foto" cada pocos pasos al correr o saltar.
        let paso_actual = (ahora / MS_POR_PASO).round() as i32;
        if self.euforico
            && !en_dash
            && paso_actual % 3 == 0
            && (self.vel_x.abs() > 3.0 || !self.en_suelo)
        {
            self.rastro.push(Rastro {
                rect: self.rect,
                vida: Self::VIDA_ESTELA,
            });
        }

        // Parpadeo y mirada ociosa.
        if !self.euforico && !self.parpadeando && ahora >= self.proximo_parpadeo_ms {
            self.parpadeando = true;
            self.fin_parpadeo_ms = ahora + 90.0;
        } else if self.parpadeando && ahora >= self.fin_parpadeo_ms {
            self.parpadeando = false;
            self.proximo_parpadeo_ms = ahora + rng.gen_range(1800.0..4200.0);
        }
        if caminando || !self.en_suelo {
            self.mirada_invertida = false;
        } else if ahora >= self.proxima_mirada_ms {
            if self.euforico {
                self.mirada_invertida = rng.gen_bool(0.5);
                self.proxima_mirada_ms = ahora + rng.gen_range(250.0..700.0);
            } else {
                self.mirada_invertida = rng.gen_bool(0.4);
                self.proxima_mirada_ms = ahora + rng.gen_range(1200.0..3200.0);
            }
        }
    }

    fn estiramiento_aire(&self) -> f32 {
        let rapidez = (self.vel_y.abs() / Self::VEL_CAIDA_MAX).min(1.0);
        1.0 + Self::ESTIRAR_MAX * rapidez
    }

    /// Y de la plataforma más alta justo debajo de los pies (o `None`).
    fn superficie_bajo_los_pies(&self, plataformas: &[Plataforma]) -> Option<i32> {
        plataformas
            .iter()
            .map(Plataforma::rect_colision)
            .filter(|hb| {
                hb.izquierda() <= self.rect.centro_x()
                    && self.rect.centro_x() < hb.derecha()
                    && hb.arriba() >= self.rect.abajo() - 4
            })
            .map(|hb| hb.arriba())
            .min()
    }

    /// `true` si, cayendo, el suelo llegará antes de que caduque el buffer:
    /// así una pulsación adelantada se reserva para el salto de suelo.
    fn aterrizaje_inminente(&self, plataformas: &[Plataforma]) -> bool {
        if self.vel_y <= 0.0 || self.buffer_salto_restante <= 0 {
            return false;
        }
        match self.superficie_bajo_los_pies(plataformas) {
            Some(suelo_y) => {
                (suelo_y - self.rect.abajo()) as f32
                    <= self.vel_y * self.buffer_salto_restante as f32
            }
            None => false,
        }
    }

    /// Corrige un golpe de cabeza por el borde de un bloque empujando de lado.
    fn esquivar_esquina(&mut self, hitbox: &Rectangulo, plataformas: &[Plataforma]) -> bool {
        let solape_izq = self.rect.derecha() - hitbox.izquierda();
        let solape_der = hitbox.derecha() - self.rect.izquierda();
        let desplazamiento =
            if 0 < solape_izq && solape_izq <= Self::AJUSTE_ESQUINA && solape_izq <= solape_der {
                -solape_izq
            } else if 0 < solape_der && solape_der <= Self::AJUSTE_ESQUINA {
                solape_der
            } else {
                return false;
            };
        let candidato = self.rect.desplazado(desplazamiento, 0);
        if plataformas
            .iter()
            .any(|p| candidato.colisiona(&p.rect_colision()))
        {
            return false;
        }
        self.rect.x = candidato.x;
        true
    }

    fn cambiar_altura(&mut self, altura: i32) {
        let pie_y = self.rect.abajo();
        self.rect.alto = altura;
        self.rect.fijar_abajo(pie_y);
    }

    fn puede_estar_de_pie(&self, plataformas: &[Plataforma]) -> bool {
        let mut de_pie = self.rect;
        de_pie.alto = self.altura_normal;
        de_pie.fijar_abajo(self.rect.abajo());
        !plataformas
            .iter()
            .any(|p| de_pie.colisiona(&p.rect_colision()))
    }

    /// Altura máxima del salto completo con doble salto (simulación exacta
    /// de la integración por pasos; usada por el generador de niveles).
    pub fn altura_maxima_salto(gravedad: f32) -> i32 {
        let gravedad = gravedad as f64;
        let factor_caida = Self::FACTOR_CAIDA as f64;
        let vel_max = Self::VEL_CAIDA_MAX as f64;
        let mut altura_maxima: f64 = 0.0;
        let mut posicion: f64 = 0.0;
        let mut velocidad = Self::FUERZA_SALTO as f64;
        for _ in 0..120 {
            let mut posicion_doble = posicion;
            let mut velocidad_doble = Self::FUERZA_SALTO as f64 * Self::FACTOR_DOBLE_SALTO as f64;
            let mut altura_doble = posicion_doble;
            for _ in 0..120 {
                let g = if velocidad_doble > 0.0 {
                    gravedad * factor_caida
                } else {
                    gravedad
                };
                velocidad_doble = (velocidad_doble + g).min(vel_max);
                posicion_doble += velocidad_doble;
                altura_doble = altura_doble.min(posicion_doble);
                if posicion_doble >= 0.0 && velocidad_doble > 0.0 {
                    break;
                }
            }
            altura_maxima = altura_maxima.max(-altura_doble);
            let g = if velocidad > 0.0 {
                gravedad * factor_caida
            } else {
                gravedad
            };
            velocidad = (velocidad + g).min(vel_max);
            posicion += velocidad;
            if posicion >= 0.0 && velocidad > 0.0 {
                break;
            }
        }
        altura_maxima.floor() as i32
    }

    // ------------------------------------------------------------------
    // Acciones
    // ------------------------------------------------------------------

    fn saltar(&mut self, rng: &mut impl Rng) {
        let mut fuerza_salto = self.fuerza_salto;
        if self.pesado {
            fuerza_salto *= Self::FACTOR_PESO_SALTO;
        }
        let (cx, abajo, ancho) = (
            self.rect.centro_x() as f32,
            self.rect.abajo() as f32,
            self.rect.ancho as f32,
        );
        if self.en_suelo || self.coyote_restante > 0 {
            self.escala_y = 0.82;
            self.vel_escala = 0.0;
            self.vel_y = fuerza_salto;
            self.saltos_restantes = self.saltos_maximos - 1;
            self.coyote_restante = 0;
            self.emitir_particulas(rng, 4, cx, abajo, 8.0, 0.0);
            self.sonar(Sonido::Salto);
        } else if self.saltos_restantes > 0 {
            self.saltos_restantes -= 1;
            self.vel_y = fuerza_salto * Self::FACTOR_DOBLE_SALTO;
            self.escala_y = 1.15;
            self.vel_escala = 0.0;
            self.girando = true;
            self.doble_salto_activo = true;
            self.doble_salto_ejecutado = true;
            self.angulo_giro = 0.0;
            self.emitir_particulas(rng, 10, cx, abajo, ancho * 0.6, 0.0);
            self.sonar(Sonido::DobleSalto);
        } else {
            return;
        }
        self.despegue_ms = Some(self.reloj_ms);
        self.aterrizaje_ms = None;
        self.salto_ejecutado_este_frame = true;
        self.salto_sostenido = true;
        self.resto_y = 0.0;
    }

    /// Al pulsar salto: se guarda la intención unos cuadros (buffer).
    pub fn solicitar_salto(&mut self) {
        self.buffer_salto_restante = Self::BUFFER_SALTO_FRAMES;
        self.tecla_salto_soltada = false;
    }

    /// `true` si el dash puede usarse ahora mismo.
    pub fn dash_listo(&self) -> bool {
        self.dash_restante == 0 && self.dash_enfriamiento <= 0 && self.dashes_disponibles > 0
    }

    /// Recarga del dash para el HUD (0..=1). Solo llega a 1 cuando está listo:
    /// en el aire, ya enfriado, le falta el último tramo hasta tocar suelo.
    pub fn carga_dash(&self) -> f32 {
        if self.dash_restante > 0 {
            return 0.0;
        }
        if self.dash_listo() {
            return 1.0;
        }
        let avance = 1.0 - self.dash_enfriamiento as f32 / Self::DASH_ENFRIAMIENTO as f32;
        avance.clamp(0.0, 0.85)
    }

    /// Impulso horizontal rápido; se recarga al tocar suelo.
    pub fn solicitar_dash(&mut self, rng: &mut impl Rng) {
        if !self.dash_habilitado
            || self.muriendo
            || self.dash_restante > 0
            || self.dash_enfriamiento > 0
            || self.dashes_disponibles <= 0
        {
            return;
        }
        self.dashes_disponibles -= 1;
        let factor = if self.potenciador_infinito {
            Self::FACTOR_DASH_POTENCIADO
        } else {
            1.0
        };
        self.dash_restante = (Self::DASH_FRAMES as f32 * factor).round() as i32;
        self.dash_ejecutado_este_frame = true;
        self.dash_direccion = self.direccion;
        self.vel_y = 0.0;
        self.resto_y = 0.0;
        self.girando = false;
        self.angulo_giro = 0.0;
        let x = (self.rect.centro_x() - self.direccion * 12) as f32;
        let y = (self.rect.abajo() - 4) as f32;
        self.emitir_particulas(rng, 6, x, y, 6.0, -self.direccion as f32 * 2.0);
        self.sonar(Sonido::Dash);
    }

    /// Acelera al jugador y fortalece su dash temporalmente (modo infinito).
    pub fn activar_potenciador_infinito(&mut self, rng: &mut impl Rng) {
        self.potenciador_infinito = true;
        self.potenciador_infinito_frames = Self::DURACION_POTENCIADOR_INFINITO;
        self.dashes_disponibles = self.dashes_maximos;
        self.dash_enfriamiento = 0;
        let (cx, cy) = (self.rect.centro_x() as f32, self.rect.centro_y() as f32);
        self.emitir_particulas(rng, 18, cx, cy, 18.0, 0.0);
    }

    /// Animación de muerte por trampa: la plataforma lo engulle.
    pub fn iniciar_engullido(&mut self, plataforma: usize) {
        if self.muriendo {
            return;
        }
        self.muriendo = true;
        self.plataforma_devora = Some(plataforma);
        self.tiempo_muerte = 0.0;
        self.vel_x = 0.0;
        self.vel_y = 0.0;
        self.en_suelo = false;
        self.plataforma_actual = None;
        self.girando = false;
        self.angulo_giro = 0.0;
        self.dash_restante = 0;
    }

    pub fn actualizar_engullido(&mut self, plataformas: &[Plataforma]) {
        if !self.muriendo {
            return;
        }
        self.tiempo_muerte += 1.0 / 60.0;
        self.rect.y += 2;
        self.escala_y_objetivo = (1.0 - self.tiempo_muerte * 1.45).max(0.08);
        self.escala_y = interpolar(self.escala_y, self.escala_y_objetivo, 0.2);
        if let Some(indice) = self.plataforma_devora {
            let objetivo_x = plataformas[indice].rect.centro_x() as f32;
            self.rect.x = interpolar(self.rect.x as f32, objetivo_x, 0.12) as i32;
        }
    }

    // ------------------------------------------------------------------
    // Partículas
    // ------------------------------------------------------------------

    pub fn emitir_particulas(
        &mut self,
        rng: &mut impl Rng,
        cantidad: usize,
        x: f32,
        y: f32,
        dispersion: f32,
        sesgo_x: f32,
    ) {
        let cantidad = ((cantidad as f32 * self.factor_particulas).round() as usize)
            .max(1)
            .min(Self::MAX_PARTICULAS.saturating_sub(self.particulas.len()));
        for _ in 0..cantidad {
            let angulo = rng.gen_range(PI * 0.15..PI * 0.85);
            let rapidez = rng.gen_range(1.2..3.0);
            let dispersion = dispersion.max(0.01);
            self.particulas.push(Particula {
                x: x + rng.gen_range(-dispersion..=dispersion),
                y,
                vx: angulo.cos() * rapidez + sesgo_x,
                vy: -angulo.sin() * rapidez,
                vida: Self::VIDA_PARTICULA,
                tam: rng.gen_range(2.5..4.5),
            });
        }

    }

    pub fn establecer_factor_particulas(&mut self, factor: f32) {
        self.factor_particulas = factor.clamp(0.25, 2.0);
    }

    fn actualizar_particulas(&mut self) {
        self.particulas.retain_mut(|p| {
            p.x += p.vx;
            p.y += p.vy;
            p.vy += 0.15;
            p.vida -= 1;
            p.vida > 0
        });
    }

    // ------------------------------------------------------------------
    // Dibujo
    // ------------------------------------------------------------------

    fn paleta(&self, gris: f32) -> (Color, Color, Color, Color) {
        let mut base = desaturar(self.color, gris);
        if self.negativo {
            base = invertir(base);
        }
        (base, tono(base, 0.62), tono(base, 1.45), tono(base, 0.16))
    }

    /// Rastro del dash y polvo: van en el lote de mallas del mundo.
    pub fn dibujar_efectos(&self, malla: &mut MeshBuilder, gris: f32) -> GameResult {
        for p in &self.particulas {
            let factor = p.vida as f32 / Self::VIDA_PARTICULA as f32;
            let tam = (p.tam * factor).max(1.0);
            let color = if self.euforico {
                // Chispas de neón exclusivas del modo infinito.
                neon(self.reloj_ms / 900.0 + factor * 0.4)
            } else {
                desaturar(self.color, gris)
            };
            let px = ((p.x - tam / 2.0) / TAMANO_PIXEL).round() * TAMANO_PIXEL;
            let py = ((p.y - tam / 2.0) / TAMANO_PIXEL).round() * TAMANO_PIXEL;
            malla.rectangle(
                DrawMode::fill(),
                graphics::Rect::new(px, py, dimension_pixel(tam), dimension_pixel(tam)),
                con_alfa(color, self.opacidad),
            )?;
        }
        Ok(())
    }

    /// Dibuja el cuerpo. El cuerpo se construye en coordenadas locales
    /// (origen en el centro del cuerpo de pie, mirando a la derecha) y el
    /// squash & stretch, el giro del doble salto, la inclinación y el sentido
    /// se aplican de una vez con la transformación de `DrawParam`.
    pub fn dibujar(
        &self,
        ctx: &mut Context,
        lienzo: &mut Canvas,
        desplazamiento: Vec2,
        gris: f32,
    ) -> GameResult {
        let mut malla = MeshBuilder::new();
        self.construir_cuerpo(&mut malla, gris)?;
        let datos = malla.build();
        let blancos: Vec<graphics::Vertex> = datos
            .vertices
            .iter()
            .map(|v| graphics::Vertex {
                color: [1.0; 4],
                ..*v
            })
            .collect();
        let silueta = Mesh::from_data(
            ctx,
            graphics::MeshData {
                vertices: &blancos,
                indices: datos.indices,
            },
        );
        let cuerpo = Mesh::from_data(ctx, datos);

        // Igual que en Python: volumen constante y sin escalar otra vez al agacharse.
        let sy = self.escala_y.clamp(0.08, 1.3);
        let mut sx = (1.0 / sy.sqrt()).clamp(0.85, 1.25);
        if self.giro_frames > 0 {
            sx *= 1.0 - 0.28 * self.giro_frames as f32 / Self::FRAMES_GIRO as f32;
        }
        if self.muriendo {
            sx = 1.0;
        }
        // La geometría ya tiene en cuenta la dirección: no se vuelve a espejar.
        let t = self.angulo_giro / 360.0;
        let rotacion = TAU * t * t * (3.0 - 2.0 * t) * self.direccion as f32;
        let posicion = |centro_x: i32, pie_y: i32| {
            Vec2::new(
                centro_x as f32 + desplazamiento.x,
                pie_y as f32 - Self::MEDIO_ALTO * sy + desplazamiento.y,
            )
        };
        let parametros = |destino: Vec2, color: Color| {
            DrawParam::new()
                .dest(destino)
                .rotation(rotacion)
                .scale(Vec2::new(sx, sy))
                .color(color)
        };

        if self.euforico {
            // Todo el neón se suma a la luz del fondo.
            let mezcla_previa = lienzo.blend_mode();
            lienzo.set_blend_mode(graphics::BlendMode::ADD);
            let tiempo = self.reloj_ms / 1400.0;
            let tinte = |fase: f32, alfa: f32| {
                let mut c = neon(fase);
                if self.negativo {
                    c = Color::new(1.0, 0.1, 0.25, 1.0);
                }
                c.a = alfa * self.opacidad;
                c
            };

            // Estela: siluetas en la grilla retro, cada una de un tono distinto.
            for rastro in &self.rastro {
                let edad = rastro.vida as f32 / Self::VIDA_ESTELA as f32;
                let destino = posicion(rastro.rect.centro_x(), rastro.rect.abajo());
                let destino = (destino / TAMANO_PIXEL).round() * TAMANO_PIXEL;
                lienzo.draw(
                    &silueta,
                    parametros(destino, tinte(tiempo + edad * 0.6, 0.45 * edad)),
                );
            }

            // Aura: dos anillos de copias desplazadas, el exterior más tenue.
            let centro = posicion(self.rect.centro_x(), self.rect.abajo());
            let pulso = 1.0 + 0.2 * (self.reloj_ms * 0.006).sin();
            for (radio, alfa) in [(3.0_f32, 0.16_f32), (7.0, 0.06)] {
                for i in 0..8 {
                    let angulo = i as f32 * TAU / 8.0;
                    let destino = centro + Vec2::new(angulo.cos(), angulo.sin()) * radio;
                    lienzo.draw(&silueta, parametros(destino, tinte(tiempo, alfa * pulso)));
                }
            }
            lienzo.set_blend_mode(mezcla_previa);
        }

        // Estela suave del dash fuera del modo eufórico.
        if !self.euforico {
            for rastro in &self.rastro {
                let edad = rastro.vida as f32 / Self::RASTRO_FRAMES as f32;
                let destino = posicion(rastro.rect.centro_x(), rastro.rect.abajo());
                let color = con_alfa(self.paleta(gris).0, 0.3 * edad * self.opacidad);
                lienzo.draw(&silueta, parametros(destino, color));
            }
        }

        lienzo.draw(
            &cuerpo,
            DrawParam::new()
                .dest(posicion(self.rect.centro_x(), self.rect.abajo()))
                .rotation(rotacion)
                .scale(Vec2::new(sx, sy))
                .color(Color::new(1.0, 1.0, 1.0, self.opacidad)),
        );
        Ok(())
    }


    fn construir_cuerpo(&self, malla: &mut MeshBuilder, gris: f32) -> GameResult {
        let (color, _, _, contorno) = self.paleta(gris);
        let energia = if self.euforico {
            1.10 + 0.05 * ((self.reloj_ms / 90.0) as i32 % 3) as f32
        } else {
            1.0
        };
        let base = tono(color, energia);
        let claro = tono(color, 1.45 * energia);
        let brillo = tono(color, 1.75 * energia);
        let oscuro = tono(color, 0.62);
        let muy_oscuro = tono(color, 0.35);

        let balanceo = self.balanceo as i32 as f32;
        let bob = self.bob as i32 as f32;
        let bob_cabeza = self.bob_cabeza as i32 as f32;
        let inclinacion = self.inclinacion.round();
        let aire = self.pose_aire;
        let agachado = self.agachado_animacion;
        let alto_torso = pixel_redondeado(26.0 + (18.0 - 26.0) * agachado);
        let alto_pierna = pixel_redondeado(24.0 + (12.0 - 24.0) * agachado);
        let base_y = Self::MEDIO_ALTO - bob;
        let fase_paso = self.tiempo_animacion.sin();
        let paso: f32 = if !self.en_suelo { 0.0 } else { fase_paso };
        let mut elevar_izq = paso.max(0.0) * self.amplitud_paso * 8.0;
        let mut elevar_der = (-paso).max(0.0) * self.amplitud_paso * 8.0;
        let mut desfase_pierna = (balanceo as i32 / 2) as f32;
        let impulso = (-self.vel_y / 10.0).clamp(-1.0, 1.0);
        if aire > 0.05 {
            elevar_izq = aire * (4.5 + 2.5 * impulso);
            elevar_der = elevar_izq;
            desfase_pierna = (aire * (3.5 - 1.5 * impulso)) as i32 as f32;
        } else {
            if self.escala_y < 0.93 && !self.muriendo {
                desfase_pierna += 4.0;
            }
            if self.derrapando {
                desfase_pierna += 4.0;
            }
        }
        let retroceso = if self.dash_restante > 0 {
            -(self.dash_direccion as f32) * 4.0
        } else {
            0.0
        };
        let pierna_y = base_y - alto_pierna;
        let punta = if self.direccion > 0 { -1.0 } else { -3.0 };
        for (lado, elevar) in [(-1.0_f32, elevar_izq), (1.0, elevar_der)] {
            let alto = pixel_redondeado((alto_pierna - elevar).max(4.0));
            let mut x = if lado < 0.0 {
                -12.0 - desfase_pierna
            } else {
                3.0 + desfase_pierna
            };
            x += retroceso;
            if elevar > 3.0 && aire <= 0.05 {
                x += self.direccion as f32 * 4.0;
            }
            bloque(malla, x, pierna_y, 9.0, alto, oscuro, contorno)?;
            bloque(
                malla,
                x + punta,
                pierna_y + alto - 4.0,
                13.0,
                4.0,
                muy_oscuro,
                contorno,
            )?;
        }

        let torso_x = inclinacion;
        let torso_y = base_y - alto_pierna - alto_torso;
        bloque(
            malla,
            torso_x - 14.0,
            torso_y,
            28.0,
            alto_torso,
            base,
            contorno,
        )?;
        let sombra_x = if self.direccion > 0 {
            torso_x + 10.0
        } else {
            torso_x - 14.0
        };
        bloque_simple(malla, sombra_x, torso_y, 4.0, alto_torso, oscuro)?;
        bloque_simple(
            malla,
            torso_x - 14.0,
            torso_y + alto_torso - 4.0,
            28.0,
            4.0,
            muy_oscuro,
        )?;
        bloque_simple(
            malla,
            torso_x - 2.0 + self.direccion as f32 * 2.0,
            torso_y + alto_torso - 4.0,
            4.0,
            4.0,
            claro,
        )?;

        let brazo_alto = pixel_redondeado(20.0 + (14.0 - 20.0) * agachado);
        let mut levantar = (aire * (8.0 - 2.0 * impulso)) as i32 as f32;
        if aire <= 0.05 {
            if self.derrapando {
                levantar += 4.0;
            } else if self.amplitud_paso < 0.05
                && !self.euforico
                && (self.tiempo_idle * 1.3).sin() > 0.55
            {
                levantar -= 4.0;
            }
        }
        let mut balanceo_brazos = balanceo;
        if self.euforico {
            balanceo_brazos +=
                (self.reloj_ms * 0.022).sin() * 6.0 * (1.0 - 0.6 * self.amplitud_paso);
            levantar += 4.0;
        }
        balanceo_brazos = (balanceo_brazos / 4.0).round() * 4.0;
        let brazo_y_izq =
            torso_y + 2.0 + balanceo_brazos + (agachado * 6.0) as i32 as f32 - levantar;
        let brazo_y_der =
            torso_y + 2.0 - balanceo_brazos + (agachado * 6.0) as i32 as f32 - levantar;
        let mut brazo_x = (agachado * 5.0) as i32 as f32 * self.direccion as f32;
        if self.dash_restante > 0 {
            brazo_x -= self.dash_direccion as f32 * 6.0;
        }
        bloque(
            malla,
            torso_x - 23.0 + brazo_x,
            brazo_y_izq,
            9.0,
            brazo_alto,
            claro,
            contorno,
        )?;
        bloque(
            malla,
            torso_x + 14.0 + brazo_x,
            brazo_y_der,
            9.0,
            brazo_alto,
            claro,
            contorno,
        )?;
        bloque_simple(
            malla,
            torso_x - 23.0 + brazo_x,
            brazo_y_izq + brazo_alto - 4.0,
            9.0,
            4.0,
            oscuro,
        )?;
        bloque_simple(
            malla,
            torso_x + 14.0 + brazo_x,
            brazo_y_der + brazo_alto - 4.0,
            9.0,
            4.0,
            oscuro,
        )?;

        let lado_cabeza = pixel_redondeado(26.0 + (22.0 - 26.0) * agachado);
        let cabeza_x = torso_x
            + if self.muriendo {
                0.0
            } else {
                (self.cabeza_retraso / 4.0).round() * 4.0
            };
        let cabeza_y = torso_y - lado_cabeza - (bob_cabeza - bob);
        bloque(
            malla,
            cabeza_x - lado_cabeza / 2.0,
            cabeza_y,
            lado_cabeza,
            lado_cabeza,
            claro,
            contorno,
        )?;
        let brillo_x = cabeza_x - lado_cabeza / 2.0
            + if self.direccion > 0 {
                4.0
            } else {
                lado_cabeza - 12.0
            };
        bloque_simple(malla, brillo_x, cabeza_y + 4.0, 8.0, 4.0, brillo)?;

        self.construir_pelo(malla, cabeza_x, cabeza_y, contorno)?;
        self.construir_cara(malla, cabeza_x, cabeza_y, lado_cabeza, contorno)?;
        if self.euforico {
            self.construir_chispas(malla, cabeza_x, cabeza_y, lado_cabeza, contorno)?;
        }
        Ok(())
    }

    fn construir_cara(
        &self,
        malla: &mut MeshBuilder,
        centro_x: f32,
        cabeza_y: f32,
        lado_cabeza: f32,
        contorno: Color,
    ) -> GameResult {
        let blanco = Color::from_rgb(245, 245, 245);
        let mut mirada = (if self.mirada_invertida {
            -self.direccion
        } else {
            self.direccion
        }) as f32;
        let en_aire = !self.en_suelo;
        let mut tam_ojo: f32 = if en_aire { 12.0 } else { 8.0 };
        if self.euforico {
            tam_ojo = 12.0;
        } else if self.desesperado {
            tam_ojo = 4.0;
        } else if self.cansado {
            tam_ojo = 8.0;
        } else if self.paranoico {
            tam_ojo = 12.0;
        }
        let mut mirada_y = if en_aire {
            if self.vel_y < -2.0 {
                -1.0
            } else if self.vel_y > 2.0 {
                1.0
            } else {
                0.0
            }
        } else {
            1.0
        };
        if self.paranoico {
            mirada = [-1.0, 0.0, 1.0, 0.0][((self.reloj_ms / 90.0) as usize) % 4];
            mirada_y = 0.0;
        }
        let huecos = ((tam_ojo - 4.0) / 4.0).max(0.0);
        let mut pupila_dx = ((mirada + 1.0) * 0.5 * huecos).round() * 4.0;
        let mut pupila_dy = ((mirada_y + 1.0) * 0.5 * huecos).round() * 4.0;
        let parpadeo = self.parpadeando
            && !self.euforico
            && !en_aire
            && !self.paranoico
            && !self.desesperado
            && !self.cansado;
        let separacion_ojo = lado_cabeza * 0.34;
        let ojo_y = cabeza_y + lado_cabeza * 0.40;
        for lado in [-1.0_f32, 1.0] {
            let x = centro_x + lado * separacion_ojo;
            let ex = x - tam_ojo / 2.0;
            if parpadeo {
                bloque_simple(malla, ex, ojo_y + 4.0, tam_ojo, 4.0, contorno)?;
                continue;
            }
            bloque_simple(malla, ex, ojo_y, tam_ojo, tam_ojo, blanco)?;
            if self.euforico {
                let fase = (self.reloj_ms / 65.0) as i32;
                pupila_dx = (fase * 5 + (lado as i32) * 2).rem_euclid(3) as f32 * 4.0;
                pupila_dy = (fase * 7 + lado as i32).rem_euclid(3) as f32 * 4.0;
            }
            bloque_simple(malla, ex + pupila_dx, ojo_y + pupila_dy, 4.0, 4.0, contorno)?;
            if self.desesperado {
                bloque_simple(
                    malla,
                    x - tam_ojo,
                    ojo_y + tam_ojo + 4.0,
                    tam_ojo * 2.0,
                    4.0,
                    contorno,
                )?;
            } else if self.cansado {
                bloque_simple(malla, ex, ojo_y, tam_ojo, 4.0, contorno)?;
            } else if self.euforico {
                let subida =
                    if ((self.reloj_ms / 110.0) as i32 + (lado > 0.0) as i32).rem_euclid(2) == 0 {
                        0.0
                    } else {
                        4.0
                    };
                bloque_simple(malla, ex, ojo_y - 8.0 - subida, tam_ojo, 4.0, contorno)?;
                let extremo = if lado > 0.0 { ex + tam_ojo - 4.0 } else { ex };
                bloque_simple(malla, extremo, ojo_y - 12.0 - subida, 4.0, 4.0, contorno)?;
            }
        }

        let boca_y = cabeza_y + lado_cabeza * 0.81;
        let ancho_boca = if self.euforico {
            20.0
        } else if self.desesperado {
            16.0
        } else if self.cansado || self.paranoico {
            12.0
        } else if self.dash_restante > 0 {
            16.0
        } else {
            12.0
        };
        let boca_x = centro_x - ancho_boca / 2.0;
        if self.euforico {
            if ((self.reloj_ms / 110.0) as i32).rem_euclid(2) == 0 {
                bloque_simple(malla, boca_x, boca_y, ancho_boca, 8.0, contorno)?;
                bloque_simple(malla, boca_x + 4.0, boca_y, ancho_boca - 8.0, 4.0, blanco)?;
            } else {
                bloque_simple(malla, boca_x, boca_y, ancho_boca, 4.0, contorno)?;
            }
        } else if self.desesperado {
            bloque_simple(malla, boca_x, boca_y - 4.0, ancho_boca, 8.0, contorno)?;
        } else if self.cansado || self.paranoico || self.dash_restante > 0 || self.negativo {
            bloque_simple(malla, boca_x, boca_y, ancho_boca, 4.0, contorno)?;
        } else if en_aire {
            bloque_simple(malla, centro_x - 2.0, boca_y, 4.0, 4.0, contorno)?;
        } else {
            bloque_simple(malla, boca_x, boca_y, ancho_boca, 4.0, contorno)?;
            bloque_simple(malla, boca_x, boca_y - 4.0, 4.0, 4.0, contorno)?;
            bloque_simple(
                malla,
                boca_x + ancho_boca - 4.0,
                boca_y - 4.0,
                4.0,
                4.0,
                contorno,
            )?;
        }
        Ok(())
    }

    fn construir_pelo(
        &self,
        malla: &mut MeshBuilder,
        centro_x: f32,
        cabeza_y: f32,
        color: Color,
    ) -> GameResult {
        let viento = (-self.vel_x / self.velocidad.max(0.01)).clamp(-1.0, 1.0);
        let extra = if self.vel_y > 4.0 {
            4.0
        } else if self.vel_y < -4.0 {
            -4.0
        } else {
            0.0
        };
        let fase = (self.reloj_ms / 70.0) as i32;
        let mechones: &[(f32, f32)] = if self.euforico {
            &[
                (-10.0, 8.0),
                (-5.0, 8.0),
                (0.0, 8.0),
                (5.0, 8.0),
                (10.0, 8.0),
            ]
        } else {
            &[(-8.0, 4.0), (0.0, 8.0), (8.0, 4.0)]
        };
        for (indice, (offset, alto)) in mechones.iter().enumerate() {
            let alto = if self.euforico {
                4.0 * (2 + (fase + indice as i32 * 7).rem_euclid(3)) as f32
            } else {
                *alto
            };
            let niveles = ((alto + extra) / 4.0).floor().max(1.0) as i32;
            for nivel in 0..niveles {
                let desplaza = (viento * nivel as f32 * 3.0).round();
                bloque_simple(
                    malla,
                    centro_x + *offset - 2.0 + desplaza,
                    cabeza_y - (nivel as f32 + 1.0) * 4.0,
                    4.0,
                    4.0,
                    color,
                )?;
            }
        }
        Ok(())
    }

    fn construir_chispas(
        &self,
        malla: &mut MeshBuilder,
        centro_x: f32,
        cabeza_y: f32,
        lado_cabeza: f32,
        color: Color,
    ) -> GameResult {
        const ANGULOS: [f32; 6] = [-160.0, -130.0, -50.0, -20.0, 10.0, 170.0];
        let cuadro = (self.reloj_ms / 70.0) as i32;
        let cy = cabeza_y + lado_cabeza / 2.0;
        for (i, grados) in ANGULOS.iter().enumerate() {
            if (cuadro + i as i32).rem_euclid(3) == 0 {
                continue;
            }
            let angulo = *grados * PI / 180.0;
            let radio = lado_cabeza / 2.0 + 8.0 + 4.0 * ((cuadro + i as i32).rem_euclid(2) as f32);
            let x = centro_x + angulo.cos() * radio;
            let y = cy + angulo.sin() * radio;
            if angulo.cos().abs() > angulo.sin().abs() {
                bloque_simple(malla, x - 4.0, y, 8.0, 4.0, color)?;
            } else {
                bloque_simple(malla, x, y - 4.0, 4.0, 8.0, color)?;
            }
        }
        Ok(())
    }
}

const TAMANO_PIXEL: f32 = 4.0;
const ORIGEN_PIXEL_X: f32 = 54.0;
const ORIGEN_PIXEL_Y: f32 = 99.0;

fn pixel_redondeado(valor: f32) -> f32 {
    (valor / TAMANO_PIXEL).round() * TAMANO_PIXEL
}

fn alinear_pixel(valor: f32, origen: f32) -> f32 {
    ((valor + origen) / TAMANO_PIXEL).round() * TAMANO_PIXEL - origen
}

fn dimension_pixel(valor: f32) -> f32 {
    (valor / TAMANO_PIXEL).round().max(1.0) * TAMANO_PIXEL
}

fn bloque_simple(
    malla: &mut MeshBuilder,
    x: f32,
    y: f32,
    ancho: f32,
    alto: f32,
    color: Color,
) -> GameResult {
    malla.rectangle(
        DrawMode::fill(),
        graphics::Rect::new(
            alinear_pixel(x, ORIGEN_PIXEL_X),
            alinear_pixel(y, ORIGEN_PIXEL_Y),
            dimension_pixel(ancho),
            dimension_pixel(alto),
        ),
        color,
    )?;
    Ok(())
}

/// Bloque pixel-art alineado a la misma grilla de 4 px que el diseño Python.
fn bloque(
    malla: &mut MeshBuilder,
    x: f32,
    y: f32,
    ancho: f32,
    alto: f32,
    color: Color,
    contorno: Color,
) -> GameResult {
    bloque_simple(malla, x - 2.0, y - 2.0, ancho + 4.0, alto + 4.0, contorno)?;
    bloque_simple(malla, x, y, ancho, alto, color)
}

/// Color de neón: recorre cian -> magenta -> violeta según `fase`.
fn neon(fase: f32) -> Color {
    let t = 0.5 + 0.5 * (fase * TAU).sin();
    Color::new(t, 0.95 - 0.8 * t, 1.0, 1.0)
}

// ---------------------------------------------------------------------------
// Pruebas
// ---------------------------------------------------------------------------

#[cfg(test)]
mod pruebas {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn suelo(rng: &mut StdRng) -> Vec<Plataforma> {
        vec![Plataforma::nueva(rng, 0, 300, 800, 20, 0.1, false, 0.0)]
    }

    #[test]
    fn altura_de_salto_es_positiva_y_baja_con_la_gravedad() {
        let normal = Jugador::altura_maxima_salto(0.7);
        let pesada = Jugador::altura_maxima_salto(1.0);
        assert!(normal > 100, "altura {normal}");
        assert!(pesada < normal);
    }

    #[test]
    fn aterriza_y_salta() {
        let mut rng = StdRng::seed_from_u64(7);
        let plataformas = suelo(&mut rng);
        let mut jugador = Jugador::nuevo(&mut rng, 100, 200, Color::WHITE, true);
        jugador.gravedad = 0.7;
        for _ in 0..60 {
            jugador.mover(&plataformas, EntradaJugador::default(), &mut rng);
        }
        assert!(jugador.en_suelo);
        assert_eq!(jugador.rect.abajo(), 300);

        jugador.solicitar_salto();
        let mantener = EntradaJugador {
            salto_mantenido: true,
            ..Default::default()
        };
        jugador.mover(&plataformas, mantener, &mut rng);
        assert!(!jugador.en_suelo);
        assert!(jugador.vel_y < 0.0);
    }

    #[test]
    fn dash_avanza_rapido() {
        let mut rng = StdRng::seed_from_u64(3);
        let plataformas = suelo(&mut rng);
        let mut jugador = Jugador::nuevo(&mut rng, 100, 230, Color::WHITE, true);
        for _ in 0..30 {
            jugador.mover(&plataformas, EntradaJugador::default(), &mut rng);
        }
        let x0 = jugador.rect.x;
        jugador.solicitar_dash(&mut rng);
        for _ in 0..Jugador::DASH_FRAMES {
            jugador.mover(&plataformas, EntradaJugador::default(), &mut rng);
        }
        assert!(jugador.rect.x - x0 >= 120, "avanzó {}", jugador.rect.x - x0);
    }
}
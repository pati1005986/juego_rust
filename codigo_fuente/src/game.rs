//! Máquina de estados del juego (Menú, Ajustes, Jugando, Pausa, GameOver, Victoria),
//! curva de dificultad, generación procedural de niveles, combo, HUD e
//! implementación de `EventHandler` de ggez.
//!
//! Bucle: ggez llama a `update` y `draw` una vez por fotograma de pantalla;
//! dentro de `update` la física avanza con **paso fijo** de 1/60 s
//! (`check_update_time`), desacoplada del render, igual que el acumulador de
//! la versión Pygame. Toda la aleatoriedad sale de un único `StdRng`, así que
//! con `--semilla` una partida es reproducible.

use crate::ajustes::{Ajustes, CalidadGrafica};
use crate::animacion_ui::{apertura_cartel, AnimacionUi};
use crate::assets::{EfectoAnimacion, Progreso, Recursos};
use crate::assets::gui_sounds::EfectoGui;
use crate::cache_fondo::{CacheFondo, Clave};
use crate::caleidoscopio::AnimacionCaleidoscopio;
use crate::enemy::{crear_perseguidor, generar_entidades, Entidad};
use crate::estilo_ui::{EstiloUi, Tramo};
use crate::eventos::EventosVisuales;
use crate::fondo::{self, ParticulaAbstracta};
use crate::physics::{color_desde_hue, con_alfa, Plataforma, Rectangulo};
use crate::player::{Agarre, EntradaJugador, Jugador, Sonido};
use crate::psicodelia::{Deformacion, Escena, Psicodelia};
use ggez::conf::FullscreenType;
use ggez::event::EventHandler;
use ggez::glam::Vec2;
use ggez::graphics::{
    self, Canvas, Color, DrawMode, DrawParam, Mesh, MeshBuilder, TextAlign, TextLayout,
};
use ggez::input::keyboard::{KeyCode, KeyInput};
use ggez::{Context, GameError, GameResult};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use std::cell::RefCell;
use crevice::std140::{AsStd140, Vec4 as Vec4Gpu};

// ---------------------------------------------------------------------------
// Constantes
// ---------------------------------------------------------------------------

/// Resolución lógica: se escala a la ventana real al presentar.
pub const ANCHO: i32 = 800;
pub const ALTO: i32 = 600;
const ANCHO_FONDO_PIXEL: u32 = 400;
const ALTO_FONDO_PIXEL: u32 = 300;
const ANCHO_TRANSICION_PIXEL: u32 = 400;
const ALTO_TRANSICION_PIXEL: u32 = 300;
/// Ritmo de la física (paso fijo).
pub const FPS: u32 = 60;
const DT: f32 = 1.0 / FPS as f32;
const MS_POR_PASO: f64 = 1000.0 / FPS as f64;

/// Centro del punto de aparición del jugador.
pub const POS_SPAWN: Vec2 = Vec2::new(120.0, 235.0);
const MARGEN_SALTO_SEGURO: i32 = 20;

/// Hitos de progresión por nivel.
pub const NIVEL_TRAMPAS: u32 = 10;
pub const NIVEL_SALTOS_LARGOS: u32 = 17;
pub const NIVEL_DESPERTAR: u32 = 31;
pub const NIVEL_FINAL: u32 = 40;

fn debe_mostrar_victoria(nivel_completado: u32, modo_infinito: bool) -> bool {
    !modo_infinito && nivel_completado == NIVEL_FINAL
}
/// Nivel "estético" fijo del modo infinito (saturación y opacidad).
const NIVEL_VISUAL_INFINITO: u32 = 1;

const Y_MINIMA: i32 = 70;
const Y_MAXIMA: i32 = ALTO - 50;
const DURACION_COMBO_MS: f64 = 2000.0;
/// Combo con el que la interfaz del modo infinito llega a su máximo brillo.
const COMBO_ENERGIA_MAXIMA: f32 = 8.0;
const VENTANA_DOBLE_TOQUE_ABAJO_MS: f64 = 350.0;
const DURACION_CARTEL_NIVEL: i32 = 110;
/// El que presenta un tramo nuevo de la historia dura algo más.
const DURACION_CARTEL_TRAMO: i32 = 160;
/// Tamaño de los textos del HUD: por debajo, la C y la O se confunden.
const TAMANO_HUD: f32 = 21.0;
const GRACIA_ENEMIGOS_S: f32 = 1.5;
/// Sacudida de cámara al morir, la más fuerte del juego.
const SHAKE_GAME_OVER: f32 = 9.0;

#[derive(Debug, Clone, Copy, AsStd140)]
struct ConfigCrt {
    retro_ancho: f32,
    retro_alto: f32,
    cuantizacion: f32,
    fuerza_scanlines: f32,
    aberracion: f32,
    vignette: f32,
    curva: f32,
    mascara: f32,
    efectos: ConfigEfectos,
}

/// Parámetros de `Deformacion` agrupados en `vec4`: el derive de crevice
/// tarda exponencialmente más en compilar con cada campo suelto.
#[derive(Debug, Clone, Copy, AsStd140)]
struct ConfigEfectos {
    /// ancho, alto, tiempo, ondulación
    ola: Vec4Gpu,
    /// límite, tono, aberración radial, aberración del choque
    color: Vec4Gpu,
    /// centro x, centro y, radio, fuerza
    choque: Vec4Gpu,
}

fn vec4_gpu(x: f32, y: f32, z: f32, w: f32) -> Vec4Gpu {
    Vec4Gpu { x, y, z, w }
}

impl ConfigCrt {
    fn nueva(calidad: CalidadGrafica, d: Deformacion) -> Self {
        let base = Self {
            retro_ancho: 320.0,
            retro_alto: 240.0,
            cuantizacion: 63.0,
            fuerza_scanlines: 0.045,
            aberracion: 0.0006,
            vignette: 0.18,
            curva: 0.03,
            mascara: 0.97,
            efectos: ConfigEfectos {
                ola: vec4_gpu(ANCHO as f32, ALTO as f32, d.tiempo, d.ondulacion),
                color: vec4_gpu(d.limite, d.tono, d.aberracion_radial, d.choque_aberracion),
                choque: vec4_gpu(
                    d.choque_centro.x,
                    d.choque_centro.y,
                    d.choque_radio,
                    d.choque_fuerza,
                ),
            },
        };
        match calidad {
            CalidadGrafica::Baja => Self {
                retro_ancho: 160.0,
                retro_alto: 120.0,
                cuantizacion: 15.0,
                fuerza_scanlines: 0.0,
                aberracion: 0.0,
                vignette: 0.0,
                curva: 0.0,
                mascara: 1.0,
                ..base
            },
            CalidadGrafica::Media => Self {
                retro_ancho: 320.0,
                retro_alto: 240.0,
                cuantizacion: 31.0,
                fuerza_scanlines: 0.09,
                aberracion: 0.0012,
                vignette: 0.28,
                curva: 0.06,
                mascara: 0.94,
                ..base
            },
            CalidadGrafica::Alta => base,
        }
    }
}

// ---------------------------------------------------------------------------
// Curva de dificultad
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
pub struct ParametrosDificultad {
    pub velocidad_jugador: f32,
    pub gravedad_jugador: f32,
    pub probabilidad_plataforma_movil: f32,
    pub velocidad_enemigo_patrulla: f32,
    pub velocidad_enemigo_persecucion: f32,
    pub rango_deteccion_enemigo: f32,
    /// Solo el modo infinito cambia el agarre del personaje.
    pub agarre: Option<Agarre>,
}

/// Curva de la historia: sube hasta el nivel 30 y luego se relaja.
pub fn parametros_dificultad(nivel: u32) -> ParametrosDificultad {
    let nivel = nivel.max(1) as i64;
    let (progreso, factor) = if nivel <= 30 {
        let progreso = (nivel - 1).min((1.0 + (nivel - 1) as f64 * 0.45) as i64);
        (progreso as f32, 1.0)
    } else {
        (0.0, (1.0 - (nivel - 30) as f32 * 0.06).max(0.5))
    };
    ParametrosDificultad {
        velocidad_jugador: ((8.0 + progreso * 0.12) * factor).min(9.0),
        gravedad_jugador: ((0.7 + progreso * 0.018) * factor).min(1.0),
        probabilidad_plataforma_movil: ((0.25 + progreso * 0.015) * factor).min(0.65),
        velocidad_enemigo_patrulla: ((2.0 + progreso * 0.04) * factor).min(3.4),
        velocidad_enemigo_persecucion: ((3.5 + progreso * 0.06) * factor).min(5.2),
        rango_deteccion_enemigo: ((240.0 + progreso * 4.0) * factor).min(340.0),
        agarre: None,
    }
}

/// Va de `base` hacia `limite` sin alcanzarlo (`k` = lentitud).
fn tiende(progreso: f32, base: f32, limite: f32, k: f32) -> f32 {
    limite - (limite - base) * (-progreso / k).exp()
}

/// Crecimiento logarítmico sin techo duro.
fn crece(progreso: f32, base: f32, escala: f32, k: f32) -> f32 {
    base + escala * (progreso / k).ln_1p()
}

/// Curva frenética del modo infinito: más energía, menos agarre.
pub fn parametros_dificultad_infinito(nivel: u32) -> ParametrosDificultad {
    let p = nivel.saturating_sub(1) as f32;
    ParametrosDificultad {
        velocidad_jugador: tiende(p, 8.0, 15.0, 35.0),
        gravedad_jugador: 0.7,
        probabilidad_plataforma_movil: tiende(p, 0.25, 0.85, 40.0),
        velocidad_enemigo_patrulla: crece(p, 2.0, 1.4, 20.0),
        velocidad_enemigo_persecucion: crece(p, 3.5, 2.4, 20.0),
        rango_deteccion_enemigo: tiende(p, 240.0, 480.0, 40.0),
        agarre: Some(Agarre {
            aceleracion_suelo: tiende(p, 1.15, 1.9, 40.0),
            friccion_suelo: tiende(p, 0.95, 0.22, 30.0),
            factor_giro: tiende(p, 1.8, 1.0, 40.0),
            aceleracion_aire: tiende(p, 0.65, 0.85, 40.0),
            friccion_aire: tiende(p, 0.25, 0.08, 40.0),
            deriva: crece(p, 0.0, 0.16, 25.0).min(0.5),
        }),
    }
}

fn parametros(nivel: u32, modo_infinito: bool) -> ParametrosDificultad {
    if modo_infinito {
        parametros_dificultad_infinito(nivel)
    } else {
        parametros_dificultad(nivel)
    }
}

/// Aumenta el ritmo del jugador sin hacer bruscos los primeros niveles.
fn ajustar_dificultad_jugador(jugador: &mut Jugador, nivel: u32, modo_infinito: bool) {
    let p = parametros(nivel, modo_infinito);
    jugador.velocidad = p.velocidad_jugador;
    jugador.gravedad = p.gravedad_jugador;
    jugador.aplicar_agarre(p.agarre.as_ref());
    jugador.actualizar_nivel(nivel);
}

/// Oscurecimiento acumulado por nivel (0-255).
fn opacidad_nivel(nivel: u32) -> u8 {
    (nivel * 3).min(40) as u8
}

/// Pérdida de color por nivel; desde el 30 conserva tonos apagados.
fn saturacion_nivel(nivel: u32) -> f32 {
    if nivel >= 30 {
        0.55
    } else {
        (nivel as f32 / 12.0).min(1.0)
    }
}

// ---------------------------------------------------------------------------
// Generación de niveles
// ---------------------------------------------------------------------------

/// Un nivel recién generado.
pub struct Nivel {
    pub plataformas: Vec<Plataforma>,
    pub hue_fondo: f32,
    pub hue_jugador: f32,
    pub entidades: Vec<Entidad>,
}

/// Enemigos y trampas existen hasta el nivel 30 (siempre en infinito).
fn hay_peligros(nivel: u32, modo_infinito: bool) -> bool {
    modo_infinito || nivel < NIVEL_DESPERTAR
}

fn limitar_y(y: i32) -> i32 {
    y.clamp(Y_MINIMA, Y_MAXIMA)
}

/// (cantidad de plataformas, rango de distancia X, rango de desnivel Y).
fn diseno_por_nivel(rng: &mut impl Rng, nivel: u32) -> (usize, (i32, i32), (i32, i32)) {
    if nivel >= NIVEL_SALTOS_LARGOS {
        (rng.gen_range(5..=7), (95, 165), (-150, 150))
    } else if nivel >= NIVEL_TRAMPAS {
        (rng.gen_range(8..=12), (35, 90), (-125, 110))
    } else {
        (rng.gen_range(7..=10), (25, 70), (-85, 75))
    }
}

/// Altura que el jugador puede alcanzar desde la plataforma guía.
fn siguiente_y(rng: &mut impl Rng, arriba_guia: i32, desnivel: (i32, i32), alcanzable: i32) -> i32 {
    for _ in 0..1000 {
        let y = limitar_y(arriba_guia + rng.gen_range(desnivel.0..=desnivel.1));
        if arriba_guia - y <= alcanzable {
            return y;
        }
    }
    limitar_y(arriba_guia)
}

fn crear_plataforma_opcional(
    rng: &mut impl Rng,
    x: i32,
    y: i32,
    nivel: u32,
    modo_infinito: bool,
    prob_movil: f32,
) -> Plataforma {
    let x_opcional = x + rng.gen_range(-35..=35);
    let y_opcional = limitar_y(y + rng.gen_range(-145..=145));
    let ancho = rng.gen_range(45..=95);
    let falso = nivel < NIVEL_SALTOS_LARGOS && rng.gen::<f32>() < 0.30;
    let hue = rng.gen::<f32>();
    let es_trampa = hay_peligros(nivel, modo_infinito) && (falso || rng.gen::<f32>() < 0.20);
    Plataforma::nueva(
        rng, x_opcional, y_opcional, ancho, 20, hue, es_trampa, prob_movil,
    )
}

fn crear_plataformas(
    rng: &mut impl Rng,
    nivel: u32,
    modo_infinito: bool,
    p: &ParametrosDificultad,
) -> Vec<Plataforma> {
    let prob_movil = p.probabilidad_plataforma_movil;
    let hue = rng.gen::<f32>();
    let mut plataformas = vec![Plataforma::nueva(
        rng, 50, 300, 150, 20, hue, false, prob_movil,
    )];
    let mut guia = plataformas[0].rect;

    let (cantidad, distancia_x, desnivel) = diseno_por_nivel(rng, nivel);
    let alcanzable =
        (Jugador::altura_maxima_salto(p.gravedad_jugador) - MARGEN_SALTO_SEGURO).max(0);

    for indice in 0..cantidad {
        let ancho = if nivel >= NIVEL_TRAMPAS {
            rng.gen_range(50..=115)
        } else {
            rng.gen_range(65..=135)
        };
        let x = guia.derecha() + rng.gen_range(distancia_x.0..=distancia_x.1);
        let y = siguiente_y(rng, guia.arriba(), desnivel, alcanzable);
        let es_trampa =
            nivel >= NIVEL_TRAMPAS && hay_peligros(nivel, modo_infinito) && rng.gen::<f32>() < 0.28;
        let hue = rng.gen::<f32>();
        let nueva = Plataforma::nueva(rng, x, y, ancho, 20, hue, es_trampa, prob_movil);
        guia = nueva.rect;
        plataformas.push(nueva);

        // Las rutas opcionales no reemplazan la ruta principal.
        if nivel >= NIVEL_TRAMPAS && indice % 2 == 1 && rng.gen::<f32>() < 0.65 {
            plataformas.push(crear_plataforma_opcional(
                rng,
                x,
                y,
                nivel,
                modo_infinito,
                prob_movil,
            ));
        }
    }
    plataformas
}

/// El clon debe caber sobre la plataforma sin chocar al aparecer.
fn posicion_segura_perseguidor(indice: usize, plataformas: &[Plataforma]) -> bool {
    let p = &plataformas[indice];
    let rect = Rectangulo::nuevo(
        p.rect.derecha() - 40,
        p.rect_colision().arriba() - 70,
        40,
        70,
    );
    !plataformas
        .iter()
        .enumerate()
        .any(|(i, otra)| i != indice && rect.colisiona(&otra.rect))
}

fn crear_plataforma_perseguidor(
    rng: &mut impl Rng,
    plataformas: &[Plataforma],
) -> Option<Plataforma> {
    let mut alturas = vec![300];
    for desplazamiento in (20..ALTO).step_by(20) {
        alturas.extend([300 - desplazamiento, 300 + desplazamiento]);
    }
    let mut x = ANCHO - 200;
    while x > ANCHO / 2 - 1 {
        for &y in &alturas {
            if !(70..=ALTO - 20).contains(&y) {
                continue;
            }
            let superficie = Rectangulo::nuevo(x, y, 180, 20);
            let aparicion = Rectangulo::nuevo(x + 140, y - 70, 40, 70);
            if plataformas
                .iter()
                .any(|p| superficie.colisiona(&p.rect) || aparicion.colisiona(&p.rect))
            {
                continue;
            }
            let hue = rng.gen::<f32>();
            return Some(Plataforma::nueva(rng, x, y, 180, 20, hue, false, 0.0));
        }
        x -= 20;
    }
    None
}

/// Cuántos niveles se sortean como mucho hasta dar con uno superable.
const INTENTOS_NIVEL: usize = 60;

/// Crea un nivel que se puede terminar sin pisar trampas.
pub fn generar_nivel(rng: &mut impl Rng, nivel: u32, modo_infinito: bool) -> Nivel {
    let mut generado = sortear_nivel(rng, nivel, modo_infinito);
    for _ in 1..INTENTOS_NIVEL {
        if tiene_ruta_segura(&generado.plataformas, nivel, modo_infinito) {
            return generado;
        }
        generado = sortear_nivel(rng, nivel, modo_infinito);
    }
    // Casi imposible llegar aquí; por si acaso, al menos sin trampas.
    for plataforma in &mut generado.plataformas {
        plataforma.es_trampa = false;
    }
    generado
}

fn tiene_ruta_segura(plataformas: &[Plataforma], nivel: u32, modo_infinito: bool) -> bool {
    // Azar propio: el ensayo no altera la partida con `--semilla`.
    let mut rng = StdRng::seed_from_u64(0);
    let mut jugador = crear_jugador(&mut rng, 0.0);
    ajustar_dificultad_jugador(&mut jugador, nivel, modo_infinito);
    crate::alcance::hay_ruta(&jugador, plataformas, &mut rng)
}

/// Sortea plataformas, colores base y enemigos, sin comprobar la ruta.
fn sortear_nivel(rng: &mut impl Rng, nivel: u32, modo_infinito: bool) -> Nivel {
    let p = parametros(nivel, modo_infinito);
    let mut plataformas = crear_plataformas(rng, nivel, modo_infinito, &p);
    let hue_fondo = rng.gen::<f32>();
    let hue_jugador = rng.gen::<f32>();
    let mut entidades = if hay_peligros(nivel, modo_infinito) {
        generar_entidades(
            rng,
            nivel,
            &plataformas,
            POS_SPAWN,
            p.velocidad_enemigo_patrulla,
            p.velocidad_enemigo_persecucion,
            p.rango_deteccion_enemigo,
            if modo_infinito { 6 } else { 4 },
        )
    } else {
        Vec::new()
    };

    if nivel >= NIVEL_DESPERTAR {
        let mut candidatas: Vec<usize> = (0..plataformas.len())
            .filter(|&i| {
                let pl = &plataformas[i];
                !pl.es_trampa
                    && pl.rect.ancho >= 140
                    && pl.rect.centro_x() >= ANCHO / 2
                    && pl.rect.arriba() >= 70
                    && pl.rect.derecha() <= ANCHO
                    && pl.patron_movimiento.is_none()
                    && posicion_segura_perseguidor(i, &plataformas)
            })
            .collect();
        if candidatas.is_empty() {
            if let Some(segura) = crear_plataforma_perseguidor(rng, &plataformas) {
                plataformas.push(segura);
                candidatas.push(plataformas.len() - 1);
            }
        }
        if let Some(&indice) = candidatas
            .iter()
            .max_by_key(|&&i| plataformas[i].rect.centro_x())
        {
            entidades.push(crear_perseguidor(rng, &plataformas, indice, POS_SPAWN));
        }
    }
    Nivel {
        plataformas,
        hue_fondo,
        hue_jugador,
        entidades,
    }
}

fn crear_jugador(rng: &mut impl Rng, hue_jugador: f32) -> Jugador {
    let mut jugador = Jugador::nuevo(
        rng,
        POS_SPAWN.x as i32,
        POS_SPAWN.y as i32,
        color_desde_hue(hue_jugador),
        true,
    );
    jugador
        .rect
        .fijar_centro(POS_SPAWN.x as i32, POS_SPAWN.y as i32);
    jugador
}

// ---------------------------------------------------------------------------
// Combo de trucos
// ---------------------------------------------------------------------------

/// Saltos aéreos, dashes y enemigos derrotados encadenados.
#[derive(Debug, Default, Clone)]
struct Combo {
    actual: u32,
    mejor_nivel: u32,
    expira_ms: f64,
}

impl Combo {
    fn reiniciar(&mut self) {
        *self = Self::default();
    }

    fn registrar(&mut self, ahora_ms: f64) {
        if ahora_ms > self.expira_ms {
            self.actual = 0;
        }
        self.actual += 1;
        self.mejor_nivel = self.mejor_nivel.max(self.actual);
        self.expira_ms = ahora_ms + DURACION_COMBO_MS;
    }

    fn actualizar(&mut self, ahora_ms: f64) {
        if self.actual > 0 && ahora_ms > self.expira_ms {
            self.actual = 0;
        }
    }
}

// ---------------------------------------------------------------------------
// Estado del juego
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoJuego {
    AdvertenciaFotosensibilidad,
    Menu,
    Ajustes,
    IntroInfinito,
    Cansancio,
    Jugando,
    Transicion,
    Pausa,
    GameOver,
    Victoria,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OpcionMenu {
    Continuar,
    NuevaHistoria,
    Infinito,
    Ajustes,
    Salir,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OpcionPausa {
    Continuar,
    Ajustes,
    Menu,
    Salir,
}

const OPCIONES_PAUSA: [OpcionPausa; 4] = [
    OpcionPausa::Continuar,
    OpcionPausa::Ajustes,
    OpcionPausa::Menu,
    OpcionPausa::Salir,
];

/// Lo que queda en pantalla del nivel que se abandona mientras se desliza.
struct EscenaAnterior {
    posicion_jugador: Vec2,
    color_jugador: Color,
    plataformas: Vec<Plataforma>,
    entidades: Vec<Entidad>,
    hue_fondo: f32,
    nivel_visual: u32,
}

struct TransicionNivel {
    tiempo: f32,
    duracion: f32,
    escena_anterior: EscenaAnterior,
    transicion: Option<crate::transicion::Transicion>,
}

pub struct Juego {
    estado: EstadoJuego,
    estado_antes_ajustes: EstadoJuego,
    ajustes: Ajustes,
    recursos: Recursos,
    progreso: Progreso,
    /// El guardado necesita el `Context`: se marca y se escribe en `update`.
    progreso_pendiente: bool,
    rng: StdRng,

    // --- Partida ---
    jugador: Jugador,
    plataformas: Vec<Plataforma>,
    entidades: Vec<Entidad>,
    nivel: u32,
    nivel_continuar: u32,
    modo_infinito: bool,
    puntaje: u64,
    combo: Combo,
    resumen_combo: u32,
    hue_fondo: f32,
    particulas_fondo: Vec<ParticulaAbstracta>,
    /// Con `RefCell` porque se rellena al dibujar, con `&self`.
    cache_fondo: RefCell<CacheFondo>,
    /// El del nivel que se abandona, durante la transición.
    cache_fondo_saliente: RefCell<CacheFondo>,

    // --- Tiempo y efectos ---
    reloj_ms: f64,
    intensidad_shake: f32,
    alerta_enemigos: f32,
    psicodelia: Psicodelia,
    gracia_enemigos: f32,
    cartel_nivel: i32,
    animacion_ui: AnimacionUi,
    /// Récord que había al empezar la partida infinita: el que hay que batir.
    record_a_batir: u64,
    transicion_nivel: Option<TransicionNivel>,
    eventos: EventosVisuales,
    animacion_caleidoscopio: Option<AnimacionCaleidoscopio>,
    animacion_intro: Option<crate::intro::IntroInfinito>,
    animacion_cansancio: Option<crate::cansancio::AnimacionCansancio>,
    entrada: EntradaJugador,
    sonidos_pendientes: Vec<Sonido>,
    sonidos_animacion_pendientes: Vec<EfectoAnimacion>,
    ultimo_toque_abajo_ms: Option<f64>,
    baile_activo: bool,

    // --- Menús ---
    seleccion_menu: usize,
    seleccion_pausa: usize,
    pantalla_completa: bool,

    // --- Presentación CRT ---
    imagen_escena: graphics::Image,
    imagen_fondo_pixel: graphics::Image,
    imagen_fondo_pixel_baja: graphics::Image,
    imagen_fondo_pixel_alta: graphics::Image,
    imagen_transicion_pixel: graphics::Image,
    imagen_transicion_pixel_baja: graphics::Image,
    imagen_transicion_pixel_alta: graphics::Image,
    shader_crt: graphics::Shader,
    parametros_crt: graphics::ShaderParams<ConfigCrt>,
}

impl Juego {
    pub fn nuevo(
        ctx: &mut Context,
        nivel_inicial: Option<u32>,
        semilla: Option<u64>,
    ) -> GameResult<Self> {
        let ajustes = Ajustes::cargar();
        ctx.gfx.set_mode(ajustes.modo_ventana(false))?;
        let imagen_escena = graphics::Image::new_canvas_image(
            ctx,
            graphics::ImageFormat::Rgba8UnormSrgb,
            ANCHO as u32,
            ALTO as u32,
            1,
        );
        let imagen_fondo_pixel = graphics::Image::new_canvas_image(
            ctx,
            graphics::ImageFormat::Rgba8UnormSrgb,
            ANCHO_FONDO_PIXEL,
            ALTO_FONDO_PIXEL,
            1,
        );
        let imagen_fondo_pixel_baja = graphics::Image::new_canvas_image(
            ctx,
            graphics::ImageFormat::Rgba8UnormSrgb,
            200,
            150,
            1,
        );
        let imagen_fondo_pixel_alta = graphics::Image::new_canvas_image(
            ctx,
            graphics::ImageFormat::Rgba8UnormSrgb,
            ANCHO as u32,
            ALTO as u32,
            1,
        );
        let imagen_transicion_pixel = graphics::Image::new_canvas_image(
            ctx,
            graphics::ImageFormat::Rgba8UnormSrgb,
            ANCHO_TRANSICION_PIXEL,
            ALTO_TRANSICION_PIXEL,
            1,
        );
        let imagen_transicion_pixel_baja = graphics::Image::new_canvas_image(
            ctx,
            graphics::ImageFormat::Rgba8UnormSrgb,
            200,
            150,
            1,
        );
        let imagen_transicion_pixel_alta = graphics::Image::new_canvas_image(
            ctx,
            graphics::ImageFormat::Rgba8UnormSrgb,
            ANCHO as u32,
            ALTO as u32,
            1,
        );
        let shader_crt = graphics::ShaderBuilder::new()
            .fragment_code(include_str!("../assets/shaders/crt.wgsl"))
            .build(&ctx.gfx)?;
        let config_crt = ConfigCrt::nueva(ajustes.calidad_grafica(), Deformacion::default());
        let parametros_crt =
            graphics::ShaderParamsBuilder::new(&config_crt).build(ctx);
        let mut rng = match semilla {
            Some(s) => StdRng::seed_from_u64(s),
            None => StdRng::from_entropy(),
        };
        let mut recursos = Recursos::cargar(ctx);
        recursos.volumen_efectos = ajustes.volumen_interfaz();
        recursos.volumen_musica = ajustes.volumen_musica();
        let progreso = Progreso::cargar(ctx);
        let nivel_continuar = nivel_inicial.unwrap_or(progreso.nivel_guardado).max(1);

        // Un nivel de fondo para que el menú no arranque vacío.
        let nivel = generar_nivel(&mut rng, 1, false);
        let jugador = crear_jugador(&mut rng, nivel.hue_jugador);
        let particulas_fondo = (0..36)
            .map(|_| ParticulaAbstracta {
                posicion: Vec2::new(
                    rng.gen_range(0.0..ANCHO as f32),
                    rng.gen_range(0.0..ALTO as f32),
                ),
                velocidad: Vec2::new(rng.gen_range(-12.0..12.0), rng.gen_range(-8.0..8.0)),
                radio: rng.gen_range(18.0..70.0),
                hue: rng.gen(),
                fase: rng.gen_range(0.0..std::f32::consts::TAU),
            })
            .collect();

        let mut juego = Self {
            estado: EstadoJuego::AdvertenciaFotosensibilidad,
            estado_antes_ajustes: EstadoJuego::Menu,
            ajustes,
            recursos,
            progreso,
            progreso_pendiente: false,
            rng,
            jugador,
            plataformas: nivel.plataformas,
            entidades: nivel.entidades,
            nivel: 1,
            nivel_continuar,
            modo_infinito: false,
            puntaje: 0,
            combo: Combo::default(),
            resumen_combo: 0,
            hue_fondo: nivel.hue_fondo,
            particulas_fondo,
            cache_fondo: RefCell::default(),
            cache_fondo_saliente: RefCell::default(),
            reloj_ms: 0.0,
            intensidad_shake: 0.0,
            alerta_enemigos: 0.0,
            psicodelia: Psicodelia::default(),
            gracia_enemigos: 0.0,
            cartel_nivel: 0,
            animacion_ui: AnimacionUi::default(),
            record_a_batir: 0,
            transicion_nivel: None,
            eventos: EventosVisuales::default(),
            animacion_caleidoscopio: None,
            animacion_intro: None,
            animacion_cansancio: None,
            entrada: EntradaJugador::default(),
            sonidos_pendientes: Vec::new(),
            sonidos_animacion_pendientes: Vec::new(),
            ultimo_toque_abajo_ms: None,
            baile_activo: false,
            seleccion_menu: 0,
            seleccion_pausa: 0,
            pantalla_completa: false,
            imagen_escena,
            imagen_fondo_pixel,
            imagen_fondo_pixel_baja,
            imagen_fondo_pixel_alta,
            imagen_transicion_pixel,
            imagen_transicion_pixel_baja,
            imagen_transicion_pixel_alta,
            shader_crt,
            parametros_crt,
        };
        juego.aplicar_calidad();
        Ok(juego)
    }

    // ------------------------------------------------------------------
    // Partidas y progreso
    // ------------------------------------------------------------------

    fn opciones_menu(&self) -> Vec<OpcionMenu> {
        let mut opciones = Vec::with_capacity(5);
        if self.nivel_continuar > 1 {
            opciones.push(OpcionMenu::Continuar);
        }
        opciones.push(OpcionMenu::NuevaHistoria);
        opciones.push(OpcionMenu::Infinito);
        opciones.push(OpcionMenu::Ajustes);
        opciones.push(OpcionMenu::Salir);
        opciones
    }

    fn iniciar_partida(&mut self, nivel: u32, modo_infinito: bool, iniciar_intro: bool) {
        self.nivel = nivel.max(1);
        self.modo_infinito = modo_infinito;
        self.transicion_nivel = None;
        self.puntaje = 0;
        self.record_a_batir = self.progreso.mejor_puntaje_infinito;
        self.animacion_ui.reiniciar_partida();
        self.combo.reiniciar();
        let generado = generar_nivel(&mut self.rng, self.nivel, modo_infinito);
        self.jugador = crear_jugador(&mut self.rng, generado.hue_jugador);
        self.cargar_nivel(generado);
        self.jugador.fijar_euforico(modo_infinito);
        ajustar_dificultad_jugador(&mut self.jugador, self.nivel, modo_infinito);
        self.intensidad_shake = 0.0;
        self.psicodelia.reiniciar();
        self.alerta_enemigos = 0.0;
        self.gracia_enemigos = GRACIA_ENEMIGOS_S;
        self.cartel_nivel = self.duracion_cartel();
        self.animacion_intro = if modo_infinito && iniciar_intro {
            Some(crate::intro::IntroInfinito::default())
        } else {
            None
        };
        self.animacion_cansancio = if self.nivel == 30 {
            Some(crate::cansancio::AnimacionCansancio::default())
        } else {
            None
        };
        self.estado = if self.animacion_intro.is_some() {
            EstadoJuego::IntroInfinito
        } else if self.animacion_cansancio.is_some() {
            EstadoJuego::Cansancio
        } else {
            EstadoJuego::Jugando
        };
        if self.animacion_intro.is_some() {
            self.sonidos_animacion_pendientes
                .push(EfectoAnimacion::Intro);
        } else if self.animacion_cansancio.is_some() {
            self.sonidos_animacion_pendientes
                .push(EfectoAnimacion::Cansancio);
        }
        self.animacion_caleidoscopio = None;
        self.eventos
            .entrar_nivel(self.nivel, self.reloj_ms, modo_infinito);
        self.aplicar_calidad();
        if self
            .eventos
            .flashback_especial_actual(self.reloj_ms)
            .is_some()
        {
            self.sonidos_pendientes.push(Sonido::Flashback);
        }
        self.guardar_nivel_historia(self.nivel);
    }

    fn cargar_nivel(&mut self, nivel: Nivel) {
        self.plataformas = nivel.plataformas;
        self.entidades = nivel.entidades;
        self.hue_fondo = nivel.hue_fondo;
        self.jugador.color = color_desde_hue(nivel.hue_jugador);
    }

    /// Solo la historia guarda el nivel; el infinito no altera el progreso.
    fn guardar_nivel_historia(&mut self, nivel: u32) {
        if self.modo_infinito {
            return;
        }
        self.nivel_continuar = nivel.max(1);
        if self.progreso.nivel_guardado != self.nivel_continuar {
            self.progreso.nivel_guardado = self.nivel_continuar;
            self.guardar_progreso();
        }
    }

    fn guardar_progreso(&mut self) {
        self.progreso_pendiente = true;
    }

    // ------------------------------------------------------------------
    // Física (un paso fijo)
    // ------------------------------------------------------------------

    fn paso_fisica(&mut self) {
        if self.estado == EstadoJuego::AdvertenciaFotosensibilidad {
            return;
        }
        self.reloj_ms += MS_POR_PASO;
        self.decaer_efectos();
        self.animacion_ui.actualizar(
            self.reloj_ms,
            self.estado,
            self.jugador.dash_listo(),
            self.avance_record(),
        );
        // Mientras un mensaje de la historia tapa la pantalla, el cartel espera.
        if self.cartel_nivel > 0
            && self.estado == EstadoJuego::Jugando
            && !self.eventos.texto_en_curso(self.reloj_ms)
        {
            self.cartel_nivel -= 1;
        }
        if self.estado == EstadoJuego::Jugando {
            self.gracia_enemigos = (self.gracia_enemigos - DT).max(0.0);
        }
        let habia_flashback = self.eventos.flashback_actual(self.reloj_ms).is_some();
        let habia_flashback_especial = self
            .eventos
            .flashback_especial_actual(self.reloj_ms)
            .is_some();
        self.eventos
            .actualizar(self.reloj_ms, self.estado == EstadoJuego::Jugando);
        if !habia_flashback && self.eventos.flashback_actual(self.reloj_ms).is_some() {
            self.sonidos_pendientes.push(Sonido::Flashback);
        }
        if !habia_flashback_especial
            && self
                .eventos
                .flashback_especial_actual(self.reloj_ms)
                .is_some()
        {
            self.sonidos_pendientes.push(Sonido::Flashback);
        }

        match self.estado {
            EstadoJuego::IntroInfinito => {
                if let Some(intro) = &mut self.animacion_intro {
                    intro.actualizar(DT);
                    if intro.terminada() {
                        self.animacion_intro = None;
                        self.estado = EstadoJuego::Jugando;
                    }
                } else {
                    self.estado = EstadoJuego::Jugando;
                }
            }
            EstadoJuego::Cansancio => {
                if let Some(cansancio) = &mut self.animacion_cansancio {
                    cansancio.actualizar(DT);
                    if cansancio.terminada() {
                        self.animacion_cansancio = None;
                        self.estado = EstadoJuego::Jugando;
                    }
                } else {
                    self.estado = EstadoJuego::Jugando;
                }
            }
            EstadoJuego::Jugando => {
                if !self.eventos.texto_en_curso(self.reloj_ms) {
                    self.actualizar_jugando();
                    if self.estado == EstadoJuego::Jugando {
                        for plataforma in &mut self.plataformas {
                            plataforma.actualizar(DT);
                        }
                    }
                }
            }
            EstadoJuego::Transicion => {
                let finalizada = if let Some(transicion) = &mut self.transicion_nivel {
                    let salida = transicion
                        .transicion
                        .as_mut()
                        .map(|t| t.actualizar(DT, self.jugador.rect.alto as f32))
                        .map(|s| s.finalizada)
                        .unwrap_or(true);
                    transicion.tiempo += DT;
                    if let Some(t) = &mut transicion.transicion {
                        for fuerza in t.recoger_impactos() {
                            self.intensidad_shake = self.intensidad_shake.max(fuerza);
                        }
                    }
                    salida
                } else {
                    true
                };
                if finalizada {
                    self.transicion_nivel = None;
                    self.estado = EstadoJuego::Jugando;
                }
            }
            EstadoJuego::GameOver => self.actualizar_game_over(),
            _ => {}
        }
        if matches!(
            self.estado,
            EstadoJuego::IntroInfinito
                | EstadoJuego::Jugando
                | EstadoJuego::Transicion
                | EstadoJuego::GameOver
                | EstadoJuego::Menu
        ) {
            for p in &mut self.particulas_fondo {
                p.posicion += p.velocidad * DT;
                let margen = p.radio;
                if p.posicion.x < -margen {
                    p.posicion.x = ANCHO as f32 + margen;
                } else if p.posicion.x > ANCHO as f32 + margen {
                    p.posicion.x = -margen;
                }
                if p.posicion.y < -margen {
                    p.posicion.y = ALTO as f32 + margen;
                } else if p.posicion.y > ALTO as f32 + margen {
                    p.posicion.y = -margen;
                }
            }
        }
        self.combo.actualizar(self.reloj_ms);
        self.recoger_sonidos();
        // Todo lo que sacude la cámara separa también los colores.
        self.psicodelia
            .golpear(self.intensidad_shake / SHAKE_GAME_OVER);
        self.psicodelia.actualizar(DT, self.escena_psicodelica());
    }

    fn duracion_cartel(&self) -> i32 {
        if Tramo::titulo_al_entrar(self.nivel, self.modo_infinito).is_some() {
            DURACION_CARTEL_TRAMO
        } else {
            DURACION_CARTEL_NIVEL
        }
    }

    /// Camino recorrido hasta el récord a batir, de 0 a 1.
    fn avance_record(&self) -> f32 {
        if self.record_a_batir == 0 {
            return 0.0;
        }
        (self.puntaje as f64 / self.record_a_batir as f64).min(1.0) as f32
    }

    fn escena_psicodelica(&self) -> Escena {
        match self.estado {
            // Los textos de la historia se leen dentro de la escena.
            EstadoJuego::Jugando | EstadoJuego::Pausa
                if !self.eventos.texto_en_curso(self.reloj_ms) =>
            {
                Escena::Jugando {
                    nivel: self.nivel,
                    infinito: self.modo_infinito,
                }
            }
            EstadoJuego::Transicion => Escena::Transicion,
            EstadoJuego::GameOver => Escena::GameOver,
            EstadoJuego::Menu | EstadoJuego::Ajustes => Escena::Menu,
            _ => Escena::Quieta,
        }
    }

    fn decaer_efectos(&mut self) {
        self.intensidad_shake *= 0.82;
        if self.intensidad_shake < 0.05 {
            self.intensidad_shake = 0.0;
        }
        self.alerta_enemigos *= 0.9;
        if self.alerta_enemigos < 0.02 {
            self.alerta_enemigos = 0.0;
        }
    }

    fn recoger_sonidos(&mut self) {
        self.sonidos_pendientes.append(&mut self.jugador.sonidos);
        for entidad in &mut self.entidades {
            entidad.tomar_sonidos(&mut self.sonidos_pendientes);
        }
    }

    fn actualizar_jugando(&mut self) {
        let ahora = self.reloj_ms;
        if self.eventos.texto_en_curso(ahora) {
            return;
        }
        let protegido = self.gracia_enemigos > 0.0 || self.eventos.texto_en_curso(ahora);
        let en_aire_antes = !self.jugador.en_suelo;
        let dash_activo = self.jugador.dash_restante > 0;

        if protegido && !self.modo_infinito {
            for entidad in &mut self.entidades {
                entidad.soltar_jugador(&mut self.jugador);
            }
        }

        self.jugador
            .mover(&self.plataformas, self.entrada, &mut self.rng);
        if let Some((indice, intensidad)) = self.jugador.aterrizaje_reciente.take() {
            if let Some(plataforma) = self.plataformas.get_mut(indice) {
                plataforma.notificar_aterrizaje(&mut self.rng, intensidad);
            }
        }
        if std::mem::take(&mut self.jugador.doble_salto_ejecutado) {
            self.combo.registrar(ahora);
        }
        if std::mem::take(&mut self.jugador.dash_ejecutado_este_frame) {
            self.combo.registrar(ahora);
        }

        self.mover_enemigos();

        if self.entidades.iter().any(Entidad::agarre_expirado) {
            if self.jugador.rect.centro_x() >= ANCHO {
                self.pasar_al_siguiente_nivel();
            } else {
                self.iniciar_game_over();
            }
            return;
        }

        if self.jugador.en_suelo && en_aire_antes {
            self.intensidad_shake = self.intensidad_shake.max(3.5);
        }

        self.comprobar_trampa();

        if self.estado == EstadoJuego::Jugando {
            for indice in 0..self.entidades.len() {
                let entidad = &mut self.entidades[indice];
                if !entidad.activa() || !entidad.rect().colisiona(&self.jugador.rect) {
                    continue;
                }
                if !protegido
                    && entidad.agarrar_jugador(&mut self.jugador, self.modo_infinito) == Some(true)
                {
                    continue;
                }
                if self.modo_infinito {
                    let direccion = if entidad.rect().centro_x() >= self.jugador.rect.centro_x() {
                        1
                    } else {
                        -1
                    };
                    if entidad.derrotar(direccion) {
                        let rect = entidad.rect();
                        self.psicodelia.lanzar_onda(
                            Vec2::new(rect.centro_x() as f32, rect.centro_y() as f32),
                            crate::psicodelia::LIMITE_JUGANDO * 2.0,
                        );
                        self.combo.registrar(ahora);
                        self.intensidad_shake = self.intensidad_shake.max(5.0);
                    }
                } else if !dash_activo && !protegido {
                    self.iniciar_game_over();
                    break;
                }
            }
        }
        if self.estado != EstadoJuego::Jugando {
            return;
        }

        let rect = self.jugador.rect;
        if rect.centro_x() >= ANCHO {
            self.pasar_al_siguiente_nivel();
        } else if rect.arriba() > ALTO || rect.derecha() < 0 {
            self.iniciar_game_over();
        }
    }

    fn mover_enemigos(&mut self) {
        let factor = self.ajustes.factor_particulas_efecto();
        for entidad in &mut self.entidades {
            entidad.establecer_factor_particulas(factor);
        }
        for entidad in &mut self.entidades {
            entidad.mover(&self.plataformas, &mut self.jugador, &mut self.rng);
        }
        let mut powerups = 0;
        for entidad in &mut self.entidades {
            if entidad.tomar_powerup() {
                powerups += 1;
            }
        }
        for _ in 0..powerups {
            self.combo.registrar(self.reloj_ms);
            self.intensidad_shake = self.intensidad_shake.max(5.0);
        }
        // Las entidades inactivas se descartan, pero sus sonidos no.
        for entidad in self.entidades.iter_mut().filter(|e| !e.activa()) {
            entidad.tomar_sonidos(&mut self.sonidos_pendientes);
        }
        self.entidades.retain(Entidad::activa);
        let alerta = self
            .entidades
            .iter()
            .map(Entidad::nivel_alerta)
            .fold(0.0_f32, f32::max);
        self.alerta_enemigos = self.alerta_enemigos.max(alerta);
        if self.alerta_enemigos > 0.0 {
            self.intensidad_shake = self.intensidad_shake.max(self.alerta_enemigos * 2.2);
        }
    }

    fn comprobar_trampa(&mut self) {
        let Some(indice) = self.jugador.plataforma_actual else {
            return;
        };
        if !self.jugador.en_suelo || !self.plataformas[indice].es_trampa {
            return;
        }
        self.plataformas[indice].activar_trampa();
        if self.plataformas[indice].lista_para_caer() {
            self.jugador.iniciar_engullido(indice);
            self.iniciar_game_over();
        } else {
            self.intensidad_shake = self.intensidad_shake.max(2.0);
        }
    }

    fn iniciar_game_over(&mut self) {
        for entidad in &mut self.entidades {
            entidad.soltar_jugador(&mut self.jugador);
        }
        self.intensidad_shake = SHAKE_GAME_OVER;
        self.psicodelia.lanzar_onda(
            Vec2::new(
                (self.jugador.rect.centro_x() as f32).clamp(0.0, ANCHO as f32),
                (self.jugador.rect.centro_y() as f32).clamp(0.0, ALTO as f32),
            ),
            crate::psicodelia::LIMITE_CINEMATICA,
        );
        self.combo.reiniciar();
        self.estado = EstadoJuego::GameOver;
        self.sonidos_pendientes.push(Sonido::GameOver);
        self.eventos
            .iniciar_game_over(self.nivel, self.reloj_ms, self.modo_infinito);
        self.animacion_caleidoscopio = if self.modo_infinito {
            Some(AnimacionCaleidoscopio::nueva(
                self.rng.gen(),
                self.jugador.color,
            ))
        } else {
            None
        };
        if self.animacion_caleidoscopio.is_some() {
            self.sonidos_animacion_pendientes
                .push(EfectoAnimacion::Caleidoscopio);
        }
        // En la historia, perder devuelve al nivel 1 (como el original).
        self.guardar_nivel_historia(1);
    }

    fn actualizar_game_over(&mut self) {
        if let Some(animacion) = &mut self.animacion_caleidoscopio {
            if !animacion.terminada() {
                animacion.actualizar(DT);
            }
        }
        for plataforma in &mut self.plataformas {
            plataforma.actualizar(DT);
        }
        if self.jugador.muriendo {
            self.jugador.actualizar_engullido(&self.plataformas);
        } else if self.plataformas.iter().any(|p| p.trampa_activada) {
            self.jugador.rect.y += 3;
        }
    }

    fn pasar_al_siguiente_nivel(&mut self) {
        let escena_anterior = EscenaAnterior {
            posicion_jugador: Vec2::new(
                self.jugador.rect.centro_x() as f32,
                self.jugador.rect.centro_y() as f32,
            ),
            color_jugador: self.jugador.color,
            plataformas: self.plataformas.clone(),
            entidades: self.entidades.clone(),
            hue_fondo: self.hue_fondo,
            nivel_visual: self.nivel_estetico(),
        };
        self.resumen_combo = self.combo.mejor_nivel;
        if self.modo_infinito {
            self.puntaje += self.nivel as u64 * 100 + self.combo.mejor_nivel as u64 * 25;
            if self.puntaje > self.progreso.mejor_puntaje_infinito {
                self.progreso.mejor_puntaje_infinito = self.puntaje;
                self.guardar_progreso();
            }
        }
        self.combo.mejor_nivel = 0;
        for entidad in &mut self.entidades {
            entidad.soltar_jugador(&mut self.jugador);
        }
        let nivel_completado = self.nivel;
        self.nivel += 1;

        if debe_mostrar_victoria(nivel_completado, self.modo_infinito) {
            self.nivel = NIVEL_FINAL;
            self.estado = EstadoJuego::Victoria;
            self.progreso.juego_completado = true;
            self.progreso.nivel_guardado = 1;
            self.nivel_continuar = 1;
            self.guardar_progreso();
            self.eventos.iniciar_final_juego(self.reloj_ms);
            self.sonidos_pendientes.push(Sonido::Victoria);
            self.sonidos_animacion_pendientes
                .push(EfectoAnimacion::FinalMensaje);
            return;
        }

        let generado = generar_nivel(&mut self.rng, self.nivel, self.modo_infinito);
        self.cargar_nivel(generado);
        self.jugador.reiniciar_movimiento();
        ajustar_dificultad_jugador(&mut self.jugador, self.nivel, self.modo_infinito);
        // Aparece de pie sobre la primera plataforma (la transición
        // cinematográfica del original se resume en un cartel de nivel).
        let suelo = self.plataformas[0].rect_colision();
        self.jugador.rect.fijar_centro_x(POS_SPAWN.x as i32);
        self.jugador.rect.fijar_abajo(suelo.arriba());
        self.jugador.en_suelo = true;
        self.jugador.plataforma_actual = Some(0);
        self.cartel_nivel = self.duracion_cartel();
        self.intensidad_shake = self.intensidad_shake.max(4.0);
        self.gracia_enemigos = GRACIA_ENEMIGOS_S;
        self.sonidos_pendientes.push(Sonido::Transicion);
        if self.nivel == 30 {
            self.transicion_nivel = None;
            self.animacion_cansancio = Some(crate::cansancio::AnimacionCansancio::default());
            self.estado = EstadoJuego::Cansancio;
            self.sonidos_animacion_pendientes
                .push(EfectoAnimacion::Cansancio);
        } else {
            self.animacion_cansancio = None;
            let destino = Vec2::new(
                self.jugador.rect.centro_x() as f32,
                self.jugador.rect.centro_y() as f32,
            );
            let semilla = self.nivel.wrapping_mul(0x9E37_79B9)
                ^ (if self.modo_infinito { 0xA511_E9B3 } else { 0 });
            let transicion = crate::transicion::Transicion::new(
                crate::transicion::ParamsTransicion {
                    color_origen: escena_anterior.color_jugador,
                    color_destino: self.jugador.color,
                    posicion_origen: escena_anterior.posicion_jugador,
                    posicion_spawn: destino,
                    nivel: self.nivel,
                    suelo_spawn: Some(suelo.arriba() as f32),
                    modo_infinito: self.modo_infinito,
                    semilla,
                },
            );
            // El fondo viejo ya está generado: se aprovecha mientras sale.
            self.cache_fondo_saliente = RefCell::new(self.cache_fondo.take());
            let nivel_visual = self.nivel_estetico();
            let clave = self.clave_fondo(
                (self.reloj_ms / 1000.0) as f32,
                self.hue_fondo,
                saturacion_nivel(nivel_visual),
                nivel_visual,
            );
            self.cache_fondo
                .get_mut()
                .preparar(clave, &self.particulas_fondo);
            self.transicion_nivel = Some(TransicionNivel {
                tiempo: 0.0,
                duracion: crate::transicion::duracion(self.modo_infinito),
                escena_anterior,
                transicion: Some(transicion),
            });
            self.estado = EstadoJuego::Transicion;
            self.sonidos_animacion_pendientes.push(if self.modo_infinito {
                EfectoAnimacion::TransicionInfinito
            } else {
                EfectoAnimacion::TransicionHistoria
            });
        }
        self.eventos
            .entrar_nivel(self.nivel, self.reloj_ms, self.modo_infinito);
        if self
            .eventos
            .flashback_especial_actual(self.reloj_ms)
            .is_some()
        {
            self.sonidos_pendientes.push(Sonido::Flashback);
        }
        self.guardar_nivel_historia(self.nivel);
    }

    fn nivel_estetico(&self) -> u32 {
        if self.modo_infinito {
            NIVEL_VISUAL_INFINITO
        } else {
            self.nivel
        }
    }

    // ------------------------------------------------------------------
    // Entrada
    // ------------------------------------------------------------------

    fn leer_entrada(ctx: &Context) -> EntradaJugador {
        let k = &ctx.keyboard;
        EntradaJugador {
            izquierda: k.is_key_pressed(KeyCode::A) || k.is_key_pressed(KeyCode::Left),
            derecha: k.is_key_pressed(KeyCode::D) || k.is_key_pressed(KeyCode::Right),
            abajo: k.is_key_pressed(KeyCode::S) || k.is_key_pressed(KeyCode::Down),
            salto_mantenido: k.is_key_pressed(KeyCode::Space)
                || k.is_key_pressed(KeyCode::W)
                || k.is_key_pressed(KeyCode::Up),
        }
    }

    fn tecla_menu(&mut self, ctx: &mut Context, tecla: KeyCode) {
        let opciones = self.opciones_menu();
        self.seleccion_menu = self.seleccion_menu.min(opciones.len() - 1);
        match tecla {
            KeyCode::Up | KeyCode::W => {
                self.seleccion_menu = (self.seleccion_menu + opciones.len() - 1) % opciones.len();
                self.recursos.reproducir_gui(ctx, EfectoGui::Navegar);
            }
            KeyCode::Down | KeyCode::S => {
                self.seleccion_menu = (self.seleccion_menu + 1) % opciones.len();
                self.recursos.reproducir_gui(ctx, EfectoGui::Navegar);
            }
            KeyCode::Return | KeyCode::NumpadEnter | KeyCode::Space => {
                self.recursos.reproducir_gui(ctx, EfectoGui::Confirmar);
                match opciones[self.seleccion_menu] {
                    OpcionMenu::Continuar => {
                        self.iniciar_partida(self.nivel_continuar, false, false)
                    }
                    OpcionMenu::NuevaHistoria => {
                        self.modo_infinito = false;
                        self.iniciar_partida(1, false, false);
                    }
                    OpcionMenu::Infinito if self.progreso.juego_completado => {
                        self.iniciar_partida(1, true, true)
                    }
                    OpcionMenu::Infinito => self.intensidad_shake = 4.0,
                    OpcionMenu::Ajustes => {
                        self.abrir_ajustes(EstadoJuego::Menu);
                    }
                    OpcionMenu::Salir => ctx.request_quit(),
                }
            }
            KeyCode::Escape => ctx.request_quit(),
            _ => {}
        }
    }

    fn tecla_pausa(&mut self, ctx: &mut Context, tecla: KeyCode) {
        let n = OPCIONES_PAUSA.len();
        self.seleccion_pausa = self.seleccion_pausa.min(n - 1);
        match tecla {
            KeyCode::Escape => {
                self.estado = EstadoJuego::Jugando;
                self.recursos.reproducir_gui(ctx, EfectoGui::Volver);
            }
            KeyCode::Up | KeyCode::W => {
                self.seleccion_pausa = (self.seleccion_pausa + n - 1) % n;
                self.recursos.reproducir_gui(ctx, EfectoGui::Navegar);
            }
            KeyCode::Down | KeyCode::S => {
                self.seleccion_pausa = (self.seleccion_pausa + 1) % n;
                self.recursos.reproducir_gui(ctx, EfectoGui::Navegar);
            }
            KeyCode::Return | KeyCode::NumpadEnter | KeyCode::Space => {
                self.recursos.reproducir_gui(ctx, EfectoGui::Confirmar);
                match OPCIONES_PAUSA[self.seleccion_pausa] {
                    OpcionPausa::Continuar => self.estado = EstadoJuego::Jugando,
                    OpcionPausa::Ajustes => self.abrir_ajustes(EstadoJuego::Pausa),
                    OpcionPausa::Menu => self.volver_al_menu(),
                    OpcionPausa::Salir => ctx.request_quit(),
                }
            }
            _ => {}
        }
    }

    fn abrir_ajustes(&mut self, estado_anterior: EstadoJuego) {
        self.estado_antes_ajustes = estado_anterior;
        self.estado = EstadoJuego::Ajustes;
    }

    fn cerrar_ajustes(&mut self) {
        self.estado = self.estado_antes_ajustes;
    }

    fn tecla_ajustes(&mut self, ctx: &mut Context, tecla: KeyCode) -> GameResult {
        match tecla {
            KeyCode::Escape => {
                self.cerrar_ajustes();
                self.recursos.reproducir_gui(ctx, EfectoGui::Volver);
            }
            KeyCode::Up | KeyCode::W => {
                self.ajustes.mover_seleccion(-1);
                self.recursos.reproducir_gui(ctx, EfectoGui::Navegar);
            }
            KeyCode::Down | KeyCode::S => {
                self.ajustes.mover_seleccion(1);
                self.recursos.reproducir_gui(ctx, EfectoGui::Navegar);
            }
            KeyCode::Left | KeyCode::A => {
                if self.aplicar_ajuste(ctx, -1)? {
                    self.recursos.reproducir_gui(ctx, EfectoGui::Cambiar);
                }
            }
            KeyCode::Right | KeyCode::D => {
                if self.aplicar_ajuste(ctx, 1)? {
                    self.recursos.reproducir_gui(ctx, EfectoGui::Cambiar);
                }
            }
            KeyCode::Return | KeyCode::NumpadEnter | KeyCode::Space => {
                if self.ajustes.es_opcion_volver() {
                    self.cerrar_ajustes();
                    self.recursos.reproducir_gui(ctx, EfectoGui::Volver);
                } else {
                    if self.aplicar_ajuste(ctx, 1)? {
                        self.recursos.reproducir_gui(ctx, EfectoGui::Cambiar);
                    } else {
                        self.recursos.reproducir_gui(ctx, EfectoGui::Confirmar);
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn aplicar_ajuste(&mut self, ctx: &mut Context, direccion: isize) -> GameResult<bool> {
        let resolucion = self.ajustes.seleccion_es_resolucion();
        if !self.ajustes.ajustar(direccion) {
            return Ok(false);
        }
        if resolucion {
            ctx.gfx
                .set_mode(self.ajustes.modo_ventana(self.pantalla_completa))?;
        }
        self.recursos.volumen_efectos = self.ajustes.volumen_interfaz();
        self.recursos.volumen_musica = self.ajustes.volumen_musica();
        self.recursos.actualizar_volumen_musica();
        self.aplicar_calidad();
        self.ajustes.guardar()?;
        Ok(true)
    }

    fn aplicar_calidad(&mut self) {
        let factor = self.ajustes.factor_particulas_efecto();
        self.jugador.establecer_factor_particulas(factor);
        for entidad in &mut self.entidades {
            entidad.establecer_factor_particulas(factor);
        }
    }

    fn volver_al_menu(&mut self) {
        for entidad in &mut self.entidades {
            entidad.soltar_jugador(&mut self.jugador);
        }
        self.estado = EstadoJuego::Menu;
        self.seleccion_menu = 0;
    }

    /// Doble toque de "abajo" con un personaje morado en el modo infinito.
    fn procesar_baile_morado(&mut self, ctx: &mut Context, tecla: KeyCode, repetido: bool) {
        let activo =
            self.estado == EstadoJuego::Jugando && self.modo_infinito && self.jugador.es_morado();
        if !activo || repetido || !matches!(tecla, KeyCode::S | KeyCode::Down) {
            return;
        }
        let ahora = self.reloj_ms;
        match self.ultimo_toque_abajo_ms {
            Some(anterior) if ahora - anterior <= VENTANA_DOBLE_TOQUE_ABAJO_MS => {
                self.recursos.iniciar_baile(ctx);
                self.baile_activo = true;
                self.ultimo_toque_abajo_ms = None;
            }
            _ => self.ultimo_toque_abajo_ms = Some(ahora),
        }
    }

    // ------------------------------------------------------------------
    // Render
    // ------------------------------------------------------------------

    fn clave_fondo(&self, tiempo: f32, hue: f32, gris: f32, nivel: u32) -> Clave {
        Clave {
            cuadro: fondo::cuadro(tiempo),
            hue,
            gris,
            nivel,
            infinito: self.modo_infinito,
            bandas: self.ajustes.bandas_fondo(),
            cantidad_particulas: self.ajustes.particulas_fondo(),
        }
    }

    fn malla_fondo(
        &self,
        ctx: &Context,
        cache: &RefCell<CacheFondo>,
        tiempo: f32,
        hue: f32,
        gris: f32,
        nivel: u32,
    ) -> GameResult<Mesh> {
        let clave = self.clave_fondo(tiempo, hue, gris, nivel);
        cache
            .borrow_mut()
            .malla(ctx, clave, &self.particulas_fondo)
    }

    /// Fondo desplazado `x` píxeles y recortado a su propia pantalla, para que
    /// sus formas no invadan la escena vecina. Va directo al lienzo de la
    /// transición, que ya tiene la resolución pixelada del fondo.
    fn dibujar_fondo_deslizado(
        &self,
        lienzo: &mut Canvas,
        malla: &Mesh,
        x: f32,
    ) -> GameResult {
        let escala = self.ajustes.escala_dibujo_fondo();
        let izquierda = x.max(0.0);
        let derecha = (x + ANCHO as f32).min(ANCHO as f32);
        if derecha <= izquierda {
            return Ok(());
        }
        lienzo.set_scissor_rect(graphics::Rect::new(
            izquierda * escala,
            0.0,
            (derecha - izquierda) * escala,
            ALTO as f32 * escala,
        ))?;
        lienzo.draw(malla, DrawParam::new().dest(Vec2::new(x, 0.0)));
        lienzo.set_default_scissor_rect();
        Ok(())
    }

    fn dibujar_fondo_pixel(
        &self,
        ctx: &mut Context,
        lienzo: &mut Canvas,
        tiempo: f32,
        hue: f32,
        gris: f32,
        nivel: u32,
        desplazamiento: Vec2,
    ) -> GameResult {
        let malla = self.malla_fondo(ctx, &self.cache_fondo, tiempo, hue, gris, nivel)?;
        let (imagen, ancho, alto) = match self.ajustes.calidad_grafica() {
            CalidadGrafica::Baja => (&self.imagen_fondo_pixel_baja, 200, 150),
            CalidadGrafica::Media => (&self.imagen_fondo_pixel, 400, 300),
            CalidadGrafica::Alta => (&self.imagen_fondo_pixel_alta, 800, 600),
        };
        let mut fondo_pixel =
            Canvas::from_image(ctx, imagen.clone(), Color::BLACK);
        fondo_pixel.set_screen_coordinates(graphics::Rect::new(
            0.0,
            0.0,
            ancho as f32,
            alto as f32,
        ));
        fondo_pixel.set_sampler(graphics::Sampler::nearest_clamp());
        fondo_pixel.draw(
            &malla,
            DrawParam::new()
                .dest(desplazamiento * 0.2)
                .scale(Vec2::splat(self.ajustes.escala_dibujo_fondo())),
        );
        fondo_pixel.finish(ctx)?;
        lienzo.set_sampler(graphics::Sampler::nearest_clamp());
        lienzo.draw(
            imagen,
            DrawParam::new()
                .dest(Vec2::ZERO)
                .scale(Vec2::splat(self.ajustes.escala_presentacion_fondo())),
        );
        lienzo.set_default_sampler();
        Ok(())
    }

    fn dibujar_escena(
        &self,
        ctx: &mut Context,
        lienzo: &mut Canvas,
        plataformas: &[Plataforma],
        entidades: &[Entidad],
        jugador: &Jugador,
        hue_fondo: f32,
        nivel_visual: u32,
        tiempo: f32,
        desplazamiento: Vec2,
    ) -> GameResult {
        let gris = saturacion_nivel(nivel_visual);
        self.dibujar_fondo_pixel(
            ctx,
            lienzo,
            tiempo,
            hue_fondo,
            gris,
            nivel_visual,
            desplazamiento,
        )?;
        self.dibujar_mundo(
            ctx,
            lienzo,
            plataformas,
            entidades,
            tiempo,
            desplazamiento,
            gris,
            Some(jugador),
        )
    }

    /// Plataformas, entidades y, si se pasa, el jugador.
    fn dibujar_mundo(
        &self,
        ctx: &mut Context,
        lienzo: &mut Canvas,
        plataformas: &[Plataforma],
        entidades: &[Entidad],
        tiempo: f32,
        desplazamiento: Vec2,
        gris: f32,
        jugador: Option<&Jugador>,
    ) -> GameResult {
        let mut mundo = MeshBuilder::new();
        for plataforma in plataformas {
            plataforma.dibujar(&mut mundo, tiempo, gris)?;
        }
        for entidad in entidades {
            entidad.dibujar_en_lote(&mut mundo, tiempo, gris)?;
        }
        if let Some(jugador) = jugador {
            jugador.dibujar_efectos(&mut mundo, gris)?;
        }
        lienzo.draw(
            &Mesh::from_data(ctx, mundo.build()),
            DrawParam::new().dest(desplazamiento),
        );

        for entidad in entidades {
            entidad.dibujar_cuerpo(ctx, lienzo, desplazamiento, gris)?;
        }
        if let Some(jugador) = jugador {
            if self.estado != EstadoJuego::GameOver || jugador.rect.arriba() < ALTO {
                jugador.dibujar(ctx, lienzo, desplazamiento, gris)?;
            }
        }
        Ok(())
    }

    fn dibujar_partida(&mut self, ctx: &mut Context, lienzo: &mut Canvas) -> GameResult {
        let tiempo = (self.reloj_ms / 1000.0) as f32;
        let nivel_visual = self.nivel_estetico();
        let mut rng_shake = StdRng::seed_from_u64(self.reloj_ms as u64);
        let sacudida = if self.intensidad_shake > 0.0 {
            let i = self.intensidad_shake;
            Vec2::new(
                (rng_shake.gen_range(-i..=i) / 4.0).round() * 4.0,
                (rng_shake.gen_range(-i..=i) / 4.0).round() * 4.0,
            )
        } else {
            Vec2::ZERO
        };

        // Se saca de `self` mientras se dibuja, para no clonar la escena.
        let mut transicion_nivel = self.transicion_nivel.take();
        if let Some(transicion_nivel) = &mut transicion_nivel {
            let tiempo_transicion = transicion_nivel.tiempo;
            let duracion_transicion = transicion_nivel.duracion;
            let escena = &transicion_nivel.escena_anterior;
            let avance = crate::transicion::progreso(tiempo_transicion, duracion_transicion);
            // Borde entre las dos escenas, pegado a la rejilla de 4 píxeles.
            let inicio_nuevo =
                (ANCHO as f32 * (1.0 - avance) / 4.0).round().clamp(0.0, ANCHO as f32 / 4.0) * 4.0;
            let imagen_transicion = match self.ajustes.calidad_grafica() {
                CalidadGrafica::Baja => &self.imagen_transicion_pixel_baja,
                CalidadGrafica::Media => &self.imagen_transicion_pixel,
                CalidadGrafica::Alta => &self.imagen_transicion_pixel_alta,
            };
            let mut transicion_pixel =
                Canvas::from_image(ctx, imagen_transicion.clone(), Color::BLACK);
            transicion_pixel.set_screen_coordinates(graphics::Rect::new(
                0.0,
                0.0,
                ANCHO as f32,
                ALTO as f32,
            ));
            transicion_pixel.set_sampler(graphics::Sampler::nearest_clamp());
            // La escena vieja sale por la izquierda empujada por la nueva. Cada
            // fondo va antes que su mundo: el nuevo tapa lo que asome del viejo.
            for (cache, hue, nivel, plataformas, entidades, x) in [
                (
                    &self.cache_fondo_saliente,
                    escena.hue_fondo,
                    escena.nivel_visual,
                    &escena.plataformas,
                    &escena.entidades,
                    inicio_nuevo - ANCHO as f32,
                ),
                (
                    &self.cache_fondo,
                    self.hue_fondo,
                    nivel_visual,
                    &self.plataformas,
                    &self.entidades,
                    inicio_nuevo,
                ),
            ] {
                // Al empezar, la escena nueva todavía está fuera de la pantalla.
                if x >= ANCHO as f32 {
                    continue;
                }
                let gris = saturacion_nivel(nivel);
                let malla = self.malla_fondo(ctx, cache, tiempo, hue, gris, nivel)?;
                self.dibujar_fondo_deslizado(&mut transicion_pixel, &malla, x)?;
                self.dibujar_mundo(
                    ctx,
                    &mut transicion_pixel,
                    plataformas,
                    entidades,
                    tiempo,
                    Vec2::new(x, 0.0) + sacudida,
                    gris,
                    None,
                )?;
            }
            let destino = Vec2::new(
                self.jugador.rect.centro_x() as f32,
                self.jugador.rect.centro_y() as f32,
            );
            let posicion = crate::transicion::posicion_jugador(
                tiempo_transicion,
                duracion_transicion,
                escena.posicion_jugador,
                destino,
            ) + sacudida;
            let mut dither = MeshBuilder::new();
            const BAYER: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
            for y in (0..ALTO).step_by(4) {
                for x in (0..ANCHO).step_by(4) {
                    let umbral = (BAYER[((y / 4 & 3) * 4 + (x / 4 & 3)) as usize] as f32 + 0.5) / 16.0;
                    if x as f32 >= inicio_nuevo && umbral > avance {
                        dither.rectangle(
                            DrawMode::fill(),
                            graphics::Rect::new(x as f32, y as f32, 4.0, 4.0),
                            Color::new(0.0, 0.0, 0.0, 0.72),
                        )?;
                    }
                }
            }
            transicion_pixel.draw(
                &Mesh::from_data(ctx, dither.build()),
                DrawParam::default(),
            );
            if let Some(transicion) = &mut transicion_nivel.transicion {
                transicion.dibujar(ctx, &mut transicion_pixel)?;
            }
            let escena = &transicion_nivel.escena_anterior;
            let mut jugador_transicion = self.jugador.clone();
            jugador_transicion
                .rect
                .fijar_centro(posicion.x.round() as i32, posicion.y.round() as i32);
            jugador_transicion.color =
                crate::physics::mezclar(escena.color_jugador, self.jugador.color, avance);
            jugador_transicion.dibujar(
                ctx,
                &mut transicion_pixel,
                Vec2::ZERO,
                saturacion_nivel(nivel_visual),
            )?;
            transicion_pixel.finish(ctx)?;
            lienzo.set_sampler(graphics::Sampler::nearest_clamp());
            lienzo.draw(
                imagen_transicion,
                DrawParam::new()
                    .dest(Vec2::ZERO)
                    .scale(Vec2::splat(self.ajustes.escala_presentacion_transicion())),
            );
            lienzo.set_default_sampler();
        } else {
            self.dibujar_escena(
                ctx,
                lienzo,
                &self.plataformas,
                &self.entidades,
                &self.jugador,
                self.hue_fondo,
                nivel_visual,
                tiempo,
                sacudida,
            )?;
        }
        self.transicion_nivel = transicion_nivel;

        let mut capas = MeshBuilder::new();
        let pantalla = graphics::Rect::new(0.0, 0.0, ANCHO as f32, ALTO as f32);
        capas.rectangle(
            DrawMode::fill(),
            pantalla,
            Color::from_rgba(0, 0, 0, opacidad_nivel(nivel_visual)),
        )?;
        if self.alerta_enemigos > 0.02 {
            let pulso = 0.85 + 0.15 * (tiempo * (4.0 + 4.0 * self.alerta_enemigos)).sin();
            let fuerza = self.alerta_enemigos.min(1.0) * pulso;
            for anillo in 0..8 {
                let grosor = 10.0;
                let margen = anillo as f32 * grosor;
                let alfa = fuerza * 0.32 * (1.0 - anillo as f32 / 8.0);
                capas.rectangle(
                    DrawMode::stroke(grosor),
                    graphics::Rect::new(
                        margen + grosor / 2.0,
                        margen + grosor / 2.0,
                        ANCHO as f32 - 2.0 * margen - grosor,
                        ALTO as f32 - 2.0 * margen - grosor,
                    ),
                    Color::new(0.75, 0.04, 0.06, alfa),
                )?;
            }
        }
        lienzo.draw(&Mesh::from_data(ctx, capas.build()), DrawParam::new());

        if self.estado == EstadoJuego::Jugando && !self.modo_infinito {
            if let Some(id) = self.eventos.flashback_actual(self.reloj_ms) {
                self.dibujar_imagen_evento(lienzo, id, 0.28)?;
            }
        }
        if !self.modo_infinito {
            self.dibujar_flashback_especial(ctx, lienzo, tiempo)?;
        }
        Ok(())
    }

    fn dibujar_imagen_evento(&self, lienzo: &mut Canvas, id: u32, alfa: f32) -> GameResult {
        let Some(imagen) = self.recursos.imagen_evento(id, self.reloj_ms) else {
            return Ok(());
        };
        let escala =
            (ANCHO as f32 / imagen.width() as f32).max(ALTO as f32 / imagen.height() as f32);
        let destino = Vec2::new(
            (ANCHO as f32 - imagen.width() as f32 * escala) / 2.0,
            (ALTO as f32 - imagen.height() as f32 * escala) / 2.0,
        );
        lienzo.draw(
            imagen,
            DrawParam::new()
                .dest(destino)
                .scale(Vec2::splat(escala))
                .color(Color::new(1.0, 1.0, 1.0, alfa)),
        );
        Ok(())
    }

    fn dibujar_flashback_especial(
        &self,
        ctx: &mut Context,
        lienzo: &mut Canvas,
        tiempo: f32,
    ) -> GameResult {
        if self.estado != EstadoJuego::Jugando {
            return Ok(());
        }
        let Some((nivel, frase, inicio_ms)) = self.eventos.flashback_especial_actual(self.reloj_ms)
        else {
            return Ok(());
        };
        let frase = crate::localizacion::traducir(frase);
        let edad = (self.reloj_ms - inicio_ms).max(0.0) as f32 / 1000.0;
        let duracion = if nivel == 20 { 2.5 } else { 3.0 };
        let mut fondo = MeshBuilder::new();
        fondo.rectangle(
            DrawMode::fill(),
            graphics::Rect::new(0.0, 0.0, ANCHO as f32, ALTO as f32),
            Color::BLACK,
        )?;
        lienzo.draw(&Mesh::from_data(ctx, fondo.build()), DrawParam::new());

        if nivel == 20 {
            let intensidad = (1.0 - edad / duracion).clamp(0.0, 1.0);
            let alfa_flash = 0.35 * intensidad * (0.5 + 0.5 * (tiempo * 2.0).sin());
            let mut efectos = MeshBuilder::new();
            efectos.rectangle(
                DrawMode::fill(),
                graphics::Rect::new(0.0, 0.0, ANCHO as f32, ALTO as f32),
                Color::new(1.0, 1.0, 1.0, alfa_flash),
            )?;
            let fotograma = (tiempo * 2.0) as u32;
            for i in 0..22_u32 {
                let semilla = fotograma
                    .wrapping_mul(747_796_405)
                    .wrapping_add(i.wrapping_mul(2_891_336_453));
                let x = (semilla % ANCHO as u32) as f32;
                let y = (semilla.rotate_left(13) % ALTO as u32) as f32;
                let ancho = 2.0 + (semilla % 6) as f32;
                let alto = 2.0 + (semilla.rotate_left(7) % 6) as f32;
                efectos.rectangle(
                    DrawMode::fill(),
                    graphics::Rect::new(x, y, ancho, alto),
                    Color::new(0.96, 0.96, 0.96, 0.12),
                )?;
            }
            lienzo.draw(&Mesh::from_data(ctx, efectos.build()), DrawParam::new());
        }

        let tiempo_escritura = 1.25_f32.min(duracion * 0.55);
        let cantidad = ((frase.chars().count() as f32 * (edad / tiempo_escritura).min(1.0))
            as usize)
            .min(frase.chars().count());
        let mut caracteres: Vec<char> = frase.chars().take(cantidad).collect();
        if cantidad > 0 && edad >= tiempo_escritura {
            let intervalo = (tiempo * 13.0) as usize;
            let indice = (intervalo.wrapping_mul(7).wrapping_add(3)) % cantidad;
            if caracteres[indice] != ' ' {
                caracteres[indice] = if intervalo % 2 == 0 { '▓' } else { '▒' };
            }
        }
        let texto = caracteres.into_iter().collect::<String>();
        let tamano = if nivel == 20 { 42.0 } else { 30.0 } * self.ajustes.escala_ui();
        let jitter = if nivel == 20 { 12.0 } else { 3.0 };
        let desplazamiento = Vec2::new(
            jitter * (tiempo * if nivel == 20 { 45.0 } else { 40.0 }).sin(),
            if nivel == 20 {
                9.0 * (tiempo * 38.0).cos()
            } else {
                0.0
            },
        );
        if nivel == 20 {
            let mut sombra = self.recursos.texto(texto.clone(), tamano);
            sombra.set_layout(TextLayout::center());
            lienzo.draw(
                &sombra,
                DrawParam::new()
                    .dest(
                        Vec2::new(ANCHO as f32 / 2.0 + 6.0, ALTO as f32 / 2.0 + 7.0)
                            + desplazamiento,
                    )
                    .color(Color::from_rgb(18, 18, 18)),
            );
        }
        let mut texto_dibujado = self.recursos.texto(texto, tamano);
        texto_dibujado.set_layout(TextLayout::center());
        lienzo.draw(
            &texto_dibujado,
            DrawParam::new()
                .dest(Vec2::new(ANCHO as f32 / 2.0, ALTO as f32 / 2.0) + desplazamiento)
                .color(Color::WHITE),
        );
        Ok(())
    }

    /// Estilo de toda la interfaz: depende del tramo y reacciona a los enemigos
    /// alerta (historia) o al combo en curso (infinito).
    fn estilo_interfaz(&self) -> EstiloUi {
        let energia = if self.modo_infinito {
            self.combo.actual as f32 / COMBO_ENERGIA_MAXIMA
        } else {
            self.alerta_enemigos
        };
        EstiloUi::nuevo(self.nivel, self.modo_infinito, self.matiz_interfaz(), energia)
    }

    fn matiz_interfaz(&self) -> f32 {
        let jugador_x = self.jugador.rect.centro_x();
        self.plataformas
            .iter()
            .min_by_key(|plataforma| (plataforma.rect.centro_x() - jugador_x).abs())
            .map(|plataforma| plataforma.hue)
            .unwrap_or(self.hue_fondo)
    }

    /// Opacidad del HUD, que se dibuja por encima del filtro CRT: se atenúa
    /// bajo los menús y desaparece cuando una escena cubre la pantalla.
    fn opacidad_hud(&self) -> f32 {
        match self.estado {
            EstadoJuego::Transicion => 1.0,
            EstadoJuego::Jugando => {
                let cubierto = !self.modo_infinito
                    && self
                        .eventos
                        .flashback_especial_actual(self.reloj_ms)
                        .is_some();
                if cubierto {
                    0.0
                } else {
                    1.0
                }
            }
            EstadoJuego::Pausa => 0.65,
            EstadoJuego::GameOver => {
                let caleidoscopio = self.eventos.mostrar_caleidoscopio_game_over()
                    && self
                        .animacion_caleidoscopio
                        .as_ref()
                        .is_some_and(|animacion| !animacion.terminada());
                let cubierto =
                    caleidoscopio || self.eventos.imagen_game_over(self.reloj_ms).is_some();
                if cubierto {
                    0.0
                } else {
                    0.7
                }
            }
            _ => 0.0,
        }
    }

    fn dibujar_hud(&self, ctx: &Context, lienzo: &mut Canvas) -> GameResult {
        use crate::interfaz as ui;
        let opacidad = self.opacidad_hud();
        if opacidad <= 0.0 {
            return Ok(());
        }
        let tiempo = (self.reloj_ms / 1000.0) as f32;
        let r = &self.recursos;
        let estilo = self.estilo_interfaz().con_holgura(18.0);
        let blanco = estilo.texto();
        let dorado = estilo.destacado();
        let menta = estilo.listo();
        let rosa = estilo.combo();
        let escala_ui = self.ajustes.escala_ui();
        let fondo_panel = estilo.relleno_hud();
        let (margen, arriba) = (24.0, 16.0);
        let relleno = 15.0 * escala_ui;
        let mut malla = MeshBuilder::new();
        // Los textos van después de la malla: (texto, posición, color).
        let mut textos: Vec<(graphics::Text, Vec2, Color)> = Vec::new();

        // --- Izquierda: nivel y, en infinito, puntaje ---
        let mut lineas = vec![(
            if self.modo_infinito { "INFINITO · Nivel " } else { "Nivel " },
            self.nivel.to_string(),
            blanco,
        )];
        if self.modo_infinito && self.estado != EstadoJuego::GameOver {
            lineas.push(("Puntaje ", self.puntaje.to_string(), dorado));
        }
        // La primera partida no tiene récord que batir: ni barra ni aviso.
        let hay_record = lineas.len() > 1 && self.record_a_batir > 0;
        let superado = hay_record && self.puntaje > self.record_a_batir;
        if superado {
            lineas.push(("¡NUEVO RÉCORD!", String::new(), menta));
        }
        let alto_barra = if hay_record { 12.0 * escala_ui } else { 0.0 };
        let celda = 2.0 * escala_ui;
        let alto_linea = 26.0 * escala_ui;
        let mut ancho_izquierdo = 0.0_f32;
        let mut medidas = Vec::new();
        for (etiqueta, cifras, color) in lineas {
            // Se traduce la frase entera (las traducciones la esperan con número)
            // y se le quitan las cifras, que se dibujan aparte.
            let frase = crate::localizacion::traducir(&format!("{etiqueta}{cifras}"));
            let etiqueta = frase.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end();
            let texto = r.texto(etiqueta, TAMANO_HUD * escala_ui);
            let medida = texto.measure(ctx)?;
            let x_cifras = medida.x + 9.0 * escala_ui;
            ancho_izquierdo = ancho_izquierdo.max(x_cifras + ui::ancho_numero(&cifras, celda));
            medidas.push((texto, Vec2::from(medida), x_cifras, cifras, color));
        }
        let panel_izquierdo = graphics::Rect::new(
            margen,
            arriba,
            ancho_izquierdo + 2.0 * relleno,
            medidas.len() as f32 * alto_linea + 16.0 * escala_ui + alto_barra,
        );
        ui::agregar_panel_plataforma(&mut malla, panel_izquierdo, fondo_panel, &estilo, tiempo, 0.0, false)?;
        if hay_record {
            // Dorada mientras se acerca; al superarlo, respira en turquesa.
            let color = if superado {
                crate::physics::mezclar(menta, blanco, 0.5 + 0.5 * (tiempo * 3.0).sin())
            } else {
                dorado
            };
            ui::agregar_barra(
                &mut malla,
                graphics::Rect::new(
                    margen + relleno,
                    panel_izquierdo.y + panel_izquierdo.h - 17.0 * escala_ui,
                    ancho_izquierdo,
                    5.0 * escala_ui,
                ),
                self.animacion_ui.barra_record(),
                color,
            )?;
        }
        for (i, (texto, medida, x_cifras, cifras, color)) in medidas.into_iter().enumerate() {
            let centro = arriba + 8.0 * escala_ui + (i as f32 + 0.5) * alto_linea;
            let x = margen + relleno;
            ui::agregar_numero(&mut malla, &cifras, x + x_cifras, centro - 3.5 * celda, celda, color)?;
            textos.push((texto, Vec2::new(x, centro - medida.y / 2.0), color));
        }

        // --- Derecha: dash y combo ---
        let combo = if self.reloj_ms <= self.combo.expira_ms { self.combo.actual } else { 0 };
        let combo_visible = combo >= 2;
        let cifras_combo = combo.to_string();
        let celda_combo = 3.0 * escala_ui;
        let texto_combo = r.texto("COMBO", TAMANO_HUD * escala_ui);
        let medida_combo = Vec2::from(texto_combo.measure(ctx)?);
        let ancho_combo = medida_combo.x + 10.0 * escala_ui + ui::ancho_numero(&cifras_combo, celda_combo);
        let ancho_derecho = if combo_visible {
            (132.0 * escala_ui).max(ancho_combo + 2.0 * relleno)
        } else {
            132.0 * escala_ui
        };
        let alto_derecho = if combo_visible { 90.0 } else { 50.0 } * escala_ui;
        let x = ANCHO as f32 - margen - ancho_derecho;
        ui::agregar_panel_plataforma(
            &mut malla,
            graphics::Rect::new(x, arriba, ancho_derecho, alto_derecho),
            fondo_panel,
            &estilo,
            tiempo,
            0.6,
            false,
        )?;
        let (color_rayo, color_barra, color_tecla) = if self.jugador.dash_listo() {
            (menta, menta, blanco)
        } else {
            (Color::from_rgb(106, 96, 120), Color::from_rgb(69, 165, 176), Color::from_rgb(167, 157, 181))
        };
        // Al recargarse, el rayo da un saltito y se enciende.
        let salto_dash = self.animacion_ui.salto_dash(self.reloj_ms);
        ui::agregar_rayo(
            &mut malla,
            x + relleno,
            arriba + (12.0 - 7.0 * salto_dash) * escala_ui,
            3.0 * escala_ui,
            crate::physics::mezclar(color_rayo, Color::WHITE, 0.8 * salto_dash),
        )?;
        let x_barra = x + 48.0 * escala_ui;
        ui::agregar_barra(
            &mut malla,
            graphics::Rect::new(
                x_barra,
                arriba + 32.0 * escala_ui,
                x + ancho_derecho - relleno - x_barra,
                6.0 * escala_ui,
            ),
            self.jugador.carga_dash(),
            color_barra,
        )?;
        let tecla = r.texto("SHIFT", TAMANO_HUD * escala_ui);
        let medida_tecla = Vec2::from(tecla.measure(ctx)?);
        textos.push((
            tecla,
            Vec2::new(x_barra, arriba + 19.0 * escala_ui - medida_tecla.y / 2.0),
            color_tecla,
        ));
        if combo_visible {
            let restante = ((self.combo.expira_ms - self.reloj_ms) / DURACION_COMBO_MS) as f32;
            // Las cifras dan un saltito justo al subir el combo.
            let salto = if restante > 0.95 { 2.0 * escala_ui } else { 0.0 };
            let centro = arriba + 59.0 * escala_ui;
            let x_texto = x + (ancho_derecho - ancho_combo) / 2.0;
            ui::agregar_numero(
                &mut malla,
                &cifras_combo,
                x_texto + medida_combo.x + 10.0 * escala_ui,
                centro - 3.5 * celda_combo - salto,
                celda_combo,
                rosa,
            )?;
            textos.push((texto_combo, Vec2::new(x_texto, centro - medida_combo.y / 2.0), rosa));
            ui::agregar_barra(
                &mut malla,
                graphics::Rect::new(
                    x + relleno,
                    arriba + 77.0 * escala_ui,
                    ancho_derecho - 2.0 * relleno,
                    4.0 * escala_ui,
                ),
                restante,
                rosa,
            )?;
        }

        lienzo.draw(
            &Mesh::from_data(ctx, malla.build()),
            DrawParam::new().color(Color::new(1.0, 1.0, 1.0, opacidad)),
        );
        for (texto, pos, color) in &textos {
            ui::dibujar_texto_contorno(lienzo, texto, *pos, con_alfa(*color, opacidad));
        }

        if self.cartel_nivel > 0 && self.estado == EstadoJuego::Jugando {
            let alfa = (self.cartel_nivel as f32 / 30.0).min(1.0);
            if let Some(titulo) = Tramo::titulo_al_entrar(self.nivel, self.modo_infinito) {
                return self.dibujar_cartel_tramo(ctx, lienzo, titulo, &estilo);
            }
            self.texto_centrado(
                ctx,
                lienzo,
                format!("NIVEL {}", self.nivel),
                48.0,
                200.0,
                con_alfa(blanco, alfa),
            )?;
            if self.resumen_combo > 0 && self.nivel > 1 {
                self.texto_centrado(
                    ctx,
                    lienzo,
                    format!("Mejor combo del nivel anterior: x{}", self.resumen_combo),
                    22.0,
                    244.0,
                    con_alfa(dorado, alfa),
                )?;
            }
        }
        Ok(())
    }

    /// Cartel que presenta un tramo nuevo de la historia, con su estilo.
    fn dibujar_cartel_tramo(
        &self,
        ctx: &Context,
        lienzo: &mut Canvas,
        titulo: &str,
        estilo: &EstiloUi,
    ) -> GameResult {
        let apertura = apertura_cartel(self.cartel_nivel, DURACION_CARTEL_TRAMO);
        let escala = self.ajustes.escala_ui();
        let centro = Vec2::new(ANCHO as f32 / 2.0, 190.0);
        let (ancho, alto) = (460.0 * escala, 104.0 * escala * apertura);
        // Con menos alto, los bordes del panel se pisarían.
        if alto < 20.0 {
            return Ok(());
        }
        let mut malla = MeshBuilder::new();
        crate::interfaz::agregar_panel_plataforma(
            &mut malla,
            graphics::Rect::new(centro.x - ancho / 2.0, centro.y - alto / 2.0, ancho, alto),
            estilo.relleno_hud(),
            estilo,
            (self.reloj_ms / 1000.0) as f32,
            0.3,
            true,
        )?;
        lienzo.draw(&Mesh::from_data(ctx, malla.build()), DrawParam::new());
        // Los textos aparecen cuando el panel ya les deja sitio.
        let alfa = ((apertura - 0.7) / 0.3).clamp(0.0, 1.0);
        if alfa > 0.0 {
            let nivel = format!("NIVEL {}", self.nivel);
            let y = centro.y;
            self.texto_centrado(ctx, lienzo, nivel, 23.0, y - 27.0 * escala, con_alfa(estilo.texto(), alfa))?;
            self.texto_centrado(ctx, lienzo, titulo, 44.0, y + 14.0 * escala, con_alfa(estilo.destacado(), alfa))?;
        }
        Ok(())
    }

    fn texto_centrado(
        &self,
        ctx: &Context,
        lienzo: &mut Canvas,
        contenido: impl Into<String>,
        tamano: f32,
        y: f32,
        color: Color,
    ) -> GameResult {
        crate::interfaz::dibujar_linea(
            ctx,
            lienzo,
            &self.recursos,
            contenido,
            crate::interfaz::Linea {
                pos: Vec2::new(ANCHO as f32 / 2.0, y),
                tamano: tamano * self.ajustes.escala_ui(),
                color,
                alineacion: TextAlign::Middle,
                ancho: ANCHO as f32 - 80.0,
                alto: 72.0,
            },
        )
    }

    /// Los títulos de los menús entran desde arriba: desplazamiento vertical.
    fn caida_titulo(&self) -> f32 {
        let entrada = self.animacion_ui.entrada(self.reloj_ms, self.estado, 0);
        -((1.0 - entrada) * 70.0).round() * 3.0
    }

    fn velo(&self, ctx: &mut Context, lienzo: &mut Canvas, alfa: f32) -> GameResult {
        let mut malla = MeshBuilder::new();
        malla.rectangle(
            DrawMode::fill(),
            graphics::Rect::new(0.0, 0.0, ANCHO as f32, ALTO as f32),
            Color::new(0.02, 0.0, 0.05, alfa),
        )?;
        lienzo.draw(&Mesh::from_data(ctx, malla.build()), DrawParam::new());
        Ok(())
    }

    fn dibujar_lista(
        &self,
        ctx: &mut Context,
        lienzo: &mut Canvas,
        opciones: &[(String, bool)],
        seleccion: usize,
        y0: f32,
    ) -> GameResult {
        let mut malla = MeshBuilder::new();
        let tiempo = (self.reloj_ms / 1000.0) as f32;
        let escala = self.ajustes.escala_ui();
        let estilo = self.estilo_interfaz();
        // Las filas entran una tras otra por la izquierda; la elegida sobresale.
        let centro_fila = |i: usize| {
            let entrada = self.animacion_ui.entrada(self.reloj_ms, self.estado, i);
            let saliente = if i == seleccion { 12.0 * escala } else { 0.0 };
            ANCHO as f32 / 2.0 + saliente - ((1.0 - entrada) * 210.0).round() * 3.0
        };
        for (i, (_, habilitada)) in opciones.iter().enumerate() {
            let rect = graphics::Rect::new(
                centro_fila(i) - 180.0 * escala,
                y0 + i as f32 * 48.0 * escala - 21.0 * escala,
                360.0 * escala,
                42.0 * escala,
            );
            let elegido = i == seleccion;
            crate::interfaz::agregar_panel_plataforma(
                &mut malla,
                rect,
                estilo.relleno(elegido),
                &estilo,
                tiempo,
                i as f32 * 0.37,
                elegido,
            )?;
            if elegido {
                let vaiven = ((tiempo * 6.0).sin() * 1.5).round() * 2.0;
                crate::interfaz::agregar_flecha(
                    &mut malla,
                    Vec2::new(rect.x + (22.0 + vaiven) * escala, rect.y + rect.h / 2.0),
                    2.0 * escala,
                    true,
                    if *habilitada {
                        estilo.destacado()
                    } else {
                        Color::from_rgb(92, 84, 104)
                    },
                )?;
            }
        }
        lienzo.draw(&Mesh::from_data(ctx, malla.build()), DrawParam::new());
        for (i, (etiqueta, habilitada)) in opciones.iter().enumerate() {
            let color = if *habilitada {
                estilo.texto()
            } else {
                Color::new(1.0, 1.0, 1.0, 0.4)
            };
            crate::interfaz::dibujar_linea(
                ctx,
                lienzo,
                &self.recursos,
                etiqueta.clone(),
                crate::interfaz::Linea {
                    pos: Vec2::new(centro_fila(i), y0 + i as f32 * 48.0 * escala),
                    tamano: 23.0 * escala,
                    color,
                    alineacion: TextAlign::Middle,
                    ancho: 296.0 * escala,
                    alto: 34.0 * escala,
                },
            )?;
        }
        Ok(())
    }

    fn dibujar_advertencia_fotosensibilidad(
        &self,
        ctx: &mut Context,
        lienzo: &mut Canvas,
    ) -> GameResult {
        let mut malla = MeshBuilder::new();
        let tiempo = (self.reloj_ms / 1000.0) as f32;
        let panel = graphics::Rect::new(75.0, 115.0, 650.0, 370.0);
        crate::interfaz::agregar_panel_plataforma(
            &mut malla,
            panel,
            Color::from_rgb(22, 18, 30),
            &self.estilo_interfaz(),
            tiempo,
            0.0,
            true,
        )?;
        lienzo.draw(&Mesh::from_data(ctx, malla.build()), DrawParam::new());

        self.texto_centrado(
            ctx,
            lienzo,
            "ADVERTENCIA DE FOTOSENSIBILIDAD",
            28.0,
            170.0,
            Color::from_rgb(255, 225, 150),
        )?;
        self.texto_centrado(
            ctx,
            lienzo,
            "Este juego contiene destellos y patrones visuales.",
            20.0,
            250.0,
            Color::WHITE,
        )?;
        self.texto_centrado(
            ctx,
            lienzo,
            "Pueden afectar a personas con epilepsia fotosensible.",
            20.0,
            282.0,
            Color::WHITE,
        )?;
        self.texto_centrado(
            ctx,
            lienzo,
            "Pulsa ENTER para continuar  ·  ESC para salir",
            18.0,
            375.0,
            Color::from_rgb(190, 185, 200),
        )?;
        Ok(())
    }

    fn dibujar_menu(
        &self,
        ctx: &mut Context,
        lienzo: &mut Canvas,
        interfaz: &mut Canvas,
    ) -> GameResult {
        self.dibujar_fondo_pixel(
            ctx,
            lienzo,
            (self.reloj_ms / 1000.0) as f32,
            self.hue_fondo,
            0.0,
            self.nivel_estetico(),
            Vec2::ZERO,
        )?;
        self.dibujar_flashback_menu(lienzo)?;
        self.velo(ctx, lienzo, 0.65)?;

        let tiempo = (self.reloj_ms / 1000.0) as f32;
        let flotacion = (tiempo * 1.6).sin() * 4.0;
        let caida = self.caida_titulo();
        self.texto_centrado(
            ctx,
            interfaz,
            "Bazio",
            68.0,
            // A media altura entre el borde de la pantalla y las opciones.
            102.0 + flotacion + caida,
            Color::from_rgb(255, 230, 255),
        )?;

        let opciones: Vec<(String, bool)> = self
            .opciones_menu()
            .into_iter()
            .map(|opcion| match opcion {
                OpcionMenu::Continuar => (
                    format!("Continuar historia (nivel {})", self.nivel_continuar),
                    true,
                ),
                OpcionMenu::NuevaHistoria => ("Nueva historia".to_string(), true),
                OpcionMenu::Infinito if self.progreso.juego_completado => {
                    ("Modo infinito".to_string(), true)
                }
                OpcionMenu::Infinito => ("Modo infinito (bloqueado)".to_string(), false),
                OpcionMenu::Ajustes => ("Ajustes".to_string(), true),
                OpcionMenu::Salir => ("Salir".to_string(), true),
            })
            .collect();
        let seleccion = self.seleccion_menu.min(opciones.len() - 1);
        self.dibujar_lista(ctx, interfaz, &opciones, seleccion, 220.0)?;

        if self.progreso.mejor_puntaje_infinito > 0 {
            self.texto_centrado(
                ctx,
                interfaz,
                format!("Récord infinito: {}", self.progreso.mejor_puntaje_infinito),
                18.0,
                514.0,
                Color::from_rgb(255, 220, 120),
            )?;
        }
        self.texto_centrado(
            ctx,
            interfaz,
            "A/D o flechas: mover · ESPACIO: saltar (doble salto) · SHIFT: dash · S: agacharse",
            20.0,
            550.0,
            Color::new(1.0, 1.0, 1.0, 0.9),
        )?;
        Ok(())
    }

    fn dibujar_flashback_menu(&self, lienzo: &mut Canvas) -> GameResult {
        const DURACION_FLASHBACK_MS: f64 = 3_500.0;
        const CICLO_FLASHBACK_MS: f64 = 15_500.0;
        const FUNDIDO_MS: f64 = 350.0;

        let ciclo = self.reloj_ms.rem_euclid(CICLO_FLASHBACK_MS);
        if ciclo >= DURACION_FLASHBACK_MS {
            return Ok(());
        }
        let animacion = if self.progreso.juego_completado {
            self.recursos
                .fondo_menu_victoria
                .as_ref()
                .or(self.recursos.fondo_menu.as_ref())
        } else {
            self.recursos.fondo_menu.as_ref()
        };
        let Some(animacion) = animacion else {
            return Ok(());
        };
        let imagen = animacion.fotograma(self.reloj_ms);
        let entrada = (ciclo / FUNDIDO_MS).clamp(0.0, 1.0) as f32;
        let salida = ((DURACION_FLASHBACK_MS - ciclo) / FUNDIDO_MS).clamp(0.0, 1.0) as f32;
        let alfa = entrada.min(salida) * 0.82;
        let (w, h) = (imagen.width() as f32, imagen.height() as f32);
        let escala = (ANCHO as f32 / w).max(ALTO as f32 / h);
        let destino = Vec2::new(
            (ANCHO as f32 - w * escala) / 2.0,
            (ALTO as f32 - h * escala) / 2.0,
        );
        lienzo.draw(
            imagen,
            DrawParam::new()
                .dest(destino)
                .scale(Vec2::splat(escala))
                .color(Color::new(1.0, 1.0, 1.0, alfa)),
        );
        Ok(())
    }
}

impl EventHandler<GameError> for Juego {
    fn update(&mut self, ctx: &mut Context) -> GameResult {
        self.entrada = Self::leer_entrada(ctx);
        while ctx.time.check_update_time(FPS) {
            self.paso_fisica();
        }

        // Efectos de sonido del fotograma (sin repetir el mismo dos veces).
        let mut sonidos = std::mem::take(&mut self.sonidos_pendientes);
        sonidos.dedup();
        for sonido in sonidos {
            self.recursos.reproducir(ctx, sonido);
        }
        let sonidos_animacion = std::mem::take(&mut self.sonidos_animacion_pendientes);
        for efecto in sonidos_animacion {
            self.recursos.reproducir_animacion(ctx, efecto);
        }

        let baile_permitido =
            self.estado == EstadoJuego::Jugando && self.modo_infinito && self.jugador.es_morado();
        if self.baile_activo && !baile_permitido {
            self.recursos.detener_baile(ctx);
            self.baile_activo = false;
            self.ultimo_toque_abajo_ms = None;
        }

        if std::mem::take(&mut self.progreso_pendiente) {
            if let Err(error) = self.progreso.guardar(ctx) {
                eprintln!("[juego] no se pudo guardar el progreso: {error}");
            }
        }
        Ok(())
    }

    fn draw(&mut self, ctx: &mut Context) -> GameResult {
        let coordenadas_logicas = graphics::Rect::new(0.0, 0.0, ANCHO as f32, ALTO as f32);
        let imagen_escena = self.imagen_escena.clone();
        let mut escena = Canvas::from_image(ctx, imagen_escena.clone(), Color::BLACK);
        escena.set_screen_coordinates(coordenadas_logicas);
        // La escena se estira hasta llenar la ventana, sin franjas negras.
        // Textos y paneles van en su propia capa, sobre el fotograma ya
        // filtrado: a 320x240 las letras pequeñas no se leen.
        let mut interfaz = Canvas::from_frame(ctx, None);
        interfaz.set_screen_coordinates(coordenadas_logicas);
        interfaz.set_sampler(graphics::Sampler::nearest_clamp());
        self.dibujar_hud(ctx, &mut interfaz)?;

        match self.estado {
            EstadoJuego::AdvertenciaFotosensibilidad => {
                self.dibujar_advertencia_fotosensibilidad(ctx, &mut interfaz)?
            }
            EstadoJuego::Menu => self.dibujar_menu(ctx, &mut escena, &mut interfaz)?,
            EstadoJuego::Ajustes => {
                self.dibujar_fondo_pixel(
                    ctx,
                    &mut escena,
                    (self.reloj_ms / 1000.0) as f32,
                    self.hue_fondo,
                    0.0,
                    self.nivel_estetico(),
                    Vec2::ZERO,
                )?;
                self.ajustes
                    .dibujar(
                        ctx,
                        &mut escena,
                        &mut interfaz,
                        &self.recursos,
                        (self.reloj_ms / 1000.0) as f32,
                        &self.estilo_interfaz(),
                        self.animacion_ui.entrada(self.reloj_ms, self.estado, 0),
                    )?
            },
            EstadoJuego::IntroInfinito => {
                self.dibujar_partida(ctx, &mut escena)?;
                if let Some(intro) = &self.animacion_intro {
                    intro.dibujar(ctx, &mut escena, &self.recursos)?;
                }
            }
            EstadoJuego::Cansancio => {
                self.dibujar_partida(ctx, &mut escena)?;
                if let Some(cansancio) = &self.animacion_cansancio {
                    cansancio.dibujar(ctx, &mut escena)?;
                }
            }
            EstadoJuego::Jugando => self.dibujar_partida(ctx, &mut escena)?,
            EstadoJuego::Transicion => self.dibujar_partida(ctx, &mut escena)?,
            EstadoJuego::Pausa => {
                self.dibujar_partida(ctx, &mut escena)?;
                self.velo(ctx, &mut escena, 0.6)?;
                let color = self.estilo_interfaz().destacado();
                self.texto_centrado(ctx, &mut interfaz, "PAUSA", 56.0, 150.0 + self.caida_titulo(), color)?;
                let opciones: Vec<(String, bool)> =
                    ["Continuar", "Ajustes", "Menú principal", "Salir"]
                        .iter()
                        .map(|t| (t.to_string(), true))
                        .collect();
                self.dibujar_lista(ctx, &mut interfaz, &opciones, self.seleccion_pausa, 240.0)?;
            }
            EstadoJuego::GameOver => {
                self.dibujar_partida(ctx, &mut escena)?;
                if let Some(imagen) = self.eventos.imagen_game_over(self.reloj_ms) {
                    self.dibujar_imagen_evento(&mut escena, imagen, 1.0)?;
                } else {
                    let caleidoscopio =
                        if self.eventos.mostrar_caleidoscopio_game_over() {
                            if let Some(animacion) = &self.animacion_caleidoscopio {
                                if !animacion.terminada() {
                                    animacion.dibujar(
                                        ctx,
                                        &mut escena,
                                        Vec2::new(ANCHO as f32 / 2.0, ALTO as f32 / 2.0),
                                    )?;
                                    true
                                } else {
                                    false
                                }
                            } else {
                                false
                            }
                        } else {
                            false
                        };
                    self.velo(
                        ctx,
                        &mut escena,
                        if caleidoscopio {
                            0.3
                        } else {
                            0.55
                        },
                    )?;
                    self.texto_centrado(
                        ctx,
                        &mut interfaz,
                        "GAME OVER",
                        64.0,
                        200.0,
                        Color::from_rgb(255, 90, 110),
                    )?;
                    if self.modo_infinito {
                        self.texto_centrado(
                            ctx,
                            &mut interfaz,
                            format!(
                                "Puntaje {}   ·   Récord {}",
                                self.puntaje, self.progreso.mejor_puntaje_infinito
                            ),
                            24.0,
                            262.0,
                            Color::from_rgb(255, 220, 120),
                        )?;
                    }
                    let pulso =
                        0.7 + 0.3 * (self.eventos.tiempo_game_over(self.reloj_ms) * 4.0).sin();
                    self.texto_centrado(
                        ctx,
                        &mut interfaz,
                        "ENTER / ESPACIO / R: reintentar desde el nivel 1",
                        22.0,
                        340.0,
                        con_alfa(Color::WHITE, pulso),
                    )?;
                    self.texto_centrado(
                        ctx,
                        &mut interfaz,
                        "ESC: menú principal",
                        18.0,
                        376.0,
                        Color::new(1.0, 1.0, 1.0, 0.7),
                    )?;
                }
            }
            EstadoJuego::Victoria => {
                let tiempo = self
                    .eventos
                    .tiempo_final_juego(self.reloj_ms)
                    .unwrap_or(0.0);
                crate::final_juego::dibujar_en_tiempo(
                    ctx,
                    &mut escena,
                    &mut interfaz,
                    &self.recursos,
                    tiempo,
                )?;
            }
        }

        escena.finish(ctx)?;

        let mut lienzo = Canvas::from_frame(ctx, Color::BLACK);
        lienzo.set_screen_coordinates(coordenadas_logicas);
        lienzo.set_sampler(graphics::Sampler::nearest_clamp());
        if self.ajustes.usar_crt() {
            let deformacion = self
                .psicodelia
                .deformacion(self.ajustes.intensidad_psicodelia());
            let config = ConfigCrt::nueva(self.ajustes.calidad_grafica(), deformacion);
            self.parametros_crt.set_uniforms(ctx, &config);
            lienzo.set_shader(&self.shader_crt);
            lienzo.set_shader_params(&self.parametros_crt);
        }
        lienzo.draw(&imagen_escena, DrawParam::default());
        lienzo.finish(ctx)?;
        interfaz.finish(ctx)
    }

    fn key_down_event(
        &mut self,
        ctx: &mut Context,
        entrada: KeyInput,
        repetido: bool,
    ) -> GameResult {
        let Some(tecla) = entrada.keycode else {
            return Ok(());
        };

        if tecla == KeyCode::F11 && !repetido {
            self.pantalla_completa = !self.pantalla_completa;
            let modo = if self.pantalla_completa {
                FullscreenType::Desktop
            } else {
                FullscreenType::Windowed
            };
            ctx.gfx.set_fullscreen(modo)?;
            return Ok(());
        }

        match self.estado {
            EstadoJuego::AdvertenciaFotosensibilidad if !repetido => match tecla {
                KeyCode::Return | KeyCode::NumpadEnter | KeyCode::Space => {
                    self.estado = EstadoJuego::Menu;
                }
                KeyCode::Escape => ctx.request_quit(),
                _ => {}
            },
            EstadoJuego::Menu if !repetido => self.tecla_menu(ctx, tecla),
            EstadoJuego::Ajustes if !repetido => self.tecla_ajustes(ctx, tecla)?,
            EstadoJuego::Pausa if !repetido => self.tecla_pausa(ctx, tecla),
            EstadoJuego::Jugando => match tecla {
                KeyCode::Escape if !repetido => {
                    self.seleccion_pausa = 0;
                    self.estado = EstadoJuego::Pausa;
                }
                KeyCode::Space | KeyCode::W | KeyCode::Up if !repetido => {
                    self.jugador.solicitar_salto()
                }
                KeyCode::LShift | KeyCode::RShift | KeyCode::K if !repetido => {
                    self.jugador.solicitar_dash(&mut self.rng)
                }
                _ => {}
            },
            EstadoJuego::GameOver if !repetido => match tecla {
                KeyCode::Return | KeyCode::NumpadEnter | KeyCode::Space | KeyCode::R => {
                    self.iniciar_partida(1, self.modo_infinito, false);
                }
                KeyCode::Escape => self.volver_al_menu(),
                _ => {}
            },
            EstadoJuego::Victoria if !repetido => {
                let creditos_listos = self
                    .eventos
                    .tiempo_final_juego(self.reloj_ms)
                    .is_some_and(|tiempo| tiempo >= crate::final_juego::DURACION_S);
                let en_embestida = self
                    .eventos
                    .tiempo_final_juego(self.reloj_ms)
                    .is_some_and(|tiempo| {
                        tiempo >= crate::final_juego::DURACION_S
                            - crate::final_juego::FINAL_S
                    });
                if creditos_listos
                    && matches!(
                        tecla,
                        KeyCode::Return | KeyCode::NumpadEnter | KeyCode::Space | KeyCode::Escape
                    )
                {
                    self.volver_al_menu();
                } else if !creditos_listos
                    && !en_embestida
                    && matches!(tecla, KeyCode::Return | KeyCode::NumpadEnter | KeyCode::Space)
                {
                    self.eventos.saltar_final_juego(self.reloj_ms);
                    self.recursos
                        .detener_animacion(ctx, EfectoAnimacion::FinalMensaje);
                    self.sonidos_animacion_pendientes
                        .push(EfectoAnimacion::FinalEmbestida);
                }
            }
            _ => {}
        }
        self.procesar_baile_morado(ctx, tecla, repetido);
        Ok(())
    }

    fn quit_event(&mut self, ctx: &mut Context) -> GameResult<bool> {
        if !self.modo_infinito
            && !matches!(
                self.estado,
                EstadoJuego::Menu | EstadoJuego::AdvertenciaFotosensibilidad
            )
        {
            let nivel = if matches!(self.estado, EstadoJuego::GameOver | EstadoJuego::Victoria) {
                1
            } else {
                self.nivel
            };
            self.progreso.nivel_guardado = nivel;
        }
        if let Err(error) = self.progreso.guardar(ctx) {
            eprintln!("[juego] no se pudo guardar el progreso al salir: {error}");
        }
        Ok(false)
    }
}

// ---------------------------------------------------------------------------
// Pruebas
// ---------------------------------------------------------------------------

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_nivel_29_deja_entrar_al_nivel_30_con_cansancio() {
        assert!(!debe_mostrar_victoria(29, false));
        assert_eq!(crate::cansancio::AnimacionCansancio::default().terminada(), false);
    }

    #[test]
    fn victoria_solo_al_completar_el_nivel_final() {
        assert!(!debe_mostrar_victoria(30, false));
        assert!(!debe_mostrar_victoria(NIVEL_FINAL - 1, false));
        assert!(debe_mostrar_victoria(NIVEL_FINAL, false));
        assert!(!debe_mostrar_victoria(NIVEL_FINAL, true));
    }

    #[test]
    fn dificultad_de_historia_respeta_topes() {
        for nivel in 1..=60 {
            let p = parametros_dificultad(nivel);
            assert!(p.velocidad_jugador <= 9.0);
            assert!(p.gravedad_jugador <= 1.0);
            assert!(p.rango_deteccion_enemigo <= 340.0);
        }
        assert_eq!(parametros_dificultad(1).velocidad_jugador, 8.0);
    }

    #[test]
    fn niveles_son_alcanzables_y_reproducibles() {
        for nivel in [1, 5, 12, 20, 31] {
            let mut a = StdRng::seed_from_u64(nivel as u64);
            let mut b = StdRng::seed_from_u64(nivel as u64);
            let nivel_a = generar_nivel(&mut a, nivel, false);
            let nivel_b = generar_nivel(&mut b, nivel, false);
            let rects_a: Vec<_> = nivel_a.plataformas.iter().map(|p| p.rect).collect();
            let rects_b: Vec<_> = nivel_b.plataformas.iter().map(|p| p.rect).collect();
            assert_eq!(rects_a, rects_b, "misma semilla, mismo nivel");
            assert!(rects_a.iter().all(|r| (Y_MINIMA..=Y_MAXIMA).contains(&r.y)));
            assert!(
                rects_a.last().unwrap().derecha() > 400,
                "el nivel debe avanzar hacia la derecha"
            );
        }
    }

    #[test]
    fn desde_el_nivel_30_aparece_el_perseguidor_y_no_hay_grises() {
        let mut rng = StdRng::seed_from_u64(99);
        let nivel = generar_nivel(&mut rng, 31, false);
        assert!(nivel
            .entidades
            .iter()
            .all(|e| matches!(e, Entidad::Perseguidor(_))));
        assert!(nivel.plataformas.iter().all(|p| !p.es_trampa));
    }

    #[test]
    fn todos_los_niveles_tienen_ruta_sin_trampas() {
        for infinito in [false, true] {
            for nivel in 1..=45 {
                for semilla in 0..40 {
                    let mut rng = StdRng::seed_from_u64(semilla * 1000 + nivel as u64);
                    let generado = generar_nivel(&mut rng, nivel, infinito);
                    assert!(
                        tiene_ruta_segura(&generado.plataformas, nivel, infinito),
                        "nivel {nivel} (infinito: {infinito}, semilla {semilla}) sin ruta"
                    );
                }
            }
        }
    }

    #[test]
    fn combo_expira() {
        let mut combo = Combo::default();
        combo.registrar(0.0);
        combo.registrar(500.0);
        assert_eq!(combo.actual, 2);
        combo.actualizar(3000.0);
        assert_eq!(combo.actual, 0);
        assert_eq!(combo.mejor_nivel, 2);
    }
}

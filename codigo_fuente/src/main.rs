//! Punto de entrada de Mr. Pati: lee los argumentos, crea la ventana y el
//! contexto de ggez y lanza el bucle de eventos.
//!
//! Uso:
//!   cargo run --release -- [--nivel N] [--semilla S]
//!
//! * `--nivel N`   nivel desde el que "Continuar historia" arranca.
//! * `--semilla S` semilla fija: los niveles generados son reproducibles.

mod alcance;
mod animacion_ui;
mod assets;
mod ajustes;
#[allow(dead_code)]
mod caleidoscopio;
mod cache_fondo;
mod cansancio;
mod enemy;
mod estilo_ui;
mod eventos;
mod final_juego;
mod fondo;
mod game;
mod intro;
mod interfaz;
mod localizacion;
mod physics;
mod player;
mod psicodelia;
#[allow(dead_code)]
mod transicion;

use ggez::conf::{NumSamples, WindowMode, WindowSetup};
use ggez::winit::window::Icon;
use ggez::{event, ContextBuilder, GameError, GameResult};
use std::env;
use std::path::PathBuf;

/// Opciones de línea de comandos.
#[derive(Debug, Default)]
struct Argumentos {
    nivel: Option<u32>,
    semilla: Option<u64>,
}

fn leer_argumentos() -> Argumentos {
    let argumentos: Vec<String> = env::args().collect();
    let valor = |opcion: &str| {
        argumentos
            .iter()
            .position(|a| a == opcion)
            .and_then(|i| argumentos.get(i + 1))
            .cloned()
    };
    Argumentos {
        nivel: valor("--nivel").and_then(|v| v.parse().ok()).map(|n: u32| n.max(1)),
        semilla: valor("--semilla").and_then(|v| v.parse().ok()),
    }
}

/// `assets/` junto al `Cargo.toml` al usar `cargo run`; si no, junto al
/// ejecutable (para distribuir el binario con su carpeta de recursos).
fn directorios_recursos() -> Vec<PathBuf> {
    let mut rutas = Vec::new();
    let mut agregar = |ruta: PathBuf| {
        if ruta.is_dir() && !rutas.contains(&ruta) {
            rutas.push(ruta);
        }
    };

    // Cargo.run, el ejecutable junto a su carpeta assets y el directorio
    // actual cubren las formas habituales de abrir o distribuir el juego.
    if let Ok(manifiesto) = env::var("CARGO_MANIFEST_DIR") {
        agregar(PathBuf::from(manifiesto).join("assets"));
    }
    if let Ok(exe) = env::current_exe() {
        if let Some(padre) = exe.parent() {
            agregar(padre.join("assets"));
        }
    }
    if let Ok(actual) = env::current_dir() {
        agregar(actual.join("assets"));
    }

    rutas
}

fn icono_integrado() -> GameResult<Icon> {
    let imagen = image::load_from_memory(include_bytes!("../assets/sprites/icon.ico"))?;
    let rgba = imagen.to_rgba8();
    let (ancho, alto) = rgba.dimensions();
    Icon::from_rgba(rgba.to_vec(), ancho, alto)
        .map_err(|error| GameError::ResourceLoadError(format!("no se pudo crear el icono: {error:?}")))
}

fn muestras_guardadas(rutas_recursos: &[PathBuf]) -> NumSamples {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            if let Ok(contenido) = std::fs::read_to_string(parent.join("ajustes.txt")) {
                if contenido.lines().any(|linea| {
                    let Some((clave, valor)) = linea.split_once('=') else { return false };
                    clave.trim() == "calidad_grafica" && valor.trim() == "2"
                }) {
                    return NumSamples::Four;
                }
            }
        }
    }
    for ruta in rutas_recursos {
        let Ok(contenido) = std::fs::read_to_string(ruta.join("ajustes.txt")) else {
            continue;
        };
        let calidad = contenido.lines().find_map(|linea| {
            let (clave, valor) = linea.split_once('=')?;
            (clave.trim() == "calidad_grafica").then(|| valor.trim().parse::<usize>().ok())?
        });
        if calidad == Some(2) {
            return NumSamples::Four;
        }
    }
    NumSamples::One
}

fn main() -> GameResult {
    let argumentos = leer_argumentos();

    let rutas_recursos = directorios_recursos();
    if rutas_recursos.is_empty() {
        eprintln!("[inicio] no se encontró la carpeta assets junto al ejecutable");
    }

    let muestras = muestras_guardadas(&rutas_recursos);
    let mut constructor = ContextBuilder::new("Bazio", "Bazio")
        .window_setup(
            WindowSetup::default()
                .title("BAZIO")
                .samples(muestras)
                .vsync(true),
        )
        .window_mode(
            WindowMode::default()
                .dimensions(game::ANCHO as f32, game::ALTO as f32)
                .resizable(true),
        );
    for ruta in rutas_recursos {
        constructor = constructor.add_resource_path(ruta);
    }
    let (mut ctx, bucle_eventos) = constructor.build()?;
    ctx.gfx
        .window()
        .set_window_icon(Some(icono_integrado()?));

    let juego = game::Juego::nuevo(&mut ctx, argumentos.nivel, argumentos.semilla)?;
    event::run(ctx, bucle_eventos, juego)
}

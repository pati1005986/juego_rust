//! Punto de entrada de Mr. Pati: lee los argumentos, crea la ventana y el
//! contexto de ggez y lanza el bucle de eventos.
//!
//! Uso:
//!   cargo run --release -- [--nivel N] [--semilla S]
//!
//! * `--nivel N`   nivel desde el que "Continuar historia" arranca.
//! * `--semilla S` semilla fija: los niveles generados son reproducibles.

mod assets;
mod ajustes;
#[allow(dead_code)]
mod caleidoscopio;
mod despertar;
mod enemy;
mod eventos;
mod final_juego;
mod fondo;
mod game;
mod intro;
mod physics;
mod player;
#[allow(dead_code)]
mod transicion;

use ggez::conf::{WindowMode, WindowSetup};
use ggez::{event, ContextBuilder, GameResult};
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
fn directorio_recursos() -> PathBuf {
    if let Ok(manifiesto) = env::var("CARGO_MANIFEST_DIR") {
        return PathBuf::from(manifiesto).join("assets");
    }
    env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|d| d.join("assets")))
        .unwrap_or_else(|| PathBuf::from("assets"))
}

fn main() -> GameResult {
    let argumentos = leer_argumentos();

    let (mut ctx, bucle_eventos) = ContextBuilder::new("mr_pati", "mr_pati")
        .window_setup(WindowSetup::default().title("Mr. Pati").vsync(true))
        .window_mode(
            WindowMode::default()
                .dimensions(game::ANCHO as f32, game::ALTO as f32)
                .resizable(true),
        )
        .add_resource_path(directorio_recursos())
        .build()?;

    let juego = game::Juego::nuevo(&mut ctx, argumentos.nivel, argumentos.semilla)?;
    event::run(ctx, bucle_eventos, juego)
}

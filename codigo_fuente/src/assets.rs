//! Carga segura de recursos y gestión de los que viven toda la partida.
//!
//! Ningún recurso opcional detiene el juego: si falta una imagen, una fuente
//! o no hay dispositivo de audio, se informa por `stderr` y se sigue con un
//! sustituto (color plano, fuente integrada de ggez o silencio).
//!
//! Los efectos de sonido se sintetizan en memoria al arrancar (como hacía
//! `_crear_sonido` en la versión Pygame), así que no dependen de archivos.
//! Aquí vive también el progreso guardado (nivel, récord, historia
//! completada), que se escribe en el directorio de datos del usuario.

use crate::player::Sonido;
use ggez::audio::{SoundData, SoundSource, Source};
use ggez::graphics::{FontData, Image, PxScale, Text, TextFragment};
use ggez::{Context, GameResult};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use std::collections::HashMap;
use std::f32::consts::TAU;
use std::io::{Read, Write};

/// Rutas dentro de `assets/` (el directorio de recursos de ggez).
pub mod rutas {
    pub const FUENTE_PRINCIPAL: &str = "/fonts/principal.ttf";
    pub const FONDO_MENU: &str = "/sprites/image.gif";
    pub const FONDO_MENU_VICTORIA: &str = "/sprites/image29.gif";
    pub const MUSICA_BAILE: &str = "/audio/baile_morado.mp3";
    pub const PROGRESO: &str = "/progreso.txt";
}

const NOMBRE_FUENTE: &str = "principal";
const FRECUENCIA_MUESTREO: u32 = 44_100;

/// Todos los recursos cargados al inicio.
pub struct Recursos {
    fuente: Option<&'static str>,
    pub fondo_menu: Option<Image>,
    pub fondo_menu_victoria: Option<Image>,
    pub retrato_carboncillo: Option<Image>,
    pub imagenes_evento: HashMap<u32, Image>,
    efectos: HashMap<Sonido, (SoundData, f32)>,
    musica_baile: Option<Source>,
    audio_disponible: bool,
    pub volumen_efectos: f32,
    pub volumen_musica: f32,
}

impl Recursos {
    pub fn cargar(ctx: &mut Context) -> Self {
        let fuente = cargar_fuente(ctx);
        let fondo_menu = cargar_imagen(ctx, rutas::FONDO_MENU);
        let fondo_menu_victoria = cargar_imagen(ctx, rutas::FONDO_MENU_VICTORIA);
        let retrato_carboncillo = cargar_imagen(
            ctx,
            "/sprites/Me-enamore-del-carboncillo-_design-_desocupe-_dibujo.jpg",
        );
        let imagenes_evento = [1, 2, 3, 4, 5, 6, 7, 8, 9, 12, 13, 14, 15, 18, 20, 21, 22, 23, 24, 25, 26,
        ]
            .into_iter()
            .filter_map(|id| {
                let ruta = format!("/sprites/image{id}.gif");
                cargar_imagen(ctx, &ruta).map(|imagen| (id, imagen))
            })
            .collect();

        // Semilla fija: el "ruido" de los efectos suena igual en cada partida.
        let mut rng = StdRng::seed_from_u64(0x5A71);
        let mut efectos = HashMap::new();
        //            sonido                 frecuencia  duración  final   ruido  volumen base
        let tabla: [(Sonido, f32, f32, f32, f32, f32); 7] = [
            (Sonido::Salto, 380.0, 0.14, 720.0, 0.0, 0.30),
            (Sonido::Paso, 140.0, 0.05, 90.0, 0.7, 0.22),
            (Sonido::Aterrizaje, 150.0, 0.10, 55.0, 0.35, 0.35),
            (Sonido::DobleSalto, 620.0, 0.16, 1100.0, 0.0, 0.30),
            (Sonido::Dash, 900.0, 0.12, 260.0, 0.45, 0.32),
            (Sonido::Grunido, 92.0, 0.38, 58.0, 0.45, 0.45),
            (Sonido::Rugido, 70.0, 0.85, 38.0, 0.6, 0.5),
        ];
        for (sonido, frecuencia, duracion, final_, ruido, volumen) in tabla {
            let wav = sintetizar_wav(&mut rng, frecuencia, duracion, final_, ruido);
            efectos.insert(sonido, (SoundData::from_bytes(&wav), volumen));
        }

        // Si no hay dispositivo de audio, crear una fuente falla: se juega mudo.
        let prueba = efectos.get(&Sonido::Paso).map(|(datos, _)| Source::from_data(ctx, datos.clone()));
        let audio_disponible = matches!(prueba, Some(Ok(_)));
        if !audio_disponible {
            eprintln!("[recursos] audio no disponible: el juego seguirá sin sonido");
        }
        let musica_baile = if audio_disponible {
            match Source::new(ctx, rutas::MUSICA_BAILE) {
                Ok(fuente) => Some(fuente),
                Err(error) => {
                    eprintln!("[recursos] no se pudo cargar {}: {error}", rutas::MUSICA_BAILE);
                    None
                }
            }
        } else {
            None
        };

        Self {
            fuente,
            fondo_menu,
            fondo_menu_victoria,
            retrato_carboncillo,
            imagenes_evento,
            efectos,
            musica_baile,
            audio_disponible,
            volumen_efectos: 0.8,
            volumen_musica: 0.8,
        }
    }

    /// Texto con la fuente del juego (o la integrada de ggez si no hay).
    pub fn texto(&self, contenido: impl Into<String>, tamano: f32) -> Text {
        let mut fragmento = TextFragment::new(contenido).scale(PxScale::from(tamano));
        if let Some(nombre) = self.fuente {
            fragmento = fragmento.font(nombre);
        }
        Text::new(fragmento)
    }

    pub fn imagen_evento(&self, id: u32) -> Option<&Image> {
        self.imagenes_evento.get(&id)
    }

    /// Reproduce un efecto sin bloquear (varios pueden sonar a la vez).
    pub fn reproducir(&self, ctx: &mut Context, sonido: Sonido) {
        if !self.audio_disponible || self.volumen_efectos <= 0.0 {
            return;
        }
        if let Some((datos, volumen)) = self.efectos.get(&sonido) {
            if let Ok(mut fuente) = Source::from_data(ctx, datos.clone()) {
                fuente.set_volume(volumen * self.volumen_efectos);
                let _ = fuente.play_detached(ctx);
            }
        }
    }

    /// Huevo de pascua del modo infinito: el baile del personaje morado.
    pub fn iniciar_baile(&mut self, ctx: &mut Context) {
        let volumen = self.volumen_musica;
        if let Some(musica) = self.musica_baile.as_mut() {
            if !musica.playing() {
                musica.set_volume(volumen);
                let _ = musica.play(ctx);
            }
        }
    }

    pub fn actualizar_volumen_musica(&mut self) {
        if let Some(musica) = self.musica_baile.as_mut() {
            musica.set_volume(self.volumen_musica);
        }
    }

    pub fn detener_baile(&mut self, ctx: &mut Context) {
        if let Some(musica) = self.musica_baile.as_mut() {
            if musica.playing() {
                let _ = musica.stop(ctx);
            }
        }
    }
}

fn cargar_fuente(ctx: &mut Context) -> Option<&'static str> {
    if !ctx.fs.exists(rutas::FUENTE_PRINCIPAL) {
        return None;
    }
    match FontData::from_path(ctx, rutas::FUENTE_PRINCIPAL) {
        Ok(datos) => {
            ctx.gfx.add_font(NOMBRE_FUENTE, datos);
            Some(NOMBRE_FUENTE)
        }
        Err(error) => {
            eprintln!("[recursos] fuente inválida {}: {error}", rutas::FUENTE_PRINCIPAL);
            None
        }
    }
}

fn cargar_imagen(ctx: &mut Context, ruta: &str) -> Option<Image> {
    match Image::from_path(ctx, ruta) {
        Ok(imagen) => Some(imagen),
        Err(error) => {
            eprintln!("[recursos] no se pudo cargar {ruta}: {error}");
            None
        }
    }
}

/// Genera un WAV PCM de 16 bits mono: tono con barrido de frecuencia,
/// mezcla de ruido opcional, ataque corto (sin "clic") y caída lineal.
fn sintetizar_wav(rng: &mut impl Rng, frecuencia: f32, duracion: f32, frecuencia_final: f32, ruido: f32,
) -> Vec<u8> {
    let cantidad = ((FRECUENCIA_MUESTREO as f32 * duracion) as usize).max(1);
    let ataque = ((FRECUENCIA_MUESTREO as f32 * 0.004) as usize).max(1);
    let mut muestras = Vec::with_capacity(cantidad);
    let mut fase = 0.0_f32;
    for indice in 0..cantidad {
        let t = indice as f32 / cantidad as f32;
        let envolvente = (1.0 - t) * (indice as f32 / ataque as f32).min(1.0);
        let freq = frecuencia + (frecuencia_final - frecuencia) * t;
        fase = (fase + TAU * freq / FRECUENCIA_MUESTREO as f32) % TAU;
        let onda = fase.sin() * (1.0 - ruido) + rng.gen_range(-1.0..=1.0) * ruido;
        muestras.push((32767.0 * envolvente * onda) as i16);
    }

    let bytes_datos = (muestras.len() * 2) as u32;
    let mut wav = Vec::with_capacity(44 + bytes_datos as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + bytes_datos).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes()); // tamaño del bloque fmt
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1u16.to_le_bytes()); // mono
    wav.extend_from_slice(&FRECUENCIA_MUESTREO.to_le_bytes());
    wav.extend_from_slice(&(FRECUENCIA_MUESTREO * 2).to_le_bytes()); // bytes por segundo
    wav.extend_from_slice(&2u16.to_le_bytes()); // alineación de bloque
    wav.extend_from_slice(&16u16.to_le_bytes()); // bits por muestra
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&bytes_datos.to_le_bytes());
    for muestra in muestras {
        wav.extend_from_slice(&muestra.to_le_bytes());
    }
    wav
}

// ---------------------------------------------------------------------------
// Progreso guardado
// ---------------------------------------------------------------------------

/// Progreso persistente entre sesiones (formato `clave=valor`, legible).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Progreso {
    pub nivel_guardado: u32,
    pub juego_completado: bool,
    pub mejor_puntaje_infinito: u64,
}

impl Default for Progreso {
    fn default() -> Self {
        Self { nivel_guardado: 1, juego_completado: false, mejor_puntaje_infinito: 0,
        }
    }
}

impl Progreso {
    /// Lee el progreso; ante cualquier error devuelve los valores iniciales.
    pub fn cargar(ctx: &Context) -> Self {
        let mut contenido = String::new();
        let leido = ctx
            .fs
            .open(rutas::PROGRESO)
            .ok()
            .and_then(|mut archivo| archivo.read_to_string(&mut contenido).ok());
        if leido.is_none() {
            return Self::default();
        }
        Self::desde_texto(&contenido)
    }

    pub fn desde_texto(contenido: &str) -> Self {
        let mut progreso = Self::default();
        for linea in contenido.lines() {
            let Some((clave, valor)) = linea.split_once('=') else { continue;
            };
            let valor = valor.trim();
            match clave.trim() {
                "nivel_guardado" => progreso.nivel_guardado = valor.parse().unwrap_or(1).max(1),
                "juego_completado" => progreso.juego_completado = valor == "true",
                "mejor_puntaje_infinito" => {
                    progreso.mejor_puntaje_infinito = valor.parse().unwrap_or(0)
                }
                _ => {}
            }
        }
        progreso
    }

    pub fn a_texto(&self) -> String {
        format!(
            "nivel_guardado={}\njuego_completado={}\nmejor_puntaje_infinito={}\n",
            self.nivel_guardado, self.juego_completado, self.mejor_puntaje_infinito
        )
    }

    pub fn guardar(&self, ctx: &Context) -> GameResult {
        let mut archivo = ctx.fs.create(rutas::PROGRESO)?;
        archivo.write_all(self.a_texto().as_bytes())?;
        Ok(())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn progreso_ida_y_vuelta() {
        let progreso = Progreso { nivel_guardado: 17, juego_completado: true, mejor_puntaje_infinito: 4200,
        };
        assert_eq!(Progreso::desde_texto(&progreso.a_texto()), progreso);
    }

    #[test]
    fn progreso_corrupto_usa_valores_iniciales() {
        let progreso = Progreso::desde_texto("nivel_guardado=abc\nbasura\n");
        assert_eq!(progreso, Progreso::default());
    }

    #[test]
    fn wav_tiene_cabecera_valida() {
        let mut rng = StdRng::seed_from_u64(1);
        let wav = sintetizar_wav(&mut rng, 440.0, 0.1, 440.0, 0.0);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(wav.len(), 44 + 4410 * 2);
    }
}

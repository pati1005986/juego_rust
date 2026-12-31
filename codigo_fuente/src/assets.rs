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
use ggez::graphics::{FontData, Image, ImageFormat, PxScale, Text, TextFragment};
use ggez::{Context, GameResult};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use std::collections::HashMap;
use std::f32::consts::TAU;
use std::io::{Cursor, Read, Write};

include!("../../assets/fx/gui_sounds.rs");
use gui_sounds::EfectoGui;
include!("../../assets/fx/animations_sounds.rs");

#[derive(Debug)]
struct FotogramaGif {
    imagen: Image,
    duracion_ms: u64,
}

#[derive(Debug)]
pub struct GifAnimado {
    fotogramas: Vec<FotogramaGif>,
    duracion_total_ms: u64,
}

impl GifAnimado {
    pub fn fotograma(&self, ahora_ms: f64) -> &Image {
        &self.fotogramas[indice_fotograma(
            self.fotogramas.iter().map(|fotograma| fotograma.duracion_ms),
            ahora_ms,
            self.duracion_total_ms,
        )]
        .imagen
    }
}

/// Rutas dentro de `assets/` (el directorio de recursos de ggez).
pub mod rutas {
    pub const FUENTE_PRINCIPAL: &str = "/fonts/principal.ttf";
    pub const FONDO_MENU: &str = "/sprites/image.gif";
    pub const FONDO_MENU_VICTORIA: &str = "/sprites/image29.gif";
    pub const PROGRESO: &str = "/progreso.txt";
}

const NOMBRE_FUENTE: &str = "principal";
const FRECUENCIA_MUESTREO: u32 = 44_100;

/// Todos los recursos cargados al inicio.
pub struct Recursos {
    fuente: Option<&'static str>,
    pub fondo_menu: Option<GifAnimado>,
    pub fondo_menu_victoria: Option<GifAnimado>,
    pub imagenes_evento: HashMap<u32, GifAnimado>,
    efectos: HashMap<Sonido, (SoundData, f32)>,
    efectos_gui: HashMap<EfectoGui, (SoundData, f32)>,
    efectos_animacion: HashMap<EfectoAnimacion, SoundData>,
    fuente_final_mensaje: Option<Source>,
    musica_baile: Option<Source>,
    pub volumen_efectos: f32,
    pub volumen_musica: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EfectoAnimacion {
    Intro,
    Cansancio,
    TransicionHistoria,
    TransicionInfinito,
    Caleidoscopio,
    FinalMensaje,
    FinalEmbestida,
}

impl Recursos {
    pub fn cargar(ctx: &mut Context) -> Self {
        let fuente = cargar_fuente(ctx);
        let fondo_menu = cargar_gif(ctx, rutas::FONDO_MENU);
        let fondo_menu_victoria = cargar_gif(ctx, rutas::FONDO_MENU_VICTORIA);
        let imagenes_evento = [1, 2, 3, 4, 5, 6, 7, 8, 9, 12, 13, 14, 15, 16, 18, 20, 21, 22, 23, 24, 25, 26,
        ]
            .into_iter()
            .filter_map(|id| {
                let ruta = format!("/sprites/image{id}.gif");
                cargar_gif(ctx, &ruta).map(|imagen| (id, imagen))
            })
            .collect();

        // Semilla fija: el "ruido" de los efectos suena igual en cada partida.
        let mut rng = StdRng::seed_from_u64(0x5A71);
        let mut efectos = HashMap::new();
        //            sonido                 frecuencia  duración  final   ruido  volumen base
        let tabla: [(Sonido, f32, f32, f32, f32, f32); 11] = [
            (Sonido::Salto, 380.0, 0.14, 720.0, 0.0, 0.30),
            (Sonido::Paso, 140.0, 0.05, 90.0, 0.7, 0.22),
            (Sonido::Aterrizaje, 150.0, 0.10, 55.0, 0.35, 0.35),
            (Sonido::DobleSalto, 620.0, 0.16, 1100.0, 0.0, 0.30),
            (Sonido::Dash, 900.0, 0.12, 260.0, 0.45, 0.32),
            (Sonido::Grunido, 92.0, 0.38, 58.0, 0.45, 0.45),
            (Sonido::Rugido, 70.0, 0.85, 38.0, 0.6, 0.5),
            (Sonido::Transicion, 220.0, 0.28, 780.0, 0.08, 0.28),
            (Sonido::GameOver, 180.0, 0.9, 60.0, 0.2, 0.45),
            (Sonido::Flashback, 560.0, 0.34, 180.0, 0.05, 0.22),
            (Sonido::Victoria, 440.0, 0.65, 880.0, 0.02, 0.24),
        ];
        for (sonido, frecuencia, duracion, final_, ruido, volumen) in tabla {
            let wav = sintetizar_wav(&mut rng, frecuencia, duracion, final_, ruido);
            efectos.insert(sonido, (SoundData::from_bytes(&wav), volumen));
        }
        let mut efectos_gui = HashMap::new();
        for efecto in [
            EfectoGui::Navegar,
            EfectoGui::Cambiar,
            EfectoGui::Confirmar,
            EfectoGui::Volver,
        ] {
            let wav = gui_sounds::sintetizar_wav(&mut rng, efecto);
            efectos_gui.insert(efecto, (SoundData::from_bytes(&wav), 1.0));
        }
        let mut efectos_animacion = HashMap::new();
        for (efecto, wav) in [
            (EfectoAnimacion::Intro, intro()),
            (EfectoAnimacion::Cansancio, cansancio()),
            (EfectoAnimacion::TransicionHistoria, transicion(false)),
            (EfectoAnimacion::TransicionInfinito, transicion(true)),
            (EfectoAnimacion::Caleidoscopio, caleidoscopio()),
            (EfectoAnimacion::FinalMensaje, final_mensaje()),
            (EfectoAnimacion::FinalEmbestida, final_embestida()),
        ] {
            efectos_animacion.insert(efecto, SoundData::from_bytes(&wav));
        }

        // Si no hay dispositivo de audio, crear una fuente falla: se juega mudo.
        let prueba = efectos
            .get(&Sonido::Paso)
            .map(|(datos, _)| Source::from_data(ctx, datos.clone()));
        let audio_disponible = match prueba {
            Some(Ok(_)) => true,
            Some(Err(error)) => {
                eprintln!("[recursos] audio no disponible: {error}");
                false
            }
            None => {
                eprintln!("[recursos] no se encontró el efecto de prueba de audio");
                false
            }
        };
        if !audio_disponible {
            eprintln!("[recursos] audio no disponible: el juego seguirá sin sonido");
        }
        let musica_baile = if audio_disponible {
            match Source::from_data(
                ctx,
                SoundData::from_bytes(include_bytes!("../assets/audio/baile_morado.mp3")),
            ) {
                Ok(fuente) => Some(fuente),
                Err(error) => {
                    eprintln!("[recursos] no se pudo cargar la música integrada: {error}");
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
            imagenes_evento,
            efectos,
            efectos_gui,
            efectos_animacion,
            fuente_final_mensaje: None,
            musica_baile,
            volumen_efectos: 0.8,
            volumen_musica: 0.8,
        }
    }

    /// Texto con la fuente del juego (o la integrada de ggez si no hay).
    pub fn texto(&self, contenido: impl Into<String>, tamano: f32) -> Text {
            let contenido = crate::localizacion::traducir(&contenido.into());
        let escala = PxScale::from(tamano);
        let Some(nombre) = self.fuente else {
                return Text::new(TextFragment::new(contenido).scale(escala));
        };
        let mut texto = Text::default();
            for (es_trama, tramo) in separar_tramas(&contenido) {
            let fragmento = TextFragment::new(tramo).scale(escala);
            texto.add(if es_trama {
                fragmento
            } else {
                fragmento.font(nombre)
            });
        }
        texto
    }

    pub fn imagen_evento(&self, id: u32, ahora_ms: f64) -> Option<&Image> {
        self.imagenes_evento
            .get(&id)
            .map(|animacion| animacion.fotograma(ahora_ms))
    }

    /// Reproduce un efecto sin bloquear (varios pueden sonar a la vez).
    pub fn reproducir(&self, ctx: &mut Context, sonido: Sonido) {
        if self.volumen_efectos <= 0.0 {
            return;
        }

        if let Some((datos, volumen)) = self.efectos.get(&sonido) {
            match Source::from_data(ctx, datos.clone()) {
                Ok(mut fuente) => {
                    fuente.set_volume(volumen * self.volumen_efectos);
                    let _ = fuente.play_detached(ctx);
                }
                Err(error) => eprintln!(
                    "[recursos] no se pudo reproducir el efecto {:?}: {error}",
                    sonido
                ),
            }
        }

    }

    /// Reproduce un efecto de interfaz sin bloquear.
    pub fn reproducir_gui(&self, ctx: &mut Context, efecto: EfectoGui) {
        if self.volumen_efectos <= 0.0 {
            return;
        }
        if let Some((datos, volumen)) = self.efectos_gui.get(&efecto) {
            match Source::from_data(ctx, datos.clone()) {
                Ok(mut fuente) => {
                    fuente.set_volume(volumen * self.volumen_efectos);
                    let _ = fuente.play_detached(ctx);
                }
                Err(error) => eprintln!(
                    "[recursos] no se pudo reproducir el efecto GUI {:?}: {error}",
                    efecto
                ),
            }
        }

    }

    /// Reproduce una pista completa de animación desde su segundo 0.
    pub fn reproducir_animacion(
        &mut self,
        ctx: &mut Context,
        efecto: EfectoAnimacion,
    ) {
        if self.volumen_efectos <= 0.0 {
            return;
        }
        let Some(datos) = self.efectos_animacion.get(&efecto) else {
            return;
        };
        match Source::from_data(ctx, datos.clone()) {
            Ok(mut fuente) => {
                fuente.set_volume(self.volumen_efectos);
                if efecto == EfectoAnimacion::FinalMensaje {
                    let _ = fuente.play(ctx);
                    self.fuente_final_mensaje = Some(fuente);
                } else {
                    let _ = fuente.play_detached(ctx);
                }
            }
            Err(error) => eprintln!(
                "[recursos] no se pudo reproducir la animación {:?}: {error}",
                efecto
            ),
        }
    }

    pub fn detener_animacion(&mut self, ctx: &mut Context, efecto: EfectoAnimacion) {
        if efecto == EfectoAnimacion::FinalMensaje {
            if let Some(fuente) = self.fuente_final_mensaje.as_mut() {
                let _ = fuente.stop(ctx);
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

/// Separa los bloques `▒` y `▓` de los flashbacks del resto del texto: la
/// fuente pixel no los incluye y se dibujan con la integrada de ggez.
fn separar_tramas(contenido: &str) -> Vec<(bool, String)> {
    let mut tramos: Vec<(bool, String)> = Vec::new();
    for caracter in contenido.chars() {
        let es_trama = matches!(caracter, '▒' | '▓');
        match tramos.last_mut() {
            Some((tipo, tramo)) if *tipo == es_trama => tramo.push(caracter),
            _ => tramos.push((es_trama, caracter.to_string())),
        }
    }
    tramos
}

/// Usa `principal.ttf` si está disponible; si no, ggez usa su fuente integrada.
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

fn cargar_gif(ctx: &mut Context, ruta: &str) -> Option<GifAnimado> {
    let mut datos = match ctx.fs.open(ruta) {
        Ok(mut archivo) => {
            let mut bytes = Vec::new();
            if archivo.read_to_end(&mut bytes).is_ok() {
                Some(bytes)
            } else {
                None
            }
        }
        Err(_) => None,
    };
    if datos.is_none() {
        datos = gif_integrado(ruta).map(|bytes| bytes.to_vec());
    }
    let datos = datos?;
    let decoder = match image::codecs::gif::GifDecoder::new(Cursor::new(datos)) {
        Ok(decoder) => decoder,
        Err(error) => {
            eprintln!("[recursos] GIF externo inválido {ruta}: {error}; probando integrado");
            let integrado = gif_integrado(ruta)?;
            image::codecs::gif::GifDecoder::new(Cursor::new(integrado.to_vec())).ok()?
        }
    };
    let frames = match image::AnimationDecoder::into_frames(decoder).collect_frames() {
        Ok(frames) if !frames.is_empty() => frames,
        Ok(_) => {
            eprintln!("[recursos] GIF sin fotogramas: {ruta}");
            return None;
        }
        Err(error) => {
            eprintln!("[recursos] no se pudieron decodificar los fotogramas de {ruta}: {error}");
            return None;
        }
    };

    let mut fotogramas = Vec::with_capacity(frames.len());
    let mut duracion_total_ms = 0_u64;
    for frame in frames {
        let (numerador, denominador) = frame.delay().numer_denom_ms();
        let duracion_ms = if denominador == 0 {
            100
        } else {
            ((numerador as u64 + denominador as u64 / 2) / denominador as u64).max(10)
        };
        let buffer = frame.into_buffer();
        let (ancho, alto) = buffer.dimensions();
        let imagen = Image::from_pixels(
            ctx,
            buffer.as_raw(),
            ImageFormat::Rgba8UnormSrgb,
            ancho,
            alto,
        );
        duracion_total_ms = duracion_total_ms.saturating_add(duracion_ms);
        fotogramas.push(FotogramaGif {
            imagen,
            duracion_ms,
        });
    }

    Some(GifAnimado {
        fotogramas,
        duracion_total_ms: duracion_total_ms.max(1),
    })
}

fn gif_integrado(ruta: &str) -> Option<&'static [u8]> {
    match ruta {
        "/sprites/image.gif" => Some(include_bytes!("../assets/sprites/image.gif")),
        "/sprites/image29.gif" => Some(include_bytes!("../assets/sprites/image29.gif")),
        "/sprites/image1.gif" => Some(include_bytes!("../assets/sprites/image1.gif")),
        "/sprites/image2.gif" => Some(include_bytes!("../assets/sprites/image2.gif")),
        "/sprites/image3.gif" => Some(include_bytes!("../assets/sprites/image3.gif")),
        "/sprites/image4.gif" => Some(include_bytes!("../assets/sprites/image4.gif")),
        "/sprites/image5.gif" => Some(include_bytes!("../assets/sprites/image5.gif")),
        "/sprites/image6.gif" => Some(include_bytes!("../assets/sprites/image6.gif")),
        "/sprites/image7.gif" => Some(include_bytes!("../assets/sprites/image7.gif")),
        "/sprites/image8.gif" => Some(include_bytes!("../assets/sprites/image8.gif")),
        "/sprites/image9.gif" => Some(include_bytes!("../assets/sprites/image9.gif")),
        "/sprites/image12.gif" => Some(include_bytes!("../assets/sprites/image12.gif")),
        "/sprites/image13.gif" => Some(include_bytes!("../assets/sprites/image13.gif")),
        "/sprites/image14.gif" => Some(include_bytes!("../assets/sprites/image14.gif")),
        "/sprites/image15.gif" => Some(include_bytes!("../assets/sprites/image15.gif")),
        "/sprites/image16.gif" => Some(include_bytes!("../assets/sprites/image16.gif")),
        "/sprites/image18.gif" => Some(include_bytes!("../assets/sprites/image18.gif")),
        "/sprites/image20.gif" => Some(include_bytes!("../assets/sprites/image20.gif")),
        "/sprites/image21.gif" => Some(include_bytes!("../assets/sprites/image21.gif")),
        "/sprites/image22.gif" => Some(include_bytes!("../assets/sprites/image22.gif")),
        "/sprites/image23.gif" => Some(include_bytes!("../assets/sprites/image23.gif")),
        "/sprites/image24.gif" => Some(include_bytes!("../assets/sprites/image24.gif")),
        "/sprites/image25.gif" => Some(include_bytes!("../assets/sprites/image25.gif")),
        "/sprites/image26.gif" => Some(include_bytes!("../assets/sprites/image26.gif")),
        _ => {
            eprintln!("[recursos] GIF no integrado: {ruta}");
            None
        }
    }
}

fn indice_fotograma(
    duraciones_ms: impl IntoIterator<Item = u64>,
    ahora_ms: f64,
    duracion_total_ms: u64,
) -> usize {
    let tiempo = ahora_ms.max(0.0) as u64 % duracion_total_ms.max(1);
    let mut transcurrido = 0_u64;
    let mut ultimo_indice = 0;
    for (indice, duracion) in duraciones_ms.into_iter().enumerate() {
        ultimo_indice = indice;
        transcurrido = transcurrido.saturating_add(duracion.max(1));
        if tiempo < transcurrido {
            return indice;
        }
    }
    ultimo_indice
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
    fn fotogramas_respetan_duracion_y_reinician_el_bucle() {
        let duraciones = [100, 250, 50];
        assert_eq!(indice_fotograma(duraciones, 0.0, 400), 0);
        assert_eq!(indice_fotograma(duraciones, 99.0, 400), 0);
        assert_eq!(indice_fotograma(duraciones, 100.0, 400), 1);
        assert_eq!(indice_fotograma(duraciones, 349.0, 400), 1);
        assert_eq!(indice_fotograma(duraciones, 350.0, 400), 2);
        assert_eq!(indice_fotograma(duraciones, 400.0, 400), 0);
        assert_eq!(indice_fotograma(duraciones, 450.0, 400), 0);
    }

    #[test]
    fn tiempo_negativo_se_clampa_al_primer_fotograma() {
        assert_eq!(indice_fotograma([100, 100], -10.0, 200), 0);
    }

    #[test]
    fn gifs_de_menu_y_evento_tienen_multiples_fotogramas() {
        for ruta in [
            "assets/sprites/image.gif",
            "assets/sprites/image29.gif",
            "assets/sprites/image6.gif",
        ] {
            let archivo = std::fs::File::open(ruta).expect("debe existir el GIF de prueba");
            let decoder =
                image::codecs::gif::GifDecoder::new(archivo).expect("el GIF debe ser válido");
            let frames = image::AnimationDecoder::into_frames(decoder)
                .collect_frames()
                .expect("deben poder decodificarse sus fotogramas");
            assert!(frames.len() > 1, "{ruta} debe ser animado");
        }
    }

    #[test]
    fn las_tramas_se_separan_del_texto() {
        assert_eq!(
            separar_tramas("ñu▓ a"),
            [
                (false, "ñu".to_string()),
                (true, "▓".to_string()),
                (false, " a".to_string()),
            ]
        );
        assert!(separar_tramas("").is_empty());
    }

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

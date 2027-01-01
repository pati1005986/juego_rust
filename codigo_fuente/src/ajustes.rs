use ggez::conf::{FullscreenType, WindowMode};
use ggez::glam::Vec2;
use ggez::graphics::{
    self, Canvas, Color, DrawMode, DrawParam, Mesh, MeshBuilder, TextAlign,
};
use ggez::{Context, GameResult};
use crate::localizacion::{establecer_idioma, Idioma};

const RESOLUCIONES: [(u32, u32); 4] = [(800, 600), (1024, 768), (1280, 720), (1920, 1080)];
const VOLUMENES: [f32; 11] = [0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0];
const ESCALAS_UI: [f32; 5] = [0.8, 0.9, 1.0, 1.1, 1.2];
const CALIDADES: [&str; 3] = ["BAJA", "MEDIA", "ALTA"];
const PSICODELIAS: [&str; 3] = ["NO", "SUAVE", "COMPLETA"];
const CANTIDAD_OPCIONES: usize = 8;
// Filas del panel (coordenadas lógicas, antes de aplicar la escala de UI).
const Y_PRIMERA_FILA: f32 = 116.0;
const PASO_FILA: f32 = 47.0;
const ALTO_FILA: f32 = 39.0;
/// Por debajo de 21, la C y la O de la fuente se confunden.
const TAMANO_FILA: f32 = 22.0;
// Columna de valores: fija, para que las flechas no bailen al cambiarlos.
const X_FLECHA_IZQUIERDA: f32 = 460.0;
const X_FLECHA_DERECHA: f32 = 672.0;
const X_VALOR: f32 = (X_FLECHA_IZQUIERDA + X_FLECHA_DERECHA) / 2.0;
const X_BARRA: f32 = 480.0;
const ANCHO_BARRA: f32 = 116.0;
const X_PORCENTAJE: f32 = 658.0;

#[derive(Debug, Clone)]
pub struct Ajustes {
    resolucion: usize,
    volumen_interfaz: usize,
    volumen_musica: usize,
    calidad_grafica: usize,
    psicodelia: usize,
    escala_ui: usize,
    idioma: Idioma,
    seleccion: usize,
}

impl Default for Ajustes {
    fn default() -> Self {
        Self {
            resolucion: 0,
            volumen_interfaz: 8,
            volumen_musica: 8,
            calidad_grafica: 1,
            psicodelia: 2,
            escala_ui: 2,
            idioma: Idioma::Espanol,
            seleccion: 0,
        }
    }
}

impl Ajustes {
    pub fn cargar() -> Self {
        let Ok(exe) = std::env::current_exe() else {
            return Self::default();
        };
        let Some(parent) = exe.parent() else {
            return Self::default();
        };
        let ruta = parent.join("ajustes.txt");
        let contenido = match std::fs::read_to_string(&ruta) {
            Ok(texto) => texto,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let ajustes = Self::default();
                if let Err(error_guardado) =
                    std::fs::write(&ruta, ajustes.a_texto().as_bytes())
                {
                    eprintln!("[ajustes] no se pudo crear {ruta:?}: {error_guardado}");
                } else {
                    eprintln!("[ajustes] creado {ruta:?} con valores por defecto");
                }
                establecer_idioma(ajustes.idioma);
                return ajustes;
            }
            Err(error) => {
                eprintln!("[ajustes] no se pudo leer {ruta:?}: {error}");
                return Self::default();
            }
        };

        let mut ajustes = Self::default();
        for linea in contenido.lines() {
            let Some((clave, valor)) = linea.split_once('=') else {
                continue;
            };
            let Ok(valor) = valor.trim().parse::<usize>() else {
                continue;
            };
            match clave.trim() {
                "resolucion" => ajustes.resolucion = valor.min(RESOLUCIONES.len() - 1),
                "volumen_interfaz" => ajustes.volumen_interfaz = valor.min(VOLUMENES.len() - 1),
                "volumen_musica" => ajustes.volumen_musica = valor.min(VOLUMENES.len() - 1),
                "calidad_grafica" => ajustes.calidad_grafica = valor.min(CALIDADES.len() - 1),
                "psicodelia" => ajustes.psicodelia = valor.min(PSICODELIAS.len() - 1),
                "escala_ui" => ajustes.escala_ui = valor.min(ESCALAS_UI.len() - 1),
                "idioma" => ajustes.idioma = Idioma::desde_id(valor),
                _ => {}
            }
        }
        establecer_idioma(ajustes.idioma);
        ajustes
    }

    pub fn guardar(&self) -> GameResult {
        let exe = std::env::current_exe()?;
        let parent = exe.parent().ok_or_else(|| {
            ggez::GameError::ResourceLoadError("no se pudo localizar la carpeta del ejecutable".to_string())
        })?;
        std::fs::write(parent.join("ajustes.txt"), self.a_texto().as_bytes())?;
        establecer_idioma(self.idioma);
        Ok(())
    }

    fn a_texto(&self) -> String {
        format!(
            "resolucion={}\nvolumen_interfaz={}\nvolumen_musica={}\ncalidad_grafica={}\npsicodelia={}\nescala_ui={}\nidioma={}\n",
            self.resolucion,
            self.volumen_interfaz,
            self.volumen_musica,
            self.calidad_grafica,
            self.psicodelia,
            self.escala_ui,
            self.idioma.id()
        )
    }

    pub fn modo_ventana(&self, pantalla_completa: bool) -> WindowMode {
        let (ancho, alto) = RESOLUCIONES[self.resolucion];
        WindowMode::default()
            .dimensions(ancho as f32, alto as f32)
            .resizable(true)
            .fullscreen_type(if pantalla_completa {
                FullscreenType::Desktop
            } else {
                FullscreenType::Windowed
            })
    }

    pub fn volumen_interfaz(&self) -> f32 {
        VOLUMENES[self.volumen_interfaz]
    }

    pub fn volumen_musica(&self) -> f32 {
        VOLUMENES[self.volumen_musica]
    }

    pub fn escala_ui(&self) -> f32 {
        ESCALAS_UI[self.escala_ui]
    }

    pub fn calidad_grafica(&self) -> CalidadGrafica {
        match self.calidad_grafica {
            0 => CalidadGrafica::Baja,
            1 => CalidadGrafica::Media,
            _ => CalidadGrafica::Alta,
        }
    }

    pub fn bandas_fondo(&self) -> usize {
        [8, 32, 64][self.calidad_grafica]
    }

    pub fn particulas_fondo(&self) -> usize {
        [4, 12, 36][self.calidad_grafica]
    }

    pub fn factor_particulas_efecto(&self) -> f32 {
        [0.5, 1.0, 1.5][self.calidad_grafica]
    }

    pub fn usar_crt(&self) -> bool {
        self.calidad_grafica != 0
    }

    /// Fuerza de los efectos psicodélicos (0 a 1); solo con gráficos altos.
    pub fn intensidad_psicodelia(&self) -> f32 {
        if self.calidad_grafica() == CalidadGrafica::Alta {
            [0.0, 0.5, 1.0][self.psicodelia]
        } else {
            0.0
        }
    }

    pub fn escala_dibujo_fondo(&self) -> f32 {
        match self.calidad_grafica() {
            CalidadGrafica::Baja => 0.25,
            CalidadGrafica::Media => 0.5,
            CalidadGrafica::Alta => 1.0,
        }
    }

    pub fn escala_presentacion_fondo(&self) -> f32 {
        match self.calidad_grafica() {
            CalidadGrafica::Baja => 4.0,
            CalidadGrafica::Media => 2.0,
            CalidadGrafica::Alta => 1.0,
        }
    }

    pub fn escala_presentacion_transicion(&self) -> f32 {
        self.escala_presentacion_fondo()
    }

    pub fn mover_seleccion(&mut self, direccion: isize) {
        self.seleccion =
            (self.seleccion as isize + direccion).rem_euclid(CANTIDAD_OPCIONES as isize) as usize;
    }

    pub fn seleccion_es_resolucion(&self) -> bool {
        self.seleccion == 0
    }

    pub fn es_opcion_volver(&self) -> bool {
        self.seleccion == CANTIDAD_OPCIONES - 1
    }

    pub fn ajustar(&mut self, direccion: isize) -> bool {
        let antes = self.valor_seleccionado();
        match self.seleccion {
            0 => {
                self.resolucion = (self.resolucion as isize + direccion)
                    .rem_euclid(RESOLUCIONES.len() as isize)
                    as usize
            }
            1 => {
                self.volumen_interfaz = (self.volumen_interfaz as isize + direccion)
                    .clamp(0, VOLUMENES.len() as isize - 1)
                    as usize
            }
            2 => {
                self.volumen_musica = (self.volumen_musica as isize + direccion)
                    .clamp(0, VOLUMENES.len() as isize - 1)
                    as usize
            }
            3 => {
                self.calidad_grafica = (self.calidad_grafica as isize + direccion)
                    .rem_euclid(CALIDADES.len() as isize)
                    as usize
            }
            // Con otra calidad no tendría efecto: la fila queda bloqueada.
            4 if self.calidad_grafica() == CalidadGrafica::Alta => {
                self.psicodelia = (self.psicodelia as isize + direccion)
                    .rem_euclid(PSICODELIAS.len() as isize)
                    as usize
            }
            5 => {
                self.escala_ui = (self.escala_ui as isize + direccion)
                    .rem_euclid(ESCALAS_UI.len() as isize) as usize
            }
            6 => {
                self.idioma = self.idioma.siguiente();
                establecer_idioma(self.idioma);
            }
            _ => {}
        }
        antes != self.valor_seleccionado()
    }

    fn valor_seleccionado(&self) -> usize {
        match self.seleccion {
            0 => self.resolucion,
            1 => self.volumen_interfaz,
            2 => self.volumen_musica,
            3 => self.calidad_grafica,
            4 => self.psicodelia,
            5 => self.escala_ui,
            6 => self.idioma.id(),
            _ => 0,
        }
    }

    fn etiqueta_valor(&self, opcion: usize) -> String {
        match opcion {
            0 => {
                let (ancho, alto) = RESOLUCIONES[self.resolucion];
                format!("{ancho} x {alto}")
            }
            1 => format!("{}%", (self.volumen_interfaz() * 100.0).round() as u32),
            2 => format!("{}%", (self.volumen_musica() * 100.0).round() as u32),
            3 => CALIDADES[self.calidad_grafica].to_string(),
            4 if self.calidad_grafica() == CalidadGrafica::Alta => {
                PSICODELIAS[self.psicodelia].to_string()
            }
            4 => "SOLO EN ALTA".to_string(),
            5 => format!("{}%", (self.escala_ui() * 100.0).round() as u32),
            6 => match self.idioma {
                Idioma::Espanol => "ESPAÑOL".to_string(),
                Idioma::Ingles => "ENGLISH".to_string(),
            },
            _ => String::new(),
        }
    }

    /// Si la opción elegida puede cambiar en esa dirección.
    fn puede_ajustar(&self, direccion: isize) -> bool {
        let volumen_cambia = |volumen: usize| {
            (0..VOLUMENES.len() as isize).contains(&(volumen as isize + direccion))
        };
        match self.seleccion {
            1 => volumen_cambia(self.volumen_interfaz),
            2 => volumen_cambia(self.volumen_musica),
            4 => self.calidad_grafica() == CalidadGrafica::Alta,
            _ => !self.es_opcion_volver(),
        }
    }

    /// Nivel de 0 a 1 de las opciones que se muestran como barra.
    fn nivel_barra(&self, opcion: usize) -> Option<f32> {
        match opcion {
            1 => Some(self.volumen_interfaz()),
            2 => Some(self.volumen_musica()),
            _ => None,
        }
    }

    pub fn dibujar(
        &self,
        ctx: &mut Context,
        escena: &mut Canvas,
        lienzo: &mut Canvas,
        recursos: &crate::assets::Recursos,
        tiempo: f32,
        estilo: &crate::estilo_ui::EstiloUi,
        entrada: f32,
    ) -> GameResult {
        let escala = self.escala_ui();
        // El panel entero sube desde debajo de la pantalla.
        let caida = Vec2::new(0.0, ((1.0 - entrada) * 200.0).round() * 3.0);
        let mut fondo = MeshBuilder::new();
        fondo.rectangle(
            DrawMode::fill(),
            graphics::Rect::new(0.0, 0.0, 800.0, 600.0),
            Color::from_rgba(12, 7, 24, 166),
        )?;
        escena.draw(&Mesh::from_data(ctx, fondo.build()), DrawParam::new());

        let mut fondo = MeshBuilder::new();
        crate::interfaz::agregar_panel_plataforma(
            &mut fondo,
            escalar_rect(graphics::Rect::new(70.0, 54.0, 660.0, 492.0), escala),
            estilo.relleno_hud(),
            estilo,
            tiempo,
            0.0,
            false,
        )?;

        for opcion in 0..CANTIDAD_OPCIONES {
            let rect = escalar_rect(
                graphics::Rect::new(
                    108.0,
                    Y_PRIMERA_FILA + opcion as f32 * PASO_FILA,
                    584.0,
                    ALTO_FILA,
                ),
                escala,
            );
            let color = estilo.relleno(opcion == self.seleccion);
            crate::interfaz::agregar_panel_plataforma(
                &mut fondo,
                rect,
                color,
                estilo,
                tiempo,
                opcion as f32 * 0.37,
                opcion == self.seleccion,
            )?;
            let centro = Y_PRIMERA_FILA + ALTO_FILA / 2.0 + opcion as f32 * PASO_FILA;
            if let Some(nivel) = self.nivel_barra(opcion) {
                let barra = graphics::Rect::new(X_BARRA, centro - 5.0, ANCHO_BARRA, 10.0);
                let tinta = if opcion == self.seleccion {
                    estilo.destacado()
                } else {
                    estilo.listo()
                };
                crate::interfaz::agregar_barra(&mut fondo, escalar_rect(barra, escala), nivel, tinta)?;
            }
            if opcion == self.seleccion && !self.es_opcion_volver() {
                for (x, direccion) in [(X_FLECHA_IZQUIERDA, -1), (X_FLECHA_DERECHA, 1)] {
                    let tinta = if self.puede_ajustar(direccion) {
                        estilo.destacado()
                    } else {
                        Color::from_rgb(92, 84, 104)
                    };
                    crate::interfaz::agregar_flecha(
                        &mut fondo,
                        escalar_punto(Vec2::new(x, centro), escala),
                        2.0 * escala,
                        direccion > 0,
                        tinta,
                    )?;
                }
            }
        }
        lienzo.draw(&Mesh::from_data(ctx, fondo.build()), DrawParam::new().dest(caida));

        // Posiciones y tamaños sin escalar, como los del resto del panel.
        let mut escribir = |contenido: &str, x, y, tamano, color, alineacion, ancho| {
            crate::interfaz::dibujar_linea(
                ctx,
                lienzo,
                recursos,
                contenido,
                crate::interfaz::Linea {
                    pos: escalar_punto(Vec2::new(x, y), escala) + caida,
                    tamano: tamano * escala,
                    color,
                    alineacion,
                    ancho: ancho * escala,
                    alto: 48.0 * escala,
                },
            )
        };
        escribir("AJUSTES", 400.0, 78.0, 34.0, estilo.destacado(), TextAlign::Middle, 520.0)?;
        let etiquetas = [
            "RESOLUCIÓN",
            "VOLUMEN INTERFAZ",
            "VOLUMEN MUSICA",
            "GRÁFICOS",
            "PSICODELIA",
            "TAMAÑO UI",
            "IDIOMA",
            "VOLVER",
        ];
        for (opcion, etiqueta) in etiquetas.iter().enumerate() {
            // Centro vertical de la fila; los textos se anclan a sus bordes internos.
            let y = Y_PRIMERA_FILA + ALTO_FILA / 2.0 + opcion as f32 * PASO_FILA;
            let color = if opcion == self.seleccion {
                Color::WHITE
            } else {
                estilo.texto()
            };
            if opcion == CANTIDAD_OPCIONES - 1 {
                // No tiene valor: se centra como un botón.
                escribir(etiqueta, 400.0, y, TAMANO_FILA, color, TextAlign::Middle, 540.0)?;
                continue;
            }
            escribir(etiqueta, 132.0, y, TAMANO_FILA, color, TextAlign::Begin, 300.0)?;
            let color = if opcion == self.seleccion {
                estilo.destacado()
            } else {
                estilo.listo()
            };
            let valor = self.etiqueta_valor(opcion);
            if self.nivel_barra(opcion).is_some() {
                escribir(&valor, X_PORCENTAJE, y, TAMANO_FILA, color, TextAlign::End, 56.0)?;
            } else {
                escribir(&valor, X_VALOR, y, TAMANO_FILA, color, TextAlign::Middle, 186.0)?;
            }
        }
        escribir(
            "FLECHAS: NAVEGAR / CAMBIAR     ENTER: CAMBIAR     ESC: VOLVER",
            400.0,
            512.0,
            21.0,
            crate::physics::mezclar(estilo.texto(), Color::BLACK, 0.18),
            TextAlign::Middle,
            620.0,
        )
    }
}

fn escalar_rect(rect: graphics::Rect, escala: f32) -> graphics::Rect {
    graphics::Rect::new(
        400.0 + (rect.x - 400.0) * escala,
        300.0 + (rect.y - 300.0) * escala,
        rect.w * escala,
        rect.h * escala,
    )
}

fn escalar_punto(punto: Vec2, escala: f32) -> Vec2 {
    Vec2::new(
        400.0 + (punto.x - 400.0) * escala,
        300.0 + (punto.y - 300.0) * escala,
    )
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn resolucion_cicla_entre_opciones() {
        let mut ajustes = Ajustes::default();
        assert!(ajustes.ajustar(-1));
        assert_eq!(ajustes.etiqueta_valor(0), "1920 x 1080");
    }

    #[test]
    fn volumen_interfaz_se_limita_al_rango_valido() {
        let mut ajustes = Ajustes::default();
        ajustes.mover_seleccion(1);
        for _ in 0..8 {
            assert!(ajustes.ajustar(-1));
        }
        assert_eq!(ajustes.etiqueta_valor(1), "0%");
        assert!(!ajustes.ajustar(-1));
    }

    #[test]
    fn calidad_grafica_cambia_el_detalle_del_fondo() {
        let mut ajustes = Ajustes::default();
        ajustes.mover_seleccion(3);
        assert_eq!(ajustes.bandas_fondo(), 32);
        assert!(ajustes.ajustar(-1));
        assert_eq!(ajustes.bandas_fondo(), 8);
        assert!(ajustes.ajustar(1));
        assert_eq!(ajustes.bandas_fondo(), 32);
        assert!(ajustes.ajustar(1));
        assert_eq!(ajustes.bandas_fondo(), 64);
        assert_eq!(ajustes.particulas_fondo(), 36);
    }

    #[test]
    fn la_psicodelia_solo_actua_con_graficos_altos() {
        let mut ajustes = Ajustes::default();
        ajustes.mover_seleccion(4);
        assert_eq!(ajustes.intensidad_psicodelia(), 0.0);
        assert!(!ajustes.ajustar(1));
        assert_eq!(ajustes.etiqueta_valor(4), "SOLO EN ALTA");

        ajustes.mover_seleccion(-1);
        assert!(ajustes.ajustar(1));
        assert_eq!(ajustes.intensidad_psicodelia(), 1.0);
        ajustes.mover_seleccion(1);
        assert!(ajustes.ajustar(1));
        assert_eq!(ajustes.etiqueta_valor(4), "NO");
        assert_eq!(ajustes.intensidad_psicodelia(), 0.0);
    }

    #[test]
    fn las_flechas_coinciden_con_lo_que_se_puede_cambiar() {
        // El idioma se omite: cambiarlo altera el de todo el programa.
        for calidad in 0..CALIDADES.len() {
            for volumen in [0, 5, VOLUMENES.len() - 1] {
                for seleccion in (0..CANTIDAD_OPCIONES).filter(|s| *s != 6) {
                    for direccion in [-1, 1] {
                        let mut ajustes = Ajustes {
                            calidad_grafica: calidad,
                            volumen_interfaz: volumen,
                            volumen_musica: volumen,
                            seleccion,
                            ..Ajustes::default()
                        };
                        let previsto = ajustes.puede_ajustar(direccion);
                        assert_eq!(previsto, ajustes.ajustar(direccion), "opción {seleccion}");
                    }
                }
            }
        }
    }

    #[test]
    fn idioma_cicla_entre_espanol_e_ingles() {
        let mut ajustes = Ajustes::default();
        ajustes.mover_seleccion(6);
        assert!(ajustes.ajustar(1));
        assert_eq!(ajustes.idioma, Idioma::Ingles);
        assert!(ajustes.ajustar(1));
        assert_eq!(ajustes.idioma, Idioma::Espanol);
    }

    #[test]
    fn ajustes_por_defecto_tienen_texto_completo() {
        let texto = Ajustes::default().a_texto();
        assert!(texto.contains("resolucion=0"));
        assert!(texto.contains("calidad_grafica=1"));
        assert!(texto.contains("idioma=0"));
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalidadGrafica {
    Baja,
    Media,
    Alta,
}


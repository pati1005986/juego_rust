//! Animación del storyboard: genera fotogramas RGB y los envía a ffmpeg.
use canvas::{Camara, Lienzo, ESCALA, H, W};
use ggez::graphics::{Canvas, DrawParam, Image, ImageFormat};
use ggez::{Context, GameResult};

const FPS: usize = 60;
pub const DURACION_S: f32 = 18.0;

#[derive(Debug, Clone, Copy, Default)]
pub struct AnimacionCansancio {
    tiempo: f32,
}

impl AnimacionCansancio {
    pub fn actualizar(&mut self, dt: f32) {
        self.tiempo = (self.tiempo + dt.max(0.0)).min(DURACION_S);
    }

    pub fn terminada(&self) -> bool {
        self.tiempo >= DURACION_S
    }

    pub fn dibujar(&self, ctx: &mut Context, lienzo: &mut Canvas) -> GameResult {
        const DURACIONES: [f32; 6] = [3.0, 2.5, 3.0, 2.5, 3.5, 3.5];
        const ROTULOS: [(&str, i32, i32, f32); 6] = [
            ("¡GLUP!", 5, 126, 0.45),
            ("¡¿QUÉ?!", 4, 126, 0.08),
            ("¡PLAF!", 5, 126, 0.39),
            ("...", 9, 92, 0.35),
            ("SNIF", 7, 114, 0.30),
            ("UFF...", 5, 118, 0.66),
        ];
        let mut inicio = 0.0_f32;
        let mut indice = DURACIONES.len() - 1;
        let mut toma_t = 1.0_f32;

        for (i, duracion) in DURACIONES.iter().enumerate() {
            if self.tiempo < inicio + duracion {
                indice = i;
                toma_t = ((self.tiempo - inicio) / duracion).clamp(0.0, 1.0);
                break;
            }
            inicio += duracion;
        }

        let datos = [
            (
                (896.0_f32, 760.0_f32),
                (1.0_f32, 1.07_f32),
                0.0_f32,
                escenas::vineta1 as fn(&mut Lienzo, f32),
            ),
            ((828.0, 760.0), (1.14, 1.02), 16.0, escenas::vineta2),
            ((880.0, 780.0), (1.0, 1.04), 0.0, escenas::vineta3),
            ((800.0, 900.0), (0.95, 1.2), 0.0, escenas::vineta4),
            ((810.0, 915.0), (1.12, 1.25), 0.0, escenas::vineta5),
            ((830.0, 880.0), (1.0, 1.08), 0.0, escenas::vineta6),
        ];
        let ((ancho_toma, alto_toma), (zoom_inicio, zoom_fin), sacudida, dibujar) = datos[indice];
        let segundos = DURACIONES[indice];
        let seg = (toma_t * segundos).max(0.0);
        let (texto, grande, altura, cuando) = ROTULOS[indice];
        let base = (W as f32 / ancho_toma).min(H as f32 / alto_toma);
        let entrada = 0.45 * (-seg * 11.0).exp() * (seg * 26.0).cos();
        let zoom = (zoom_inicio + (zoom_fin - zoom_inicio) * toma_t) * (1.0 + entrada);
        let desde = seg - cuando * segundos;
        let mut golpe = 30.0 * (-seg * 9.0).exp() + sacudida * (-seg * 3.0).exp();
        if desde >= 0.0 {
            golpe += 34.0 * (-desde * 8.0).exp();
        }
        let fotograma = (self.tiempo * FPS as f32) as i32;
        let cam = Camara {
            escala: base * zoom,
            centro: (
                ancho_toma / 2.0 + golpe * (seg * 65.0).sin(),
                alto_toma / 2.0 + golpe * (seg * 93.0).cos(),
            ),
            temblor: (fotograma * 12 / FPS as i32) as i32,
        };
        let mut pintura = Lienzo::new(cam);
        dibujar(&mut pintura, toma_t);

        pintura.fondo(
            &escenas::siluetas(indice, toma_t),
            fotograma * 20 / FPS as i32,
        );
        let impacto = desde >= 0.0 && desde < 0.6;
        if seg < 0.5 || impacto {
            pintura.velocidad(fotograma * 15 / FPS as i32, 46);
        }
        if desde >= 0.0 {
            let tam = grande + (grande as f32 * (-desde * 14.0).exp()).round() as i32;
            let vibra = (3.0 * (-desde * 5.0).exp() * (desde * 80.0).sin()) as i32;
            pintura.rotulo(texto, W as i32 / 2 + vibra, altura, tam);
        }
        let mut rgb = pintura.a_rgb(0.0);
        if indice == 2 && desde >= 0.0 && desde < 0.05 {
            rgb.iter_mut().for_each(|c| *c = 245 - (*c).min(245));
        }
        let rgb = televisor(&rgb, fotograma as usize);
        let mut rgba = Vec::with_capacity(rgb.len() / 3 * 4);
        for color in rgb.chunks_exact(3) {
            rgba.extend_from_slice(&[color[0], color[1], color[2], 255]);
        }
        let imagen = Image::from_pixels(
            ctx,
            &rgba,
            ImageFormat::Rgba8UnormSrgb,
            (W * ESCALA) as u32,
            (H * ESCALA) as u32,
        );
        let escala_cubrir = (crate::game::ANCHO as f32 / (W * ESCALA) as f32)
            .max(crate::game::ALTO as f32 / (H * ESCALA) as f32);
        let ancho_imagen = (W * ESCALA) as f32 * escala_cubrir;
        let alto_imagen = (H * ESCALA) as f32 * escala_cubrir;
        lienzo.draw(
            &imagen,
            DrawParam::new()
                .dest([
                    (crate::game::ANCHO as f32 - ancho_imagen) * 0.5,
                    (crate::game::ALTO as f32 - alto_imagen) * 0.5,
                ])
                .scale([escala_cubrir, escala_cubrir]),
        );
        Ok(())
    }
}

/// Amplía los píxeles y añade el aspecto de televisor viejo:
/// líneas de barrido y una banda de luz que baja por la pantalla.
fn televisor(imagen: &[u8], cuadro: usize) -> Vec<u8> {
    let (ancho, alto) = (W * ESCALA, H * ESCALA);
    let banda = (cuadro * 5) % (alto + 200);
    let mut out = Vec::with_capacity(ancho * alto * 3);
    for y in 0..alto {
        let barrido = if y % ESCALA == ESCALA - 1 { 0.72 } else { 1.0 };
        let distancia = (y as f32 + 100.0 - banda as f32).abs();
        let luz = barrido * (1.0 + 0.06 * (1.0 - distancia / 100.0).max(0.0));
        for x in 0..ancho {
            let i = (y / ESCALA * W + x / ESCALA) * 3;
            for c in 0..3 {
                out.push((imagen[i + c] as f32 * luz).min(255.0) as u8);
            }
        }
    }
    out
}

/// Lienzo monocromo: se dibuja "tinta" (0 = papel, 1 = sepia oscuro).
mod canvas {
    pub const W: usize = 192;
    pub const H: usize = 168;
    /// Cada píxel lógico se amplía a un bloque de ESCALA x ESCALA.
    pub const ESCALA: usize = 5;
    pub type P = (f32, f32);

    /// Pseudoazar determinista en [0,1): los puntos no "bailan" entre fotogramas.
    pub fn hash(a: i32, b: i32, c: i32) -> f32 {
        let mut h = (a as u32).wrapping_mul(374761393)
            ^ (b as u32).wrapping_mul(668265263)
            ^ (c as u32).wrapping_mul(2246822519);
        h = (h ^ (h >> 13)).wrapping_mul(1274126177);
        ((h ^ (h >> 16)) & 0xffffff) as f32 / 16777216.0
    }

    /// Letras de 5x7 para las onomatopeyas.
    fn letra(c: char) -> [u8; 7] {
        match c {
            'A' => [14, 17, 17, 31, 17, 17, 17],
            'E' => [31, 16, 16, 30, 16, 16, 31],
            'É' => [2, 4, 31, 16, 30, 16, 31],
            'F' => [31, 16, 16, 30, 16, 16, 16],
            'G' => [14, 17, 16, 23, 17, 17, 14],
            'I' => [31, 4, 4, 4, 4, 4, 31],
            'L' => [16, 16, 16, 16, 16, 16, 31],
            'N' => [17, 25, 21, 19, 17, 17, 17],
            'P' => [30, 17, 17, 30, 16, 16, 16],
            'Q' => [14, 17, 17, 17, 21, 18, 13],
            'S' => [15, 16, 16, 14, 1, 1, 30],
            'U' => [17, 17, 17, 17, 17, 17, 14],
            '!' => [4, 4, 4, 4, 4, 0, 4],
            '¡' => [4, 0, 4, 4, 4, 4, 4],
            '?' => [14, 17, 1, 2, 4, 0, 4],
            '¿' => [4, 0, 4, 8, 16, 17, 14],
            '.' => [0, 0, 0, 0, 0, 12, 12],
            _ => [0; 7],
        }
    }

    #[derive(Clone, Copy)]
    pub struct Camara {
        pub escala: f32,
        pub centro: P,    // punto de la viñeta que queda en el centro de la pantalla
        pub temblor: i32, // cambia cada pocos fotogramas ("line boil")
    }

    pub struct Lienzo {
        pub tinta: Vec<f32>,
        pub cam: Camara,
    }

    impl Lienzo {
        pub fn new(cam: Camara) -> Self {
            Lienzo {
                tinta: vec![0.0; W * H],
                cam,
            }
        }

        fn pantalla(&self, p: P) -> P {
            let c = self.cam;
            (
                (p.0 - c.centro.0) * c.escala + W as f32 / 2.0,
                (p.1 - c.centro.1) * c.escala + H as f32 / 2.0,
            )
        }

        /// Disco de borde duro: sin suavizado, o el píxel se pinta o no.
        fn disco(&mut self, c: P, r: f32, v: f32) {
            let r = r.max(0.55);
            for y in (c.1 - r).floor() as i32..=(c.1 + r).ceil() as i32 {
                for x in (c.0 - r).floor() as i32..=(c.0 + r).ceil() as i32 {
                    if x < 0 || y < 0 || x >= W as i32 || y >= H as i32 {
                        continue;
                    }
                    let (dx, dy) = (x as f32 + 0.5 - c.0, y as f32 + 0.5 - c.1);
                    if dx * dx + dy * dy <= r * r {
                        let t = &mut self.tinta[y as usize * W + x as usize];
                        *t = t.max(v);
                    }
                }
            }
        }

        /// Trazo de lápiz: curva Catmull-Rom con puntas afinadas y grano.
        pub fn trazo(&mut self, pts: &[P], grosor: f32, tono: f32) {
            if pts.len() < 2 {
                return;
            }
            let id = (pts[0].0 * 7.0 + pts[1].1 * 13.0) as i32;
            let q: Vec<P> = pts
                .iter()
                .enumerate()
                .map(|(i, &p)| {
                    let s = self.pantalla(p);
                    let j = |k| (hash(id + i as i32, self.cam.temblor, k) - 0.5) * 0.7;
                    (s.0 + j(1), s.1 + j(2))
                })
                .collect();
            let n = q.len();
            let cerrado = pts[0] == pts[n - 1];
            let gr = grosor * self.cam.escala;
            for i in 0..n - 1 {
                let p0 = if i > 0 {
                    q[i - 1]
                } else if cerrado {
                    q[n - 2]
                } else {
                    q[0]
                };
                let (p1, p2) = (q[i], q[i + 1]);
                let p3 = if i + 2 < n {
                    q[i + 2]
                } else if cerrado {
                    q[1]
                } else {
                    q[n - 1]
                };
                let largo = ((p2.0 - p1.0).powi(2) + (p2.1 - p1.1).powi(2)).sqrt();
                let pasos = (largo / 0.4).ceil().max(1.0) as usize;
                for k in 0..=pasos {
                    let t = k as f32 / pasos as f32;
                    let f = |a: f32, b: f32, c: f32, d: f32| {
                        0.5 * (2.0 * b
                            + (c - a) * t
                            + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t
                            + (3.0 * b - a - 3.0 * c + d) * t * t * t)
                    };
                    let u = (i as f32 + t) / (n - 1) as f32;
                    let punta = if cerrado {
                        1.0
                    } else {
                        0.45 + 0.55 * (u * 3.14159).sin().max(0.0).sqrt()
                    };
                    let c = (f(p0.0, p1.0, p2.0, p3.0), f(p0.1, p1.1, p2.1, p3.1));
                    self.disco(c, gr * punta * 0.5, tono);
                }
            }
        }

        fn dentro(pol: &[P], p: P) -> bool {
            let mut d = false;
            let mut j = pol.len() - 1;
            for i in 0..pol.len() {
                let (a, b) = (pol[i], pol[j]);
                if (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0
                {
                    d = !d;
                }
                j = i;
            }
            d
        }

        fn caja(pol: &[P]) -> (f32, f32, f32, f32) {
            pol.iter()
                .fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |b, p| {
                    (b.0.min(p.0), b.1.min(p.1), b.2.max(p.0), b.3.max(p.1))
                })
        }

        /// Borra a color papel (para que una forma tape lo que hay detrás).
        pub fn tapar(&mut self, pol: &[P]) {
            let s: Vec<P> = pol.iter().map(|&p| self.pantalla(p)).collect();
            let b = Self::caja(&s);
            for y in b.1.max(0.0) as usize..(b.3.max(0.0) as usize).min(H) {
                for x in b.0.max(0.0) as usize..(b.2.max(0.0) as usize).min(W) {
                    if Self::dentro(&s, (x as f32, y as f32)) {
                        self.tinta[y * W + x] = 0.0;
                    }
                }
            }
        }

        /// Sombra pixelada: tramado ordenado (Bayer 4x4) con degradado de densidad.
        pub fn puntillismo(&mut self, pol: &[P], desde: P, hasta: P, d0: f32, d1: f32) {
            const BAYER: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
            let s: Vec<P> = pol.iter().map(|&p| self.pantalla(p)).collect();
            let (a, z) = (self.pantalla(desde), self.pantalla(hasta));
            let v = (z.0 - a.0, z.1 - a.1);
            let l2 = (v.0 * v.0 + v.1 * v.1).max(1.0);
            let b = Self::caja(&s);
            for y in b.1.max(0.0) as usize..(b.3.max(0.0).ceil() as usize).min(H) {
                for x in b.0.max(0.0) as usize..(b.2.max(0.0).ceil() as usize).min(W) {
                    let p = (x as f32 + 0.5, y as f32 + 0.5);
                    let t = (((p.0 - a.0) * v.0 + (p.1 - a.1) * v.1) / l2).clamp(0.0, 1.0);
                    let umbral = (BAYER[(y % 4) * 4 + x % 4] as f32 + 0.5) / 16.0;
                    if d0 + (d1 - d0) * t > umbral && Self::dentro(&s, p) {
                        self.tinta[y * W + x] = 1.0;
                    }
                }
            }
        }

        /// Todo lo que quede fuera de las siluetas pasa a negro con grano animado.
        /// Alrededor de cada figura queda un borde claro, como una calcomanía.
        pub fn fondo(&mut self, siluetas: &[Vec<P>], semilla: i32) {
            let pols: Vec<Vec<P>> = siluetas
                .iter()
                .map(|s| s.iter().map(|&p| self.pantalla(p)).collect())
                .collect();
            let dentro: Vec<bool> = (0..W * H)
                .map(|i| {
                    let p = ((i % W) as f32 + 0.5, (i / W) as f32 + 0.5);
                    pols.iter().any(|s| Self::dentro(s, p))
                })
                .collect();
            for y in 0..H as i32 {
                for x in 0..W as i32 {
                    let i = y as usize * W + x as usize;
                    if dentro[i] {
                        continue;
                    }
                    let borde = (-2..=2).any(|dy| {
                        (-2..=2).any(|dx| {
                            let (a, b) = (x + dx, y + dy);
                            a >= 0
                                && b >= 0
                                && a < W as i32
                                && b < H as i32
                                && dentro[b as usize * W + a as usize]
                        })
                    });
                    self.tinta[i] = if borde {
                        0.0
                    } else if hash(x, y, semilla) < 0.16 {
                        2.5 // mota de grano
                    } else {
                        2.0 // negro
                    };
                }
            }
        }

        /// Rótulo de cómic en píxeles, centrado en (cx, cy) de la pantalla.
        pub fn rotulo(&mut self, texto: &str, cx: i32, cy: i32, tam: i32) {
            let texto = crate::localizacion::traducir(texto);
            let letras = texto.chars().count() as i32;
            let ancho = letras * 6 * tam - tam;
            let alto = tam * 8 / 5; // letras estiradas en vertical
            let mut puntos = Vec::new();
            for (n, ch) in texto.chars().enumerate() {
                // salto alterno y arco para que la palabra "explote"
                let medio = (n as f32 - (letras - 1) as f32 / 2.0) / letras as f32;
                let salto = if n % 2 == 0 { -3 } else { 3 } + (medio * medio * 40.0) as i32;
                for (fila, bits) in letra(ch).iter().enumerate() {
                    for col in 0..5 {
                        if bits & (16 >> col) != 0 {
                            for k in 0..tam * alto {
                                puntos.push((
                                    cx - ancho / 2 + (n as i32 * 6 + col) * tam + k % tam,
                                    cy - 7 * alto / 2 + fila as i32 * alto + k / tam + salto,
                                ));
                            }
                        }
                    }
                }
            }
            // contorno claro, contorno oscuro y relleno claro
            for (radio, valor) in [(4i32, 0.0f32), (3, 1.0), (0, 0.0)] {
                for &(px, py) in &puntos {
                    for y in py - radio..=py + radio {
                        for x in px - radio..=px + radio {
                            if x >= 0 && y >= 0 && x < W as i32 && y < H as i32 {
                                self.tinta[y as usize * W + x as usize] = valor;
                            }
                        }
                    }
                }
            }
        }

        /// Líneas de velocidad desde los bordes hacia el centro.
        pub fn velocidad(&mut self, semilla: i32, cantidad: i32) {
            for i in 0..cantidad {
                let a = (i as f32 + hash(i, semilla, 3)) / cantidad as f32 * std::f32::consts::TAU;
                let desde = 72.0 + 30.0 * hash(i, semilla, 4);
                let mut r = desde;
                while r < 140.0 {
                    let x = (W as f32 / 2.0 + a.cos() * r) as i32;
                    let y = (H as f32 / 2.0 + a.sin() * r) as i32;
                    if x >= 0 && y >= 0 && x < W as i32 && y < H as i32 {
                        let t = &mut self.tinta[y as usize * W + x as usize];
                        // solo sobre el negro, para no tapar la figura
                        if *t >= 2.0 {
                            *t = 0.0;
                        }
                    }
                    r += 0.6;
                }
            }
        }

        /// Paleta fija de tres sepias: sin grano ni degradados.
        pub fn a_rgb(&self, disolver: f32) -> Vec<u8> {
            const PAPEL: [u8; 3] = [232, 209, 166];
            const MEDIO: [u8; 3] = [150, 110, 70];
            const OSCURO: [u8; 3] = [48, 26, 12];
            let mut out = Vec::with_capacity(W * H * 3);
            for y in 0..H {
                for x in 0..W {
                    let visible = hash(x as i32 / 3, y as i32 / 3, 77) >= disolver;
                    let t = if visible { self.tinta[y * W + x] } else { 0.0 };
                    let color = if t >= 2.5 {
                        [78, 58, 40]
                    } else if t >= 2.0 {
                        [13, 8, 4]
                    } else if t >= 0.7 {
                        OSCURO
                    } else if t >= 0.35 {
                        MEDIO
                    } else {
                        PAPEL
                    };
                    out.extend_from_slice(&color);
                }
            }
            out
        }
    }
}

/// Las seis viñetas, calcadas en las coordenadas de cada recorte del storyboard.
mod escenas {
    use crate::cansancio::canvas::{Lienzo, P};

    fn suave(t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    fn mover(p: &[P], dx: f32, dy: f32) -> Vec<P> {
        p.iter().map(|q| (q.0 + dx, q.1 + dy)).collect()
    }

    fn elipse(cx: f32, cy: f32, rx: f32, ry: f32) -> Vec<P> {
        (0..=24)
            .map(|i| {
                let a = i as f32 / 24.0 * std::f32::consts::TAU;
                (cx + rx * a.cos(), cy + ry * a.sin())
            })
            .collect()
    }

    fn lineas(l: &mut Lienzo, s: &[&[P]], g: f32) {
        for t in s {
            l.trazo(t, g, 0.93);
        }
    }

    /// Rayado paralelo: n líneas desde `a`, separadas por `paso`, cada una con vector `v`.
    fn rayado(l: &mut Lienzo, a: P, paso: P, v: P, n: usize) {
        for i in 0..n {
            let p = (a.0 + paso.0 * i as f32, a.1 + paso.1 * i as f32);
            l.trazo(&[p, (p.0 + v.0, p.1 + v.1)], 4.0, 0.75);
        }
    }

    fn sombra(l: &mut Lienzo, pol: &[P], de: P, a: P) {
        l.puntillismo(pol, de, a, 0.85, 0.08);
    }

    /// Contorno de cada figura: fuera de él va el fondo negro.
    pub fn siluetas(n: usize, t: f32) -> Vec<Vec<P>> {
        match n {
            0 => vec![vec![
                (15., 140.),
                (80., 45.),
                (200., -10.),
                (620., -10.),
                (735., 30.),
                (815., 125.),
                (870., 185.),
                (875., 310.),
                (845., 405.),
                (785., 425.),
                (805., 520.),
                (785., 640.),
                (705., 730.),
                (610., 800.),
                (240., 800.),
                (135., 715.),
                (55., 605.),
                (12., 470.),
            ]],
            1 => vec![vec![
                (70., -10.),
                (640., -10.),
                (725., 110.),
                (750., 360.),
                (690., 560.),
                (610., 710.),
                (500., 790.),
                (230., 790.),
                (80., 690.),
                (5., 480.),
                (0., 160.),
            ]],
            2 => vec![
                vec![
                    (110., 40.),
                    (330., 15.),
                    (500., -10.),
                    (650., 0.),
                    (740., 80.),
                    (760., 260.),
                    (740., 430.),
                    (690., 570.),
                    (640., 800.),
                    (400., 800.),
                    (380., 500.),
                    (120., 300.),
                    (100., 150.),
                ],
                mover(
                    &[
                        (165., 800.),
                        (150., 640.),
                        (100., 520.),
                        (70., 370.),
                        (75., 200.),
                        (100., 150.),
                        (185., 100.),
                        (290., 112.),
                        (385., 112.),
                        (430., 150.),
                        (390., 240.),
                        (440., 400.),
                        (530., 325.),
                        (575., 390.),
                        (550., 470.),
                        (505., 575.),
                        (435., 640.),
                        (420., 800.),
                    ],
                    0.0,
                    golpe_mano(t),
                ),
            ],
            3 => {
                // estallido de cómic alrededor de la silueta
                let pulso = (t * 40.0).sin() * 14.0;
                vec![(0..28)
                    .map(|i| {
                        let a = i as f32 / 28.0 * std::f32::consts::TAU;
                        let r = if i % 2 == 0 { 250.0 + pulso } else { 175.0 };
                        (390.0 + a.cos() * r, 455.0 + a.sin() * r * 1.4)
                    })
                    .collect()]
            }
            4 => vec![
                vec![
                    (105., 505.),
                    (180., 430.),
                    (300., 368.),
                    (420., 350.),
                    (550., 420.),
                    (655., 466.),
                    (615., 478.),
                    (690., 750.),
                    (575., 752.),
                    (595., 930.),
                    (250., 930.),
                    (232., 782.),
                    (82., 782.),
                    (105., 505.),
                ],
                vec![
                    (200., 150.),
                    (462., 114.),
                    (468., 128.),
                    (462., 334.),
                    (240., 372.),
                    (228., 360.),
                ],
            ],
            _ => vec![vec![
                (85., 20.),
                (230., -15.),
                (560., -15.),
                (735., 60.),
                (765., 250.),
                (750., 450.),
                (695., 650.),
                (600., 810.),
                (480., 900.),
                (330., 900.),
                (215., 800.),
                (105., 620.),
                (65., 420.),
                (70., 150.),
            ]],
        }
    }

    /// La mano espera fuera de cuadro y golpea acelerando.
    fn golpe_mano(t: f32) -> f32 {
        let k = ((t - 0.25) * 7.0).clamp(0.0, 1.0);
        (1.0 - k * k * k) * 700.0
    }

    /// Sonrisa nerviosa.
    pub fn vineta1(l: &mut Lienzo, t: f32) {
        let tic = if t > 0.45 {
            (t * 95.0).sin() * 3.0
        } else {
            0.0
        };
        let mira = suave((t - 0.55) * 8.0) * 22.0;
        sombra(
            l,
            &[
                (120., 125.),
                (275., 100.),
                (300., 160.),
                (215., 158.),
                (125., 180.),
            ],
            (200., 110.),
            (190., 185.),
        );
        sombra(
            l,
            &[
                (255., 155.),
                (300., 160.),
                (350., 250.),
                (345., 340.),
                (305., 400.),
                (265., 330.),
                (298., 240.),
            ],
            (275., 230.),
            (360., 300.),
        );
        sombra(
            l,
            &[(500., 90.), (625., 100.), (610., 150.), (520., 165.)],
            (560., 90.),
            (560., 170.),
        );
        sombra(
            l,
            &[(180., 400.), (265., 362.), (285., 415.), (200., 445.)],
            (230., 370.),
            (235., 450.),
        );
        sombra(
            l,
            &[(480., 345.), (550., 365.), (550., 405.), (505., 415.)],
            (500., 350.),
            (530., 420.),
        );
        sombra(
            l,
            &[(340., 465.), (450., 455.), (435., 495.), (360., 500.)],
            (395., 460.),
            (395., 505.),
        );
        sombra(
            l,
            &[(372., 662.), (495., 660.), (455., 700.), (390., 708.)],
            (430., 660.),
            (430., 712.),
        );
        sombra(
            l,
            &[
                (10., 480.),
                (45., 480.),
                (120., 650.),
                (270., 745.),
                (10., 750.),
            ],
            (20., 720.),
            (150., 560.),
        );
        sombra(
            l,
            &[
                (790., 480.),
                (865., 330.),
                (865., 745.),
                (600., 745.),
                (700., 650.),
                (760., 600.),
            ],
            (860., 720.),
            (740., 520.),
        );
        lineas(
            l,
            &[
                &[(40., 130.), (80., 70.), (150., 25.), (250., 8.)],
                &[
                    (650., 14.),
                    (715., 50.),
                    (765., 100.),
                    (790., 150.),
                    (792., 230.),
                    (775., 330.),
                    (775., 420.),
                ],
                &[
                    (788., 150.),
                    (840., 175.),
                    (858., 240.),
                    (850., 330.),
                    (835., 390.),
                    (780., 405.),
                ],
                &[(805., 270.), (803., 225.), (830., 218.)],
                &[(806., 250.), (820., 246.)],
                &[(775., 485.), (765., 560.), (752., 635.)],
                &[(815., 495.), (798., 545.), (793., 605.)],
                &[
                    (45., 482.),
                    (95., 590.),
                    (150., 680.),
                    (230., 730.),
                    (300., 752.),
                ],
                &[(10., 600.), (40., 680.), (75., 730.)],
                &[(590., 748.), (650., 690.), (695., 650.)],
                &[(675., 690.), (678., 728.)],
                &[(752., 660.), (705., 725.)],
            ],
            4.5,
        );
        lineas(
            l,
            &[
                &[(130., 125.), (200., 130.), (250., 105.), (290., 86.)],
                &[(505., 85.), (555., 108.), (600., 100.), (655., 93.)],
            ],
            9.0,
        );
        rayado(l, (128., 132.), (17., -3.), (8., 40.), 9);
        rayado(l, (510., 100.), (15., 1.), (8., 55.), 7);
        rayado(l, (285., 170.), (4., 19.), (45., 45.), 10);
        rayado(l, (185., 408.), (13., -6.), (12., 32.), 7);
        for (cx, cy, rx, ry, px, py) in [
            (198., 262., 100., 103., 150., 262.),
            (592., 247., 95., 97., 527., 244.),
        ] {
            let ojo = elipse(cx, cy, rx, ry);
            l.tapar(&ojo);
            l.trazo(&ojo, 4.5, 0.9);
            l.trazo(
                &elipse(cx + 4.0, cy + 3.0, rx - 4.0, ry - 1.0)[2..15],
                3.0,
                0.6,
            );
            let pup = elipse(px + mira, py + tic * 0.6, 10.0, 20.0);
            l.puntillismo(&pup, (0., 0.), (1., 0.), 1.0, 1.0);
            l.trazo(&pup, 6.0, 1.0);
        }
        // boca con dientes, tensa y temblorosa
        let boca: Vec<P> = mover(
            &[
                (195., 485.),
                (235., 466.),
                (310., 500.),
                (410., 522.),
                (490., 498.),
                (580., 448.),
                (630., 472.),
                (630., 510.),
                (590., 570.),
                (500., 610.),
                (400., 625.),
                (280., 608.),
                (205., 578.),
                (192., 520.),
                (195., 485.),
            ],
            0.0,
            tic,
        );
        l.tapar(&boca);
        l.trazo(&boca, 6.0, 0.95);
        lineas(
            l,
            &[
                &mover(
                    &[
                        (205., 520.),
                        (270., 552.),
                        (360., 570.),
                        (450., 562.),
                        (530., 540.),
                        (618., 490.),
                    ],
                    0.,
                    tic,
                ),
                &[(268., 528.), (272., 588.)],
                &[(362., 552.), (365., 595.)],
                &[(533., 515.), (540., 572.)],
                &[(160., 475.), (185., 452.), (215., 445.)],
                &[(622., 410.), (665., 432.), (682., 462.)],
                &[
                    (332., 462.),
                    (370., 478.),
                    (420., 470.),
                    (452., 455.),
                    (462., 432.),
                ],
                &[(378., 503.), (435., 492.)],
                &[(372., 660.), (420., 678.), (500., 658.)],
                &[(232., 368.), (200., 398.)],
                &[(505., 355.), (548., 385.)],
                &[
                    (745., 15.),
                    (775., 28.),
                    (765., 40.),
                    (800., 52.),
                    (792., 62.),
                    (812., 75.),
                ],
                &[(45., 58.), (75., 45.), (62., 70.), (45., 85.)],
            ],
            5.5,
        );
    }

    /// Shock: los ojos se abren de golpe.
    pub fn vineta2(l: &mut Lienzo, t: f32) {
        let abre = 0.82 + 0.18 * suave(t * 6.0) + (t * 30.0).sin() * 0.008;
        let t_x = (t * 120.0).sin() * 3.0 * (1.0 - t);
        sombra(
            l,
            &[
                (75., 70.),
                (300., 55.),
                (325., 170.),
                (230., 122.),
                (110., 140.),
            ],
            (190., 55.),
            (210., 175.),
        );
        sombra(
            l,
            &[(425., 70.), (570., 60.), (560., 135.), (450., 185.)],
            (500., 50.),
            (505., 190.),
        );
        sombra(
            l,
            &[
                (20., 450.),
                (75., 480.),
                (180., 560.),
                (300., 545.),
                (320., 640.),
                (150., 650.),
                (70., 600.),
            ],
            (180., 540.),
            (80., 680.),
        );
        sombra(
            l,
            &[
                (318., 150.),
                (345., 260.),
                (348., 380.),
                (300., 500.),
                (325., 380.),
                (330., 250.),
            ],
            (340., 280.),
            (290., 280.),
        );
        sombra(
            l,
            &[
                (300., 590.),
                (420., 655.),
                (490., 625.),
                (500., 540.),
                (545., 620.),
                (430., 690.),
                (320., 685.),
            ],
            (400., 625.),
            (400., 700.),
        );
        sombra(
            l,
            &[(350., 400.), (415., 430.), (430., 530.), (360., 515.)],
            (355., 420.),
            (430., 520.),
        );
        rayado(l, (108., 30.), (21., 0.), (10., 32.), 9);
        rayado(l, (490., 28.), (22., 1.), (8., 30.), 5);
        rayado(l, (100., 70.), (24., 0.), (18., 80.), 9);
        rayado(l, (430., 105.), (22., -9.), (18., 70.), 7);
        rayado(l, (28., 455.), (26., 13.), (38., 100.), 8);
        rayado(l, (355., 432.), (2., 23.), (62., 30.), 5);
        rayado(l, (305., 625.), (20., 4.), (10., 50.), 5);
        for (cx, cy, rx, ry, px, py, dir) in [
            (205., 340., 142., 212., 97., 325., 1.0f32),
            (575., 335., 135., 200., 640., 320., -1.0),
        ] {
            let ry2 = ry * abre;
            let ojo = elipse(cx, cy, rx, ry2);
            l.tapar(&ojo);
            l.trazo(&ojo, 8.0, 0.95);
            l.trazo(
                &elipse(cx + 6.0 * dir, cy - 5.0, rx - 5.0, ry2 - 3.0),
                3.0,
                0.55,
            );
            if dir > 0.0 {
                l.trazo(&elipse(cx - 12.0, cy - 8.0, 110.0, 165.0 * abre), 2.5, 0.4);
            }
            let pup = elipse(px + t_x, py, 20.0, 37.0 - 8.0 * suave(t * 3.0));
            l.puntillismo(&pup, (0., 0.), (1., 0.), 1.0, 1.0);
            l.trazo(&pup, 6.0, 1.0);
            rayado(l, (px + t_x - 12.0, py - 18.0), (7., 2.), (4., 36.), 4);
        }
        let onda: Vec<P> = (0..=14)
            .map(|i| {
                let x = 225.0 + i as f32 * 25.0;
                (x, 697.0 + (i as f32 * 1.15 - t * 25.0).sin() * 11.0)
            })
            .collect();
        lineas(
            l,
            &[
                &onda,
                &[
                    (312., 575.),
                    (315., 615.),
                    (360., 650.),
                    (420., 658.),
                    (475., 635.),
                    (495., 595.),
                ],
                &[(195., 607.), (240., 590.), (280., 550.)],
                &[(505., 545.), (535., 575.), (578., 590.)],
                &[(75., 150.), (105., 115.), (165., 103.)],
                &[(12., 190.), (38., 245.)],
            ],
            6.0,
        );
        lineas(
            l,
            &[
                &[(105., 50.), (200., 52.), (335., 38.)],
                &[(480., 52.), (540., 45.), (610., 62.)],
            ],
            7.0,
        );
    }

    /// Palmada en la cara: la mano sube desde abajo.
    pub fn vineta3(l: &mut Lienzo, t: f32) {
        let sube = golpe_mano(t);
        lineas(
            l,
            &[
                &[(135., 72.), (230., 52.), (325., 38.)],
                &[(140., 78.), (250., 58.), (335., 48.)],
            ],
            8.0,
        );
        lineas(
            l,
            &[
                &[(430., 50.), (520., 20.), (600., 18.), (672., 38.)],
                &[(455., 52.), (540., 32.), (660., 42.)],
            ],
            8.0,
        );
        let ojo = [
            (445., 265.),
            (455., 170.),
            (500., 100.),
            (570., 75.),
            (645., 90.),
            (695., 140.),
            (718., 250.),
            (715., 350.),
            (680., 440.),
            (620., 495.),
            (545., 495.),
            (490., 400.),
            (455., 330.),
            (445., 265.),
        ];
        sombra(
            l,
            &[
                (455., 170.),
                (500., 100.),
                (570., 75.),
                (645., 90.),
                (695., 140.),
                (712., 255.),
                (640., 225.),
                (550., 215.),
                (448., 255.),
            ],
            (560., 70.),
            (570., 260.),
        );
        l.trazo(&ojo[..8], 6.0, 0.9);
        l.trazo(&ojo[7..], 3.0, 0.55);
        rayado(l, (450., 235.), (17., -17.), (55., -30.), 8);
        rayado(l, (590., 100.), (16., 20.), (40., 42.), 6);
        let pup = [
            (542., 243.),
            (590., 238.),
            (595., 275.),
            (578., 303.),
            (557., 292.),
            (542., 243.),
        ];
        l.puntillismo(&pup, (0., 0.), (1., 0.), 0.8, 0.8);
        lineas(
            l,
            &[
                &pup,
                &[(445., 252.), (520., 225.), (610., 215.), (700., 255.)],
                &[(452., 262.), (560., 232.), (690., 245.)],
            ],
            6.0,
        );
        rayado(l, (548., 262.), (8., 7.), (22., -22.), 4);
        lineas(
            l,
            &[
                &[(540., 530.), (575., 550.), (630., 556.)],
                &[(432., 660.), (505., 642.), (605., 658.)],
                &[(450., 696.), (522., 692.)],
            ],
            7.0,
        );

        let mano = mover(
            &[
                (175., 760.),
                (160., 640.),
                (115., 520.),
                (90., 370.),
                (92., 285.),
                (105., 185.),
                (185., 118.),
                (285., 128.),
                (315., 160.),
                (385., 128.),
                (412., 150.),
                (365., 235.),
                (362., 300.),
                (390., 390.),
                (420., 440.),
                (470., 385.),
                (492., 350.),
                (530., 340.),
                (558., 390.),
                (530., 470.),
                (490., 565.),
                (420., 625.),
                (398., 760.),
            ],
            0.0,
            sube,
        );
        l.tapar(&mano);
        let m = |p: &[P]| mover(p, 0.0, sube);
        sombra(
            l,
            &m(&[
                (100., 285.),
                (105., 185.),
                (185., 118.),
                (285., 128.),
                (230., 145.),
                (160., 200.),
            ]),
            (150., 100.),
            (150., 290.),
        );
        sombra(
            l,
            &m(&[
                (355., 270.),
                (395., 330.),
                (430., 460.),
                (385., 465.),
                (375., 340.),
            ]),
            (415., 420.),
            (340., 300.),
        );
        sombra(
            l,
            &m(&[
                (115., 480.),
                (150., 600.),
                (175., 760.),
                (235., 760.),
                (190., 600.),
            ]),
            (130., 620.),
            (220., 600.),
        );
        sombra(
            l,
            &m(&[
                (490., 500.),
                (530., 440.),
                (505., 540.),
                (420., 625.),
                (405., 720.),
                (385., 640.),
                (440., 570.),
            ]),
            (510., 520.),
            (420., 540.),
        );
        l.trazo(&mano, 6.5, 0.92);
        for d in [
            &[(150., 355.), (152., 260.), (175., 190.), (235., 140.)][..],
            &[(232., 330.), (230., 230.), (215., 180.), (205., 330.)],
            &[(298., 280.), (280., 220.), (290., 160.), (322., 122.)],
            &[(355., 215.), (345., 160.), (395., 135.)],
            &[(355., 270.), (385., 350.), (378., 468.)],
            &[(385., 335.), (398., 430.), (435., 475.)],
            &[(420., 440.), (465., 415.), (520., 388.)],
            &[(415., 455.), (480., 425.), (515., 400.)],
        ] {
            l.trazo(&m(d), 6.0, 0.9);
        }
        for i in 0..7 {
            let f = i as f32;
            l.trazo(
                &m(&[
                    (100. + f * 9., 245. - f * 17.),
                    (160. + f * 14., 170. - f * 7.),
                ]),
                5.0,
                0.75,
            );
        }
    }

    /// Silueta en el vacío, hecha solo de puntos.
    pub fn vineta4(l: &mut Lienzo, t: f32) {
        let vaiven = (t * 9.0).sin() * 6.0;
        let cuerpo = [
            (345., 262.),
            (390., 255.),
            (425., 285.),
            (432., 330.),
            (405., 350.),
            (470., 365.),
            (495., 420.),
            (478., 455.),
            (500., 480.),
            (455., 520.),
            (462., 580.),
            (430., 645.),
            (390., 620.),
            (370., 660.),
            (340., 635.),
            (355., 560.),
            (290., 550.),
            (300., 495.),
            (325., 470.),
            (315., 420.),
            (350., 380.),
            (375., 350.),
            (345., 315.),
        ];
        let c = mover(&cuerpo, vaiven, 0.0);
        let a = suave(t * 2.0);
        l.puntillismo(&c, (390., 300.), (390., 660.), a, a * 0.75);
        for i in 0..(22.0 * a) as usize {
            let y = 275.0 + i as f32 * 17.0;
            let x = if i < 6 {
                355.0
            } else {
                315.0 + ((i * 37) % 60) as f32
            };
            l.trazo(
                &mover(&[(x, y + 25.0), (x + 75.0, y - 8.0)], vaiven, 0.0),
                5.0,
                0.6,
            );
        }
    }

    /// Figura de cabeza cuadrada llorando.
    pub fn vineta5(l: &mut Lienzo, t: f32) {
        let r = t * 0.6;
        sombra(
            l,
            &[(-150., 0.), (960., 0.), (960., 915.), (-150., 915.)],
            (750., 0.),
            (200., 800.),
        );
        let onda = (r * 40.0).sin() * 4.0;
        rayado(l, (8., 110.), (31., -9.), (75., -100.), 6);
        for i in 0..11 {
            let y = 160.0 + i as f32 * 70.0;
            rayado(l, (15. + onda, y + 55.), (38., 6.), (55., -85.), 3);
            rayado(l, (650. - onda, y + 90.), (38., -8.), (50., -90.), 3);
        }
        rayado(l, (230., 120.), (37., 0.), (85., -110.), 5);
        rayado(l, (460., 300.), (35., 12.), (150., -240.), 8);
        let torso = [
            (105., 505.),
            (180., 430.),
            (300., 368.),
            (420., 350.),
            (550., 420.),
            (650., 465.),
            (615., 475.),
            (690., 750.),
            (575., 750.),
            (590., 915.),
            (255., 915.),
            (235., 780.),
            (85., 780.),
            (105., 505.),
        ];
        l.tapar(&torso);
        sombra(
            l,
            &[
                (105., 505.),
                (180., 430.),
                (140., 560.),
                (120., 760.),
                (95., 775.),
            ],
            (100., 600.),
            (190., 600.),
        );
        sombra(
            l,
            &[
                (550., 420.),
                (645., 465.),
                (600., 475.),
                (680., 745.),
                (625., 745.),
                (575., 540.),
            ],
            (660., 620.),
            (560., 620.),
        );
        sombra(
            l,
            &[
                (240., 640.),
                (235., 780.),
                (255., 915.),
                (320., 915.),
                (280., 760.),
            ],
            (235., 780.),
            (320., 780.),
        );
        lineas(
            l,
            &[
                &[(105., 505.), (180., 430.), (300., 368.)],
                &[(420., 350.), (550., 420.), (655., 466.)],
                &[(490., 400.), (570., 438.), (615., 445.)],
                &[(115., 505.), (100., 640.), (88., 778.)],
                &[(88., 780.), (160., 786.), (235., 778.)],
                &[(615., 460.), (650., 600.), (688., 748.)],
                &[(530., 752.), (690., 745.)],
                &[(245., 635.), (232., 780.), (268., 915.)],
                &[(470., 610.), (510., 730.), (530., 750.)],
                &[(560., 750.), (590., 900.)],
                &[(350., 860.), (455., 852.)],
                &[(402., 860.), (412., 915.)],
            ],
            8.0,
        );
        lineas(
            l,
            &[
                &[(270., 500.), (300., 640.), (310., 470.)],
                &[(440., 430.), (470., 590.), (560., 690.), (590., 680.)],
                &[(280., 770.), (340., 825.), (440., 830.), (505., 805.)],
            ],
            2.5,
        );
        let cabeza = [
            (205., 155.),
            (453., 120.),
            (460., 128.),
            (455., 328.),
            (245., 365.),
            (236., 358.),
            (205., 155.),
        ];
        l.tapar(&cabeza);
        sombra(
            l,
            &[(205., 155.), (250., 150.), (270., 355.), (236., 358.)],
            (200., 250.),
            (275., 250.),
        );
        for k in 0..6 {
            l.trazo(&[cabeza[k], cabeza[k + 1]], 8.0, 0.95);
        }
        lineas(
            l,
            &[
                &[(252., 207.), (315., 200.)],
                &[(255., 215.), (310., 205.)],
                &[(341., 186.), (402., 200.)],
                &[(345., 193.), (398., 198.)],
                &[(270., 212.), (277., 235.)],
                &[(373., 200.), (376., 218.)],
                &[(305., 263.), (335., 270.), (312., 275.)],
                &[(294., 322.), (297., 300.), (325., 297.)],
                &[(325., 297.), (362., 297.), (366., 317.)],
            ],
            7.0,
        );
        // lágrimas que caen (animación)
        for (x, y, fase) in [(276.0f32, 238.0f32, 0.0f32), (376., 222., 0.5)] {
            let f = (t * 2.2 + fase).fract();
            let gota = elipse(x + f * 6.0, y + f * f * 110.0, 6.0, 11.0);
            l.puntillismo(&gota, (0., 0.), (1., 0.), 0.9, 0.9);
            l.trazo(&gota, 3.0, 0.8);
        }
    }

    /// Mirada de hastío: los párpados van cayendo y hay un parpadeo lento.
    pub fn vineta6(l: &mut Lienzo, t: f32) {
        let parpadeo = (1.0 - ((t - 0.68) / 0.09).abs()).max(0.0);
        for (ojo, cx, ancho, px) in [
            (
                &[
                    (112., 300.),
                    (135., 190.),
                    (185., 128.),
                    (250., 115.),
                    (315., 140.),
                    (355., 230.),
                    (368., 340.),
                    (355., 450.),
                    (310., 540.),
                    (245., 575.),
                    (180., 555.),
                    (130., 480.),
                    (112., 390.),
                    (112., 300.),
                ][..],
                240.0f32,
                125.0f32,
                232.0f32,
            ),
            (
                &[
                    (480., 310.),
                    (500., 190.),
                    (545., 115.),
                    (620., 90.),
                    (680., 125.),
                    (712., 220.),
                    (720., 330.),
                    (700., 450.),
                    (650., 535.),
                    (590., 552.),
                    (520., 520.),
                    (490., 420.),
                    (480., 310.),
                ][..],
                600.0,
                118.0,
                597.0,
            ),
        ] {
            l.tapar(ojo);
            let parpado = 270.0 + 25.0 * suave(t * 2.0) + parpadeo * 250.0;
            if parpado < 390.0 {
                let dx = suave((t - 0.3) * 5.0) * -14.0;
                let pup = [
                    (px - 45. + dx, 270.),
                    (px + 40. + dx, 275.),
                    (px + 32. + dx, 355.),
                    (px + dx, 385.),
                    (px - 38. + dx, 350.),
                    (px - 45. + dx, 270.),
                ];
                l.puntillismo(&pup, (px, 270.), (px, 385.), 0.75, 0.35);
                l.trazo(&pup, 5.0, 0.85);
                rayado(l, (px - 38. + dx, 285.), (5., 18.), (65., 26.), 4);
            }
            // párpado: tapa la pupila y lleva sombra punteada
            let tapa = [
                (cx - ancho, 0.),
                (cx + ancho, 0.),
                (cx + ancho, parpado),
                (cx - ancho, parpado),
            ];
            l.tapar(&tapa);
            let zona: Vec<P> = ojo.iter().map(|p: &P| (p.0, p.1.min(parpado))).collect();
            l.puntillismo(&zona, (cx, 100.), (cx, parpado + 40.0), 0.7, 0.2);
            l.trazo(ojo, 5.5, 0.9);
            l.trazo(
                &[
                    (cx - ancho - 8., parpado + 28.),
                    (cx - 40., parpado),
                    (cx + ancho, parpado - 2.),
                ],
                6.0,
                0.95,
            );
            rayado(l, (cx - ancho + 12., 205.), (-3., 28.), (65., -20.), 3);
            rayado(l, (cx + 20., 140.), (7., 28.), (70., 38.), 4);
        }
        sombra(
            l,
            &[(370., 160.), (395., 330.), (360., 470.), (365., 330.)],
            (365., 310.),
            (400., 310.),
        );
        sombra(
            l,
            &[(365., 670.), (490., 668.), (475., 720.), (385., 718.)],
            (428., 665.),
            (428., 722.),
        );
        sombra(
            l,
            &[(378., 822.), (480., 820.), (465., 858.), (390., 858.)],
            (428., 818.),
            (428., 860.),
        );
        for c in [
            &[(105., 128.), (125., 85.), (190., 38.), (230., 12.)][..],
            &[(115., 95.), (200., 35.), (280., 35.), (358., 75.)],
            &[(150., 45.), (250., 30.), (355., 70.)],
            &[(498., 75.), (550., 30.), (610., 35.), (715., 88.)],
            &[
                (510., 60.),
                (590., 15.),
                (700., 30.),
                (645., 45.),
                (712., 72.),
            ],
        ] {
            l.trazo(c, 8.0, 0.93);
        }
        lineas(
            l,
            &[
                &[(302., 618.), (345., 590.), (380., 550.)],
                &[(482., 552.), (525., 592.), (595., 608.)],
                &[(370., 672.), (400., 690.), (450., 682.), (488., 672.)],
                &[(375., 695.), (470., 700.)],
                &[(308., 795.), (440., 778.), (568., 782.)],
                &[(385., 830.), (475., 826.)],
                &[(380., 842.), (465., 840.)],
            ],
            7.0,
        );
    }
}

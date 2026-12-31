//! Intro del mensaje: retrato dibujado a mano y texto en cartelas de cómic,
//! con píxeles, grano y sombras tramadas a color.

use crate::assets::Recursos;
use crate::game::{ALTO, ANCHO};
use ggez::glam::Vec2;
use ggez::graphics::{
    self, Canvas, Color, DrawMode, DrawParam, Image, ImageFormat, Mesh, MeshBuilder, Sampler,
    TextLayout,
};
use ggez::{Context, GameResult};

/// Se calcula según la longitud del texto (alrededor de un minuto).
pub const DURACION_S: f32 = dibujo::TOTAL_MS as f32 / 1000.0;
pub const FINAL_S: f32 = dibujo::FINAL_S;

/// Tamaño de cada píxel gordo, en píxeles de pantalla.
const PIXEL: f32 = 3.0;
const DURACION_GIF_S: f32 = 3.5;
const RECUERDOS: [u32; 22] = [
    1, 2, 3, 4, 12, 13, 7, 8, 9, 20, 21, 22, 23, 24, 25, 26, 15, 6, 5, 14, 18, 16,
];
const CREDITOS: [(&str, &str); 7] = [
    ("DISEÑO Y PROGRAMACIÓN", "MR PATI y DEKXO15"),
    ("ARTE Y ANIMACIÓN", "MR PATI"),
    ("HISTORIA Y CONCEPTO", "MR PATI"),
    ("DISEÑO DE NIVELES", "MR PATI"),
    ("SONIDO Y MÚSICA", "jonaxdzv y MR PATI"),
    ("HECHO CON", "Rust · ggez"),
    ("GRACIAS POR JUGAR", "Gracias por llegar hasta el final"),
];

#[derive(Debug, Clone, Copy, Default)]
pub struct IntroInfinito {
    tiempo: f32,
}

#[allow(dead_code)]
impl IntroInfinito {
    pub fn actualizar(&mut self, dt: f32) {
        self.tiempo = (self.tiempo + dt.max(0.0)).min(DURACION_S);
    }

    /// Salta a la embestida final; llámalo desde tu juego al pulsar una tecla.
    pub fn saltar(&mut self) {
        self.tiempo = self.tiempo.max(DURACION_S - dibujo::FINAL_S);
    }

    pub fn terminada(&self) -> bool {
        self.tiempo >= DURACION_S
    }

    #[allow(dead_code)]
    pub fn dibujar(
        &self,
        ctx: &mut Context,
        lienzo: &mut Canvas,
        recursos: &Recursos,
    ) -> GameResult {
        dibujar_animacion(ctx, lienzo, recursos, self.tiempo)
    }
}

/// Dibuja el final usando un tiempo externo. El juego reutiliza este punto
/// de entrada para que el reloj del final no tenga otra copia independiente.
pub fn dibujar_en_tiempo(
    ctx: &mut Context,
    lienzo: &mut Canvas,
    interfaz: &mut Canvas,
    recursos: &Recursos,
    tiempo: f32,
) -> GameResult {
    if tiempo >= DURACION_S {
        return dibujar_creditos(ctx, lienzo, interfaz, recursos, tiempo - DURACION_S);
    }
    dibujar_animacion(ctx, lienzo, recursos, tiempo)
}

fn dibujar_animacion(
    ctx: &mut Context,
    lienzo: &mut Canvas,
    _recursos: &Recursos,
    tiempo: f32,
) -> GameResult {
        let (ancho, alto) = (ANCHO as f32, ALTO as f32);
        let w = (ancho / PIXEL).ceil() as i32;
        let h = (alto / PIXEL).ceil() as i32;

        let rgba = dibujo::cuadro(tiempo, w, h);
        let imagen = Image::from_pixels(ctx, &rgba, ImageFormat::Rgba8UnormSrgb, w as u32, h as u32);
        lienzo.set_sampler(Sampler::nearest_clamp());
        lienzo.draw(&imagen, DrawParam::new().scale(Vec2::splat(PIXEL)));
        lienzo.set_default_sampler();

        // líneas de barrido de televisor viejo
        let mut barrido = MeshBuilder::new();
        for fila in 0..h {
            barrido.rectangle(
                DrawMode::fill(),
                graphics::Rect::new(0.0, fila as f32 * PIXEL + PIXEL - 1.0, ancho, 1.0),
                Color::new(0.0, 0.0, 0.0, 0.25),
            )?;
        }
        lienzo.draw(&Mesh::from_data(ctx, barrido.build()), DrawParam::new());
    Ok(())
}

fn dibujar_creditos(
    ctx: &mut Context,
    lienzo: &mut Canvas,
    interfaz: &mut Canvas,
    recursos: &Recursos,
    tiempo: f32,
) -> GameResult {
    let (ancho, alto) = (ANCHO as f32, ALTO as f32);
    let mut fondo = MeshBuilder::new();
    fondo.rectangle(
        DrawMode::fill(),
        graphics::Rect::new(0.0, 0.0, ancho, alto),
        Color::from_rgb(4, 3, 10),
    )?;
    lienzo.draw(&Mesh::from_data(ctx, fondo.build()), DrawParam::new());

    let indice = (tiempo / DURACION_GIF_S) as usize % RECUERDOS.len();
    let turno = tiempo % DURACION_GIF_S;
    let id = RECUERDOS[indice];
    if let Some(imagen) = recursos.imagen_evento(id, tiempo as f64 * 1000.0) {
        let escala = (440.0 / imagen.width() as f32).min(290.0 / imagen.height() as f32);
        let tamaño = Vec2::new(imagen.width() as f32 * escala, imagen.height() as f32 * escala);
        let destino = Vec2::new((ancho - tamaño.x) * 0.5, 145.0 + (290.0 - tamaño.y) * 0.5);
        let fundido = if turno < 0.45 {
            (turno / 0.45).clamp(0.0, 1.0)
        } else if turno > DURACION_GIF_S - 0.45 {
            ((DURACION_GIF_S - turno) / 0.45).clamp(0.0, 1.0)
        } else {
            1.0
        };
        lienzo.draw(
            imagen,
            DrawParam::new()
                .dest(destino)
                .scale(Vec2::splat(escala))
                .color(Color::new(1.0, 1.0, 1.0, fundido)),
        );
    }

    let (rol, nombre) = CREDITOS[indice % CREDITOS.len()];
    dibujar_texto(interfaz, recursos, "UNA PRODUCCIÓN INDEPENDIENTE", 18.0, 44.0, Color::from_rgb(190, 160, 110));
    dibujar_texto(interfaz, recursos, "MR PATI", 32.0, 72.0, Color::from_rgb(247, 242, 230));
    dibujar_texto(interfaz, recursos, rol, 22.0, 464.0, Color::from_rgb(232, 205, 153));
    dibujar_texto(interfaz, recursos, nombre, 25.0, 500.0, Color::from_rgb(247, 242, 230));
    dibujar_texto(
        interfaz,
        recursos,
        format!("RECUERDO {:02} / {:02}", indice + 1, RECUERDOS.len()),
        18.0,
        546.0,
        Color::from_rgb(190, 160, 110),
    );
    Ok(())
}

fn dibujar_texto(
    lienzo: &mut Canvas,
    recursos: &Recursos,
    contenido: impl Into<String>,
    tamaño: f32,
    y: f32,
    color: Color,
) {
    let mut texto = recursos.texto(contenido.into(), tamaño);
    texto.set_layout(TextLayout::center());
    lienzo.draw(
        &texto,
        DrawParam::new()
            .dest(Vec2::new(ANCHO as f32 * 0.5, y))
            .color(color),
    );
}

/// Retrato, texto y montaje: un lienzo de píxeles con paleta fija.
mod dibujo {
    pub type P = (f32, f32);

    const NEGRO: u8 = 0;
    const GRANO: u8 = 1;
    const PAPEL: u8 = 2;
    const TINTA: u8 = 3;
    const ROSA: u8 = 4;
    const MAGENTA: u8 = 5;
    const VINO: u8 = 6;
    const PALETA: [[u8; 3]; 7] = [
        [14, 8, 16], [62, 34, 66], [244, 238, 230], [24, 14, 24],
        [255, 138, 214], [216, 34, 138], [106, 14, 66],
    ];

    fn azar(a: i32, b: i32, c: i32) -> f32 {
        let mut h = (a as u32).wrapping_mul(374_761_393)
            ^ (b as u32).wrapping_mul(668_265_263)
            ^ (c as u32).wrapping_mul(2_246_822_519);
        h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
        ((h ^ (h >> 16)) & 0xff_ffff) as f32 / 16_777_216.0
    }

    struct Lienzo {
        w: i32,
        h: i32,
        px: Vec<u8>,
        escala: f32,
        centro: P,
        boil: i32,
    }

    impl Lienzo {
        fn pantalla(&self, p: P) -> P {
            (
                (p.0 - self.centro.0) * self.escala + self.w as f32 / 2.0,
                (p.1 - self.centro.1) * self.escala + self.h as f32 / 2.0,
            )
        }

        fn punto(&mut self, x: i32, y: i32, color: u8) {
            if x >= 0 && y >= 0 && x < self.w && y < self.h {
                self.px[(y * self.w + x) as usize] = color;
            }
        }

        /// Trazo de borde duro; `grosor` va en unidades del dibujo original.
        fn trazo(&mut self, pts: &[P], grosor: f32, color: u8) {
            let r = (grosor * self.escala * 0.5).max(0.55);
            let q: Vec<P> = pts
                .iter()
                .enumerate()
                .map(|(i, &p)| {
                    let s = self.pantalla(p);
                    let id = (p.0 * 7.0 + p.1 * 13.0) as i32 + i as i32;
                    (
                        s.0 + (azar(id, self.boil, 1) - 0.5) * 0.9,
                        s.1 + (azar(id, self.boil, 2) - 0.5) * 0.9,
                    )
                })
                .collect();
            for par in q.windows(2) {
                let (a, b) = (par[0], par[1]);
                let largo = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
                // los tramos enormes fuera de cámara no aportan nada
                let pasos = (largo / 0.5).ceil().clamp(1.0, 4000.0) as i32;
                for k in 0..=pasos {
                    let t = k as f32 / pasos as f32;
                    let c = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                    if c.0 < -r || c.1 < -r || c.0 > self.w as f32 + r || c.1 > self.h as f32 + r {
                        continue;
                    }
                    for y in (c.1 - r).floor() as i32..=(c.1 + r).ceil() as i32 {
                        for x in (c.0 - r).floor() as i32..=(c.0 + r).ceil() as i32 {
                            let (dx, dy) = (x as f32 + 0.5 - c.0, y as f32 + 0.5 - c.1);
                            if dx * dx + dy * dy <= r * r {
                                self.punto(x, y, color);
                            }
                        }
                    }
                }
            }
        }

        /// Relleno tramado (Bayer 4x4). La densidad va de `d0` arriba a `d1` abajo.
        fn trama(&mut self, pol: &[P], color: u8, d0: f32, d1: f32) {
            const BAYER: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
            let s: Vec<P> = pol.iter().map(|&p| self.pantalla(p)).collect();
            let y0 = s.iter().fold(f32::MAX, |m, p| m.min(p.1));
            let y1 = s.iter().fold(f32::MIN, |m, p| m.max(p.1));
            for y in (y0.floor() as i32).max(0)..(y1.ceil() as i32).min(self.h) {
                let fy = y as f32 + 0.5;
                let mut cortes = Vec::new();
                for i in 0..s.len() {
                    let (a, b) = (s[i], s[(i + 1) % s.len()]);
                    if (a.1 > fy) != (b.1 > fy) {
                        cortes.push(a.0 + (fy - a.1) / (b.1 - a.1) * (b.0 - a.0));
                    }
                }
                cortes.sort_by(|a, b| a.total_cmp(b));
                let d = d0 + (d1 - d0) * ((fy - y0) / (y1 - y0).max(1.0));
                for par in cortes.chunks_exact(2) {
                    for x in (par[0].round() as i32).max(0)..(par[1].round() as i32).min(self.w) {
                        let umbral = (BAYER[((y & 3) * 4 + (x & 3)) as usize] as f32 + 0.5) / 16.0;
                        if d > umbral {
                            self.punto(x, y, color);
                        }
                    }
                }
            }
        }

        fn relleno(&mut self, pol: &[P], color: u8) {
            self.trama(pol, color, 1.0, 1.0);
        }

        /// Rayado de plumilla: `n` líneas desde `a`, separadas `paso`, con dirección `v`.
        fn rayado(&mut self, a: P, paso: P, v: P, n: i32, color: u8) {
            for i in 0..n {
                let p = (a.0 + paso.0 * i as f32, a.1 + paso.1 * i as f32);
                self.trazo(&[p, (p.0 + v.0, p.1 + v.1)], 3.0, color);
            }
        }
    }

    fn ovalo(cx: f32, cy: f32, rx: f32, ry: f32) -> Vec<P> {
        (0..=20)
            .map(|i| {
                let a = i as f32 / 20.0 * std::f32::consts::TAU;
                (cx + rx * a.cos(), cy + ry * a.sin())
            })
            .collect()
    }

    // ---------------- el retrato, en coordenadas del escaneo (924 x 1240) ----------------

    fn lineas(l: &mut Lienzo, grosor: f32, trazos: &[&[P]]) {
        for s in trazos {
            l.trazo(s, grosor, TINTA);
        }
    }

    fn contorno(l: &mut Lienzo, pol: &[P]) {
        l.trazo(pol, 26.0, PAPEL);
        l.relleno(pol, PAPEL);
    }

    /// `susto` (0..1) dilata las pupilas; `mirada` las desplaza.
    fn retrato(l: &mut Lienzo, t: f32, susto: f32, mirada: f32) {
        // ondas concéntricas que salen de la cara
        for i in 0..7 {
            let f = i as f32 * 34.0 + (t * 30.0) % 34.0;
            for lado in [-1.0f32, 1.0] {
                let arco: Vec<P> = (0..=12)
                    .map(|k| {
                        let a = 0.05 + k as f32 / 12.0 * 1.35;
                        (462.0 + lado * (250.0 + f) * a.cos(), 760.0 + (190.0 + f) * a.sin())
                    })
                    .collect();
                l.trazo(&arco, 7.0, if i % 2 == 0 { PAPEL } else { ROSA });
            }
        }

        // hombros y cuello
        let torso: &[P] = &[(45.,1215.),(60.,1130.),(110.,1065.),(190.,1005.),(290.,940.),(300.,900.),(690.,900.),(700.,940.),(760.,985.),(850.,1100.),(885.,1180.),(890.,1240.),(40.,1240.)];
        contorno(l, torso);
        lineas(l, 15.0, &[&[(45.,1215.),(60.,1135.),(110.,1065.),(190.,1005.),(285.,945.)], &[(695.,935.),(770.,985.),(840.,1080.),(885.,1180.),(890.,1230.)], &[(285.,925.),(320.,1000.),(345.,1055.),(385.,1085.),(470.,1105.),(550.,1110.),(610.,1090.),(645.,1055.),(690.,950.)]]);
        lineas(l, 7.0, &[&[(700.,945.),(780.,1045.),(840.,1140.),(848.,1205.)], &[(330.,1060.),(300.,1120.),(285.,1175.)], &[(95.,1110.),(60.,1180.),(30.,1190.)]]);
        l.trama(&[(285.,930.),(380.,965.),(500.,995.),(620.,975.),(690.,945.),(645.,1055.),(550.,1105.),(385.,1085.),(320.,1000.)], ROSA, 0.85, 0.25);
        l.rayado((265.,950.), (24.,4.), (60.,115.), 15, TINTA);
        l.rayado((330.,945.), (26.,3.), (-55.,120.), 13, TINTA);
        l.rayado((360.,1090.), (30.,3.), (-18.,75.), 10, TINTA);
        l.trazo(&[(330.,1135.),(480.,1150.),(660.,1105.)], 7.0, TINTA);
        // firma
        lineas(l, 6.0, &[&[(705.,1180.),(712.,1125.),(738.,1122.),(735.,1145.),(710.,1150.)], &[(765.,1150.),(745.,1148.),(742.,1170.),(762.,1172.),(766.,1150.),(772.,1174.)], &[(785.,1158.),(775.,1172.),(788.,1180.),(792.,1165.),(785.,1158.),(815.,1150.)]]);

        // la cara respira
        let guardado = l.centro;
        l.centro.1 -= (t * 2.6).sin() * 5.0;
        l.centro.0 -= (t * 41.0).sin() * 3.0 * susto;

        let cara: &[P] = &[(20.,120.),(80.,60.),(200.,40.),(420.,50.),(520.,40.),(700.,55.),(830.,100.),(900.,190.),(920.,300.),(895.,560.),(870.,700.),(835.,790.),(760.,865.),(660.,935.),(580.,975.),(500.,990.),(400.,980.),(320.,940.),(215.,860.),(130.,775.),(95.,690.),(50.,450.),(10.,300.)];
        contorno(l, cara);

        // rubor central y sombras
        l.trama(&[(380.,110.),(560.,110.),(555.,300.),(580.,430.),(600.,620.),(580.,720.),(620.,900.),(520.,985.),(380.,970.),(300.,850.),(310.,720.),(400.,640.),(330.,520.),(380.,420.),(450.,300.)], ROSA, 0.2, 0.55);
        l.trama(&[(150.,210.),(400.,190.),(440.,330.),(450.,440.),(340.,500.),(210.,495.),(150.,430.)], ROSA, 0.25, 0.7);
        l.trama(&[(565.,310.),(640.,250.),(810.,250.),(865.,370.),(840.,470.),(720.,530.),(600.,480.)], ROSA, 0.2, 0.6);
        l.trama(&[(410.,640.),(560.,630.),(540.,720.),(420.,715.)], VINO, 0.55, 0.2);
        l.trama(&[(300.,880.),(420.,950.),(560.,950.),(660.,900.),(580.,975.),(400.,980.)], MAGENTA, 0.3, 0.8);
        l.trama(&[(95.,640.),(130.,775.),(320.,940.),(260.,850.),(160.,720.)], MAGENTA, 0.2, 0.5);

        // mandíbula
        lineas(l, 20.0, &[&[(52.,455.),(75.,560.),(95.,680.),(130.,775.),(215.,860.),(320.,940.),(420.,985.),(520.,990.),(600.,968.),(700.,910.),(760.,865.),(835.,790.),(870.,700.),(890.,590.),(900.,520.)]]);
        lineas(l, 9.0, &[&[(14.,322.),(40.,345.),(46.,375.),(20.,395.)], &[(8.,535.),(35.,548.),(62.,550.)], &[(905.,585.),(918.,592.)], &[(880.,620.),(898.,660.),(880.,690.)]]);
        // patillas
        for i in 0..14 {
            let y = 565.0 + (i % 7) as f32 * 24.0;
            let x = if i < 7 { 38.0 } else { 898.0 };
            let v = 30.0 * (azar(i, 8, 0) - 0.5);
            l.trazo(&[(x - 18.0, y + v), (x + 18.0, y - v + 12.0)], 6.0, TINTA);
        }

        // cejas y el rayado de los párpados
        l.rayado((122.,135.), (22.,-5.), (30.,105.), 8, TINTA);
        l.rayado((285.,72.), (23.,2.), (14.,100.), 8, TINTA);
        l.rayado((600.,125.), (24.,-3.), (-6.,115.), 10, TINTA);
        lineas(l, 28.0, &[&[(110.,128.),(180.,88.),(270.,62.),(370.,75.),(462.,95.)], &[(590.,105.),(650.,85.),(740.,90.),(835.,115.),(895.,160.)]]);
        lineas(l, 9.0, &[
            &[(120.,215.),(200.,160.),(300.,140.),(400.,160.),(445.,200.)], &[(150.,225.),(230.,175.),(330.,168.),(420.,200.)],
            &[(580.,240.),(650.,190.),(760.,185.),(850.,235.)], &[(595.,215.),(690.,165.),(790.,170.),(855.,205.)],
            &[(490.,60.),(505.,130.),(528.,175.),(515.,200.),(482.,230.),(480.,240.)], &[(500.,70.),(470.,100.),(478.,145.)],
        ]);
        // pelo: garabatos arriba y en las sienes
        for i in 0..150 {
            let (a, b, c) = (azar(i, 1, 4), azar(i, 2, 4), azar(i, 3, 4));
            let (x, y) = match i % 4 {
                0 => (a * 150.0, 50.0 + b * 250.0 * (1.0 - a)),
                1 => (840.0 + a * 80.0, 70.0 + b * 260.0 * a),
                _ => (a * 920.0, 25.0 + b * 55.0),
            };
            let mecha = (t * 9.0 + i as f32).sin() * 5.0;
            l.trazo(&[(x, y), (x + 35.0 * (c - 0.3), y + 20.0 + mecha), (x + 55.0 * c, y + 5.0 + 30.0 * b)], 8.0, TINTA);
        }
        l.trama(&[(0.,20.),(924.,20.),(924.,75.),(600.,70.),(420.,55.),(0.,85.)], ROSA, 0.8, 0.3);

        // ojos saltones con pupilas de rejilla
        let ojo_i: &[P] = &[(135.,330.),(160.,260.),(215.,210.),(300.,185.),(370.,195.),(415.,250.),(440.,330.),(452.,400.),(425.,445.),(380.,465.),(300.,485.),(210.,488.),(160.,460.),(140.,410.),(135.,330.)];
        let ojo_d: &[P] = &[(555.,370.),(575.,300.),(625.,250.),(710.,228.),(800.,245.),(850.,300.),(868.,380.),(850.,440.),(800.,492.),(730.,510.),(650.,490.),(590.,455.),(560.,420.),(555.,370.)];
        for (ojo, px, py, radio) in [(ojo_i, 280.0f32, 320.0f32, 90.0f32), (ojo_d, 718.0, 342.0, 70.0)] {
            l.relleno(ojo, PAPEL);
            l.trazo(ojo, 12.0, TINTA);
            let r = radio * (0.82 + 0.26 * susto) + (t * 24.0).sin() * 2.0 * susto;
            let cx = px + mirada * 22.0 + (t * 67.0).sin() * 4.0 * susto;
            let iris = ovalo(cx, py, r, r);
            l.relleno(&iris, PAPEL);
            l.trama(&iris, MAGENTA, 0.15, 0.6);
            // rejilla diagonal recortada en círculo
            let paso = r / 3.6;
            for k in -3..=3 {
                let d = k as f32 * paso;
                let m = (r * r - d * d).max(0.0).sqrt();
                let q = std::f32::consts::FRAC_1_SQRT_2;
                for s in [1.0f32, -1.0] {
                    l.trazo(&[(cx + (d - m) * q * s, py + (-d - m) * q), (cx + (d + m) * q * s, py + (-d + m) * q)], 6.0, TINTA);
                }
            }
            l.trazo(&iris, 12.0, TINTA);
        }
        lineas(l, 13.0, &[&[(140.,465.),(190.,505.),(260.,515.),(340.,500.),(420.,460.),(445.,440.)], &[(575.,460.),(640.,505.),(720.,520.),(800.,510.),(835.,475.)]]);
        lineas(l, 7.0, &[&[(155.,405.),(165.,430.)], &[(172.,440.),(200.,450.)], &[(420.,385.),(400.,405.)], &[(840.,400.),(825.,430.)], &[(585.,380.),(575.,400.)]]);

        // bolsas, tabique arrugado y mejillas
        l.rayado((150.,485.), (20.,3.), (12.,75.), 6, TINTA);
        l.rayado((268.,505.), (11.,14.), (16.,40.), 6, TINTA);
        l.rayado((355.,515.), (17.,-3.), (30.,55.), 5, TINTA);
        l.rayado((545.,495.), (15.,4.), (-2.,45.), 4, TINTA);
        l.rayado((718.,545.), (21.,0.), (-10.,42.), 5, TINTA);
        for (i, (y, x0, x1)) in [(195.,478.,540.),(230.,465.,545.),(268.,460.,540.),(302.,450.,550.),(335.,448.,545.),(368.,455.,548.),(400.,430.,545.),(435.,450.,555.),(465.,430.,550.),(495.,390.,545.),(522.,375.,535.),(550.,350.,550.),(578.,420.,530.),(608.,410.,545.)].iter().enumerate() {
            let v = (t * 7.0 + i as f32).sin() * 3.0;
            let medio = (x0 + x1) / 2.0;
            l.trazo(&[(*x0, *y + 14.0), (medio - 18.0, *y - 2.0 + v), (medio + 20.0, *y + 4.0), (*x1, *y - 10.0)], 6.0, TINTA);
        }
        l.rayado((450.,180.), (-4.,48.), (-24.,24.), 5, TINTA);
        l.rayado((540.,170.), (4.,50.), (26.,30.), 5, TINTA);
        l.rayado((285.,570.), (26.,18.), (18.,6.), 5, TINTA);
        l.rayado((540.,575.), (10.,22.), (20.,-8.), 6, TINTA);
        lineas(l, 8.0, &[&[(246.,605.),(252.,630.)], &[(265.,608.),(272.,628.)], &[(228.,740.),(230.,775.)], &[(262.,700.),(264.,735.)], &[(682.,725.),(677.,758.)], &[(725.,722.),(718.,765.)], &[(635.,590.),(650.,575.)], &[(760.,728.),(782.,735.)]]);

        // nariz
        lineas(l, 17.0, &[&[(418.,645.),(450.,652.),(490.,665.),(520.,650.),(550.,638.)]]);
        l.rayado((420.,655.), (17.,2.), (2.,48.), 7, TINTA);
        lineas(l, 7.0, &[&[(365.,690.),(330.,720.),(300.,770.),(285.,825.)], &[(355.,745.),(395.,738.),(440.,745.)], &[(335.,775.),(380.,770.)], &[(560.,690.),(590.,665.)]]);
        // boca (tiembla al hablar el texto)
        let v = (t * 19.0).sin() * 4.0 * susto;
        l.trazo(&[(382.,800.),(430.,780. + v),(490.,772.),(545.,778. - v),(592.,792.)], 17.0, TINTA);
        lineas(l, 7.0, &[&[(345.,830.),(400.,822.),(470.,830.),(520.,822.)], &[(360.,900.),(420.,912.),(480.,905.)], &[(330.,870.),(345.,885.)], &[(600.,870.),(615.,925.)], &[(625.,905.),(640.,935.)]]);
        l.trazo(&[(450.,848.),(490.,842.),(548.,848.)], 14.0, TINTA);
        l.rayado((462.,855.), (17.,0.), (-4.,30.), 5, TINTA);
        for i in 0..22 {
            let y = 700.0 + (i % 11) as f32 * 22.0;
            let x = if i < 11 { 330.0 - (y - 700.0) * 0.1 } else { 575.0 + (y - 700.0) * 0.16 };
            let d = if i < 11 { -1.0 } else { 1.0 };
            l.trazo(&[(x, y), (x + d * 18.0, y - 12.0)], 6.0, TINTA);
        }
        l.centro = guardado;
    }

    // ---------------- texto ----------------

    /// El mensaje, partido en páginas para que dé tiempo a leerlo.
    pub const PAGINAS: [&str; 9] = [
        "¿Te has enganchado, no? Este mensaje lo vas a entender cuando corresponda.",
        "¿De qué sirve la gente con vicios al extremo o sin vicios? De nada.",
        "Lo que importa para que de verdad alguien se lucre de eso es que sea constante y que la sociedad no lo vea como un problema;",
        "por eso se ve con buenos ojos a las personas que fuman o beben teniendo trabajos estables.",
        "Sin embargo, a las personas sanas se les percibe como insípidas y aburridas, porque se nos vende el vicio como algo divertido o como un riesgo;",
        "algo de lo que dependemos para estar en sintonía con otros seres humanos.",
        "Sin embargo, solo cambia el hecho de que esa sintonía la marca el mismo compás: la dependencia.",
        "Somos malos —malos con el carácter de alimentar algo nuestro, así sea a costa de los demás—,",
        "y además es más fácil vivir con esto: es menos estresante.",
    ];

    pub const INICIO_S: f32 = 1.5;
    pub const FINAL_S: f32 = 2.6;
    const LETRAS_POR_S: f32 = 24.0;

    /// Cuenta caracteres (no bytes) en tiempo de compilación.
    const fn largo(s: &str) -> usize {
        let b = s.as_bytes();
        let (mut i, mut n) = (0, 0);
        while i < b.len() {
            if b[i] & 0xC0 != 0x80 {
                n += 1;
            }
            i += 1;
        }
        n
    }

    /// En milisegundos y con enteros, para poder sumarlo al compilar.
    const fn pagina_ms(s: &str) -> u32 {
        let n = largo(s) as u32;
        n * 1000 / LETRAS_POR_S as u32 + 1300 + n * 22
    }

    const fn total_ms() -> u32 {
        let mut total = 1500 + 2600; // entrada y embestida final
        let mut i = 0;
        while i < PAGINAS.len() {
            total += pagina_ms(PAGINAS[i]);
            i += 1;
        }
        total
    }

    pub const TOTAL_MS: u32 = total_ms();

    fn duracion_pagina(s: &str) -> f32 {
        pagina_ms(s) as f32 / 1000.0
    }

    pub fn duracion_total() -> f32 {
        let mut total = 1500 + 2600;
        for pagina in PAGINAS {
            total += pagina_ms(&crate::localizacion::traducir(pagina));
        }
        total as f32 / 1000.0
    }

    /// Filas 5x7 de cada letra y el signo que lleva encima (tilde).
    fn glifo(c: char) -> ([u8; 7], bool) {
        let (base, tilde) = match c {
            'Á' => ('A', true), 'É' => ('E', true), 'Í' => ('I', true), 'Ó' => ('O', true), 'Ú' => ('U', true),
            _ => (c, false),
        };
        let g = match base {
            'A' => [14,17,17,31,17,17,17], 'B' => [30,17,17,30,17,17,30], 'C' => [14,17,16,16,16,17,14],
            'D' => [30,17,17,17,17,17,30], 'E' => [31,16,16,30,16,16,31], 'F' => [31,16,16,30,16,16,16],
            'G' => [14,17,16,23,17,17,14], 'H' => [17,17,17,31,17,17,17], 'I' => [14,4,4,4,4,4,14],
            'J' => [7,2,2,2,2,18,12], 'L' => [16,16,16,16,16,16,31], 'M' => [17,27,21,21,17,17,17],
            'N' => [17,25,21,19,17,17,17], 'Ñ' => [13,22,0,25,21,19,17], 'O' => [14,17,17,17,17,17,14],
            'P' => [30,17,17,30,16,16,16], 'Q' => [14,17,17,17,21,18,13], 'R' => [30,17,17,30,20,18,17],
            'S' => [15,16,16,14,1,1,30], 'T' => [31,4,4,4,4,4,4], 'U' => [17,17,17,17,17,17,14],
            'V' => [17,17,17,17,17,10,4], 'Y' => [17,17,10,4,4,4,4], 'Z' => [31,1,2,4,8,16,31],
            'K' => [17,18,20,24,20,18,17], 'W' => [17,17,17,21,21,21,10], 'X' => [17,17,10,4,10,17,17],
            '?' => [14,17,1,2,4,0,4], '¿' => [4,0,4,8,16,17,14], '.' => [0,0,0,0,0,12,12],
            ',' => [0,0,0,0,12,4,8], ';' => [0,12,12,0,12,4,8], ':' => [0,12,12,0,12,12,0],
            '—' => [0,0,0,31,0,0,0], '!' => [4,4,4,4,4,0,4], '¡' => [4,0,4,4,4,4,4],
            _ => [0; 7],
        };
        (g, tilde)
    }

    fn escribir(l: &mut Lienzo, texto: &str, x: i32, y: i32, tam: i32, color: u8) {
        let texto = crate::localizacion::traducir(texto);
        for (i, c) in texto.chars().enumerate() {
            let (filas, tilde) = glifo(c);
            let gx = x + i as i32 * 6 * tam;
            let mut pintar = |col: i32, fila: i32| {
                for dy in 0..tam {
                    for dx in 0..tam {
                        l.punto(gx + col * tam + dx, y + fila * tam + dy, color);
                    }
                }
            };
            for (fila, bits) in filas.iter().enumerate() {
                for col in 0..5 {
                    if bits & (16 >> col) != 0 {
                        pintar(col, fila as i32);
                    }
                }
            }
            if tilde {
                pintar(3, -2);
                pintar(2, -1);
            }
        }
    }

    /// Ajusta el texto a líneas de `ancho` letras sin partir palabras.
    pub fn partir(texto: &str, ancho: usize) -> Vec<String> {
        let mut lineas: Vec<String> = Vec::new();
        for palabra in texto.split_whitespace() {
            let palabra = palabra.to_uppercase();
            match lineas.last_mut() {
                Some(l) if l.chars().count() + 1 + palabra.chars().count() <= ancho => {
                    l.push(' ');
                    l.push_str(&palabra);
                }
                _ => lineas.push(palabra),
            }
        }
        lineas
    }

    /// Cartela de cómic a la derecha, con el texto escribiéndose.
    fn cartela(l: &mut Lienzo, x0: i32, pagina: &str, edad: f32) {
        let pagina = crate::localizacion::traducir(pagina);
        let (x1, util) = (l.w - 4, l.w - 4 - x0 - 14);
        // letra grande si cabe; si la pantalla es estrecha, letra pequeña
        let mut tam = 2;
        let mut lineas = partir(&pagina, (util / (6 * tam)).max(1) as usize);
        let larga = lineas.iter().any(|s| s.chars().count() as i32 * 6 * tam > util + tam);
        if larga || lineas.len() as i32 * 10 * tam > l.h - 20 {
            tam = 1;
            lineas = partir(&pagina, (util / 6).max(1) as usize);
        }
        let alto = lineas.len() as i32 * 10 * tam + 14;
        let salto = (14.0 * (-edad * 10.0).exp() * (edad * 30.0).cos()) as i32;
        let y0 = (l.h - alto) / 2 + salto;
        for (margen, color) in [(3, TINTA), (1, PAPEL), (-2, TINTA), (-3, PAPEL)] {
            for y in y0 - margen..y0 + alto + margen {
                for x in x0 - margen..x1 + margen {
                    l.punto(x, y, color);
                }
            }
        }
        let mut quedan = (edad * LETRAS_POR_S) as usize;
        for (n, linea) in lineas.iter().enumerate() {
            let visible: String = linea.chars().take(quedan).collect();
            quedan = quedan.saturating_sub(linea.chars().count() + 1);
            escribir(l, &visible, x0 + 7, y0 + 9 + n as i32 * 10 * tam, tam, TINTA);
        }
    }

    // ---------------- montaje ----------------

    fn fondo(l: &mut Lienzo, t: f32) {
        let grano = (t * 20.0) as i32;
        for y in 0..l.h {
            for x in 0..l.w {
                if azar(x, y, grano) < 0.17 {
                    l.punto(x, y, GRANO);
                }
            }
        }
    }

    fn nuevo(w: i32, h: i32, boil: i32) -> Lienzo {
        Lienzo { w, h, px: vec![NEGRO; (w * h) as usize], escala: 1.0, centro: (0.0, 0.0), boil }
    }

    /// Imagen RGBA (w x h) del instante `t`.
    pub fn cuadro(t: f32, w: i32, h: i32) -> Vec<u8> {
        let paginas: Vec<String> = PAGINAS
            .iter()
            .map(|pagina| crate::localizacion::traducir(pagina))
            .collect();
        // página actual y tiempo transcurrido dentro de ella
        let mut resto = t - INICIO_S;
        let mut pagina = None;
        if resto >= 0.0 {
            for (i, p) in paginas.iter().enumerate() {
                if resto < duracion_pagina(p) {
                    pagina = Some((i, resto));
                    break;
                }
                resto -= duracion_pagina(p);
            }
        }
        let final_t = t - (duracion_total() - FINAL_S);

        // plano de cómic de cada página: centro y alto visible del dibujo
        let general: (P, f32) = ((462.0, 630.0), 1230.0);
        let ojos: (P, f32) = ((500.0, 345.0), 640.0);
        let boca: (P, f32) = ((470.0, 760.0), 560.0);
        let (indice, edad) = pagina.unwrap_or((0, t));
        let (mut centro, mut visible) = match pagina.map(|p| p.0) {
            Some(1) | Some(5) => ojos,
            Some(3) | Some(8) => boca,
            Some(4) => ((290.0, 330.0), 520.0),
            Some(7) => ((718.0, 345.0), 480.0),
            _ => general,
        };
        visible *= 1.0 - 0.05 * (edad / 8.0).min(1.0);
        if final_t >= 0.0 {
            // embestida final hacia la pupila
            let k = (final_t / FINAL_S).clamp(0.0, 1.0);
            let a = (k * 2.0).min(1.0);
            centro = (462.0 + (280.0 - 462.0) * a, 630.0 + (320.0 - 630.0) * a);
            visible = 1230.0 * (1.0 - k).powf(2.4) + 60.0;
        }

        // el dibujo ocupa su propia viñeta; el final usa toda la pantalla
        let vw = if final_t >= 0.0 { w } else { (h * 3 / 4).min(w * 44 / 100) };
        let mut v = nuevo(vw, h, (t * 12.0) as i32);
        let entrada = 1.0 + 0.35 * (-edad * 11.0).exp() * (edad * 26.0).cos();
        let golpe = 26.0 * (-edad * 8.0).exp();
        v.escala = h as f32 / visible * entrada;
        v.centro = (centro.0 + golpe * (t * 65.0).sin(), centro.1 + golpe * (t * 93.0).cos());
        fondo(&mut v, t);

        // latido en la página del compás
        let latido = if indice == 6 && pagina.is_some() { (edad * 1.6).fract() } else { 1.0 };
        v.escala *= 1.0 + 0.07 * (-latido * 9.0).exp();

        let susto = match indice { 1 | 4 | 6 | 7 => 1.0, _ => 0.35 };
        let mirada = if pagina.is_some() && edad * LETRAS_POR_S < largo(&paginas[indice]) as f32 {
            (edad * 2.2).sin() * 0.3 + 0.7 // mira hacia el texto mientras aparece
        } else {
            0.0
        };
        if t > 0.35 {
            retrato(&mut v, t, susto, mirada);
        }

        // viñeta sobre la pantalla completa
        let mut l = nuevo(w, h, v.boil);
        fondo(&mut l, t);
        let x_off = if final_t >= 0.0 { 0 } else { 2 };
        for y in 0..h {
            for x in 0..vw {
                let color = v.px[(y * vw + x) as usize];
                l.punto(x + x_off, y, color);
            }
        }
        if final_t < 0.0 {
            for y in 0..h {
                for (dx, c) in [(0, PAPEL), (1, PAPEL), (2, TINTA)] {
                    l.punto(vw + x_off + dx, y, c);
                }
            }
        }
        if let Some((i, e)) = pagina {
            cartela(&mut l, vw + 12, &paginas[i], e);
        }
        if latido < 0.45 {
            let tam = 3 + (3.0 * (-latido * 14.0).exp()) as i32;
            let (x, y) = (vw / 2 - 9 * tam, h - 9 * tam);
            for (dx, dy) in [(-2, 0), (2, 0), (0, -2), (0, 2), (-2, -2), (2, 2), (-2, 2), (2, -2)] {
                escribir(&mut l, "TUM", x + dx, y + dy, tam, TINTA);
            }
            escribir(&mut l, "TUM", x, y, tam, ROSA);
        }

        let fundido = ((final_t - (FINAL_S - 0.5)) / 0.45).clamp(0.0, 1.0);
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let c = l.px[(y * w + x) as usize];
                let [r, g, b] = if azar(x / 3, y / 3, 77) < fundido { [0, 0, 0] } else { PALETA[c as usize] };
                rgba.extend_from_slice(&[r, g, b, 255]);
            }
        }
        rgba
    }
}

#[cfg(test)]
mod tests {
    use super::{dibujo, IntroInfinito, DURACION_S};

    #[test]
    fn intro_runs_for_the_source_timeline_duration() {
        let mut intro = IntroInfinito::default();
        intro.actualizar(DURACION_S - 0.01);
        assert!(!intro.terminada());

        intro.actualizar(0.02);
        assert!(intro.terminada());
    }

    #[test]
    fn saltar_lleva_al_final() {
        let mut intro = IntroInfinito::default();
        intro.saltar();
        intro.actualizar(dibujo::FINAL_S);
        assert!(intro.terminada());
    }

    #[test]
    fn se_dibuja_de_principio_a_fin() {
        let mut t = 0.0;
        while t <= DURACION_S {
            assert_eq!(dibujo::cuadro(t, 320, 180).len(), 320 * 180 * 4);
            t += 0.5;
        }
    }
}
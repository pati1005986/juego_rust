//! Intro del modo infinito: el personaje dibujado a mano, temblando de nervios,
//! con estética de cómic pixelado, grano y sombras tramadas a color.

use crate::assets::Recursos;
use crate::game::{ALTO, ANCHO};
use ggez::glam::Vec2;
use ggez::graphics::{
    self, Canvas, Color, DrawMode, DrawParam, Image, ImageFormat, Mesh, MeshBuilder, Sampler,
};
use ggez::{Context, GameResult};

pub const DURACION_S: f32 = 5.0;

/// Tamaño de cada píxel gordo, en píxeles de pantalla.
const PIXEL: f32 = 3.0;

#[derive(Debug, Clone, Copy, Default)]
pub struct IntroInfinito {
    tiempo: f32,
}

impl IntroInfinito {
    pub fn actualizar(&mut self, dt: f32) {
        self.tiempo = (self.tiempo + dt.max(0.0)).min(DURACION_S);
    }

    pub fn terminada(&self) -> bool {
        self.tiempo >= DURACION_S
    }

    pub fn dibujar(
        &self,
        ctx: &mut Context,
        lienzo: &mut Canvas,
        _recursos: &Recursos,
    ) -> GameResult {
        let (ancho, alto) = (ANCHO as f32, ALTO as f32);
        let w = (ancho / PIXEL).ceil() as i32;
        let h = (alto / PIXEL).ceil() as i32;

        let rgba = dibujo::cuadro(self.tiempo, w, h);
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
}

/// Todo el dibujo de la intro: un lienzo de píxeles con paleta fija.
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

        /// Onomatopeya gigante en letras de 5x7.
        fn rotulo(&mut self, texto: &str, edad: f32) {
            let texto = crate::localizacion::traducir(texto);
            let n = texto.chars().count() as i32;
            let base = ((self.w as f32 * 0.86) as i32 / (n * 6)).clamp(1, self.h / 40);
            let tam = base + (base as f32 * (-edad * 14.0).exp()).round() as i32;
            let alto = tam * 8 / 5;
            let x0 = self.w / 2 - (n * 6 * tam - tam) / 2
                + (4.0 * (-edad * 5.0).exp() * (edad * 80.0).sin()) as i32;
            let y0 = self.h * 4 / 5 - 7 * alto / 2;
            let mut bloques = Vec::new();
            for (i, ch) in texto.chars().enumerate() {
                let salto = if i % 2 == 0 { -3 } else { 3 };
                for (fila, bits) in letra(ch).iter().enumerate() {
                    for col in 0..5 {
                        if bits & (16 >> col) != 0 {
                            bloques.push((x0 + (i as i32 * 6 + col) * tam, y0 + fila as i32 * alto + salto));
                        }
                    }
                }
            }
            for (borde, color) in [(4, PAPEL), (3, TINTA), (0, ROSA)] {
                for &(bx, by) in &bloques {
                    for y in by - borde..by + alto + borde {
                        for x in bx - borde..bx + tam + borde {
                            self.punto(x, y, color);
                        }
                    }
                }
            }
        }
    }

    fn letra(c: char) -> [u8; 7] {
        match c {
            'B' => [30, 17, 17, 30, 17, 17, 30],
            'G' => [14, 17, 16, 23, 17, 17, 14],
            'L' => [16, 16, 16, 16, 16, 16, 31],
            'P' => [30, 17, 17, 30, 16, 16, 16],
            'R' => [30, 17, 17, 30, 20, 18, 17],
            'U' => [17, 17, 17, 17, 17, 17, 14],
            '!' => [4, 4, 4, 4, 4, 0, 4],
            '¡' => [4, 0, 4, 4, 4, 4, 4],
            _ => [0; 7],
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

    // ---------------- el dibujo, en coordenadas del escaneo (845 x 1240) ----------------

    /// Líneas de tensión que rodean al personaje; ondulan como en el manga.
    fn aura(l: &mut Lienzo, t: f32) {
        let lineas: [&[P]; 13] = [
            &[(215.,130.),(250.,100.),(300.,62.),(318.,85.),(370.,58.),(420.,72.),(445.,55.),(500.,70.),(525.,62.),(560.,100.),(590.,92.),(645.,115.)],
            &[(150.,248.),(210.,180.),(240.,190.),(285.,140.),(320.,150.),(380.,100.),(420.,125.),(480.,108.),(500.,135.),(550.,140.),(600.,190.)],
            &[(215.,215.),(275.,180.),(300.,190.),(360.,140.),(400.,160.),(450.,140.),(470.,165.),(540.,175.),(575.,210.)],
            &[(150.,260.),(135.,300.),(128.,340.)],
            &[(138.,362.),(122.,420.),(127.,505.),(150.,535.),(218.,578.)],
            &[(605.,235.),(640.,290.),(645.,330.),(668.,420.),(665.,470.),(715.,520.),(765.,600.),(772.,700.),(758.,800.),(775.,985.),(830.,1000.)],
            &[(580.,200.),(625.,285.),(628.,370.),(635.,480.),(620.,505.),(570.,545.)],
            &[(110.,535.),(60.,560.),(25.,640.),(18.,760.),(20.,900.),(28.,1050.),(50.,1190.)],
            &[(115.,565.),(75.,590.),(50.,660.),(45.,800.),(55.,950.),(65.,1090.),(100.,1180.)],
            &[(150.,575.),(100.,600.),(80.,660.),(66.,790.),(80.,920.),(120.,1040.)],
            &[(560.,525.),(620.,520.),(690.,560.),(730.,615.),(742.,720.),(730.,830.),(750.,975.)],
            &[(668.,470.),(725.,495.),(800.,580.),(815.,700.),(800.,850.),(815.,960.),(835.,1010.)],
            &[(150.,300.),(172.,370.),(160.,455.),(178.,520.),(230.,575.)],
        ];
        for (i, linea) in lineas.iter().enumerate() {
            let onda: Vec<P> = linea
                .iter()
                .enumerate()
                .map(|(k, p)| (p.0 + (t * 34.0 + k as f32 * 1.9 + i as f32).sin() * 7.0, p.1))
                .collect();
            let color = [PAPEL, ROSA, MAGENTA][(i + (t * 8.0) as usize) % 3];
            l.trazo(&onda, 13.0, color);
        }
    }

    /// Los letreros japoneses de la hoja, trazo a trazo.
    fn letreros(l: &mut Lienzo, t: f32, cuantos: usize) {
        let grupos: [&[&[P]]; 6] = [
            &[&[(143.,62.),(185.,108.),(215.,80.)], &[(160.,50.),(200.,32.)], &[(172.,75.),(205.,55.)], &[(228.,15.),(245.,32.)], &[(250.,0.),(268.,15.)]],
            &[&[(65.,102.),(50.,160.)], &[(78.,130.),(138.,140.),(62.,240.)], &[(88.,158.),(78.,215.),(40.,335.)], &[(62.,215.),(95.,235.)]],
            &[&[(68.,375.),(30.,450.),(68.,520.)], &[(48.,420.),(88.,385.),(70.,470.)], &[(25.,465.),(38.,495.)], &[(95.,465.),(105.,490.)]],
            &[&[(588.,42.),(650.,30.)], &[(652.,8.),(622.,80.)], &[(625.,20.),(660.,62.)], &[(690.,72.),(705.,92.)], &[(730.,75.),(755.,95.)]],
            &[&[(678.,140.),(730.,108.),(775.,150.)], &[(678.,170.),(760.,162.)], &[(712.,135.),(705.,235.)], &[(675.,200.),(672.,245.),(752.,240.),(755.,215.)], &[(690.,200.),(735.,195.)]],
            &[&[(705.,295.),(695.,435.),(778.,480.)], &[(700.,370.),(760.,350.)], &[(765.,330.),(810.,320.),(795.,388.)], &[(760.,345.),(790.,360.)], &[(757.,270.),(800.,275.)], &[(820.,405.),(808.,430.)]],
        ];
        for (i, grupo) in grupos.iter().take(cuantos).enumerate() {
            let dx = (t * 47.0 + i as f32 * 2.0).sin() * 6.0;
            let dy = (t * 39.0 + i as f32).cos() * 6.0;
            for (radio, color) in [(30.0, PAPEL), (15.0, MAGENTA)] {
                for s in grupo.iter() {
                    let movido: Vec<P> = s.iter().map(|p| (p.0 + dx, p.1 + dy)).collect();
                    l.trazo(&movido, radio, color);
                }
            }
        }
    }

    fn contorno(l: &mut Lienzo, pol: &[P]) {
        l.trazo(pol, 30.0, PAPEL);
        l.relleno(pol, PAPEL);
    }

    /// `miedo` (0..1) encoge las pupilas y acentúa el temblor.
    fn personaje(l: &mut Lienzo, t: f32, miedo: f32) {
        // manos asomando detrás de los brazos
        let tic = (t * 55.0).sin() * 4.0 * (0.4 + miedo);
        let manos: [&[P]; 2] = [
            &[(135.,1035.),(108.,1045.),(95.,1085.),(70.,1105.),(85.,1135.),(92.,1165.),(120.,1190.),(150.,1200.),(160.,1100.)],
            &[(720.,1050.),(765.,1062.),(790.,1052.),(825.,1075.),(832.,1120.),(815.,1150.),(820.,1175.),(775.,1215.),(735.,1210.)],
        ];
        for mano in manos {
            let m: Vec<P> = mano.iter().map(|p| (p.0, p.1 + tic)).collect();
            contorno(l, &m);
            l.trama(&m, ROSA, 0.9, 0.55);
            l.trazo(&m, 13.0, TINTA);
        }
        for (a, b) in [((100.,1095.),(135.,1150.)), ((95.,1135.),(130.,1180.)), ((790.,1065.),(755.,1140.)), ((815.,1095.),(775.,1170.))] {
            l.trazo(&[(a.0, a.1 + tic), (b.0, b.1 + tic)], 8.0, TINTA);
        }

        // torso y brazos
        let torso: &[P] = &[(285.,605.),(215.,605.),(160.,600.),(115.,615.),(95.,660.),(68.,800.),(85.,880.),(110.,990.),(140.,1120.),(155.,1240.),(720.,1240.),(745.,1110.),(765.,1000.),(755.,850.),(745.,740.),(735.,640.),(700.,590.),(665.,555.),(600.,575.),(540.,600.),(500.,625.),(470.,690.),(400.,720.),(320.,680.)];
        contorno(l, torso);
        l.trama(&[(68.,800.),(115.,615.),(170.,605.),(130.,720.),(125.,900.),(150.,1100.),(140.,1120.),(85.,880.)], ROSA, 0.75, 0.25);
        l.trama(&[(690.,600.),(735.,640.),(755.,850.),(765.,1000.),(720.,1110.),(700.,900.),(690.,700.)], ROSA, 0.6, 0.2);
        l.trama(&[(605.,850.),(630.,860.),(610.,1000.),(640.,1150.),(600.,1180.),(585.,1020.)], VINO, 0.2, 0.55);
        l.trama(&[(195.,800.),(235.,900.),(290.,1000.),(300.,1100.),(255.,1080.),(215.,940.)], VINO, 0.15, 0.5);
        // marcador rosa
        for (a, b) in [((165.,672.),(238.,640.)), ((172.,702.),(255.,668.)), ((180.,718.),(215.,705.)), ((625.,625.),(678.,645.)), ((628.,660.),(682.,680.)), ((630.,692.),(668.,708.)), ((130.,770.),(150.,985.)), ((320.,1145.),(420.,1190.)), ((452.,1192.),(525.,1150.))] {
            l.trazo(&[a, b], 13.0, ROSA);
        }
        l.trazo(&[(285.,605.),(215.,605.),(160.,600.),(115.,615.),(95.,660.),(68.,800.),(85.,880.),(110.,990.),(140.,1120.),(150.,1190.)], 15.0, TINTA);
        l.trazo(&[(500.,625.),(540.,600.),(600.,575.),(665.,555.),(700.,590.),(735.,640.),(745.,740.),(755.,850.),(765.,1000.),(745.,1110.),(722.,1210.)], 15.0, TINTA);
        l.trazo(&[(195.,780.),(215.,880.),(240.,940.),(250.,1050.),(275.,1190.),(285.,1240.)], 13.0, TINTA);
        l.trazo(&[(628.,735.),(625.,870.),(610.,960.),(625.,1070.),(655.,1180.),(660.,1240.)], 13.0, TINTA);
        l.relleno(&[(170.,752.),(228.,768.),(200.,775.),(205.,795.),(188.,775.)], TINTA);
        l.relleno(&[(622.,728.),(668.,718.),(645.,730.),(625.,752.)], TINTA);
        l.rayado((240.,955.), (6.,10.), (38.,22.), 9, TINTA);
        l.rayado((526.,945.), (10.,-6.), (22.,30.), 8, TINTA);
        l.rayado((690.,775.), (-3.,16.), (18.,-22.), 9, TINTA);
        l.rayado((700.,985.), (4.,9.), (22.,-14.), 6, TINTA);
        l.rayado((700.,1155.), (2.,11.), (32.,4.), 5, TINTA);
        for s in [&[(450.,1060.),(500.,1040.),(535.,1005.),(550.,985.)][..], &[(378.,1055.),(450.,1105.),(520.,1125.)], &[(315.,1100.),(360.,1115.)]] {
            l.trazo(s, 5.0, TINTA);
        }
        // pantalón
        let pantalon: &[P] = &[(272.,1145.),(330.,1175.),(420.,1205.),(520.,1195.),(590.,1185.),(652.,1130.),(662.,1240.),(285.,1240.)];
        l.relleno(pantalon, TINTA);
        l.trama(pantalon, VINO, 0.5, 0.0);

        // cuello y escote con canalé
        let cuello: &[P] = &[(315.,590.),(308.,640.),(365.,690.),(420.,700.),(462.,665.),(490.,620.),(488.,590.)];
        l.relleno(cuello, PAPEL);
        l.trama(cuello, MAGENTA, 0.9, 0.2);
        l.rayado((322.,645.), (13.,3.), (6.,30.), 11, VINO);
        l.trazo(&[(295.,635.),(325.,700.),(375.,745.),(415.,772.),(455.,720.),(490.,660.),(502.,615.)], 8.0, TINTA);
        l.trazo(&[(320.,625.),(350.,678.),(400.,708.),(445.,690.),(480.,610.)], 7.0, TINTA);
        for (a, b) in [((302.,648.),(322.,634.)), ((318.,680.),(336.,660.)), ((340.,712.),(355.,684.)), ((368.,738.),(378.,702.)), ((395.,758.),(402.,710.)), ((418.,765.),(420.,708.)), ((438.,740.),(432.,698.)), ((462.,710.),(448.,685.)), ((480.,680.),(462.,662.)), ((495.,650.),(475.,635.))] {
            l.trazo(&[a, b], 5.0, TINTA);
        }
        l.trazo(&[(414.,772.),(420.,840.),(429.,905.)], 5.0, TINTA);
        for (x, y) in [(431.,808.), (441.,862.)] {
            let b = ovalo(x, y, 5.0, 11.0);
            l.relleno(&b, VINO);
            l.trazo(&b, 4.0, TINTA);
        }
        l.rayado((492.,645.), (10.,-7.), (30.,22.), 10, TINTA);

        // cabeza temblorosa: todo lo de arriba se desplaza junto
        let guardado = l.centro;
        let v = (t * 63.0).sin() * (1.5 + 5.0 * miedo);
        l.centro.0 -= v;

        // orejas
        let orejas: [&[P]; 2] = [
            &[(225.,440.),(200.,410.),(178.,420.),(172.,460.),(182.,500.),(205.,530.),(225.,528.),(232.,490.)],
            &[(545.,430.),(565.,400.),(592.,397.),(600.,430.),(588.,490.),(565.,525.),(538.,528.),(535.,480.)],
        ];
        for o in orejas {
            contorno(l, o);
            l.trama(o, ROSA, 0.8, 0.5);
            l.trazo(o, 10.0, TINTA);
        }
        l.rayado((190.,440.), (1.,11.), (22.,14.), 7, VINO);
        l.rayado((556.,430.), (0.,11.), (28.,-16.), 7, VINO);

        // cara
        let cara: &[P] = &[(228.,330.),(225.,400.),(222.,500.),(235.,560.),(270.,590.),(325.,625.),(375.,655.),(400.,662.),(440.,650.),(485.,615.),(525.,575.),(545.,520.),(555.,430.),(552.,330.),(480.,270.),(380.,250.),(290.,270.)];
        contorno(l, cara);
        // sombra rosa intensa alrededor de los ojos
        l.trama(&[(232.,330.),(390.,295.),(550.,340.),(545.,420.),(500.,500.),(440.,480.),(400.,515.),(355.,495.),(290.,505.),(235.,455.)], ROSA, 1.0, 0.65);
        l.trama(&[(240.,345.),(390.,320.),(540.,355.),(520.,400.),(440.,395.),(390.,370.),(330.,395.),(250.,400.)], MAGENTA, 0.85, 0.35);
        l.trama(&[(262.,540.),(330.,565.),(400.,580.),(470.,560.),(525.,540.),(490.,600.),(440.,590.),(390.,620.),(340.,600.),(290.,580.)], ROSA, 0.85, 0.6);
        l.trama(&[(375.,370.),(410.,360.),(420.,470.),(385.,500.),(370.,470.)], VINO, 0.55, 0.1);
        for (a, b) in [((265.,525.),(300.,505.)), ((480.,545.),(540.,505.)), ((285.,565.),(325.,590.)), ((460.,505.),(505.,490.)), ((330.,330.),(385.,315.))] {
            l.trazo(&[a, b], 12.0, ROSA);
        }
        l.trazo(cara_borde(), 12.0, TINTA);
        l.rayado((268.,478.), (11.,4.), (22.,18.), 7, VINO);
        l.rayado((437.,478.), (11.,-2.), (-10.,26.), 8, VINO);
        l.rayado((262.,362.), (9.,-5.), (14.,22.), 6, TINTA);
        l.rayado((470.,345.), (11.,5.), (-10.,24.), 6, TINTA);
        l.rayado((360.,390.), (7.,-3.), (14.,24.), 6, VINO);
        l.rayado((358.,625.), (11.,0.), (10.,20.), 7, TINTA);

        // cejas y arrugas
        l.relleno(&[(262.,388.),(285.,375.),(330.,362.),(348.,368.),(340.,383.),(300.,385.)], TINTA);
        l.relleno(&[(428.,345.),(450.,348.),(498.,368.),(515.,385.),(470.,378.),(435.,366.)], TINTA);
        for s in [&[(368.,362.),(362.,385.),(368.,400.)][..], &[(388.,360.),(383.,378.)], &[(398.,365.),(405.,385.)], &[(295.,345.),(330.,335.),(355.,345.)], &[(430.,325.),(470.,330.),(510.,355.)]] {
            l.trazo(s, 5.0, TINTA);
        }

        // ojos enormes, pupilas que se encogen y vibran
        let r = 24.0 - 13.0 * miedo;
        let jx = (t * 71.0).sin() * (1.0 + 4.0 * miedo);
        for (ex, ey, px, py) in [(308.0f32, 440.0f32, 312.0f32, 442.0f32), (475.0, 433.0, 468.0, 432.0)] {
            l.trazo(&ovalo(ex, ey, 52.0, 50.0), 5.0, TINTA);
            let ojo = ovalo(ex, ey, 40.0, 40.0);
            l.relleno(&ojo, PAPEL);
            l.trazo(&ojo, 10.0, TINTA);
            l.relleno(&ovalo(px + jx, py, r, r), TINTA);
            l.relleno(&ovalo(px + jx + r * 0.4, py - r * 0.45, r * 0.3, r * 0.3), PAPEL);
        }

        // nariz
        l.relleno(&[(352.,525.),(365.,520.),(385.,533.),(420.,532.),(436.,515.),(432.,540.),(410.,556.),(378.,557.),(360.,545.)], VINO);
        l.trazo(&[(362.,495.),(352.,522.),(365.,532.)], 6.0, TINTA);
        l.trazo(&[(432.,500.),(440.,520.),(428.,535.)], 6.0, TINTA);
        // boca ondulada que tirita
        let boca: Vec<P> = [(268.,568.),(285.,556.),(305.,556.),(322.,570.),(345.,590.),(370.,588.),(392.,578.),(415.,588.),(440.,582.),(462.,562.),(478.,558.),(495.,563.)]
            .iter()
            .enumerate()
            .map(|(i, &(x, y))| (x, y + (t * 45.0 + i as f32 * 1.7).sin() * (2.0 + 6.0 * miedo)))
            .collect();
        l.trazo(&boca, 9.0, TINTA);
        l.trazo(&[(265.,556.),(262.,575.),(275.,585.)], 6.0, TINTA);
        l.trazo(&[(490.,550.),(500.,565.),(488.,580.)], 6.0, TINTA);
        l.relleno(&[(375.,605.),(398.,598.),(418.,608.),(398.,612.)], VINO);

        // pelo: masa negra con mechones de rotulador
        let pelo: &[P] = &[(175.,420.),(170.,360.),(185.,340.),(165.,330.),(195.,300.),(180.,290.),(215.,265.),(205.,250.),(250.,235.),(245.,215.),(300.,205.),(310.,185.),(355.,195.),(380.,170.),(410.,190.),(440.,178.),(465.,200.),(505.,195.),(520.,222.),(560.,232.),(555.,252.),(600.,285.),(585.,300.),(610.,325.),(590.,335.),(595.,380.),(570.,370.),(560.,420.),(540.,400.),(528.,432.),(520.,375.),(500.,360.),(485.,335.),(455.,340.),(440.,310.),(410.,320.),(390.,295.),(360.,320.),(345.,300.),(320.,335.),(295.,330.),(280.,365.),(255.,355.),(250.,400.),(235.,385.),(232.,440.),(215.,410.),(200.,430.)];
        l.trazo(&pelo[..26], 24.0, PAPEL);
        l.relleno(pelo, TINTA);
        l.trama(&[(245.,330.),(390.,270.),(530.,340.),(490.,335.),(440.,310.),(390.,295.),(345.,300.),(295.,330.),(255.,355.)], MAGENTA, 0.0, 0.8);
        for i in 0..34 {
            let k = azar(i, 5, 0);
            let x = 190.0 + i as f32 * 12.0;
            let arco = ((x - 390.0) / 200.0).powi(2);
            let y = 190.0 + arco * 120.0 + k * 25.0;
            l.trazo(&[(x + 14.0, y), (x - 12.0, y + 38.0)], 11.0, TINTA);
        }
        l.rayado((280.,320.), (17.,-4.), (20.,-30.), 6, VINO);
        l.centro = guardado;
    }

    fn cara_borde() -> &'static [P] {
        &[(228.,390.),(222.,500.),(235.,560.),(270.,590.),(325.,625.),(375.,655.),(400.,662.),(440.,650.),(485.,615.),(525.,575.),(545.,520.),(553.,430.)]
    }

    // ---------------- montaje ----------------

    /// Devuelve la imagen RGBA (w x h) del instante `t`, entre 0 y 5 s.
    pub fn cuadro(t: f32, w: i32, h: i32) -> Vec<u8> {
        // (inicio del plano, centro, alto visible del dibujo)
        let (inicio, centro, visible): (f32, P, f32) = if t < 2.1 {
            (0.45, (420.0, 600.0), 1180.0 - (t - 0.45).max(0.0) * 60.0)
        } else if t < 3.1 {
            (2.1, (392.0, 455.0), 440.0 - (t - 2.1) * 50.0)
        } else if t < 4.1 {
            (3.1, (400.0, 560.0), 640.0 - (t - 3.1) * 60.0)
        } else {
            // embestida: la cámara se mete en la pupila
            let k = ((t - 4.1) / 0.9).clamp(0.0, 1.0);
            let a = (k * 2.0).min(1.0);
            let c = (420.0 + (312.0 - 420.0) * a, 560.0 + (442.0 - 560.0) * a);
            (4.1, c, 1100.0 * (1.0 - k).powf(2.6) + 40.0)
        };
        let edad = (t - inicio).max(0.0);
        let entrada = 1.0 + 0.45 * (-edad * 11.0).exp() * (edad * 26.0).cos();
        let golpe = 34.0 * (-edad * 7.0).exp() + 3.0;
        let mut l = Lienzo {
            w,
            h,
            px: vec![NEGRO; (w * h) as usize],
            escala: h as f32 / visible * entrada,
            centro: (centro.0 + golpe * (t * 65.0).sin(), centro.1 + golpe * (t * 93.0).cos()),
            boil: (t * 12.0) as i32,
        };

        // fondo negro granulado
        let grano = (t * 20.0) as i32;
        for y in 0..h {
            for x in 0..w {
                if azar(x, y, grano) < 0.17 {
                    l.punto(x, y, GRANO);
                }
            }
        }

        // líneas de velocidad al entrar en cada plano
        if t >= 0.45 && (edad < 0.45 || t > 4.1) {
            let semilla = (t * 15.0) as i32;
            let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
            let fin = (cx * cx + cy * cy).sqrt();
            for i in 0..56 {
                let a = (i as f32 + azar(i, semilla, 3)) / 56.0 * std::f32::consts::TAU;
                let mut r = h as f32 * (0.45 + 0.25 * azar(i, semilla, 4));
                while r < fin {
                    let color = if i % 3 == 0 { ROSA } else { PAPEL };
                    l.punto((cx + a.cos() * r) as i32, (cy + a.sin() * r) as i32, color);
                    r += 0.7;
                }
            }
        }

        if t < 0.45 {
            // los letreros aparecen uno a uno sobre el negro
            letreros(&mut l, t, (t / 0.07) as usize + 1);
        } else {
            let miedo = ((t - 2.1) / 0.5).clamp(0.0, 1.0);
            aura(&mut l, t);
            personaje(&mut l, t, miedo);
            letreros(&mut l, t, 6);
        }

        // gotas de sudor
        if (2.1..4.1).contains(&t) {
            for (x, y, fase) in [(240.0f32, 350.0f32, 0.0f32), (535.0, 370.0, 0.45), (215.0, 500.0, 0.7)] {
                let f = (t * 1.8 + fase).fract();
                let y = y + f * f * 130.0;
                let gota = [(x, y - 26.0), (x + 13.0, y), (x + 8.0, y + 11.0), (x - 8.0, y + 11.0), (x - 13.0, y)];
                l.relleno(&gota, PAPEL);
                l.trama(&gota, ROSA, 0.0, 0.7);
                l.trazo(&[gota[0], gota[1], gota[2], gota[3], gota[4], gota[0]], 6.0, TINTA);
            }
        }

        if (2.4..3.1).contains(&t) {
            l.rotulo("¡GLUP!", t - 2.4);
        }
        if (3.35..4.1).contains(&t) {
            l.rotulo("¡BRRR!", t - 3.35);
        }

        // destello al aparecer y fundido punteado a negro al final
        let fundido = ((t - 4.7) / 0.27).clamp(0.0, 1.0);
        let destello = (0.45..0.5).contains(&t);
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let mut c = l.px[(y * w + x) as usize];
                if destello {
                    c = if c == PAPEL { TINTA } else { PAPEL };
                }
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
    fn cada_instante_produce_una_imagen_completa() {
        for i in 0..=50 {
            let imagen = dibujo::cuadro(i as f32 * 0.1, 160, 90);
            assert_eq!(imagen.len(), 160 * 90 * 4);
        }
    }
}
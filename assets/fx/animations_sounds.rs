// Efectos de sonido sintetizados para las animaciones. Solo usa `std`.
// Cada función devuelve un WAV (mono, 16 bits) con la pista completa,
// sincronizada con el segundo 0 de su animación.
//
// ```ignore
// // Al arrancar la animación (una sola vez, no en cada fotograma):
// let datos = ggez::audio::SoundData::from_bytes(&fx::intro());
// let mut s = ggez::audio::Source::from_data(ctx, datos)?;
// s.play_detached(ctx)?; // requiere `use ggez::audio::SoundSource;`
// ```

use std::f32::consts::TAU as TAU_ANIMACION;

const FS: f32 = 44_100.0;

#[derive(Clone, Copy)]
enum Onda {
    Seno,
    Cuadrada,
    Triangulo,
}

struct Pista {
    m: Vec<f32>,
    semilla: u32,
}

impl Pista {
    fn new(segundos: f32) -> Self {
        Pista { m: vec![0.0; (segundos * FS) as usize], semilla: 0x1234_5678 }
    }

    fn azar(&mut self) -> f32 {
        self.semilla ^= self.semilla << 13;
        self.semilla ^= self.semilla >> 17;
        self.semilla ^= self.semilla << 5;
        self.semilla as f32 / u32::MAX as f32 * 2.0 - 1.0
    }

    /// Suma una señal desde `t0`; `f` recibe el tiempo local y el progreso 0..1.
    fn sumar(&mut self, t0: f32, dur: f32, mut f: impl FnMut(&mut Self, f32, f32) -> f32) {
        let inicio = (t0 * FS) as usize;
        let n = (dur * FS) as usize;
        for i in 0..n {
            if inicio + i >= self.m.len() {
                break;
            }
            let v = f(self, i as f32 / FS, i as f32 / n as f32);
            self.m[inicio + i] += v;
        }
    }

    /// Tono con barrido de `f0` a `f1` Hz que se apaga.
    fn tono(&mut self, t0: f32, dur: f32, f0: f32, f1: f32, vol: f32, onda: Onda) {
        let mut fase = 0.0_f32;
        self.sumar(t0, dur, |_, t, p| {
            fase = (fase + (f0 + (f1 - f0) * p) / FS).fract();
            let v = match onda {
                Onda::Seno => (TAU_ANIMACION * fase).sin(),
                Onda::Cuadrada => 0.6 * (3.0 * (TAU_ANIMACION * fase).sin()).tanh(), // bordes redondeados
                Onda::Triangulo => 4.0 * (fase - 0.5).abs() - 1.0,
            };
            v * vol * (t / 0.005).min(1.0) * (1.0 - p).powf(1.5)
        });
    }

    /// Ruido filtrado; `c0`..`c1` es la apertura del filtro (0 = sordo, 1 = brillante).
    /// Con `sube` el volumen crece hasta el final (para embestidas).
    fn ruido(&mut self, t0: f32, dur: f32, c0: f32, c1: f32, vol: f32, sube: bool) {
        let mut y = 0.0_f32;
        self.sumar(t0, dur, |s, _, p| {
            y += (c0 + (c1 - c0) * p) * (s.azar() - y);
            let env = if sube {
                p * p * ((1.0 - p) * 20.0).min(1.0)
            } else {
                (p * 30.0).min(1.0) * (1.0 - p).powi(2)
            };
            y * vol * env
        });
    }

    /// Impacto grave con chasquido.
    fn golpe(&mut self, t0: f32, fuerza: f32) {
        self.tono(t0, 0.25, 150.0, 40.0, 0.9 * fuerza, Onda::Seno);
        self.ruido(t0, 0.08, 0.6, 0.1, 0.6 * fuerza, false);
    }

    /// Latido "tu-tum".
    fn latido(&mut self, t0: f32, fuerza: f32) {
        self.tono(t0, 0.14, 85.0, 45.0, 0.8 * fuerza, Onda::Seno);
        self.tono(t0 + 0.13, 0.16, 70.0, 38.0, 0.6 * fuerza, Onda::Seno);
    }

    /// Gota de agua (sudor o lágrima).
    fn gota(&mut self, t0: f32, vol: f32) {
        self.tono(t0, 0.09, 600.0, 1500.0, vol, Onda::Seno);
    }

    /// Bofetada: chasquido seco y agudo, casi sin graves.
    fn palmada(&mut self, t0: f32) {
        self.ruido(t0, 0.05, 1.0, 0.8, 1.6, false);
        self.ruido(t0 + 0.012, 0.16, 0.6, 0.2, 0.9, false);
        self.tono(t0, 0.07, 320.0, 140.0, 0.5, Onda::Triangulo);
    }

    /// Voz corta sin palabras: cuerdas vocales + aliento, filtradas por dos
    /// resonancias de la boca (`f1`, `f2`), con el tono yendo de `h0` a `h1`.
    fn voz(&mut self, t0: f32, dur: f32, h0: f32, h1: f32, f1: f32, f2: f32, vol: f32) {
        let mut fase = 0.0_f32;
        let mut r = [[0.0_f32; 2]; 2];
        self.sumar(t0, dur, |s, t, p| {
            fase = (fase + (h0 + (h1 - h0) * p) / FS).fract();
            let fuente = (1.0 - 2.0 * fase) + 0.35 * s.azar();
            let mut salida = 0.0;
            for (k, (f, peso)) in [(f1, 1.0), (f2, 0.5)].into_iter().enumerate() {
                let q = (-TAU_ANIMACION * 110.0 / FS).exp();
                let y = (1.0 - q) * fuente + 2.0 * q * (TAU_ANIMACION * f / FS).cos() * r[k][0] - q * q * r[k][1];
                r[k] = [y, r[k][0]];
                salida += y * peso;
            }
            salida * vol * (t / 0.02).min(1.0) * (1.0 - p).powf(1.2)
        });
    }

    /// Pisada: talón y luego punta, apagada como una suela de goma.
    fn pisada(&mut self, t0: f32, fuerza: f32) {
        self.ruido(t0, 0.06, 0.18, 0.04, 2.2 * fuerza, false);
        self.ruido(t0 + 0.022, 0.07, 0.4, 0.1, 0.8 * fuerza, false);
        self.tono(t0, 0.04, 110.0, 70.0, 0.25 * fuerza, Onda::Seno);
    }

    /// Onda de choque: grave y larga.
    fn explosion(&mut self, t0: f32) {
        self.tono(t0, 0.9, 110.0, 28.0, 1.0, Onda::Seno);
        self.ruido(t0, 0.9, 0.25, 0.01, 1.2, false);
    }

    /// Reverberación sencilla (ecos cortos realimentados) entre `a` y `b` segundos.
    fn eco(&mut self, a: f32, b: f32, mezcla: f32) {
        let i0 = ((a * FS) as usize).min(self.m.len());
        let i1 = ((b * FS) as usize).min(self.m.len());
        let seco = self.m[i0..i1].to_vec();
        for retardo in [0.0297_f32, 0.0371, 0.0533, 0.0797] {
            let d = (retardo * FS) as usize;
            let mut cola = vec![0.0_f32; seco.len()];
            for i in d..seco.len() {
                cola[i] = seco[i - d] + 0.6 * cola[i - d];
                self.m[i0 + i] += cola[i] * mezcla * 0.25;
            }
        }
    }

    fn wav(mut self) -> Vec<u8> {
        // iguala el volumen percibido (RMS de lo que suena) entre pistas
        let (suma, n) = self
            .m
            .iter()
            .filter(|v| v.abs() > 0.01)
            .fold((0.0_f32, 0_u32), |(s, n), v| (s + v * v, n + 1));
        let gan = 0.16 / (suma / n.max(1) as f32).sqrt().max(0.02);
        let fin = self.m.len();
        for (i, v) in self.m.iter_mut().enumerate() {
            // limitador suave y fundido de 10 ms para evitar chasquidos
            *v = (*v * gan).tanh() * 0.9 * ((fin - i) as f32 / (0.01 * FS)).min(1.0);
        }
        let datos = (self.m.len() * 2) as u32;
        let mut w = Vec::with_capacity(44 + datos as usize);
        w.extend_from_slice(b"RIFF");
        w.extend_from_slice(&(36 + datos).to_le_bytes());
        w.extend_from_slice(b"WAVEfmt ");
        w.extend_from_slice(&16_u32.to_le_bytes());
        w.extend_from_slice(&1_u16.to_le_bytes()); // PCM
        w.extend_from_slice(&1_u16.to_le_bytes()); // mono
        w.extend_from_slice(&(FS as u32).to_le_bytes());
        w.extend_from_slice(&(FS as u32 * 2).to_le_bytes());
        w.extend_from_slice(&2_u16.to_le_bytes());
        w.extend_from_slice(&16_u16.to_le_bytes());
        w.extend_from_slice(b"data");
        w.extend_from_slice(&datos.to_le_bytes());
        for v in self.m {
            w.extend_from_slice(&((v * 32767.0) as i16).to_le_bytes());
        }
        w
    }
}

/// Intro del modo infinito (5 s): nervios, ¡GLUP!, ¡BRRR! y zambullida en la pupila.
pub fn intro() -> Vec<u8> {
    let mut p = Pista::new(5.0);
    for i in 0..6 {
        p.tono(i as f32 * 0.07, 0.06, 500.0 + 90.0 * i as f32, 400.0, 0.3, Onda::Cuadrada);
    }
    for t in [0.45, 2.1, 3.1] {
        p.golpe(t, 0.8);
        p.ruido(t, 0.35, 0.5, 0.05, 0.35, false);
    }
    for (i, t) in [0.9, 1.5, 2.15, 2.65, 3.15, 3.6].into_iter().enumerate() {
        p.latido(t, 0.4 + 0.1 * i as f32);
    }
    // gotas: nace una cada vez que fract(t * 1.8 + fase) vuelve a 0
    for fase in [0.0_f32, 0.45, 0.7] {
        for k in 0..12 {
            let t = (k as f32 - fase) / 1.8;
            if (2.1..4.1).contains(&t) {
                p.gota(t, 0.2);
            }
        }
    }
    p.tono(2.4, 0.22, 420.0, 90.0, 0.6, Onda::Triangulo); // ¡GLUP!
    for i in 0..14 {
        p.tono(3.35 + i as f32 * 0.05, 0.045, 190.0, 150.0, 0.3, Onda::Cuadrada); // ¡BRRR!
    }
    p.ruido(4.1, 0.85, 0.02, 0.8, 0.8, true);
    p.tono(4.1, 0.85, 80.0, 900.0, 0.25, Onda::Triangulo);
    p.golpe(4.92, 0.7);
    p.wav()
}

/// Storyboard del cansancio (18 s): un efecto por viñeta y su rótulo.
pub fn cansancio() -> Vec<u8> {
    let mut p = Pista::new(18.0);
    // cortes entre viñetas
    for t in [0.0, 3.0, 5.5, 8.5, 11.0, 14.5] {
        p.ruido(t, 0.25, 0.6, 0.05, 0.3, false);
        p.golpe(t, 0.35);
    }
    // 1. sonrisa nerviosa y ¡GLUP!
    p.tono(1.35, 0.22, 420.0, 90.0, 0.6, Onda::Triangulo);
    p.gota(2.1, 0.2);
    // 2. ¡¿QUÉ?!
    p.tono(3.2, 0.35, 300.0, 1200.0, 0.35, Onda::Cuadrada);
    p.golpe(3.2, 0.8);
    // 3. la mano sube y ¡PLAF!
    p.ruido(6.25, 0.43, 0.03, 0.4, 0.5, true);
    p.palmada(6.68);
    // 4. vacío: zumbido grave y "..."
    p.tono(8.5, 2.5, 70.0, 62.0, 0.25, Onda::Seno);
    for i in 0..3 {
        p.tono(9.38 + i as f32 * 0.35, 0.09, 700.0, 680.0, 0.2, Onda::Seno);
    }
    // 5. llanto: lágrimas y SNIF
    // una gota por cada lágrima que nace en la viñeta (misma fórmula que el dibujo)
    for fase in [0.0_f32, 0.5] {
        for k in 0..3 {
            let toma_t = (k as f32 - fase) / 2.2;
            if (0.0..1.0).contains(&toma_t) {
                p.gota(11.0 + toma_t * 3.5, 0.15);
            }
        }
    }
    for t in [12.05, 12.35] {
        p.ruido(t, 0.22, 0.05, 0.35, 0.6, true);
    }
    // 6. hastío: parpadeo y UFF...
    p.tono(14.6, 2.0, 220.0, 110.0, 0.2, Onda::Triangulo);
    p.tono(16.75, 0.07, 300.0, 180.0, 0.25, Onda::Seno);
    p.ruido(16.81, 1.1, 0.12, 0.02, 0.9, false);
    p.eco(8.5, 11.0, 0.9); // el vacío resuena
    p.wav()
}

/// Transición entre niveles: una persona que salta y cae.
/// "¡Hup!" al impulsarse, roce de ropa en el aire, pisadas y un "uf" al aterrizar.
pub fn transicion(infinito: bool) -> Vec<u8> {
    let dur = if infinito { 0.576 } else { 0.8 };
    let mut p = Pista::new(dur + 0.3);
    // impulso: pie contra el suelo y "¡hup!"
    p.pisada(0.0, 0.5);
    p.voz(0.01, 0.13, 190.0, 260.0, 600.0, 1100.0, 0.9);
    // ropa agitándose en el aire
    p.ruido(0.08, dur * 0.3, 0.12, 0.3, 0.25, false);
    p.ruido(dur * 0.35, dur * 0.3, 0.08, 0.22, 0.3, true);
    // aterrizaje y rebotes, cada vez más suaves (fracción de la transición, fuerza)
    for (frac, f) in [(0.692, 1.0), (0.834, 0.55), (0.905, 0.35), (0.94, 0.22)] {
        p.pisada(dur * frac, f);
    }
    p.ruido(dur * 0.692, 0.1, 0.25, 0.1, 0.35, false); // ropa al doblar las rodillas
    p.voz(dur * 0.71, 0.17, 165.0, 115.0, 480.0, 900.0, 0.7); // "uf"
    p.wav()
}

/// Caída al vacío (3.5 s): silbido descendente, latidos acelerando, glitch y onda de choque.
pub fn caleidoscopio() -> Vec<u8> {
    let mut p = Pista::new(3.9);
    p.tono(0.0, 3.2, 1400.0, 90.0, 0.25, Onda::Triangulo);
    p.ruido(0.0, 2.8, 0.01, 0.25, 0.5, true);
    // mismo ritmo que la animación: de 0.46 s a 0.26 s entre latidos
    let (mut t, mut n) = (0.0_f32, 1);
    while t < 2.8 {
        p.latido(t, 0.8);
        if n % 2 == 0 {
            p.tono(t, 0.05, 1800.0, 200.0, 0.2, Onda::Cuadrada);
            p.ruido(t + 0.05, 0.07, 1.0, 1.0, 0.25, false);
        }
        t += 0.46 - 0.20 * (t / 2.8);
        n += 1;
    }
    p.explosion(2.8);
    p.tono(3.2, 0.3, 500.0, 40.0, 0.35, Onda::Cuadrada); // cierre del iris
    p.eco(0.0, 3.9, 0.5);
    p.wav()
}

/// Texto de `final_juego.rs`. Actualízalo si cambias el mensaje.
const PAGINAS: [&str; 9] = [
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

fn embestida(p: &mut Pista, t: f32) {
    p.ruido(t, 2.45, 0.01, 0.7, 0.8, true);
    p.tono(t, 2.45, 60.0, 700.0, 0.25, Onda::Triangulo);
    p.golpe(t + 2.45, 1.0);
}

/// Mensaje final completo: máquina de escribir, cambios de cartela, TUM y embestida.
pub fn final_mensaje() -> Vec<u8> {
    let duraciones: Vec<f32> = PAGINAS
        .iter()
        .map(|s| {
            let n = s.chars().count() as u32;
            (n * 1000 / 24 + 1300 + n * 22) as f32 / 1000.0
        })
        .collect();
    let total = 1.5 + duraciones.iter().sum::<f32>() + 2.6;
    let mut p = Pista::new(total + 0.3);
    p.tono(0.35, 1.2, 110.0, 108.0, 0.3, Onda::Seno);
    // ambiente: zumbido y siseo de televisor viejo, creciendo poco a poco
    let ambiente = total - 2.6;
    let (mut siseo, mut fase) = (0.0_f32, 0.0_f32);
    p.sumar(0.0, ambiente, |s, t, k| {
        siseo += 0.15 * (s.azar() - siseo);
        fase = (fase + 55.0 / FS).fract();
        let borde = t.min(ambiente - t).min(1.0);
        ((TAU_ANIMACION * fase).sin() * 0.05 + siseo * 0.04) * (0.6 + 0.4 * k) * borde
    });
    let mut t = 1.5;
    for (i, (texto, &dur)) in PAGINAS.iter().zip(&duraciones).enumerate() {
        p.ruido(t, 0.18, 0.7, 0.1, 0.45, false); // la cartela entra
        p.golpe(t, 0.25);
        // un tic cada dos letras (24 por segundo), en silencio en los espacios
        for (letra, c) in texto.chars().enumerate().step_by(2) {
            if c.is_whitespace() {
                continue;
            }
            let tic = t + letra as f32 / 24.0;
            let tono = 520.0 + p.azar() * 60.0;
            let vol = 0.09 + p.azar() * 0.02;
            p.tono(tic, 0.03, tono, tono * 0.95, vol, Onda::Cuadrada);
        }
        if i == 6 {
            // página del compás: un golpe en cada "TUM" de la pantalla
            let mut l = 0.0;
            while l < dur {
                p.latido(t + l, 0.9);
                l += 1.0 / 1.6;
            }
        }
        t += dur;
    }
    embestida(&mut p, t);
    p.wav()
}

/// Solo la embestida, para cuando se llama a `saltar()` (detén antes la pista larga).
pub fn final_embestida() -> Vec<u8> {
    let mut p = Pista::new(2.9);
    embestida(&mut p, 0.0);
    p.wav()
}
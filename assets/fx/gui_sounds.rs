pub mod gui_sounds {
    use rand::Rng;
    use std::f32::consts::TAU;

    const FRECUENCIA_MUESTREO: u32 = 44_100;

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub enum EfectoGui {
        Navegar,
        Cambiar,
        Confirmar,
        Volver,
    }

    pub fn sintetizar_wav(rng: &mut impl Rng, efecto: EfectoGui) -> Vec<u8> {
        let (frecuencia, frecuencia_final, duracion, ruido, volumen) = match efecto {
            EfectoGui::Navegar => (340.0, 440.0, 0.055, 0.0, 0.20),
            EfectoGui::Cambiar => (520.0, 680.0, 0.075, 0.0, 0.24),
            EfectoGui::Confirmar => (440.0, 880.0, 0.12, 0.0, 0.25),
            EfectoGui::Volver => (420.0, 230.0, 0.10, 0.04, 0.22),
        };
        crear_wav(rng, frecuencia, frecuencia_final, duracion, ruido, volumen)
    }

    fn crear_wav(
        rng: &mut impl Rng,
        frecuencia: f32,
        frecuencia_final: f32,
        duracion: f32,
        ruido: f32,
        volumen: f32,
    ) -> Vec<u8> {
        let cantidad = ((FRECUENCIA_MUESTREO as f32 * duracion) as usize).max(1);
        let ataque = ((FRECUENCIA_MUESTREO as f32 * 0.003) as usize).max(1);
        let mut muestras = Vec::with_capacity(cantidad);
        let mut fase = 0.0;
        for indice in 0..cantidad {
            let progreso = indice as f32 / cantidad.saturating_sub(1).max(1) as f32;
            let frecuencia_actual = frecuencia + (frecuencia_final - frecuencia) * progreso;
            fase += TAU * frecuencia_actual / FRECUENCIA_MUESTREO as f32;
            let tono = fase.sin();
            let ruido_actual = rng.gen_range(-1.0..1.0) * ruido;
            let envolvente = if indice < ataque {
                indice as f32 / ataque as f32
            } else {
                1.0 - progreso
            };
            let muestra = ((tono + ruido_actual) * envolvente * volumen * i16::MAX as f32)
                .clamp(i16::MIN as f32, i16::MAX as f32) as i16;
            muestras.push(muestra);
        }

        let mut wav = Vec::with_capacity(44 + cantidad * 2);
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&((36 + cantidad * 2) as u32).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16_u32.to_le_bytes());
        wav.extend_from_slice(&1_u16.to_le_bytes());
        wav.extend_from_slice(&1_u16.to_le_bytes());
        wav.extend_from_slice(&FRECUENCIA_MUESTREO.to_le_bytes());
        wav.extend_from_slice(&(FRECUENCIA_MUESTREO * 2).to_le_bytes());
        wav.extend_from_slice(&2_u16.to_le_bytes());
        wav.extend_from_slice(&16_u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&((cantidad * 2) as u32).to_le_bytes());
        for muestra in muestras {
            wav.extend_from_slice(&muestra.to_le_bytes());
        }
        wav
    }
}

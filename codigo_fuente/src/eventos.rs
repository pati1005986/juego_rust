//! Programación de flashbacks y secuencias visuales por nivel.

pub struct EventosVisuales {
    nivel_actual: u32,
    flashback_especial: Option<(u32, f64, f64)>,
    flashback_recurrente: Option<(u32, f64)>,
    proximo_flashback_ms: f64,
    eventos_historia_habilitados: bool,
    inicio_game_over_ms: Option<f64>,
    inicio_final_juego_ms: Option<f64>,
    nivel_game_over: u32,
    modo_infinito_game_over: bool,
}

impl Default for EventosVisuales {
    fn default() -> Self {
        Self {
            nivel_actual: 1,
            flashback_especial: None,
            flashback_recurrente: None,
            proximo_flashback_ms: 5000.0,
            eventos_historia_habilitados: true,
            inicio_game_over_ms: None,
            inicio_final_juego_ms: None,
            nivel_game_over: 1,
            modo_infinito_game_over: false,
        }
    }
}

impl EventosVisuales {
    pub fn entrar_nivel(&mut self, nivel: u32, ahora_ms: f64, modo_infinito: bool) {
        self.nivel_actual = nivel;
        self.eventos_historia_habilitados = !modo_infinito;
        self.flashback_especial = None;
        self.flashback_recurrente = None;
        self.inicio_game_over_ms = None;
        self.inicio_final_juego_ms = None;
        if modo_infinito {
            return;
        }
        self.flashback_especial = match nivel {
            10 | 11 | 14 | 17 => Some((nivel, ahora_ms, ahora_ms + 3000.0)),
            20 => Some((nivel, ahora_ms, ahora_ms + 2500.0)),
            _ => None,
        };
        self.flashback_recurrente = None;
        self.proximo_flashback_ms = ahora_ms + 4500.0 + (nivel.wrapping_mul(7919) % 3500) as f64;
        self.inicio_game_over_ms = None;
    }

    pub fn actualizar(&mut self, ahora_ms: f64, jugando: bool) {
        if !jugando || !self.eventos_historia_habilitados {
            self.flashback_recurrente = None;
            return;
        }

        if self
            .flashback_recurrente
            .is_some_and(|(_, fin)| ahora_ms >= fin)
        {
            self.flashback_recurrente = None;
            self.proximo_flashback_ms =
                ahora_ms + 7000.0 + (self.nivel_actual.wrapping_mul(3571) % 7000) as f64;
        }
        if self.flashback_recurrente.is_none() && ahora_ms >= self.proximo_flashback_ms {
            let imagen = Self::imagen_flashback(self.nivel_actual);
            self.flashback_recurrente = Some((imagen, ahora_ms + 1400.0));
        }
    }

    pub fn flashback_actual(&self, ahora_ms: f64) -> Option<u32> {
        if !self.eventos_historia_habilitados {
            return None;
        }
        self.flashback_recurrente
                    .filter(|(_, fin)| ahora_ms < *fin)
                    .map(|(imagen, _)| imagen)
            }

    pub fn flashback_especial_actual(&self, ahora_ms: f64) -> Option<(u32, &'static str, f64)> {
        if !self.eventos_historia_habilitados {
            return None;
        }
        let (nivel, inicio, fin) = self.flashback_especial?;
        if ahora_ms >= fin {
            return None;
        }
        let texto = match nivel {
            10 => "Es raro, no?",
            11 => "un lugar extraño...",
            14 => "¿va parar esto?",
            17 => "ESFUERZATE MAS, NO TE RINDAS",
            20 => "SE VUELVE DIFÍCIL, VERDAD?",
            _ => return None,
        };
        Some((nivel, texto, inicio))
    }

    pub fn texto_en_curso(&self, ahora_ms: f64) -> bool {
        self.flashback_especial_actual(ahora_ms).is_some()
    }

    pub fn mostrar_caleidoscopio_game_over(&self) -> bool {
        self.inicio_game_over_ms.is_some() && self.modo_infinito_game_over
    }

    pub fn tiempo_game_over(&self, ahora_ms: f64) -> f32 {
        let inicio = self.inicio_game_over_ms.unwrap_or(ahora_ms);
        ((ahora_ms - inicio).max(0.0) / 1000.0) as f32
    }

    pub fn iniciar_game_over(&mut self, nivel: u32, ahora_ms: f64, modo_infinito: bool) {
        self.nivel_game_over = nivel;
        self.modo_infinito_game_over = modo_infinito;
        self.inicio_game_over_ms = Some(ahora_ms);
        self.inicio_final_juego_ms = None;
    }

    pub fn iniciar_final_juego(&mut self, ahora_ms: f64) {
        self.inicio_game_over_ms = None;
        self.inicio_final_juego_ms = Some(ahora_ms);
    }

    pub fn tiempo_final_juego(&self, ahora_ms: f64) -> Option<f32> {
        let inicio = self.inicio_final_juego_ms?;
        Some(((ahora_ms - inicio).max(0.0) / 1000.0) as f32)
    }

    pub fn saltar_final_juego(&mut self, ahora_ms: f64) {
        let inicio_embestida =
            crate::final_juego::DURACION_S - crate::final_juego::FINAL_S;
        self.inicio_final_juego_ms =
            Some(ahora_ms - inicio_embestida as f64 * 1000.0);
    }

    pub fn imagen_game_over(&self, ahora_ms: f64) -> Option<u32> {
        let transcurrido = (ahora_ms - self.inicio_game_over_ms?).max(0.0);
        if self.modo_infinito_game_over {
            return None;
        }
        if self.nivel_game_over >= 30 && self.nivel_game_over <= 40 {
            let secuencia = [20, 21, 22];
            let indice = ((transcurrido / 3000.0) as usize).min(secuencia.len() - 1);
            Some(secuencia[indice])
        } else if self.nivel_game_over >= 20 {
            let secuencia = [24, 25, 26];
            let indice = ((transcurrido / 3000.0) as usize).min(secuencia.len() - 1);
            Some(secuencia[indice])
        } else if self.nivel_game_over >= 10 {
            let secuencia = [7, 8, 9];
            let indice = ((transcurrido / 3000.0) as usize).min(secuencia.len() - 1);
            Some(secuencia[indice])
        } else {
            let secuencia = [1, 2, 3, 4, 12, 13];
            let indice = (self.inicio_game_over_ms.unwrap_or_default() as usize) % secuencia.len();
            Some(secuencia[indice])
        }
    }

    fn imagen_flashback(nivel: u32) -> u32 {
        match nivel {
            1..=5 => 15,
            6..=9 => 6,
            10..=19 => 5,
            20..=29 => 14,
            _ => 18,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::EventosVisuales;

    #[test]
    fn milestone_flashback_ends_after_its_duration() {
        let mut eventos = EventosVisuales::default();
        eventos.entrar_nivel(10, 1000.0, false);

        assert_eq!(eventos.flashback_especial_actual(3999.0), Some((10, "Es raro, no?", 1000.0)));
        assert_eq!(eventos.flashback_especial_actual(4000.0), None);
        assert!(eventos.texto_en_curso(3999.0));
        assert!(!eventos.texto_en_curso(4000.0));
    }

    #[test]
    fn special_story_flashbacks_start_on_their_level_and_keep_their_durations() {
        for nivel in [10, 11, 14, 17] {
            let mut eventos = EventosVisuales::default();
            eventos.entrar_nivel(nivel, 2000.0, false);

            assert!(eventos.flashback_especial_actual(2000.0).is_some());
            assert!(eventos.flashback_especial_actual(4999.0).is_some());
            assert_eq!(eventos.flashback_especial_actual(5000.0), None);
        }

        let mut eventos = EventosVisuales::default();
        eventos.entrar_nivel(20, 2000.0, false);
        assert!(eventos.flashback_especial_actual(4499.0).is_some());
        assert_eq!(eventos.flashback_especial_actual(4500.0), None);
    }

    #[test]
    fn flashback_recurrente_marca_su_intervalo_de_animacion() {
        let mut eventos = EventosVisuales::default();
        eventos.actualizar(5000.0, true);

        assert!(!eventos.texto_en_curso(5000.0));
    }

    #[test]
    fn story_events_are_disabled_in_infinite_mode() {
        let mut eventos = EventosVisuales::default();
        eventos.entrar_nivel(10, 1000.0, true);
        eventos.actualizar(5000.0, true);

        assert_eq!(eventos.flashback_especial_actual(1000.0), None);
        assert_eq!(eventos.flashback_actual(5000.0), None);
        assert!(!eventos.texto_en_curso(5000.0));
    }

    #[test]
    fn game_over_sequence_uses_level_group() {
        let mut eventos = EventosVisuales::default();
        eventos.iniciar_game_over(30, 500.0, false);

        assert_eq!(eventos.imagen_game_over(500.0), Some(20));
        assert_eq!(eventos.imagen_game_over(3500.0), Some(21));
        assert_eq!(eventos.imagen_game_over(6500.0), Some(22));

        eventos.iniciar_game_over(40, 500.0, false);
        assert_eq!(eventos.imagen_game_over(500.0), Some(20));
        assert_eq!(eventos.imagen_game_over(3500.0), Some(21));
        assert_eq!(eventos.imagen_game_over(6500.0), Some(22));
    }

    #[test]
    fn game_over_uses_scene_sequence_from_level_ten() {
        let mut eventos = EventosVisuales::default();
        eventos.iniciar_game_over(10, 0.0, false);

        assert_eq!(eventos.imagen_game_over(0.0), Some(7));
        assert_eq!(eventos.imagen_game_over(3000.0), Some(8));
        assert_eq!(eventos.imagen_game_over(6000.0), Some(9));
        assert_eq!(eventos.imagen_game_over(9000.0), Some(9));
    }

    #[test]
    fn kaleidoscope_game_over_animation_is_exclusive_to_infinite_mode() {
        let mut eventos = EventosVisuales::default();
        eventos.iniciar_game_over(25, 0.0, false);
        assert!(!eventos.mostrar_caleidoscopio_game_over());
        assert_eq!(eventos.imagen_game_over(0.0), Some(24));

        eventos.iniciar_game_over(1, 1000.0, true);
        assert!(eventos.mostrar_caleidoscopio_game_over());
        assert_eq!(eventos.imagen_game_over(1000.0), None);
        assert_eq!(eventos.tiempo_game_over(2500.0), 1.5);

        eventos.iniciar_game_over(35, 0.0, true);
        assert!(eventos.mostrar_caleidoscopio_game_over());
        assert_eq!(eventos.imagen_game_over(0.0), None);

        eventos.iniciar_game_over(35, 0.0, false);
        assert!(!eventos.mostrar_caleidoscopio_game_over());
        assert_eq!(eventos.imagen_game_over(0.0), Some(20));
    }

    #[test]
    fn story_game_over_uses_the_three_new_images_from_level_twenty_to_twenty_nine() {
        let mut eventos = EventosVisuales::default();
        eventos.iniciar_game_over(20, 0.0, false);
        assert_eq!(eventos.imagen_game_over(0.0), Some(24));
        assert_eq!(eventos.imagen_game_over(3000.0), Some(25));
        assert_eq!(eventos.imagen_game_over(6000.0), Some(26));

        eventos.iniciar_game_over(29, 0.0, false);
        assert_eq!(eventos.imagen_game_over(0.0), Some(24));
        eventos.iniciar_game_over(30, 0.0, false);
        assert_eq!(eventos.imagen_game_over(0.0), Some(20));
        eventos.iniciar_game_over(20, 0.0, true);
    }

    #[test]
    fn final_scene_clock_starts_when_the_story_is_completed() {
        let mut eventos = EventosVisuales::default();
        assert_eq!(eventos.tiempo_final_juego(1000.0), None);

        eventos.iniciar_final_juego(1000.0);
        assert_eq!(eventos.tiempo_final_juego(2500.0), Some(1.5));
    }

    #[test]
    fn entering_a_new_event_clears_the_previous_sequence_clock() {
        let mut eventos = EventosVisuales::default();
        eventos.iniciar_final_juego(1000.0);
        assert!(eventos.tiempo_final_juego(1100.0).is_some());

        eventos.entrar_nivel(20, 2000.0, false);
        assert_eq!(eventos.tiempo_final_juego(2100.0), None);

        eventos.iniciar_game_over(20, 2200.0, false);
        eventos.iniciar_final_juego(2300.0);
        assert_eq!(eventos.tiempo_final_juego(2400.0), Some(0.1));
    }
}

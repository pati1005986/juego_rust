//! Programación de flashbacks y secuencias visuales por nivel.

pub struct EventosVisuales {
    nivel_actual: u32,
    flashback_especial: Option<(u32, f64)>,
    flashback_recurrente: Option<(u32, f64)>,
    proximo_flashback_ms: f64,
    inicio_game_over_ms: Option<f64>,
    nivel_game_over: u32,
}

impl Default for EventosVisuales {
    fn default() -> Self {
        Self {
            nivel_actual: 1,
            flashback_especial: None,
            flashback_recurrente: None,
            proximo_flashback_ms: 5000.0,
            inicio_game_over_ms: None,
            nivel_game_over: 1,
        }
    }
}

impl EventosVisuales {
    pub fn entrar_nivel(&mut self, nivel: u32, ahora_ms: f64) {
        self.nivel_actual = nivel;
        self.flashback_especial = match nivel {
            1 => Some((15, ahora_ms + 2500.0)),
            6 => Some((6, ahora_ms + 2500.0)),
            10 | 11 | 14 | 17 => Some((5, ahora_ms + 3000.0)),
            20 => Some((14, ahora_ms + 2500.0)),
            30 => Some((18, ahora_ms + 2500.0)),
            _ => None,
        };
        self.flashback_recurrente = None;
        self.proximo_flashback_ms = ahora_ms + 4500.0 + (nivel.wrapping_mul(7919) % 3500) as f64;
        self.inicio_game_over_ms = None;
    }

    pub fn actualizar(&mut self, ahora_ms: f64, jugando: bool) {
        if !jugando {
            self.flashback_recurrente = None;
            return;
        }

        if self
            .flashback_recurrente
            .map_or(false, |(_, fin)| ahora_ms >= fin)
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
        self.flashback_especial
            .filter(|(_, fin)| ahora_ms < *fin)
            .map(|(imagen, _)| imagen)
            .or_else(|| {
                self.flashback_recurrente
                    .filter(|(_, fin)| ahora_ms < *fin)
                    .map(|(imagen, _)| imagen)
            })
    }

    pub fn iniciar_game_over(&mut self, nivel: u32, ahora_ms: f64) {
        self.nivel_game_over = nivel;
        self.inicio_game_over_ms = Some(ahora_ms);
    }

    pub fn imagen_game_over(&self, ahora_ms: f64) -> Option<u32> {
        let transcurrido = ahora_ms - self.inicio_game_over_ms?;
        if !(0.0..3000.0).contains(&transcurrido) {
            return None;
        }
        if self.nivel_game_over >= 30 {
            let secuencia = [20, 21, 22, 23, 24, 25, 26];
            let indice = ((transcurrido / 400.0) as usize).min(secuencia.len() - 1);
            Some(secuencia[indice])
        } else if self.nivel_game_over >= 10 {
            let secuencia = [7, 8, 9];
            Some(secuencia[(transcurrido / 1000.0) as usize])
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
        eventos.entrar_nivel(10, 1000.0);

        assert_eq!(eventos.flashback_actual(3999.0), Some(5));
        assert_ne!(eventos.flashback_actual(4000.0), Some(5));
    }

    #[test]
    fn game_over_sequence_uses_level_group() {
        let mut eventos = EventosVisuales::default();
        eventos.iniciar_game_over(30, 500.0);

        assert_eq!(eventos.imagen_game_over(500.0), Some(20));
        assert_eq!(eventos.imagen_game_over(900.0), Some(21));
        assert_eq!(eventos.imagen_game_over(3600.0), None);
    }

    #[test]
    fn game_over_uses_scene_sequence_from_level_ten() {
        let mut eventos = EventosVisuales::default();
        eventos.iniciar_game_over(10, 0.0);

        assert_eq!(eventos.imagen_game_over(0.0), Some(7));
        assert_eq!(eventos.imagen_game_over(1000.0), Some(8));
        assert_eq!(eventos.imagen_game_over(2000.0), Some(9));
    }
}

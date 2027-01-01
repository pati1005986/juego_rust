//! funciones para la localización del juego (traducción de textos).
//! 

use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Idioma {
    Espanol,
    Ingles,
}

impl Idioma {
    pub fn desde_id(id: usize) -> Self {
        if id == 1 { Self::Ingles } else { Self::Espanol }
    }

    pub fn id(self) -> usize {
        match self {
            Self::Espanol => 0,
            Self::Ingles => 1,
        }
    }

    pub fn siguiente(self) -> Self {
        match self {
            Self::Espanol => Self::Ingles,
            Self::Ingles => Self::Espanol,
        }
    }
}

static IDIOMA_ACTUAL: AtomicU8 = AtomicU8::new(0);

pub fn establecer_idioma(idioma: Idioma) {
    IDIOMA_ACTUAL.store(idioma.id() as u8, Ordering::Relaxed);
}

pub fn idioma_actual() -> Idioma {
    Idioma::desde_id(IDIOMA_ACTUAL.load(Ordering::Relaxed) as usize)
}

pub fn traducir(contenido: &str) -> String {
    if idioma_actual() == Idioma::Espanol {
        return contenido.to_string();
    }
    match contenido {
        "AJUSTES" => "SETTINGS".to_string(),
        "RESOLUCIÓN" => "RESOLUTION".to_string(),
        "VOLUMEN INTERFAZ" => "INTERFACE VOLUME".to_string(),
        "VOLUMEN MUSICA" => "MUSIC VOLUME".to_string(),
        "GRÁFICOS" => "GRAPHICS".to_string(),
        "TAMAÑO UI" => "UI SIZE".to_string(),
        "IDIOMA" => "LANGUAGE".to_string(),
        "VOLVER" => "BACK".to_string(),
        "FLECHAS: NAVEGAR / CAMBIAR     ENTER: CAMBIAR     ESC: VOLVER" =>
            "ARROWS: NAVIGATE / CHANGE     ENTER: CHANGE     ESC: BACK".to_string(),
        "BAJA" => "LOW".to_string(),
        "MEDIA" => "MEDIUM".to_string(),
        "ALTA" => "HIGH".to_string(),
        "PSICODELIA" => "PSYCHEDELIA".to_string(),
        "NO" => "OFF".to_string(),
        "SUAVE" => "SOFT".to_string(),
        "COMPLETA" => "FULL".to_string(),
        "SOLO EN ALTA" => "HIGH ONLY".to_string(),
        "ESPAÑOL" => "SPANISH".to_string(),
        "ENGLISH" => "ENGLISH".to_string(),
        "MR. PATI" | "MR PATI" => "MR. PATI".to_string(),
        "ADVERTENCIA DE FOTOSENSIBILIDAD" => "PHOTOSENSITIVITY WARNING".to_string(),
        "Este juego contiene destellos y patrones visuales." =>
            "This game contains flashes and visual patterns.".to_string(),
        "Pueden afectar a personas con epilepsia fotosensible." =>
            "They may affect people with photosensitive epilepsy.".to_string(),
        "Pulsa ENTER para continuar  ·  ESC para salir" =>
            "Press ENTER to continue  ·  ESC to exit".to_string(),
        "Nueva historia" => "New story".to_string(),
        "Modo infinito" => "Infinite mode".to_string(),
        "Modo infinito (bloqueado)" => "Infinite mode (locked)".to_string(),
        "Ajustes" => "Settings".to_string(),
        "Salir" => "Exit".to_string(),
        "A/D o flechas: mover · ESPACIO: saltar (doble salto) · SHIFT: dash · S: agacharse" =>
            "A/D or arrows: move · SPACE: jump (double jump) · SHIFT: dash · S: crouch".to_string(),
        "LO EXTRAÑO" => "THE STRANGE".to_string(),
        "EL CANSANCIO" => "THE EXHAUSTION".to_string(),
        "EL DESPERTAR" => "THE AWAKENING".to_string(),
        "¡NUEVO RÉCORD!" => "NEW RECORD!".to_string(),
        "PAUSA" => "PAUSE".to_string(),
        "Continuar" => "Continue".to_string(),
        "Menú principal" => "Main menu".to_string(),
        "GAME OVER" => "GAME OVER".to_string(),
        "ENTER / ESPACIO / R: reintentar desde el nivel 1" =>
            "ENTER / SPACE / R: retry from level 1".to_string(),
        "ESC: menú principal" => "ESC: main menu".to_string(),
        "UNA PRODUCCIÓN INDEPENDIENTE" => "AN INDEPENDENT PRODUCTION".to_string(),
        "DISEÑO Y PROGRAMACIÓN" => "DESIGN AND PROGRAMMING".to_string(),
        "ARTE Y ANIMACIÓN" => "ART AND ANIMATION".to_string(),
        "HISTORIA Y CONCEPTO" => "STORY AND CONCEPT".to_string(),
        "DISEÑO DE NIVELES" => "LEVEL DESIGN".to_string(),
        "SONIDO Y MÚSICA" => "SOUND AND MUSIC".to_string(),
        "HECHO CON" => "MADE WITH".to_string(),
        "GRACIAS POR JUGAR" => "THANKS FOR PLAYING".to_string(),
        "Gracias por llegar hasta el final" => "Thanks for reaching the end".to_string(),
        "Es raro, no?" => "Weird, isn't it?".to_string(),
        "un lugar extraño..." => "a strange place...".to_string(),
        "¿va parar esto?" => "will this ever stop?".to_string(),
        "ESFUERZATE MAS, NO TE RINDAS" => "TRY HARDER, DON'T GIVE UP".to_string(),
        "SE VUELVE DIFÍCIL, VERDAD?" => "IT GETS HARD, DOESN'T IT?".to_string(),
        "¡GLUP!" => "GULP!".to_string(),
        "¡¿QUÉ?!" => "WHAT?!".to_string(),
        "¡PLAF!" => "SPLAT!".to_string(),
        "SNIF" => "SNIFF".to_string(),
        "UFF..." => "PUFF...".to_string(),
        "¡BRRR!" => "BRRR!".to_string(),
        "TUM" => "THUMP".to_string(),
        "¿Te has enganchado, no? Este mensaje lo vas a entender cuando corresponda." =>
            "Got hooked, didn't you? You'll understand this message when the time comes.".to_string(),
        "¿De qué sirve la gente con vicios al extremo o sin vicios? De nada." =>
            "What use are people with extreme vices or no vices at all? None.".to_string(),
        "Lo que importa para que de verdad alguien se lucre de eso es que sea constante y que la sociedad no lo vea como un problema;" =>
            "What matters for someone to really profit from it is consistency and society not seeing it as a problem;".to_string(),
        "por eso se ve con buenos ojos a las personas que fuman o beben teniendo trabajos estables." =>
            "that is why people who smoke or drink while holding stable jobs are viewed favorably.".to_string(),
        "Sin embargo, a las personas sanas se les percibe como insípidas y aburridas, porque se nos vende el vicio como algo divertido o como un riesgo;" =>
            "However, healthy people are seen as bland and boring, because vice is sold to us as something fun or risky;".to_string(),
        "algo de lo que dependemos para estar en sintonía con otros seres humanos." =>
            "something we depend on to be in tune with other human beings.".to_string(),
        "Sin embargo, solo cambia el hecho de que esa sintonía la marca el mismo compás: la dependencia." =>
            "However, all that changes is that this harmony is set by the same rhythm: dependence.".to_string(),
        "Somos malos —malos con el carácter de alimentar algo nuestro, así sea a costa de los demás—," =>
            "We are bad —bad with the nature of feeding something within us, even at others' expense—,".to_string(),
        "y además es más fácil vivir con esto: es menos estresante." =>
            "and living with it is easier: it is less stressful.".to_string(),
        _ => traducir_dinamico(contenido),
    }
}

fn traducir_dinamico(contenido: &str) -> String {
    if let Some(resto) = contenido.strip_prefix("INFINITO · Nivel ") {
        return format!("INFINITE · LEVEL {resto}");
    }
    if let Some(resto) = contenido.strip_prefix("NIVEL ") {
        return format!("LEVEL {resto}");
    }
    if let Some(resto) = contenido.strip_prefix("Nivel ") {
        return format!("LEVEL {resto}");
    }
    if let Some(resto) = contenido.strip_prefix("Puntaje ") {
        if let Some((puntaje, record)) = resto.split_once("   ·   Récord ") {
            return format!("Score {puntaje}   ·   Record {record}");
        }
        return format!("Score {resto}");
    }
    if let Some(resto) = contenido.strip_prefix("COMBO x") {
        return format!("COMBO x{resto}");
    }
    if let Some(resto) = contenido.strip_prefix("Mejor combo del nivel anterior: x") {
        return format!("Best combo from previous level: x{resto}");
    }
    if let Some(resto) = contenido.strip_prefix("Continuar historia (nivel ") {
        if let Some(nivel) = resto.strip_suffix(')') {
            return format!("Continue story (level {nivel})");
        }
    }
    if let Some(resto) = contenido.strip_prefix("Récord infinito: ") {
        return format!("Infinite record: {resto}");
    }
    if let Some(resto) = contenido.strip_prefix("RECUERDO ") {
        return format!("MEMORY {resto}");
    }
    contenido.to_string()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn ingles_traduce_menu_y_valores_dinamicos() {
        establecer_idioma(Idioma::Ingles);
        assert_eq!(traducir("AJUSTES"), "SETTINGS");
        assert_eq!(traducir("Nivel 12"), "LEVEL 12");
        assert_eq!(traducir("Puntaje 99   ·   Récord 120"), "Score 99   ·   Record 120");
        establecer_idioma(Idioma::Espanol);
    }
}

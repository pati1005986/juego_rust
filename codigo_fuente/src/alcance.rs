//! Comprueba que un nivel se puede terminar, ensayando saltos con la física
//! real del jugador (sin contar con el dash, que queda como ayuda extra).

use crate::game::{ALTO, ANCHO};
use crate::physics::Plataforma;
use crate::player::{EntradaJugador, Jugador};
use rand::rngs::StdRng;

const DT: f32 = 1.0 / 60.0;
/// Momentos del vaivén de las móviles en los que se ensaya cada salto.
const FASES: usize = 4;
const CUADROS_ENTRE_FASES: usize = 120;
const CUADROS_POR_SALTO: usize = 150;
/// Cuadro en el que se pide el doble salto (`None` = salto simple).
const DOBLES: [Option<usize>; 4] = [Some(18), Some(28), None, Some(8)];

/// Cuántos de esos tiempos deben servir: así el salto no exige ser exacto.
const DOBLES_NECESARIOS: usize = 2;

/// A dónde apunta un salto: otra plataforma o la salida por la derecha.
#[derive(Clone, Copy, PartialEq)]
enum Meta {
    Plataforma(usize),
    Salida,
}

/// Ensaya un salto parado en `origen` y devuelve dónde acaba.
#[allow(clippy::too_many_arguments)]
fn ensayar(
    base: &Jugador,
    plataformas: &[Plataforma],
    origen: usize,
    inicio: f32,
    doble: Option<usize>,
    meta: Meta,
    rng: &mut StdRng,
) -> Option<Meta> {
    let mut plataformas = plataformas.to_vec();
    let mut jugador = base.clone();
    let suelo = plataformas[origen].rect_colision();
    let holgura = (suelo.ancho - jugador.rect.ancho).max(0) as f32;
    jugador.rect.x = if suelo.ancho < jugador.rect.ancho {
        suelo.centro_x() - jugador.rect.ancho / 2
    } else {
        suelo.x + (holgura * inicio) as i32
    };
    jugador.rect.fijar_abajo(suelo.arriba());
    if plataformas.iter().any(|p| jugador.rect.colisiona(&p.rect_colision())) {
        return None;
    }
    jugador.en_suelo = true;
    jugador.plataforma_actual = Some(origen);

    for cuadro in 0..CUADROS_POR_SALTO {
        if cuadro == 0 || doble == Some(cuadro) {
            jugador.solicitar_salto();
        }
        let distancia = match meta {
            Meta::Salida => 1000.0,
            Meta::Plataforma(i) => {
                (plataformas[i].rect.centro_x() - jugador.rect.centro_x()) as f32 - jugador.vel_x * 6.0
            }
        };
        let entrada = EntradaJugador {
            izquierda: distancia < -6.0,
            derecha: distancia > 6.0,
            abajo: false,
            salto_mantenido: true,
        };
        jugador.mover(&plataformas, entrada, rng);
        if jugador.rect.centro_x() >= ANCHO {
            return Some(Meta::Salida);
        }
        if jugador.rect.arriba() > ALTO || jugador.rect.derecha() < 0 {
            return None;
        }
        if cuadro > 2 && jugador.en_suelo {
            return jugador.plataforma_actual.filter(|&i| i != origen).map(Meta::Plataforma);
        }
        for plataforma in &mut plataformas {
            plataforma.actualizar(DT);
        }
    }
    None
}

/// `true` si se puede ir de la primera plataforma a la salida
/// sin apoyarse en ninguna trampa.
pub fn hay_ruta(jugador: &Jugador, plataformas: &[Plataforma], rng: &mut StdRng) -> bool {
    let mut base = jugador.clone();
    base.reiniciar_movimiento();
    base.establecer_factor_particulas(0.0);

    let mut fases = vec![plataformas.to_vec()];
    for _ in 1..FASES {
        let mut siguiente = fases[fases.len() - 1].clone();
        for _ in 0..CUADROS_ENTRE_FASES {
            siguiente.iter_mut().for_each(|p| p.actualizar(DT));
        }
        fases.push(siguiente);
    }

    let mut visitadas = vec![false; plataformas.len()];
    visitadas[0] = true;
    let mut pendientes = vec![0];
    while !pendientes.is_empty() {
        // Primero la más cercana a la salida.
        let mejor = (0..pendientes.len()).max_by_key(|&i| plataformas[pendientes[i]].rect.x).unwrap_or(0);
        let origen = pendientes.swap_remove(mejor);
        let desde = plataformas[origen].rect;

        let mut metas = Vec::new();
        if desde.derecha() > ANCHO - 450 {
            metas.push(Meta::Salida);
        }
        let mut destinos: Vec<usize> = (0..plataformas.len())
            .filter(|&i| {
                i != origen
                    && !plataformas[i].es_trampa
                    && plataformas[i].rect.izquierda() - desde.derecha() < 450
                    && desde.izquierda() - plataformas[i].rect.derecha() < 200
            })
            .collect();
        destinos.sort_by_key(|&i| -plataformas[i].rect.x);
        metas.extend(destinos.into_iter().map(Meta::Plataforma));

        for meta in metas {
            if matches!(meta, Meta::Plataforma(i) if visitadas[i]) {
                continue;
            }
            // Basta con que salga en algún momento: en suelo firme se puede esperar.
            let alcanzable = fases.iter().any(|fase| {
                let aciertos = DOBLES.iter().filter(|&&doble| {
                    [1.0, 0.0, 0.5]
                        .iter()
                        .any(|&inicio| ensayar(&base, fase, origen, inicio, doble, meta, rng) == Some(meta))
                });
                aciertos.take(DOBLES_NECESARIOS).count() == DOBLES_NECESARIOS
            });
            if alcanzable {
                match meta {
                    Meta::Salida => return true,
                    Meta::Plataforma(i) => {
                        visitadas[i] = true;
                        pendientes.push(i);
                    }
                }
            }
        }
    }
    false
}

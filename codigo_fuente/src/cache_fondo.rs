//! Caché de la malla del fondo.
//!
//! Generarla es lo más caro de cada fotograma (más de 10 ms desde el nivel 9),
//! pero su animación solo cambia `FPS_PIXEL` veces por segundo. Aquí se
//! reutiliza entre cambios, y el cuadro siguiente se prepara en otro hilo para
//! que el cambio tampoco provoque un tirón.

use crate::fondo::{self, ParticulaAbstracta};
use ggez::graphics::{Mesh, MeshBuilder};
use ggez::{Context, GameResult};
use std::thread::JoinHandle;

/// Cuadros de retraso con los que aún se aprovecha un fondo preparado.
const RETRASO_MAXIMO: i64 = 2;

/// Todo lo que determina el aspecto del fondo, salvo las partículas: avanzan
/// un píxel por cuadro y basta con actualizarlas al cambiar este.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Clave {
    pub cuadro: i64,
    pub hue: f32,
    pub gris: f32,
    pub nivel: u32,
    pub infinito: bool,
    pub bandas: usize,
    pub cantidad_particulas: usize,
}

impl Clave {
    fn siguiente(self) -> Self {
        Self {
            cuadro: self.cuadro + 1,
            ..self
        }
    }

    fn generar(&self, particulas: &[ParticulaAbstracta]) -> GameResult<MeshBuilder> {
        let mut malla = MeshBuilder::new();
        fondo::dibujar(
            &mut malla,
            fondo::tiempo_de_cuadro(self.cuadro),
            self.hue,
            self.gris,
            self.nivel,
            self.infinito,
            self.bandas,
            self.cantidad_particulas,
            particulas,
        )?;
        Ok(malla)
    }
}

#[derive(Default)]
pub struct CacheFondo {
    actual: Option<(Clave, Mesh)>,
    adelantada: Option<(Clave, JoinHandle<GameResult<MeshBuilder>>)>,
}

impl CacheFondo {
    pub fn malla(
        &mut self,
        ctx: &Context,
        clave: Clave,
        particulas: &[ParticulaAbstracta],
    ) -> GameResult<Mesh> {
        if let Some((guardada, malla)) = &self.actual {
            if *guardada == clave {
                return Ok(malla.clone());
            }
        }
        let datos = match self.recoger(clave) {
            Some(datos) => datos,
            None => clave.generar(particulas)?,
        };
        let malla = Mesh::from_data(ctx, datos.build());
        self.actual = Some((clave, malla.clone()));
        self.adelantar(clave.siguiente(), particulas.to_vec());
        Ok(malla)
    }

    /// Empieza a generar en otro hilo un fondo que se verá enseguida.
    pub fn preparar(&mut self, clave: Clave, particulas: &[ParticulaAbstracta]) {
        self.adelantar(clave, particulas.to_vec());
    }

    /// El cuadro preparado de antemano, si es de la misma escena. Se admite
    /// con un poco de retraso: no se nota y evita generarlo al momento.
    fn recoger(&mut self, clave: Clave) -> Option<MeshBuilder> {
        let (preparada, hilo) = self.adelantada.take()?;
        let retraso = clave.cuadro - preparada.cuadro;
        let misma_escena = Clave { cuadro: clave.cuadro, ..preparada } == clave;
        if !misma_escena || !(0..=RETRASO_MAXIMO).contains(&retraso) {
            return None;
        }
        hilo.join().ok()?.ok()
    }

    fn adelantar(&mut self, clave: Clave, particulas: Vec<ParticulaAbstracta>) {
        // Si el sistema no da un hilo, el cuadro se generará al pedirlo.
        self.adelantada = std::thread::Builder::new()
            .name("fondo".to_string())
            .spawn(move || clave.generar(&particulas))
            .ok()
            .map(|hilo| (clave, hilo));
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const CLAVE: Clave = Clave {
        cuadro: 100,
        hue: 0.4,
        gris: 0.5,
        nivel: 12,
        infinito: false,
        bandas: 32,
        cantidad_particulas: 0,
    };

    fn vertices(malla: &MeshBuilder) -> Vec<[f32; 2]> {
        malla.build().vertices.iter().map(|v| v.position).collect()
    }

    #[test]
    fn el_cuadro_adelantado_es_igual_al_generado_al_momento() {
        let mut cache = CacheFondo::default();
        cache.adelantar(CLAVE.siguiente(), Vec::new());
        let adelantado = cache.recoger(CLAVE.siguiente()).unwrap();
        let directo = CLAVE.siguiente().generar(&[]).unwrap();
        assert!(vertices(&adelantado) == vertices(&directo));
    }

    #[test]
    fn un_cuadro_de_otra_escena_se_descarta() {
        let mut cache = CacheFondo::default();
        cache.adelantar(CLAVE, Vec::new());
        assert!(cache.recoger(Clave { nivel: 13, ..CLAVE }).is_none());
        assert!(cache.adelantada.is_none());
    }

    #[test]
    fn un_cuadro_preparado_solo_vale_con_poco_retraso() {
        for (retraso, vale) in [(-1, false), (0, true), (RETRASO_MAXIMO, true), (RETRASO_MAXIMO + 1, false)] {
            let mut cache = CacheFondo::default();
            cache.preparar(CLAVE, &[]);
            let pedida = Clave { cuadro: CLAVE.cuadro + retraso, ..CLAVE };
            assert_eq!(cache.recoger(pedida).is_some(), vale, "retraso {retraso}");
        }
    }

    #[test]
    fn cada_cuadro_conserva_su_numero_al_pasar_a_tiempo() {
        for cuadro in 0..100_000 {
            assert_eq!(fondo::cuadro(fondo::tiempo_de_cuadro(cuadro)), cuadro);
        }
    }
}

//! Hasard reproductible : la même graine redonne la même suite de tirages.
//! L'état tient dans un entier, enregistré avec la partie.
use serde::{Deserialize, Serialize};

/// Générateur SplitMix64.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Alea(u64);

impl Alea {
    pub fn new(graine: u64) -> Self {
        Self(graine)
    }

    pub fn suivant(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Entier entre `min` et `max`, bornes comprises.
    pub fn entre(&mut self, min: i32, max: i32) -> i32 {
        debug_assert!(min <= max);
        let n = (i64::from(max) - i64::from(min) + 1) as u64;
        // Multiplication haute : biais inférieur à 2⁻³² pour de si petits intervalles.
        (i64::from(min) + ((u128::from(self.suivant()) * u128::from(n)) >> 64) as i64) as i32
    }

    pub fn d(&mut self, faces: i32) -> i32 {
        self.entre(1, faces.max(1))
    }

    pub fn pourcent(&mut self, chance: i32) -> bool {
        self.d(100) <= chance
    }

    pub fn index(&mut self, n: usize) -> usize {
        self.entre(0, n as i32 - 1) as usize
    }

    pub fn choisir<'a, T>(&mut self, liste: &'a [T]) -> &'a T {
        &liste[self.index(liste.len())]
    }

    pub fn melanger<T>(&mut self, liste: &mut [T]) {
        for i in (1..liste.len()).rev() {
            liste.swap(i, self.index(i + 1));
        }
    }

    /// Un nouveau générateur indépendant, pour créer un donjon ou simuler un combat.
    pub fn derive(&mut self) -> Alea {
        Alea(self.suivant())
    }
}

//! Les races : peuples d'un univers, avec ce que leur nature change dans les règles.
//!
//! Rien ici n'est propre au médiéval fantastique : un peuple extraterrestre se décrit de la
//! même façon. Chaque aventure a sa propre liste, tirée du thème, que le joueur corrige ou
//! complète dans les fiches « Races ».
use crate::libre::simplifier;
use crate::personnage::Genre;
use crate::regles::{Carac, Competence, NIVEAU_MAX};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Race {
    pub id: String,
    pub nom: String,
    #[serde(default)]
    pub feminin: String,
    /// Culture, caractère, place dans le monde.
    #[serde(default)]
    pub description: String,
    /// Ce qui se voit : sert au récit et aux images.
    #[serde(default)]
    pub apparence: String,
    /// Ce que la race change aux caractéristiques d'un personnage nouveau.
    #[serde(default)]
    pub caracs: BTreeMap<Carac, i32>,
    #[serde(default)]
    pub competences: BTreeMap<Competence, u8>,
    /// Les particularités, en mots.
    #[serde(default)]
    pub particularites: String,
    /// Les particularités, dans les règles.
    #[serde(default)]
    pub dons: Dons,
    #[serde(default)]
    pub prenoms: Vec<String>,
    #[serde(default)]
    pub prenoms_feminins: Vec<String>,
    /// Combien d'habitants sont de cette race, par rapport aux autres.
    #[serde(default)]
    pub part: u32,
}

/// Avantages (ou faiblesses, si négatifs) permanents d'une race.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Dons {
    /// Points de vie en plus.
    pub vie: i32,
    /// Peau épaisse, écailles, carapace : protection qui s'ajoute à l'armure.
    pub protection: i32,
    /// Agir plus tôt en combat.
    pub initiative: i32,
    /// Réserve d'énergie plus grande (deux points chacun), pour qui a appris la magie.
    pub energie: i32,
    /// Part des points de vie rendue en plus par une nuit de repos.
    pub repos: i32,
    /// Chances en plus, en perception et en discrétion, dans un donjon.
    pub penombre: i32,
}

impl Dons {
    /// Identifiant, nom, aide, minimum et maximum : pour les fiches et les textes.
    pub const TOUS: [(&'static str, &'static str, i32, i32); 6] = [
        ("vie", "Points de vie", -6, 10),
        ("protection", "Protection naturelle", 0, 2),
        ("initiative", "Initiative en combat", -3, 4),
        ("energie", "Énergie pour la magie", -1, 3),
        ("repos", "Récupération la nuit (%)", -20, 40),
        ("penombre", "Aisance dans l'obscurité (%)", -20, 20),
    ];
    pub fn valeur(&mut self, id: &str) -> Option<&mut i32> {
        Some(match id {
            "vie" => &mut self.vie,
            "protection" => &mut self.protection,
            "initiative" => &mut self.initiative,
            "energie" => &mut self.energie,
            "repos" => &mut self.repos,
            "penombre" => &mut self.penombre,
            _ => return None,
        })
    }
}

impl Race {
    pub(crate) fn borner(&mut self) {
        self.caracs.values_mut().for_each(|v| *v = (*v).clamp(-3, 3));
        self.competences.values_mut().for_each(|v| *v = (*v).min(2));
        for (id, _, min, max) in Dons::TOUS {
            let v = self.dons.valeur(id).unwrap();
            *v = (*v).clamp(min, max);
        }
    }
    pub fn accorder(&self, genre: Genre) -> String {
        genre.accorder(&self.nom, if self.feminin.is_empty() { &self.nom } else { &self.feminin }).into()
    }
    /// Applique la race à un personnage ou à un habitant qui vient d'être créé.
    pub fn marquer(&self, caracs: &mut BTreeMap<Carac, i32>, competences: &mut BTreeMap<Competence, u8>) {
        for (c, n) in &self.caracs {
            let v = caracs.entry(*c).or_insert(5);
            *v = (*v + n).clamp(1, 10);
        }
        for (c, n) in self.competences.iter().filter(|x| *x.1 > 0) {
            let v = competences.entry(*c).or_default();
            *v = (*v + n).min(NIVEAU_MAX);
        }
    }
    /// « Force +1, Agilité −1 ; Points de vie +3 »
    pub fn effets(&self, competence: impl Fn(Competence) -> String) -> String {
        let signe = |n: i32| if n < 0 { format!("−{}", -n) } else { format!("+{n}") };
        let mut v: Vec<String> = self.caracs.iter().filter(|x| *x.1 != 0).map(|(c, n)| format!("{} {}", c.nom(), signe(*n))).collect();
        v.extend(self.competences.iter().filter(|x| *x.1 > 0).map(|(c, n)| format!("{} {}", competence(*c), signe(i32::from(*n)))));
        let mut dons = self.dons;
        for (id, nom, ..) in Dons::TOUS {
            let n = *dons.valeur(id).unwrap();
            if n != 0 {
                v.push(match nom.strip_suffix(" (%)") {
                    Some(nom) => format!("{nom} {} %", signe(n)),
                    None => format!("{nom} {}", signe(n)),
                });
            }
        }
        v.join(", ")
    }
}

/// Retrouve une race par son identifiant ou par son nom, au masculin comme au féminin.
pub fn trouver_race<'a>(races: &'a [Race], quoi: &str) -> Option<&'a Race> {
    let q = simplifier(quoi);
    if q.is_empty() {
        return None;
    }
    races.iter().find(|r| r.id == q).or_else(|| races.iter().find(|r| simplifier(&r.nom) == q || simplifier(&r.feminin) == q))
}

/// Une race au hasard selon sa part, toujours la même pour une même graine.
pub(crate) fn tirer_race(races: &[Race], graine: u64) -> Option<&Race> {
    let total: u64 = races.iter().map(|r| u64::from(r.part)).sum();
    let mut n = graine.checked_rem(total)?;
    races.iter().find(|r| {
        let part = u64::from(r.part);
        let ici = n < part;
        n = n.saturating_sub(part);
        ici
    })
}

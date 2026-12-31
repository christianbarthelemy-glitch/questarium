//! Les personnages du groupe : création, points de vie, progression.
use crate::regles::*;
use crate::theme::Theme;
use crate::{Erreur, Resultat};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Points à répartir à la création.
pub const TOTAL_CARACS: i32 = 33;
pub const TOTAL_COMPETENCES: i32 = 8;

/// Pour les accords et pour les portraits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Genre {
    Feminin,
    Masculin,
    #[default]
    NonPrecise,
}

impl Genre {
    pub const TOUS: [Genre; 3] = [Genre::Feminin, Genre::Masculin, Genre::NonPrecise];
    /// Dans les fiches.
    pub fn nom(self) -> &'static str {
        match self {
            Genre::Feminin => "Féminin",
            Genre::Masculin => "Masculin",
            Genre::NonPrecise => "Non précisé",
        }
    }
    /// Pour l'IA.
    pub fn mot(self) -> &'static str {
        match self {
            Genre::Feminin => "femme",
            Genre::Masculin => "homme",
            Genre::NonPrecise => "genre non précisé",
        }
    }
    pub fn lire(s: &str) -> Option<Genre> {
        let s = crate::libre::simplifier(s);
        Genre::TOUS.into_iter().find(|g| crate::libre::simplifier(g.nom()) == s).or(match s.chars().next()? {
            'f' => Some(Genre::Feminin),
            'm' | 'h' => Some(Genre::Masculin),
            _ => None,
        })
    }
    /// « prêt » ou « prête ».
    pub fn accorder<'a>(self, masculin: &'a str, feminin: &'a str) -> &'a str {
        if self == Genre::Feminin { feminin } else { masculin }
    }
}

/// Points de vie d'un personnage du groupe, sans le réglage de sa fiche.
fn vie_de_base(constitution: i32) -> i32 {
    12 + 2 * constitution
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Etat {
    Debout,
    HorsDeCombat,
    Mort,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Personnage {
    pub nom: String,
    pub archetype: String,
    #[serde(default)]
    pub description: String,
    pub caracs: BTreeMap<Carac, i32>,
    pub competences: BTreeMap<Competence, u8>,
    /// Marques de progression, gagnées sur les réussites exceptionnelles et les échecs critiques.
    #[serde(default)]
    pub marques: BTreeMap<Competence, u8>,
    pub pv: i32,
    pub energie: i32,
    pub etat: Etat,
    pub arme: String,
    pub armure: String,
    #[serde(default)]
    pub portrait: String,
    #[serde(default)]
    pub genre: Genre,
    /// Écart voulu par le joueur, dans la fiche, avec la vie que donne la constitution.
    #[serde(default)]
    pub vie_bonus: i32,
}

/// Ce que le joueur choisit à la création.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Fiche {
    pub nom: String,
    pub archetype: String,
    #[serde(default)]
    pub genre: Genre,
    #[serde(default)]
    pub description: String,
    /// Absents : ceux de l'archétype.
    #[serde(default)]
    pub caracs: Option<BTreeMap<Carac, i32>>,
    #[serde(default)]
    pub competences: Option<BTreeMap<Competence, u8>>,
}

impl Personnage {
    pub fn creer(theme: &Theme, f: &Fiche) -> Resultat<Personnage> {
        let nom = f.nom.trim();
        if nom.is_empty() || nom.chars().count() > 40 {
            return Err(Erreur::Regle("Chaque personnage a besoin d'un nom, de 40 lettres au plus.".into()));
        }
        let a = theme
            .archetypes
            .iter()
            .find(|a| a.id == f.archetype)
            .ok_or_else(|| Erreur::Regle(format!("Archétype inconnu : {}", f.archetype)))?;
        let caracs = f.caracs.clone().unwrap_or_else(|| a.caracs.clone());
        let mut competences = f.competences.clone().unwrap_or_else(|| a.competences.clone());
        competences.retain(|_, n| *n > 0);
        if caracs.len() != 6 || caracs.values().any(|v| !(2..=9).contains(v)) || caracs.values().sum::<i32>() > TOTAL_CARACS {
            return Err(Erreur::Regle(format!(
                "{nom} : chaque caractéristique va de 2 à 9, pour un total de {TOTAL_CARACS} au plus."
            )));
        }
        if competences.values().any(|n| *n > 3) || competences.values().map(|n| i32::from(*n)).sum::<i32>() > TOTAL_COMPETENCES {
            return Err(Erreur::Regle(format!(
                "{nom} : {TOTAL_COMPETENCES} niveaux de compétence au plus au départ, et 3 au plus dans la même."
            )));
        }
        let mut p = Personnage {
            nom: nom.into(),
            archetype: theme.accorder(&a.nom, f.genre),
            description: f.description.trim().into(),
            caracs,
            competences,
            marques: BTreeMap::new(),
            pv: 0,
            energie: 0,
            etat: Etat::Debout,
            arme: a.arme.clone(),
            armure: a.armure.clone(),
            portrait: String::new(),
            genre: f.genre,
            vie_bonus: 0,
        };
        p.pv = p.pv_max();
        p.energie = p.energie_max();
        Ok(p)
    }

    pub fn carac(&self, c: Carac) -> i32 {
        self.caracs.get(&c).copied().unwrap_or(5)
    }
    pub fn niveau(&self, c: Competence) -> u8 {
        self.competences.get(&c).copied().unwrap_or(0)
    }
    pub fn pv_max(&self) -> i32 {
        (vie_de_base(self.carac(Carac::Constitution)) + self.vie_bonus).max(1)
    }
    pub fn regler_pv_max(&mut self, pv_max: i32) {
        self.vie_bonus = pv_max.clamp(1, 200) - vie_de_base(self.carac(Carac::Constitution));
        self.pv = self.pv.min(self.pv_max());
    }
    /// Nombre d'utilisations du pouvoir entre deux nuits de repos. Il faut l'avoir appris.
    pub fn energie_max(&self) -> i32 {
        match self.niveau(Competence::Pouvoir) {
            0 => 0,
            n => 2 + i32::from(n),
        }
    }
    pub fn debout(&self) -> bool {
        self.etat == Etat::Debout
    }
    pub fn vivant(&self) -> bool {
        self.etat != Etat::Mort
    }
    pub fn chance(&self, c: Competence, modificateur: i32) -> i32 {
        chance(self.carac(c.carac()), self.niveau(c), modificateur)
    }
    /// Chance sans borne, à laquelle s'ajoutent encore d'autres modificateurs.
    pub fn chance_brute(&self, c: Competence) -> i32 {
        20 + 4 * self.carac(c.carac()) + 8 * i32::from(self.niveau(c))
    }
    pub fn defense(&self) -> i32 {
        self.carac(Carac::Agilite) + 2 * i32::from(self.niveau(Competence::Esquive))
    }
    pub fn soigner(&mut self, points: i32) -> i32 {
        if !self.vivant() {
            return 0;
        }
        let avant = self.pv;
        self.pv = (self.pv + points).min(self.pv_max());
        if self.pv > 0 {
            self.etat = Etat::Debout;
        }
        self.pv - avant
    }
    pub fn blesser(&mut self, points: i32) {
        self.pv = (self.pv - points).max(0);
        if self.pv == 0 && self.vivant() {
            self.etat = Etat::HorsDeCombat;
        }
    }

    pub fn marquer(&mut self, c: Competence, issue: Issue) {
        if matches!(issue, Issue::Exceptionnelle | Issue::EchecCritique) && self.niveau(c) < NIVEAU_MAX {
            *self.marques.entry(c).or_default() += 1;
        }
    }
    pub fn marques_necessaires(&self, c: Competence) -> u8 {
        self.niveau(c) + 1
    }
    /// Après une nuit : les compétences assez marquées montent d'un niveau.
    pub fn progresser(&mut self) -> Vec<(Competence, u8)> {
        let mut gains = vec![];
        for c in Competence::TOUTES {
            let besoin = self.marques_necessaires(c);
            if self.niveau(c) < NIVEAU_MAX && self.marques.get(&c).is_some_and(|m| *m >= besoin) {
                self.marques.remove(&c);
                let n = self.niveau(c) + 1;
                self.competences.insert(c, n);
                gains.push((c, n));
            }
        }
        gains
    }
}

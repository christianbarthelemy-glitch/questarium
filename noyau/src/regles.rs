//! Règles de base : caractéristiques, compétences, difficultés et tirage à quatre issues.
use crate::hasard::Alea;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Carac {
    Force,
    Agilite,
    Constitution,
    Intelligence,
    Volonte,
    Charisme,
}

/// Nom technique, celui des fichiers.
fn id(c: impl Serialize) -> String {
    serde_json::to_value(c).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default()
}

impl Carac {
    pub fn id(self) -> String {
        id(self)
    }
    pub const TOUTES: [Carac; 6] =
        [Carac::Force, Carac::Agilite, Carac::Constitution, Carac::Intelligence, Carac::Volonte, Carac::Charisme];
    pub fn nom(self) -> &'static str {
        match self {
            Carac::Force => "Force",
            Carac::Agilite => "Agilité",
            Carac::Constitution => "Constitution",
            Carac::Intelligence => "Intelligence",
            Carac::Volonte => "Volonté",
            Carac::Charisme => "Charisme",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Competence {
    CombatRapproche,
    CombatDistance,
    Esquive,
    Athletisme,
    Discretion,
    Perception,
    Survie,
    Soins,
    Savoir,
    Artisanat,
    Persuasion,
    Intimidation,
    Tromperie,
    Commandement,
    Pouvoir,
}

use Competence::*;

impl Competence {
    pub fn id(self) -> String {
        id(self)
    }
    pub const TOUTES: [Competence; 15] = [
        CombatRapproche, CombatDistance, Esquive, Athletisme, Discretion, Perception, Survie, Soins, Savoir, Artisanat,
        Persuasion, Intimidation, Tromperie, Commandement, Pouvoir,
    ];
    /// Caractéristique associée.
    pub fn carac(self) -> Carac {
        match self {
            CombatRapproche | Athletisme => Carac::Force,
            CombatDistance | Esquive | Discretion | Artisanat => Carac::Agilite,
            Survie => Carac::Constitution,
            Perception | Soins | Savoir => Carac::Intelligence,
            Intimidation | Pouvoir => Carac::Volonte,
            Persuasion | Tromperie | Commandement => Carac::Charisme,
        }
    }
}

pub const NIVEAU_MAX: u8 = 5;
pub fn nom_niveau(n: u8) -> &'static str {
    ["jamais appris", "novice", "apprenti", "compétent", "expert", "maître"][n.min(NIVEAU_MAX) as usize]
}

/// Difficulté d'une action.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Epreuve {
    TresFacile,
    Facile,
    Normale,
    Difficile,
    Extreme,
}

impl Epreuve {
    pub fn modificateur(self) -> i32 {
        match self {
            Epreuve::TresFacile => 30,
            Epreuve::Facile => 20,
            Epreuve::Normale => 0,
            Epreuve::Difficile => -20,
            Epreuve::Extreme => -40,
        }
    }
}

/// Difficulté générale de la partie, choisie par le joueur.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Difficulte {
    Tranquille,
    Facile,
    Normal,
    Difficile,
    Surhumain,
}

impl Difficulte {
    pub const TOUTES: [Difficulte; 5] =
        [Difficulte::Tranquille, Difficulte::Facile, Difficulte::Normal, Difficulte::Difficile, Difficulte::Surhumain];
    /// Bonus ou malus à toutes les actions du groupe.
    pub fn modificateur(self) -> i32 {
        match self {
            Difficulte::Tranquille => 15,
            Difficulte::Facile => 8,
            Difficulte::Normal => 0,
            Difficulte::Difficile => -5,
            Difficulte::Surhumain => -10,
        }
    }
    /// Part des combats que le groupe, en pleine forme et sans tactique, doit gagner.
    pub fn victoires_visees(self) -> f64 {
        match self {
            Difficulte::Tranquille => 0.995,
            Difficulte::Facile => 0.98,
            Difficulte::Normal => 0.94,
            Difficulte::Difficile => 0.85,
            Difficulte::Surhumain => 0.70,
        }
    }
    /// Pour se relever après être tombé à 0 : bonus à la chance de survivre, et si un simple échec
    /// est fatal même après une victoire. Constitution moyenne : 80 % en Normal, 60 % en
    /// Difficile, 40 % en Surhumain.
    pub fn survie(self) -> (i32, bool) {
        match self {
            Difficulte::Tranquille => (15, false),
            Difficulte::Facile => (8, false),
            Difficulte::Normal => (0, true),
            Difficulte::Difficile => (-20, true),
            Difficulte::Surhumain => (-40, true),
        }
    }
    /// Part des points de vie rendue par une nuit à la belle étoile.
    pub fn repos_dehors(self) -> i32 {
        match self {
            Difficulte::Tranquille => 100,
            Difficulte::Facile => 75,
            Difficulte::Normal => 50,
            Difficulte::Difficile => 35,
            Difficulte::Surhumain => 20,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Issue {
    Exceptionnelle,
    Reussite,
    Echec,
    EchecCritique,
}

impl Issue {
    pub fn reussie(self) -> bool {
        matches!(self, Issue::Exceptionnelle | Issue::Reussite)
    }
}

/// Chance de réussite, en pourcentage, toujours entre 5 et 95.
pub fn chance(carac: i32, niveau: u8, modificateur: i32) -> i32 {
    borner(20 + 4 * carac + 8 * i32::from(niveau) + modificateur)
}

pub fn borner(chance: i32) -> i32 {
    chance.clamp(5, 95)
}

/// Lit le résultat d'un dé à cent faces : le meilleur dixième des réussites est
/// exceptionnel, le pire dixième des échecs est critique.
pub fn lire(chance: i32, de: i32) -> Issue {
    let exceptionnelle = (chance + 9) / 10;
    let critique = 100 - (100 - chance + 9) / 10;
    if de <= exceptionnelle {
        Issue::Exceptionnelle
    } else if de <= chance {
        Issue::Reussite
    } else if de <= critique {
        Issue::Echec
    } else {
        Issue::EchecCritique
    }
}

/// Un tirage, gardé au journal pour que le joueur puisse vérifier le hasard.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tirage {
    pub qui: String,
    /// Ce qui est tenté (nom de la compétence dans le thème, le plus souvent).
    pub quoi: String,
    pub chance: i32,
    pub de: i32,
    pub issue: Issue,
}

pub fn tirer(alea: &mut Alea, qui: &str, quoi: &str, chance: i32) -> Tirage {
    let chance = borner(chance);
    let de = alea.d(100);
    Tirage { qui: qui.into(), quoi: quoi.into(), chance, de, issue: lire(chance, de) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repartition(chance: i32) -> [usize; 4] {
        let mut r = [0; 4];
        for de in 1..=100 {
            r[lire(chance, de) as usize] += 1;
        }
        r
    }

    #[test]
    fn quatre_issues_du_document() {
        assert_eq!(chance(5, 0, 0), 40);
        assert_eq!(chance(8, 5, 0), 92);
        assert_eq!(repartition(40), [4, 36, 54, 6]);
        assert_eq!(repartition(48), [5, 43, 46, 6]);
        assert_eq!(repartition(68), [7, 61, 28, 4]);
        assert_eq!(repartition(92), [10, 82, 7, 1]);
    }

    #[test]
    fn chaque_issue_reste_possible() {
        for c in 5..=95 {
            let r = repartition(c);
            assert!(r[0] >= 1 && r[3] >= 1, "{c} : {r:?}");
            assert_eq!(r[0] + r[1], c as usize);
        }
        assert_eq!(chance(10, 5, 30), 95);
        assert_eq!(chance(1, 0, -40), 5);
    }

    #[test]
    fn de_equitable() {
        let mut a = Alea::new(42);
        let mut n = [0u32; 101];
        for _ in 0..1_000_000 {
            n[a.d(100) as usize] += 1;
        }
        assert_eq!(n[0], 0);
        assert!(n[1..].iter().all(|&x| (9_500..10_500).contains(&x)));
    }
}

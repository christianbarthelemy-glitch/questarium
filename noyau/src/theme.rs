//! Un thème est un fichier JSON : noms des compétences, équipement, adversaires et lieux.
//! Les valeurs sont bornées à la lecture : un thème écrit par une IA ne peut pas casser les règles.
use crate::charme::{ObjetMagique, Sort};
use crate::destin::Trame;
use crate::personnage::Genre;
use crate::race::Race;
use crate::regles::{Carac, Competence};
use crate::{Erreur, Resultat};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::LazyLock;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Theme {
    pub id: String,
    pub nom: String,
    pub description: String,
    pub monnaie: String,
    pub competences: BTreeMap<Competence, String>,
    pub archetypes: Vec<Archetype>,
    pub armes: Vec<Arme>,
    pub armures: Vec<Armure>,
    /// Nom de la potion de soins dans ce thème.
    pub remede: String,
    pub prix_remede: i32,
    pub adversaires: Vec<TypeAdversaire>,
    pub lieux: Vec<TypeLieu>,
    pub contrees: Vec<String>,
    /// Noms des contrées d'un monde d'îles.
    #[serde(default)]
    pub iles: Vec<String>,
    pub prenoms: Vec<String>,
    pub metiers: Vec<String>,
    pub temperaments: Vec<String>,
    pub objets_de_quete: Vec<String>,
    pub meteos: Vec<String>,
    pub ambiances_forteresse: Vec<String>,
    pub ambiances_grotte: Vec<String>,
    pub noms_forteresse: Vec<String>,
    pub noms_grotte: Vec<String>,
    /// Ceux de `prenoms` qui sont féminins.
    #[serde(default)]
    pub prenoms_feminins: Vec<String>,
    /// Forme féminine des métiers, tempéraments et archétypes qui en ont une.
    #[serde(default)]
    pub feminins: BTreeMap<String, String>,
    /// Compétences que donne chaque métier, la principale d'abord.
    #[serde(default)]
    pub talents: BTreeMap<String, Vec<Competence>>,
    /// Les peuples de cet univers, le plus courant d'abord.
    #[serde(default)]
    pub races: Vec<Race>,
    /// De quoi faire bouger le monde : factions, grand adversaire, secrets…
    #[serde(default)]
    pub trame: Trame,
    /// Les sorts que l'on peut apprendre, et les objets magiques que l'on peut trouver.
    #[serde(default)]
    pub sorts: Vec<Sort>,
    #[serde(default)]
    pub objets_magiques: Vec<ObjetMagique>,
    /// De quoi nommer et peupler une planète.
    #[serde(default, skip_serializing)]
    pub nature: crate::regions::TextesNature,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Archetype {
    pub id: String,
    pub nom: String,
    pub description: String,
    pub caracs: BTreeMap<Carac, i32>,
    pub competences: BTreeMap<Competence, u8>,
    pub arme: String,
    pub armure: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Arme {
    pub id: String,
    pub nom: String,
    /// Nombre de faces du dé de dégâts.
    pub de: i32,
    pub distance: bool,
    pub prix: i32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Armure {
    pub id: String,
    pub nom: String,
    pub protection: i32,
    pub prix: i32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TypeAdversaire {
    pub id: String,
    pub nom: String,
    pub pv: i32,
    /// Chance de toucher avant la défense de la cible.
    pub attaque: i32,
    pub defense: i32,
    pub de: i32,
    pub bonus: i32,
    pub armure: i32,
    pub initiative: i32,
    /// Peut-on parlementer avec lui ?
    #[serde(default)]
    pub parle: bool,
    #[serde(default)]
    pub chef: bool,
    /// route, foret, forteresse, grotte…
    pub milieux: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GenreLieu {
    Ville,
    Village,
    Sauvage,
    Donjon,
    Frontiere,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TypeLieu {
    pub genre: GenreLieu,
    pub nom: String,
    /// Milieu des adversaires qu'on y rencontre.
    #[serde(default)]
    pub milieu: String,
    pub noms: Vec<String>,
    pub descriptions: Vec<String>,
}

static INTEGRES: LazyLock<Vec<Theme>> = LazyLock::new(|| {
    let mut t = Theme::lire(include_str!("../themes/medieval-fantastique.json")).expect("thème intégré valide");
    t.trame = serde_json::from_str(include_str!("../themes/medieval-fantastique-trame.json")).expect("trame intégrée valide");
    t.nature = serde_json::from_str(include_str!("../themes/medieval-fantastique-nature.json")).expect("nature intégrée valide");
    #[derive(Deserialize)]
    struct Magie {
        sorts: Vec<Sort>,
        objets_magiques: Vec<ObjetMagique>,
    }
    let m: Magie = serde_json::from_str(include_str!("../themes/medieval-fantastique-magie.json")).expect("magie intégrée valide");
    (t.sorts, t.objets_magiques) = (m.sorts, m.objets_magiques);
    vec![t]
});

impl Theme {
    pub fn integres() -> Vec<Theme> {
        INTEGRES.clone()
    }

    pub fn trouver(id: &str) -> Resultat<Theme> {
        INTEGRES.iter().find(|t| t.id == id).cloned().ok_or_else(|| Erreur::Regle(format!("Thème inconnu : {id}")))
    }

    pub fn lire(json: &str) -> Resultat<Theme> {
        let mut t: Theme = serde_json::from_str(json)?;
        t.borner();
        t.verifier()?;
        Ok(t)
    }

    pub fn competence(&self, c: Competence) -> &str {
        self.competences.get(&c).map(String::as_str).unwrap_or("Compétence")
    }
    /// Accorde un nom de métier, de tempérament ou d'archétype. Un mot du joueur reste tel quel.
    pub fn accorder(&self, mot: &str, genre: Genre) -> String {
        let masculin = self.feminins.iter().find(|(_, f)| f.as_str() == mot).map_or(mot, |(m, _)| m.as_str());
        if genre == Genre::Feminin { self.feminins.get(masculin).cloned().unwrap_or_else(|| mot.into()) } else { masculin.into() }
    }
    pub fn genre_du_prenom(&self, nom: &str) -> Genre {
        if self.prenoms_feminins.iter().chain(self.races.iter().flat_map(|r| &r.prenoms_feminins)).any(|p| nom.starts_with(p.as_str())) {
            Genre::Feminin
        } else if self.prenoms.iter().chain(self.races.iter().flat_map(|r| &r.prenoms)).any(|p| nom.starts_with(p.as_str())) {
            Genre::Masculin
        } else {
            Genre::NonPrecise
        }
    }
    pub fn arme(&self, id: &str) -> Option<&Arme> {
        self.armes.iter().find(|a| a.id == id)
    }
    pub fn sort(&self, id: &str) -> Option<&Sort> {
        self.sorts.iter().find(|s| s.id == id)
    }
    pub fn armure(&self, id: &str) -> Option<&Armure> {
        self.armures.iter().find(|a| a.id == id)
    }

    pub(crate) fn borner(&mut self) {
        for a in &mut self.armes {
            a.de = a.de.clamp(4, 12);
            a.prix = a.prix.clamp(0, 100_000);
        }
        for a in &mut self.armures {
            a.protection = a.protection.clamp(0, 5);
            a.prix = a.prix.clamp(0, 100_000);
        }
        for a in &mut self.adversaires {
            a.pv = a.pv.clamp(3, 60);
            a.attaque = a.attaque.clamp(20, 90);
            a.defense = a.defense.clamp(0, 25);
            a.de = a.de.clamp(3, 12);
            a.bonus = a.bonus.clamp(0, 5);
            a.armure = a.armure.clamp(0, 4);
            a.initiative = a.initiative.clamp(1, 10);
        }
        self.sorts.iter_mut().for_each(Sort::borner);
        self.objets_magiques.iter_mut().for_each(ObjetMagique::borner);
        self.prix_remede = self.prix_remede.clamp(1, 1000);
        self.races.iter_mut().for_each(Race::borner);
        for a in &mut self.archetypes {
            a.caracs.values_mut().for_each(|v| *v = (*v).clamp(1, 10));
            a.competences.values_mut().for_each(|v| *v = (*v).min(3));
        }
    }

    fn verifier(&self) -> Resultat<()> {
        let non = |m: String| Err(Erreur::Regle(format!("Thème « {} » : {m}", self.nom)));
        if let Some(c) = Competence::TOUTES.iter().find(|c| !self.competences.contains_key(c)) {
            return non(format!("il manque le nom de la compétence {c:?}"));
        }
        for a in &self.archetypes {
            if self.arme(&a.arme).is_none() || self.armure(&a.armure).is_none() {
                return non(format!("équipement inconnu pour {}", a.nom));
            }
        }
        for g in [GenreLieu::Ville, GenreLieu::Village, GenreLieu::Sauvage, GenreLieu::Frontiere] {
            if !self.lieux.iter().any(|l| l.genre == g && !l.noms.is_empty() && !l.descriptions.is_empty()) {
                return non(format!("il manque un lieu de type {g:?}"));
            }
        }
        let mut milieux = vec!["route", "forteresse", "grotte"];
        milieux.extend(self.lieux.iter().filter(|l| l.genre == GenreLieu::Sauvage).map(|l| l.milieu.as_str()));
        for m in milieux {
            if !self.adversaires.iter().any(|a| !a.chef && a.milieux.iter().any(|x| x == m)) {
                return non(format!("aucun adversaire pour le milieu « {m} »"));
            }
        }
        for m in ["forteresse", "grotte"] {
            if !self.adversaires.iter().any(|a| a.chef && a.milieux.iter().any(|x| x == m)) {
                return non(format!("aucun chef pour le milieu « {m} »"));
            }
        }
        for (nom, l) in [
            ("contrées", &self.contrees), ("prénoms", &self.prenoms), ("métiers", &self.metiers),
            ("tempéraments", &self.temperaments), ("objets de quête", &self.objets_de_quete), ("météos", &self.meteos),
            ("ambiances de forteresse", &self.ambiances_forteresse), ("ambiances de grotte", &self.ambiances_grotte),
            ("noms de forteresse", &self.noms_forteresse), ("noms de grotte", &self.noms_grotte),
        ] {
            if l.is_empty() {
                return non(format!("la liste des {nom} est vide"));
            }
        }
        if self.archetypes.is_empty() {
            return non("aucun archétype".into());
        }
        Ok(())
    }
}

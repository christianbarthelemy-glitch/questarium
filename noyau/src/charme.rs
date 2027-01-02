//! Ce que la magie sait faire. Un sort et un objet magique se décrivent avec les mêmes effets :
//! une famille, une force, une cible et une durée. Le joueur peut donc inventer les siens, et l'IA
//! traduire un sort écrit librement, sans qu'aucun ne sorte des règles.
use crate::reglementation::{R, regle};
use crate::regles::{Carac, Competence};
use crate::theme::Theme;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const EFFETS_MAX: usize = 3;
pub const NIVEAU_SORT_MAX: u8 = 5;
/// Énergie que demande un sort de chaque niveau.
const COUTS: [i32; NIVEAU_SORT_MAX as usize] = [2, 3, 4, 6, 8];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GenreCharme {
    #[default]
    Ameliorer,
    Affaiblir,
    Blesser,
    Endormir,
    Effrayer,
    Retenir,
    Desarmer,
    Soigner,
    Guerir,
    Relever,
    Eclairer,
    Reveler,
    Ouvrir,
    EviterDanger,
    Hater,
    Rejoindre,
    Abriter,
    CielClair,
    Eau,
    Vivres,
    Reposer,
    Confiance,
    Apaiser,
    Intention,
    Betes,
}
use GenreCharme::*;

/// Ce que l'on peut dire d'une famille d'effets : pour les écrans, et pour l'IA.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Famille {
    #[serde(rename = "type")]
    pub genre: GenreCharme,
    pub nom: &'static str,
    pub aide: &'static str,
    /// 1 : la force n'y change rien.
    pub force_max: i32,
    /// Porte sur une caractéristique, une compétence, la défense…
    pub sur: bool,
}
const fn f(genre: GenreCharme, nom: &'static str, aide: &'static str, force_max: i32) -> Famille {
    Famille { genre, nom, aide, force_max, sur: matches!(genre, Ameliorer) }
}

impl GenreCharme {
    pub const TOUS: [Famille; 25] = [
        f(Ameliorer, "Améliorer", "une caractéristique, une compétence, la défense, l'armure, les points de vie ou les dégâts montent pendant un temps", 20),
        f(Affaiblir, "Affaiblir", "l'adversaire attaque et se défend moins bien", 5),
        f(Blesser, "Blesser", "l'adversaire perd des points de vie, sans que son armure compte", 5),
        f(Endormir, "Endormir", "l'adversaire perd autant de tours que la force", 3),
        f(Effrayer, "Effrayer", "l'adversaire s'enfuit, sauf un chef", 1),
        f(Retenir, "Retenir", "l'adversaire perd autant de tours que la force", 3),
        f(Desarmer, "Désarmer", "l'adversaire frappe beaucoup moins fort", 3),
        f(Soigner, "Soigner", "rend des points de vie", 6),
        f(Guerir, "Guérir une blessure", "fait disparaître des blessures qui durent", 3),
        f(Relever, "Relever un héros", "remet debout un héros tombé au combat", 5),
        f(Eclairer, "Éclairer", "mieux voir, et découvrir ce que cache la pièce", 3),
        f(Reveler, "Révéler", "montre des lieux sur la carte, ou le plan d'un donjon", 4),
        f(Ouvrir, "Ouvrir", "ouvre une porte fermée", 1),
        f(EviterDanger, "Éviter un danger", "échappe à des adversaires repérés, ou quitte un combat", 1),
        f(Hater, "Hâter la marche", "le prochain voyage dure deux fois moins longtemps", 1),
        f(Rejoindre, "Rejoindre un lieu", "emmène le groupe dans un lieu déjà visité de la contrée", 1),
        f(Abriter, "Abriter pour la nuit", "une nuit sans danger, aussi bonne qu'à l'auberge", 1),
        f(CielClair, "Changer le temps", "le ciel se dégage jusqu'au lendemain", 1),
        f(Eau, "Donner de l'eau", "remplit les gourdes et étanche la soif", 1),
        f(Vivres, "Donner à manger", "des rations pour le groupe", 5),
        f(Reposer, "Chasser la fatigue", "comme après quelques heures de sommeil", 3),
        f(Confiance, "Donner confiance", "un habitant apprécie davantage le groupe", 2),
        f(Apaiser, "Apaiser", "calme un habitant, des adversaires repérés ou un combat", 1),
        f(Intention, "Lire une intention", "ce qu'un habitant veut, ou ce qu'il sait", 1),
        f(Betes, "Parler aux bêtes", "elles disent ce qu'elles ont vu, et n'attaquent plus", 1),
    ];
    pub fn famille(self) -> &'static Famille {
        Self::TOUS.iter().find(|x| x.genre == self).unwrap()
    }
    /// Vise quelqu'un qui ne veut pas de ce sort.
    pub fn hostile(self) -> bool {
        matches!(self, Affaiblir | Blesser | Endormir | Effrayer | Retenir | Desarmer)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Atout {
    /// En points de pourcentage.
    Defense,
    Armure,
    Vie,
    Degats,
}

/// Ce qu'un effet améliore.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Sur {
    Carac(Carac),
    Competence(Competence),
    Atout(Atout),
}
impl Default for Sur {
    fn default() -> Self {
        Sur::Atout(Atout::Defense)
    }
}
impl Sur {
    pub fn tous() -> impl Iterator<Item = Sur> {
        let atouts = [Atout::Defense, Atout::Armure, Atout::Vie, Atout::Degats].map(Sur::Atout);
        Carac::TOUTES.map(Sur::Carac).into_iter().chain(Competence::TOUTES.map(Sur::Competence)).chain(atouts)
    }
    pub fn nom(self, t: &Theme) -> &str {
        match self {
            Sur::Carac(c) => c.nom(),
            Sur::Competence(c) => t.competence(c),
            Sur::Atout(Atout::Defense) => "Défense",
            Sur::Atout(Atout::Armure) => "Armure",
            Sur::Atout(Atout::Vie) => "Points de vie",
            Sur::Atout(Atout::Degats) => "Dégâts",
        }
    }
    /// La force la plus grande d'une amélioration.
    pub fn max(self) -> i32 {
        match self {
            Sur::Carac(_) | Sur::Competence(_) => 3,
            Sur::Atout(Atout::Defense | Atout::Vie) => 20,
            Sur::Atout(_) => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cible {
    #[default]
    Soi,
    Allie,
    Groupe,
    Adversaire,
    DeuxAdversaires,
    Adversaires,
    Habitant,
    Lieu,
}
impl Cible {
    pub const TOUTES: [(Cible, &'static str); 8] = [
        (Cible::Soi, "celui qui lance"),
        (Cible::Allie, "un membre du groupe"),
        (Cible::Groupe, "tout le groupe"),
        (Cible::Adversaire, "un adversaire"),
        (Cible::DeuxAdversaires, "deux adversaires"),
        (Cible::Adversaires, "tous les adversaires"),
        (Cible::Habitant, "un habitant"),
        (Cible::Lieu, "l'endroit"),
    ];
    pub fn nom(self) -> &'static str {
        Self::TOUTES.iter().find(|c| c.0 == self).unwrap().1
    }
}

/// Un effet de sort ou d'objet.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Charme {
    #[serde(rename = "type")]
    pub genre: GenreCharme,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sur: Option<Sur>,
    #[serde(default)]
    pub force: i32,
    #[serde(default)]
    pub cible: Cible,
    /// Durée d'une amélioration. 0 : une heure.
    #[serde(default, skip_serializing_if = "nul")]
    pub minutes: i64,
}
fn nul(n: &i64) -> bool {
    *n == 0
}

impl Charme {
    pub fn sur(&self) -> Sur {
        self.sur.unwrap_or_default()
    }
    pub fn duree(&self) -> i64 {
        if self.minutes == 0 { 60 } else { self.minutes }
    }
    /// Remet dans les règles ce qu'un joueur ou une IA a écrit.
    pub fn borner(&mut self) {
        let x = self.genre.famille();
        if x.sur {
            self.sur.get_or_insert_default();
        } else {
            self.sur = None;
        }
        self.force = self.force.clamp(1, if x.sur { self.sur().max() } else { x.force_max });
        self.minutes = self.minutes.clamp(0, 1440);
        // Une cible qui n'a pas de sens pour cet effet est remplacée par la plus proche.
        self.cible = match self.genre {
            Affaiblir | Blesser | Endormir | Effrayer | Retenir | Desarmer => if matches!(self.cible, Cible::DeuxAdversaires | Cible::Adversaires) { self.cible } else { Cible::Adversaire },
            Ameliorer | Soigner | Guerir | Reposer => if matches!(self.cible, Cible::Soi | Cible::Allie) { self.cible } else { Cible::Groupe },
            Relever => Cible::Allie,
            Confiance | Intention => Cible::Habitant,
            Apaiser => if self.cible == Cible::Habitant { self.cible } else { Cible::Adversaires },
            Eclairer | EviterDanger | Hater | Abriter | Eau | Vivres => Cible::Groupe,
            Reveler | Ouvrir | Rejoindre | CielClair | Betes => Cible::Lieu,
        };
    }
    /// Ce que vaut cet effet, en dixièmes de niveau de sort.
    pub fn poids(&self) -> i32 {
        let n = self.force.max(1);
        let p = match self.genre {
            Ameliorer => match self.sur() {
                Sur::Carac(_) | Sur::Competence(_) | Sur::Atout(Atout::Degats) => 5 * n,
                Sur::Atout(Atout::Defense) => n,
                Sur::Atout(Atout::Armure) => 10 * n,
                Sur::Atout(Atout::Vie) => 2 * n,
            },
            Affaiblir | Blesser | Soigner => 5 * n,
            Desarmer => 6 * n,
            Endormir | Retenir => 10 * n,
            Guerir => 12 * n,
            Relever => 42 + 2 * n,
            Eclairer => 5 + 5 * n,
            Reveler => 20 * n,
            Effrayer | Ouvrir | EviterDanger | Abriter | Apaiser => 30,
            Hater => 40,
            Rejoindre => 50,
            CielClair | Intention | Betes => 20,
            Eau => 10,
            Vivres => 8 + 4 * n,
            Reposer => 10 * n,
            Confiance => 15 * n,
        };
        let large = match self.cible {
            Cible::Groupe if matches!(self.genre, Ameliorer | Soigner | Guerir | Reposer) => 20,
            Cible::DeuxAdversaires => 16,
            Cible::Adversaires if self.genre.hostile() => 20,
            _ => 10,
        };
        let long = if self.genre == Ameliorer && self.minutes > 180 { 20 } else { 10 };
        p * large * long / 100
    }
    /// « Force +2 pendant 1 h », « Blesser 3 (deux adversaires) ».
    pub fn en_mots(&self, t: &Theme, porte: bool) -> String {
        let x = self.genre.famille();
        if self.genre == Ameliorer {
            let pc = if matches!(self.sur(), Sur::Atout(Atout::Defense)) { " %" } else { "" };
            let base = format!("{} +{}{pc}", self.sur().nom(t), self.force);
            if porte {
                return base;
            }
            let d = self.duree();
            let d = if d < 60 { format!("{d} min") } else { format!("{} h", d / 60) };
            return format!("{base} pendant {d} ({})", self.cible.nom());
        }
        let n = match self.genre {
            Blesser => {
                let (min, max) = (degats(1, self.force), degats(regle(R::DePouvoir), self.force));
                format!(" : {min} à {max} PV")
            }
            Soigner => format!(" : {} à {} PV", 3 * self.force, 8 * self.force),
            Endormir | Retenir => format!(" {} tour{}", self.force, if self.force > 1 { "s" } else { "" }),
            _ if x.force_max > 1 => format!(" {}", self.force),
            _ => String::new(),
        };
        let qui = if matches!(self.cible, Cible::Lieu) { String::new() } else { format!(" ({})", self.cible.nom()) };
        format!("{}{n}{qui}", x.nom)
    }
}

/// Les mots de la magie : ce que l'on peut choisir pour inventer un sort ou un objet.
pub fn vocabulaire(t: &Theme) -> Value {
    let familles = GenreCharme::TOUS.iter().map(|x| {
        // Les cibles que les règles acceptent pour cet effet.
        let cibles = Cible::TOUTES.iter().filter(|(c, _)| {
            let mut e = Charme { genre: x.genre, force: 1, cible: *c, ..Default::default() };
            e.borner();
            e.cible == *c
        });
        let mut v = json!(x);
        v["cibles"] = cibles.map(|c| json!(c.0)).collect();
        v
    });
    json!({
        "familles": familles.collect::<Vec<_>>(),
        "sur": Sur::tous().map(|s| json!({ "id": s, "nom": s.nom(t), "max": s.max() })).collect::<Vec<_>>(),
        "cibles": Cible::TOUTES.iter().map(|(c, n)| json!({ "id": c, "nom": n })).collect::<Vec<_>>(),
        "genres": GenreObjet::TOUS.iter().map(|(c, n)| json!({ "id": c, "nom": n })).collect::<Vec<_>>(),
        "recharges": Recharge::TOUTES.iter().map(|(c, n)| json!({ "id": c, "nom": n })).collect::<Vec<_>>(),
        "couts": COUTS,
    })
}

/// Un dé, et la force du sort : 2 vaut l'attaque magique de toujours.
pub fn degats(de: i32, force: i32) -> i32 {
    de * force / 2 + force
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Sort {
    pub id: String,
    pub nom: String,
    pub niveau: u8,
    #[serde(default)]
    pub description: String,
    pub effets: Vec<Charme>,
}

impl Sort {
    pub fn borner(&mut self) {
        self.nom = self.nom.trim().chars().take(40).collect();
        self.description = self.description.trim().chars().take(240).collect();
        self.effets.truncate(EFFETS_MAX);
        self.effets.iter_mut().for_each(Charme::borner);
        self.niveau = self.niveau.clamp(1, NIVEAU_SORT_MAX);
    }
    /// Énergie dépensée.
    pub fn cout(&self) -> i32 {
        COUTS[usize::from(self.niveau.clamp(1, NIVEAU_SORT_MAX)) - 1]
    }
    /// Le niveau que demandent ces effets : c'est le programme qui fixe le prix d'un sort inventé.
    pub fn niveau_juste(effets: &[Charme]) -> u8 {
        let p: i32 = effets.iter().map(Charme::poids).sum();
        ((p + 7) / 10).clamp(1, i32::from(NIVEAU_SORT_MAX)) as u8
    }
    pub fn en_mots(&self, t: &Theme) -> String {
        self.effets.iter().map(|e| e.en_mots(t, false)).collect::<Vec<_>>().join(", ")
    }
    pub fn hostile(&self) -> bool {
        self.effets.iter().any(|e| e.genre.hostile())
    }
    /// Dégâts d'un seul trait contre un seul adversaire, pour le combat automatique : coût et force.
    pub fn trait_simple(&self) -> Option<(i32, i32)> {
        self.effets.iter().find(|e| e.genre == Blesser).map(|e| (self.cout(), e.force))
    }
}

/// Une amélioration en cours sur un personnage.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CharmeActif {
    pub sur: Sur,
    pub force: i32,
    /// En minutes de jeu depuis le premier jour.
    pub fin: i64,
    /// Le sort ou l'objet d'où elle vient : deux fois le même ne s'ajoutent pas.
    pub source: String,
}

// ---------------------------------------------------------------- objets

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GenreObjet {
    Arme,
    Armure,
    Bijou,
    Fiole,
    Parchemin,
    Baton,
    #[default]
    Curiosite,
}
impl GenreObjet {
    pub const TOUS: [(GenreObjet, &'static str); 7] = [
        (GenreObjet::Arme, "Arme"),
        (GenreObjet::Armure, "Armure"),
        (GenreObjet::Bijou, "Bijou"),
        (GenreObjet::Fiole, "Fiole"),
        (GenreObjet::Parchemin, "Parchemin"),
        (GenreObjet::Baton, "Bâton ou baguette"),
        (GenreObjet::Curiosite, "Curiosité"),
    ];
    pub fn nom(self) -> &'static str {
        Self::TOUS.iter().find(|x| x.0 == self).unwrap().1
    }
    /// Agit tant qu'on le porte.
    pub fn se_porte(self) -> bool {
        matches!(self, GenreObjet::Arme | GenreObjet::Armure | GenreObjet::Bijou | GenreObjet::Baton | GenreObjet::Curiosite)
    }
    /// Ce qu'on voit avant de savoir ce que c'est.
    pub fn inconnu(self) -> &'static str {
        match self {
            GenreObjet::Arme => "Arme aux reflets étranges",
            GenreObjet::Armure => "Armure tiède au toucher",
            GenreObjet::Bijou => "Bijou gravé de signes",
            GenreObjet::Fiole => "Fiole sans étiquette",
            GenreObjet::Parchemin => "Parchemin chiffré",
            GenreObjet::Baton => "Bâton noirci",
            GenreObjet::Curiosite => "Objet curieux",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Recharge {
    #[default]
    Jamais,
    Nuit,
    /// Contre de l'or, chez un enchanteur.
    Enchanteur,
    /// Un magicien y verse son énergie.
    Magicien,
}
impl Recharge {
    pub const TOUTES: [(Recharge, &'static str); 4] = [
        (Recharge::Jamais, "ne se recharge pas"),
        (Recharge::Nuit, "se recharge la nuit"),
        (Recharge::Enchanteur, "se recharge chez un enchanteur"),
        (Recharge::Magicien, "se recharge avec l'énergie d'un magicien"),
    ];
    pub fn nom(self) -> &'static str {
        Self::TOUTES.iter().find(|x| x.0 == self).unwrap().1
    }
}

/// Un objet magique : un modèle du tableau, ou celui que le groupe possède.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ObjetMagique {
    pub id: String,
    pub nom: String,
    pub genre: GenreObjet,
    /// Une arme ou une armure du thème.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub base: String,
    /// De 1 (près de chez vous) à 5 (au bout du monde).
    #[serde(default)]
    pub rang: u8,
    #[serde(default)]
    pub prix: i32,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub effets: Vec<Charme>,
    /// Le sort qu'il lance.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sort: String,
    /// 0 : sans limite de ce côté.
    #[serde(default)]
    pub usages_max: i32,
    #[serde(default)]
    pub reserve_max: i32,
    #[serde(default)]
    pub recharge: Recharge,
    // Ce qui suit ne vaut que pour un objet possédé.
    /// Numéro dans cette partie.
    #[serde(default, skip_serializing_if = "zero")]
    pub n: u32,
    #[serde(default)]
    pub usages: i32,
    #[serde(default)]
    pub reserve: i32,
    /// Le groupe sait ce qu'il fait.
    #[serde(default)]
    pub connu: bool,
    /// Jour où quelqu'un l'a étudié sans comprendre.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub etudie: Option<i64>,
}
fn zero(n: &u32) -> bool {
    *n == 0
}

impl ObjetMagique {
    pub fn borner(&mut self) {
        self.nom = self.nom.trim().chars().take(60).collect();
        self.description = self.description.trim().chars().take(240).collect();
        self.effets.truncate(EFFETS_MAX);
        self.effets.iter_mut().for_each(Charme::borner);
        self.rang = self.rang.clamp(1, 5);
        self.prix = self.prix.clamp(0, 100_000);
        self.usages_max = self.usages_max.clamp(0, 20);
        self.reserve_max = self.reserve_max.clamp(0, 60);
        self.usages = self.usages.clamp(0, self.usages_max);
        self.reserve = self.reserve.clamp(0, self.reserve_max);
    }
    pub fn nom_vu(&self) -> &str {
        if self.connu { &self.nom } else { self.genre.inconnu() }
    }
    /// Ce qu'il donne tant qu'on le porte.
    pub fn permanents(&self) -> impl Iterator<Item = &Charme> {
        let oui = matches!(self.genre, GenreObjet::Arme | GenreObjet::Armure | GenreObjet::Bijou);
        self.effets.iter().filter(move |e| oui && e.genre == Ameliorer)
    }
    /// Ce qu'une arme ajoute à chaque coup qui porte.
    pub fn de_frappe(&self) -> Vec<Charme> {
        if self.genre == GenreObjet::Arme { self.effets.iter().filter(|e| e.genre != Ameliorer).cloned().collect() } else { vec![] }
    }
    /// Ce qui se passe quand on s'en sert, si l'on peut s'en servir.
    pub fn sort_lance(&self, t: &Theme) -> Option<Sort> {
        if !self.sort.is_empty() {
            return t.sort(&self.sort).cloned();
        }
        let effets: Vec<Charme> = match self.genre {
            GenreObjet::Arme => vec![],
            GenreObjet::Armure | GenreObjet::Bijou => self.effets.iter().filter(|e| e.genre != Ameliorer).cloned().collect(),
            _ => self.effets.clone(),
        };
        (!effets.is_empty()).then(|| Sort { id: self.id.clone(), nom: self.nom.clone(), niveau: Sort::niveau_juste(&effets), description: self.description.clone(), effets })
    }
    /// A-t-il encore de quoi lancer cela ?
    pub fn pret(&self, cout: i32) -> bool {
        (self.usages_max == 0 || self.usages > 0) && (self.reserve_max == 0 || self.reserve >= cout)
    }
    pub(crate) fn depenser(&mut self, cout: i32) {
        self.usages = (self.usages - 1).max(0);
        self.reserve = (self.reserve - cout).max(0);
    }
    /// Il ne servira plus jamais.
    pub fn epuise(&self) -> bool {
        self.recharge == Recharge::Jamais && self.usages_max > 0 && self.usages == 0
    }
    pub fn recharger(&mut self, part: i32) {
        self.usages = self.usages_max;
        self.reserve = (self.reserve + (self.reserve_max * part + 99) / 100).min(self.reserve_max);
    }
    pub fn plein(&self) -> bool {
        self.usages >= self.usages_max && self.reserve >= self.reserve_max
    }
    /// « Dégâts +1, Affaiblir 1 (un adversaire). Réserve : 6 sur 6, se recharge la nuit. »
    pub fn en_mots(&self, t: &Theme) -> String {
        if !self.connu {
            return "Personne ne sait encore ce qu'il fait.".into();
        }
        let mut v: Vec<String> = self.effets.iter().map(|e| e.en_mots(t, matches!(self.genre, GenreObjet::Arme | GenreObjet::Armure | GenreObjet::Bijou))).collect();
        if let Some(s) = t.sort(&self.sort) {
            v.push(format!("lance « {} » ({})", s.nom, s.en_mots(t)));
        }
        let mut s = crate::destin::majuscule(&v.join(", "));
        if self.genre == GenreObjet::Arme && !self.de_frappe().is_empty() {
            s += ", à chaque coup qui porte";
        }
        s.push('.');
        if self.usages_max > 0 {
            s += &format!(" Utilisations : {} sur {}", self.usages, self.usages_max);
        }
        if self.reserve_max > 0 {
            s += &format!(" Réserve d'énergie : {} sur {}", self.reserve, self.reserve_max);
        }
        if self.usages_max > 0 || self.reserve_max > 0 {
            s += &format!(", {}.", self.recharge.nom());
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_sorts_du_theme_tiennent_debout() {
        let t = Theme::integres().remove(0);
        assert_eq!(t.sorts.len(), 20);
        for s in &t.sorts {
            let mut b = s.clone();
            b.borner();
            assert_eq!(&b, s, "déjà dans les bornes");
            let juste = Sort::niveau_juste(&s.effets);
            println!("{} : niveau {}, calculé {juste}. {}", s.nom, s.niveau, s.en_mots(&t));
            assert!(juste.abs_diff(s.niveau) <= 1, "{} : {juste}", s.nom);
        }
        for n in 1..=5 {
            assert!(t.sorts.iter().filter(|s| s.niveau == n).count() >= 2);
        }
        for o in &t.objets_magiques {
            let mut b = o.clone();
            b.borner();
            assert_eq!(&b, o);
            assert!(!o.effets.is_empty() || t.sort(&o.sort).is_some(), "{}", o.nom);
            match o.genre {
                GenreObjet::Arme => assert!(t.arme(&o.base).is_some(), "{}", o.nom),
                GenreObjet::Armure => assert!(t.armure(&o.base).is_some(), "{}", o.nom),
                _ => {}
            }
            println!("{} : {}", o.nom, ObjetMagique { connu: true, ..o.clone() }.en_mots(&t));
        }
    }
}

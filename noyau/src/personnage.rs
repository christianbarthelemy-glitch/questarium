//! Les personnages du groupe : création, points de vie, progression.
use crate::reglementation::{R, regle};
use crate::apparence::Traits;
use crate::besoins::Besoins;
use crate::charme::{Atout, CharmeActif, GenreObjet, ObjetMagique, Sort, Sur};
use crate::destin::QuetePersonnelle;
use crate::monde::Habitant;
use crate::race::{Dons, Race, trouver_race};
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

/// Début des identifiants des sorts inventés par le joueur.
pub const INVENTE: &str = "invente-";

/// Points de vie d'un personnage du groupe, sans le réglage de sa fiche.
fn vie_de_base(constitution: i32) -> i32 {
    regle(R::VieHeros) + 2 * constitution
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Etat {
    Debout,
    HorsDeCombat,
    Mort,
    /// A quitté le groupe.
    Parti,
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
    /// Réglés à la main sous le portrait.
    #[serde(default, skip_serializing_if = "Traits::vide")]
    pub traits: Traits,
    /// Remplis par l'IA en écrivant la description.
    #[serde(default, skip_serializing_if = "Traits::vide")]
    pub traits_ia: Traits,
    #[serde(default, skip_serializing_if = "Besoins::vide")]
    pub besoins: Besoins,
    #[serde(default)]
    pub portrait: String,
    #[serde(default)]
    pub genre: Genre,
    /// Écart voulu par le joueur, dans la fiche, avec la vie que donne la constitution.
    #[serde(default)]
    pub vie_bonus: i32,
    /// Identifiant dans les races de l'aventure ; vide si elle n'est pas précisée.
    #[serde(default)]
    pub race: String,
    #[serde(default)]
    pub dons: Dons,
    /// Recruté dans le monde : la place de cet habitant.
    #[serde(default)]
    pub habitant: Option<usize>,
    /// Mort, et quelqu'un a déjà pris sa place.
    #[serde(default)]
    pub remplace: bool,
    /// Mort, et le joueur ne veut plus le voir dans la liste.
    #[serde(default)]
    pub retire: bool,
    /// Ce qui le gêne pendant quelques jours.
    #[serde(default)]
    pub blessures: Vec<Blessure>,
    #[serde(default)]
    pub quete: Option<QuetePersonnelle>,
    /// Nuits passées avec le groupe.
    #[serde(default)]
    pub nuits: u32,
    /// Les sorts appris, par leur identifiant.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sorts: Vec<String>,
    /// Sorts appris en plus de ceux que donne son niveau : un maître, un parchemin.
    #[serde(default)]
    pub sorts_en_plus: u8,
    /// Jour de la dernière méditation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub medite: Option<i64>,
    /// Ce que des sorts ou des potions lui donnent en ce moment.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub charmes: Vec<CharmeActif>,
    /// Objets magiques sur lui : une arme, une armure, trois autres.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub porte: Vec<ObjetMagique>,
    /// Ce qu'il valait en entrant dans le groupe : les adversaires sont choisis d'après cela.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub debut: Option<Debut>,
}

/// Un personnage avant que l'aventure ne l'endurcisse.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Debut {
    pub caracs: BTreeMap<Carac, i32>,
    pub competences: BTreeMap<Competence, u8>,
    pub arme: String,
    pub armure: String,
    #[serde(default)]
    pub vie_bonus: i32,
}

/// Un bras cassé, une peur : tout ce qui dépend de cette caractéristique devient plus dur.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Blessure {
    pub nom: String,
    pub carac: Carac,
    pub malus: i32,
    /// Jour de la guérison.
    pub fin: i64,
}

/// Ce que le joueur choisit à la création.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Fiche {
    pub nom: String,
    pub archetype: String,
    #[serde(default)]
    pub genre: Genre,
    #[serde(default)]
    pub description: String,
    /// Identifiant ou nom d'une race ; un nom inconnu crée une nouvelle race.
    #[serde(default)]
    pub race: String,
    /// Pour une race inventée : à quoi elle ressemble, comment elle vit.
    #[serde(default)]
    pub race_description: String,
    /// Absents : ceux de l'archétype.
    #[serde(default)]
    pub caracs: Option<BTreeMap<Carac, i32>>,
    #[serde(default)]
    pub competences: Option<BTreeMap<Competence, u8>>,
    /// Sorts choisis, pour qui connaît la magie. Absents : les plus simples.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sorts: Vec<String>,
    /// Réglés à la main sous le portrait.
    #[serde(default, skip_serializing_if = "Traits::vide")]
    pub traits: Traits,
    /// Remplis par l'IA en écrivant la description.
    #[serde(default, skip_serializing_if = "Traits::vide")]
    pub traits_ia: Traits,
}

impl Personnage {
    pub fn creer(theme: &Theme, f: &Fiche) -> Resultat<Personnage> {
        Self::creer_parmi(theme, &theme.races, f)
    }

    /// Avec les races propres à une aventure.
    pub fn creer_parmi(theme: &Theme, races: &[Race], f: &Fiche) -> Resultat<Personnage> {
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
            traits: f.traits.clone().nettoyer(),
            traits_ia: f.traits_ia.clone().nettoyer(),
            portrait: String::new(),
            genre: f.genre,
            vie_bonus: 0,
            race: String::new(),
            dons: Dons::default(),
            habitant: None,
            remplace: false,
            retire: false,
            blessures: vec![],
            besoins: Besoins::default(),
            quete: None,
            nuits: 0,
            debut: None,
            sorts: vec![],
            sorts_en_plus: 0,
            medite: None,
            charmes: vec![],
            porte: vec![],
        };
        if let Some(r) = trouver_race(races, &f.race) {
            r.marquer(&mut p.caracs, &mut p.competences);
            p.race = r.id.clone();
            p.dons = r.dons;
        }
        for s in &f.sorts {
            if p.a_apprendre() > 0 && theme.sort(s).is_some_and(|s| p.peut_apprendre(s)) {
                p.sorts.push(s.clone());
            }
        }
        p.apprendre_seul(theme);
        p.pv = p.pv_max();
        p.energie = p.energie_max();
        p.debut = Some(p.valeur_actuelle());
        Ok(p)
    }

    /// Un habitant devient un personnage du groupe, tel qu'il est, équipé selon son métier.
    pub fn recruter(theme: &Theme, numero: usize, h: &Habitant) -> Personnage {
        let mut competences = h.competences.clone();
        competences.retain(|_, n| *n > 0);
        let tir = h.niveau(Competence::CombatDistance) > h.niveau(Competence::CombatRapproche);
        let combat = if tir { Competence::CombatDistance } else { Competence::CombatRapproche };
        // Prendre la route s'apprend vite : chacun sait au moins tenir une arme.
        competences.entry(combat).or_insert(1);
        let aguerri = h.niveau(combat) >= 2;
        let arme = theme.armes.iter().filter(|a| a.distance == tir && a.prix <= if aguerri { 45 } else { 15 }).max_by_key(|a| (a.de, -a.prix)).or(theme.armes.first());
        let armure = theme.armures.iter().filter(|a| a.prix <= if aguerri { 40 } else { 10 }).max_by_key(|a| a.protection).or(theme.armures.first());
        let mut metier: Vec<char> = h.metier.chars().collect();
        if let Some(c) = metier.first_mut() {
            *c = c.to_uppercase().next().unwrap_or(*c);
        }
        let mut p = Personnage {
            nom: h.nom.clone(),
            archetype: metier.into_iter().collect(),
            description: h.apparence.clone(),
            caracs: Carac::TOUTES.into_iter().map(|c| (c, h.carac(c))).collect(),
            competences,
            marques: BTreeMap::new(),
            pv: 0,
            energie: 0,
            etat: Etat::Debout,
            arme: arme.map_or(String::new(), |a| a.id.clone()),
            armure: armure.map_or(String::new(), |a| a.id.clone()),
            portrait: h.portrait.clone(),
            traits: h.traits.clone(),
            traits_ia: h.traits_ia.clone(),
            genre: h.genre,
            vie_bonus: h.vie_bonus.max(0),
            race: h.race.clone(),
            dons: h.dons,
            habitant: Some(numero),
            remplace: false,
            retire: false,
            blessures: vec![],
            besoins: Besoins::default(),
            quete: None,
            nuits: 0,
            debut: None,
            sorts: vec![],
            sorts_en_plus: 0,
            medite: None,
            charmes: vec![],
            porte: vec![],
        };
        p.apprendre_seul(theme);
        p.pv = p.pv_max();
        p.energie = p.energie_max();
        p.debut = Some(p.valeur_actuelle());
        p
    }

    fn valeur_actuelle(&self) -> Debut {
        Debut { caracs: self.caracs.clone(), competences: self.competences.clone(), arme: self.arme.clone(), armure: self.armure.clone(), vie_bonus: self.vie_bonus }
    }
    /// Le même, en pleine forme, sans ce que l'aventure lui a appris ou donné. Son expérience et
    /// son équipement ne changent donc jamais les adversaires qu'on lui oppose.
    pub fn debutant(&self, theme: &Theme) -> Personnage {
        let d = self.debut.clone().unwrap_or_else(|| {
            // Une partie d'avant la 0.11 ne l'a pas noté : on s'en tient à ce qu'un débutant peut avoir.
            let arme = theme.arme(&self.arme).filter(|a| a.de > 8).and_then(|a| theme.armes.iter().filter(|x| x.distance == a.distance && x.de <= 8).max_by_key(|x| x.de));
            let armure = theme.armure(&self.armure).filter(|a| a.protection > 2).and_then(|_| theme.armures.iter().filter(|x| x.protection <= 2).max_by_key(|x| x.protection));
            Debut { arme: arme.map_or(self.arme.clone(), |a| a.id.clone()), armure: armure.map_or(self.armure.clone(), |a| a.id.clone()), vie_bonus: 0, ..self.valeur_actuelle() }
        });
        let mut p = Personnage { caracs: d.caracs, competences: d.competences, arme: d.arme, armure: d.armure, vie_bonus: d.vie_bonus, blessures: vec![], besoins: Besoins::default(), charmes: vec![], porte: vec![], ..self.clone() };
        p.competences.values_mut().for_each(|n| *n = (*n).min(3));
        p.pv = p.pv_max();
        p.energie = p.energie_max();
        p
    }

    /// Ce que la magie ajoute, en ce moment, à une caractéristique, une compétence ou un atout.
    pub fn apport(&self, sur: Sur) -> i32 {
        if self.porte.is_empty() && self.charmes.is_empty() {
            return 0;
        }
        self.porte.iter().flat_map(ObjetMagique::permanents).filter(|e| e.sur() == sur).map(|e| e.force).sum::<i32>()
            + self.charmes.iter().filter(|c| c.sur == sur).map(|c| c.force).sum::<i32>()
    }
    /// Sans la magie : ce que la fiche enregistre.
    pub fn carac_nue(&self, c: Carac) -> i32 {
        self.caracs.get(&c).copied().unwrap_or(5)
    }
    pub fn niveau_nu(&self, c: Competence) -> u8 {
        self.competences.get(&c).copied().unwrap_or(0)
    }
    pub fn pv_max_nu(&self) -> i32 {
        (vie_de_base(self.carac_nue(Carac::Constitution)) + self.dons.vie + self.vie_bonus).max(1)
    }
    pub fn carac(&self, c: Carac) -> i32 {
        (self.carac_nue(c) + self.apport(Sur::Carac(c))).min(14)
    }
    pub fn niveau(&self, c: Competence) -> u8 {
        (i32::from(self.niveau_nu(c)) + self.apport(Sur::Competence(c))).clamp(0, 8) as u8
    }
    pub fn pv_max(&self) -> i32 {
        (vie_de_base(self.carac(Carac::Constitution)) + self.dons.vie + self.vie_bonus + self.apport(Sur::Atout(Atout::Vie))).max(1)
    }
    pub fn regler_pv_max(&mut self, pv_max: i32) {
        self.vie_bonus = pv_max.clamp(1, 200) - vie_de_base(self.carac_nue(Carac::Constitution)) - self.dons.vie;
        self.pv = self.pv.min(self.pv_max());
    }
    /// Sa réserve d'énergie, pour lancer des sorts. Il faut avoir appris la magie.
    pub fn energie_max(&self) -> i32 {
        match self.niveau(Competence::Pouvoir) {
            0 => 0,
            n => ((3 * i32::from(n) + self.carac(Carac::Volonte) / 2 + 2 * self.dons.energie) * regle(R::EnergieReserve) / 100).max(2),
        }
    }
    pub fn reprendre_energie(&mut self, points: i32) -> i32 {
        let avant = self.energie;
        self.energie = (self.energie + points).clamp(0, self.energie_max()).max(avant.min(self.energie_max()));
        self.energie - avant
    }

    // --------------------------------------------------------- magie

    /// Combien de sorts il peut encore choisir : deux par niveau de magie.
    pub fn a_apprendre(&self) -> usize {
        let appris = self.sorts.iter().filter(|s| !s.starts_with(INVENTE)).count();
        (2 * usize::from(self.niveau_nu(Competence::Pouvoir)) + usize::from(self.sorts_en_plus)).saturating_sub(appris)
    }
    /// Assez savant pour ce sort, et il ne le connaît pas encore.
    pub fn peut_apprendre(&self, s: &Sort) -> bool {
        s.niveau <= self.niveau_nu(Competence::Pouvoir) && !self.sorts.contains(&s.id)
    }
    /// Sans choix du joueur : deux sorts de chaque niveau, les plus utiles d'abord.
    pub(crate) fn apprendre_seul(&mut self, t: &Theme) {
        for n in 1..=self.niveau_nu(Competence::Pouvoir) {
            let deja = self.sorts.iter().filter(|s| t.sort(s).is_some_and(|s| s.niveau == n)).count();
            for s in t.sorts.iter().filter(|s| s.niveau == n && !s.id.starts_with(INVENTE)).filter(|s| self.peut_apprendre(s)).take(2usize.saturating_sub(deja)).map(|s| s.id.clone()).collect::<Vec<_>>() {
                if self.a_apprendre() > 0 {
                    self.sorts.push(s);
                }
            }
        }
    }
    pub fn objet_porte(&self, g: GenreObjet) -> Option<&ObjetMagique> {
        self.porte.iter().find(|o| o.genre == g)
    }
    /// L'arme en main : la magique, sinon l'ordinaire.
    pub fn arme_tenue(&self) -> &str {
        self.objet_porte(GenreObjet::Arme).map_or(&self.arme, |o| &o.base)
    }
    pub fn armure_tenue(&self) -> &str {
        self.objet_porte(GenreObjet::Armure).map_or(&self.armure, |o| &o.base)
    }
    /// Le sort d'attaque le plus économe : coût et force.
    pub(crate) fn trait_connu(&self, t: &Theme) -> (i32, i32) {
        self.sorts.iter().filter_map(|s| t.sort(s)?.trait_simple()).max_by_key(|(c, f)| (f * 12 / c, -c)).unwrap_or((0, 0))
    }
    /// Ajoute ou renouvelle une amélioration.
    pub(crate) fn enchanter(&mut self, c: CharmeActif) {
        let avant = self.pv_max();
        self.charmes.retain(|x| (x.sur, &x.source) != (c.sur, &c.source));
        self.charmes.push(c);
        // Des points de vie en plus se sentent tout de suite.
        if self.vivant() && self.pv > 0 {
            self.pv += (self.pv_max() - avant).max(0);
        }
        self.ajuster();
    }
    /// Après un changement d'équipement ou la fin d'un sort.
    pub(crate) fn ajuster(&mut self) {
        self.pv = self.pv.min(self.pv_max());
        self.energie = self.energie.min(self.energie_max());
    }
    /// Retire les améliorations finies, et dit d'où elles venaient.
    pub(crate) fn dissiper(&mut self, minutes: i64) -> Vec<String> {
        let mut finies: Vec<String> = self.charmes.iter().filter(|c| c.fin <= minutes).map(|c| c.source.clone()).collect();
        if !finies.is_empty() {
            self.charmes.retain(|c| c.fin > minutes);
            self.ajuster();
            finies.dedup();
        }
        finies
    }
    pub fn debout(&self) -> bool {
        self.etat == Etat::Debout
    }
    pub fn vivant(&self) -> bool {
        matches!(self.etat, Etat::Debout | Etat::HorsDeCombat)
    }
    pub fn chance(&self, c: Competence, modificateur: i32) -> i32 {
        chance(self.carac(c.carac()), self.niveau(c), modificateur - self.gene(c.carac()))
    }
    /// Chance sans borne, à laquelle s'ajoutent encore d'autres modificateurs.
    pub fn chance_brute(&self, c: Competence) -> i32 {
        regle(R::DeBase) + regle(R::ParCarac) * self.carac(c.carac()) + regle(R::ParNiveau) * i32::from(self.niveau(c)) - self.gene(c.carac())
    }
    /// Ce que ses blessures, la faim, la soif et la fatigue retirent à une caractéristique, en pourcentage.
    pub fn gene(&self, c: Carac) -> i32 {
        self.blessures.iter().filter(|b| b.carac == c).map(|b| b.malus).sum::<i32>() + self.besoins.gene()
    }
    pub fn defense(&self) -> i32 {
        (self.carac(Carac::Agilite) + 2 * i32::from(self.niveau(Competence::Esquive)) + self.apport(Sur::Atout(Atout::Defense)) - self.gene(Carac::Agilite) / 3).max(0)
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
        if matches!(issue, Issue::Exceptionnelle | Issue::EchecCritique) && self.niveau_nu(c) < NIVEAU_MAX {
            *self.marques.entry(c).or_default() += 1;
        }
    }
    pub fn marques_necessaires(&self, c: Competence) -> u8 {
        ((i32::from(self.niveau_nu(c)) + 1) * 100 / regle(R::Progression)).clamp(1, 24) as u8
    }
    /// Après une nuit : les compétences assez marquées montent d'un niveau.
    pub fn progresser(&mut self) -> Vec<(Competence, u8)> {
        let mut gains = vec![];
        for c in Competence::TOUTES {
            let besoin = self.marques_necessaires(c);
            if self.niveau_nu(c) < NIVEAU_MAX && self.marques.get(&c).is_some_and(|m| *m >= besoin) {
                self.marques.remove(&c);
                let n = self.niveau_nu(c) + 1;
                self.competences.insert(c, n);
                gains.push((c, n));
            }
        }
        gains
    }
}

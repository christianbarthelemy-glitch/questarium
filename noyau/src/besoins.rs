//! La faim, la soif et la fatigue, quand le joueur les veut. Chacun compte le temps écoulé depuis
//! son dernier repas, sa dernière gorgée et sa dernière nuit. Le groupe mange et boit tout seul
//! tant qu'il a des provisions : ce qui compte, c'est d'en emporter assez et de savoir s'arrêter.
use crate::partie::Partie;
use crate::personnage::Genre;
use crate::planete::Nature;
use crate::recit;
use crate::reglementation::{R, regle};
use crate::regles::*;
use crate::theme::GenreLieu;
use serde::{Deserialize, Serialize};

/// Minutes depuis le dernier repas, la dernière gorgée et le dernier sommeil.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Besoins {
    #[serde(default)]
    pub faim: i64,
    #[serde(default)]
    pub soif: i64,
    #[serde(default)]
    pub veille: i64,
}

/// La moitié de ce qu'un corps supporte ne se sent pas encore.
const SENSIBLE: i32 = 50;

impl Besoins {
    pub fn vide(&self) -> bool {
        *self == Besoins::default()
    }
    /// Faim, soif et fatigue, de 0 (rien) à 100 (à bout). Tout est à 0 si l'option est coupée.
    pub fn niveaux(&self) -> [i32; 3] {
        if regle(R::Besoins) == 0 {
            return [0; 3];
        }
        let n = |minutes: i64, r: R| (minutes * 100 / (i64::from(regle(r).max(1)) * 60)).clamp(0, 100) as i32;
        let faim = if regle(R::Vivres) == 0 { 0 } else { n(self.faim, R::TientFaim) };
        [faim, n(self.soif, R::TientSoif), n(self.veille, R::TientVeille)]
    }
    /// Ce qu'ils retirent à toutes les chances, en pourcentage.
    pub fn gene(&self) -> i32 {
        self.niveaux().iter().map(|n| (n - SENSIBLE).max(0) * regle(R::BesoinsGene) / (100 - SENSIBLE)).sum()
    }
    /// « a faim », « tombe de sommeil » : ce qui se voit, et rien quand tout va bien.
    pub fn mots(&self, g: Genre) -> Vec<&'static str> {
        let mots = [
            ["a faim", g.accorder("est affamé", "est affamée"), "meurt de faim"],
            ["a soif", g.accorder("est assoiffé", "est assoiffée"), "meurt de soif"],
            [g.accorder("est fatigué", "est fatiguée"), g.accorder("est épuisé", "est épuisée"), "tombe de sommeil"],
        ];
        self.niveaux().iter().zip(mots).filter_map(|(n, m)| match n {
            100 => Some(m[2]),
            75..100 => Some(m[1]),
            SENSIBLE..75 => Some(m[0]),
            _ => None,
        }).collect()
    }
}

pub(crate) fn actifs() -> bool {
    regle(R::Besoins) > 0
}

impl Partie {
    pub fn eau_max(&self) -> i32 {
        regle(R::EauMax) * self.vivants().max(1) as i32
    }
    pub(crate) fn vivants_ont_soif(&self) -> bool {
        self.groupe.iter().any(|h| h.vivant() && h.besoins.niveaux()[1] >= 25)
    }
    fn habite(&self) -> bool {
        matches!(self.monde.lieux[self.lieu].genre, GenreLieu::Ville | GenreLieu::Village)
    }
    /// Trouve-t-on de l'eau ici sans chercher ?
    fn eau_sous_la_main(&self) -> bool {
        self.habite() || self.temps().eau
    }

    /// Le temps passe : on a faim, on a soif, et l'on puise dans ses provisions.
    pub(crate) fn endurer(&mut self, minutes: i64, endormi: bool) {
        if !actifs() {
            return;
        }
        let avant: Vec<[i32; 3]> = self.groupe.iter().map(|h| h.besoins.niveaux()).collect();
        let table = self.habite() && !self.en_route;
        let source = !self.en_route && self.donjon.is_none() && self.eau_sous_la_main();
        let chaud = self.temps().degres >= 28;
        let (repas, gorgee) = (1440 / i64::from(regle(R::Vivres).max(1)), 12 * 60);
        let mut reste = minutes;
        while reste > 0 {
            let pas = reste.min(60);
            reste -= pas;
            for h in self.groupe.iter_mut().filter(|h| h.vivant()) {
                let b = &mut h.besoins;
                b.faim += if regle(R::Vivres) == 0 { 0 } else { pas };
                // Dormir repose la soif ; la chaleur et la marche l'aggravent.
                b.soif += if endormi { pas / 2 } else if chaud { pas * 3 / 2 } else { pas };
                b.veille += if endormi { 0 } else if self.en_route { pas * 5 / 4 } else { pas };
                // Au-delà de ce qu'un corps supporte, le compte s'arrête : une nuit suffit toujours à s'en remettre.
                b.veille = b.veille.min(i64::from(regle(R::TientVeille)) * 60);
                if b.faim >= repas && (table || self.vivres > 0) {
                    self.vivres -= i32::from(!table);
                    b.faim = 0;
                }
                if b.soif >= gorgee && (source || self.eau > 0) {
                    self.eau -= i32::from(!source);
                    b.soif = 0;
                }
                // À bout, on s'affaiblit, sans jamais en mourir.
                let fond = b.niveaux().iter().filter(|n| **n == 100).count() as i32;
                if fond > 0 && reste % 360 < 60 && h.debout() {
                    let perte = (h.pv_max() * regle(R::Faim) * fond + 399) / 400;
                    h.pv = (h.pv - perte).max(1).min(h.pv);
                }
            }
        }
        let dits: Vec<String> = self.groupe.iter().zip(avant).filter(|(h, _)| h.vivant()).flat_map(|(h, a)| {
            let seuil = |n: i32| [SENSIBLE, 75, 100].iter().filter(|s| n >= **s).count();
            let pire = h.besoins.niveaux().iter().zip(a).any(|(n, a)| seuil(*n) > seuil(a));
            pire.then(|| format!("{} {}.", h.nom, recit::enumerer(&h.besoins.mots(h.genre))))
        }).collect();
        dits.into_iter().for_each(|d| self.informer(d));
        if table {
            self.eau = self.eau_max().max(self.eau);
        }
    }

    /// Une nuit complète efface la fatigue ; un somme n'en efface qu'une partie.
    pub(crate) fn reposer(&mut self, heures: i64) {
        for h in self.groupe.iter_mut().filter(|h| h.vivant()) {
            h.besoins.veille = (h.besoins.veille - heures * 4 * 60).max(0);
        }
    }

    /// Où trouver de l'eau : un bonus à la recherche, et pourquoi.
    pub(crate) fn chercher_eau(&self) -> (i32, &'static str) {
        let t = self.temps();
        match t.nature {
            _ if matches!(t.ciel, "pluie" | "pluie battante" | "averses" | "orage" | "bruine") => (30, "Il pleut : il suffit de tendre une toile."),
            Nature::Glace | Nature::Toundra => (20, "Il faut faire fondre la neige."),
            Nature::Jungle | Nature::Marais | Nature::Foret | Nature::Taiga => (20, "Un ruisseau ne doit pas être loin."),
            Nature::Prairie | Nature::Montagne | Nature::Lac | Nature::Mer => (10, "Il doit y avoir une source quelque part."),
            Nature::Steppe | Nature::Savane => (-10, "Les points d'eau sont rares."),
            Nature::Desert => (-25, "Rien que du sable et des pierres sèches."),
        }
    }

    pub(crate) fn puiser(&mut self, qui: usize) {
        let plein = self.eau_max();
        if self.eau_sous_la_main() {
            self.passer(15);
            self.eau = plein;
            self.groupe.iter_mut().filter(|h| h.vivant()).for_each(|h| h.besoins.soif = 0);
            self.dire("Vous buvez longuement, puis vous remplissez les gourdes.");
        } else {
            let (m, _) = self.chercher_eau();
            self.passer(120);
            let i = self.essayer(qui, Competence::Survie, m, recit::recherche_eau);
            let n = match i {
                Issue::Exceptionnelle => plein,
                Issue::Reussite => plein / 2 + 1,
                Issue::Echec => 1,
                Issue::EchecCritique => 0,
            };
            self.eau = (self.eau + n).min(plein);
            if n > 1 {
                self.groupe.iter_mut().filter(|h| h.vivant()).for_each(|h| h.besoins.soif = 0);
            }
        }
        self.informer(format!("Eau : {} gourdes sur {plein}.", self.eau));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::partie::{Action, Options, Tonalite};
    use crate::personnage::Fiche;
    use crate::monde::TypeMonde;

    fn partie(besoins: i32) -> Partie {
        let mut regles = crate::reglementation::Regles::default();
        regles.valeurs.insert("besoins".into(), besoins);
        let o = Options {
            titre: "Essai".into(), theme: "medieval-fantastique".into(), tonalite: Tonalite::Serieuse, difficulte: Difficulte::Normal, mort_definitive: false, debut: String::new(),
            groupe: vec![Fiche { nom: "Mahaut".into(), archetype: "guerrier".into(), ..Fiche::default() }], type_monde: TypeMonde::Continents, graine: Some(3), regles,
        };
        let p = Partie::nouvelle(o, 0).unwrap();
        p.appliquer_regles();
        p
    }

    #[test]
    fn coupee_l_option_ne_change_rien() {
        let mut p = partie(0);
        p.passer(5 * 1440);
        assert!(p.groupe[0].besoins.vide() && p.groupe[0].besoins.gene() == 0);
        assert!(!p.choix().iter().any(|c| matches!(c.action, Action::Puiser { .. } | Action::Somme)));
    }

    #[test]
    fn manger_boire_dormir() {
        let mut p = partie(1);
        // Dans un village, une table et un puits.
        p.passer(1440);
        assert!(p.groupe[0].besoins.niveaux()[0] < SENSIBLE && p.groupe[0].besoins.niveaux()[1] < SENSIBLE);
        assert!(p.groupe[0].besoins.niveaux()[2] >= SENSIBLE);
        p.dormir(100);
        assert_eq!(p.groupe[0].besoins.niveaux()[2], 0);
        // En route, on vide ses sacs, puis le corps proteste.
        let (vivres, eau) = (p.vivres, p.eau);
        p.en_route = true;
        p.passer(2 * 1440);
        assert!(p.vivres < vivres && p.eau < eau && p.groupe[0].besoins.niveaux()[1] < SENSIBLE);
        let chance = p.groupe[0].chance_brute(Competence::Survie);
        (p.vivres, p.eau) = (0, 0);
        p.passer(6 * 1440);
        assert_eq!(p.groupe[0].besoins.niveaux(), [100; 3]);
        assert!(p.groupe[0].chance_brute(Competence::Survie) < chance && p.groupe[0].pv == 1 && p.groupe[0].debout());
        assert!(p.nouvelles.iter().any(|e| e.texte.contains("soif")), "{:?}", p.nouvelles);
        // De l'eau, un repas, une nuit : tout s'efface.
        p.en_route = false;
        p.passer(60);
        p.dormir(100);
        assert_eq!(p.groupe[0].besoins.gene(), 0);
        assert_eq!(p.eau, p.eau_max());
    }
}

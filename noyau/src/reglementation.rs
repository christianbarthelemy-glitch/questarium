//! Toutes les valeurs internes du jeu, à un seul endroit : ce qu'elles font, leurs limites, et ce
//! qu'elles valent dans chacune des cinq difficultés. L'écran « Règles du jeu » lit ce catalogue.
//!
//! Le joueur ne garde que ses écarts : une difficulté à lui, c'est une difficulté du jeu et ce
//! qu'il y a changé.
use crate::charme::{ObjetMagique, Sort};
use crate::hasard::Alea;
use crate::regles::Difficulte;
use crate::theme::{Arme, Armure, Theme, TypeAdversaire};
use serde::{Deserialize, Serialize};
use std::cell::Cell;
use std::collections::BTreeMap;

/// Quand un changement se voit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Portee {
    /// Dès la prochaine action.
    Aussitot,
    /// Dans les régions et les donjons que le groupe n'a pas encore atteints.
    Regions,
    /// Au début d'une aventure seulement.
    Debut,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Reglage {
    pub cle: &'static str,
    pub famille: &'static str,
    pub nom: &'static str,
    pub aide: &'static str,
    pub unite: &'static str,
    pub min: i32,
    pub max: i32,
    pub pas: i32,
    /// De Tranquille à Surhumain.
    pub valeurs: [i32; 5],
    pub portee: Portee,
    /// Dans la vue « Essentiel ».
    pub essentiel: bool,
    /// Peut aussi se régler pour une seule région.
    pub zone: bool,
}

macro_rules! catalogue {
    ($($famille:literal { $($id:ident $cle:literal $portee:ident $marque:literal $nom:literal $aide:literal $unite:literal [$min:literal $max:literal $pas:literal] $v:expr;)* })*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum R { $($($id,)*)* }
        pub const CATALOGUE: &[Reglage] = &[$($(Reglage {
            cle: $cle, famille: $famille, nom: $nom, aide: $aide, unite: $unite, min: $min, max: $max, pas: $pas,
            valeurs: $v, portee: Portee::$portee, essentiel: porte($marque, b'e'), zone: porte($marque, b'z'),
        },)*)*];
    };
}
const fn porte(marque: &str, lettre: u8) -> bool {
    let (m, mut k) = (marque.as_bytes(), 0);
    while k < m.len() {
        if m[k] == lettre {
            return true;
        }
        k += 1;
    }
    false
}
const fn p(v: i32) -> [i32; 5] {
    [v; 5]
}

// Marque : « e » dans la vue Essentiel, « z » réglable région par région.
catalogue! {
    "Difficulté" {
        BonusActions "bonus_actions" Aussitot "e" "Coup de pouce à vos actions" "S'ajoute à chaque chance de réussite du groupe, en combat comme ailleurs." "%" [-30 40 1] [15, 8, 0, -5, -10];
        Victoires "victoires" Aussitot "e" "Combats gagnés" "Près du pays de départ, des héros débutants et sans tactique gagnent cette part des combats. L'expérience du groupe ne change pas les adversaires : des héros aguerris gagnent plus souvent." "%" [30 99 1] [99, 98, 94, 85, 70];
        Eloignement "eloignement" Aussitot "e" "Adversaires plus forts au loin" "Ce qu'ils gagnent en force à chaque région qui vous sépare du pays de départ. 0 : partout pareil." "%" [0 50 1] [4, 5, 7, 9, 12];
        EloignementMax "eloignement_max" Aussitot "" "Force la plus grande, au loin" "Au bout du monde, les adversaires ne gagnent pas plus que cela." "%" [0 300 10] [30, 45, 60, 75, 100];
        Patience "patience" Aussitot "" "Patience des gens" "Plus c'est haut, plus une quête peut attendre avant de mal tourner." "%" [30 400 10] [200, 150, 100, 90, 70];
    }
    "Mort" {
        SurvieBonus "survie_bonus" Aussitot "e" "Chances de survivre à une chute" "S'ajoute à la chance de se relever quand un héros tombe et que la mort est définitive." "%" [-60 60 5] [15, 8, 0, -20, -40];
        EchecMortel "echec_mortel" Aussitot "" "Un simple échec est fatal" "Rater ce jet suffit pour mourir, même après une victoire. Sinon, seul un échec critique tue." "" [0 1 1] [0, 0, 1, 1, 1];
        SurvieVictoire "survie_victoire" Aussitot "" "Après une victoire" "Bonus à la survie quand le combat est gagné." "%" [0 75 5] p(40);
        SurvieFuite "survie_fuite" Aussitot "" "Après une fuite" "Bonus à la survie quand le groupe s'enfuit." "%" [0 75 5] p(30);
        SurvieDefaite "survie_defaite" Aussitot "" "Après une défaite" "Bonus à la survie quand tout le groupe est tombé." "%" [0 75 5] p(20);
    }
    "Dés" {
        DeBase "de_base" Aussitot "" "Chance de base" "Ce que vaut une action avant de compter les caractéristiques et les compétences." "%" [0 50 1] p(20);
        ParCarac "par_carac" Aussitot "" "Par point de caractéristique" "Ce que chaque point de force, d'agilité… ajoute à la chance." "%" [1 8 1] p(4);
        ParNiveau "par_niveau" Aussitot "" "Par niveau de compétence" "Ce que chaque niveau ajoute à la chance." "%" [1 15 1] p(8);
        ChanceMin "chance_min" Aussitot "" "Chance la plus faible" "Aucune action ne descend plus bas." "%" [1 30 1] p(5);
        ChanceMax "chance_max" Aussitot "" "Chance la plus forte" "Aucune action ne monte plus haut." "%" [70 99 1] p(95);
        Exploits "exploits" Aussitot "" "Part d'exploits" "Parmi les réussites, celles qui sont exceptionnelles." "%" [0 50 1] p(10);
        Desastres "desastres" Aussitot "" "Part de désastres" "Parmi les échecs, ceux qui tournent très mal." "%" [0 50 1] p(10);
        Suites "suites" Aussitot "" "Conséquences des exploits et des désastres" "Chaque réussite ou échec exceptionnel change vraiment la suite : blessure, réputation, trouvaille, garde brisée…" "" [0 1 1] p(1);
    }
    "Combats" {
        Aide "aide" Aussitot "" "Aider un compagnon" "Bonus à sa prochaine attaque." "%" [0 50 5] p(20);
        Protection "protection" Aussitot "" "Se protéger" "Malus pour qui attaque quelqu'un qui se protège." "%" [0 60 5] p(25);
        DePouvoir "de_pouvoir" Aussitot "" "Dé de la magie" "Plus il a de faces, plus les sorts qui blessent font mal." "faces" [4 20 1] p(10);
        Desertion "desertion" Aussitot "" "Adversaires qui fuient" "Chance, à chaque tour, qu'un adversaire mal en point abandonne." "%" [0 100 5] p(35);
        RemedeForce "remede_force" Aussitot "" "Force des potions" "Points de vie rendus, en plus d'un dé à huit faces." "PV" [0 30 1] p(6);
        VieHeros "vie_heros" Aussitot "" "Points de vie de base" "Ce qu'un héros possède avant de compter sa constitution." "PV" [4 40 1] p(12);
    }
    "Magie" {
        EnergieReserve "energie_reserve" Aussitot "e" "Réserve d'énergie" "Ce dont un magicien dispose pour lancer ses sorts. 200 : deux fois plus." "%" [30 300 10] p(100);
        EnergieRetour "energie_retour" Aussitot "" "Vitesse de recharge" "Part de la réserve qui revient en une nuit. Une heure de méditation en rend le tiers. Vaut aussi pour les objets." "%" [20 300 10] p(100);
        ObjetsMagiques "objets_magiques" Aussitot "e" "Objets magiques trouvés" "0 : on n'en trouve jamais. 200 : deux fois plus souvent." "%" [0 400 10] [130, 120, 100, 90, 80];
    }
    "Blessures" {
        BlessureJours "blessure_jours" Aussitot "e" "Durée des blessures" "Nombre de jours avant de guérir, à un près." "jours" [1 20 1] [2, 3, 4, 5, 6];
        BlessuresMax "blessures_max" Aussitot "" "Blessures à la fois" "0 : personne n'est jamais blessé durablement." "" [0 4 1] p(2);
        BlessureGravite "blessure_gravite" Aussitot "" "Gravité" "La gêne que cause une blessure. 100 : comme à l'origine." "%" [25 300 25] p(100);
        PeurDefaite "peur_defaite" Aussitot "" "Peurs après une défaite" "Chance qu'un héros garde une peur." "%" [0 100 5] p(60);
    }
    "Repos" {
        ReposDehors "repos_dehors" Aussitot "e" "Nuit à la belle étoile" "Part des points de vie rendue par une nuit de camp." "%" [5 100 5] [100, 75, 50, 35, 20];
        PrixAuberge "prix_auberge" Aussitot "" "Prix de l'auberge" "Par personne et par nuit." "or" [0 50 1] p(5);
        Progression "progression" Aussitot "e" "Vitesse de progression" "200 : les compétences montent deux fois plus vite." "%" [25 400 25] p(100);
    }
    "Récompenses" {
        OrDepart "or_depart" Debut "" "Or de départ" "Par personnage." "or" [0 500 10] p(30);
        RemedesDepart "remedes_depart" Debut "" "Potions de départ" "Pour tout le groupe." "" [0 20 1] p(2);
        Gains "gains" Aussitot "e" "Or trouvé et gagné" "Trésors, butins et petites trouvailles. 200 : deux fois plus." "%" [0 500 10] p(100);
        QueteGain "quete_gain" Regions "" "Or des quêtes" "Ce que promettent les gens. 200 : deux fois plus." "%" [0 500 10] p(100);
        PotionButin "potion_butin" Aussitot "" "Potions dans le butin" "Chance d'en trouver une après une victoire." "%" [0 100 5] p(15);
        PerteDefaite "perte_defaite" Aussitot "" "Or perdu dans une défaite" "Part de la bourse qui disparaît." "%" [0 100 5] p(50);
    }
    "Voyages" {
        DangerRoute "danger_route" Aussitot "ez" "Mauvaises rencontres en route" "Chance d'être attaqué pendant un trajet." "%" [0 80 1] [4, 7, 10, 14, 20];
        MalFrequentes "mal_frequentes" Aussitot "ez" "Lieux sauvages mal fréquentés" "Les autres sont paisibles : on peut s'y promener et y dormir." "%" [0 100 5] [10, 15, 20, 30, 45];
        DangerMauvais "danger_mauvais" Aussitot "z" "Danger d'un lieu mal fréquenté" "Chance d'y faire une mauvaise rencontre en explorant." "%" [0 100 5] p(45);
        DangerPaisible "danger_paisible" Aussitot "z" "Danger d'un lieu paisible" "Même là, une surprise reste possible." "%" [0 50 1] [0, 1, 3, 5, 8];
        DangerAdversaire "danger_adversaire" Aussitot "" "Le grand adversaire rend les routes moins sûres" "Ce que chaque étape de son plan ajoute au danger." "%" [0 15 1] [0, 1, 2, 3, 4];
        Allure "allure" Aussitot "" "Allure de marche" "200 : les trajets durent moitié moins longtemps." "%" [25 400 25] p(100);
        Vivres "vivres" Aussitot "e" "Vivres" "Rations que chacun mange par jour loin des villages. 0 : personne n'a faim." "" [0 3 1] [0, 1, 1, 1, 1];
        PrixVivres "prix_vivres" Aussitot "" "Prix d'une ration" "Dans les villes et les villages." "or" [0 20 1] p(1);
        VivresMax "vivres_max" Aussitot "" "Rations portées" "Par personne, au plus." "" [5 60 1] p(15);
        Faim "faim" Aussitot "" "Effet de la faim" "Part des points de vie perdue par jour sans manger, et sans boire ni dormir si vous gérez ces besoins. Elle ne tue jamais." "%" [0 50 5] [5, 5, 10, 15, 20];
        Saisons "saisons" Aussitot "" "Durée d'une saison" "En jours de jeu. L'hiver ralentit la marche, et la cueillette y est maigre." "jours" [5 120 5] p(30);
    }
    "Faim, soif et fatigue" {
        Besoins "besoins" Aussitot "e" "Gérer la faim, la soif et la fatigue" "Chacun doit manger, boire et dormir. Le groupe puise tout seul dans ses vivres et ses gourdes." "" [0 1 1] p(0);
        TientFaim "tient_faim" Aussitot "" "Temps sans manger avant d'être à bout" "On commence à le sentir à la moitié." "heures" [24 240 6] [120, 96, 72, 60, 48];
        TientSoif "tient_soif" Aussitot "" "Temps sans boire avant d'être à bout" "La chaleur donne soif plus vite." "heures" [24 120 6] [60, 48, 42, 36, 30];
        TientVeille "tient_veille" Aussitot "" "Temps sans dormir avant d'être à bout" "Marcher fatigue davantage." "heures" [24 96 4] [48, 44, 36, 36, 32];
        BesoinsGene "besoins_gene" Aussitot "" "Gêne quand on est à bout" "Ce que la faim, la soif et la fatigue retirent chacune à toutes les chances." "%" [0 40 5] [5, 10, 15, 20, 25];
        EauMax "eau_max" Aussitot "" "Gourdes portées" "Par personne. Une gourde dure une demi-journée." "" [1 12 1] [8, 6, 4, 4, 3];
    }
    "Terrains" {
        TaillePlanete "taille_planete" Debut "e" "Taille de la planète" "Elle se mesure en régions à découvrir, de quelques centaines à plusieurs milliers." "" [16 64 8] p(32);
        Mer "mer" Debut "e" "Part de mer" "Dans un monde d'îles, il y en a toujours davantage." "%" [25 85 1] p(62);
        Montagnes "montagnes" Debut "" "Montagnes" "Hauteur et étendue des chaînes de montagnes." "%" [0 200 10] p(100);
        Forets "forets" Debut "" "Forêts" "Pluies sur la planète : elles font pousser les forêts et grossir les fleuves." "%" [30 200 10] p(100);
        Deserts "deserts" Debut "" "Déserts" "Sécheresse derrière les montagnes et sous les tropiques." "%" [0 200 10] p(100);
        Chaleur "chaleur" Debut "" "Chaleur" "Écart avec un climat tempéré. Plus froid : plus de glaces." "°" [-15 15 1] p(0);
    }
    "Contrées" {
        LieuxMin "lieux_min" Regions "" "Lieux dans la plus petite région" "" "" [8 42 1] p(8);
        LieuxMax "lieux_max" Regions "e" "Lieux dans la plus grande région" "" "" [8 60 1] p(42);
        Villes "villes" Regions "" "Villes et villages" "200 : deux fois plus de monde, et moins d'espaces sauvages." "%" [25 200 25] p(100);
        NbDonjons "nb_donjons" Regions "" "Donjons" "Chaque donjon apporte une quête." "%" [25 200 25] p(100);
        Distances "distances" Regions "" "Distance entre les lieux" "200 : des trajets deux fois plus longs." "%" [50 250 10] p(100);
    }
    "Donjons" {
        SallesMin "salles_min" Regions "" "Salles au moins" "" "" [5 24 1] p(6);
        SallesMax "salles_max" Regions "" "Salles au plus" "Les régions lointaines en ont quelques-unes de plus." "" [5 24 1] p(9);
        Grottes "grottes" Regions "" "Part de grottes" "Les autres sont des forteresses, avec des salles droites et des couloirs." "%" [0 100 5] p(50);
        Detours "detours" Regions "" "Détours" "Chemins en plus, qui font des boucles." "" [0 6 1] p(1);
        Secrets "secrets" Regions "" "Passages secrets" "Part des détours qui sont cachés." "%" [0 100 5] p(60);
        PortesFermees "portes_fermees" Regions "" "Porte du gardien fermée" "Il faut alors trouver la clé, crocheter ou enfoncer." "%" [0 100 5] p(100);
        Rencontres "rencontres" Regions "e" "Salles avec des adversaires" "" "%" [0 100 5] p(40);
        Pieges "pieges" Regions "" "Salles piégées" "" "%" [0 100 5] p(20);
        Tresors "tresors" Regions "" "Salles avec un trésor" "" "%" [0 100 5] p(20);
    }
    "Factions" {
        FactionsRythme "factions_rythme" Aussitot "" "Les factions avancent tous les…" "0 : elles ne bougent plus." "jours" [0 60 1] p(4);
        FactionsNombre "factions_nombre" Regions "" "Factions par région" "" "" [0 4 1] p(2);
    }
    "Grand adversaire" {
        AdversaireRythme "adversaire_rythme" Aussitot "" "Son plan avance tous les…" "0 : il attend." "jours" [0 90 1] p(12);
        AdversaireForce "adversaire_force" Aussitot "" "Son endurance" "Comparée à celle d'un gardien de donjon." "%" [50 300 5] p(115);
    }
    "Compagnons" {
        Veillees "veillees" Aussitot "" "Soirées où il se passe quelque chose" "On se confie, on se rapproche ou on se dispute." "%" [0 100 5] p(35);
        Disputes "disputes" Aussitot "" "Part de disputes" "Entre deux compagnons qui n'ont pas encore de lien." "%" [0 100 5] p(45);
    }
}

thread_local! {
    /// Les valeurs en vigueur pour l'aventure dont on s'occupe.
    static EN_VIGUEUR: [Cell<i32>; CATALOGUE.len()] = std::array::from_fn(|i| Cell::new(CATALOGUE[i].valeurs[2]));
}

/// La valeur en vigueur. `Regles::appliquer` la choisit, à l'entrée de chaque action.
pub fn regle(r: R) -> i32 {
    EN_VIGUEUR.with(|t| t[r as usize].get())
}
/// `n`, multiplié par un pourcentage.
pub fn part(n: i32, r: R) -> i32 {
    (n * regle(r) + 50) / 100
}

/// Les règles choisies par le joueur.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Regles {
    /// Nom de la difficulté inventée par le joueur, ou rien.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub nom: String,
    /// Seulement ce qui s'écarte de la difficulté.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub valeurs: BTreeMap<String, i32>,
    /// Les tableaux du joueur, à la place de ceux du thème.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub armes: Option<Vec<Arme>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub armures: Option<Vec<Armure>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adversaires: Option<Vec<TypeAdversaire>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sorts: Option<Vec<Sort>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub objets_magiques: Option<Vec<ObjetMagique>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prix_remede: Option<i32>,
}

impl Regles {
    fn valeur(&self, r: &Reglage, d: Difficulte) -> i32 {
        self.valeurs.get(r.cle).copied().unwrap_or(r.valeurs[d as usize]).clamp(r.min, r.max)
    }
    /// Met ces règles en vigueur ; `zone` : ce qui change dans la région où se trouve le groupe.
    pub fn appliquer(&self, d: Difficulte, zone: Option<&BTreeMap<String, i32>>) {
        EN_VIGUEUR.with(|t| {
            for (r, v) in CATALOGUE.iter().zip(t) {
                let ici = zone.filter(|_| r.zone).and_then(|z| z.get(r.cle));
                v.set(ici.map_or_else(|| self.valeur(r, d), |x| (*x).clamp(r.min, r.max)));
            }
        });
        // Deux curseurs qui se croisent ne bloquent rien.
        EN_VIGUEUR.with(|t| {
            for (a, b) in [(R::LieuxMin, R::LieuxMax), (R::SallesMin, R::SallesMax)] {
                t[b as usize].set(t[b as usize].get().max(t[a as usize].get()));
            }
        });
    }
    /// Le thème, avec les tableaux du joueur. Ce qu'un tableau rendrait injouable est remis d'aplomb.
    pub fn appliquer_au_theme(&self, t: &mut Theme) {
        if let Some(p) = self.prix_remede {
            t.prix_remede = p;
        }
        // Une arme que quelqu'un porte ne disparaît pas ; on peut en ajouter.
        fn fondre<T: Clone>(origine: &mut Vec<T>, choisis: &Option<Vec<T>>, id: impl Fn(&T) -> &String) {
            for c in choisis.iter().flatten().filter(|c| !id(c).is_empty()) {
                match origine.iter_mut().find(|o| id(o) == id(c)) {
                    Some(o) => *o = c.clone(),
                    None => origine.push(c.clone()),
                }
            }
        }
        fondre(&mut t.armes, &self.armes, |a| &a.id);
        fondre(&mut t.armures, &self.armures, |a| &a.id);
        fondre(&mut t.sorts, &self.sorts, |a| &a.id);
        fondre(&mut t.objets_magiques, &self.objets_magiques, |a| &a.id);
        // Un adversaire du jeu garde ses milieux et son rang : chaque lieu a toujours quelqu'un à y mettre.
        for a in self.adversaires.iter().flatten().filter(|a| !a.id.is_empty()) {
            match t.adversaires.iter_mut().find(|o| o.id == a.id) {
                Some(o) => *o = TypeAdversaire { milieux: o.milieux.clone(), chef: o.chef, ..a.clone() },
                None => t.adversaires.push(a.clone()),
            }
        }
        t.borner();
    }
}

/// Un nombre qui ne dépend que de ce texte, entre 0 et 99.
pub(crate) fn sort(texte: &str) -> i32 {
    Alea::new(crate::monde::graine(texte)).entre(0, 99)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogue_sain() {
        let mut cles: Vec<_> = CATALOGUE.iter().map(|r| r.cle).collect();
        cles.sort();
        cles.dedup();
        assert_eq!(cles.len(), CATALOGUE.len());
        for r in CATALOGUE {
            assert!(r.valeurs.iter().all(|v| (r.min..=r.max).contains(v)), "{}", r.cle);
            assert!(r.min < r.max && (r.max - r.min) % r.pas == 0, "{}", r.cle);
        }
        let n = CATALOGUE.iter().filter(|r| r.essentiel).count();
        assert!((10..=18).contains(&n), "{n}");
    }

    #[test]
    fn ecarts_et_zones() {
        let mut r = Regles::default();
        r.appliquer(Difficulte::Surhumain, None);
        assert_eq!(regle(R::BonusActions), -10);
        r.valeurs.insert("bonus_actions".into(), 999);
        r.valeurs.insert("lieux_min".into(), 30);
        r.valeurs.insert("lieux_max".into(), 10);
        r.appliquer(Difficulte::Normal, Some(&[("danger_route".to_string(), 0), ("par_carac".to_string(), 8)].into()));
        assert_eq!((regle(R::BonusActions), regle(R::DangerRoute), regle(R::ParCarac), regle(R::LieuxMax)), (40, 0, 4, 30));
    }
}

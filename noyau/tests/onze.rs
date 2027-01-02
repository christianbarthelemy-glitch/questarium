//! Version 0.11 : la difficulté suit l'éloignement, les exploits et les désastres ont des suites, on va partout d'un seul choix.
use questarium_noyau::{combat::*, hasard::Alea, monde::TypeMonde, partie::*, personnage::{Etat, Fiche}, regles::*};

fn partie(n: usize, graine: u64) -> Partie {
    let o = Options {
        titre: "Essai".into(), theme: "medieval-fantastique".into(), tonalite: Tonalite::Serieuse, difficulte: Difficulte::Normal, mort_definitive: false, debut: String::new(),
        groupe: ["guerrier", "mage", "voleur"][..n].iter().map(|a| Fiche { nom: format!("Héros {a}"), archetype: a.to_string(), ..Fiche::default() }).collect(),
        type_monde: if graine % 2 == 1 { TypeMonde::Iles } else { TypeMonde::Continents }, graine: Some(graine), regles: Default::default(),
    };
    Partie::nouvelle(o, 0).unwrap()
}

#[test]
fn plus_loin_plus_fort() {
    for graine in [3, 4] {
        let mut p = partie(2, graine);
        p.appliquer_regles();
        assert_eq!((p.lieu, p.force_des_adversaires()), (0, 0));
        // Gagner des niveaux sur place n'y change rien.
        p.groupe[0].competences.insert(Competence::CombatRapproche, 5);
        p.groupe[0].arme = "lame-runique".into();
        assert_eq!(p.force_des_adversaires(), 0);
        let mut forces = vec![0];
        for _ in 0..12 {
            // On repart toujours d'un passage, vers la région la plus lointaine que l'on voie.
            let depart = (0..p.monde.lieux.len()).filter(|i| p.monde.lieux[*i].contree == p.monde.lieux[p.lieu].contree && !p.monde.lieux[*i].departs.is_empty()).max_by_key(|i| p.monde.sur_la_planete(*i).1).unwrap();
            p.lieu = depart;
            p.vivres = 999;
            let c = p.choix().into_iter().filter(|c| matches!(c.action, Action::Expedition { .. })).last();
            let Some(c) = c else { break };
            assert!(c.detail.contains("votre pays de départ"), "{}", c.detail);
            p.agir(c.action).unwrap();
            (p.menace, p.combat, p.perdue) = (None, None, false);
            p.groupe.iter_mut().for_each(|h| (h.etat, h.pv) = (Etat::Debout, h.pv_max()));
            forces.push(p.force_des_adversaires());
        }
        println!("{graine} : {forces:?}");
        assert!(forces.iter().max().unwrap() > &10 && forces.iter().all(|f| *f <= 60));
    }
}

/// Joue la même action avec d'autres dés jusqu'à obtenir cette issue, et rend la partie d'après.
fn jusqu_a(p: &Partie, a: &Action, voulu: Issue) -> Partie {
    (0..4000)
        .find_map(|g| {
            let mut q = Partie { alea: Alea::new(g), nouvelles: vec![], ..p.clone() };
            q.agir(a.clone()).unwrap();
            let premier = q.nouvelles.iter().find_map(|e| e.tirage.as_ref()).map(|t| t.issue);
            (premier == Some(voulu)).then_some(q)
        })
        .expect("issue jamais tirée")
}
fn dit(p: &Partie, mot: &str) -> bool {
    p.nouvelles.iter().any(|e| e.texte.starts_with(mot))
}

#[test]
fn chaque_coup_exceptionnel_a_une_suite() {
    let p = partie(3, 4);
    let mut essayees = 0;
    for c in p.choix() {
        if c.chance.is_none() || matches!(c.action, Action::Discuter { .. }) {
            continue;
        }
        essayees += 1;
        assert!(dit(&jusqu_a(&p, &c.action, Issue::Exceptionnelle), "Exploit"), "{}", c.libelle);
        let d = jusqu_a(&p, &c.action, Issue::EchecCritique);
        assert!(dit(&d, "Désastre"), "{}", c.libelle);
        assert!(d.suites.is_empty());
    }
    assert!(essayees > 1);
    // Une action libre, même sans effet prévu, pour chaque compétence.
    for c in Competence::TOUTES {
        let plan = questarium_noyau::libre::Plan { personnage: 1, competence: c, epreuve: Some(Epreuve::Normale), duree: 5, reussite: vec![], echec: vec![], souvenir_reussite: String::new(), souvenir_echec: String::new() };
        let a = Action::Libre { plan, intention: "J'essaie.".into() };
        for (i, mot) in [(Issue::Exceptionnelle, "Exploit"), (Issue::EchecCritique, "Désastre")] {
            let q = jusqu_a(&p, &a, i);
            assert!(dit(&q, mot), "{c:?} {i:?}");
            // Quelque chose a vraiment changé, au-delà du texte.
            let etat = |p: &Partie| (p.or, p.remedes, p.vivres, p.elan(), p.renom(0), p.monde.lieux.iter().filter(|l| l.connu).count(), p.groupe.iter().map(|h| (h.pv, h.energie, h.blessures.len())).collect::<Vec<_>>(), p.informations.len());
            let temoin = p.clone();
            
            assert_ne!(etat(&q), etat(&temoin), "{c:?} {i:?}");
        }
    }
    // L'option coupée, plus rien.
    let mut sans = p.clone();
    sans.regles.valeurs.insert("suites".into(), 0);
    let a = p.choix().into_iter().find(|c| matches!(c.action, Action::Recruter { .. })).unwrap().action;
    assert!(!dit(&jusqu_a(&sans, &a, Issue::EchecCritique), "Désastre"));
}

#[test]
fn l_elan_se_voit_et_ne_sert_qu_une_fois() {
    let mut p = partie(2, 4);
    let chance = |p: &Partie| p.choix().iter().find(|c| matches!(c.action, Action::Camper { .. })).unwrap().chance.unwrap();
    let avant = chance(&p);
    p.desavantage = true;
    assert_eq!(chance(&p), avant - 20);
    p.agir(Action::Camper { personnage: 0 }).unwrap();
    assert!(p.nouvelles.iter().any(|e| e.tirage.is_some()));
    p.desavantage = false;
    p.avantage = true;
    assert!(chance(&p) > avant - 20);
}

#[test]
fn en_combat_aussi() {
    let p = partie(3, 4);
    p.appliquer_regles();
    let t = p.theme();
    let (mut exploits, mut desastres) = (0, 0);
    for g in 0..60 {
        let mut a = Alea::new(g);
        let h = p.groupe.iter().enumerate().map(|(i, x)| Combattant::heros(&t, i, x));
        let tous = h.chain(composer(&t, &p.groupe, "route", false, 0, &mut a)).collect();
        let ev = Combat::nouveau(tous, 0, false, &mut a).jouer_seul(&mut a);
        for (k, e) in ev.iter().enumerate() {
            if let Evenement::Attaque { tirage, .. } = e {
                let suivi = matches!(ev.get(k + 1), Some(Evenement::Effet(_)));
                let fort = matches!(tirage.issue, Issue::Exceptionnelle | Issue::EchecCritique);
                assert_eq!(suivi, fort);
                exploits += i32::from(tirage.issue == Issue::Exceptionnelle);
                desastres += i32::from(tirage.issue == Issue::EchecCritique);
            }
        }
    }
    assert!(exploits > 20 && desastres > 20, "{exploits} {desastres}");
}

#[test]
fn aller_partout_d_un_seul_choix() {
    let mut p = partie(2, 4);
    p.regles.valeurs.insert("danger_route".into(), 0);
    p.monde.lieux.iter_mut().filter(|l| l.contree == 0).for_each(|l| (l.connu, l.visite) = (true, true));
    let c = p.choix();
    let buts: Vec<usize> = c.iter().filter_map(|c| match c.action {
        Action::Itineraire { lieu } => Some(lieu),
        Action::Voyager { route } => { let r = &p.monde.routes[route]; Some(r.a + r.b - p.lieu) }
        _ => None,
    }).collect();
    // Chaque lieu connu de la région, une seule fois.
    let (mut vus, tous) = (buts.clone(), p.monde.lieux.iter().filter(|l| l.contree == 0).count() - 1);
    vus.sort();
    vus.dedup();
    assert_eq!((vus.len(), buts.len()), (tous, tous));
    let loin = c.iter().rev().find(|c| matches!(c.action, Action::Itineraire { .. })).unwrap();
    println!("{} ({})", loin.libelle, loin.detail);
    let Action::Itineraire { lieu } = loin.action else { unreachable!() };
    p.agir(loin.action.clone()).unwrap();
    assert!(p.lieu == lieu || p.menace.is_some() || p.combat.is_some());
}

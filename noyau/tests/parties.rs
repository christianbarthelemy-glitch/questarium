//! Des parties entières jouées par un joueur automatique.
use questarium_noyau::{combat::Geste, hasard::Alea, partie::*, personnage::Fiche, regles::*, sauvegarde::*, vue::vue};

fn options(d: Difficulte, n: usize, mort: bool, graine: u64) -> Options {
    let f = ["guerrier", "mage", "voleur", "soigneur"];
    Options {
        titre: "Essai".into(),
        theme: "medieval-fantastique".into(),
        tonalite: Tonalite::Serieuse,
        difficulte: d,
        mort_definitive: mort,
        debut: String::new(),
        groupe: f[..n].iter().map(|a| Fiche { nom: format!("Héros {a}"), archetype: a.to_string(), description: String::new(), caracs: None, competences: None }).collect(),
        graine: Some(graine),
    }
}

/// Un joueur prudent, mais pas malin.
fn jouer(p: &mut Partie, coups: usize, a: &mut Alea) {
    for _ in 0..coups {
        let choix = p.choix();
        if choix.is_empty() {
            assert!(p.perdue);
            return;
        }
        let pv: i32 = p.groupe.iter().map(|h| h.pv).sum();
        let max: i32 = p.groupe.iter().filter(|h| h.vivant()).map(|h| h.pv_max()).sum();
        let blesse = pv * 10 < max * 6;
        let note = |c: &Choix| match &c.action {
            Action::CombatAutomatique => 100,
            Action::RendreQuete { .. } | Action::AccepterQuete { .. } => 95,
            Action::Soigner { .. } if blesse => 92,
            Action::BoireRemede { .. } if blesse => 91,
            Action::Auberge if blesse => 90,
            Action::Camper { .. } if blesse && p.donjon.is_none() => 88,
            Action::SortirDonjon if blesse => 89,
            Action::Fouiller { .. } => 80,
            Action::EntrerDonjon if !blesse => 75,
            Action::AcheterArme { .. } | Action::AcheterArmure { .. } | Action::AcheterRemede => 60,
            Action::Avancer { .. } | Action::Voyager { .. } => 50,
            _ => 40,
        };
        let c = choix.iter().max_by_key(|c| note(c) + a.entre(0, 30)).unwrap().clone();
        p.agir(c.action).unwrap();
        // Rien d'impossible, à aucun moment.
        assert!(p.or >= 0 && p.remedes >= 0);
        for h in &p.groupe {
            assert!(h.pv >= 0 && h.pv <= h.pv_max() && h.energie >= 0);
            assert_eq!(h.pv > 0, h.debout());
        }
        assert!(p.perdue || p.groupe.iter().any(|h| h.debout()));
        let v = vue(p);
        assert_eq!(v["choix"].as_array().unwrap().is_empty(), p.perdue);
        p.nouvelles.clear();
    }
}

/// Prochaine route vers un lieu, par le plus petit nombre d'étapes.
fn route_vers(p: &Partie, but: usize) -> Option<usize> {
    let mut avant = vec![None; p.monde.lieux.len()];
    let mut file = std::collections::VecDeque::from([but]);
    avant[but] = Some(usize::MAX);
    while let Some(l) = file.pop_front() {
        for (i, v, _) in p.monde.routes_de(l) {
            if avant[v].is_none() {
                avant[v] = Some(i);
                file.push_back(v);
            }
        }
    }
    avant[p.lieu].filter(|r| *r != usize::MAX)
}

/// Premier passage à prendre vers la salle non visitée la plus proche, sinon vers l'entrée.
fn passage_utile(p: &Partie, sortir: bool) -> Option<usize> {
    use questarium_noyau::donjon::EtatPassage::*;
    let dd = p.donjon.as_ref()?;
    let d = &p.monde.donjons[dd.donjon];
    let mut file = std::collections::VecDeque::from([(dd.salle, None)]);
    let mut vues = vec![dd.salle];
    while let Some((s, premier)) = file.pop_front() {
        let but = if sortir { s == 0 } else { !d.salles[s].visitee || (d.salles[s].contenu == questarium_noyau::donjon::Contenu::Gardien && !d.salles[s].reglee) || d.voisins(s).any(|(_, _, x)| x.etat == Verrouille && d.cle_trouvee) };
        if but && s != dd.salle {
            return premier;
        }
        for (i, v, x) in d.voisins(s) {
            if (x.etat == Ouvert || (x.etat == Verrouille && d.cle_trouvee && s == dd.salle)) && !vues.contains(&v) {
                vues.push(v);
                file.push_back((v, premier.or(Some(i))));
            }
        }
    }
    None
}

/// Un joueur qui va droit à sa première quête, se soigne, et revient la rendre.
fn jouer_quete(p: &mut Partie) -> usize {
    use questarium_noyau::monde::EtatQuete::*;
    for coups in 0..600 {
        if p.perdue || p.monde.quetes[0].etat == Rendue {
            return coups;
        }
        let q = p.monde.quetes[0].clone();
        let but = if q.etat == Accomplie { p.monde.habitants[q.donneur].lieu } else { p.monde.lieu_du_donjon(q.donjon) };
        let route = route_vers(p, but);
        let vivants = || p.groupe.iter().filter(|h| h.vivant());
        let blesse = vivants().any(|h| h.pv * 2 < h.pv_max());
        let frais = vivants().all(|h| h.pv * 10 >= h.pv_max() * 9);
        let passage_a_prendre = passage_utile(p, q.etat == Accomplie || blesse);
        let note = |c: &Choix| match &c.action {
            Action::CombatAutomatique | Action::AccepterQuete { quete: 0 } | Action::RendreQuete { quete: 0 } => 100,
            Action::Surprendre => 90,
            Action::Soigner { .. } if !frais => 85,
            Action::BoireRemede { .. } if blesse => 84,
            Action::Auberge if !frais => 80,
            Action::Camper { .. } if !frais => 79,
            Action::SortirDonjon if q.etat == Accomplie || blesse => 78,
            Action::AcheterRemede if p.remedes < 4 => 70,
            Action::Fouiller { .. } => 60,
            Action::EntrerDonjon if q.etat != Accomplie && route.is_none() => 60,
            Action::Avancer { passage } if Some(*passage) == passage_a_prendre => 55,
            Action::Ouvrir { .. } => 45,
            Action::Avancer { .. } => 40,
            Action::Voyager { route: r } if Some(*r) == route => 50,
            Action::Voyager { .. } => 1,
            _ => 0,
        };
        let a = p.choix().iter().max_by_key(|c| note(c)).unwrap().action.clone();
        p.agir(a).unwrap();
        p.nouvelles.clear();
    }
    600
}

/// Une quête doit pouvoir se finir à chaque difficulté, et la difficulté doit se sentir.
#[test]
fn premiere_quete_selon_la_difficulte() {
    let resultats: Vec<(Difficulte, usize, usize, usize)> = std::thread::scope(|s| {
        let fils: Vec<_> = Difficulte::TOUTES
            .into_iter()
            .map(|d| {
                s.spawn(move || {
                    let (mut finies, mut morts, mut coups) = (0, 0, 0);
                    for g in 0..20 {
                        let mut p = Partie::nouvelle(options(d, 3, true, g), 0).unwrap();
                        coups += jouer_quete(&mut p);
                        finies += usize::from(p.monde.quetes[0].etat == questarium_noyau::monde::EtatQuete::Rendue);
                        morts += p.groupe.iter().filter(|h| !h.vivant()).count();
                    }
                    (d, finies, morts, coups / 20)
                })
            })
            .collect();
        fils.into_iter().map(|f| f.join().unwrap()).collect()
    });
    for r in &resultats {
        println!("{:?} : {}/20 quêtes finies, {} morts sur 60, {} actions en moyenne", r.0, r.1, r.2, r.3);
    }
    assert!(resultats[0].1 == 20 && resultats[2].1 >= 14 && resultats[4].1 >= 1, "{resultats:?}");
    assert!(resultats[0].2 < resultats[2].2 && resultats[2].2 < resultats[4].2, "{resultats:?}");
}

/// Au hasard, dans toutes les directions : aucun état impossible.
#[test]
fn parties_au_hasard() {
    std::thread::scope(|s| {
        for d in Difficulte::TOUTES {
            s.spawn(move || {
                for g in 0..6 {
                    let mut p = Partie::nouvelle(options(d, 1 + (g % 4) as usize, true, g), 0).unwrap();
                    jouer(&mut p, 200, &mut Alea::new(g + 1000));
                }
            });
        }
    });
}

#[test]
fn sans_mort_definitive_on_ne_perd_jamais() {
    for g in 0..8 {
        let mut p = Partie::nouvelle(options(Difficulte::Surhumain, 2, false, g), 0).unwrap();
        jouer(&mut p, 200, &mut Alea::new(g));
        assert!(!p.perdue && p.groupe.iter().all(|h| h.vivant()));
    }
    let mut o = options(Difficulte::Normal, 1, true, 1);
    o.tonalite = Tonalite::Cosy;
    assert!(!Partie::nouvelle(o, 0).unwrap().mort_definitive);
}

#[test]
fn meme_graine_meme_partie() {
    let faire = || {
        let mut p = Partie::nouvelle(options(Difficulte::Normal, 3, true, 5), 0).unwrap();
        jouer(&mut p, 120, &mut Alea::new(9));
        p
    };
    assert_eq!(faire(), faire());
}

#[test]
fn action_interdite_sans_effet() {
    let mut p = Partie::nouvelle(options(Difficulte::Normal, 2, true, 5), 0).unwrap();
    let avant = p.clone();
    for a in [
        Action::SortirDonjon,
        Action::Combat { geste: Geste::Fuir },
        Action::Voyager { route: 9999 },
        Action::Discuter { habitant: 0, competence: Competence::Persuasion, personnage: 42 },
        Action::RendreQuete { quete: 0 },
        Action::Tenter { personnage: 7, competence: Competence::Savoir, epreuve: Epreuve::Normale, intention: "x".into() },
    ] {
        assert!(p.agir(a).is_err());
        assert_eq!(p, avant);
    }
}

#[test]
fn enregistrer_reprendre_revenir() {
    let tmp = tempfile::tempdir().unwrap();
    let mut s = Session::creer(tmp.path(), Partie::nouvelle(options(Difficulte::Facile, 3, false, 11), 0).unwrap()).unwrap();
    let mut a = Alea::new(4);
    for _ in 0..80 {
        let c = s.partie.choix();
        let x = a.choisir(&c).clone();
        s.agir(x.action).unwrap();
    }
    let mut r = Session::ouvrir(&s.dossier).unwrap();
    assert_eq!(r.partie, s.partie);
    assert_eq!(r.journal, s.journal);
    // La suite est identique après rechargement : le hasard est enregistré aussi.
    let c = s.partie.choix()[0].action.clone();
    s.partie.agir(c.clone()).unwrap();
    r.partie.agir(c).unwrap();
    assert_eq!(r.partie.alea, s.partie.alea);

    let mut r = Session::ouvrir(&s.dossier).unwrap();
    let v = r.sauvegardes().unwrap();
    assert!(v.len() >= 2);
    r.restaurer(v.len() - 1).unwrap();
    assert!(r.journal.iter().all(|e| e.n <= r.partie.derniere));
    let c = r.partie.choix()[0].action.clone();
    r.agir(c).unwrap();
    let r2 = Session::ouvrir(&r.dossier).unwrap();
    assert_eq!(r2.journal, r.journal);
    assert_eq!(r2.partie, r.partie);

    // Même titre : un autre dossier. Fichier abîmé : signalé, pas fatal.
    let s2 = Session::creer(tmp.path(), Partie::nouvelle(options(Difficulte::Facile, 1, false, 1), 0).unwrap()).unwrap();
    assert_ne!(s2.dossier, r.dossier);
    std::fs::write(s2.dossier.join("etat.json"), "{").unwrap();
    let l = lister(tmp.path()).unwrap();
    assert_eq!(l.len(), 2);
    assert_eq!(l.iter().filter(|x| x.erreur.is_some()).count(), 1);
}

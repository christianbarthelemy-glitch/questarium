//! Version 0.8 : un monde qui bouge, un grand adversaire, des compagnons, des blessures.
use questarium_noyau::{donjon::*, ia, monde::{EtatQuete::*, TypeMonde}, partie::*, personnage::Fiche, regles::*, sauvegarde::*, vue::vue};
use std::collections::VecDeque;

fn partie(d: Difficulte, mort: bool, graine: u64) -> Partie {
    let o = Options {
        titre: "Essai".into(),
        theme: "medieval-fantastique".into(),
        tonalite: Tonalite::Serieuse,
        difficulte: d,
        mort_definitive: mort,
        debut: String::new(),
        groupe: ["guerrier", "mage", "voleur", "soigneur"].iter().map(|a| Fiche { nom: format!("Héros {a}"), archetype: a.to_string(), ..Fiche::default() }).collect(),
        type_monde: if graine % 2 == 0 { TypeMonde::Iles } else { TypeMonde::Continents },
        graine: Some(graine),
        regles: Default::default(),
    };
    Partie::nouvelle(o, 0).unwrap()
}

fn route_vers(p: &Partie, but: usize) -> Option<usize> {
    let mut avant = vec![None; p.monde.lieux.len()];
    let mut file = VecDeque::from([but]);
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

fn passage_utile(p: &Partie, sortir: bool) -> Option<usize> {
    let dd = p.donjon.as_ref()?;
    let d = &p.monde.donjons[dd.donjon];
    let mut file = VecDeque::from([(dd.salle, None)]);
    let mut vues = vec![dd.salle];
    while let Some((s, premier)) = file.pop_front() {
        let but = if sortir { s == 0 } else { !d.salles[s].visitee || (d.salles[s].contenu == Contenu::Gardien && !d.salles[s].reglee) || d.voisins(s).any(|(_, _, x)| x.etat == EtatPassage::Verrouille && d.cle_trouvee) };
        if but && s != dd.salle {
            return premier;
        }
        for (i, v, x) in d.voisins(s) {
            if (x.etat == EtatPassage::Ouvert || (d.cle_trouvee && x.etat == EtatPassage::Verrouille && s == dd.salle)) && !vues.contains(&v) {
                vues.push(v);
                file.push_back((v, premier.or(Some(i))));
            }
        }
    }
    None
}

/// Un coup d'un joueur qui fait toutes les quêtes, et passe d'une contrée à l'autre.
fn jouer(p: &mut Partie) {
    let ici = p.monde.lieux[p.lieu].contree;
    let q = (0..p.monde.quetes.len())
        .filter(|k| !p.monde.habitants[p.monde.quetes[*k].donneur].mort && p.monde.lieux[p.monde.lieu_du_donjon(p.monde.quetes[*k].donjon)].contree == ici)
        .filter_map(|k| Some((match p.monde.quetes[k].etat { Accomplie => 0, Acceptee => 1, Proposee => 2, Cachee => 3, _ => return None }, k)))
        .min();
    let but = q.map(|(_, k)| {
        let q = &p.monde.quetes[k];
        if q.etat == Acceptee { p.monde.lieu_du_donjon(q.donjon) } else { p.monde.habitants[q.donneur].lieu }
    });
    let route = but.and_then(|b| route_vers(p, b));
    let blesse = p.groupe.iter().filter(|h| h.vivant()).any(|h| h.pv * 2 < h.pv_max());
    let sortir = blesse || q.is_none_or(|x| x.0 != 1);
    let passage = passage_utile(p, sortir);
    let note = |c: &Choix| match &c.action {
        Action::CombatAutomatique | Action::AccepterQuete { .. } | Action::RendreQuete { .. } | Action::QuetePersonnelle { .. } => 100,
        Action::Surprendre => 90,
        Action::Calmer { .. } | Action::Aider { .. } => 89,
        Action::Auberge if blesse => 88,
        Action::Camper { .. } if blesse => 85,
        Action::SortirDonjon if sortir => 80,
        Action::Discuter { competence: Competence::Persuasion, .. } => 75,
        Action::Attendre { .. } if q.is_some_and(|x| x.0 == 3) && route.is_none() => 74,
        Action::Fouiller { .. } => 70,
        Action::EntrerDonjon if q.is_some_and(|x| x.0 == 1) && route.is_none() => 65,
        Action::Avancer { passage: x } if Some(*x) == passage => 55,
        Action::GagnerContree { lieu } if p.finies.contains(&ici) && !p.finies.contains(&p.monde.lieux[*lieu].contree) => 60,
        Action::Voyager { route: r } if Some(*r) == route => 50,
        Action::Ouvrir { .. } => 45,
        Action::Avancer { .. } => 40,
        _ => 0,
    };
    let a = p.choix().iter().max_by_key(|c| note(c)).unwrap().action.clone();
    p.agir(a).unwrap();
}

#[test]
fn une_longue_aventure() {
    let bilans: Vec<_> = std::thread::scope(|s| {
        let f: Vec<_> = (0..6u64).map(|g| s.spawn(move || {
            let mut p = partie(Difficulte::Tranquille, false, g);
            let mut recit = String::new();
            let mut coups = 0;
            while p.destin.vaincus.is_empty() && coups < 6000 {
                jouer(&mut p);
                coups += 1;
                for e in p.nouvelles.drain(..) {
                    if e.genre != GenreEntree::Combat {
                        recit += &format!("[j{} {}] {}\n", e.minutes / 1440 + 1, e.chapitre + 1, e.texte);
                    }
                }
            }
            if let Ok(d) = std::env::var("RECITS") {
                std::fs::write(format!("{d}/recit-{g}.txt"), &recit).unwrap();
            }
            (coups, p, recit)
        })).collect();
        f.into_iter().map(|f| f.join().unwrap()).collect()
    });
    assert!(bilans.iter().flat_map(|b| &b.1.groupe).any(|h| h.quete.as_ref().unwrap().faite));
    for (coups, p, recit) in &bilans {
        let perdues = p.monde.quetes.iter().filter(|q| q.etat == Perdue).count();
        let faites = p.groupe.iter().filter(|h| h.quete.as_ref().unwrap().faite).count();
        println!("{coups} coups, {} jours, {} contrées, {} chapitres, {perdues} quêtes perdues, {faites} quêtes personnelles, renom {:?}, liens {:?}", p.jour(), p.monde.contrees.len(), p.chapitres.len(), p.destin.renom, p.destin.liens.iter().map(|l| l.force).collect::<Vec<_>>());
        assert_eq!(p.destin.vaincus.len(), 1);
        assert!(p.monde.contrees.len() >= 4);
        assert!(!recit.contains('{') && !recit.contains('}'), "un mot n'a pas été remplacé");
        assert!(p.monde.quetes.iter().any(|q| q.etat == Accomplie && q.titre.starts_with("Abattre")));
    }
}

#[test]
fn changer_la_difficulte_en_cours_de_route() {
    let tmp = tempfile::tempdir().unwrap();
    let mut s = Session::creer(tmp.path(), partie(Difficulte::Normal, true, 3)).unwrap();
    std::fs::write(s.dossier.join("partie/aventure.json"), r#"{"difficulte":"difficile","mort_definitive":false}"#).unwrap();
    s.relire_fiches().unwrap();
    assert_eq!((s.partie.difficulte, s.partie.mort_definitive), (Difficulte::Difficile, false));
    assert_eq!(Session::ouvrir(&s.dossier).unwrap().partie, s.partie);
    std::fs::write(s.dossier.join("partie/aventure.json"), r#"{"mort_definitive":true}"#).unwrap();
    s.partie.tonalite = Tonalite::Cosy;
    s.relire_fiches().unwrap();
    assert!(!s.partie.mort_definitive && s.partie.difficulte == Difficulte::Difficile);
}

#[test]
fn les_blessures_genent_puis_guerissent() {
    let mut p = partie(Difficulte::Normal, false, 3);
    let avant = p.groupe[0].chance(Competence::Athletisme, 0);
    p.groupe[0].blessures.push(questarium_noyau::personnage::Blessure { nom: "Bras cassé".into(), carac: Carac::Force, malus: 12, fin: 4 });
    assert_eq!(p.groupe[0].chance(Competence::Athletisme, 0), avant - 12);
    assert_eq!(vue(&p)["groupe"][0]["blessures"][0]["jours"], 3);
    assert!(ia::demande_action(&p, &[], "Bonjour", 9000)[1].contenu.contains("Souffre de : bras cassé"));
    // Une nuit à l'auberge compte double.
    p.agir(Action::Auberge).unwrap();
    assert_eq!(p.groupe[0].blessures.len(), 1);
    p.agir(Action::Auberge).unwrap();
    assert!(p.groupe[0].blessures.is_empty());
}

/// Ni le nom du grand adversaire, ni le but ou le secret des habitants ne se voient trop tôt.
#[test]
fn rien_n_est_devoile() {
    for g in 0..8 {
        let mut p = partie(Difficulte::Normal, false, g);
        let v = vue(&p).to_string();
        for h in &p.monde.habitants {
            assert!(!h.but.is_empty() && !h.secret.is_empty() && !v.contains(&h.secret));
        }
        assert!(vue(&p)["destin"]["adversaire"].is_null());
        for nom in ["Morvane", "Vesper", "Karn", "Thorgar"] {
            assert!(!v.contains(nom) && !ia::demande_action(&p, &[], "Bonjour", 20000)[1].contenu.contains(nom));
        }
        // La nuit, tout le monde dort, sauf celui qui attend le groupe.
        p.minutes = 23 * 60;
        let d = p.monde.quetes[0].donneur;
        assert!(p.presents().all(|(i, h)| i == d || h.metier == "aubergiste" || h.metier == "garde"));
        if let Some(a) = p.choix().into_iter().find(|c| matches!(c.action, Action::Attendre { .. })) {
            p.agir(a.action).unwrap();
            assert!(p.minutes > 24 * 60 - 1);
        }
    }
}

#[test]
fn une_quete_ignoree_tourne_mal() {
    let mut p = partie(Difficulte::Normal, false, 3);
    let (or, salles) = (p.monde.quetes[0].recompense, |p: &Partie| p.monde.donjons[p.monde.quetes[0].donjon].salles.iter().filter(|s| s.contenu == Contenu::Rencontre).count());
    let avant = salles(&p);
    let mut vus = vec![];
    for _ in 0..40 {
        p.minutes = (p.minutes / 1440) * 1440 + 8 * 60;
        p.or = 100;
        p.agir(Action::Auberge).unwrap();
        vus.push(p.monde.quetes[0].aggravee);
    }
    assert!(vus[3] == 0 && vus.contains(&1) && vus.contains(&2) && p.monde.quetes[0].etat == Perdue);
    assert!(p.monde.quetes[0].recompense == or + 20 && salles(&p) >= avant && p.renom(0) < 0);
    let recit: String = p.nouvelles.iter().map(|e| e.texte.as_str()).collect::<Vec<_>>().join("\n");
    assert!(recit.contains("On ne parle que de cela ici") && recit.contains("Il est trop tard"));
    assert!(!p.precedemment().is_empty());
}

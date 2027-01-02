//! Des parties entières jouées par un joueur automatique.
use questarium_noyau::{combat::Geste, hasard::Alea, ia, libre::*, partie::*, personnage::Fiche, regles::*, sauvegarde::*, vue::vue};

fn options(d: Difficulte, n: usize, mort: bool, graine: u64) -> Options {
    let f = ["guerrier", "mage", "voleur", "soigneur"];
    Options {
        titre: "Essai".into(),
        theme: "medieval-fantastique".into(),
        tonalite: Tonalite::Serieuse,
        difficulte: d,
        mort_definitive: mort,
        debut: String::new(),
        groupe: f[..n].iter().map(|a| Fiche { nom: format!("Héros {a}"), archetype: a.to_string(), ..Fiche::default() }).collect(),
        type_monde: if graine % 2 == 0 { questarium_noyau::monde::TypeMonde::Iles } else { Default::default() },
        graine: Some(graine),
        regles: Default::default(),
    }
}

fn plan(personnage: usize, competence: Competence, epreuve: Option<Epreuve>, reussite: &[(GenreEffet, &str)]) -> Plan {
    let effets = |l: &[(GenreEffet, &str)]| l.iter().map(|(g, c)| Effet { genre: *g, cible: c.to_string(), force: Force::Moyenne }).collect();
    Plan { personnage, competence, epreuve, duree: 5, reussite: effets(reussite), echec: vec![], souvenir_reussite: "Fait.".into(), souvenir_echec: String::new() }
}

fn invariants(p: &Partie) {
    assert!(p.or >= 0 && p.remedes >= 0);
    for h in &p.groupe {
        assert!(h.pv >= 0 && h.pv <= h.pv_max() && h.energie >= 0);
        assert!((h.pv > 0) == h.debout() || h.etat == questarium_noyau::personnage::Etat::Parti);
    }
    assert!(p.perdue || p.groupe.iter().any(|h| h.debout()));
    assert!(p.objets.len() <= 40 && p.souvenirs.len() <= 300);
    assert_eq!(vue(p)["choix"].as_array().unwrap().is_empty(), p.perdue);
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
        invariants(p);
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
        assert!(!p.perdue && p.groupe.iter().all(|h| h.etat != questarium_noyau::personnage::Etat::Mort));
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
        Action::Libre { plan: plan(7, Competence::Savoir, None, &[]), intention: "x".into() },
        Action::Libre { plan: plan(0, Competence::Savoir, None, &[]), intention: "  ".into() },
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
    std::fs::write(s2.dossier.join("partie/etat.json"), "{").unwrap();
    let l = lister(tmp.path()).unwrap();
    assert_eq!(l.len(), 2);
    assert_eq!(l.iter().filter(|x| x.erreur.is_some()).count(), 1);
}

/// N'importe quel plan, n'importe quand, sur n'importe quelle cible : la partie tient debout.
#[test]
fn actions_libres_au_hasard() {
    use GenreEffet::*;
    let tous = [
        Blesser, Etourdir, Affaiblir, Chasser, Proteger, Avantage, Soigner, Fuir, Apaiser, Facher, Information, GagnerOr, PerdreOr, GagnerObjet, PerdreObjet, GagnerRemede, OuvrirPassage, DecouvrirLieu, Aller, Sortir, Dormir, Combattre, Tuer, EviterDanger,
    ];
    std::thread::scope(|s| {
        for g in 0..12u64 {
            let tous = &tous;
            s.spawn(move || {
                let mut p = Partie::nouvelle(options(Difficulte::TOUTES[(g % 5) as usize], 1 + (g % 4) as usize, g % 2 == 0, g), 0).unwrap();
                let mut a = Alea::new(g);
                for _ in 0..500 {
                    if p.perdue {
                        break;
                    }
                    if a.pourcent(35) {
                        let c = p.choix();
                        p.agir(a.choisir(&c).action.clone()).unwrap();
                    } else {
                        let mut cibles: Vec<String> = vec![String::new(), "la lune".into(), "une corde".into(), "é".into()];
                        cibles.extend(p.groupe.iter().map(|h| h.nom.clone()));
                        cibles.extend(p.monde.habitants_de(p.lieu).map(|(_, h)| h.nom.clone()));
                        cibles.extend(p.monde.lieux.iter().map(|l| l.nom.clone()));
                        if let Some(c) = &p.combat {
                            cibles.extend(c.combattants.iter().map(|x| x.nom.clone()));
                        }
                        let mut effets = || (0..a.entre(0, 4)).map(|_| Effet { genre: *a.choisir(tous), cible: a.choisir(&cibles).clone(), force: *a.choisir(&[Force::Petite, Force::Moyenne, Force::Grande]) }).collect::<Vec<_>>();
                        let (reussite, echec) = (effets(), effets());
                        let debout: Vec<usize> = (0..p.groupe.len()).filter(|i| p.groupe[*i].debout()).collect();
                        let plan = Plan {
                            personnage: *a.choisir(&debout),
                            competence: *a.choisir(&Competence::TOUTES),
                            epreuve: *a.choisir(&[None, Some(Epreuve::TresFacile), Some(Epreuve::Normale), Some(Epreuve::Extreme)]),
                            duree: i64::from(a.entre(-5, 100_000)),
                            reussite,
                            echec,
                            souvenir_reussite: "Un geste dont on parlera.".into(),
                            souvenir_echec: "Un échec cuisant.".into(),
                        };
                        p.agir(Action::Libre { plan, intention: "Tout peut arriver".into() }).unwrap();
                    }
                    invariants(&p);
                    p.nouvelles.clear();
                }
            });
        }
    });
}

#[test]
fn liberte_envers_les_habitants() {
    let nouvelle = || Partie::nouvelle(options(Difficulte::Tranquille, 4, false, 3), 0).unwrap();
    let nom = |p: &Partie| p.monde.habitants[p.monde.quetes[0].donneur].nom.clone();

    // Donner, parler : pas de dé, pas de refus, et le monde s'en souvient.
    let mut p = nouvelle();
    let n = nom(&p);
    let attitude = p.monde.habitants[p.monde.quetes[0].donneur].attitude;
    p.agir(Action::Libre { plan: plan(1, Competence::Persuasion, None, &[(GenreEffet::PerdreOr, ""), (GenreEffet::Facher, &n)]), intention: "Je jette une pièce par terre".into() }).unwrap();
    assert!(p.or < 120 && p.monde.habitants[p.monde.quetes[0].donneur].attitude < attitude && p.souvenirs.len() == 1);

    // S'en prendre au donneur de quête : un combat, puis il est à terre, puis il peut mourir et sa quête est perdue.
    let mut fini = false;
    for g in 0..20 {
        let mut p = Partie::nouvelle(options(Difficulte::Tranquille, 4, false, g), 0).unwrap();
        let n = nom(&p);
        p.agir(Action::Libre { plan: plan(0, Competence::CombatRapproche, None, &[(GenreEffet::Combattre, &n)]), intention: format!("Je frappe {n}") }).unwrap();
        assert!(p.combat.is_some());
        p.agir(Action::CombatAutomatique).unwrap();
        let h = p.monde.quetes[0].donneur;
        if p.monde.habitants[h].a_terre.is_none() {
            continue;
        }
        while !p.monde.habitants[h].mort && p.combat.is_none() {
            p.agir(Action::Libre { plan: plan(0, Competence::CombatRapproche, None, &[(GenreEffet::Tuer, &n)]), intention: "Je l'achève".into() }).unwrap();
        }
        if p.monde.habitants[h].mort {
            assert_eq!(p.monde.quetes[0].etat, questarium_noyau::monde::EtatQuete::Perdue);
            assert!(p.monde.habitants_de(p.lieu).all(|(_, x)| x.nom != n));
            fini = true;
            break;
        }
    }
    assert!(fini);
}

#[test]
fn lire_les_reponses_de_l_ia() {
    let p = Partie::nouvelle(options(Difficulte::Normal, 3, true, 5), 0).unwrap();
    let texte = "Je grimpe sur le toit";
    let r = "Voici :\n```json\n{\"choix\":0,\"personnage\":\"heros VOLEUR\",\"competence\":\"Athlétisme\",\"epreuve\":\"très facile\",\"duree\":5,\"reussite\":[{\"type\":\"avantage\"},{\"type\":\"voler_dans_les_airs\"}],\"echec\":[{\"type\":\"blesser\",\"cible\":\"\",\"force\":\"petite\"}]}\n```";
    let Some(Action::Libre { plan, intention }) = ia::lire_action(&p, r, texte) else { panic!() };
    assert_eq!((plan.personnage, plan.competence, plan.epreuve, intention.as_str()), (2, Competence::Athletisme, Some(Epreuve::TresFacile), texte));
    assert_eq!((plan.reussite.len(), plan.echec.len()), (1, 1));

    // Un numéro de la liste donne l'action ordinaire, par le personnage nommé.
    let c = p.choix();
    let i = c.iter().position(|c| c.acteurs.len() == 3).unwrap();
    let a = c[i].acteurs[2].clone();
    let lu = ia::lire_action(&p, &format!("{{\"choix\":{},\"personnage\":\"{}\"}}", i + 1, a.nom), texte).unwrap();
    assert!(p.clone().agir(lu.clone()).is_ok() && lu != Action::Libre { plan: plan.clone(), intention: texte.into() });

    for illisible in ["", "Je ne peux pas.", "{", "{}", "[1]", "{\"choix\":999}"] {
        assert!(ia::lire_action(&p, illisible, texte).is_none(), "{illisible}");
    }
    p.clone().agir(ia::action_de_repli(&p, "Héros mage danse sous la pluie")).unwrap();
    assert_eq!(ia::lire_debuts(&format!("{0}\n---\n**{0}**\n\n---\n# Titre\n{0}", "Vous marchez depuis trois jours sous la pluie.")).len(), 3);
}

/// Le conteur ne reçoit que ce qui n'a pas été raconté, et rien que le groupe ignore.
#[test]
fn recits_demandes() {
    let tmp = tempfile::tempdir().unwrap();
    let mut s = Session::creer(tmp.path(), Partie::nouvelle(options(Difficulte::Normal, 3, true, 5), 0).unwrap()).unwrap();
    let d = ia::demande_recit(&s.partie, &s.journal, None, 9000, false).unwrap();
    assert_eq!(d.depuis, 1);
    s.raconter("Il était une fois le premier récit.", d.depuis, true).unwrap();
    assert!(ia::demande_recit(&s.partie, &s.journal, None, 9000, false).is_none());
    s.agir(ia::action_de_repli(&s.partie, "Je chante à tue-tête")).unwrap();
    let d = ia::demande_recit(&s.partie, &s.journal, None, 9000, false).unwrap();
    let texte = &d.messages[1].contenu;
    let (avant, faits) = texte.split_once("Faits à raconter").unwrap();
    assert!(faits.contains("tue-tête") && !faits.contains("premier récit") && avant.contains("premier récit") && !avant.contains("> Je chante"));
    for l in s.partie.monde.lieux.iter().filter(|l| !l.connu) {
        assert!(!texte.contains(&l.nom), "lieu secret : {}", l.nom);
    }
    s.raconter("Une chanson horrible.", d.depuis, false).unwrap();
    // Raconter autrement : mêmes faits, version précédente fournie.
    let r = ia::demande_recit(&s.partie, &s.journal, Some(d.depuis), 9000, false).unwrap();
    assert_eq!(r.depuis, d.depuis);
    assert!(r.messages[1].contenu.contains("tue-tête") && r.messages[1].contenu.contains("Une chanson horrible."));
    assert_eq!(Session::ouvrir(&s.dossier).unwrap().partie, s.partie);

    // Même après une longue partie, la demande tient dans la mémoire d'un petit modèle.
    let mut a = Alea::new(8);
    for _ in 0..150 {
        let c = s.partie.choix();
        if c.is_empty() {
            break;
        }
        s.agir(a.choisir(&c).action.clone()).unwrap();
        for m in [ia::demande_action(&s.partie, &s.journal, "Je regarde autour de moi", 9000), ia::demande_recit(&s.partie, &s.journal, Some(1), 9000, false).unwrap().messages] {
            let n: usize = m.iter().map(|m| m.contenu.chars().count()).sum();
            assert!(n < 12_500, "{n}");
        }
    }
}

fn raconter(s: &mut Session, texte: &str) {
    let d = s.partie.racontee + 1;
    s.raconter(texte, d, true).unwrap();
}

/// Personne ne suit ni ne précède le groupe sans raison, et le conteur sait qui est absent.
#[test]
fn les_habitants_restent_chez_eux() {
    let tmp = tempfile::tempdir().unwrap();
    let mut s = Session::creer(tmp.path(), Partie::nouvelle(options(Difficulte::Tranquille, 3, false, 3), 0).unwrap()).unwrap();
    let depart = s.partie.lieu;
    let ici: Vec<usize> = s.partie.monde.habitants_de(depart).map(|x| x.0).collect();
    ici.iter().for_each(|i| s.partie.monde.habitants[*i].attitude = 1);
    let nom = |s: &Session, i: usize| s.partie.monde.habitants[i].nom.clone();
    let (a, b) = (nom(&s, ici[0]), nom(&s, ici[1]));

    // Sans invitation, « accompagner » ne fait rien ; partir sans dire où, c'est revenir demain.
    raconter(&mut s, &format!("Ils parlent.\n===PNJ===\n[{{\"nom\":\"{a}\",\"decision\":\"accompagner\"}},{{\"nom\":\"{b}\",\"decision\":\"partir\",\"cible\":\"ailleurs\"}}]"));
    assert!(s.partie.monde.habitants.iter().all(|h| !h.suit));
    assert_eq!(s.partie.monde.habitants[ici[1]].lieu, depart);
    assert!(s.partie.presents().all(|(i, _)| i != ici[1]), "absent pour la journée");

    let route = s.partie.monde.routes_de(depart).next().unwrap().0;
    s.agir(Action::Voyager { route }).unwrap();
    assert!(ici.iter().all(|i| s.partie.monde.habitants[*i].lieu == depart));
    if s.partie.combat.is_none() {
        let d = ia::demande_recit(&s.partie, &s.journal, None, 12000, false).unwrap();
        let t = &d.messages[1].contenu;
        assert!(t.contains("ABSENTS") && t.split("ABSENTS").nth(1).unwrap().contains(&a) && t.contains("y sont restés"), "{t}");
    }

    // Invité, il vient, et repart chez lui quand on se sépare.
    let mut p = Partie::nouvelle(options(Difficulte::Tranquille, 3, false, 3), 0).unwrap();
    p.monde.habitants[ici[0]].attitude = 1;
    p.agir(Action::Libre { plan: plan(0, Competence::Persuasion, None, &[]), intention: format!("Je propose à {a} de nous accompagner") }).unwrap();
    p.jouer_pnj(&questarium_noyau::pnj::lire_decisions(&format!("{{\"nom\":\"{a}\",\"decision\":\"accompagner\"}}")));
    assert!(p.monde.habitants[ici[0]].suit);
    p.agir(Action::Voyager { route }).unwrap();
    while p.combat.is_some() {
        p.agir(Action::CombatAutomatique).unwrap();
    }
    p.menace = None;
    if p.lieu != depart {
        assert_eq!(p.monde.habitants[ici[0]].lieu, p.lieu);
    }
    p.agir(Action::Congedier { habitant: ici[0] }).unwrap();
    assert_eq!((p.monde.habitants[ici[0]].lieu, p.monde.habitants[ici[0]].suit), (depart, false));
}

/// Une conversation acceptée apprend toujours quelque chose, et le groupe s'en souvient.
#[test]
fn parler_apprend_quelque_chose() {
    for g in 0..15 {
        let mut p = Partie::nouvelle(options(Difficulte::Normal, 2, false, g), 0).unwrap();
        for _ in 0..12 {
            let Some((_, n)) = p.presents().map(|(i, h)| (i, h.nom.clone())).next() else { break };
            let avant = p.informations.len();
            p.agir(Action::Libre { plan: plan(0, Competence::Persuasion, None, &[]), intention: format!("Je discute avec {n} de la région") }).unwrap();
            assert_eq!(p.informations.len(), avant + 1, "graine {g}");
            p.minutes += 24 * 60;
        }
    }
    // Ce que l'IA fait dire à un habitant est noté une fois, et arrive dans sa fiche.
    let tmp = tempfile::tempdir().unwrap();
    let mut s = Session::creer(tmp.path(), Partie::nouvelle(options(Difficulte::Normal, 2, false, 1), 0).unwrap()).unwrap();
    let h = s.partie.monde.quetes[0].donneur;
    let n = s.partie.monde.habitants[h].nom.clone();
    let texte = format!("Il parle.\n===PNJ===\n[{{\"nom\":\"{n}\",\"decision\":\"rien\",\"information\":\"Le pont de pierre s'est écroulé la semaine dernière.\"}}]");
    raconter(&mut s, &texte);
    raconter(&mut s, &texte);
    assert_eq!((s.partie.informations.len(), s.partie.informations[0].source.as_str()), (1, n.as_str()));
    let fiche = atelier_noyau::lire_document(&s.dossier, s.roman.fiche(&format!("habitant:{h}")).unwrap()).unwrap();
    assert!(fiche.meta["renseignements"].as_str().unwrap().contains("pont de pierre"));
}

/// Un assaut raconté lance un vrai combat, où l'on peut toujours attaquer et fuir.
#[test]
fn un_assaut_raconte_est_un_combat() {
    let tmp = tempfile::tempdir().unwrap();
    let mut s = Session::creer(tmp.path(), Partie::nouvelle(options(Difficulte::Tranquille, 3, false, 3), 0).unwrap()).unwrap();
    let h = s.partie.monde.quetes[0].donneur;
    s.partie.monde.habitants[h].attitude = 0;
    let n = s.partie.monde.habitants[h].nom.clone();
    raconter(&mut s, &format!("{n} sort une lame.\n===PNJ===\n[{{\"nom\":\"{n}\",\"decision\":\"attaquer\"}}]"));
    let mut a = Alea::new(4);
    let mut tours = 0;
    while s.partie.combat.is_some() && tours < 200 {
        let c = s.partie.choix();
        let a_t_on = |debut: &str| c.iter().any(|c| c.libelle.starts_with(debut));
        assert!(a_t_on("Attaquer") && a_t_on("Fuir") && a_t_on("Se protéger"));
        let c = if a.pourcent(40) { ia::action_de_repli(&s.partie, "Je tente quelque chose") } else { a.choisir(&c).action.clone() };
        s.agir(c).unwrap();
        tours += 1;
    }
    assert!(tours > 0);
}

/// Recruter, se séparer, remplacer un mort, reprendre après la mort de tous.
#[test]
fn le_groupe_change() {
    use questarium_noyau::personnage::Etat;
    let tmp = tempfile::tempdir().unwrap();
    let mut s = Session::creer(tmp.path(), Partie::nouvelle(options(Difficulte::Tranquille, 2, true, 3), 0).unwrap()).unwrap();
    let h = s.partie.monde.quetes[0].donneur;
    let nom = s.partie.monde.habitants[h].nom.clone();
    let fiches = |s: &Session| atelier_noyau::ouvrir_projet(&s.dossier).unwrap().types_fiches.iter().find(|t| t.id == "personnages").unwrap().fiches.iter().filter(|f| f.nom == nom).count();
    let sauvegarde = s.partie.clone();
    for g in 0.. {
        s.partie = Partie { alea: Alea::new(g), ..sauvegarde.clone() };
        s.partie.monde.habitants[h].attitude = 2;
        s.agir(Action::Recruter { habitant: h, personnage: 0 }).unwrap();
        if s.partie.groupe.len() == 3 {
            break;
        }
    }
    assert!(s.partie.groupe[2].debout() && s.partie.soignes.len() == 3 && s.partie.presents().all(|(i, _)| i != h));
    assert_eq!((fiches(&s), s.roman.fiche(&format!("habitant:{h}"))), (1, None));
    assert_eq!(s.partie.monde.quetes[0].etat, questarium_noyau::monde::EtatQuete::Proposee);
    // Ouvrir la partie et relire les fiches ne change rien.
    let relue = Session::ouvrir(&s.dossier).unwrap();
    assert_eq!(relue.partie, s.partie);
    s.agir(Action::Separer { heros: 2 }).unwrap();
    assert!(!s.partie.groupe[2].vivant() && s.partie.presents().any(|(i, _)| i == h));
    assert_eq!((fiches(&s), s.roman.fiche("heros:2")), (1, None));

    // Personne n'est mort : pas de remplaçant. Puis si.
    let fiche = Fiche { nom: "Nouvelle".into(), archetype: "rodeur".into(), race: "nain".into(), ..Fiche::default() };
    let rejoindre = Action::Rejoindre { fiche: fiche.clone() };
    assert!(s.agir(rejoindre.clone()).is_err());
    s.partie.groupe[0].etat = Etat::Mort;
    s.partie.groupe[0].pv = 0;
    s.agir(rejoindre.clone()).unwrap();
    let n = s.partie.groupe.last().unwrap();
    assert!(n.race == "nain" && n.dons.vie == 3 && s.partie.a_remplacer().is_none());
    assert!(s.agir(rejoindre).is_err());

    // Tout le monde est tombé : quelqu'un reprend l'histoire.
    s.partie.groupe.iter_mut().filter(|h| h.vivant()).for_each(|h| (h.etat, h.pv) = (Etat::Mort, 0));
    s.partie.perdue = true;
    s.agir(Action::Rejoindre { fiche: Fiche { nom: "Dernière".into(), race: "Sylvide".into(), race_description: "Un peuple de feuilles.".into(), ..fiche } }).unwrap();
    invariants(&s.partie);
    assert!(!s.partie.perdue && s.partie.vivants() == 1 && s.partie.races.iter().any(|r| r.nom == "Sylvide" && !r.description.is_empty()));
    assert_eq!(Session::ouvrir(&s.dossier).unwrap().partie, s.partie);
}

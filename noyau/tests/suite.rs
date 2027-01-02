//! Version 0.6 : le groupe se défait librement, l'aventure a une suite, les récits ne se répètent pas.
use questarium_noyau::{consignes, ia, monde::{EtatQuete, TypeMonde}, partie::*, personnage::{Etat, Fiche}, regles::*, sauvegarde::*, theme::GenreLieu};

fn session(n: usize, graine: u64) -> (tempfile::TempDir, Session) {
    let o = Options {
        titre: "Essai".into(),
        theme: "medieval-fantastique".into(),
        tonalite: Tonalite::Serieuse,
        difficulte: Difficulte::Tranquille,
        mort_definitive: true,
        debut: String::new(),
        groupe: ["guerrier", "mage", "voleur"][..n].iter().map(|a| Fiche { nom: format!("Héros {a}"), archetype: a.to_string(), description: format!("Un {a} balafré."), ..Fiche::default() }).collect(),
        type_monde: if graine % 2 == 1 { TypeMonde::Iles } else { TypeMonde::Continents },
        graine: Some(graine),
        regles: Default::default(),
    };
    let tmp = tempfile::tempdir().unwrap();
    let s = Session::creer(tmp.path(), Partie::nouvelle(o, 0).unwrap()).unwrap();
    (tmp, s)
}

/// Rôles notés dans les fiches qui portent ce nom.
fn roles(s: &Session, nom: &str) -> Vec<String> {
    let p = atelier_noyau::ouvrir_projet(&s.dossier).unwrap();
    let f = p.types_fiches.iter().find(|t| t.id == "personnages").unwrap().fiches.iter().filter(|f| f.nom == nom);
    f.map(|f| atelier_noyau::lire_document(&s.dossier, &f.chemin).unwrap().meta["role"].as_str().unwrap().to_string()).collect()
}

#[test]
fn se_separer_de_n_importe_qui() {
    let (_t, mut s) = session(2, 3);
    s.partie.groupe[0].arme = "epee-longue".into();
    s.partie.groupe[0].competences.insert(Competence::Survie, 4);
    let avant = s.partie.clone();
    assert_eq!(roles(&s, "Héros guerrier"), ["Protagoniste"]);

    s.agir(Action::Separer { heros: 0 }).unwrap();
    let h = s.partie.groupe[0].habitant.unwrap();
    assert!(s.partie.groupe[0].etat == Etat::Parti && s.partie.presents().any(|(i, _)| i == h));
    assert_eq!(roles(&s, "Héros guerrier"), ["Secondaire"]);
    // Un habitant comme un autre : on lui parle, l'IA le sait là. Le dernier du groupe, lui, reste.
    assert!(s.partie.choix().iter().any(|c| matches!(c.action, Action::Discuter { habitant, .. } if habitant == h)));
    assert!(ia::demande_action(&s.partie, &s.journal, "Bonjour", 9000)[1].contenu.contains("Habitant présent : Héros guerrier"));
    assert!(s.agir(Action::Separer { heros: 1 }).is_err());
    assert_eq!(Session::ouvrir(&s.dossier).unwrap().partie, s.partie);

    // Il revient, avec ses affaires et la même fiche.
    let apart = s.partie.clone();
    for g in 0.. {
        s.partie = Partie { alea: questarium_noyau::hasard::Alea::new(g), ..apart.clone() };
        s.agir(Action::Recruter { habitant: h, personnage: 1 }).unwrap();
        if s.partie.groupe[0].debout() {
            break;
        }
    }
    let p = &s.partie.groupe[0];
    assert_eq!((s.partie.groupe.len(), p.arme.as_str(), p.niveau(Competence::Survie), p.archetype.as_str()), (2, "epee-longue", 4, avant.groupe[0].archetype.as_str()));
    assert_eq!(roles(&s, "Héros guerrier"), ["Protagoniste"]);

    // Un retour en arrière, avant la séparation, ne perd ni ne double la fiche.
    s.partie = avant;
    s.roman.oublier_habitants_perdus(&s.partie);
    s.roman.mettre_a_jour(&s.dossier, &s.partie, &s.journal).unwrap();
    assert_eq!(roles(&s, "Héros guerrier"), ["Protagoniste"]);
    s.agir(Action::Separer { heros: 0 }).unwrap();
    s.partie.groupe[0] = Session::ouvrir(&s.dossier).unwrap().partie.groupe[0].clone();
    assert_eq!(roles(&s, "Héros guerrier"), ["Secondaire"]);

    // Loin d'un village, il y retourne. Jamais dans un donjon.
    let (_t, mut s) = session(2, 3);
    let d = (0..s.partie.monde.lieux.len()).find(|i| s.partie.monde.lieux[*i].genre == GenreLieu::Donjon).unwrap();
    s.partie.lieu = d;
    s.agir(Action::EntrerDonjon).unwrap();
    s.partie.menace = None;
    assert!(s.agir(Action::Separer { heros: 0 }).is_err() && s.partie.choix().iter().all(|c| c.categorie != Categorie::Groupe));
    s.partie.donjon = None;
    s.agir(Action::Separer { heros: 0 }).unwrap();
    let h = &s.partie.monde.habitants[s.partie.groupe[0].habitant.unwrap()];
    assert_eq!(s.partie.monde.lieux[h.lieu].genre, GenreLieu::Village);
}

#[test]
fn retirer_un_mort() {
    let (_t, mut s) = session(2, 3);
    assert!(s.agir(Action::Retirer { heros: 0 }).is_err());
    (s.partie.groupe[0].etat, s.partie.groupe[0].pv) = (Etat::Mort, 0);
    s.agir(Action::Retirer { heros: 0 }).unwrap();
    assert!(s.agir(Action::Retirer { heros: 0 }).is_err());
    let v = questarium_noyau::vue::vue(&s.partie);
    assert!(v["groupe"][0]["retire"] == true && s.partie.a_remplacer() == Some(0));
    assert!(!ia::demande_action(&s.partie, &s.journal, "Bonjour", 9000)[1].contenu.contains("- Héros guerrier,"));
    assert_eq!(roles(&s, "Héros guerrier"), ["Protagoniste"]);
    assert_eq!(Session::ouvrir(&s.dossier).unwrap().partie, s.partie);
}

#[test]
fn et_ensuite() {
    for graine in 0..12 {
        let (_t, mut s) = session(2, graine);
        // Tout est fini, sauf une quête dont personne n'a parlé.
        s.partie.monde.quetes.iter_mut().for_each(|q| q.etat = EtatQuete::Rendue);
        s.partie.monde.lieux.iter_mut().for_each(|l| (l.connu, l.visite) = (true, true));
        s.partie.monde.quetes[1].etat = EtatQuete::Cachee;
        s.partie.racontee = s.partie.derniere;
        s.agir(Action::AcheterRemede).ok();
        let donneur = s.partie.monde.quetes[1].donneur;
        let nom = s.partie.monde.habitants[donneur].nom.clone();
        assert!(s.partie.informations.iter().any(|i| i.texte.contains(&nom)) && s.partie.finies.is_empty());

        s.partie.monde.quetes[1].etat = EtatQuete::Rendue;
        s.partie.racontee = s.partie.derniere;
        std::fs::write(s.dossier.join("partie/etat.json"), serde_json::to_vec(&s.partie).unwrap()).unwrap();
        let mut s = Session::ouvrir(&s.dossier).unwrap();
        assert_eq!((s.partie.finies.as_slice(), s.partie.monde.contrees.len(), s.partie.racontee), ([0].as_slice(), 2, s.partie.derniere));
        assert!(s.partie.monde.quetes.iter().any(|q| q.etat == EtatQuete::Proposee));
        // L'annonce n'est faite qu'une fois.
        let relue = Session::ouvrir(&s.dossier).unwrap();
        assert_eq!((relue.partie.derniere, relue.journal.len()), (s.partie.derniere, s.journal.len()));

        let c = s.partie.choix().into_iter().find(|c| matches!(c.action, Action::GagnerContree { .. })).unwrap();
        s.agir(c.action).unwrap();
        assert_eq!(s.partie.monde.lieux[s.partie.lieu].contree, 1);
        s.partie.menace = None;
        s.partie.combat = None;
        // On arrive par la frontière ou par le port ; le village où l'on a besoin du groupe est connu.
        let appel = s.partie.monde.quetes.iter().position(|q| q.etat == EtatQuete::Proposee).unwrap();
        let village = s.partie.monde.habitants[s.partie.monde.quetes[appel].donneur].lieu;
        assert!(s.partie.monde.lieux[village].connu && s.partie.monde.lieux[village].contree == 1);
        s.partie.lieu = village;
        assert!(s.partie.choix().iter().any(|c| matches!(c.action, Action::AccepterQuete { .. })));
        // Et ainsi de suite, sans revenir sur ses pas.
        s.partie.monde.quetes.iter_mut().for_each(|q| q.etat = EtatQuete::Rendue);
        s.partie.montrer_la_suite();
        assert_eq!((s.partie.finies.as_slice(), s.partie.monde.contrees.len()), ([0, 1].as_slice(), 3));
        let c = s.partie.choix().into_iter().find(|c| matches!(c.action, Action::GagnerContree { .. })).unwrap();
        let Action::GagnerContree { lieu } = c.action else { unreachable!() };
        assert_eq!(s.partie.monde.lieux[lieu].contree, 2);
        // La première contrée garde sa carte, et l'on peut y retourner.
        let cartes = questarium_noyau::vue::vue(&s.partie)["cartes"].clone();
        assert!(cartes.as_array().unwrap().len() == 2 && cartes[0]["finie"] == true && cartes[0]["ici"] == false && cartes[0]["lieux"].as_array().unwrap().len() > 7);
        let retour = s.partie.choix().into_iter().find(|c| matches!(c.action, Action::GagnerContree { lieu } if s.partie.monde.lieux[lieu].contree == 0)).unwrap();
        assert!(retour.libelle.starts_with("Retourner"), "{}", retour.libelle);
        s.agir(retour.action).unwrap();
        assert_eq!(s.partie.monde.lieux[s.partie.lieu].contree, 0);
    }
}

#[test]
fn les_recits_ne_se_repetent_pas() {
    let (_t, mut s) = session(1, 3);
    let recit = "Le vent siffle entre les maisons basses du village, et la nuit tombe peu à peu sur les toits de chaume encore humides de pluie. Une odeur de soupe flotte au-dessus de la place, et un chien jaune vous regarde passer sans aboyer. Plus loin, une porte claque deux fois.";
    s.raconter(recit, 1, true).unwrap();
    s.agir(ia::action_de_repli(&s.partie, "Je caresse le chien")).unwrap();
    let demande = |s: &Session, insister| ia::demande_recit(&s.partie, &s.journal, None, 4000, insister).unwrap();
    let d = demande(&s, false);
    // Le passé est annoncé comme lu, sans le début du récit.
    let m = &d.messages[1].contenu;
    assert!(m.contains("Déjà lu par le joueur") && m.contains("une porte claque deux fois") && !m.contains("Le vent siffle"), "{m}");
    let m = demande(&s, true).messages;
    assert!(!m[1].contenu.contains("une porte claque") && m[1].contenu.contains("répétait"));

    assert!(ia::recit_repete(&s.journal, recit));
    assert!(ia::recit_repete(&s.journal, &format!("{recit} Le chien remue la queue.\n===PNJ===\n[]")));
    assert!(!ia::recit_repete(&s.journal, "Le chien jaune hésite, puis pose sa tête contre votre paume."));
    // Copié une deuxième fois : la phrase du jeu reste, et l'IA ne la racontera pas plus tard.
    let n = s.journal.len();
    s.raconter(recit, d.depuis, true).unwrap();
    assert_eq!((s.journal.len(), s.partie.racontee), (n, s.partie.derniere));
    assert!(ia::demande_recit(&s.partie, &s.journal, None, 4000, false).is_none());

    // Un petit geste au même endroit : une à trois phrases. Un nouveau lieu : davantage.
    s.partie.monde.habitants.iter_mut().for_each(|h| h.absent = Some(s.partie.minutes / 1440 + 1));
    s.agir(ia::action_de_repli(&s.partie, "Je regarde le puits")).unwrap();
    if s.journal.last().unwrap().tirage.as_ref().is_none_or(|t| matches!(t.issue, Issue::Reussite | Issue::Echec)) {
        assert!(demande(&s, false).messages[1].contenu.contains("une à trois phrases"));
    }
    s.raconter("Rien au fond du puits.", s.partie.racontee + 1, true).unwrap();
    let route = s.partie.choix().into_iter().find(|c| matches!(c.action, Action::Voyager { .. })).unwrap();
    s.agir(route.action).unwrap();
    let geste = s.journal.iter().rev().find(|e| e.genre == GenreEntree::Geste).unwrap();
    assert!(geste.texte.starts_with("Vous partez pour") || geste.texte.starts_with("Vous suivez"), "{}", geste.texte);
    assert!(demande(&s, false).messages[1].contenu.contains("de 60 à 150 mots"));
}

/// Ce que le joueur réécrit est envoyé à l'IA ; le reste ne change pas.
#[test]
fn consignes_du_joueur() {
    let c = consignes::Consigne { systeme: String::new(), demande: "Dessine en français : {notes}".into() };
    consignes::poser([("image".to_string(), c)].into());
    let (_t, s) = session(1, 3);
    let d = questarium_noyau::image::demande_image(&s.partie, &s.journal, questarium_noyau::image::Sujet::Heros { numero: 0 }).unwrap();
    assert!(d.messages.len() == 1 && d.messages[0].contenu.starts_with("Dessine en français : Portrait"));
    consignes::poser(Default::default());
    assert_eq!(consignes::consigne("image").systeme, consignes::action("image").unwrap().systeme);
}

fn copier(de: &std::path::Path, vers: &std::path::Path) {
    std::fs::create_dir_all(vers).unwrap();
    for e in std::fs::read_dir(de).unwrap().flatten() {
        if e.path().is_dir() { copier(&e.path(), &vers.join(e.file_name())) } else { std::fs::copy(e.path(), vers.join(e.file_name())).map(|_| ()).unwrap() }
    }
}

/// Une vraie partie de la 0.8, arrêtée dans un donjon : elle s'ouvre, garde sa carte et continue.
#[test]
fn une_partie_de_la_0_8() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path().join("partie");
    copier(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/donnees/partie-0.8"), &d);
    let brut: serde_json::Value = serde_json::from_slice(&std::fs::read(d.join("partie/etat.json")).unwrap()).unwrap();
    assert_eq!(brut["version"], 5);
    let mut s = Session::ouvrir(&d).unwrap();
    let place = |p: &Partie| p.monde.lieux.iter().map(|l| (l.nom.clone(), l.x, l.y)).collect::<Vec<_>>();
    let avant = place(&s.partie);
    let lieux = brut["monde"]["lieux"].as_array().unwrap();
    assert!(lieux.len() == avant.len() && lieux.iter().zip(&avant).all(|(l, a)| l["nom"] == a.0 && l["x"] == a.1 && l["y"] == a.2));
    let v = questarium_noyau::vue::vue(&s.partie);
    assert!(v["planete"] == false && v["carte"]["region"] == false && !v["choix"].as_array().unwrap().is_empty() && v["degres"].is_number());
    for i in 0..150 {
        let c: Vec<_> = s.partie.choix().into_iter().filter(|c| c.categorie != Categorie::Groupe).collect();
        if c.is_empty() || s.partie.perdue { break; }
        let c = c.iter().find(|c| matches!(c.action, Action::SortirDonjon)).unwrap_or(&c[i * 5 % c.len()]).action.clone();
        let _ = s.agir(c);
    }
    assert_eq!(place(&s.partie)[..avant.len()], avant[..]);
    assert!(s.partie.jour() > brut["minutes"].as_i64().unwrap_or(0) / 1440);
    assert_eq!(Session::ouvrir(&d).unwrap().partie, s.partie);
}

/// On vient de changer de contrée : le retour est proposé là où l'on est arrivé, et il ramène chez soi.
fn aller_et_retour(s: &mut Session, depart: usize, aller: Action) {
    let calme = |s: &mut Session| (s.partie.menace, s.partie.combat, s.partie.donjon) = (None, None, None);
    let chez_soi = s.partie.monde.lieux[depart].contree;
    s.partie.lieu = depart;
    (s.partie.monde.lieux[depart].connu, s.partie.monde.lieux[depart].visite, s.partie.vivres) = (true, true, 99);
    calme(s);
    s.agir(aller).unwrap();
    calme(s);
    let ici = s.partie.lieu;
    assert_ne!(s.partie.monde.lieux[ici].contree, chez_soi);
    let retour = s.partie.choix().into_iter().find(|c| matches!(c.action, Action::GagnerContree { lieu } if s.partie.monde.lieux[lieu].contree == chez_soi));
    let retour = retour.unwrap_or_else(|| panic!("pas de retour depuis {} ({:?})", s.partie.monde.lieux[ici].nom, s.partie.monde.lieux[ici].genre));
    assert!(retour.libelle.starts_with("Retourner"), "{}", retour.libelle);
    s.agir(retour.action).unwrap();
    assert_eq!(s.partie.monde.lieux[s.partie.lieu].contree, chez_soi);
}

#[test]
fn toujours_un_retour() {
    // Une partie de la 0.8 : on traverse, et l'on arrive dans un simple village.
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path().join("partie");
    copier(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/donnees/partie-0.8"), &d);
    let mut s = Session::ouvrir(&d).unwrap();
    let passage = s.partie.monde.lieux.iter().position(|l| l.genre == GenreLieu::Frontiere).unwrap();
    aller_et_retour(&mut s, passage, Action::PasserFrontiere);
    assert!(s.partie.monde.routes_de(passage).any(|(_, v, _)| s.partie.monde.lieux[v].genre == GenreLieu::Village));
    // Et sur des planètes, par toutes les issues de la région de départ.
    for graine in 0..10 {
        let (_t, mut s) = session(1, graine);
        let issues: Vec<_> = s.partie.monde.lieux.iter().enumerate().flat_map(|(i, l)| l.departs.iter().map(move |d| (i, d.vers))).collect();
        assert!(!issues.is_empty());
        for (lieu, vers) in issues {
            s.partie.lieu = lieu;
            if s.partie.monde.region_ouverte(vers).is_none() {
                aller_et_retour(&mut s, lieu, Action::Expedition { vers });
            }
        }
    }
}

/// Une consigne courte garde tout le groupe et les quêtes ; d'une action à l'autre, elle commence
/// pareil, pour qu'une IA locale ne la relise pas en entier.
#[test]
fn consigne_courte_et_debut_stable() {
    let (_t, mut s) = session(3, 3);
    for h in &mut s.partie.groupe {
        h.description = "Une silhouette droite, le visage marqué par les routes, les cheveux noués sur la nuque. ".repeat(3);
    }
    let noms: Vec<String> = s.partie.groupe.iter().map(|h| h.nom.clone()).collect();
    let texte = |s: &Session| ia::demande_recit(&s.partie, &s.journal, None, 7500, false).unwrap().messages.iter().map(|m| m.contenu.as_str()).collect::<String>();
    let avant = texte(&s);
    for n in &noms {
        assert!(avant.contains(&format!("\n- {n}, ")), "{n} manque : {avant}");
    }
    s.raconter("Vous arrivez sur la place.", s.partie.racontee + 1, true).unwrap();
    s.agir(ia::action_de_repli(&s.partie, "Je regarde le puits")).unwrap();
    let apres = texte(&s);
    let commun = avant.chars().zip(apres.chars()).take_while(|(a, b)| a == b).count();
    assert!(commun * 100 > apres.chars().count() * 35, "{commun} sur {}", apres.chars().count());
}

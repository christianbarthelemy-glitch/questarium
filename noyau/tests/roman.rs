//! La partie écrite comme un roman : lisible par Graphiarium, et jamais d'écrasement d'une retouche.
use questarium_noyau::{image::Sujet, partie::*, personnage::Fiche, regles::*, sauvegarde::*};
use std::fs;
use std::path::Path;

fn options() -> Options {
    Options {
        titre: "Le val d'or".into(),
        theme: "medieval-fantastique".into(),
        tonalite: Tonalite::Serieuse,
        difficulte: Difficulte::Tranquille,
        mort_definitive: false,
        debut: "Il pleuvait depuis *trois* jours.".into(),
        groupe: ["guerrier", "mage"].iter().map(|a| Fiche { nom: format!("Héros {a}"), archetype: a.to_string(), ..Fiche::default() }).collect(),
        type_monde: Default::default(),
        graine: Some(8),
        regles: Default::default(),
    }
}

fn dire(s: &mut Session, texte: &str) {
    let a = questarium_noyau::ia::lire_action(&s.partie, r#"{"choix":0,"competence":"perception","epreuve":"sans","reussite":[]}"#, texte).unwrap();
    s.agir_en_disant(a, texte).unwrap();
}

/// Tout le texte des scènes, dans l'ordre de lecture.
fn manuscrit(d: &Path) -> String {
    let p = atelier_noyau::ouvrir_projet(d).unwrap();
    p.chapitres.iter().flat_map(|c| &c.scenes).map(|s| atelier_noyau::lire_document(d, &s.chemin).unwrap().corps).collect::<Vec<_>>().join("\n~~\n")
}

#[test]
fn la_partie_est_un_roman() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = Session::creer(dir.path(), Partie::nouvelle(options(), 0).unwrap()).unwrap();
    let d = s.dossier.clone();
    let habitant = s.partie.monde.habitants[s.partie.monde.quetes[0].donneur].nom.clone();
    let recit = format!("La pluie cesse enfin. {habitant} vous sourit.\n===PNJ===\n[{{\"nom\":\"{habitant}\",\"decision\":\"apprecier\",\"souvenir\":\"Ils sont polis.\",\"apparence\":\"Une cicatrice au menton.\"}}]");
    s.raconter(&recit, 1, true).unwrap();
    dire(&mut s, "Je salue tout le monde.");
    s.illustrer(Sujet::Scene, "La place du village", b"image", "png").unwrap();

    let p = atelier_noyau::ouvrir_projet(&d).unwrap();
    assert_eq!((p.infos.titre.as_str(), p.chapitres.len(), p.chapitres[0].titre.as_str()), ("Le val d'or", 1, "Chapitre 1"));
    let types: Vec<_> = p.types_fiches.iter().map(|t| (t.id.as_str(), t.fiches.len())).collect();
    assert_eq!(types.iter().map(|t| t.0).collect::<Vec<_>>(), ["lieux", "objets", "personnages", "quetes", "races"]);
    assert!(types.iter().all(|t| t.1 > 0 || t.0 == "objets"), "{types:?}");
    let t = manuscrit(&d);
    assert!(t.contains("La pluie cesse enfin.") && !t.contains("trois") && !t.contains("PNJ"), "{t}");
    assert!(t.contains("*Je salue tout le monde.*") && t.contains("![La place du village](medias/la-place-du-village.png){fiche=fiches/lieux/"), "{t}");
    let fiche = p.types_fiches[2].fiches.iter().find(|f| f.nom == habitant).unwrap().chemin.clone();
    assert_eq!(atelier_noyau::lire_document(&d, &fiche).unwrap().meta["apparence"], "Une cicatrice au menton.");
    assert_eq!(atelier_noyau::relations::lister_relations(&p).unwrap().len(), 1);

    // Retouches dans Graphiarium : une scène, une fiche, le titre.
    let scene = p.chapitres[0].scenes[0].chemin.clone();
    let mut doc = atelier_noyau::lire_document(&d, &scene).unwrap();
    doc.corps = doc.corps.replace("cesse enfin", "s'arrête net");
    atelier_noyau::ecrire_document(&d, &scene, &doc).unwrap();
    let mut doc = atelier_noyau::lire_document(&d, &fiche).unwrap();
    doc.meta.insert("apparence".into(), "Un œil de verre.".into());
    atelier_noyau::ecrire_document(&d, &fiche, &doc).unwrap();
    let heros = d.join("fiches/personnages");
    let heros = std::fs::read_dir(&heros).unwrap().map(|e| e.unwrap().path()).find(|f| std::fs::read_to_string(f).unwrap().contains("role: Protagoniste")).unwrap();
    let heros = heros.strip_prefix(&d).unwrap().to_str().unwrap().to_string();
    let mut doc = atelier_noyau::lire_document(&d, &heros).unwrap();
    doc.meta.insert("nom".into(), "Marguerite".into());
    atelier_noyau::ecrire_document(&d, &heros, &doc).unwrap();
    questarium_noyau::roman::renommer(&d, "Autre titre").unwrap();
    let mut s = Session::ouvrir(&d).unwrap();
    assert_eq!(s.partie.titre, "Autre titre");
    assert_eq!(s.partie.groupe.iter().filter(|h| h.nom == "Marguerite").count(), 1);
    assert!(s.partie.monde.habitants.iter().any(|h| h.apparence == "Un œil de verre."));
    dire(&mut s, "Je danse.");
    let t = manuscrit(&d);
    assert!(t.contains("s'arrête net") && !t.contains("cesse enfin") && t.trim_end().ends_with("*Je danse.*"), "{t}");
    assert_eq!(t.matches("Je salue").count(), 1);
    assert_eq!(atelier_noyau::lire_document(&d, &fiche).unwrap().meta["apparence"], "Un œil de verre.");
}

#[test]
fn revenir_en_arriere_retire_la_suite() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = Session::creer(dir.path(), Partie::nouvelle(options(), 0).unwrap()).unwrap();
    let avant = manuscrit(&s.dossier);
    for _ in 0..3 {
        let camper = s.partie.choix().into_iter().find(|c| matches!(c.action, Action::Camper { .. }));
        if let Some(c) = camper {
            s.agir(c.action).unwrap();
        }
    }
    dire(&mut s, "Je chante.");
    assert_ne!(manuscrit(&s.dossier), avant);
    s.restaurer(s.sauvegardes().unwrap().len() - 1).unwrap();
    assert_eq!(manuscrit(&s.dossier), avant);
    assert_eq!(atelier_noyau::ouvrir_projet(&s.dossier).unwrap().chapitres.len(), 1);
}

/// Le message est clair, et rien n'est touché.
#[test]
fn une_partie_trop_ancienne_n_est_ni_ouverte_ni_effacee() {
    let dir = tempfile::tempdir().unwrap();
    let s = Session::creer(dir.path(), Partie::nouvelle(options(), 0).unwrap()).unwrap();
    let etat = s.dossier.join("partie/etat.json");
    let mut v: serde_json::Value = serde_json::from_slice(&fs::read(&etat).unwrap()).unwrap();
    v["version"] = 4.into();
    v["monde"]["contrees"] = serde_json::json!(["Marches d'Ormeval"]);
    fs::write(&etat, v.to_string()).unwrap();
    let avant = (fs::read(&etat).unwrap(), manuscrit(&s.dossier));
    let l = lister(dir.path()).unwrap();
    assert!(l[0].erreur.as_ref().unwrap().contains("avant la version 0.7"), "{:?}", l[0].erreur);
    assert!(Session::ouvrir(&s.dossier).err().unwrap().to_string().contains("avant la version 0.7"));
    assert_eq!((fs::read(&etat).unwrap(), manuscrit(&s.dossier)), avant);
}

/// Un seul manuscrit : scène = lieu, chapitre = quête, livre = toutes les quêtes.
#[test]
fn livres_chapitres_et_scenes() {
    use questarium_noyau::monde::EtatQuete;
    let dir = tempfile::tempdir().unwrap();
    let mut s = Session::creer(dir.path(), Partie::nouvelle(options(), 0).unwrap()).unwrap();
    let d = s.dossier.clone();
    let plan = || -> Vec<(String, String, usize)> {
        let p = atelier_noyau::ouvrir_projet(&d).unwrap();
        assert_eq!(p.infos.niveaux_du_roman(), Some(vec!["Livre".to_string()]));
        p.chapitres.iter().map(|c| (c.livre.clone().unwrap(), c.titre.clone(), c.scenes.len())).collect()
    };
    let livre1 = plan()[0].0.clone();
    assert_eq!(plan(), [(livre1.clone(), "Chapitre 1".into(), 1)]);
    // Le temps qui passe ne coupe pas la scène ; un changement de lieu, si.
    dire(&mut s, "Je chante.");
    s.partie.minutes += 3 * 24 * 60;
    dire(&mut s, "Je danse.");
    assert_eq!(plan()[0].2, 1);
    let ici = s.partie.lieu;
    let rendre = |s: &mut Session, q: usize| {
        s.partie.monde.quetes[q].etat = EtatQuete::Accomplie;
        s.partie.lieu = s.partie.monde.habitants[s.partie.monde.quetes[q].donneur].lieu;
        (s.partie.menace, s.partie.combat) = (None, None);
        s.agir(Action::RendreQuete { quete: q }).unwrap();
    };
    let n = s.partie.monde.quetes.len();
    let titre = s.partie.monde.quetes[0].titre.clone();
    rendre(&mut s, 0);
    assert_eq!(s.partie.lieu, ici);
    // Le récit de l'IA sur la fin de la quête reste dans le chapitre de la quête.
    let depuis = s.partie.derniere;
    s.raconter("Le village fait la fête.", depuis, true).unwrap();
    assert_eq!(plan(), [(livre1.clone(), titre.clone(), 1)]);
    dire(&mut s, "Je repars.");
    assert_eq!(plan(), [(livre1.clone(), titre.clone(), 1), (livre1.clone(), "Chapitre 2".into(), 1)]);
    for q in 1..n {
        rendre(&mut s, q);
    }
    assert_eq!(s.partie.finies, [0]);
    assert!(plan().iter().all(|c| c.0 == livre1) && plan().len() == n);
    dire(&mut s, "En route.");
    let p = plan();
    assert!(p.len() == n + 1 && p[n].0 != livre1 && p[n].1 == "Chapitre 1", "{p:?}");
    let livre2 = atelier_noyau::lire_document(&d, &format!("{}/_livre.md", p[n].0)).unwrap().meta["titre"].clone();
    assert_eq!(livre2, s.partie.monde.contrees[1].nom.as_str());
    assert_eq!(Session::ouvrir(&d).unwrap().partie, s.partie);
    // Un titre choisi par le joueur reste ; un retour en arrière retire livres et chapitres à venir.
    s.restaurer(s.sauvegardes().unwrap().len() - 1).unwrap();
    assert_eq!(plan(), [(livre1.clone(), "Chapitre 1".into(), 1)]);
    let chapitre = atelier_noyau::ouvrir_projet(&d).unwrap().chapitres[0].chemin.clone();
    retoucher(&d, &format!("{chapitre}/_chapitre.md"), &[("titre", "Mon début".into())]);
    rendre(&mut s, 0);
    assert_eq!(plan()[0].1, "Mon début");
}

/// Après une première synchronisation, « .synchro/etat.json » était pris pour une partie illisible.
#[test]
fn la_synchronisation_n_est_pas_une_partie() {
    let dir = tempfile::tempdir().unwrap();
    Session::creer(dir.path(), Partie::nouvelle(options(), 0).unwrap()).unwrap();
    let suivi = dir.path().join(".synchro");
    fs::create_dir(&suivi).unwrap();
    fs::write(suivi.join("etat.json"), "{\n\"destination\": \"x\",\n\"fichiers\": {}\n}").unwrap();
    let l = lister(dir.path()).unwrap();
    assert!(l.len() == 1 && l[0].erreur.is_none(), "{:?}", l.iter().map(|r| (&r.dossier, &r.erreur)).collect::<Vec<_>>());
    assert!(Session::ouvrir(&suivi).is_err());
    assert!(suivi.join("etat.json").exists());
}

fn retoucher(d: &Path, chemin: &str, champs: &[(&str, serde_json::Value)]) {
    let mut doc = atelier_noyau::lire_document(d, chemin).unwrap();
    for (k, v) in champs {
        doc.meta.insert(k.to_string(), v.clone());
    }
    atelier_noyau::ecrire_document(d, chemin, &doc).unwrap();
}

/// Le jeu utilise la fiche, la fiche suit le jeu.
#[test]
fn la_fiche_et_le_jeu_se_repondent() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = Session::creer(dir.path(), Partie::nouvelle(options(), 0).unwrap()).unwrap();
    let d = s.dossier.clone();
    let chemin = s.roman.fiche("heros:0").unwrap().to_string();
    let lire = |k: &str| atelier_noyau::lire_document(&d, &chemin).unwrap().meta[k].clone();
    assert_eq!((lire("pv"), lire("genre"), lire("metier")), (s.partie.groupe[0].pv.into(), "Non précisé".into(), "Guerrier".into()));
    retoucher(&d, &chemin, &[("force", 14.into()), ("perception", 4.0.into()), ("pv_max", 50.into()), ("pv", 45.into()), ("genre", "Féminin".into()), ("arme", "Arc".into())]);
    s.relire_fiches().unwrap();
    let h = s.partie.groupe[0].clone();
    assert_eq!((h.carac(Carac::Force), h.niveau(Competence::Perception), h.pv_max(), h.pv, h.archetype.as_str()), (10, 4, 50, 45, "Guerrière"));
    // Hors des bornes : la fiche est remise d'accord avec le jeu.
    assert_eq!((lire("force"), lire("metier")), (10.into(), "Guerrière".into()));
    s.partie.groupe[0].blesser(5);
    dire(&mut s, "Je souffle un peu.");
    assert_eq!(lire("pv"), s.partie.groupe[0].pv);
    let s = Session::ouvrir(&d).unwrap();
    assert_eq!(s.partie.groupe[0].pv_max(), 50);
}

/// Un personnage écrit par le joueur vit dans le lieu de sa fiche, avec ses propres valeurs.
#[test]
fn un_personnage_du_joueur_entre_dans_le_monde() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = Session::creer(dir.path(), Partie::nouvelle(options(), 0).unwrap()).unwrap();
    let d = s.dossier.clone();
    let lieu = s.roman.fiche(&format!("lieu:{}", s.partie.lieu)).unwrap().to_string();
    let chemin = atelier_noyau::creer_fiche(&d, "personnages", "Zélie").unwrap();
    s.relire_fiches().unwrap();
    assert!(!s.partie.monde.habitants.iter().any(|h| h.nom == "Zélie"));
    retoucher(&d, &chemin, &[("lieu", lieu.into()), ("genre", "Féminin".into()), ("metier", "forgeron".into()), ("force", 9.into())]);
    s.relire_fiches().unwrap();
    let (_, h) = s.partie.presents().find(|(_, h)| h.nom == "Zélie").unwrap();
    assert_eq!((h.metier.as_str(), h.carac(Carac::Force), h.niveau(Competence::Artisanat)), ("forgeronne", 9, 3));
    // Un retour en arrière ne la fait pas disparaître, et ne la crée pas deux fois.
    s.restaurer(0).unwrap();
    assert_eq!(s.partie.monde.habitants.iter().filter(|h| h.nom == "Zélie").count(), 1);
    assert_eq!(atelier_noyau::lire_document(&d, &chemin).unwrap().meta["force"], 9);
}

#[test]
fn l_image_d_un_lieu_va_dans_sa_fiche() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = Session::creer(dir.path(), Partie::nouvelle(options(), 0).unwrap()).unwrap();
    let d = s.dossier.clone();
    let lieu = s.partie.lieu;
    let cle = format!("lieu:{lieu}");
    let image = |s: &Session| atelier_noyau::lire_document(&d, s.roman.fiche(&cle).unwrap()).unwrap().meta["image"].clone();
    s.illustrer(Sujet::Scene, "La place", b"scene", "png").unwrap();
    assert_eq!(image(&s), "medias/la-place.png");
    // La fiche effacée renaît avec l'image.
    fs::remove_file(d.join(s.roman.fiche(&cle).unwrap())).unwrap();
    s.illustrer(Sujet::Lieu { numero: lieu }, "Le village", b"lieu", "png").unwrap();
    assert_eq!(image(&s), "medias/le-village.png");
}

/// Les modèles d'une partie de la 0.3 gagnent une seule fois les nouveaux champs.
#[test]
fn modeles_de_la_version_precedente() {
    let dir = tempfile::tempdir().unwrap();
    let s = Session::creer(dir.path(), Partie::nouvelle(options(), 0).unwrap()).unwrap();
    let d = s.dossier.clone();
    let perso = d.join("modeles/personnages.schema.json");
    fs::write(&perso, r#"{"title":"Gens","properties":{"nom":{"type":"string","title":"Nom"},"totem":{"type":"string","title":"Totem"}},"x-ordre":["nom","totem"]}"#).unwrap();
    fs::remove_file(d.join("modeles/objets.schema.json")).unwrap();
    let suivi = d.join("partie/roman.json");
    fs::write(&suivi, fs::read_to_string(&suivi).unwrap().replace("\"modeles\": 3", "\"modeles\": 0")).unwrap();
    // Les habitants d'alors n'avaient ni genre ni compétences.
    let etat = d.join("partie/etat.json");
    let mut v: serde_json::Value = serde_json::from_slice(&fs::read(&etat).unwrap()).unwrap();
    for h in v["monde"]["habitants"].as_array_mut().unwrap() {
        for k in ["genre", "caracs", "competences", "vie_bonus", "race", "dons"] {
            h.as_object_mut().unwrap().remove(k);
        }
    }
    fs::write(&etat, v.to_string()).unwrap();
    let ouverte = Session::ouvrir(&d).unwrap();
    for (a, b) in ouverte.partie.monde.habitants.iter().zip(&s.partie.monde.habitants) {
        assert_eq!((&a.nom, a.genre, a.caracs.len(), a.race.as_str()), (&b.nom, b.genre, 6, ""));
    }
    let m: serde_json::Value = serde_json::from_slice(&fs::read(&perso).unwrap()).unwrap();
    assert_eq!(m["title"], "Gens");
    assert_eq!(m["x-ordre"].as_array().unwrap()[..4], ["nom", "genre", "race", "totem"]);
    assert!(m["properties"]["combat_rapproche"].is_object() && d.join("modeles/objets.schema.json").exists());
    fs::remove_file(d.join("modeles/objets.schema.json")).unwrap();
    Session::ouvrir(&d).unwrap();
    assert!(!d.join("modeles/objets.schema.json").exists());
}

#[test]
fn personnage_propose_par_l_ia() {
    let mut o = options();
    o.groupe[1] = Fiche { nom: String::new(), archetype: String::new(), description: "Borgne.".into(), ..Fiche::default() };
    let m = questarium_noyau::ia::demande_personnage(&o, 1, "").unwrap();
    assert!(m.last().unwrap().contenu.contains("Borgne."));
    let r = r#"Voici : {"nom":"Ysolde","genre":"féminin","archetype":"Voleuse","description":"Elle est borgne et rusée.","caracs":{"force":9,"agilite":9,"constitution":9,"intelligence":9,"volonte":9,"charisme":9},"competences":{"discretion":7,"perception":3,"esquive":3,"savoir":3}}"#;
    let f = questarium_noyau::ia::lire_personnage(&o, 1, r).unwrap();
    assert_eq!((f.nom.as_str(), f.genre.nom()), ("Ysolde", "Féminin"));
    o.groupe[1] = f;
    let p = Partie::nouvelle(o, 0).unwrap();
    assert_eq!(p.groupe[1].archetype, "Voleuse");
}

/// Les races ont leurs fiches : on les corrige, on en ajoute, et les personnages suivent.
#[test]
fn les_races_se_corrigent_dans_leurs_fiches() {
    let dir = tempfile::tempdir().unwrap();
    let mut o = options();
    o.groupe[0].race = "nain".into();
    let mut s = Session::creer(dir.path(), Partie::nouvelle(o, 0).unwrap()).unwrap();
    let d = s.dossier.clone();
    let i = s.partie.races.iter().position(|r| r.id == "nain").unwrap();
    let nain = s.roman.fiche(&format!("race:{i}")).unwrap().to_string();
    let heros = s.roman.fiche("heros:0").unwrap().to_string();
    assert_eq!(atelier_noyau::lire_document(&d, &heros).unwrap().meta["race"], nain.as_str());
    let vie = s.partie.groupe[0].pv_max();
    retoucher(&d, &nain, &[("don_vie", 9.into()), ("apparence", "Une barbe bleue.".into())]);
    let neuve = atelier_noyau::creer_fiche(&d, "races", "Zorglien").unwrap();
    retoucher(&d, &neuve, &[("apparence", "Trois yeux.".into()), ("don_protection", 7.into()), ("force", 2.into())]);
    s.relire_fiches().unwrap();
    assert_eq!((s.partie.groupe[0].pv_max(), s.partie.races[i].apparence.as_str()), (vie + 6, "Une barbe bleue."));
    let z = s.partie.races.last().unwrap().clone();
    assert_eq!((z.id.as_str(), z.dons.protection, z.caracs[&Carac::Force]), ("zorglien", 2, 2));
    retoucher(&d, &heros, &[("race", neuve.into())]);
    s.relire_fiches().unwrap();
    assert_eq!((s.partie.groupe[0].race.as_str(), s.partie.groupe[0].dons.protection), ("zorglien", 2));
    assert_eq!(Session::ouvrir(&d).unwrap().partie, s.partie);
}

/// Ce que le joueur écrit sur son monde, dans les réglages de l'aventure, arrive jusqu'à l'IA.
#[test]
fn le_monde_de_l_aventure_est_dit_a_l_ia() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = Session::creer(dir.path(), Partie::nouvelle(options(), 0).unwrap()).unwrap();
    std::fs::write(s.dossier.join("partie/aventure.json"), r#"{"monde":" La magie est interdite. ","images":null}"#).unwrap();
    s.relire_fiches().unwrap();
    assert_eq!(s.partie.univers, "La magie est interdite.");
    dire(&mut s, "Je souffle un peu.");
    assert_eq!(Session::ouvrir(&s.dossier).unwrap().partie.univers, "La magie est interdite.");
}

/// Une partie d'avant la 0.11 s'ouvre : ses magiciens y gagnent leurs premiers sorts. Et un objet
/// magique a sa fiche, qui le suit quand il quitte le groupe.
#[test]
fn une_partie_d_avant_la_magie() {
    use questarium_noyau::magie::GesteMagie;
    let dir = tempfile::tempdir().unwrap();
    let s = Session::creer(dir.path(), Partie::nouvelle(options(), 0).unwrap()).unwrap();
    let (d, etat) = (s.dossier.clone(), s.dossier.join("partie/etat.json"));
    drop(s);
    let mut v: serde_json::Value = serde_json::from_slice(&fs::read(&etat).unwrap()).unwrap();
    let o = v.as_object_mut().unwrap();
    for k in ["sac", "prochain_objet", "achats_magiques", "grimoire", "dernier_sort", "vent", "ciel_clair"] {
        o.shift_remove(k);
    }
    for h in o["groupe"].as_array_mut().unwrap() {
        for k in ["sorts", "sorts_en_plus", "medite", "charmes", "porte"] {
            h.as_object_mut().unwrap().shift_remove(k);
        }
    }
    fs::write(&etat, v.to_string()).unwrap();
    let mut s = Session::ouvrir(&d).unwrap();
    assert!(s.partie.groupe[0].sorts.is_empty() && s.partie.groupe[1].sorts.len() == 6 && s.partie.sac.is_empty());
    assert_eq!(s.partie.groupe[1].energie, s.partie.groupe[1].energie_max());

    let mut o = s.partie.theme().objets_magiques[0].clone();
    (o.n, o.connu) = (7, true);
    s.partie.sac.push(o.clone());
    s.agir(Action::Magie { faire: GesteMagie::Nommer { objet: 7, nom: "Hiver".into(), description: "Elle fume dans la main.".into() } }).unwrap();
    let fiche = || fs::read_to_string(d.join("fiches/objets/hiver.md")).unwrap();
    assert!(fiche().contains("Dans le sac du groupe") && fiche().contains("Elle fume") && fiche().contains("Affaiblir"), "{}", fiche());
    s.agir(Action::Magie { faire: GesteMagie::Jeter { objet: 7 } }).unwrap();
    assert!(fiche().contains("N'est plus avec le groupe") && fiche().contains("Elle fume"), "{}", fiche());
}

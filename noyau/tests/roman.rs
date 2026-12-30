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
        groupe: ["guerrier", "mage"].iter().map(|a| Fiche { nom: format!("Héros {a}"), archetype: a.to_string(), description: String::new(), caracs: None, competences: None }).collect(),
        graine: Some(8),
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
    assert_eq!((p.infos.titre.as_str(), p.chapitres.len(), p.chapitres[0].titre.as_str()), ("Le val d'or", 1, "Jour 1"));
    let types: Vec<_> = p.types_fiches.iter().map(|t| (t.id.as_str(), t.fiches.len())).collect();
    assert_eq!(types[1].0, "personnages");
    assert!(types.iter().all(|t| t.1 > 0), "{types:?}");
    let t = manuscrit(&d);
    assert!(t.contains("La pluie cesse enfin.") && !t.contains("trois") && !t.contains("PNJ"), "{t}");
    assert!(t.contains("*Je salue tout le monde.*") && t.contains("![La place du village](medias/la-place-du-village.png){fiche=fiches/lieux/"), "{t}");
    let fiche = p.types_fiches[1].fiches.iter().find(|f| f.nom == habitant).unwrap().chemin.clone();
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
    assert!(atelier_noyau::ouvrir_projet(&s.dossier).unwrap().chapitres.len() > 1);
    s.restaurer(s.sauvegardes().unwrap().len() - 1).unwrap();
    assert_eq!(manuscrit(&s.dossier), avant);
    assert_eq!(atelier_noyau::ouvrir_projet(&s.dossier).unwrap().chapitres.len(), 1);
}

#[test]
fn parties_de_la_version_precedente() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = Session::creer(dir.path(), Partie::nouvelle(options(), 0).unwrap()).unwrap();
    dire(&mut s, "Je regarde autour de moi.");
    let d = s.dossier.clone();
    for f in ["journal", "sauvegardes", "etat.json"] {
        fs::rename(d.join("partie").join(f), d.join(f)).unwrap();
    }
    for f in ["partie", "manuscrit", "fiches", "modeles", "medias"] {
        fs::remove_dir_all(d.join(f)).unwrap();
    }
    fs::remove_file(d.join("projet.json")).unwrap();
    let journal = d.join("journal/jour-0001.jsonl");
    let lignes: Vec<String> = fs::read_to_string(&journal).unwrap().lines().map(|l| {
        let mut v: serde_json::Value = serde_json::from_str(l).unwrap();
        v.as_object_mut().unwrap().remove("lieu");
        v.to_string() + "\n"
    }).collect();
    fs::write(&journal, lignes.concat()).unwrap();

    assert_eq!(lister(dir.path()).unwrap()[0].titre, "Le val d'or");
    let s = Session::ouvrir(&d).unwrap();
    assert_eq!(s.journal.len(), lignes.len());
    assert!(!d.join("etat.json").exists());
    assert!(manuscrit(&d).contains("*Je regarde autour de moi.*"));
}

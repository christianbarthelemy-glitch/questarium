//! Sorts, énergie et objets magiques.
use questarium_noyau::{charme::*, combat::*, hasard::Alea, magie::*, monde::TypeMonde, partie::*, personnage::*, regles::*, theme::{GenreLieu, Theme}, vue::vue};
use std::collections::BTreeMap;

fn partie(graine: u64, regles: &[(&str, i32)]) -> Partie {
    let mut r = questarium_noyau::reglementation::Regles::default();
    r.valeurs.extend(regles.iter().map(|(k, v)| (k.to_string(), *v)));
    let o = Options {
        titre: "Essai".into(), theme: "medieval-fantastique".into(), tonalite: Tonalite::Serieuse, difficulte: Difficulte::Normal, mort_definitive: false, debut: String::new(),
        groupe: ["guerrier", "mage", "voleur"].iter().map(|a| Fiche { nom: format!("Héros {a}"), archetype: a.to_string(), ..Fiche::default() }).collect(),
        type_monde: TypeMonde::Continents, graine: Some(graine), regles: r,
    };
    let p = Partie::nouvelle(o, 0).unwrap();
    p.appliquer_regles();
    p
}
const MAGE: usize = 1;

fn lancer(sort: &str, vise: Vise) -> Action {
    Action::Magie { faire: GesteMagie::Lancer { personnage: MAGE, sort: sort.into(), vise } }
}
fn jusqu_a(p: &Partie, a: &Action, voulu: Issue) -> Partie {
    (0..4000)
        .find_map(|g| {
            let mut q = Partie { alea: Alea::new(g), nouvelles: vec![], ..p.clone() };
            q.agir(a.clone()).unwrap();
            let issue = q.nouvelles.iter().find_map(|e| e.tirage.as_ref()).map(|t| t.issue);
            (issue == Some(voulu)).then_some(q)
        })
        .expect("issue jamais tirée")
}
fn objet(t: &Theme, id: &str, n: u32) -> ObjetMagique {
    let o = t.objets_magiques.iter().find(|o| o.id == id).unwrap().clone();
    ObjetMagique { n, usages: o.usages_max, reserve: o.reserve_max, connu: true, ..o }
}
/// Un combat où c'est au mage de jouer, contre des adversaires solides.
fn combat(p: &Partie, n: usize) -> Partie {
    let mut p = p.clone();
    let t = p.theme();
    let loup = t.adversaires.iter().find(|a| !a.parle && !a.chef).unwrap();
    let mut tous: Vec<Combattant> = p.groupe.iter().enumerate().map(|(i, h)| Combattant::heros(&t, i, h)).collect();
    tous.extend((0..n).map(|i| Combattant::adversaire(loup, format!("Bête {i}"), 4.0)));
    tous[MAGE].initiative = 99;
    p.combat = Some(Combat::nouveau(tous, 0, false, &mut Alea::new(1)));
    p
}

#[test]
fn premiers_sorts_et_energie() {
    let p = partie(3, &[]);
    let m = &p.groupe[MAGE];
    assert_eq!((m.energie, m.energie_max(), m.sorts.len(), m.a_apprendre()), (13, 13, 6, 0));
    assert!(p.groupe[0].sorts.is_empty() && p.groupe[0].energie_max() == 0);
    // Le joueur choisit ses sorts à la création.
    let t = p.theme();
    let f = Fiche { nom: "Oda".into(), archetype: "mage".into(), sorts: ["passage", "lumiere", "abri", "lumiere"].map(String::from).to_vec(), ..Fiche::default() };
    let o = Personnage::creer(&t, &f).unwrap();
    assert!(o.sorts[..2] == ["lumiere", "abri"] && o.sorts.len() == 6, "{:?}", o.sorts);

    let c = combat(&p, 2);
    let a = lancer("trait-de-feu", Vise::Adversaire { numero: 3 });
    for (issue, reste) in [(Issue::Exceptionnelle, 12), (Issue::Reussite, 11), (Issue::Echec, 12), (Issue::EchecCritique, 11)] {
        let q = jusqu_a(&c, &a, issue);
        let x = &q.combat.as_ref().unwrap().combattants[3];
        assert_eq!(q.groupe[MAGE].energie, reste, "{issue:?}");
        assert_eq!(x.pv < x.pv_max, issue.reussie(), "{issue:?}");
        if issue == Issue::EchecCritique {
            assert!(q.nouvelles.iter().any(|e| e.texte.starts_with("Désastre : la magie échappe")));
        }
    }
    // Deux adversaires d'un seul éclair, et jamais sans énergie.
    let mut c2 = c.clone();
    c2.groupe[MAGE].sorts.push("eclair-en-chaine".into());
    let q = jusqu_a(&c2, &lancer("eclair-en-chaine", Vise::Adversaire { numero: 4 }), Issue::Reussite);
    assert!(q.combat.unwrap().combattants[3..].iter().all(|x| x.pv < x.pv_max));
    c2.combat.as_mut().unwrap().combattants[MAGE].energie = 3;
    assert!(c2.agir(lancer("eclair-en-chaine", Vise::Adversaire { numero: 4 })).is_err());
    assert!(c2.agir(lancer("souffle-de-vie", Vise::Rien)).is_err(), "sort inconnu");

    // Le sommeil dure deux tours, et le bouclier compte tout de suite.
    let q = jusqu_a(&combat(&p, 1), &lancer("sommeil", Vise::Adversaire { numero: 3 }), Issue::Reussite);
    let tours = q.nouvelles.iter().filter(|e| e.texte.contains("va perdre 2 tours")).count();
    assert_eq!(tours, 1);
    let avant = c.combat.as_ref().unwrap().combattants[0].clone();
    let q = jusqu_a(&c, &lancer("bouclier-de-brume", Vise::Heros { numero: 0 }), Issue::Reussite);
    let apres = &q.combat.as_ref().unwrap().combattants[0];
    assert_eq!((apres.defense - avant.defense, apres.armure - avant.armure), (10, 1));

    // Tous retenus d'un coup ; un compagnon tombé se relève.
    let mut c = combat(&p, 2);
    c.groupe[MAGE].sorts.extend(["mur-de-ronces", "souffle-de-vie"].map(String::from));
    c.combat.as_mut().unwrap().combattants[0].pv = 0;
    let q = jusqu_a(&c, &lancer("mur-de-ronces", Vise::Rien), Issue::Reussite);
    assert_eq!(q.nouvelles.iter().filter(|e| e.texte.contains("va perdre son prochain tour")).count(), 2);
    let mut c = Partie { combat: c.combat.clone(), ..c };
    c.combat.as_mut().unwrap().combattants[3..].iter_mut().for_each(|x| x.attaque = -200);
    let q = jusqu_a(&c, &lancer("souffle-de-vie", Vise::Heros { numero: 0 }), Issue::Reussite);
    assert!(q.groupe[0].pv > 8 && q.groupe[0].debout());

    // Méditer rend le tiers, une fois par jour ; la nuit rend tout.
    let mut q = p.clone();
    q.groupe[MAGE].energie = 0;
    let c = q.choix().into_iter().find(|c| c.libelle == "Méditer").unwrap();
    q.agir(c.action.clone()).unwrap();
    assert_eq!(q.groupe[MAGE].energie, 5);
    assert!(q.agir(c.action).is_err());
    q.agir(Action::Auberge).unwrap();
    assert_eq!(q.groupe[MAGE].energie, 13);
}

#[test]
fn objets_portes_et_recharges() {
    let mut p = partie(3, &[]);
    let t = p.theme();
    p.sac = ["lame-du-givre", "anneau-du-renard", "amulette-du-chene", "bague-du-conteur", "collier-des-sages", "elixir-de-l-ours", "baguette-de-sureau", "parchemin-de-feu"].iter().enumerate().map(|(i, id)| objet(&t, id, i as u32 + 1)).collect();
    p.prochain_objet = 8;
    let faire = |p: &mut Partie, g: GesteMagie| p.agir(Action::Magie { faire: g });
    let (pv, agilite) = (p.groupe[0].pv_max(), p.groupe[0].carac(Carac::Agilite));
    for n in 1..=4 {
        faire(&mut p, GesteMagie::Equiper { personnage: 0, objet: n }).unwrap();
    }
    assert!(faire(&mut p, GesteMagie::Equiper { personnage: 0, objet: 5 }).is_err(), "trois au plus");
    let h = &p.groupe[0];
    assert_eq!((h.pv_max(), h.carac(Carac::Agilite), h.carac_nue(Carac::Agilite)), (pv + 4, agilite + 1, agilite));
    let c = Combattant::heros(&t, 0, h);
    assert!(c.charge == 6 && c.frappe.len() == 1 && c.bonus == h.carac(Carac::Force) / 3 + 1);
    // Son équipement ne change pas les adversaires qu'on lui oppose.
    assert!(h.debutant(&t).porte.is_empty());
    faire(&mut p, GesteMagie::Ranger { personnage: 0, objet: 3 }).unwrap();
    assert_eq!((p.groupe[0].pv_max(), p.sac.len()), (pv, 5));
    // Une potion, une heure, une seule fois.
    let force = p.groupe[0].carac(Carac::Force);
    faire(&mut p, GesteMagie::Utiliser { personnage: 0, objet: 6, vise: Vise::Heros { numero: 0 } }).unwrap();
    assert_eq!(p.groupe[0].carac(Carac::Force), force + 2);
    assert!(!p.sac.iter().any(|o| o.n == 6));
    p.agir(Action::Attendre { heure: 0 }).ok();
    p.agir(Action::Auberge).unwrap();
    assert_eq!(p.groupe[0].carac(Carac::Force), force);
    assert!(p.nouvelles.iter().any(|e| e.texte.contains("ne sent plus l'effet")));
    // Le mage verse son énergie dans la baguette, et apprend le parchemin s'il ne le sait pas déjà.
    p.sac.iter_mut().find(|o| o.n == 7).unwrap().reserve = 0;
    faire(&mut p, GesteMagie::Verser { personnage: MAGE, objet: 7 }).unwrap();
    assert_eq!((p.groupe[MAGE].energie, p.sac.iter().find(|o| o.n == 7).unwrap().reserve), (4, 9));
    assert!(faire(&mut p, GesteMagie::Recopier { personnage: MAGE, objet: 8 }).is_err());
    p.groupe[MAGE].sorts.retain(|s| s != "trait-de-feu");
    faire(&mut p, GesteMagie::Recopier { personnage: MAGE, objet: 8 }).unwrap();
    assert!(p.groupe[MAGE].sorts.contains(&"trait-de-feu".to_string()) && p.groupe[MAGE].a_apprendre() == 1 && !p.sac.iter().any(|o| o.n == 8));
    // Qui s'en va laisse ses objets.
    faire(&mut p, GesteMagie::Ranger { personnage: 0, objet: 2 }).unwrap();
    let avant = p.sac.len();
    p.agir(Action::Separer { heros: 0 }).unwrap();
    assert!(p.groupe[0].porte.is_empty() && p.sac.len() == avant + 2);
}

#[test]
fn l_enchanteur_vend_et_enseigne() {
    let mut p = partie(4, &[]);
    p.lieu = p.monde.lieux.iter().position(|l| l.genre == GenreLieu::Ville).unwrap_or_else(|| {
        p.monde.lieux[0].genre = GenreLieu::Ville;
        0
    });
    p.or = 5000;
    let v = p.vue_magie();
    let etal = v["etal"].as_array().unwrap();
    assert!(v["enchanteur"] == true && etal.len() == 4, "{etal:?}");
    let g = GesteMagie::Acheter { numero: 1 };
    p.agir(Action::Magie { faire: g.clone() }).unwrap();
    assert!(p.sac.len() == 1 && p.or < 5000 && p.agir(Action::Magie { faire: g }).is_err(), "un seul exemplaire");
    assert_eq!(p.vue_magie()["etal"].as_array().unwrap().len(), 3);
    let lecon = v["magiciens"][0]["lecons"][0]["id"].as_str().unwrap().to_string();
    let n = p.groupe[MAGE].sorts.len();
    p.agir(Action::Magie { faire: GesteMagie::Lecon { personnage: MAGE, sort: lecon } }).unwrap();
    assert_eq!((p.groupe[MAGE].sorts.len(), p.groupe[MAGE].a_apprendre()), (n + 1, 0));
}

#[test]
fn inventer_un_sort_et_le_garder() {
    let mut p = partie(3, &[]);
    p.groupe[0].pv -= 8;
    let s = Sort { nom: "Rosée du matin".into(), niveau: 1, effets: vec![Charme { genre: GenreCharme::Soigner, force: 99, cible: Cible::Groupe, ..Charme::default() }], ..Sort::default() };
    p.agir(Action::Magie { faire: GesteMagie::Inventer { personnage: MAGE, sort: s, vise: Vise::Rien } }).unwrap();
    // Le programme fixe son niveau : trop fort pour lui, il ne peut pas le garder.
    assert!(p.dernier_sort.is_none());
    p.groupe[MAGE].energie = 13;
    p.groupe[0].pv = 5;
    let s = Sort { nom: "Rosée du matin".into(), niveau: 5, effets: vec![Charme { genre: GenreCharme::Soigner, force: 1, cible: Cible::Groupe, ..Charme::default() }], ..Sort::default() };
    p.agir(Action::Magie { faire: GesteMagie::Inventer { personnage: MAGE, sort: s, vise: Vise::Rien } }).unwrap();
    assert!(p.groupe[MAGE].energie < 13);
    p.agir(Action::Magie { faire: GesteMagie::Garder { nom: String::new() } }).unwrap();
    let id = p.grimoire[0].id.clone();
    assert!(p.grimoire[0].niveau == 1 && p.groupe[MAGE].sorts.contains(&id) && p.groupe[MAGE].a_apprendre() == 0);
    let p: Partie = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
    assert!(p.theme().sort(&id).is_some());
}

/// Un mage qui sait tout, un sac plein, et des milliers d'actions au hasard : rien ne casse, et
/// chaque famille d'effets finit par servir.
#[test]
fn tout_lancer_partout() {
    let fils: Vec<_> = (0..8u64)
        .map(|graine| {
            std::thread::spawn(move || {
                let mut vus: BTreeMap<String, u32> = BTreeMap::new();
                let mut p = partie(graine, &[("besoins", 1), ("danger_route", 40), ("objets_magiques", 400)]);
                let t = p.theme();
                let mut de = Alea::new(graine + 77);
                let extra = |id: &str, genre: GenreCharme, cible: Cible| Sort { id: id.into(), nom: id.into(), niveau: 1, description: String::new(), effets: vec![Charme { genre, force: 1, cible, ..Charme::default() }] };
                p.grimoire = vec![
                    extra("invente-1", GenreCharme::Effrayer, Cible::Adversaire), extra("invente-2", GenreCharme::CielClair, Cible::Lieu), extra("invente-3", GenreCharme::Vivres, Cible::Groupe),
                    extra("invente-4", GenreCharme::Reposer, Cible::Groupe), extra("invente-5", GenreCharme::Confiance, Cible::Habitant), extra("invente-6", GenreCharme::Apaiser, Cible::Adversaires),
                    extra("invente-7", GenreCharme::Intention, Cible::Habitant), extra("invente-8", GenreCharme::Apaiser, Cible::Habitant),
                ];
                let mut n = 0;
                for tour in 0..600 {
                    if tour % 40 == 0 {
                        p.perdue = false;
                        p.groupe[MAGE].competences.insert(Competence::Pouvoir, 5);
                        p.groupe[MAGE].sorts = t.sorts.iter().chain(&p.grimoire).map(|s| s.id.clone()).collect();
                        p.groupe[MAGE].sorts_en_plus = 20;
                        p.groupe.iter_mut().filter(|h| h.etat != Etat::Parti).for_each(|h| { if p.combat.is_none() { h.etat = Etat::Debout; h.pv = h.pv.max(h.pv_max() * 2 / 3); h.energie = h.energie_max(); } });
                        if p.sac.len() < 8 {
                            for o in &t.objets_magiques {
                                n += 1;
                                p.sac.push(ObjetMagique { connu: de.pourcent(50), ..objet(&t, &o.id, 10_000 + n) });
                            }
                        }
                        p.or = 800;
                    }
                    if p.perdue { continue; }
                    let v = serde_json::json!({ "magie": p.vue_magie() });
                    let mut gestes: Vec<serde_json::Value> = vec![];
                    let m = &v["magie"];
                    for g in m["magiciens"].as_array().unwrap().iter().filter(|g| g["peut_agir"] == true) {
                        for s in g["sorts"].as_array().unwrap() {
                            for c in s["cibles"].as_array().unwrap() {
                                gestes.push(serde_json::json!({ "geste": "lancer", "personnage": g["numero"], "sort": s["id"], "vise": c["vise"] }));
                            }
                        }
                    }
                    let lanceable = gestes.len();
                    for o in m["sac"].as_array().unwrap().iter().chain(m["portes"].as_array().unwrap()) {
                        for u in o["usages_possibles"].as_array().unwrap() {
                            let vise = u["cibles"].as_array().unwrap().first().map_or(serde_json::json!({ "type": "rien" }), |c| c["vise"].clone());
                            gestes.push(serde_json::json!({ "geste": "utiliser", "personnage": u["personnage"], "objet": o["n"], "vise": vise }));
                        }
                        for (cle, geste) in [("savants", "etudier"), ("eleves", "recopier"), ("verseurs", "verser")] {
                            gestes.extend(o[cle].as_array().unwrap().iter().map(|q| serde_json::json!({ "geste": geste, "personnage": q["personnage"], "objet": o["n"] })));
                        }
                        for (cle, geste) in [("expertise", "expertiser"), ("recharge_prix", "recharger")] {
                            if o[cle].as_i64().is_some_and(|x| x <= i64::from(p.or)) {
                                gestes.push(serde_json::json!({ "geste": geste, "objet": o["n"] }));
                            }
                        }
                        if o["porteur"].is_null() && o["se_porte"] == true && p.combat.is_none() && p.menace.is_none() {
                            let qui = de.index(3);
                            let g: GesteMagie = serde_json::from_value(serde_json::json!({ "geste": "equiper", "personnage": qui, "objet": o["n"] })).unwrap();
                            if de.pourcent(10) { p.clone().agir(Action::Magie { faire: g.clone() }).ok().map(|()| p.agir(Action::Magie { faire: g })); }
                        }
                    }
                    // Ce qui a été équipé entre-temps a pu changer les chances : on relit ce qui sert ici.
                    let a = if !gestes.is_empty() && de.pourcent(55) {
                        let k = if lanceable > 0 && de.pourcent(75) { de.index(lanceable) } else { de.index(gestes.len()) };
                        let faire: GesteMagie = serde_json::from_value(gestes[k].clone()).unwrap();
                        if let GesteMagie::Lancer { sort, .. } = &faire {
                            *vus.entry(sort.clone()).or_default() += 1;
                        } else {
                            *vus.entry(gestes[k]["geste"].as_str().unwrap().into()).or_default() += 1;
                        }
                        Action::Magie { faire }
                    } else {
                        let c: Vec<Choix> = p.choix().into_iter().filter(|c| !matches!(c.action, Action::Separer { .. })).collect();
                        de.choisir(&c).action.clone()
                    };
                    let avant = p.derniere;
                    if let Err(e) = p.agir(a.clone()) {
                        // Ranger ou équiper juste avant peut avoir retiré l'énergie ou l'objet.
                        assert!(matches!(a, Action::Magie { .. }), "{a:?} : {e}");
                        *vus.entry(format!("refus : {e}")).or_default() += 1;
                        continue;
                    }
                    assert!(p.derniere > avant || !matches!(a, Action::Magie { .. }), "{a:?} ne dit rien");
                    for h in &p.groupe {
                        assert!(h.pv >= 0 && h.pv <= h.pv_max() && h.energie >= 0 && h.energie <= h.energie_max(), "{a:?} : {} {}/{} {}/{}", h.nom, h.pv, h.pv_max(), h.energie, h.energie_max());
                        assert!(h.porte.len() <= 5);
                    }
                    p.nouvelles.clear();
                    if tour % 100 == 0 {
                        let q: Partie = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
                        assert_eq!(q, p);
                    }
                }
                vus
            })
        })
        .collect();
    let mut tous: BTreeMap<String, u32> = BTreeMap::new();
    for f in fils {
        for (k, n) in f.join().unwrap() {
            *tous.entry(k).or_default() += n;
        }
    }
    println!("{tous:?}");
    let t = Theme::integres().remove(0);
    let manquent: Vec<&str> = t.sorts.iter().map(|s| s.id.as_str()).chain(["invente-1", "invente-2", "invente-3", "invente-4", "invente-5", "invente-6", "invente-7", "invente-8", "utiliser", "etudier", "recopier", "verser"]).filter(|k| !tous.contains_key(*k) && !["serrure-docile", "souffle-de-vie", "mur-de-ronces"].contains(k)).collect();
    assert!(manquent.is_empty(), "jamais lancés : {manquent:?}");
    assert!(tous.iter().filter(|x| x.0.starts_with("refus")).map(|x| x.1).sum::<u32>() < 20);
}

/// L'écran se redessine à chaque action : la magie ne doit pas le ralentir.
#[test]
fn un_ecran_rapide() {
    let mut p = partie(3, &[]);
    let t = p.theme();
    p.groupe[MAGE].competences.insert(Competence::Pouvoir, 5);
    p.groupe[MAGE].sorts = t.sorts.iter().map(|s| s.id.clone()).collect();
    p.sac = t.objets_magiques.iter().enumerate().map(|(i, o)| objet(&t, &o.id, i as u32 + 1)).collect();
    let d = std::time::Instant::now();
    (0..10).for_each(|_| { vue(&p); });
    let tout = d.elapsed() / 10;
    let d = std::time::Instant::now();
    (0..10).for_each(|_| { p.vue_magie(); });
    println!("vue : {tout:?}, dont magie : {:?}", d.elapsed() / 10);
    assert!(tout.as_millis() < 300);
}

#[test]
fn voir_et_ouvrir_dans_un_donjon() {
    use questarium_noyau::donjon::EtatPassage;
    let mut p = partie(3, &[]);
    let t = p.theme();
    p.groupe[MAGE].competences.insert(Competence::Pouvoir, 5);
    p.groupe[MAGE].sorts = t.sorts.iter().map(|s| s.id.clone()).collect();
    p.groupe[MAGE].energie = 19;
    let (d, s) = p.monde.donjons.iter().enumerate().find_map(|(i, d)| Some((i, d.passages.iter().find(|x| x.etat == EtatPassage::Verrouille)?.a))).expect("une porte fermée");
    p.lieu = p.monde.lieu_du_donjon(d);
    p.donjon = Some(DansDonjon { donjon: d, salle: s, precedente: s });
    let q = jusqu_a(&p, &lancer("serrure-docile", Vise::Rien), Issue::Reussite);
    assert!(q.nouvelles.iter().any(|e| e.texte.contains("est ouvert")));
    let vues = |p: &Partie| vue(p)["donjon"]["salles"].as_array().unwrap().len();
    let q = jusqu_a(&p, &lancer("oeil-lointain", Vise::Rien), Issue::Reussite);
    assert!(vues(&q) == q.monde.donjons[d].salles.len() && vues(&p) < vues(&q));
    assert!(q.monde.donjons[d].passages.iter().all(|x| x.etat != EtatPassage::Secret));
}

/// Les sorts écrits librement : l'IA les voit dans la liste, ou les traduit en effets.
#[test]
fn des_sorts_ecrits_librement() {
    use questarium_noyau::ia::{demande_action, lire_action};
    let p = partie(3, &[]);
    let m = demande_action(&p, &[], "je fais jaillir une source", 60000);
    let texte = m.iter().map(|m| m.contenu.as_str()).collect::<String>();
    assert!(texte.contains("Types d'effets magiques") && texte.contains("- blesser (force 1 à 5)"));
    assert!(!texte.contains("{familles}") && !texte.contains("\"\""), "{texte}");
    let (k, (q, s)) = p.sorts_offerts().into_iter().enumerate().next().expect("un sort au moins");
    let n = p.choix().len() + k + 1;
    assert!(texte.contains(&format!("{n}. Lancer le sort « {} »", s.nom)));
    let lire = |r: &str| lire_action(&p, r, "texte");
    let Some(Action::Magie { faire: GesteMagie::Lancer { personnage, sort, .. } }) = lire(&format!("{{\"choix\":{n}}}")) else { panic!() };
    assert_eq!((personnage, sort), (q, s.id.clone()));
    // Un nom connu vaut un numéro.
    assert!(matches!(lire(&format!("{{\"choix\":0,\"sort\":{{\"nom\":\"{}\"}}}}", s.nom.to_uppercase())), Some(Action::Magie { faire: GesteMagie::Lancer { .. } })));
    // Un sort inventé, avec des mots approximatifs.
    let r = r#"Voici : {"choix":0,"personnage":"","cible":"","sort":{"nom":"Peau d'écorce","effets":[{"type":"améliorer","sur":"defense","force":"8","cible":"groupe","minutes":120},{"type":"soigner","force":"petite","cible":"groupe"},{"type":"inconnu"}]}}"#;
    let Some(Action::Magie { faire: GesteMagie::Inventer { sort, personnage, .. } }) = lire(r) else { panic!() };
    assert_eq!(sort.effets.len(), 2);
    assert_eq!((sort.effets[0].force, sort.effets[1].force), (8, 1));
    let mut q = p.clone();
    q.agir_en_disant(lire(r).unwrap(), "Que nos peaux deviennent écorce !").unwrap();
    assert!(q.groupe[personnage].energie < p.groupe[personnage].energie);
    // Sans magicien, rien de tout cela ; et une action ordinaire reste ordinaire.
    assert!(matches!(lire(r#"{"choix":0,"competence":"perception","epreuve":"facile","reussite":[]}"#), Some(Action::Libre { .. })));
    let mut sans = p.clone();
    sans.groupe.iter_mut().for_each(|h| { h.competences.remove(&Competence::Pouvoir); });
    assert!(!demande_action(&sans, &[], "x", 60000).iter().any(|m| m.contenu.contains("Types d'effets magiques")));
    assert!(!matches!(lire_action(&sans, r, "texte"), Some(Action::Magie { .. })));
}

/// Un objet porte le nom qu'on lui donne, sa fiche le suit, et le conteur le connaît.
#[test]
fn nommer_un_objet() {
    let mut p = partie(4, &[]);
    let t = p.theme();
    let mut o = t.objets_magiques[0].clone();
    (o.n, o.connu) = (900, false);
    p.sac.push(o);
    let nommer = |nom: &str| Action::Magie { faire: GesteMagie::Nommer { objet: 900, nom: nom.into(), description: "Une lame trouvée sous la neige.".into() } };
    assert!(p.agir(nommer("Hiver")).is_err(), "on ne nomme pas ce que l'on ne connaît pas");
    p.sac.iter_mut().for_each(|o| o.connu = true);
    assert!(p.agir(nommer("  ")).is_err());
    p.agir(nommer("Hiver")).unwrap();
    assert_eq!(p.sac.iter().find(|o| o.n == 900).unwrap().nom, "Hiver");
    let s = questarium_noyau::ia::situation(&p, &[], u64::MAX, 6000, true);
    assert!(format!("{}{}", s.monde, s.ici).contains("Hiver"));
}

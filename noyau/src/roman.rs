//! La partie écrite comme un roman de Graphiarium, dans le dossier même de la partie.
//!
//! Un chapitre par jour, une scène par lieu, une fiche par personnage, lieu et quête.
//! Le joueur peut tout retoucher, ici ou dans Graphiarium : `partie/roman.json` retient
//! ce que le programme a écrit, et ce qui a été changé à la main n'est plus jamais
//! remplacé. La suite de l'histoire s'ajoute alors à la fin de la scène.
use crate::monde::EtatQuete;
use crate::partie::{Entree, GenreEntree, Partie};
use crate::personnage::Etat;
use crate::recit;
use crate::Resultat;
use atelier_noyau as graphiarium;
use graphiarium::Document;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

const SUIVI: &str = "partie/roman.json";

/// Ce que le programme a écrit dans le roman.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Suivi {
    /// Jour → chapitre.
    #[serde(default)]
    chapitres: BTreeMap<i64, String>,
    /// Première entrée de la scène → scène.
    #[serde(default)]
    scenes: BTreeMap<u64, SceneSuivie>,
    /// « lieu:3 » → fiche.
    #[serde(default)]
    fiches: BTreeMap<String, FicheSuivie>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct SceneSuivie {
    chemin: String,
    /// Dernière entrée du journal écrite dans cette scène.
    jusque: u64,
    /// Empreinte du fichier tel que le programme l'a écrit.
    empreinte: String,
    /// Le joueur l'a retouchée : on ne fait plus qu'y ajouter la suite.
    #[serde(default)]
    retouchee: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct FicheSuivie {
    chemin: String,
    /// Dernières valeurs écrites par le programme.
    champs: Map<String, Value>,
}

fn empreinte(texte: &str) -> String {
    Sha256::digest(texte.as_bytes()).iter().take(12).map(|o| format!("{o:02x}")).collect()
}

/// Modèles de fiches de Questarium, posés dans le dossier commun puis dans chaque partie.
pub fn modeles() -> Vec<(&'static str, Value)> {
    let texte = |titre: &str| json!({ "type": "string", "title": titre });
    let long = |titre: &str| json!({ "type": "string", "format": "textarea", "title": titre });
    let image = |titre: &str| json!({ "type": "string", "format": "image", "title": titre });
    let lien = |titre: &str, vers: &str| json!({ "type": "string", "format": "fiche", "x-type-fiche": vers, "title": titre });
    vec![
        (
            "personnages",
            json!({
                "title": "Personnages", "titleSingular": "Personnage", "type": "object",
                "properties": {
                    "nom": texte("Nom"), "portrait": image("Portrait"),
                    "role": { "type": "string", "title": "Rôle", "enum": ["Protagoniste", "Antagoniste", "Secondaire", "Figurant"] },
                    "metier": texte("Métier"), "caractere": texte("Caractère"),
                    "apparence": { "type": "string", "format": "textarea", "title": "Apparence", "description": "L'IA s'en sert pour raconter et pour dessiner" },
                    "voix": texte("Façon de parler"), "but": long("Ce qu'il veut"), "souvenirs": long("Ce qu'il retient"),
                    "lieu": lien("Lieu principal", "lieux"), "etat": texte("État")
                },
                "x-ordre": ["nom", "portrait", "role", "metier", "caractere", "apparence", "voix", "but", "souvenirs", "lieu", "etat"]
            }),
        ),
        (
            "lieux",
            json!({
                "title": "Lieux", "titleSingular": "Lieu", "type": "object",
                "properties": { "nom": texte("Nom"), "image": image("Image"), "sorte": texte("Sorte"), "contree": texte("Contrée"), "description": long("Description") },
                "x-ordre": ["nom", "image", "sorte", "contree", "description"]
            }),
        ),
        (
            "quetes",
            json!({
                "title": "Quêtes", "titleSingular": "Quête", "type": "object",
                "properties": {
                    "nom": texte("Nom"), "etat": texte("État"), "donneur": lien("Confiée par", "personnages"),
                    "lieu": lien("Lieu", "lieux"), "description": long("Description")
                },
                "x-ordre": ["nom", "etat", "donneur", "lieu", "description"]
            }),
        ),
    ]
}

/// Pose les modèles de Questarium dans un dossier, sans toucher à ceux qui y sont déjà.
/// Le modèle « quetes » n'est ajouté qu'à un dossier neuf : le joueur a pu le supprimer.
pub fn poser_modeles(dossier: &Path) -> Resultat<()> {
    fs::create_dir_all(dossier)?;
    let deja = fs::read_dir(dossier)?.filter_map(Result::ok).any(|e| e.file_name().to_string_lossy().ends_with(".schema.json"));
    if !deja {
        for (id, m) in modeles() {
            crate::sauvegarde::ecrire_atomique(&dossier.join(format!("{id}.schema.json")), serde_json::to_string_pretty(&m)?.as_bytes())?;
        }
    }
    Ok(())
}

/// Fait du dossier de la partie un roman, avec les modèles de fiches du dossier commun.
pub fn preparer(dossier: &Path, titre: &str) -> Resultat<()> {
    let projet = dossier.join("projet.json");
    if projet.exists() {
        return Ok(());
    }
    for d in ["manuscrit", "fiches", "modeles", "medias"] {
        fs::create_dir_all(dossier.join(d))?;
    }
    let modeles = dossier.join("modeles");
    if let Some(communs) = dossier.parent().map(|r| r.join("_modeles")).filter(|d| d.is_dir()) {
        for f in fs::read_dir(communs)?.filter_map(Result::ok) {
            let nom = f.file_name().to_string_lossy().into_owned();
            if (nom.ends_with(".schema.json") || nom == "relations.json") && !modeles.join(&nom).exists() {
                fs::copy(f.path(), modeles.join(nom))?;
            }
        }
    }
    poser_modeles(&modeles)?;
    // Chapitre > Scène : la structure ne dépend pas des réglages de Graphiarium.
    let infos = json!({ "titre": titre, "langue": "fr", "format": graphiarium::VERSION_FORMAT, "niveaux": [] });
    crate::sauvegarde::ecrire_atomique(&projet, serde_json::to_string_pretty(&infos)?.as_bytes())
}

pub fn titre(dossier: &Path) -> Option<String> {
    let v: Value = serde_json::from_slice(&fs::read(dossier.join("projet.json")).ok()?).ok()?;
    v["titre"].as_str().map(str::trim).filter(|t| !t.is_empty()).map(String::from)
}

pub fn renommer(dossier: &Path, titre: &str) -> Resultat<()> {
    let f = dossier.join("projet.json");
    let mut v: Value = serde_json::from_slice(&fs::read(&f)?)?;
    v["titre"] = titre.trim().into();
    crate::sauvegarde::ecrire_atomique(&f, serde_json::to_string_pretty(&v)?.as_bytes())
}

// ------------------------------------------------------------------ scènes

struct Scene<'a> {
    jour: i64,
    lieu: Option<usize>,
    entrees: Vec<&'a Entree>,
}

/// Une scène tant qu'on reste au même endroit le même jour.
fn decouper(journal: &[Entree]) -> Vec<Scene<'_>> {
    let mut v: Vec<Scene> = vec![];
    for e in journal {
        let jour = e.minutes / (24 * 60) + 1;
        match v.last_mut() {
            Some(s) if s.jour == jour && s.lieu == e.lieu => s.entrees.push(e),
            _ => v.push(Scene { jour, lieu: e.lieu, entrees: vec![e] }),
        }
    }
    v
}

/// Ce que chaque conte remplace : première entrée → numéro du dernier conte écrit pour elle.
fn contes(journal: &[Entree]) -> BTreeMap<u64, u64> {
    journal.iter().filter(|e| e.genre == GenreEntree::Conte).filter_map(|e| Some((e.depuis?, e.n))).collect()
}

fn proteger(s: &str) -> String {
    s.replace('\\', "\\\\").replace('*', "\\*").replace('_', "\\_")
}

/// Le texte du roman pour ces entrées : ni dés, ni points, ni phrases déjà racontées par l'IA.
fn ecrire(entrees: &[&Entree], contes: &BTreeMap<u64, u64>, fiche_lieu: &str) -> String {
    let mut v: Vec<String> = vec![];
    let raconte = |n: u64| contes.range(..=n).next_back().is_some_and(|(_, fin)| n < *fin);
    for e in entrees {
        let texte = e.texte.trim();
        match e.genre {
            GenreEntree::Info => {}
            GenreEntree::Image => {
                if let Some(i) = &e.image {
                    v.push(format!("![{}]({i}){{fiche={fiche_lieu}}}", texte.replace(['[', ']', '\n'], " ")));
                }
            }
            GenreEntree::Action => v.extend(texte.lines().map(str::trim).filter(|l| !l.is_empty()).map(|l| format!("*{}*", proteger(l)))),
            GenreEntree::Conte => {
                if e.depuis.is_none_or(|d| contes.get(&d) == Some(&e.n)) {
                    v.extend(texte.lines().map(str::trim).filter(|l| !l.is_empty()).map(proteger));
                }
            }
            GenreEntree::Recit | GenreEntree::Combat => {
                if !texte.is_empty() && !raconte(e.n) && !texte.strip_prefix("Tour ").is_some_and(|r| r.parse::<u32>().is_ok()) {
                    v.push(proteger(texte));
                }
            }
        }
    }
    v.join("\n\n")
}

// ------------------------------------------------------------------ fiches

fn cle(genre: &str, i: usize) -> String {
    format!("{genre}:{i}")
}

/// Champs d'une fiche tenus par le programme. Les liens désignent d'autres fiches par leur clé.
struct Voulue {
    cle: String,
    genre: &'static str,
    champs: Map<String, Value>,
    liens: Vec<(&'static str, String)>,
    relations: Vec<(String, &'static str)>,
}

fn fiches_voulues(p: &Partie) -> Vec<Voulue> {
    let texte = |paires: &[(&str, &str)]| -> Map<String, Value> { paires.iter().filter(|(_, v)| !v.trim().is_empty()).map(|(k, v)| (k.to_string(), Value::String(v.trim().into()))).collect() };
    let mut v = vec![];
    for (i, l) in p.monde.lieux.iter().enumerate().filter(|(_, l)| l.connu) {
        v.push(Voulue {
            cle: cle("lieu", i),
            genre: "lieux",
            champs: texte(&[("nom", &l.nom), ("image", &l.image), ("sorte", &l.sorte), ("contree", &p.monde.contrees[l.contree]), ("description", if l.visite { &l.description } else { "" })]),
            liens: vec![],
            relations: vec![],
        });
    }
    for (i, h) in p.groupe.iter().enumerate() {
        let etat = match h.etat {
            Etat::Mort => "Mort",
            _ => "",
        };
        v.push(Voulue {
            cle: cle("heros", i),
            genre: "personnages",
            champs: texte(&[("nom", &h.nom), ("portrait", &h.portrait), ("role", "Protagoniste"), ("metier", &h.archetype), ("apparence", &h.description), ("etat", etat)]),
            liens: vec![],
            relations: (0..i).map(|j| (cle("heros", j), "ami de")).collect(),
        });
    }
    let donneur = |h: usize| p.monde.quetes.iter().any(|q| q.donneur == h && q.etat != EtatQuete::Cachee);
    for (i, h) in p.monde.habitants.iter().enumerate().filter(|(i, h)| (h.rencontre || donneur(*i)) && p.monde.lieux[h.lieu].connu) {
        let etat = if h.mort { "Mort".into() } else { format!("{} envers le groupe", recit::attitude(h.attitude)) };
        v.push(Voulue {
            cle: cle("habitant", i),
            genre: "personnages",
            champs: texte(&[
                ("nom", &h.nom),
                ("portrait", &h.portrait),
                ("role", "Secondaire"),
                ("metier", &h.metier),
                ("caractere", &h.temperament),
                ("apparence", &h.apparence),
                ("voix", &h.voix),
                ("but", &h.but),
                ("souvenirs", &h.memoire.join("\n")),
                ("etat", &etat),
            ]),
            liens: vec![("lieu", cle("lieu", h.lieu))],
            relations: vec![],
        });
    }
    for (i, q) in p.monde.quetes.iter().enumerate().filter(|(_, q)| q.etat != EtatQuete::Cachee) {
        let etat = match q.etat {
            EtatQuete::Cachee | EtatQuete::Proposee => "Proposée",
            EtatQuete::Acceptee => "En cours",
            EtatQuete::Accomplie => "Accomplie",
            EtatQuete::Rendue => "Terminée",
            EtatQuete::Perdue => "Perdue",
        };
        v.push(Voulue {
            cle: cle("quete", i),
            genre: "quetes",
            champs: texte(&[("nom", &q.titre), ("etat", etat), ("description", &q.texte)]),
            liens: vec![("donneur", cle("habitant", q.donneur)), ("lieu", cle("lieu", p.monde.lieu_du_donjon(q.donjon)))],
            relations: vec![],
        });
    }
    v
}

impl Suivi {
    pub fn lire(dossier: &Path) -> Suivi {
        fs::read(dossier.join(SUIVI)).ok().and_then(|t| serde_json::from_slice(&t).ok()).unwrap_or_default()
    }

    /// Met le roman à jour avec tout ce qui vient d'arriver.
    pub fn mettre_a_jour(&mut self, dossier: &Path, p: &Partie, journal: &[Entree]) -> Resultat<()> {
        let avant = serde_json::to_vec(self)?;
        self.fiches(dossier, p)?;
        self.scenes(dossier, p, journal)?;
        if serde_json::to_vec(self)? != avant {
            crate::sauvegarde::ecrire_atomique(&dossier.join(SUIVI), &serde_json::to_vec_pretty(self)?)?;
        }
        Ok(())
    }

    fn fiches(&mut self, dossier: &Path, p: &Partie) -> Resultat<()> {
        let voulues = fiches_voulues(p);
        for f in &voulues {
            if !self.fiches.contains_key(&f.cle) {
                let chemin = graphiarium::creer_fiche(dossier, f.genre, f.champs["nom"].as_str().unwrap_or("Sans nom"))?;
                self.fiches.insert(f.cle.clone(), FicheSuivie { chemin, champs: Map::new() });
            }
        }
        for f in voulues {
            let chemin = |c: &String| self.fiches.get(c).map(|x| x.chemin.clone());
            let mut champs = f.champs;
            for (k, c) in &f.liens {
                if let Some(x) = chemin(c) {
                    champs.insert(k.to_string(), x.into());
                }
            }
            let relations: Vec<Value> = f.relations.iter().filter_map(|(c, t)| Some(json!({ "fiche": chemin(c)?, "type": t }))).collect();
            if !relations.is_empty() {
                champs.insert("relations".into(), relations.into());
            }
            let suivie = self.fiches.get_mut(&f.cle).unwrap();
            // Une fiche supprimée par le joueur n'est pas recréée.
            if suivie.champs == champs || !dossier.join(&suivie.chemin).exists() {
                continue;
            }
            let mut doc = graphiarium::lire_document(dossier, &suivie.chemin)?;
            for (k, v) in &champs {
                // Un champ corrigé à la main reste comme le joueur l'a voulu.
                let libre = k == "nom" && suivie.champs.is_empty();
                if libre || doc.meta.get(k).is_none_or(vide) || doc.meta.get(k) == suivie.champs.get(k) {
                    doc.meta.insert(k.clone(), v.clone());
                }
            }
            for k in suivie.champs.keys().filter(|k| !champs.contains_key(*k)) {
                if doc.meta.get(k) == suivie.champs.get(k) {
                    doc.meta.shift_remove(k);
                }
            }
            graphiarium::ecrire_document(dossier, &suivie.chemin, &doc)?;
            suivie.champs = champs;
        }
        Ok(())
    }

    /// Ce que le joueur a corrigé dans les fiches entre dans la partie : l'IA en tiendra compte.
    /// Renvoie vrai si quelque chose a changé.
    pub fn relire_fiches(&mut self, dossier: &Path, p: &mut Partie) -> Resultat<bool> {
        let mut change = false;
        for (cle, suivie) in &mut self.fiches {
            let Ok(doc) = graphiarium::lire_document(dossier, &suivie.chemin) else { continue };
            let (genre, i) = cle.split_once(':').unwrap_or_default();
            let i: usize = i.parse().unwrap_or(usize::MAX);
            // Un héros peut changer de nom, tant que deux héros ne portent pas le même.
            if genre == "heros" && i < p.groupe.len() && p.combat.is_none() {
                let nom: String = doc.meta.get("nom").and_then(Value::as_str).unwrap_or_default().trim().chars().take(40).collect();
                if !nom.is_empty() && p.groupe.iter().all(|h| h.nom != nom) {
                    suivie.champs.insert("nom".into(), nom.clone().into());
                    p.groupe[i].nom = nom;
                    change = true;
                }
            }
            let champs: Vec<(&str, &mut String)> = match genre {
                "lieu" => match p.monde.lieux.get_mut(i) {
                    Some(l) => vec![("description", &mut l.description), ("image", &mut l.image)],
                    None => continue,
                },
                "heros" => match p.groupe.get_mut(i) {
                    Some(h) => vec![("apparence", &mut h.description), ("portrait", &mut h.portrait)],
                    None => continue,
                },
                "habitant" => match p.monde.habitants.get_mut(i) {
                    Some(h) => vec![("apparence", &mut h.apparence), ("voix", &mut h.voix), ("but", &mut h.but), ("caractere", &mut h.temperament), ("portrait", &mut h.portrait)],
                    None => continue,
                },
                _ => continue,
            };
            for (k, valeur) in champs {
                let lu = doc.meta.get(k).and_then(Value::as_str).unwrap_or_default().trim();
                let ecrit = suivie.champs.get(k).and_then(Value::as_str).unwrap_or_default();
                // Seule une vraie correction compte ; un lieu pas encore visité n'a pas sa description.
                if lu != ecrit && lu != *valeur && !(lu.is_empty() && k != "portrait" && k != "image") {
                    *valeur = lu.chars().take(2000).collect();
                    suivie.champs.insert(k.into(), lu.into());
                    change = true;
                }
            }
        }
        Ok(change)
    }

    fn scenes(&mut self, dossier: &Path, p: &Partie, journal: &[Entree]) -> Resultat<()> {
        let contes = contes(journal);
        // Après un retour en arrière, les scènes de l'avenir abandonné disparaissent,
        // sauf si le joueur les a retouchées.
        let derniere = journal.last().map_or(0, |e| e.n);
        for s in self.scenes.split_off(&(derniere + 1)).into_values() {
            let f = dossier.join(&s.chemin);
            if !s.retouchee && fs::read_to_string(&f).is_ok_and(|t| empreinte(&t) == s.empreinte) {
                fs::remove_file(&f)?;
            }
        }
        self.scenes.values_mut().for_each(|s| s.jusque = s.jusque.min(derniere));
        let vides: Vec<i64> = self.chapitres.iter().filter(|(_, c)| fs::read_dir(dossier.join(c)).is_ok_and(|d| d.filter_map(Result::ok).all(|e| e.file_name() == "_chapitre.md"))).map(|x| *x.0).collect();
        let dernier_jour = journal.last().map_or(0, |e| e.minutes / (24 * 60) + 1);
        for j in vides.into_iter().filter(|j| *j > dernier_jour) {
            let c = self.chapitres.remove(&j).unwrap();
            fs::remove_dir_all(dossier.join(c))?;
        }

        for s in decouper(journal) {
            let debut = s.entrees[0].n;
            let fin = s.entrees.last().unwrap().n;
            let fiche_lieu = s.lieu.and_then(|l| self.fiches.get(&cle("lieu", l))).map(|f| f.chemin.clone()).unwrap_or_default();
            let suivie = self.scenes.get(&debut).cloned();
            let texte = ecrire(&s.entrees, &contes, &fiche_lieu);
            if texte.is_empty() && suivie.is_none() {
                continue;
            }
            let titre = s.lieu.and_then(|l| p.monde.lieux.get(l)).map_or_else(|| format!("Jour {}", s.jour), |l| l.nom.clone());
            let mut meta = Map::new();
            meta.insert("titre".into(), titre.clone().into());
            meta.insert("statut".into(), "Premier jet".into());
            meta.insert("jour".into(), format!("Jour {}", s.jour).into());
            let fiches: Vec<Value> = self.fiches_citees(p, &texte, s.lieu).into_iter().map(Value::from).collect();
            if !fiches.is_empty() {
                meta.insert("fiches".into(), fiches.into());
            }
            let complet = graphiarium::formater_document(&Document { meta, corps: texte })?;
            if let Some(mut x) = suivie {
                let f = dossier.join(&x.chemin);
                if !x.retouchee && empreinte(&complet) == x.empreinte {
                    if x.jusque != fin {
                        self.scenes.get_mut(&debut).unwrap().jusque = fin;
                    }
                    continue;
                }
                if x.jusque >= fin && x.retouchee {
                    continue;
                }
                match fs::read_to_string(&f) {
                    Ok(t) if !x.retouchee && empreinte(&t) == x.empreinte => {
                        crate::sauvegarde::ecrire_atomique(&f, complet.as_bytes())?;
                        x.empreinte = empreinte(&complet);
                    }
                    Ok(_) => {
                        // Retouchée : la suite s'ajoute à la fin.
                        x.retouchee = true;
                        let suite = ecrire(&s.entrees.iter().copied().filter(|e| e.n > x.jusque).collect::<Vec<_>>(), &contes, &fiche_lieu);
                        if !suite.is_empty() {
                            let mut doc = graphiarium::lire_document(dossier, &x.chemin)?;
                            doc.corps = format!("{}\n\n{suite}", doc.corps.trim_end());
                            graphiarium::ecrire_document(dossier, &x.chemin, &doc)?;
                        }
                    }
                    Err(_) => {
                        // Déplacée ou supprimée : on n'y touche plus, la suite va dans une nouvelle scène.
                        let suite = ecrire(&s.entrees.iter().copied().filter(|e| e.n > x.jusque).collect::<Vec<_>>(), &contes, &fiche_lieu);
                        x.retouchee = true;
                        if !suite.is_empty() {
                            x.chemin = self.nouvelle_scene(dossier, s.jour, &titre)?;
                            let mut doc = graphiarium::lire_document(dossier, &x.chemin)?;
                            doc.corps = suite;
                            graphiarium::ecrire_document(dossier, &x.chemin, &doc)?;
                        }
                    }
                }
                x.jusque = fin;
                self.scenes.insert(debut, x);
            } else {
                let chemin = self.nouvelle_scene(dossier, s.jour, &titre)?;
                crate::sauvegarde::ecrire_atomique(&dossier.join(&chemin), complet.as_bytes())?;
                self.scenes.insert(debut, SceneSuivie { chemin, jusque: fin, empreinte: empreinte(&complet), retouchee: false });
            }
        }
        Ok(())
    }

    fn nouvelle_scene(&mut self, dossier: &Path, jour: i64, titre: &str) -> Resultat<String> {
        let chapitre = match self.chapitres.get(&jour).filter(|c| dossier.join(c).is_dir()) {
            Some(c) => c.clone(),
            None => {
                let c = graphiarium::creer_chapitre(dossier, &format!("Jour {jour}"))?;
                self.chapitres.insert(jour, c.clone());
                c
            }
        };
        Ok(graphiarium::creer_scene(dossier, &chapitre, titre)?)
    }

    fn fiches_citees(&self, p: &Partie, texte: &str, lieu: Option<usize>) -> Vec<String> {
        let mut cles: Vec<String> = lieu.map(|l| cle("lieu", l)).into_iter().collect();
        cles.extend((0..p.groupe.len()).filter(|i| texte.contains(&p.groupe[*i].nom)).map(|i| cle("heros", i)));
        cles.extend((0..p.monde.habitants.len()).filter(|i| texte.contains(&p.monde.habitants[*i].nom)).map(|i| cle("habitant", i)));
        cles.iter().filter_map(|c| self.fiches.get(c)).map(|f| f.chemin.clone()).collect()
    }

    /// Fiche d'un sujet, pour l'ouvrir depuis le jeu.
    pub fn fiche(&self, cle: &str) -> Option<&str> {
        self.fiches.get(cle).map(|f| f.chemin.as_str())
    }
}

fn vide(v: &Value) -> bool {
    v.is_null() || v.as_str().is_some_and(|s| s.trim().is_empty())
}

//! La partie écrite comme un roman de Graphiarium, dans le dossier même de la partie.
//!
//! Un seul manuscrit, en livres, chapitres et scènes : une scène par lieu traversé, un
//! chapitre jusqu'à la fin d'une quête, un livre jusqu'à la dernière quête ; une fiche par personnage, lieu et quête.
//! Le joueur peut tout retoucher, ici ou dans Graphiarium : `partie/roman.json` retient
//! ce que le programme a écrit, et ce qui a été changé à la main n'est plus jamais
//! remplacé. La suite de l'histoire s'ajoute alors à la fin de la scène.
use crate::monde::EtatQuete;
use crate::partie::{Entree, GenreEntree, Partie};
use crate::monde::Habitant;
use crate::personnage::{Etat, Genre};
use crate::race::{Dons, Race, trouver_race};
use crate::recit;
use crate::regles::{Carac, Competence, NIVEAU_MAX};
use crate::theme::Theme;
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
/// Modèles complétés une fois par la 0.4, puis par la 0.5 : ce que le joueur enlève ensuite ne revient pas.
const MODELES: u32 = 3;

/// Ce que le programme a écrit dans le roman.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Suivi {
    /// Numéros des livres et des chapitres de la partie → leur dossier dans le manuscrit.
    #[serde(default)]
    livres: BTreeMap<usize, Dossier>,
    #[serde(default)]
    chapitres: BTreeMap<usize, Dossier>,
    /// Première entrée de la scène → scène.
    #[serde(default)]
    scenes: BTreeMap<u64, SceneSuivie>,
    /// « lieu:3 » → fiche.
    #[serde(default)]
    fiches: BTreeMap<String, FicheSuivie>,
    /// Version des modèles de fiches déjà proposée à cette partie.
    #[serde(default)]
    modeles: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Dossier {
    chemin: String,
    /// Dernier titre écrit par le programme.
    titre: String,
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
    /// Fiche écrite par le joueur, qui a fait naître un habitant.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    du_joueur: bool,
    /// Fiche d'un habitant recruté : elle le suit dans le groupe, puis redevient la sienne.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    habitant: Option<usize>,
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
    let mut v = vec![
        (
            "personnages",
            json!({
                "title": "Personnages", "titleSingular": "Personnage", "type": "object",
                "properties": {
                    "nom": texte("Nom"), "portrait": image("Portrait"),
                    "genre": { "type": "string", "title": "Genre", "enum": Genre::TOUS.map(Genre::nom), "description": "Pour les accords dans le récit et pour le portrait" },
                    "race": lien("Race", "races"),
                    "role": { "type": "string", "title": "Rôle", "enum": ["Protagoniste", "Antagoniste", "Secondaire", "Figurant"] },
                    "metier": texte("Métier ou archétype"), "caractere": texte("Caractère"),
                    "apparence": { "type": "string", "format": "textarea", "title": "Apparence", "description": "L'IA s'en sert pour raconter et pour dessiner" },
                    "voix": texte("Façon de parler"), "but": long("Ce qu'il veut"), "souvenirs": long("Ce qu'il retient"), "renseignements": long("Ce qu'il vous a appris"),
                    "lieu": lien("Lieu principal", "lieux"), "etat": texte("État")
                },
                "x-ordre": ["nom", "portrait", "genre", "race", "role", "metier", "caractere", "apparence", "voix", "but", "souvenirs", "renseignements", "lieu", "etat"]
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
        (
            "objets",
            json!({
                "title": "Objets", "titleSingular": "Objet", "type": "object",
                "properties": {
                    "nom": texte("Nom"), "image": image("Image"), "sorte": texte("Sorte"),
                    "description": { "type": "string", "format": "textarea", "title": "Description", "description": "L'IA s'en sert pour dessiner l'objet" },
                    "usage": long("Usage ou pouvoir"), "histoire": long("Histoire"),
                    "possesseur": lien("Possesseur", "personnages"), "lieu": lien("Lieu", "lieux"), "etat": texte("État")
                },
                "x-ordre": ["nom", "image", "sorte", "description", "usage", "histoire", "possesseur", "lieu", "etat"]
            }),
        ),
        (
            "races",
            json!({
                "title": "Races", "titleSingular": "Race", "type": "object",
                "properties": {
                    "nom": texte("Nom"), "feminin": texte("Au féminin"), "image": image("Image"),
                    "apparence": { "type": "string", "format": "textarea", "title": "Apparence", "description": "L'IA s'en sert pour raconter et pour dessiner" },
                    "description": long("Culture et caractère"), "particularites": long("Particularités")
                },
                "x-ordre": ["nom", "feminin", "image", "apparence", "description", "particularites"]
            }),
        ),
    ];
    let r = &mut v.last_mut().unwrap().1;
    r["x-onglets"] = json!(["Identité", ONGLET_JEU]);
    for (cle, champ) in champs_de_race() {
        r["x-ordre"].as_array_mut().unwrap().push(cle.clone().into());
        r["properties"][cle] = champ;
    }
    let p = &mut v[0].1;
    p["x-onglets"] = json!(["Identité", ONGLET_JEU]);
    for (cle, champ) in champs_de_jeu() {
        p["x-ordre"].as_array_mut().unwrap().push(cle.clone().into());
        p["properties"][cle] = champ;
    }
    v
}

const ONGLET_JEU: &str = "Jeu";

/// Ce que les règles utilisent, dans la fiche d'un personnage.
fn champs_de_jeu() -> Vec<(String, Value)> {
    let t = Theme::integres().remove(0);
    let nombre = |titre: &str, aide: &str| json!({ "type": "number", "title": titre, "description": aide, "x-onglet": ONGLET_JEU });
    let choix = |titre: &str, noms: Vec<&str>| json!({ "type": "string", "title": titre, "enum": noms, "description": "Pour les personnages du groupe", "x-onglet": ONGLET_JEU });
    let mut v = vec![
        ("pv".into(), nombre("Points de vie", "Pour les personnages du groupe")),
        ("pv_max".into(), nombre("Points de vie au maximum", "")),
        ("energie".into(), nombre("Énergie", "Ce qu'il reste pour lancer des sorts")),
        ("arme".into(), choix("Arme", t.armes.iter().map(|a| a.nom.as_str()).collect())),
        ("armure".into(), choix("Armure", t.armures.iter().map(|a| a.nom.as_str()).collect())),
    ];
    v.extend(Carac::TOUTES.iter().map(|c| (c.id(), nombre(c.nom(), "De 1 à 10"))));
    v.extend(Competence::TOUTES.iter().map(|c| (c.id(), nombre(t.competence(*c), "Compétence, de 0 à 5"))));
    v
}

/// Ce qu'une race change dans les règles.
fn champs_de_race() -> Vec<(String, Value)> {
    let t = Theme::integres().remove(0);
    let nombre = |titre: &str, aide: String| json!({ "type": "number", "title": titre, "description": aide, "x-onglet": ONGLET_JEU });
    let mut v: Vec<(String, Value)> = Carac::TOUTES.iter().map(|c| (c.id(), nombre(c.nom(), "De -3 à 3, pour un nouveau personnage de cette race".into()))).collect();
    v.extend(Dons::TOUS.iter().map(|(id, nom, min, max)| (format!("don_{id}"), nombre(nom, format!("De {min} à {max}, pour tous ceux de cette race")))));
    v.extend(Competence::TOUTES.iter().map(|c| (c.id(), nombre(t.competence(*c), "Compétence, de 0 à 2, pour un nouveau personnage".into()))));
    v
}

/// Ajoute aux modèles d'une version précédente ce qui leur manque : genre et champs de jeu
/// des personnages, fiche d'objet. Le reste, que le joueur a pu changer, ne bouge pas.
fn completer_modeles(dossier: &Path, vu: u32) -> Resultat<()> {
    let tous = modeles();
    // Un modèle proposé par une version déjà vue a pu être supprimé exprès.
    for (id, depuis) in [("objets", 2), ("races", 3)] {
        let f = dossier.join(format!("{id}.schema.json"));
        if vu < depuis && !f.exists() {
            crate::sauvegarde::ecrire_atomique(&f, serde_json::to_string_pretty(&tous.iter().find(|m| m.0 == id).unwrap().1)?.as_bytes())?;
        }
    }
    let f = dossier.join("personnages.schema.json");
    let Some(mut m) = fs::read(&f).ok().and_then(|t| serde_json::from_slice::<Value>(&t).ok()) else { return Ok(()) };
    if !m["properties"].is_object() {
        return Ok(());
    }
    let neuf = &tous[0].1;
    let mut onglets: Vec<Value> = m["x-onglets"].as_array().cloned().unwrap_or_default();
    if onglets.is_empty() {
        onglets.push("Identité".into());
    }
    if !onglets.iter().any(|o| o == ONGLET_JEU) {
        onglets.push(ONGLET_JEU.into());
    }
    m["x-onglets"] = onglets.into();
    let mut ordre: Vec<Value> = m["x-ordre"].as_array().cloned().unwrap_or_else(|| m["properties"].as_object().unwrap().keys().map(|k| k.clone().into()).collect());
    let anciens = std::iter::once("genre".to_string()).chain(champs_de_jeu().into_iter().map(|c| c.0)).map(|k| (k, 2));
    for (k, depuis) in anciens.chain([("race".to_string(), 3), ("renseignements".to_string(), 3)]) {
        if vu < depuis && m["properties"].get(&k).is_none() {
            m["properties"][&k] = neuf["properties"][&k].clone();
            let apres = match k.as_str() {
                "genre" => "nom",
                "race" => "genre",
                "renseignements" => "souvenirs",
                _ => "",
            };
            let place = ordre.iter().position(|o| o == apres).map_or(ordre.len(), |i| i + 1);
            ordre.insert(place, k.into());
        }
    }
    m["x-ordre"] = ordre.into();
    crate::sauvegarde::ecrire_atomique(&f, serde_json::to_string_pretty(&m)?.as_bytes())
}

/// Pose les modèles de Questarium dans un dossier, sans toucher à ceux qui y sont déjà.
/// Un modèle n'est ajouté qu'à un dossier neuf : le joueur a pu le supprimer.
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

/// Les modèles communs à toutes les parties, complétés une seule fois à chaque version.
pub fn poser_modeles_communs(dossier: &Path) -> Resultat<()> {
    poser_modeles(dossier)?;
    let repere = dossier.join("questarium.json");
    let vu = fs::read(&repere).ok().and_then(|t| serde_json::from_slice::<Value>(&t).ok()).and_then(|v| v["modeles"].as_u64()).unwrap_or(0);
    if vu < u64::from(MODELES) {
        completer_modeles(dossier, vu as u32)?;
        crate::sauvegarde::ecrire_atomique(&repere, json!({ "modeles": MODELES }).to_string().as_bytes())?;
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
    // Livre > Chapitre > Scène : la structure ne dépend pas des réglages de Graphiarium.
    let infos = json!({ "titre": titre, "langue": "fr", "format": graphiarium::VERSION_FORMAT, "niveaux": ["Livre"] });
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
    chapitre: usize,
    lieu: Option<usize>,
    entrees: Vec<&'a Entree>,
}

/// Une scène tant qu'on reste au même endroit, dans le même chapitre.
fn decouper(journal: &[Entree]) -> Vec<Scene<'_>> {
    let mut v: Vec<Scene> = vec![];
    for e in journal {
        match v.last_mut() {
            Some(s) if s.chapitre == e.chapitre && s.lieu == e.lieu => s.entrees.push(e),
            _ => v.push(Scene { jour: e.minutes / (24 * 60) + 1, chapitre: e.chapitre, lieu: e.lieu, entrees: vec![e] }),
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
            GenreEntree::Info | GenreEntree::Geste => {}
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

fn stats(caracs: impl Fn(Carac) -> i32, niveau: impl Fn(Competence) -> u8, pv_max: i32) -> Map<String, Value> {
    let mut m = Map::new();
    m.insert("pv_max".into(), pv_max.into());
    m.extend(Carac::TOUTES.iter().map(|c| (c.id(), caracs(*c).into())));
    m.extend(Competence::TOUTES.iter().map(|c| (c.id(), niveau(*c).into())));
    m
}

/// Un nombre, même écrit « 5.0 » ou « 5 » entre guillemets.
fn entier(v: Option<&Value>) -> Option<i32> {
    let v = v?;
    v.as_f64().or_else(|| v.as_str()?.trim().replace(',', ".").parse().ok()).map(|x| x.round() as i32)
}

/// Clé de la fiche d'un habitant, même devenu un personnage du groupe.
fn cle_habitant(p: &Partie, i: usize) -> String {
    match p.monde.habitants[i].recrute {
        Some(n) => cle("heros", n),
        None => cle("habitant", i),
    }
}

fn fiches_voulues(p: &Partie, objets: bool, races: bool) -> Vec<Voulue> {
    let t = p.theme();
    let texte = |paires: &[(&str, &str)]| -> Map<String, Value> { paires.iter().filter(|(_, v)| !v.trim().is_empty()).map(|(k, v)| (k.to_string(), Value::String(v.trim().into()))).collect() };
    let mut v = vec![];
    for (i, l) in p.monde.lieux.iter().enumerate().filter(|(_, l)| l.connu) {
        v.push(Voulue {
            cle: cle("lieu", i),
            genre: "lieux",
            champs: texte(&[("nom", &l.nom), ("image", &l.image), ("sorte", &l.sorte), ("contree", &p.monde.contrees[l.contree].nom), ("description", if l.visite { &l.description } else { "" })]),
            liens: vec![],
            relations: vec![],
        });
    }
    let lien_race = |id: &str| -> Vec<(&'static str, String)> { p.races.iter().position(|r| r.id == id).map(|i| ("race", cle("race", i))).into_iter().collect() };
    if races {
        for (i, r) in p.races.iter().enumerate() {
            let mut champs = texte(&[("nom", &r.nom), ("feminin", &r.feminin), ("apparence", &r.apparence), ("description", &r.description), ("particularites", &r.particularites)]);
            champs.extend(r.caracs.iter().filter(|x| *x.1 != 0).map(|(c, n)| (c.id(), (*n).into())));
            champs.extend(r.competences.iter().filter(|x| *x.1 != 0).map(|(c, n)| (c.id(), (*n).into())));
            let mut dons = r.dons;
            champs.extend(Dons::TOUS.iter().filter_map(|(id, ..)| Some((format!("don_{id}"), Some(*dons.valeur(id)?).filter(|n| *n != 0)?.into()))));
            v.push(Voulue { cle: cle("race", i), genre: "races", champs, liens: vec![], relations: vec![] });
        }
    }
    for (i, h) in p.groupe.iter().enumerate().filter(|(_, h)| h.etat != Etat::Parti) {
        let etat = match h.etat {
            Etat::Mort => h.genre.accorder("Mort", "Morte"),
            _ => "",
        };
        let arme = t.arme(&h.arme).map_or("", |a| a.nom.as_str());
        let armure = t.armure(&h.armure).map_or("", |a| a.nom.as_str());
        let mut champs = texte(&[
            ("nom", &h.nom), ("portrait", &h.portrait), ("genre", h.genre.nom()), ("role", "Protagoniste"), ("metier", &h.archetype), ("apparence", &h.description), ("etat", etat), ("arme", arme), ("armure", armure),
        ]);
        champs.insert("pv".into(), h.pv.into());
        champs.insert("energie".into(), h.energie.into());
        champs.extend(stats(|c| h.carac_nue(c), |c| h.niveau_nu(c), h.pv_max_nu()));
        if let Some(x) = h.habitant.and_then(|x| p.monde.habitants.get(x)) {
            // Un habitant recruté garde son caractère et ses souvenirs.
            champs.extend(texte(&[("caractere", &x.temperament), ("voix", &x.voix), ("but", &x.but), ("souvenirs", &x.memoire.join("\n"))]));
        }
        v.push(Voulue {
            cle: cle("heros", i),
            genre: "personnages",
            champs,
            liens: lien_race(&h.race),
            relations: (0..i).filter(|j| p.groupe[*j].etat != Etat::Parti).map(|j| (cle("heros", j), "ami de")).collect(),
        });
    }
    let donneur = |h: usize| p.monde.quetes.iter().any(|q| q.donneur == h && q.etat != EtatQuete::Cachee);
    for (i, h) in p.monde.habitants.iter().enumerate().filter(|(i, h)| h.recrute.is_none() && (h.rencontre || donneur(*i)) && p.monde.lieux[h.lieu].connu) {
        let etat = if h.mort { h.genre.accorder("Mort", "Morte").to_string() } else { format!("{} envers le groupe", recit::attitude(h.attitude, h.genre)) };
        let mut champs = texte(&[
                ("nom", &h.nom),
                ("genre", h.genre.nom()),
                ("portrait", &h.portrait),
                ("role", "Secondaire"),
                ("metier", &h.metier),
                ("caractere", &h.temperament),
                ("apparence", &h.apparence),
                ("voix", &h.voix),
                ("but", if h.but_su { &h.but } else { "" }),
                ("souvenirs", &h.memoire.join("\n")),
                ("renseignements", &p.informations.iter().filter(|x| x.habitant == Some(i)).map(|x| x.texte.as_str()).collect::<Vec<_>>().join("\n")),
                ("etat", &etat),
        ]);
        champs.extend(stats(|c| h.carac(c), |c| h.niveau(c), h.pv_max()));
        v.push(Voulue {
            cle: cle("habitant", i),
            genre: "personnages",
            champs,
            liens: std::iter::once(("lieu", cle("lieu", h.lieu))).chain(lien_race(&h.race)).collect(),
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
            liens: vec![("donneur", cle_habitant(p, q.donneur)), ("lieu", cle("lieu", p.monde.lieu_du_donjon(q.donjon)))],
            relations: vec![],
        });
    }
    if objets {
        for o in &p.objets {
            v.push(Voulue { cle: format!("objet:{o}"), genre: "objets", champs: texte(&[("nom", o), ("etat", "En possession du groupe")]), liens: vec![], relations: vec![] });
        }
        // Un objet magique n'a sa fiche que lorsqu'on sait ce qu'il est.
        let portes = p.groupe.iter().flat_map(|h| h.porte.iter().map(move |o| (o, format!("Sur {}", h.nom))));
        for (o, ou) in p.sac.iter().map(|o| (o, "Dans le sac du groupe".to_string())).chain(portes).filter(|x| x.0.connu) {
            // Ce qu'il sait faire quand il est plein : la fiche ne change pas à chaque utilisation.
            let mut plein = o.clone();
            plein.recharger(100);
            let usage = plein.en_mots(&p.theme());
            v.push(Voulue { cle: format!("magique:{}", o.n), genre: "objets", champs: texte(&[("nom", &o.nom), ("sorte", o.genre.nom()), ("etat", &ou), ("description", &o.description), ("usage", &usage)]), liens: vec![], relations: vec![] });
        }
    }
    v
}

impl Suivi {
    pub fn lire(dossier: &Path) -> Suivi {
        fs::read(dossier.join(SUIVI)).ok().and_then(|t| serde_json::from_slice(&t).ok()).unwrap_or_default()
    }

    /// Pour une partie neuve, dont les modèles viennent d'être posés.
    pub fn neuf() -> Suivi {
        Suivi { modeles: MODELES, ..Suivi::default() }
    }

    /// Ajoute une fois aux modèles d'une partie plus ancienne les champs apparus depuis.
    pub fn completer_modeles(&mut self, dossier: &Path) -> Resultat<()> {
        if self.modeles < MODELES {
            completer_modeles(&dossier.join("modeles"), self.modeles)?;
            self.modeles = MODELES;
            crate::sauvegarde::ecrire_atomique(&dossier.join(SUIVI), &serde_json::to_vec_pretty(self)?)?;
        }
        Ok(())
    }

    /// Une image qu'on vient de dessiner va dans la fiche, même si le joueur en avait mis une autre.
    /// La fiche d'un lieu effacée est recréée pour la recevoir.
    pub fn image_dessinee(&mut self, dossier: &Path, cle: &str, champ: &str, image: &str) -> Resultat<()> {
        let Some(suivie) = self.fiches.get_mut(cle) else { return Ok(()) };
        if !dossier.join(&suivie.chemin).exists() {
            self.fiches.remove(cle);
            return Ok(());
        }
        let mut doc = graphiarium::lire_document(dossier, &suivie.chemin)?;
        doc.meta.insert(champ.into(), image.into());
        graphiarium::ecrire_document(dossier, &suivie.chemin, &doc)?;
        suivie.champs.insert(champ.into(), image.into());
        Ok(())
    }

    /// La fiche d'un habitant recruté le suit dans le groupe ; elle redevient la sienne s'il le
    /// quitte, ou si un retour en arrière annule son départ.
    fn reclasser(&mut self, p: &Partie) {
        // Un personnage créé par le joueur et devenu habitant, ou l'inverse après un retour en arrière.
        for (i, h) in p.groupe.iter().enumerate() {
            let nomme = |f: &FicheSuivie| f.champs.get("nom").and_then(Value::as_str) == Some(&h.nom);
            if let Some(f) = self.fiches.get_mut(&cle("heros", i)).filter(|f| nomme(f)) {
                f.habitant = h.habitant;
            } else if h.habitant.is_none() {
                let perdue = |c: &str| c.strip_prefix("habitant:").and_then(|n| n.parse::<usize>().ok()).is_some_and(|n| p.monde.habitants.get(n).is_none_or(|x| x.nom != h.nom));
                if let Some(c) = self.fiches.iter().find(|(c, f)| perdue(c) && nomme(f)).map(|(c, _)| c.clone()) {
                    let f = self.fiches.remove(&c).unwrap();
                    self.fiches.insert(cle("heros", i), f);
                }
            }
        }
        let heros: Vec<(String, usize)> = self.fiches.iter().filter(|(c, _)| c.starts_with("heros:")).filter_map(|(c, f)| Some((c.clone(), f.habitant?))).collect();
        for (c, i) in heros {
            if p.monde.habitants.get(i).is_none_or(|h| h.recrute.is_none_or(|n| cle("heros", n) != c)) {
                let mut f = self.fiches.remove(&c).unwrap();
                f.habitant = None;
                if i < p.monde.habitants.len() {
                    self.fiches.insert(cle("habitant", i), f);
                }
            }
        }
        for (i, h) in p.monde.habitants.iter().enumerate() {
            if let Some(n) = h.recrute
                && let Some(mut f) = self.fiches.remove(&cle("habitant", i))
            {
                f.habitant = Some(i);
                self.fiches.insert(cle("heros", n), f);
            }
        }
    }

    /// Les habitants nés d'une fiche du joueur et perdus par un retour en arrière renaîtront.
    pub fn oublier_habitants_perdus(&mut self, p: &Partie) {
        self.reclasser(p);
        let nomme = |f: &FicheSuivie, nom: &str| f.champs.get("nom").and_then(Value::as_str) == Some(nom);
        self.fiches.retain(|c, f| match c.split_once(':') {
            Some(("heros", i)) => i.parse::<usize>().ok().and_then(|i| p.groupe.get(i)).is_some_and(|h| f.habitant.is_some() || nomme(f, &h.nom)),
            Some(("race", i)) => i.parse::<usize>().ok().and_then(|i| p.races.get(i)).is_some_and(|r| nomme(f, &r.nom)),
            _ => true,
        });
        self.fiches.retain(|c, f| !f.du_joueur || !c.starts_with("habitant:") || c.strip_prefix("habitant:").and_then(|i| i.parse::<usize>().ok()).is_some_and(|i| p.monde.habitants.get(i).is_some_and(|h| Some(h.nom.as_str()) == f.champs.get("nom").and_then(Value::as_str))));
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
        self.reclasser(p);
        let modele = |id: &str| dossier.join(format!("modeles/{id}.schema.json")).exists();
        let mut voulues = fiches_voulues(p, modele("objets"), modele("races"));
        // Un objet magique vendu, usé ou laissé garde sa fiche, qui le dit.
        for (cle, f) in self.fiches.iter().filter(|(c, _)| c.starts_with("magique:")) {
            if !voulues.iter().any(|v| v.cle == *cle) {
                let mut champs = f.champs.clone();
                champs.insert("etat".into(), "N'est plus avec le groupe".into());
                voulues.push(Voulue { cle: cle.clone(), genre: "objets", champs, liens: vec![], relations: vec![] });
            }
        }
        for f in &voulues {
            if !self.fiches.contains_key(&f.cle) {
                let chemin = graphiarium::creer_fiche(dossier, f.genre, f.champs["nom"].as_str().unwrap_or("Sans nom"))?;
                self.fiches.insert(f.cle.clone(), FicheSuivie { chemin, ..FicheSuivie::default() });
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
        let t = p.theme();
        self.reclasser(p);
        let mut change = self.accueillir_races(dossier, p);
        change |= self.accueillir_habitants(dossier, p)?;
        let races: BTreeMap<String, usize> = self.fiches.iter().filter_map(|(c, f)| Some((f.chemin.clone(), c.strip_prefix("race:")?.parse().ok()?))).collect();
        let mut dons = false;
        for (cle, suivie) in &mut self.fiches {
            let Ok(doc) = graphiarium::lire_document(dossier, &suivie.chemin) else { continue };
            let (genre, i) = cle.split_once(':').unwrap_or_default();
            let i: usize = i.parse().unwrap_or(usize::MAX);
            if genre == "race" {
                if let Some(r) = p.races.get_mut(i) {
                    dons |= relire_race(&doc, suivie, r);
                }
                continue;
            }
            // Une autre race choisie dans la fiche d'un personnage.
            let race = match genre {
                "heros" => p.groupe.get_mut(i).map(|h| &mut h.race),
                "habitant" => p.monde.habitants.get_mut(i).map(|h| &mut h.race),
                _ => None,
            };
            if let (Some(race), Some(lu)) = (race, doc.meta.get("race").filter(|v| Some(*v) != suivie.champs.get("race")))
                && let Some(r) = lu.as_str().and_then(|c| races.get(c)).and_then(|r| p.races.get(*r))
            {
                suivie.champs.insert("race".into(), lu.clone());
                if *race != r.id {
                    *race = r.id.clone();
                    dons = true;
                }
            }
            // Un héros peut changer de nom, tant que deux héros ne portent pas le même.
            if genre == "heros" && i < p.groupe.len() && p.combat.is_none() {
                let nom: String = doc.meta.get("nom").and_then(Value::as_str).unwrap_or_default().trim().chars().take(40).collect();
                if !nom.is_empty() && p.groupe.iter().all(|h| h.nom != nom) {
                    suivie.champs.insert("nom".into(), nom.clone().into());
                    p.groupe[i].nom = nom;
                    change = true;
                }
            }
            if p.combat.is_none() {
                change |= relire_jeu(&t, &doc, suivie, p, genre, i);
            }
            let sexe = match genre {
                "heros" => p.groupe.get(i).map(|h| h.genre),
                "habitant" => p.monde.habitants.get(i).map(|h| h.genre),
                _ => None,
            }
            .unwrap_or_default();
            let champs: Vec<(&str, &mut String)> = match genre {
                "lieu" => match p.monde.lieux.get_mut(i) {
                    Some(l) => vec![("description", &mut l.description), ("image", &mut l.image)],
                    None => continue,
                },
                "heros" => match p.groupe.get_mut(i) {
                    Some(h) => vec![("apparence", &mut h.description), ("portrait", &mut h.portrait), ("metier", &mut h.archetype)],
                    None => continue,
                },
                "habitant" => match p.monde.habitants.get_mut(i) {
                    Some(h) => vec![("apparence", &mut h.apparence), ("voix", &mut h.voix), ("but", &mut h.but), ("caractere", &mut h.temperament), ("portrait", &mut h.portrait), ("metier", &mut h.metier)],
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
                    if k == "metier" || k == "caractere" {
                        *valeur = t.accorder(valeur, sexe);
                    }
                    suivie.champs.insert(k.into(), lu.into());
                    change = true;
                }
            }
        }
        if dons {
            p.appliquer_dons();
        }
        Ok(change || dons)
    }

    /// Une race que le joueur a décrite dans une fiche existe désormais dans cette aventure.
    fn accueillir_races(&mut self, dossier: &Path, p: &mut Partie) -> bool {
        let mut change = false;
        for chemin in self.fiches_nouvelles(dossier, "races") {
            let Ok(doc) = graphiarium::lire_document(dossier, &chemin) else { continue };
            let nom: String = doc.meta.get("nom").and_then(Value::as_str).unwrap_or_default().trim().chars().take(40).collect();
            if nom.is_empty() || trouver_race(&p.races, &nom).is_some() {
                continue;
            }
            let mut r = Race { id: crate::libre::simplifier(&nom).replace(' ', "-"), nom: nom.clone(), part: 5, ..Race::default() };
            let mut suivie = FicheSuivie { chemin, du_joueur: true, ..FicheSuivie::default() };
            suivie.champs.insert("nom".into(), nom.into());
            relire_race(&doc, &mut suivie, &mut r);
            self.fiches.insert(cle("race", p.races.len()), suivie);
            p.races.push(r);
            change = true;
        }
        change
    }

    /// Les fiches d'un type que le programme n'a pas écrites, ni déjà reprises.
    fn fiches_nouvelles(&self, dossier: &Path, genre: &str) -> Vec<String> {
        let connues: std::collections::BTreeSet<&str> = self.fiches.values().map(|f| f.chemin.as_str()).collect();
        let mut v: Vec<String> = fs::read_dir(dossier.join("fiches").join(genre))
            .into_iter()
            .flatten()
            .filter_map(|e| Some(format!("fiches/{genre}/{}", e.ok()?.file_name().to_str()?)))
            .filter(|c| c.ends_with(".md") && !c.contains("/.") && !connues.contains(c.as_str()))
            .collect();
        v.sort();
        v
    }

    /// Un personnage que le joueur a créé et rattaché à un lieu connu se met à y vivre.
    fn accueillir_habitants(&mut self, dossier: &Path, p: &mut Partie) -> Resultat<bool> {
        let t = p.theme();
        let nouvelles = self.fiches_nouvelles(dossier, "personnages");
        let mut change = false;
        for chemin in nouvelles {
            let Ok(doc) = graphiarium::lire_document(dossier, &chemin) else { continue };
            let lu = |k: &str| -> String { doc.meta.get(k).and_then(Value::as_str).unwrap_or_default().trim().chars().take(2000).collect() };
            let nom: String = lu("nom").chars().take(40).collect();
            let vers = lu("lieu");
            let lieu = self.fiches.iter().find(|(c, f)| c.starts_with("lieu:") && !vers.is_empty() && f.chemin == vers).and_then(|(c, _)| c[5..].parse::<usize>().ok()).filter(|l| *l < p.monde.lieux.len());
            let (Some(lieu), false) = (lieu, nom.is_empty() || p.groupe.iter().any(|h| h.nom == nom) || p.monde.habitants.iter().any(|h| h.nom == nom)) else { continue };
            let ou = |s: String, defaut: &str| if s.is_empty() { defaut.to_string() } else { s };
            let mut h = Habitant {
                nom: nom.clone(),
                metier: ou(lu("metier"), "habitant"),
                temperament: ou(lu("caractere"), "réservé"),
                genre: Genre::lire(&lu("genre")).unwrap_or_default(),
                apparence: lu("apparence"),
                voix: lu("voix"),
                but: lu("but"),
                portrait: lu("portrait"),
                lieu,
                rencontre: true,
                ..Habitant::default()
            };
            if let Some(r) = self.fiches.iter().find(|(c, f)| c.starts_with("race:") && f.chemin == lu("race")).and_then(|(c, _)| p.races.get(c[5..].parse::<usize>().ok()?)) {
                h.race = r.id.clone();
                h.dons = r.dons;
            }
            h.doter(&t);
            p.monde.habitants.push(h);
            let i = p.monde.habitants.len() - 1;
            let mut suivie = FicheSuivie { chemin, du_joueur: true, ..FicheSuivie::default() };
            suivie.champs.insert("nom".into(), nom.into());
            if let Some(v) = doc.meta.get("race") {
                suivie.champs.insert("race".into(), v.clone());
            }
            relire_jeu(&t, &doc, &mut suivie, p, "habitant", i);
            self.fiches.insert(cle("habitant", i), suivie);
            change = true;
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
        // Les chapitres et les livres de cet avenir aussi, s'ils sont vides.
        for (suivis, reste, fichier) in [(&mut self.chapitres, p.chapitres.len(), "_chapitre.md"), (&mut self.livres, p.livres.len(), "_livre.md")] {
            for d in suivis.split_off(&reste).into_values() {
                let d = dossier.join(d.chemin);
                if fs::read_dir(&d).is_ok_and(|l| l.filter_map(Result::ok).all(|e| e.file_name() == fichier)) {
                    fs::remove_dir_all(d)?;
                }
            }
        }

        self.titrer(dossier, p)?;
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
                            x.chemin = self.nouvelle_scene(dossier, p, s.chapitre, &titre)?;
                            let mut doc = graphiarium::lire_document(dossier, &x.chemin)?;
                            doc.corps = suite;
                            graphiarium::ecrire_document(dossier, &x.chemin, &doc)?;
                        }
                    }
                }
                x.jusque = fin;
                self.scenes.insert(debut, x);
            } else {
                let chemin = self.nouvelle_scene(dossier, p, s.chapitre, &titre)?;
                crate::sauvegarde::ecrire_atomique(&dossier.join(&chemin), complet.as_bytes())?;
                self.scenes.insert(debut, SceneSuivie { chemin, jusque: fin, empreinte: empreinte(&complet), retouchee: false });
            }
        }
        Ok(())
    }

    /// Un chapitre prend le nom de la quête qui l'a terminé, sauf si le joueur l'a renommé.
    fn titrer(&mut self, dossier: &Path, p: &Partie) -> Resultat<()> {
        let livres = self.livres.iter_mut().filter_map(|(i, d)| Some((d, p.livres.get(*i)?, "_livre.md")));
        let chapitres = self.chapitres.iter_mut().filter_map(|(i, d)| Some((d, &p.chapitres.get(*i)?.titre, "_chapitre.md")));
        for (d, titre, fichier) in livres.chain(chapitres) {
            let f = format!("{}/{fichier}", d.chemin);
            if d.titre == *titre || !dossier.join(&f).is_file() {
                continue;
            }
            let mut doc = graphiarium::lire_document(dossier, &f)?;
            if doc.meta.get("titre").and_then(Value::as_str) == Some(&d.titre) {
                doc.meta.insert("titre".into(), titre.clone().into());
                graphiarium::ecrire_document(dossier, &f, &doc)?;
            }
            d.titre = titre.clone();
        }
        Ok(())
    }

    fn nouvelle_scene(&mut self, dossier: &Path, p: &Partie, chapitre: usize, titre: &str) -> Resultat<String> {
        let present = |d: Option<&Dossier>| d.filter(|d| dossier.join(&d.chemin).is_dir()).map(|d| d.chemin.clone());
        let chemin = match present(self.chapitres.get(&chapitre)) {
            Some(c) => c,
            None => {
                let c = &p.chapitres[chapitre];
                let livre = match present(self.livres.get(&c.livre)) {
                    Some(l) => l,
                    None => {
                        let titre = p.livres[c.livre].clone();
                        let chemin = graphiarium::structure::creer_livre(dossier, &titre)?;
                        self.livres.insert(c.livre, Dossier { chemin: chemin.clone(), titre });
                        chemin
                    }
                };
                let chemin = graphiarium::structure::creer_chapitre_dans(dossier, &livre, &c.titre)?;
                self.chapitres.insert(chapitre, Dossier { chemin: chemin.clone(), titre: c.titre.clone() });
                chemin
            }
        };
        Ok(graphiarium::creer_scene(dossier, &chemin, titre)?)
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

/// Une race corrigée dans sa fiche. Les nombres sont ramenés dans les bornes.
fn relire_race(doc: &Document, suivie: &mut FicheSuivie, r: &mut Race) -> bool {
    let avant = r.clone();
    for (k, valeur) in [("nom", &mut r.nom), ("feminin", &mut r.feminin), ("apparence", &mut r.apparence), ("description", &mut r.description), ("particularites", &mut r.particularites)] {
        let lu = doc.meta.get(k).and_then(Value::as_str).unwrap_or_default().trim();
        if lu != suivie.champs.get(k).and_then(Value::as_str).unwrap_or_default() && !(lu.is_empty() && k == "nom") {
            *valeur = lu.chars().take(2000).collect();
            suivie.champs.insert(k.into(), lu.into());
        }
    }
    let mut nombre = |k: String| -> Option<i32> {
        let (lu, ecrit) = (doc.meta.get(&k).filter(|v| !vide(v)), suivie.champs.get(&k));
        if entier(lu).unwrap_or(0) == entier(ecrit).unwrap_or(0) {
            return None;
        }
        let n = entier(lu).unwrap_or(0);
        suivie.champs.insert(k, n.into());
        Some(n)
    };
    r.caracs.extend(Carac::TOUTES.iter().filter_map(|c| Some((*c, nombre(c.id())?))));
    r.competences.extend(Competence::TOUTES.iter().filter_map(|c| Some((*c, nombre(c.id())?.clamp(0, 2) as u8))));
    for (id, ..) in Dons::TOUS {
        if let Some(n) = nombre(format!("don_{id}")) {
            *r.dons.valeur(id).unwrap() = n;
        }
    }
    r.borner();
    *r != avant
}

/// Genre, caractéristiques, compétences, vie et équipement corrigés dans une fiche.
/// Une valeur hors des règles est ramenée dans les bornes, puis réécrite dans la fiche.
fn relire_jeu(t: &Theme, doc: &Document, suivie: &mut FicheSuivie, p: &mut Partie, genre: &str, i: usize) -> bool {
    let mut change = false;
    let mut nouveau = |k: &str| -> Option<Value> {
        let v = doc.meta.get(k).filter(|v| !vide(v) && Some(*v) != suivie.champs.get(k))?;
        // « 5.0 » écrit par un éditeur n'est pas une correction.
        let pareil = entier(Some(v)).is_some() && entier(Some(v)) == entier(suivie.champs.get(k));
        suivie.champs.insert(k.into(), v.clone());
        change |= !pareil;
        (!pareil).then(|| v.clone())
    };
    let sexe = nouveau("genre").and_then(|v| Genre::lire(v.as_str()?));
    let caracs: Vec<(Carac, i32)> = Carac::TOUTES.iter().filter_map(|c| Some((*c, entier(Some(&nouveau(&c.id())?))?.clamp(1, 10)))).collect();
    let niveaux: Vec<(Competence, u8)> = Competence::TOUTES.iter().filter_map(|c| Some((*c, entier(Some(&nouveau(&c.id())?))?.clamp(0, i32::from(NIVEAU_MAX)) as u8))).collect();
    let pv_max = nouveau("pv_max").and_then(|v| entier(Some(&v)));
    match genre {
        "heros" => {
            let Some(h) = p.groupe.get_mut(i) else { return false };
            if let Some(g) = sexe {
                h.genre = g;
                h.archetype = t.accorder(&h.archetype, g);
            }
            h.caracs.extend(caracs);
            h.competences.extend(niveaux);
            if let Some(n) = pv_max {
                h.regler_pv_max(n);
            }
            h.pv = h.pv.min(h.pv_max());
            if let Some(n) = nouveau("pv").and_then(|v| entier(Some(&v)))
                && h.vivant()
            {
                h.pv = n.clamp(1, h.pv_max());
                h.etat = Etat::Debout;
            }
            h.energie = nouveau("energie").and_then(|v| entier(Some(&v))).unwrap_or(h.energie).clamp(0, h.energie_max());
            if let Some(a) = nouveau("arme").and_then(|v| t.armes.iter().find(|a| Some(a.nom.as_str()) == v.as_str())) {
                h.arme = a.id.clone();
            }
            if let Some(a) = nouveau("armure").and_then(|v| t.armures.iter().find(|a| Some(a.nom.as_str()) == v.as_str())) {
                h.armure = a.id.clone();
            }
        }
        "habitant" => {
            let Some(h) = p.monde.habitants.get_mut(i) else { return false };
            if let Some(g) = sexe {
                h.genre = g;
                h.metier = t.accorder(&h.metier, g);
                h.temperament = t.accorder(&h.temperament, g);
            }
            h.caracs.extend(caracs);
            h.competences.extend(niveaux);
            if let Some(n) = pv_max {
                h.regler_pv_max(n);
            }
        }
        _ => return false,
    }
    change
}

fn vide(v: &Value) -> bool {
    v.is_null() || v.as_str().is_some_and(|s| s.trim().is_empty())
}

//! Pont entre l'interface et le noyau. Une seule partie est ouverte à la fois.
//! Les échanges se font en JSON : l'écran affiche ce qu'on lui donne et renvoie
//! telle quelle l'action choisie.
use crate::frb_generated::StreamSink;
use flutter_rust_bridge::frb;
use questarium_noyau::{consignes, ia};
use questarium_noyau::image::{self, Sujet};
use questarium_noyau::roman;
use questarium_noyau::terrain;
use questarium_noyau::{apparence, atlas, reglementation};
use questarium_noyau::libre::GenreEffet;
use questarium_noyau::partie::{Action, Options, Partie};
use questarium_noyau::sauvegarde::{lister, Session};
use questarium_noyau::theme::Theme;
use questarium_noyau::vue::vue;
use serde_json::json;
use std::path::Path;
use std::sync::{Mutex, MutexGuard};

static SESSION: Mutex<Option<Session>> = Mutex::new(None);

/// Nombre d'entrées du journal envoyées à l'écran.
const JOURNAL: usize = 300;

fn verrou() -> MutexGuard<'static, Option<Session>> {
    SESSION.lock().unwrap_or_else(|e| e.into_inner())
}

fn texte(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn rendre(s: &Session) -> String {
    let debut = s.journal.len().saturating_sub(JOURNAL);
    let mut v = vue(&s.partie);
    v["journal"] = json!(s.journal[debut..]);
    v["dossier"] = json!(s.dossier);
    v.to_string()
}

pub(crate) fn avec(f: impl FnOnce(&mut Session) -> Result<(), String>) -> Result<String, String> {
    let mut v = verrou();
    let s = v.as_mut().ok_or("Aucune partie n'est ouverte.")?;
    // Une autre aventure, ou un aperçu, a pu passer avant : chacune a ses règles.
    s.partie.appliquer_regles();
    f(s)?;
    Ok(rendre(s))
}

#[frb(init)]
pub fn preparer() {
    flutter_rust_bridge::setup_default_user_utils();
}

/// Thèmes disponibles, avec leurs archétypes (JSON).
#[frb(sync)]
pub fn themes() -> String {
    let l = Theme::integres().into_iter().map(|t| {
        let mut v = json!(t);
        v["races"] = json!(questarium_noyau::vue::decrire_races(&t.races, &t));
        v["magie"] = questarium_noyau::charme::vocabulaire(&t);
        v
    });
    json!(l.collect::<Vec<_>>()).to_string()
}

pub fn parties(racine: String) -> Result<String, String> {
    Ok(json!(lister(Path::new(&racine)).map_err(texte)?).to_string())
}

pub fn nouvelle_partie(racine: String, options: String, graine: u64) -> Result<String, String> {
    let o: Options = serde_json::from_str(&options).map_err(texte)?;
    let s = Session::creer(Path::new(&racine), Partie::nouvelle(o, graine).map_err(texte)?).map_err(texte)?;
    let r = rendre(&s);
    *verrou() = Some(s);
    Ok(r)
}

pub fn ouvrir_partie(dossier: String) -> Result<String, String> {
    let s = Session::ouvrir(Path::new(&dossier)).map_err(texte)?;
    let r = rendre(&s);
    *verrou() = Some(s);
    Ok(r)
}

pub fn agir(action: String) -> Result<String, String> {
    let a: Action = serde_json::from_str(&action).map_err(texte)?;
    avec(|s| s.agir(a).map_err(texte))
}

pub(crate) fn lire<T>(f: impl FnOnce(&Session) -> Result<T, String>) -> Result<T, String> {
    let v = verrou();
    let s = v.as_ref().ok_or("Aucune partie n'est ouverte.")?;
    s.partie.appliquer_regles();
    f(s)
}

/// Messages à envoyer à l'IA pour comprendre ce qu'écrit le joueur (JSON). `taille` : place disponible, en caractères.
pub fn demande_action(intention: String, taille: u32) -> Result<String, String> {
    lire(|s| Ok(json!(ia::demande_action(&s.partie, &s.journal, &intention, taille as usize)).to_string()))
}

/// Joue la réponse de l'interprète. `None` : réponse illisible, rien n'a changé.
pub fn agir_selon_ia(reponse: String, intention: String) -> Result<Option<String>, String> {
    let Some(a) = lire(|s| Ok(ia::lire_action(&s.partie, &reponse, &intention)))? else { return Ok(None) };
    avec(|s| s.agir_en_disant(a, &intention).map_err(texte)).map(Some)
}

/// Tente l'intention sans l'IA : une épreuve normale, sans effet chiffré.
pub fn agir_sans_ia(intention: String) -> Result<String, String> {
    avec(|s| s.agir(ia::action_de_repli(&s.partie, &intention)).map_err(texte))
}

/// Le récit à demander à l'IA (JSON : depuis, messages), ou `None` s'il n'y a rien à raconter.
/// `reprise` : raconter autrement ce qui commence à cette entrée.
/// `insister` : la réponse précédente répétait un récit déjà lu.
pub fn demande_recit(reprise: Option<u64>, taille: u32, insister: bool) -> Result<Option<String>, String> {
    lire(|s| Ok(ia::demande_recit(&s.partie, &s.journal, reprise, taille as usize, insister).map(|d| json!(d).to_string())))
}

/// La réponse redonne-t-elle un récit que le joueur a déjà lu ?
pub fn recit_repete(reponse: String) -> Result<bool, String> {
    lire(|s| Ok(ia::recit_repete(&s.journal, &reponse)))
}

/// Les consignes de l'IA telles que Questarium les propose, avec leurs variables (JSON).
#[frb(sync)]
pub fn consignes_defaut() -> String {
    json!(consignes::ACTIONS).to_string()
}

/// Les consignes réécrites par le joueur (JSON : id, puis systeme et demande). Celles qui manquent sont celles du jeu.
#[frb(sync)]
pub fn poser_consignes(consignes: String) -> Result<(), String> {
    consignes::poser(serde_json::from_str(&consignes).map_err(texte)?);
    Ok(())
}

/// La consigne `id` remplie avec ces valeurs (JSON : nom, texte) : messages à envoyer (JSON).
#[frb(sync)]
pub fn rediger_consigne(id: String, valeurs: String) -> Result<String, String> {
    consignes::action(&id).ok_or("Consigne inconnue.")?;
    let v: std::collections::BTreeMap<String, String> = serde_json::from_str(&valeurs).map_err(texte)?;
    let v: Vec<(&str, &str)> = v.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    Ok(json!(consignes::messages(&consignes::consigne(&id), &v)).to_string())
}

/// Ce que l'IA recevrait avec cette consigne : la partie ouverte s'il y en a une, sinon des exemples.
#[frb(sync)]
pub fn apercu_consigne(id: String, systeme: String, demande: String) -> String {
    let c = consignes::Consigne { systeme, demande };
    let v = verrou();
    let reel = v.as_ref().filter(|_| matches!(id.as_str(), "raconter" | "comprendre")).map(|s| {
        let x = ia::situation(&s.partie, &s.journal, u64::MAX, 6000, id == "raconter");
        (x.valeur(&c), x.monde, x.passe, questarium_noyau::pnj::consigne(&s.partie))
    });
    let valeurs = reel.as_ref().map_or(vec![], |(a, m, b, c)| vec![("situation", a.as_str()), ("monde", m.as_str()), ("deja_lu", b.as_str()), ("decisions", c.as_str())]);
    json!(consignes::apercu(&id, &c, &valeurs)).to_string()
}

/// Range la réponse du conteur. `nouveau` : pas une autre version d'un récit déjà lu.
pub fn raconter(reponse: String, depuis: u64, nouveau: bool) -> Result<String, String> {
    avec(|s| s.raconter(&reponse, depuis, nouveau).map_err(texte))
}

/// Le récit seul, sans les décisions des habitants qui le suivent.
#[frb(sync)]
pub fn recit_seul(reponse: String) -> String {
    ia::nettoyer_recit(questarium_noyau::pnj::separer(&reponse).0)
}

/// Fait entrer dans la partie ce que le joueur a corrigé dans les fiches.
pub fn relire_fiches() -> Result<String, String> {
    avec(|s| s.relire_fiches().map_err(texte))
}

/// Ce qu'il faut demander pour dessiner `sujet` (JSON), ou `None` s'il n'y a rien à dessiner.
pub fn demande_image(sujet: String) -> Result<Option<String>, String> {
    let sujet: Sujet = serde_json::from_str(&sujet).map_err(texte)?;
    lire(|s| Ok(image::demande_image(&s.partie, &s.journal, sujet).map(|d| json!(d).to_string())))
}

/// La même chose pour une fiche quelconque de la partie : objet, créature…
pub fn demande_image_fiche(type_fiche: String, sorte: String, nom: String, description: String) -> Result<String, String> {
    lire(|s| Ok(json!(image::demande_fiche(&s.partie, &type_fiche, &sorte, &nom, &description)).to_string()))
}

#[frb(sync)]
pub fn nettoyer_description(reponse: String) -> Option<String> {
    image::nettoyer_description(&reponse)
}

/// Range l'image dessinée dans la partie `dossier`, si c'est toujours celle qui est ouverte.
pub fn illustrer(dossier: String, sujet: String, legende: String, octets: Vec<u8>, extension: String) -> Result<String, String> {
    let sujet: Sujet = serde_json::from_str(&sujet).map_err(texte)?;
    avec(|s| {
        if s.dossier != Path::new(&dossier) {
            return Err("La partie a été fermée avant la fin du dessin.".into());
        }
        s.illustrer(sujet, &legende, &octets, &extension).map_err(texte)
    })
}

/// Le terrain de la contrée où se trouve le groupe.
pub struct Terrain {
    pub cote: u32,
    /// Quatre octets par point.
    pub pixels: Vec<u8>,
    /// Marge, dessins et rivières (JSON).
    pub details: String,
}

pub fn terrain(contree: u32) -> Result<Terrain, String> {
    let contree = contree as usize;
    let (monde, graine, planete, jour) = lire(|s| Ok((s.partie.monde.clone(), s.partie.graine, s.partie.planete(), s.partie.jour())))?;
    if contree >= monde.contrees.len() {
        return Err("Cette contrée n'existe pas.".into());
    }
    let t = match planete.filter(|_| monde.contrees[contree].region.is_some()) {
        Some(p) => terrain::terrain_planete(&monde, contree, &p, Some(p.saison(1.0, jour))),
        None => terrain::terrain(&monde, contree, graine),
    };
    Ok(Terrain { cote: t.taille as u32, details: json!(t).to_string(), pixels: t.pixels })
}

/// Fiche d'un personnage ou d'un lieu (« habitant:3 »), pour l'ouvrir depuis le jeu.
pub fn fiche_de(cle: String) -> Result<Option<String>, String> {
    lire(|s| Ok(s.roman.fiche(&cle).map(String::from)))
}

/// Modèles de fiches de Questarium, pour un dossier de modèles encore vide.
pub fn poser_modeles(dossier: String) -> Result<(), String> {
    roman::poser_modeles_communs(Path::new(&dossier)).map_err(texte)
}

pub fn renommer_partie(dossier: String, titre: String) -> Result<(), String> {
    // Une partie de la 0.2 devient d'abord un roman.
    Session::ouvrir(Path::new(&dossier)).map_err(texte)?;
    roman::renommer(Path::new(&dossier), &titre).map_err(texte)
}

/// Ferme la partie : ses fichiers peuvent être synchronisés, déplacés ou modifiés.
#[frb(sync)]
pub fn fermer_partie() {
    *verrou() = None;
}

/// Trois débuts d'aventure (messages JSON pour l'IA). `options` : comme pour une nouvelle partie.
pub fn demande_debuts(options: String, idee: String) -> Result<String, String> {
    let o: Options = serde_json::from_str(&options).map_err(texte)?;
    Ok(json!(ia::demande_debuts(&o, &idee).ok_or("Thème inconnu.")?).to_string())
}

#[frb(sync)]
pub fn lire_debuts(reponse: String) -> Vec<String> {
    ia::lire_debuts(&reponse)
}

/// Effets possibles d'une action libre, avec leur description (JSON).
#[frb(sync)]
pub fn effets_possibles(combat: bool) -> String {
    let l: &[(GenreEffet, &str)] = if combat { &GenreEffet::COMBAT } else { &GenreEffet::MONDE };
    json!(l.iter().map(|(g, d)| json!({ "type": g, "description": d })).collect::<Vec<_>>()).to_string()
}

/// Sauvegardes précédentes, de la plus récente à la plus ancienne (JSON).
pub fn sauvegardes() -> Result<String, String> {
    let v = verrou();
    let s = v.as_ref().ok_or("Aucune partie n'est ouverte.")?;
    let l: Vec<_> = s.sauvegardes().map_err(texte)?.into_iter().map(|(_, jour, lieu)| json!({ "jour": jour, "lieu": lieu })).collect();
    Ok(json!(l).to_string())
}

pub fn restaurer(numero: u32) -> Result<String, String> {
    avec(|s| s.restaurer(numero as usize).map_err(texte))
}

/// Messages pour que l'IA invente ou complète le personnage `numero` d'une nouvelle partie (JSON).
pub fn demande_personnage(options: String, numero: u32, idee: String) -> Result<String, String> {
    let o: Options = serde_json::from_str(&options).map_err(texte)?;
    Ok(json!(ia::demande_personnage(&o, numero as usize, &idee).ok_or("Personnage inconnu.")?).to_string())
}

/// Le personnage proposé, ramené dans les règles (JSON), ou `None` si la réponse est illisible.
pub fn lire_personnage(options: String, numero: u32, reponse: String) -> Result<Option<String>, String> {
    let o: Options = serde_json::from_str(&options).map_err(texte)?;
    Ok(ia::lire_personnage(&o, numero as usize, &reponse).map(|f| json!(f).to_string()))
}

// ---------------------------------------------------------------- la planète

fn image(i: questarium_noyau::planete::Image, details: serde_json::Value) -> Terrain {
    Terrain { cote: i.large as u32, pixels: i.pixels, details: details.to_string() }
}

/// Ce que l'écran pose sur la planète (JSON) ; « null » pour une aventure sans planète.
pub fn atlas() -> Result<String, String> {
    lire(|s| Ok(atlas::atlas(&s.partie).to_string()))
}

fn regard() -> Result<atlas::Regard, String> {
    lire(|s| atlas::Regard::de(&s.partie).ok_or("Cette aventure n'a pas de planète.".into()))
}

/// Un carré de planète : son coin, son côté en unités, et sa taille en points.
pub fn tuile(x: f64, y: f64, cote: f64, taille: u32, brume: bool) -> Result<Terrain, String> {
    Ok(image(regard()?.tuile(x as f32, y as f32, cote as f32, taille.min(1024) as usize, brume), json!(null)))
}

/// La planète vue de l'espace, tournée vers ce point.
pub fn globe(x: f64, y: f64, rayon: f64, taille: u32, brume: bool) -> Result<Terrain, String> {
    Ok(image(regard()?.globe(x as f32, y as f32, rayon as f32, taille.min(2048) as usize, brume), json!(null)))
}

/// Pourquoi cet endroit est comme il est.
pub fn expliquer(x: f64, y: f64, brume: bool) -> Result<Option<String>, String> {
    lire(|s| Ok(atlas::expliquer(&s.partie, x as f32, y as f32, brume)))
}

pub fn nommer_lieu(lieu: u32, nom: String) -> Result<String, String> {
    avec(|s| s.changer(|p| p.nommer_lieu(lieu as usize, &nom)).map_err(texte))
}

/// Un nom vide retire le repère.
pub fn nommer_repere(x: i32, y: i32, nom: String) -> Result<String, String> {
    avec(|s| s.changer(|p| p.nommer_repere(x, y, &nom)).map_err(texte))
}

/// Les réglages propres à une région (JSON : clé, valeur).
pub fn regler_zone(contree: u32, reglages: String) -> Result<String, String> {
    let r = serde_json::from_str(&reglages).map_err(texte)?;
    avec(|s| s.changer(|p| p.regler_zone(contree as usize, r)).map_err(texte))
}

// ---------------------------------------------------------------- le paysage en trois dimensions

/// Ouvre la prise locale du programme 3D. Le premier message donne son numéro et son mot de passe
/// (JSON : t, port, cle) ; les suivants, ce que le groupe fait en marchant.
pub fn ouvrir_paysage(options: String, evenements: StreamSink<String>) -> Result<(), String> {
    lire(|s| s.partie.peut_marcher().map_err(texte))?;
    let evenements = std::sync::Arc::new(evenements);
    let e = evenements.clone();
    let (port, cle) = crate::serveur3d::ouvrir(serde_json::from_str(&options).map_err(texte)?, std::sync::Arc::new(move |m| { let _ = e.add(m); }))?;
    let _ = evenements.add(json!({ "t": "pret", "port": port, "cle": cle }).to_string());
    Ok(())
}
pub fn fermer_paysage() {
    crate::serveur3d::fermer();
}
/// La partie a changé ailleurs : le programme 3D doit le savoir. `retour` : on y revient, à l'endroit
/// où la partie a laissé le groupe.
pub fn rafraichir_paysage(retour: bool) {
    crate::serveur3d::rafraichir(retour);
}

// ---------------------------------------------------------------- les portraits

/// Les traits qui se règlent sous un portrait (JSON : clé, nom, valeurs).
#[frb(sync)]
pub fn traits_possibles() -> String {
    json!(apparence::TRAITS).to_string()
}

/// Les traits d'un portrait (JSON) : la main du joueur, les mots de la description, puis l'IA.
#[frb(sync)]
pub fn traits_de(description: String, main: String, ia: String) -> String {
    let lire = |s: &str| serde_json::from_str(s).unwrap_or_default();
    json!(apparence::complets(&lire(&main), &description, &lire(&ia))).to_string()
}

/// `cible` : « heros:0 » ou « habitant:3 ».
pub fn regler_apparence(cible: String, traits: String) -> Result<String, String> {
    let t = serde_json::from_str(&traits).map_err(texte)?;
    avec(|s| s.changer(|p| p.regler_apparence(&cible, t)).map_err(texte))
}

// ---------------------------------------------------------------- les règles du jeu

/// Toutes les valeurs internes, avec leurs limites (JSON).
#[frb(sync)]
pub fn catalogue_regles() -> String {
    json!(reglementation::CATALOGUE).to_string()
}

fn lire_apercu(regles: &str, difficulte: &str) -> Result<(reglementation::Regles, questarium_noyau::regles::Difficulte), String> {
    Ok((serde_json::from_str(regles).map_err(texte)?, serde_json::from_value(json!(difficulte)).map_err(texte)?))
}

/// Ce que donneraient ces règles : la planète, puis la première région.
pub struct ApercuMonde {
    pub planete: Terrain,
    pub region: Terrain,
    pub details: String,
}

pub fn apercu_monde(theme: String, graine: u64, type_monde: String, difficulte: String, regles: String) -> Result<ApercuMonde, String> {
    let (r, d) = lire_apercu(&regles, &difficulte)?;
    let genre = serde_json::from_value(json!(type_monde)).map_err(texte)?;
    let (plan, t, details) = atlas::apercu_monde(&theme, graine, genre, d, &r).map_err(texte)?;
    Ok(ApercuMonde { planete: image(plan, json!(null)), region: Terrain { cote: t.taille as u32, details: json!(t).to_string(), pixels: t.pixels }, details: details.to_string() })
}

/// Un donjon entier, tel que ces règles en feraient (JSON, comme celui de la partie).
pub fn apercu_donjon(graine: u64, difficulte: String, regles: String) -> Result<String, String> {
    let (r, d) = lire_apercu(&regles, &difficulte)?;
    Ok(atlas::apercu_donjon(graine, d, &r).to_string())
}

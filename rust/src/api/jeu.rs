//! Pont entre l'interface et le noyau. Une seule partie est ouverte à la fois.
//! Les échanges se font en JSON : l'écran affiche ce qu'on lui donne et renvoie
//! telle quelle l'action choisie.
use flutter_rust_bridge::frb;
use questarium_noyau::ia;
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
    v.to_string()
}

fn avec(f: impl FnOnce(&mut Session) -> Result<(), String>) -> Result<String, String> {
    let mut v = verrou();
    let s = v.as_mut().ok_or("Aucune partie n'est ouverte.")?;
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
    json!(Theme::integres()).to_string()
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

fn lire<T>(f: impl FnOnce(&Session) -> Result<T, String>) -> Result<T, String> {
    f(verrou().as_ref().ok_or("Aucune partie n'est ouverte.")?)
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
pub fn demande_recit(reprise: Option<u64>, taille: u32) -> Result<Option<String>, String> {
    lire(|s| Ok(ia::demande_recit(&s.partie, &s.journal, reprise, taille as usize).map(|d| json!(d).to_string())))
}

pub fn raconter(recit: String, depuis: u64) -> Result<String, String> {
    avec(|s| s.raconter(&ia::nettoyer_recit(&recit), depuis).map_err(texte))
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

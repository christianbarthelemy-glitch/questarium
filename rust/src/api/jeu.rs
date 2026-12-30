//! Pont entre l'interface et le noyau. Une seule partie est ouverte à la fois.
//! Les échanges se font en JSON : l'écran affiche ce qu'on lui donne et renvoie
//! telle quelle l'action choisie.
use flutter_rust_bridge::frb;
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

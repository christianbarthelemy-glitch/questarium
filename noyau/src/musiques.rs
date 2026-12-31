//! Les musiques copiées avec une aventure, dans `<aventure>/.musiques/`, suivent sa sauvegarde.
//!
//! Elles voyagent à part : la synchronisation ordinaire ignore ce dossier (son nom commence par
//! un point) et ne charge donc pas des centaines de mégaoctets d'un coup. Un envoi qui échoue
//! ne bloque jamais la sauvegarde de la partie. La liste des fichiers voulus est dans
//! `partie/aventure.json`, qui est synchronisé avec le reste.
use crate::Resultat;
use crate::sauvegarde::ecrire_atomique;
use atelier_noyau::synchro::Distant;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

pub const DOSSIER: &str = ".musiques";

/// Ce que cet appareil a déjà échangé avec ce cloud. Rangé hors du dossier des parties.
#[derive(Default, Serialize, Deserialize)]
struct Etat {
    cloud: String,
    connus: BTreeSet<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rapport {
    pub envoyes: usize,
    pub recus: usize,
    /// Premier problème rencontré ; les autres fichiers ont continué.
    pub erreur: Option<String>,
}

/// Un chemin de la liste, venu d'un fichier synchronisé, ne sort jamais du dossier des musiques.
fn sur(chemin: &str) -> bool {
    !chemin.is_empty() && !chemin.contains(['\\', ':']) && chemin.split('/').all(|s| !s.is_empty() && !s.starts_with('.'))
}

/// Fichiers voulus par une aventure, avec leur taille ; `None` si ses réglages sont illisibles.
fn voulus(partie: &Path) -> Option<BTreeMap<String, u64>> {
    let v: serde_json::Value = serde_json::from_slice(&fs::read(partie.join("partie/aventure.json")).ok()?).ok()?;
    let l = v["musique"]["fichiers"].as_object().into_iter().flatten();
    Some(l.filter(|(c, _)| sur(c)).filter_map(|(c, t)| Some((c.clone(), t.as_u64()?))).collect())
}

/// À lancer après la synchronisation ordinaire. `suivi` reçoit l'avancement : faits, total.
pub fn synchroniser(racine: &Path, distant: &impl Distant, etat: &Path, suivi: &dyn Fn(usize, usize)) -> Resultat<Rapport> {
    let mut e: Etat = fs::read(etat).ok().and_then(|t| serde_json::from_slice(&t).ok()).unwrap_or_default();
    if e.cloud != distant.identite() {
        e = Etat { cloud: distant.identite(), connus: BTreeSet::new() };
    }
    let garder = |e: &Etat| -> Resultat<()> { ecrire_atomique(etat, &serde_json::to_vec(e)?) };
    let mut r = Rapport::default();
    let mut tous: BTreeMap<String, u64> = BTreeMap::new();
    let mut illisible = false;
    for d in fs::read_dir(racine)?.filter_map(Result::ok).filter(|d| d.path().join("partie/aventure.json").exists()) {
        let Some(nom) = d.file_name().to_str().map(String::from) else { continue };
        let Some(v) = voulus(&d.path()) else {
            illisible = true;
            continue;
        };
        tous.extend(v.into_iter().map(|(c, t)| (format!("{nom}/{DOSSIER}/{c}"), t)));
    }

    // Ce que plus aucune aventure ne demande : retiré ici et sur le cloud. Dans le doute, tout est gardé.
    let vieux: Vec<String> = e.connus.iter().filter(|c| !illisible && !tous.contains_key(*c)).cloned().collect();
    for c in vieux {
        if let Err(x) = distant.supprimer(&c) {
            r.erreur.get_or_insert(x.to_string());
            continue;
        }
        let f = racine.join(&c);
        let _ = fs::remove_file(&f);
        // Les dossiers vides s'en vont avec ; un dossier où il reste quelque chose refuse.
        for p in f.ancestors().skip(1).take_while(|p| p.starts_with(racine) && *p != racine && p.to_string_lossy().contains(DOSSIER)) {
            let _ = fs::remove_dir(p);
        }
        e.connus.remove(&c);
        garder(&e)?;
    }

    let present = |c: &str, taille: u64| fs::metadata(racine.join(c)).is_ok_and(|m| m.len() == taille);
    let a_faire: Vec<(&String, u64)> = tous.iter().map(|(c, t)| (c, *t)).filter(|(c, t)| !e.connus.contains(*c) || !present(c, *t)).collect();
    let total = a_faire.len();
    for (i, (c, taille)) in a_faire.into_iter().enumerate() {
        suivi(i, total);
        let fait = if present(c, taille) {
            fs::read(racine.join(c)).map_err(atelier_noyau::Erreur::from).and_then(|d| distant.ecrire(c, &d)).map(|()| {
                r.envoyes += 1;
                true
            })
        } else {
            // Pas encore envoyé par l'autre appareil, ou envoi en cours : ce sera pour la prochaine fois.
            distant.lire_si_present(c).and_then(|d| match d.filter(|d| d.len() as u64 == taille) {
                None => Ok(false),
                Some(d) => {
                    let f = racine.join(c);
                    fs::create_dir_all(f.parent().unwrap())?;
                    let partiel = f.with_file_name(format!(".{}.partiel", f.file_name().unwrap().to_string_lossy()));
                    fs::write(&partiel, d)?;
                    fs::rename(&partiel, &f)?;
                    r.recus += 1;
                    Ok(true)
                }
            })
        };
        match fait {
            Ok(true) => {
                e.connus.insert(c.clone());
                garder(&e)?;
            }
            Ok(false) => {}
            Err(x) => {
                r.erreur.get_or_insert(x.to_string());
            }
        }
    }
    suivi(total, total);
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use atelier_noyau::synchro::EntreeDistante;
    use std::cell::{Cell, RefCell};

    #[derive(Default)]
    struct Faux {
        fichiers: RefCell<BTreeMap<String, Vec<u8>>>,
        panne: Cell<bool>,
    }
    impl Distant for Faux {
        fn lister(&self) -> atelier_noyau::Resultat<BTreeMap<String, EntreeDistante>> {
            unreachable!()
        }
        fn lire(&self, c: &str) -> atelier_noyau::Resultat<Vec<u8>> {
            Ok(self.fichiers.borrow()[c].clone())
        }
        fn lire_si_present(&self, c: &str) -> atelier_noyau::Resultat<Option<Vec<u8>>> {
            Ok(self.fichiers.borrow().get(c).cloned())
        }
        fn ecrire(&self, c: &str, d: &[u8]) -> atelier_noyau::Resultat<()> {
            if self.panne.get() && c.ends_with("b.mp3") {
                return Err(atelier_noyau::Erreur::Autre("coupure".into()));
            }
            self.fichiers.borrow_mut().insert(c.into(), d.into());
            Ok(())
        }
        fn supprimer(&self, c: &str) -> atelier_noyau::Resultat<()> {
            self.fichiers.borrow_mut().remove(c);
            Ok(())
        }
        fn identite(&self) -> String {
            "faux".into()
        }
    }

    fn aventure(racine: &Path, fichiers: serde_json::Value) {
        fs::create_dir_all(racine.join("Val/partie")).unwrap();
        fs::write(racine.join("Val/partie/aventure.json"), serde_json::json!({"musique": {"fichiers": fichiers}}).to_string()).unwrap();
    }

    #[test]
    fn d_un_appareil_a_l_autre() {
        let (a, b, reg) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let cloud = Faux::default();
        let faire = |r: &Path, nom: &str| synchroniser(r, &cloud, &reg.path().join(nom), &|_, _| {}).unwrap();
        let liste = serde_json::json!({"Forêt/a.mp3": 3, "Forêt/b.mp3": 4, "../../mechant.mp3": 3, "c.mp3": 5});
        aventure(a.path(), liste.clone());
        fs::create_dir_all(a.path().join("Val/.musiques/Forêt")).unwrap();
        fs::write(a.path().join("Val/.musiques/Forêt/a.mp3"), "aaa").unwrap();
        fs::write(a.path().join("Val/.musiques/Forêt/b.mp3"), "bbbb").unwrap();

        // Une panne sur un fichier n'arrête pas les autres, et se rattrape.
        cloud.panne.set(true);
        let r = faire(a.path(), "a");
        assert!(r.envoyes == 1 && r.erreur.unwrap().contains("coupure"));
        cloud.panne.set(false);
        assert_eq!(faire(a.path(), "a"), Rapport { envoyes: 1, ..Rapport::default() });
        assert_eq!(faire(a.path(), "a"), Rapport::default());

        aventure(b.path(), liste);
        assert_eq!(faire(b.path(), "b"), Rapport { recus: 2, ..Rapport::default() });
        assert_eq!(fs::read(b.path().join("Val/.musiques/Forêt/b.mp3")).unwrap(), b"bbbb");
        assert_eq!(faire(b.path(), "b"), Rapport::default());

        // Des réglages illisibles ne font rien effacer.
        fs::write(b.path().join("Val/partie/aventure.json"), "{").unwrap();
        assert_eq!(faire(b.path(), "b"), Rapport::default());
        assert_eq!(cloud.fichiers.borrow().len(), 2);

        // Retirées sur un appareil, elles partent du cloud puis de l'autre, sans toucher au reste.
        aventure(a.path(), serde_json::Value::Null);
        aventure(b.path(), serde_json::Value::Null);
        fs::write(b.path().join("Val/.musiques/a moi.mp3"), "x").unwrap();
        faire(a.path(), "a");
        faire(b.path(), "b");
        assert!(cloud.fichiers.borrow().is_empty() && !a.path().join("Val/.musiques").exists());
        assert!(b.path().join("Val/.musiques/a moi.mp3").exists() && !b.path().join("Val/.musiques/Forêt").exists());
    }
}

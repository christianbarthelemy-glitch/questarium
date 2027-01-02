//! Le programme 3D est un client : il demande le pays et dit où est le groupe ; la partie reste ici.
//! On se parle par une prise locale, avec un mot de passe tiré à chaque ouverture : rien ne sort de
//! l'appareil, et aucun autre programme ne peut s'y brancher.
//!
//! Le client envoie des lignes de JSON. On lui répond par des paquets : longueur (4 octets), sorte
//! (1 octet), numéro de la demande (4 octets), puis le contenu.
use crate::api::jeu::{avec, lire};
use questarium_noyau::paysage::Paysage;
use questarium_noyau::planete::Saison;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

type Sortie = Arc<Mutex<TcpStream>>;
/// Ce qui part vers l'application : du JSON.
pub type Annonce = Arc<dyn Fn(String) + Send + Sync>;

struct Ouvert {
    arret: Arc<AtomicBool>,
    clients: Arc<Mutex<Vec<Sortie>>>,
    options: Arc<Mutex<Value>>,
}
static OUVERT: Mutex<Option<Ouvert>> = Mutex::new(None);
/// Le dernier pays calculé, avec ce dont il dépend.
#[allow(clippy::type_complexity)]
static PAYS: Mutex<Option<((u64, usize, Saison), Arc<Paysage>)>> = Mutex::new(None);

fn garde<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn pays() -> Result<Arc<Paysage>, String> {
    let (cle, partie) = lire(|s| {
        let p = &s.partie;
        Ok(((p.graine, p.monde.lieux[p.lieu].contree, p.temps().saison), p.clone()))
    })?;
    let mut g = garde(&PAYS);
    if let Some((k, p)) = g.as_ref() {
        if *k == cle {
            return Ok(p.clone());
        }
    }
    let p = Arc::new(Paysage::de(&partie).ok_or("Ce pays n'existe pas en trois dimensions.")?);
    *g = Some((cle, p.clone()));
    Ok(p)
}

/// Ce que le programme 3D doit savoir de la partie.
fn etat(options: &Value) -> Result<Value, String> {
    let pays = pays()?;
    lire(|s| {
        let p = &s.partie;
        let (t, contree) = (p.temps(), p.monde.lieux[p.lieu].contree);
        let depart = pays.place(p.lieu).unwrap_or_default();
        let (x, z) = p.marche.map_or((depart.0, depart.1 + 17.0), |m| (m.x, m.z));
        let donneurs: Vec<usize> = p.monde.quetes.iter().filter(|q| q.etat == questarium_noyau::monde::EtatQuete::Accomplie).map(|q| p.monde.habitants[q.donneur].lieu).collect();
        let lieux: Vec<Value> = p.monde.lieux.iter().enumerate().filter(|(_, l)| l.contree == contree).filter_map(|(i, l)| {
            let (x, z) = pays.place(i)?;
            let quete = donneurs.contains(&i) || l.donjon.is_some_and(|d| p.monde.quetes.iter().any(|q| q.donjon == d && q.etat == questarium_noyau::monde::EtatQuete::Acceptee));
            Some(json!({
                "id": i, "x": x, "z": z, "y": pays.sol(x, z).z, "genre": l.genre, "connu": l.connu, "visite": l.visite, "donjon": l.donjon.is_some(),
                "nom": if l.connu { l.nom.as_str() } else { "" }, "sorte": if l.connu { l.sorte.as_str() } else { "" }, "quete": quete && l.connu,
            }))
        }).collect();
        let recits: Vec<&str> = s.journal.iter().rev().filter(|e| matches!(e.genre, questarium_noyau::partie::GenreEntree::Conte | questarium_noyau::partie::GenreEntree::Recit | questarium_noyau::partie::GenreEntree::Info)).take(6).map(|e| e.texte.as_str()).collect();
        let (_, sy) = p.ici_sur_la_planete();
        Ok(json!({
            "x": x, "z": z, "lieu": p.lieu, "en_marche": p.marche.is_some(), "ou": p.ou_suis_je(), "etendue": pays.etendue, "contree": p.monde.contrees[contree].nom,
            "cle": format!("{}-{contree}-{}", p.graine, t.saison.nom()),
            "jour": p.jour(), "minutes": p.minutes % 1440, "lever": t.lever, "coucher": t.coucher, "latitude": p.planete().map(|q| q.latitude(sy as f32)), "saison": t.saison.nom(), "meteo": p.meteo, "degres": t.degres,
            "metres_par_heure": questarium_noyau::paysage::METRES_PAR_HEURE, "derniere": s.journal.last().map(|e| e.n),
            "arret": if p.combat.is_some() || p.menace.is_some() { "danger" } else if p.perdue { "fin" } else if p.peut_marcher().is_err() { "non" } else { "" },
            "lieux": lieux, "recits": recits, "options": options,
            "groupe": p.groupe.iter().filter(|h| h.vivant()).map(|h| json!({ "nom": h.nom, "pv": h.pv, "pv_max": h.pv_max(), "besoins": questarium_noyau::besoins::actifs().then(|| h.besoins.niveaux()) })).collect::<Vec<_>>(),
        }))
    })
}

fn envoyer(s: &Sortie, sorte: u8, numero: u32, contenu: &[u8]) {
    let mut v = Vec::with_capacity(9 + contenu.len());
    v.extend((5 + contenu.len() as u32).to_le_bytes());
    v.push(sorte);
    v.extend(numero.to_le_bytes());
    v.extend(contenu);
    let _ = garde(s).write_all(&v);
}

/// Mémoire que l'application peut encore prendre, en Mo.
fn memoire_libre() -> u64 {
    #[cfg(target_os = "ios")]
    {
        extern "C" {
            fn os_proc_available_memory() -> usize;
        }
        // Sans argument ni effet : une simple mesure du système.
        return unsafe { os_proc_available_memory() } as u64 / 1_048_576;
    }
    #[cfg(not(target_os = "ios"))]
    {
        sysinfo::System::new().map_or(0, |mut s| {
            s.refresh_memory();
            s.available_memory() / 1_048_576
        })
    }
}

fn repondre(d: &Value, sortie: &Sortie, options: &Mutex<Value>, annoncer: &Annonce) -> Result<(), String> {
    let n = d["n"].as_u64().unwrap_or(0) as u32;
    let f = |k: &str| d[k].as_f64().unwrap_or(0.0) as f32;
    match d["t"].as_str().unwrap_or("") {
        "carre" => envoyer(sortie, b'C', n, &pays()?.carre(f("x"), f("z"), f("cote").clamp(8.0, 40_000.0), d["points"].as_u64().unwrap_or(32) as usize)),
        "pousses" => envoyer(sortie, b'P', n, &pays()?.pousses(f("x"), f("z"), f("cote").clamp(8.0, 1024.0), d["herbes"] == json!(true), d["part"].as_f64().unwrap_or(1.0) as f32)),
        "batisses" => envoyer(sortie, b'B', n, &pays()?.batisses(d["lieu"].as_u64().unwrap_or(u64::MAX) as usize)),
        "etat" => envoyer(sortie, b'E', n, etat(&garde(options))?.to_string().as_bytes()),
        "memoire" => envoyer(sortie, b'M', n, json!({ "libre": memoire_libre() }).to_string().as_bytes()),
        "marche" => {
            let lieu = d["lieu"].as_u64().map(|l| l as usize);
            if let Some(l) = lieu {
                let (x, z) = pays()?.place(l).ok_or("Ce lieu n'est pas ici.")?;
                if (x - f("x")).hypot(z - f("z")) > 130.0 {
                    return Err("Ce lieu est trop loin.".into());
                }
            }
            let vue = avec(|s| s.changer(|p| p.marcher(f("x"), f("z"), d["minutes"].as_i64().unwrap_or(0), lieu)).map_err(|e| e.to_string()))?;
            let e = etat(&garde(options))?;
            envoyer(sortie, b'E', n, e.to_string().as_bytes());
            let t = if lieu.is_some() { "entrer" } else if e["arret"] != json!("") { "danger" } else { "marche" };
            annoncer(format!("{{\"t\":\"{t}\",\"vue\":{vue}}}"));
        }
        "fermer" => annoncer(json!({ "t": "fermer" }).to_string()),
        "mesures" => annoncer(json!({ "t": "mesures", "mesures": d["mesures"] }).to_string()),
        "reglage" => {
            if let (Some(k), Some(o)) = (d["cle"].as_str(), garde(options).as_object_mut()) {
                o.insert(k.into(), d["valeur"].clone());
            }
            annoncer(json!({ "t": "reglage", "cle": d["cle"], "valeur": d["valeur"] }).to_string());
        }
        _ => {}
    }
    Ok(())
}

fn servir(flux: TcpStream, cle: &str, o: &Ouvert, annoncer: Annonce) {
    let _ = flux.set_nodelay(true);
    let Ok(copie) = flux.try_clone() else { return };
    let sortie: Sortie = Arc::new(Mutex::new(copie));
    let mut lignes = BufReader::new(flux).lines();
    let bonjour = lignes.next().and_then(|l| l.ok()).and_then(|l| serde_json::from_str::<Value>(&l).ok());
    if bonjour.is_none_or(|b| b["t"] != json!("bonjour") || b["cle"] != json!(cle)) {
        return;
    }
    garde(&o.clients).push(sortie.clone());
    // Le pays se calcule à plusieurs ; les pas du groupe, dans l'ordre, sur un seul fil.
    let (vers_pays, pays_recus) = channel::<Value>();
    let (vers_jeu, jeu_recus) = channel::<Value>();
    let pays_recus = Arc::new(Mutex::new(pays_recus));
    let ouvrier = |r: Arc<Mutex<Receiver<Value>>>| {
        let (sortie, options, annoncer) = (sortie.clone(), o.options.clone(), annoncer.clone());
        std::thread::spawn(move || loop {
            let Ok(d) = ({ let g = garde(&r); g.recv() }) else { return };
            if let Err(e) = repondre(&d, &sortie, &options, &annoncer) {
                envoyer(&sortie, b'X', d["n"].as_u64().unwrap_or(0) as u32, e.as_bytes());
            }
        });
    };
    for _ in 0..std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 3) {
        ouvrier(pays_recus.clone());
    }
    ouvrier(Arc::new(Mutex::new(jeu_recus)));
    let trier = |d: Value, a: &Sender<Value>, b: &Sender<Value>| matches!(d["t"].as_str(), Some("carre" | "pousses" | "batisses")).then(|| a.send(d.clone()).is_ok()).unwrap_or_else(|| b.send(d).is_ok());
    for l in lignes {
        let Ok(l) = l else { break };
        if o.arret.load(Ordering::Relaxed) {
            break;
        }
        if let Ok(d) = serde_json::from_str::<Value>(&l) {
            trier(d, &vers_pays, &vers_jeu);
        }
    }
    garde(&o.clients).retain(|c| !Arc::ptr_eq(c, &sortie));
    annoncer(json!({ "t": "parti" }).to_string());
}

/// Ouvre la prise et rend son numéro et son mot de passe.
pub fn ouvrir(options: Value, annoncer: Annonce) -> Result<(u16, String), String> {
    fermer();
    let ecoute = TcpListener::bind(("127.0.0.1", 0)).map_err(|e| e.to_string())?;
    let port = ecoute.local_addr().map_err(|e| e.to_string())?.port();
    let mut cle = String::new();
    for _ in 0..4 {
        // Le hasard du système, par la graine des tables de hachage.
        use std::hash::{BuildHasher, Hasher};
        cle.push_str(&format!("{:016x}", std::collections::hash_map::RandomState::new().build_hasher().finish()));
    }
    let nouveau = || Ouvert { arret: Arc::new(AtomicBool::new(false)), clients: Default::default(), options: Arc::new(Mutex::new(options.clone())) };
    let o = nouveau();
    let fil = Ouvert { arret: o.arret.clone(), clients: o.clients.clone(), options: o.options.clone() };
    *garde(&OUVERT) = Some(o);
    let secret = cle.clone();
    std::thread::spawn(move || {
        let fil = Arc::new(fil);
        for c in ecoute.incoming() {
            if fil.arret.load(Ordering::Relaxed) {
                return;
            }
            let Ok(c) = c else { continue };
            let (fil, secret, annoncer) = (fil.clone(), secret.clone(), annoncer.clone());
            std::thread::spawn(move || servir(c, &secret, &fil, annoncer));
        }
    });
    // On prépare le pays sans attendre qu'on le demande.
    std::thread::spawn(|| { let _ = pays(); });
    garde(&PORT).replace(port);
    Ok((port, cle))
}
static PORT: Mutex<Option<u16>> = Mutex::new(None);

pub fn fermer() {
    if let Some(o) = garde(&OUVERT).take() {
        o.arret.store(true, Ordering::Relaxed);
        for c in garde(&o.clients).drain(..) {
            let _ = garde(&c).shutdown(std::net::Shutdown::Both);
        }
        // Réveille le fil qui attend un visiteur, pour qu'il s'arrête.
        if let Some(p) = garde(&PORT).take() {
            let _ = TcpStream::connect(("127.0.0.1", p));
        }
    }
}

/// La partie a changé en dehors de la 3D (un récit est arrivé, on sort d'un lieu) : on le dit.
pub fn rafraichir(retour: bool) {
    let (clients, options) = match garde(&OUVERT).as_ref() {
        Some(o) => (o.clients.clone(), o.options.clone()),
        None => return,
    };
    let e = match etat(&garde(&options)) { Ok(e) => e.to_string(), Err(_) => return };
    let l: Vec<Sortie> = garde(&clients).clone();
    l.iter().for_each(|c| envoyer(c, if retour { b'O' } else { b'E' }, 0, e.as_bytes()));
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Sert une partie neuve au programme 3D, sans l'application : `PAYS_ESSAI=graine,x,z,minutes`.
    #[test]
    #[ignore = "ouvre une prise et attend un visiteur"]
    fn servir_un_essai() {
        let v: Vec<f64> = std::env::var("PAYS_ESSAI").unwrap_or("4242".into()).split(',').map(|x| x.parse().unwrap()).collect();
        let racine = std::env::temp_dir().join(format!("pays-{}", std::process::id()));
        let o = json!({ "titre": "Essai", "theme": "medieval-fantastique", "tonalite": "serieuse", "difficulte": "normal", "mort_definitive": false, "groupe": [{ "nom": "Mahaut", "archetype": "guerrier" }], "graine": v[0] as u64,
            "regles": { "valeurs": { "besoins": 1, "danger_route": 0 } } });
        crate::api::jeu::nouvelle_partie(racine.display().to_string(), o.to_string(), v[0] as u64).unwrap();
        if v.len() > 2 {
            let m = v.get(3).copied().unwrap_or(0.0) as i64;
            for k in 0..=m / 240 {
                avec(|s| s.changer(|p| p.marcher(v[1] as f32, v[2] as f32, (m - 240 * k).min(240), None)).map_err(|e| e.to_string())).unwrap();
            }
        }
        let parti = Arc::new(AtomicBool::new(false));
        let p = parti.clone();
        let (port, cle) = ouvrir(json!({ "qualite": 1, "mesures": true }), Arc::new(move |m: String| {
            println!("ANNONCE {}", m.chars().take(300).collect::<String>());
            if m.contains("\"parti\"") { p.store(true, Ordering::Relaxed); }
        })).unwrap();
        std::fs::write(std::env::var("PAYS_SORTIE").unwrap_or("/tmp/pays.txt".into()), format!("{port} {cle}")).unwrap();
        for _ in 0..3000 {
            if parti.load(Ordering::Relaxed) { break; }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        let _ = std::fs::remove_dir_all(racine);
    }
}

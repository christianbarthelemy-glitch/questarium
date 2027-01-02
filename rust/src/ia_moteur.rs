//! Moteur de l'IA locale (llama.cpp), utilisé par `api::ia`. Repris de Graphiarium.

use crate::api::ia::{FragmentIa, InfosModele, MessageIa};
use crate::frb_generated::StreamSink;
use llama_cpp_2::context::params::LlamaContextParams;
use llama_cpp_2::context::LlamaContext;
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::model::{LlamaChatMessage, LlamaModel};
use llama_cpp_2::mtmd::{MtmdBitmap, MtmdContext, MtmdContextParams, MtmdInputText};
use llama_cpp_2::sampling::LlamaSampler;
use llama_cpp_2::token::LlamaToken;
use std::ffi::CString;
use std::num::NonZeroU32;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Mutex, OnceLock};

pub static ANNULER: AtomicBool = AtomicBool::new(false);

pub enum Tache {
    Charger {
        modele: String,
        projection: Option<String>,
        contexte: u32,
        puce: bool,
        reponse: Sender<Result<InfosModele, String>>,
    },
    Generer {
        messages: Vec<MessageIa>,
        image: Option<String>,
        max_jetons: u32,
        temperature: f32,
        sortie: StreamSink<FragmentIa>,
    },
    Decharger,
}

pub fn travailleur() -> &'static Mutex<Sender<Tache>> {
    static T: OnceLock<Mutex<Sender<Tache>>> = OnceLock::new();
    T.get_or_init(|| {
        let (tx, rx) = channel::<Tache>();
        std::thread::Builder::new()
            .name("ia-locale".into())
            .stack_size(16 * 1024 * 1024)
            .spawn(move || {
                let backend = match LlamaBackend::init() {
                    Ok(b) => b,
                    Err(_) => return,
                };
                crate::ia_journal::ecouter();
                let mut charge: Option<Charge> = None;
                for tache in rx {
                    match tache {
                        Tache::Charger { modele, projection, contexte, puce, reponse } => {
                            charge = None; // libère l'ancien modèle avant d'en charger un autre
                            match charger(&backend, &modele, projection.as_deref(), contexte, puce) {
                                Ok(c) => {
                                    let infos = c.infos();
                                    charge = Some(c);
                                    let _ = reponse.send(Ok(infos));
                                }
                                Err(e) => {
                                    let _ = reponse.send(Err(e));
                                }
                            }
                        }
                        Tache::Generer { messages, image, max_jetons, temperature, sortie } => {
                            let resultat = match &mut charge {
                                Some(c) => c.generer(&backend, &messages, image.as_deref(), max_jetons, temperature, &mut |f| {
                                    let _ = sortie.add(f);
                                }),
                                None => Err("aucun modèle chargé".into()),
                            };
                            let _ = sortie.add(FragmentIa { texte: String::new(), fini: true, erreur: resultat.err(), jetons_consigne: 0 });
                        }
                        Tache::Decharger => charge = None,
                    }
                }
            })
            .expect("fil de l'IA");
        Mutex::new(tx)
    })
}

pub struct Charge {
    /// Doit rester le premier champ : il est ainsi détruit avant le modèle, dont il dépend.
    garde: Option<Garde>,
    model: LlamaModel,
    mtmd: Option<MtmdContext>,
    nom: String,
    contexte: u32,
    gabarit: Option<String>,
    /// La puce graphique utilisée ; vide : le processeur seul.
    puce: String,
}

/// Un iPad manque de mémoire et lit vite : rien n'y est gardé d'une demande à l'autre.
const GARDER: bool = cfg!(target_os = "linux");

/// Consignes gardées : l'IA comprend une action, puis la raconte, et chacune commence autrement.
const PLACES: usize = 2;

/// Ce que l'IA a déjà lu, pour ne relire à la demande suivante que ce qui a changé.
struct Garde {
    ctx: LlamaContext<'static>,
    lus: [Vec<LlamaToken>; PLACES],
    /// La place servie en dernier.
    derniere: usize,
}

impl Garde {
    /// Choisit la place dont le début ressemble le plus à `jetons`, oublie le reste, et rend
    /// cette place et le nombre de jetons qu'il n'est pas utile de relire.
    fn preparer(&mut self, jetons: &[LlamaToken], reponse: usize, contexte: usize) -> Result<(usize, usize), String> {
        let (place, commun) = choisir_place(&self.lus, self.derniere, jetons);
        for p in 0..PLACES {
            let (debut, trop) = if p == place { (commun, true) } else { (0, self.lus[p].len() + jetons.len() + reponse > contexte) };
            if trop && self.lus[p].len() >= debut {
                self.ctx.clear_kv_cache_seq(Some(p as u32), Some(debut as u32), None).map_err(|e| e.to_string())?;
                self.lus[p].truncate(debut);
            }
        }
        self.derniere = place;
        Ok((place, commun))
    }
}

/// En dessous, mieux vaut garder l'autre consigne que réutiliser ce petit début.
const DEBUT_UTILE: usize = 64;

fn choisir_place(lus: &[Vec<LlamaToken>; PLACES], derniere: usize, jetons: &[LlamaToken]) -> (usize, usize) {
    // Le dernier jeton est toujours relu : c'est lui qui donne le début de la réponse.
    let commun = |l: &Vec<LlamaToken>| l.iter().zip(&jetons[..jetons.len().saturating_sub(1)]).take_while(|(a, b)| a == b).count();
    let (p, n) = (0..PLACES).map(|p| (p, commun(&lus[p]))).max_by_key(|x| x.1).unwrap_or((0, 0));
    if n >= DEBUT_UTILE {
        return (p, n);
    }
    let p = (0..PLACES).find(|p| lus[*p].is_empty()).unwrap_or((derniere + 1) % PLACES);
    (p, commun(&lus[p]))
}

/// Un calcul a échoué sur la puce graphique : jusqu'à la fermeture, le processeur prend le relais.
static PUCE_EN_PANNE: AtomicBool = AtomicBool::new(false);

/// Où faire travailler le modèle.
struct Puce {
    numero: usize,
    nom: String,
    libre: u64,
}

/// La carte graphique, sinon la puce intégrée au processeur (Linux, par Vulkan).
#[cfg(target_os = "linux")]
fn trouver_puce() -> Option<Puce> {
    use llama_cpp_2::LlamaBackendDeviceType::{Gpu, IntegratedGpu};
    let l = llama_cpp_2::list_llama_ggml_backend_devices();
    let d = l.iter().find(|d| d.device_type == Gpu).or_else(|| l.iter().find(|d| d.device_type == IntegratedGpu))?;
    Some(Puce { numero: d.index, nom: d.description.clone(), libre: d.memory_free as u64 })
}

/// Couches du modèle que la puce peut prendre : toutes, une partie, ou aucune si cela ne vaut
/// pas la peine. Tailles en octets ; `couches` compte celle de sortie.
fn couches_sur_puce(libre: u64, modele: u64, lecture: u64, couches: u32) -> u32 {
    const MARGE: u64 = 900_000_000; // les calculs, et l'affichage du bureau
    let place = libre.saturating_sub(MARGE);
    let n = (place as u128 * couches as u128 / (modele + lecture).max(1) as u128).min(couches as u128) as u32;
    if n * 4 < couches { 0 } else { n }
}

/// Charge le modèle, sur la puce graphique si c'est demandé et possible.
#[cfg(target_os = "linux")]
fn charger_poids(backend: &LlamaBackend, modele: &str, contexte: u32, puce: bool) -> Result<(LlamaModel, String), String> {
    let lire = |p: LlamaModelParams| LlamaModel::load_from_file(backend, modele, &p);
    if let Some(p) = (puce && !PUCE_EN_PANNE.load(Ordering::SeqCst)).then(trouver_puce).flatten() {
        let en_tete = lire(LlamaModelParams::default().with_vocab_only(true)).map_err(|e| format!("modèle illisible : {e}"))?;
        let couches = en_tete.n_layer() + 1;
        drop(en_tete);
        let taille = std::fs::metadata(modele).map_or(0, |m| m.len());
        // Environ 30 octets par jeton et par million d'octets de modèle : voir memoireNecessaire (modeles.dart).
        let lecture = taille / 1000 * contexte as u64 * 3 / 100;
        let n = couches_sur_puce(p.libre, taille, lecture, couches);
        if n > 0 {
            if let Ok(m) = LlamaModelParams::default().with_n_gpu_layers(n).with_devices(&[p.numero]).map_err(|e| e.to_string()).and_then(|x| lire(x).map_err(|e| e.to_string())) {
                let nom = if n < couches { format!("{} ({} %)", p.nom, n * 100 / couches) } else { p.nom };
                return Ok((m, nom));
            }
        }
    }
    // Une liste vide écarte vraiment la puce : sans elle, llama.cpp lui confierait encore une partie des calculs.
    let p = LlamaModelParams::default().with_n_gpu_layers(0).with_devices(&[]).map_err(|e| e.to_string())?;
    Ok((lire(p).map_err(|e| format!("modèle illisible : {e}"))?, String::new()))
}

#[cfg(not(target_os = "linux"))]
fn charger_poids(backend: &LlamaBackend, modele: &str, _contexte: u32, _puce: bool) -> Result<(LlamaModel, String), String> {
    let m = LlamaModel::load_from_file(backend, modele, &LlamaModelParams::default()).map_err(|e| format!("modèle illisible : {e}"))?;
    Ok((m, if cfg!(target_vendor = "apple") { "Metal".into() } else { String::new() }))
}

/// `puce` : utiliser la puce graphique s'il y en a une (Linux ; l'iPad l'utilise toujours).
pub fn charger(backend: &LlamaBackend, modele: &str, projection: Option<&str>, contexte: u32, puce: bool) -> Result<Charge, String> {
    let mut c = charger_sur(backend, modele, projection, contexte, puce)?;
    // La place des calculs n'est demandée qu'ici : si la puce n'en a pas assez, le processeur s'en charge.
    if GARDER && !c.puce.is_empty() {
        match c.ouvrir(backend) {
            Ok(g) => c.garde = Some(g),
            Err(_) => {
                drop(c);
                return charger_sur(backend, modele, projection, contexte, false);
            }
        }
    }
    Ok(c)
}

fn charger_sur(backend: &LlamaBackend, modele: &str, projection: Option<&str>, contexte: u32, puce: bool) -> Result<Charge, String> {
    if !Path::new(modele).exists() {
        return Err(format!("fichier introuvable : {modele}"));
    }
    let (model, puce) = charger_poids(backend, modele, contexte, puce)?;
    let mtmd = match projection.filter(|p| Path::new(p).exists()) {
        Some(p) => {
            let params = MtmdContextParams {
                use_gpu: false,
                print_timings: false,
                n_threads: fils(),
                media_marker: CString::new(llama_cpp_2::mtmd::mtmd_default_marker()).unwrap(),
                image_min_tokens: -1,
                image_max_tokens: -1,
            };
            Some(MtmdContext::init_from_file(p, &model, &params).map_err(|e| format!("projection d'images illisible : {e}"))?)
        }
        None => None,
    };
    let gabarit = model.chat_template(None).ok().and_then(|t| t.to_string().ok());
    let nom = model
        .meta_val_str("general.name")
        .unwrap_or_else(|_| Path::new(modele).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default());
    let contexte = contexte.clamp(512, model.n_ctx_train().max(512));
    Ok(Charge { garde: None, model, mtmd, nom, contexte, gabarit, puce })
}

fn fils() -> i32 {
    // Laisse un cœur à l'interface.
    std::thread::available_parallelism().map(|n| n.get().saturating_sub(1).clamp(1, 8) as i32).unwrap_or(4)
}

impl Charge {
    fn infos(&self) -> InfosModele {
        InfosModele {
            nom: self.nom.clone(),
            architecture: self.model.meta_val_str("general.architecture").unwrap_or_default(),
            contexte_entrainement: self.model.n_ctx_train(),
            contexte: self.contexte,
            vision: self.mtmd.as_ref().is_some_and(|m| m.support_vision()),
            puce: self.puce.clone(),
        }
    }

    fn lot(&self) -> u32 {
        512.min(self.contexte)
    }

    fn ouvrir(&self, backend: &LlamaBackend) -> Result<Garde, String> {
        let mut params = LlamaContextParams::default()
            .with_n_ctx(NonZeroU32::new(self.contexte))
            .with_n_batch(self.lot())
            .with_n_threads(fils())
            .with_n_threads_batch(fils());
        if GARDER {
            params = params.with_n_seq_max(PLACES as u32).with_kv_unified(true);
        }
        let ctx = self.model.new_context(backend, params).map_err(|e| format!("mémoire insuffisante pour ce contexte : {e}"))?;
        // SAFETY : le contexte ne vit que dans `Charge::garde`, ou le temps de `generer` ; il est
        // toujours détruit avant `Charge::model`, dont l'adresse interne ne change pas.
        let ctx = unsafe { std::mem::transmute::<LlamaContext<'_>, LlamaContext<'static>>(ctx) };
        Ok(Garde { ctx, lus: Default::default(), derniere: 0 })
    }

    /// Met la conversation en forme selon le gabarit du modèle.
    fn consigne(&self, messages: &[MessageIa]) -> Result<String, String> {
        let piece = |t| String::from_utf8_lossy(&self.model.vocab().token_to_piece(t, true, None)).into_owned();
        let vocab = self.model.vocab();
        let bos = piece(vocab.bos());
        let eos = piece(vocab.eos());
        if let Some(g) = &self.gabarit {
            if let Ok(t) = gabarit_jinja(g, messages, &bos, &eos) {
                return Ok(t);
            }
            // Gabarit trop exotique pour minijinja : moteur simplifié de llama.cpp.
            let chat: Vec<LlamaChatMessage> = messages
                .iter()
                .filter_map(|m| LlamaChatMessage::new(m.role.clone(), m.contenu.clone()).ok())
                .collect();
            if let Ok(tmpl) = llama_cpp_2::model::LlamaChatTemplate::new(g) {
                if let Ok(t) = self.model.apply_chat_template(&tmpl, &chat, true) {
                    return Ok(t);
                }
            }
        }
        // Dernier recours : format ChatML, compris par beaucoup de modèles.
        let mut t = String::new();
        for m in messages {
            t.push_str(&format!("<|im_start|>{}\n{}<|im_end|>\n", m.role, m.contenu));
        }
        t.push_str("<|im_start|>assistant\n");
        Ok(t)
    }

    pub fn generer(
        &mut self,
        backend: &LlamaBackend,
        messages: &[MessageIa],
        image: Option<&str>,
        max_jetons: u32,
        temperature: f32,
        sortie: &mut dyn FnMut(FragmentIa),
    ) -> Result<(), String> {
        crate::ia_journal::oublier();
        let mut messages: Vec<MessageIa> = messages.iter().map(|m| MessageIa { role: m.role.clone(), contenu: m.contenu.clone() }).collect();
        let marqueur = llama_cpp_2::mtmd::mtmd_default_marker().to_string();
        if image.is_some() {
            match messages.iter_mut().rev().find(|m| m.role == "user") {
                Some(m) if !m.contenu.contains(&marqueur) => m.contenu = format!("{marqueur}\n{}", m.contenu),
                _ => {}
            }
        }
        let texte = self.consigne(&messages)?;
        let n_batch = self.lot();
        // Repris ici et rendu seulement si tout va bien : après une erreur de calcul, un contexte ne vaut plus rien.
        let mut garde = match self.garde.take().filter(|_| image.is_none()) {
            Some(g) => g,
            None => self.ouvrir(backend)?,
        };
        let resultat = self.generer_dans(&mut garde, texte, image, n_batch, max_jetons, temperature, sortie);
        if resultat.is_ok() && image.is_none() && GARDER {
            self.garde = Some(garde);
        } else if resultat.as_ref().is_err_and(|e| e.starts_with("calcul impossible")) && !self.puce.is_empty() {
            PUCE_EN_PANNE.store(true, Ordering::SeqCst);
        }
        resultat
    }

    #[allow(clippy::too_many_arguments)]
    fn generer_dans(
        &mut self,
        garde: &mut Garde,
        texte: String,
        image: Option<&str>,
        n_batch: u32,
        max_jetons: u32,
        temperature: f32,
        sortie: &mut dyn FnMut(FragmentIa),
    ) -> Result<(), String> {
        // Lecture de la consigne (et de l'image).
        let mut n_past: i32;
        let jetons_consigne: u32;
        let mut place = 0;
        let mut batch = LlamaBatch::new(n_batch as usize, 1);
        match (image, self.mtmd.as_mut()) {
            (Some(chemin), Some(mtmd)) => {
                let bitmap = MtmdBitmap::from_file(mtmd, chemin, false).map_err(|e| format!("image illisible : {e}"))?;
                let morceaux = mtmd
                    .tokenize(MtmdInputText { text: texte, add_special: true, parse_special: true }, &[&bitmap])
                    .map_err(|e| format!("consigne illisible : {e}"))?;
                jetons_consigne = morceaux.total_tokens() as u32;
                if jetons_consigne + 16 > self.contexte {
                    return Err(trop_long(jetons_consigne, self.contexte));
                }
                n_past = morceaux.eval_chunks(mtmd, &mut garde.ctx, 0, 0, n_batch as i32, true).map_err(|e| format!("lecture de l'image impossible : {e}"))?;
            }
            (Some(_), None) => return Err("ce modèle ne sait pas lire les images (fichier de projection « mmproj » manquant)".into()),
            (None, _) => {
                let jetons = self.model.vocab().tokenize(texte.as_bytes(), true, true);
                jetons_consigne = jetons.len() as u32;
                if jetons_consigne + 16 > self.contexte {
                    return Err(trop_long(jetons_consigne, self.contexte));
                }
                let deja;
                (place, deja) = garde.preparer(&jetons, max_jetons as usize + 16, self.contexte as usize)?;
                n_past = deja as i32;
                for morceau in jetons[deja..].chunks(n_batch as usize) {
                    if ANNULER.load(Ordering::SeqCst) {
                        return Ok(());
                    }
                    batch.clear();
                    for (i, t) in morceau.iter().enumerate() {
                        let dernier = n_past as usize + i + 1 == jetons.len();
                        batch.add(*t, n_past + i as i32, &[place as i32], dernier).map_err(|e| e.to_string())?;
                    }
                    garde.ctx.decode(&mut batch).map_err(|e| crate::ia_journal::calcul_impossible(&e))?;
                    n_past += morceau.len() as i32;
                    garde.lus[place].extend_from_slice(morceau);
                }
            }
        }
        sortie(FragmentIa { texte: String::new(), fini: false, erreur: None, jetons_consigne });

        // Génération.
        let n_vocab = self.model.n_vocab();
        let mut echantillonneur = if temperature <= 0.0 {
            LlamaSampler::chain_simple([LlamaSampler::penalties(n_vocab, 64, 1.1, 0.0, 0.0), LlamaSampler::greedy()])
        } else {
            LlamaSampler::chain_simple([
                LlamaSampler::penalties(n_vocab, 64, 1.1, 0.0, 0.0),
                LlamaSampler::top_k(64),
                LlamaSampler::top_p(0.95, 1),
                LlamaSampler::min_p(0.05, 1),
                LlamaSampler::temp(temperature),
                LlamaSampler::dist(rand_seed()),
            ])
        };
        let mut filtre = FiltreReflexion::default();
        let mut octets: Vec<u8> = Vec::new();
        let limite = (self.contexte as i32 - n_past - 1).max(0).min(max_jetons as i32);
        for _ in 0..limite {
            if ANNULER.load(Ordering::SeqCst) {
                break;
            }
            let jeton = echantillonneur.sample(&garde.ctx, -1);
            echantillonneur.accept(jeton);
            if self.model.vocab().is_eog(jeton) {
                break;
            }
            let piece = self.model.vocab().token_to_piece(jeton, true, None);
            // Jetons de structure (<s>, <bos>…) : invisibles, sauf les balises de réflexion à filtrer.
            if self.model.vocab().is_control(jeton) {
                let p = String::from_utf8_lossy(&piece);
                if !(p.contains("channel") || p.contains("think")) {
                    batch.clear();
                    batch.add(jeton, n_past, &[place as i32], true).map_err(|e| e.to_string())?;
                    n_past += 1;
                    garde.ctx.decode(&mut batch).map_err(|e| crate::ia_journal::calcul_impossible(&e))?;
                    continue;
                }
            }
            octets.extend(piece);
            // N'envoie que des caractères complets (un accent peut tenir sur deux jetons).
            let valide = match std::str::from_utf8(&octets) {
                Ok(_) => octets.len(),
                // Octets invalides (et non un caractère simplement incomplet) : on les écarte.
                Err(e) if e.error_len().is_some() => {
                    let debut = e.valid_up_to();
                    octets.drain(debut..debut + e.error_len().unwrap_or(1));
                    std::str::from_utf8(&octets).map(|_| octets.len()).unwrap_or_else(|e| e.valid_up_to())
                }
                Err(e) => e.valid_up_to(),
            };
            if valide > 0 {
                let morceau = String::from_utf8_lossy(&octets[..valide]).into_owned();
                octets.drain(..valide);
                let visible = filtre.passer(&morceau);
                if !visible.is_empty() {
                    sortie(FragmentIa { texte: visible, fini: false, erreur: None, jetons_consigne: 0 });
                }
            }
            batch.clear();
            batch.add(jeton, n_past, &[place as i32], true).map_err(|e| e.to_string())?;
            n_past += 1;
            garde.ctx.decode(&mut batch).map_err(|e| crate::ia_journal::calcul_impossible(&e))?;
        }
        // La réponse n'est pas gardée : le récit revient nettoyé et raccourci dans la consigne suivante.
        if GARDER && image.is_none() {
            let fin = garde.lus[place].len() as u32;
            garde.ctx.clear_kv_cache_seq(Some(place as u32), Some(fin), None).map_err(|e| e.to_string())?;
        }
        let reste = filtre.terminer();
        if !reste.is_empty() {
            sortie(FragmentIa { texte: reste, fini: false, erreur: None, jetons_consigne: 0 });
        }
        Ok(())
    }
}

fn trop_long(jetons: u32, contexte: u32) -> String {
    format!(
        "la situation est trop longue pour la mémoire de lecture choisie ({jetons} jetons pour {contexte} possibles) : \
         augmentez-la dans les réglages de l'IA"
    )
}

fn rand_seed() -> u32 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(42)
}

/// Retire la « réflexion » que certains modèles écrivent avant leur réponse
/// (Gemma 4 : <|channel>thought … <channel|> ; Qwen, DeepSeek : <think> … </think>)
/// ainsi que les jetons de structure restants.
#[derive(Default)]
struct FiltreReflexion {
    tampon: String,
    dans_reflexion: bool,
}

const DEBUTS: [&str; 2] = ["<|channel>thought", "<think>"];
const FINS: [&str; 2] = ["<channel|>", "</think>"];
const PARASITES: [&str; 8] = ["<end_of_turn>", "<turn|>", "<|im_end|>", "<|eot_id|>", "<|channel>final", "<|channel>", "<eos>", "</s>"];

impl FiltreReflexion {
    fn passer(&mut self, morceau: &str) -> String {
        self.tampon.push_str(morceau);
        let mut sortie = String::new();
        loop {
            if self.dans_reflexion {
                match FINS.iter().filter_map(|f| self.tampon.find(f).map(|i| (i, f.len()))).min() {
                    Some((i, l)) => {
                        self.tampon.drain(..i + l);
                        self.dans_reflexion = false;
                    }
                    None => {
                        // Garde la fin au cas où une balise serait coupée en deux.
                        let garder = self.tampon.len().min(16);
                        let coupe = self.tampon.len() - garder;
                        let coupe = (0..=coupe).rev().find(|&i| self.tampon.is_char_boundary(i)).unwrap_or(0);
                        self.tampon.drain(..coupe);
                        return sortie;
                    }
                }
            } else {
                match DEBUTS.iter().filter_map(|d| self.tampon.find(d).map(|i| (i, d.len()))).min() {
                    Some((i, l)) => {
                        sortie.push_str(&self.tampon[..i]);
                        self.tampon.drain(..i + l);
                        self.dans_reflexion = true;
                    }
                    None => {
                        // Une balise peut commencer à la fin du tampon : on la garde pour plus tard.
                        let coupe = self.tampon.rfind('<').filter(|&i| self.tampon.len() - i < 20).unwrap_or(self.tampon.len());
                        sortie.push_str(&self.tampon[..coupe]);
                        self.tampon.drain(..coupe);
                        return nettoyer(sortie);
                    }
                }
            }
        }
    }

    fn terminer(&mut self) -> String {
        if self.dans_reflexion {
            return String::new();
        }
        nettoyer(std::mem::take(&mut self.tampon))
    }
}

fn nettoyer(mut s: String) -> String {
    for p in PARASITES {
        s = s.replace(p, "");
    }
    s
}

/// Applique un gabarit de conversation Jinja (celui fourni dans le fichier GGUF).
fn gabarit_jinja(gabarit: &str, messages: &[MessageIa], bos: &str, eos: &str) -> Result<String, String> {
    let mut env = minijinja::Environment::new();
    minijinja_contrib::add_to_environment(&mut env);
    env.set_unknown_method_callback(minijinja_contrib::pycompat::unknown_method_callback);
    env.add_function("raise_exception", |m: String| -> Result<String, minijinja::Error> {
        Err(minijinja::Error::new(minijinja::ErrorKind::InvalidOperation, m))
    });
    env.add_function("strftime_now", |_f: String| -> String { String::new() });
    env.add_template("chat", gabarit).map_err(|e| e.to_string())?;
    let msgs: Vec<_> = messages.iter().map(|m| minijinja::context! { role => m.role.clone(), content => m.contenu.clone() }).collect();
    env.get_template("chat")
        .and_then(|t| {
            t.render(minijinja::context! {
                messages => msgs,
                add_generation_prompt => true,
                bos_token => bos,
                eos_token => eos,
                enable_thinking => false,
            })
        })
        .map_err(|e| e.to_string())
        // llama.cpp ajoute lui-même le jeton de début : on évite de le doubler.
        .map(|t| if !bos.is_empty() { t.strip_prefix(bos).map(String::from).unwrap_or(t) } else { t })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::ia::MessageIa;

    #[test]
    fn filtre_la_reflexion() {
        let mut f = FiltreReflexion::default();
        let mut s = String::new();
        for m in ["<|chan", "nel>thought\nje réfléchis", "…<chan", "nel|>Bonjour", " à vous<turn|>"] {
            s.push_str(&f.passer(m));
        }
        s.push_str(&f.terminer());
        assert_eq!(s, "Bonjour à vous");

        let mut f = FiltreReflexion::default();
        let s = f.passer("<think>x</think>Texte final") + &f.terminer();
        assert_eq!(s, "Texte final");
    }

    /// Essai avec un vrai fichier GGUF : QUESTARIUM_GGUF_TEST=/chemin/modele.gguf cargo test -- --ignored
    #[test]
    #[ignore]
    fn genere_avec_un_modele() {
        let chemin = std::env::var("QUESTARIUM_GGUF_TEST").expect("QUESTARIUM_GGUF_TEST");
        let backend = LlamaBackend::init().unwrap();
        crate::ia_journal::ecouter();
        let mut c = charger(&backend, &chemin, None, 2048, true).unwrap();
        let infos = c.infos();
        assert!(!infos.architecture.is_empty());
        let msgs = vec![MessageIa { role: "user".into(), contenu: "Bonjour".into() }];
        let mut texte = String::new();
        let mut consigne = 0;
        c.generer(&backend, &msgs, None, 20, 0.7, &mut |f| {
            texte.push_str(&f.texte);
            consigne = consigne.max(f.jetons_consigne);
        })
        .unwrap();
        assert!(consigne > 0);
        println!("{} ({} jetons de consigne) : {texte:?}", infos.nom, consigne);
    }

    /// Durée de plusieurs demandes de suite, en JSON comme les rend le noyau (« messages ») :
    /// QUESTARIUM_GGUF_TEST=modele.gguf CONSIGNES=a.json,b.json [PROCESSEUR=1] cargo test --release mesure -- --ignored --nocapture
    #[test]
    #[ignore]
    fn mesure() {
        let chemin = std::env::var("QUESTARIUM_GGUF_TEST").expect("QUESTARIUM_GGUF_TEST");
        let backend = LlamaBackend::init().unwrap();
        crate::ia_journal::ecouter();
        let t = std::time::Instant::now();
        let mut c = charger(&backend, &chemin, None, 6144, std::env::var("PROCESSEUR").is_err()).unwrap();
        println!("chargé en {:.1} s, puce : « {} »", t.elapsed().as_secs_f32(), c.puce);
        let max = std::env::var("JETONS").map_or(40, |j| j.parse().unwrap());
        for f in std::env::var("CONSIGNES").expect("CONSIGNES").split(',') {
            let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap();
            let msgs: Vec<_> = v.as_array().unwrap().iter().map(|m| MessageIa { role: m["role"].as_str().unwrap().into(), contenu: m["contenu"].as_str().unwrap().into() }).collect();
            let (t, mut lecture, mut consigne, mut texte) = (std::time::Instant::now(), 0.0, 0, String::new());
            c.generer(&backend, &msgs, None, max, 0.0, &mut |x| {
                if x.jetons_consigne > 0 {
                    (consigne, lecture) = (x.jetons_consigne, t.elapsed().as_secs_f32());
                }
                texte.push_str(&x.texte);
            })
            .unwrap();
            println!("{f} : {consigne} jetons lus en {lecture:.1} s, réponse en {:.1} s\n  {texte:?}", t.elapsed().as_secs_f32() - lecture);
        }
    }

    #[test]
    fn places_gardees() {
        let j = |v: std::ops::Range<i32>| v.map(LlamaToken).collect::<Vec<_>>();
        let lus = [j(0..300), j(1000..1300)];
        // Même début que la seconde : on ne relit que la suite.
        let suite: Vec<_> = j(1000..1200).into_iter().chain(j(5000..5100)).collect();
        assert_eq!(choisir_place(&lus, 0, &suite), (1, 200));
        // La même consigne en entier : le dernier jeton est relu.
        assert_eq!(choisir_place(&lus, 0, &j(0..300)), (0, 299));
        // Rien de commun : la place servie il y a le plus longtemps est reprise, sauf s'il y en a une libre.
        assert_eq!(choisir_place(&lus, 0, &j(7000..7100)), (1, 0));
        assert_eq!(choisir_place(&lus, 1, &j(7000..7100)), (0, 0));
        assert_eq!(choisir_place(&[j(0..300), vec![]], 1, &j(7000..7100)), (1, 0));
    }

    #[test]
    fn partage_avec_la_puce() {
        let go = 1_000_000_000;
        assert_eq!(couches_sur_puce(8 * go, 46 * go / 10, 8 * go / 10, 43), 43);
        // Le 12B sur une puce qui n'a droit qu'à 7,5 Go : une partie seulement.
        let n = couches_sur_puce(75 * go / 10, 72 * go / 10, 13 * go / 10, 49);
        assert!(n > 30 && n < 49, "{n}");
        assert_eq!(couches_sur_puce(go, 72 * go / 10, go, 49), 0);
    }

    #[test]
    fn gabarit_chatml_et_gemma() {
        let msgs = vec![
            MessageIa { role: "system".into(), contenu: "Tu es un éditeur.".into() },
            MessageIa { role: "user".into(), contenu: "Corrige.".into() },
        ];
        let chatml = "{% for m in messages %}<|im_start|>{{ m.role }}\n{{ m.content }}<|im_end|>\n{% endfor %}{% if add_generation_prompt %}<|im_start|>assistant\n{% endif %}";
        let t = gabarit_jinja(chatml, &msgs, "", "").unwrap();
        assert!(t.ends_with("<|im_start|>assistant\n"));
        assert!(t.contains("Tu es un éditeur."));
        let pycompat = "{{ bos_token }}{% for m in messages %}{{ m['role'] | upper }}: {{ m['content'].strip() }}\n{% endfor %}";
        let t = gabarit_jinja(pycompat, &msgs, "<bos>", "").unwrap();
        assert!(t.starts_with("SYSTEM: Tu es"));
    }
}

//! Ce que llama.cpp dit quand un calcul échoue. `decode` ne rend qu'un numéro (« -3 ») ;
//! la vraie raison, par exemple celle de la puce graphique de l'iPad, n'est que dans son journal.

use std::collections::VecDeque;
use std::ffi::{c_char, c_void, CStr};
use std::fmt::Display;
use std::sync::Mutex;

const GARDEES: usize = 8;
static ERREURS: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());

/// Remplace le journal de llama.cpp : seules les dernières erreurs sont gardées, en mémoire.
pub fn ecouter() {
    unsafe { llama_cpp_sys_2::llama_log_set(Some(recevoir), std::ptr::null_mut()) }
}

/// Appelé par llama.cpp, depuis n'importe quel fil : ne doit ni paniquer ni attendre longtemps.
unsafe extern "C" fn recevoir(niveau: llama_cpp_sys_2::ggml_log_level, texte: *const c_char, _: *mut c_void) {
    if niveau == llama_cpp_sys_2::GGML_LOG_LEVEL_ERROR && !texte.is_null() {
        noter(&unsafe { CStr::from_ptr(texte) }.to_string_lossy());
    }
}

fn noter(texte: &str) {
    let texte = texte.trim();
    if texte.is_empty() {
        return;
    }
    if let Ok(mut e) = ERREURS.lock() {
        // Les premières disent la cause ; les suivantes n'en sont souvent que la conséquence.
        if e.len() < GARDEES {
            e.push_back(texte.chars().take(300).collect());
        }
    }
}

/// À appeler avant chaque demande : les erreurs d'avant ne la concernent pas.
pub fn oublier() {
    if let Ok(mut e) = ERREURS.lock() {
        e.clear();
    }
}

/// Message d'un calcul raté. Commence toujours par « calcul impossible » (voir lib/ia/assistant.dart).
pub fn calcul_impossible(erreur: &dyn Display) -> String {
    let lignes: Vec<String> = ERREURS.lock().map(|e| e.iter().cloned().collect()).unwrap_or_default();
    expliquer(&erreur.to_string(), &lignes)
}

fn expliquer(erreur: &str, lignes: &[String]) -> String {
    let tout = lignes.join(" | ");
    let raison = if tout.contains("OutOfMemory") || tout.contains("Insufficient Memory") {
        "la puce graphique a manqué de mémoire"
    } else if tout.contains("BackgroundExecutionNotPermitted") {
        "la puce graphique est interdite quand l'application n'est plus à l'écran"
    } else if tout.contains("ErrorTimeout") {
        "la puce graphique a mis trop de temps"
    } else if tout.contains("command buffer") {
        "la puce graphique a interrompu le calcul"
    } else {
        "raison inconnue"
    };
    let detail = if tout.is_empty() { erreur.to_string() } else { format!("{erreur} | {tout}") };
    format!("calcul impossible : {raison} ({detail})")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_vraie_raison_est_dite() {
        // Lignes écrites par ggml_metal_synchronize, puis par llama_context.
        let metal = |e: &str| {
            vec![
                "ggml_metal_synchronize: error: command buffer 0 failed with status 5".to_string(),
                format!("error: {e}"),
                "process_ubatch: failed to compute graph, compute status: -1".to_string(),
            ]
        };
        let m = expliquer("Decode Error -3: unknown", &metal("Insufficient Memory (00000008:kIOGPUCommandBufferCallbackErrorOutOfMemory)"));
        assert!(m.starts_with("calcul impossible : la puce graphique a manqué de mémoire (Decode Error -3"), "{m}");
        assert!(m.contains("00000008"));
        let m = expliquer("x", &metal("Insufficient Permission (to submit GPU work from background) (00000006:kIOGPUCommandBufferCallbackErrorBackgroundExecutionNotPermitted)"));
        assert!(m.contains("n'est plus à l'écran"));
        assert!(expliquer("x", &metal("autre")).contains("a interrompu le calcul"));
        assert_eq!(expliquer("Decode Error -3: unknown", &[]), "calcul impossible : raison inconnue (Decode Error -3: unknown)");
    }

    #[test]
    fn llama_ecrit_dans_le_journal() {
        ecouter();
        oublier();
        unsafe {
            recevoir(llama_cpp_sys_2::GGML_LOG_LEVEL_INFO, c"bavardage".as_ptr(), std::ptr::null_mut());
            recevoir(llama_cpp_sys_2::GGML_LOG_LEVEL_ERROR, c"error: cause\n".as_ptr(), std::ptr::null_mut());
        }
        assert!(calcul_impossible(&"Decode Error -3: unknown").ends_with("(Decode Error -3: unknown | error: cause)"));
        oublier();
        assert!(!calcul_impossible(&"x").contains("cause"));
    }
}

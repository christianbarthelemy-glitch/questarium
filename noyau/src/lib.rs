//! Cœur de Questarium. Le programme décide, l'IA raconte.
pub mod combat;
pub mod donjon;
pub mod hasard;
pub mod ia;
pub mod libre;
pub mod monde;
pub mod partie;
pub mod personnage;
pub mod recit;
pub mod regles;
pub mod sauvegarde;
pub mod theme;
pub mod vue;

#[derive(Debug, thiserror::Error)]
pub enum Erreur {
    /// Message destiné au joueur.
    #[error("{0}")]
    Regle(String),
    #[error("Fichier illisible : {0}")]
    Json(#[from] serde_json::Error),
    #[error("Accès au fichier impossible : {0}")]
    Fichier(#[from] std::io::Error),
}
pub type Resultat<T> = Result<T, Erreur>;

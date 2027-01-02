//! Cœur de Questarium. Le programme décide, l'IA raconte et fait vivre les habitants.
#![recursion_limit = "512"]

pub mod besoins;
pub mod charme;
pub mod combat;
pub mod consignes;
pub mod destin;
pub mod donjon;
pub mod hasard;
pub mod ia;
pub mod image;
pub mod libre;
pub mod apparence;
pub mod atlas;
pub mod exploration;
pub mod meteo;
pub mod monde;
pub mod musiques;
pub mod magie;
pub mod marche;
pub mod objets;
pub mod partie;
pub mod paysage;
pub mod personnage;
pub mod planete;
pub mod pnj;
pub mod recit;
pub mod race;
pub mod regions;
pub mod reglementation;
pub mod regles;
pub mod roman;
pub mod sauvegarde;
pub mod suites;
pub mod terrain;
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
    #[error("Roman de la partie : {0}")]
    Roman(#[from] atelier_noyau::Erreur),
}
pub type Resultat<T> = Result<T, Erreur>;

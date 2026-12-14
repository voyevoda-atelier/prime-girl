//! Moteur réécrit pour PRIME GIRL (Falstaff / TRIFACT, 2001).
//!
//! Le moteur lit les fichiers d'origine du joueur tels quels (`p_girl.scr`,
//! `.dat`, `.se`, `.vc`, MIDI, vidéos) et n'en contient aucun.

pub mod script;
pub mod archive;
pub mod image;
pub mod jeu;
pub mod reprise;
pub mod chaines;
pub mod police;
pub mod son;
pub mod exe;
pub mod parcours;
pub mod video;
pub mod musique;
pub mod effets;
pub mod mise_en_page;
/// Écran tactile, arrière-plan et indications SDL (fenêtre seulement).
#[cfg(feature = "fenetre")]
pub mod plateforme;

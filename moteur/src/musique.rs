//! Musique MIDI (`bgmNN.mid`) par synthèse SoundFont.
//!
//! L'original joue les fichiers MIDI par DirectMusic 8 (FUN_00408270 :
//! `IDirectMusicPerformance8::InitAudio` avec le chemin standard
//! « stéréo + réverbération », 64 canaux ; FUN_004083a0 : le fichier est
//! chargé comme segment, répété sans fin ou non, puis joué par
//! `PlaySegment`). Le synthétiseur logiciel de Microsoft y utilise sa
//! banque GM/GS (`gm.dls`), qui n'est pas libre. Ici : `rustysynth` (Rust
//! pur, MIT) et une banque SoundFont choisie par le joueur.
//!
//! Volume (FUN_004088c0, lu) : atténuation en centièmes de décibel
//! `((maître × volume) / 100 − 100) × 25`, maître = 100, et −10000 (silence)
//! pour un volume nul. Le volume de la musique vaut 70 au démarrage
//! (FUN_00408520(0x46) juste après l'initialisation), soit −7,5 dB ; voix et
//! bruitages valent 100 (0 dB).

use std::sync::Arc;

use rustysynth::{MidiFile, MidiFileSequencer, SoundFont, Synthesizer, SynthesizerSettings};

use crate::son::Pcm;

pub const FREQUENCE: i32 = 44100;

/// Volume de la musique au démarrage (FUN_00408520(0x46)).
pub const VOLUME_MUSIQUE_DEFAUT: i32 = 70;
/// Volume des voix et des bruitages au démarrage (constructeur 0x408a6a).
pub const VOLUME_SON_DEFAUT: i32 = 100;

/// Atténuation DirectX (centièmes de dB) d'un volume 0..100 (FUN_004088c0),
/// volume général à 100.
pub fn attenuation(volume: i32) -> i32 {
    attenuation_avec(100, volume)
}

/// Même calcul avec le volume général `maitre` (0..100, FUN_004088a0) ;
/// appliqué aussi aux voix et aux bruitages par le moteur réécrit
/// (hypothèse : l'original règle DirectSound de la même façon, non lu).
pub fn attenuation_avec(maitre: i32, volume: i32) -> i32 {
    if volume == 0 || maitre == 0 {
        return -10000;
    }
    ((maitre * volume) / 100 - 100) * 25
}

/// `IDirectMusicAudioPath::SetVolume` n'accepte que −9600 à 0 (documentation
/// de DirectX 8 ; non vérifié sur Windows). Le fondu de sortie s'arrête
/// au premier refus (FUN_004084c0).
pub fn volume_accepte(centibels: i32) -> bool {
    (-9600..=0).contains(&centibels)
}

/// Gain linéaire d'une atténuation en centièmes de dB.
pub fn gain(centibels: i32) -> f32 {
    if centibels <= -10000 {
        return 0.0;
    }
    10f32.powf(centibels as f32 / 2000.0)
}

/// Banque de sons SoundFont 2 (`.sf2`).
#[derive(Clone)]
pub struct Banque(Arc<SoundFont>);

impl Banque {
    pub fn charger(chemin: &std::path::Path) -> Result<Banque, String> {
        let mut f = std::io::BufReader::new(
            std::fs::File::open(chemin).map_err(|e| format!("{} : {e}", chemin.display()))?,
        );
        let sf = SoundFont::new(&mut f).map_err(|e| format!("{} : {e:?}", chemin.display()))?;
        Ok(Banque(Arc::new(sf)))
    }
}

/// Lecteur MIDI : séquenceur, état et gain.
pub struct Lecteur {
    seq: MidiFileSequencer,
    joue: bool,
    boucle: bool,
    gain: f32,
    g: Vec<f32>,
    d: Vec<f32>,
}

impl Lecteur {
    pub fn new(banque: &Banque) -> Result<Lecteur, String> {
        let reglages = SynthesizerSettings::new(FREQUENCE);
        let synth = Synthesizer::new(&banque.0, &reglages).map_err(|e| format!("synthétiseur : {e:?}"))?;
        Ok(Lecteur { seq: MidiFileSequencer::new(synth), joue: false, boucle: false, gain: 1.0, g: Vec::new(), d: Vec::new() })
    }

    /// Joue un fichier MIDI depuis le début. `boucle` : répétition sans fin
    /// (`SetRepeats(DMUS_SEG_REPEAT_INFINITE)`), sinon une fois.
    pub fn jouer(&mut self, midi: &[u8], boucle: bool) -> Result<(), String> {
        let m = MidiFile::new(&mut std::io::Cursor::new(midi)).map_err(|e| format!("MIDI : {e:?}"))?;
        self.seq.play(&Arc::new(m), boucle);
        self.joue = true;
        self.boucle = boucle;
        Ok(())
    }

    pub fn arreter(&mut self) {
        self.seq.stop();
        self.joue = false;
    }

    /// Équivalent de `IsPlaying` (FUN_00408490).
    pub fn en_cours(&self) -> bool {
        self.joue && (self.boucle || !self.seq.end_of_sequence())
    }

    pub fn regler_gain(&mut self, g: f32) {
        self.gain = g;
    }

    /// Remplit `sortie` (stéréo entrelacée, f32).
    pub fn rendre(&mut self, sortie: &mut [f32]) {
        let n = sortie.len() / 2;
        if !self.joue {
            sortie.fill(0.0);
            return;
        }
        self.g.resize(n, 0.0);
        self.d.resize(n, 0.0);
        self.seq.render(&mut self.g[..n], &mut self.d[..n]);
        for i in 0..n {
            sortie[2 * i] = self.g[i] * self.gain;
            sortie[2 * i + 1] = self.d[i] * self.gain;
        }
        if !self.boucle && self.seq.end_of_sequence() {
            // Laisser s'éteindre les notes : le séquenceur s'arrête de
            // lui-même ; `en_cours` le signale.
        }
    }
}

/// Rend `ms` millisecondes d'un morceau (outil d'écoute des banques).
pub fn rendre_extrait(banque: &Banque, midi: &[u8], ms: u32, volume: i32) -> Result<Pcm, String> {
    let mut l = Lecteur::new(banque)?;
    l.jouer(midi, true)?;
    l.regler_gain(gain(attenuation(volume)));
    let n = (FREQUENCE as u64 * ms as u64 / 1000) as usize;
    let mut f = vec![0f32; 2 * n];
    for bloc in f.chunks_mut(2 * 1024) {
        l.rendre(bloc);
    }
    let echantillons = f.iter().map(|&x| (x * 32767.0).clamp(-32768.0, 32767.0) as i16).collect();
    Ok(Pcm { frequence: FREQUENCE as u32, canaux: 2, echantillons })
}

/// Écrit un WAV PCM 16 bits.
pub fn ecrire_wav(chemin: &std::path::Path, p: &Pcm) -> Result<(), String> {
    let data = p.echantillons.len() * 2;
    let mut o = Vec::with_capacity(44 + data);
    o.extend_from_slice(b"RIFF");
    o.extend_from_slice(&((36 + data) as u32).to_le_bytes());
    o.extend_from_slice(b"WAVEfmt ");
    o.extend_from_slice(&16u32.to_le_bytes());
    o.extend_from_slice(&1u16.to_le_bytes());
    o.extend_from_slice(&p.canaux.to_le_bytes());
    o.extend_from_slice(&p.frequence.to_le_bytes());
    o.extend_from_slice(&(p.frequence * p.canaux as u32 * 2).to_le_bytes());
    o.extend_from_slice(&(p.canaux * 2).to_le_bytes());
    o.extend_from_slice(&16u16.to_le_bytes());
    o.extend_from_slice(b"data");
    o.extend_from_slice(&(data as u32).to_le_bytes());
    for s in &p.echantillons {
        o.extend_from_slice(&s.to_le_bytes());
    }
    std::fs::write(chemin, o).map_err(|e| format!("{} : {e}", chemin.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attenuations_de_l_original() {
        assert_eq!(attenuation(100), 0);
        assert_eq!(attenuation(70), -750);
        assert_eq!(attenuation(0), -10000);
        assert_eq!(attenuation(-10), -2750);
        assert_eq!(gain(-10000), 0.0);
        assert!((gain(-2000) - 0.1).abs() < 1e-6);
        assert!(volume_accepte(-9600) && !volume_accepte(-9625) && !volume_accepte(-10000));
    }

    #[test]
    fn fondu_de_sortie_depuis_70() {
        // Pas de 16 par image depuis le réglage 70 : la 22ᵉ étape (−282)
        // donne −9550, encore acceptée ; la 23ᵉ (−298) donne −9950, refusée,
        // et le fondu s'arrête là (23 images, 368 ms).
        let mut v = VOLUME_MUSIQUE_DEFAUT;
        let mut n = 0;
        loop {
            v -= 16;
            n += 1;
            if !volume_accepte(attenuation(v)) || v <= -3501 {
                break;
            }
        }
        assert_eq!((n, v), (23, -298));
    }
}

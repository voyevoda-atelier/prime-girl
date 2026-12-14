//! Décodage des sons : WAV PCM (`p_girl.se`), MP3 (`p_girl.vc`) et MPEG
//! couche II (son des vidéos).

use symphonia::core::codecs::CodecParameters;
use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia::core::formats::{FormatOptions, FormatReader};
use symphonia::core::io::{MediaSourceStream, MediaSourceStreamOptions};
use symphonia::default::codecs::MpaDecoder;
use symphonia::default::formats::MpaReader;

/// Son décodé : échantillons 16 bits entrelacés.
#[derive(Clone, Debug, Default)]
pub struct Pcm {
    pub frequence: u32,
    pub canaux: u16,
    pub echantillons: Vec<i16>,
}

impl Pcm {
    pub fn duree_ms(&self) -> u32 {
        if self.frequence == 0 || self.canaux == 0 {
            return 0;
        }
        (self.echantillons.len() as u64 * 1000 / (self.frequence as u64 * self.canaux as u64)) as u32
    }
}

/// WAV RIFF PCM 8 ou 16 bits.
pub fn decoder_wav(b: &[u8]) -> Result<Pcm, String> {
    if b.len() < 12 || &b[0..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return Err("pas un WAV RIFF".into());
    }
    let mut p = 12;
    let (mut freq, mut canaux, mut bits, mut format) = (0u32, 0u16, 0u16, 0u16);
    while p + 8 <= b.len() {
        let id = &b[p..p + 4];
        let lg = u32::from_le_bytes([b[p + 4], b[p + 5], b[p + 6], b[p + 7]]) as usize;
        let d = p + 8;
        let f = (d + lg).min(b.len());
        if id == b"fmt " && lg >= 16 {
            format = u16::from_le_bytes([b[d], b[d + 1]]);
            canaux = u16::from_le_bytes([b[d + 2], b[d + 3]]);
            freq = u32::from_le_bytes([b[d + 4], b[d + 5], b[d + 6], b[d + 7]]);
            bits = u16::from_le_bytes([b[d + 14], b[d + 15]]);
        } else if id == b"data" {
            if format != 1 {
                return Err(format!("WAV au format {format} (PCM attendu)"));
            }
            let data = &b[d..f];
            let echantillons = match bits {
                16 => data.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect(),
                8 => data.iter().map(|&x| ((x as i16) - 128) << 8).collect(),
                _ => return Err(format!("WAV {bits} bits non géré")),
            };
            return Ok(Pcm { frequence: freq, canaux, echantillons });
        }
        p = d + lg + (lg & 1);
    }
    Err("WAV sans bloc data".into())
}

/// MP3 (MPEG-1/2 couche III) par symphonia.
pub fn decoder_mp3(b: Vec<u8>) -> Result<Pcm, String> {
    decoder_mpa(b)
}

/// Son MPEG couches II et III (voix MP3, son des vidéos en couche II).
pub fn decoder_mpa(b: Vec<u8>) -> Result<Pcm, String> {
    let mss = MediaSourceStream::new(Box::new(std::io::Cursor::new(b)), MediaSourceStreamOptions::default());
    let mut lecteur = MpaReader::try_new(mss, FormatOptions::default()).map_err(|e| e.to_string())?;
    let piste = lecteur.tracks().first().ok_or("MP3 sans piste")?.clone();
    let Some(CodecParameters::Audio(params)) = piste.codec_params else {
        return Err("MP3 : paramètres audio absents".into());
    };
    let mut dec = MpaDecoder::try_new(&params, &AudioDecoderOptions::default()).map_err(|e| e.to_string())?;
    let mut pcm = Pcm::default();
    let mut tampon: Vec<i16> = Vec::new();
    loop {
        let paquet = match lecteur.next_packet() {
            Ok(Some(p)) => p,
            Ok(None) => break,
            Err(_) => break,
        };
        match dec.decode(&paquet) {
            Ok(buf) => {
                pcm.frequence = buf.spec().rate();
                pcm.canaux = buf.spec().channels().count() as u16;
                tampon.clear();
                buf.copy_to_vec_interleaved(&mut tampon);
                pcm.echantillons.extend_from_slice(&tampon);
            }
            Err(_) => continue,
        }
    }
    if pcm.frequence == 0 {
        return Err("MP3 vide".into());
    }
    Ok(pcm)
}

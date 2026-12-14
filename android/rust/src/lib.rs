//! `libmain.so` de l'app Android : point d'entrée `SDL_main` appelé par
//! `SDLActivity` (classe `org.github.primegirl.port.PrimeGirlActivity`).
//!
//! Le lanceur du moteur (`moteur/src/main.rs`) est compilé ici comme module,
//! tel quel : l'app passe par exactement les mêmes options et la même boucle
//! SDL que sur le Mac. Ce qui est propre à Android et n'a pas sa place dans
//! le moteur :
//! - les sorties standard et d'erreur partent dans le journal (`logcat`,
//!   étiquette `PrimeGirl`) ;
//! - options réservées à l'app, retirées avant le lanceur :
//!   `--android-sauvegardes DOSSIER` (`save/` dans le dossier du jeu :
//!   créé, devient le dossier courant et la variable `PG_SAUVEGARDES`, puis
//!   passé au moteur comme `--sauvegardes`) ;
//!   `--android-anciennes-sauvegardes DOSSIER` (stockage privé de l'app,
//!   où les versions précédentes rangeaient les sauvegardes : chaque
//!   fichier y est déplacé vers le nouveau dossier, sans jamais en écraser
//!   un).
//!
//! Le choix des fichiers (dossier du jeu, script anglais, banque de sons,
//! options du joueur) est fait côté Java (`PrimeGirlActivity`).

use std::ffi::{CStr, c_char, c_int};
use std::process::ExitCode;

#[allow(dead_code, clippy::all)]
#[path = "../../../moteur/src/main.rs"]
mod lanceur;

const ETIQUETTE: &CStr = c"PrimeGirl";

#[link(name = "log")]
unsafe extern "C" {
    fn __android_log_write(prio: c_int, tag: *const c_char, text: *const c_char) -> c_int;
}

unsafe extern "C" {
    fn pipe(fds: *mut c_int) -> c_int;
    fn dup2(old: c_int, new: c_int) -> c_int;
}

const ANDROID_LOG_INFO: c_int = 4;

fn journal(ligne: &str) {
    let c = std::ffi::CString::new(ligne.replace('\0', " ")).unwrap_or_default();
    unsafe { __android_log_write(ANDROID_LOG_INFO, ETIQUETTE.as_ptr(), c.as_ptr()) };
}

/// Redirige les descripteurs 1 et 2 vers un tube lu par un fil qui écrit
/// chaque ligne dans le journal d'Android.
fn sorties_vers_journal() {
    static FAIT: std::sync::Once = std::sync::Once::new();
    FAIT.call_once(|| {
        let mut fds = [0 as c_int; 2];
        if unsafe { pipe(fds.as_mut_ptr()) } != 0 {
            return;
        }
        unsafe {
            dup2(fds[1], 1);
            dup2(fds[1], 2);
        }
        let lecture = fds[0];
        let _ = std::thread::Builder::new().name("journal".into()).spawn(move || {
            use std::io::{BufRead, BufReader};
            use std::os::fd::FromRawFd;
            let f = unsafe { std::fs::File::from_raw_fd(lecture) };
            for ligne in BufReader::new(f).split(b'\n').map_while(Result::ok) {
                journal(&String::from_utf8_lossy(&ligne));
            }
        });
    });
}

/// Déplace les sauvegardes d'un ancien dossier vers le nouveau : copie
/// synchronisée sur le disque, relue et comparée, puis effacement de
/// l'original. Un fichier déjà présent à l'arrivée n'est jamais écrasé
/// (l'ancien reste alors où il était, et le journal le dit).
fn deplacer_sauvegardes(ancien: &std::path::Path, nouveau: &std::path::Path) {
    use std::io::Write;
    let Ok(liste) = std::fs::read_dir(ancien) else { return };
    let mut n = 0;
    for f in liste.flatten() {
        let nom = f.file_name();
        let nom_s = nom.to_string_lossy().into_owned();
        if !f.path().is_file() || nom_s.ends_with(".tmp") {
            continue;
        }
        let dest = nouveau.join(&nom);
        if dest.exists() {
            eprintln!("[android] ancienne sauvegarde {nom_s} gardée dans {} : {nom_s} existe déjà dans {}", ancien.display(), nouveau.display());
            continue;
        }
        let res = (|| -> std::io::Result<()> {
            let octets = std::fs::read(f.path())?;
            let tmp = nouveau.join(format!("{nom_s}.tmp"));
            {
                let mut o = std::fs::File::create(&tmp)?;
                o.write_all(&octets)?;
                o.sync_all()?;
            }
            std::fs::rename(&tmp, &dest)?;
            if std::fs::read(&dest)? != octets {
                return Err(std::io::Error::other("copie différente de l'original"));
            }
            std::fs::remove_file(f.path())
        })();
        match res {
            Ok(()) => n += 1,
            Err(e) => eprintln!("[android] {nom_s} non déplacée : {e}"),
        }
    }
    if n > 0 {
        eprintln!("[android] {n} fichiers de sauvegarde déplacés de {} vers {}", ancien.display(), nouveau.display());
    }
    let _ = std::fs::remove_dir(ancien);
}

/// Retire les options propres à l'app et les applique.
fn options_app(args: Vec<String>) -> Vec<String> {
    let mut reste = Vec::new();
    let mut anciennes = None;
    let mut sauvegardes = None;
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--android-anciennes-sauvegardes" => anciennes = it.next(),
            "--android-sauvegardes" => {
                if let Some(d) = it.next() {
                    if let Err(e) = std::fs::create_dir_all(&d) {
                        eprintln!("[android] {d} : {e}");
                    }
                    if let Err(e) = std::env::set_current_dir(&d) {
                        eprintln!("[android] {d} : {e}");
                    }
                    // Avant toute création de fil par le moteur.
                    unsafe { std::env::set_var("PG_SAUVEGARDES", &d) };
                    reste.push("--sauvegardes".into());
                    reste.push(d.clone());
                    sauvegardes = Some(d);
                }
            }
            _ => reste.push(a),
        }
    }
    if let (Some(a), Some(n)) = (anciennes, sauvegardes)
        && a != n
    {
        deplacer_sauvegardes(std::path::Path::new(&a), std::path::Path::new(&n));
    }
    reste
}

/// Appelé par SDL (`SDLActivity.nativeRunMain`) sur son fil principal.
///
/// # Safety
/// `argv` contient `argc` chaînes C valides (fournies par SDL).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn SDL_main(argc: c_int, argv: *mut *mut c_char) -> c_int {
    sorties_vers_journal();
    let mut args = Vec::new();
    for i in 0..argc.max(0) as usize {
        let p = unsafe { *argv.add(i) };
        if !p.is_null() {
            args.push(unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned());
        }
    }
    // argv[0] est le nom de la bibliothèque (« app_process » ou « SDL_app »).
    if !args.is_empty() {
        args.remove(0);
    }
    eprintln!("[android] arguments : {}", args.join(" "));
    let args = options_app(args);
    match std::panic::catch_unwind(|| lanceur::principal(args)) {
        Ok(c) if c == ExitCode::SUCCESS => 0,
        Ok(_) => 1,
        Err(_) => {
            eprintln!("[android] le moteur s'est arrêté sur une erreur (panique)");
            2
        }
    }
}

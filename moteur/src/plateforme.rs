//! Adaptations à la plateforme de la boucle de fenêtre (SDL3) : écran
//! tactile, mise en arrière-plan, indications données à SDL.
//!
//! Le reste du moteur ne voit que la souris et le clavier : les gestes sont
//! traduits en événements SDL de souris et de clavier poussés dans la file
//! (`SDL_PushEvent`), que la boucle traite comme ceux d'une vraie souris.
//! Ainsi, ce que le moteur fait d'un clic droit ou de la touche Ctrl vaut
//! aussi au doigt, sans code propre à Android dans le moteur.
//!
//! Gestes (choisis pour ne pas gêner la lecture : un appui simple reste un
//! clic gauche) :
//!
//! | Geste | Événement | Usage |
//! |---|---|---|
//! | appui bref (un doigt) | clic gauche au point touché | avancer, choisir un mot-clé ou une option ; dans la bande du haut, barre de menus |
//! | doigt posé ou qui glisse | déplacement de la souris, bouton tenu (`Tactile::tenu`) | surbrillance sous le doigt, curseurs de VOLUME |
//! | glissement vertical | molette (un cran pour 30 px du jeu ; vers le bas = cran positif) | défiler le LOG ; vers le bas en jeu, ouvrir le LOG |
//! | appui long (500 ms, un doigt, sans glisser), hors menu | clic droit | cacher la fenêtre de texte, refermer la barre |
//! | deux doigts posés | Ctrl gauche tenu jusqu'au lever | saut (avance rapide) tant qu'on tient |
//!
//! La touche Retour d'Android n'est pas traitée ici mais par la boucle, qui
//! sait si un menu est ouvert : elle le referme (clic droit), sinon elle
//! demande de quitter (confirmation du moteur).
//!
//! Sur Android, SDL bloque la boucle quand l'app passe en arrière-plan et
//! coupe le son (`SDL_HINT_ANDROID_BLOCK_ON_PAUSE`, par défaut) ; au retour,
//! l'horloge du jeu doit sauter la durée de la pause, sinon les effets et
//! la vidéo rattraperaient d'un coup le temps écoulé (`Pause`).

use std::mem::zeroed;

use sdl3_sys::everything::*;

/// Durée d'un appui long (clic droit).
const APPUI_LONG_MS: u64 = 500;
/// Android : fenêtre toujours en plein écran (pas de réduction ni de mode
/// fenêtré), écran tactile.
pub const ANDROID: bool = cfg!(target_os = "android");

/// Glissement vertical (en pixels de l'image du jeu, 640×480) qui vaut un
/// cran de molette.
const CRAN_JEU: f32 = 30.0;

/// Glissement toléré pour un appui, en part de la plus petite dimension de
/// la fenêtre (3 % : 55 pixels sur l'écran intérieur du téléphone pliant essayé, 3,3 mm).
const TOLERANCE: f32 = 0.03;

/// Indications à donner à SDL avant `SDL_Init`.
pub fn avant_sdl() {
    let regler = |nom: *const std::ffi::c_char, valeur: &std::ffi::CStr| unsafe {
        SDL_SetHint(nom, valeur.as_ptr());
    };
    // Les doigts sont traités ici (`Tactile`) : pas de souris simulée par
    // SDL, ni de doigt simulé par la souris.
    regler(SDL_HINT_TOUCH_MOUSE_EVENTS, c"0");
    regler(SDL_HINT_MOUSE_TOUCH_EVENTS, c"0");
    // Android : la touche Retour arrive comme une touche au lieu de fermer
    // l'activité ; paysage seulement.
    regler(SDL_HINT_ANDROID_TRAP_BACK_BUTTON, c"1");
    regler(SDL_HINT_ORIENTATIONS, c"LandscapeLeft LandscapeRight");
}

/// Drapeaux de la fenêtre : plein écran sur Android (l'activité est en mode
/// immersif), fenêtre redimensionnable ailleurs.
pub fn drapeaux_fenetre() -> SDL_WindowFlags {
    if cfg!(target_os = "android") { SDL_WINDOW_FULLSCREEN } else { SDL_WINDOW_RESIZABLE }
}

#[derive(Clone, Copy)]
struct Doigt {
    id: SDL_FingerID,
    /// Position de départ et position courante, en coordonnées de fenêtre.
    depart: (f32, f32),
    pos: (f32, f32),
    debut_ms: u64,
    /// Le doigt a glissé au-delà de la tolérance : ses mouvements verticaux
    /// deviennent des crans de molette, comptés depuis `ancre_y`.
    glisse: bool,
    ancre_y: f32,
}

/// Reconnaissance des gestes (voir l'en-tête du module).
pub struct Tactile {
    fenetre: *mut SDL_Window,
    doigts: Vec<Doigt>,
    /// Le geste en cours n'est plus un appui simple (glissement, appui
    /// long déjà rendu, second doigt) : pas de clic au lever.
    annule: bool,
    /// Ctrl simulé enfoncé (deux doigts).
    saut: bool,
    /// Écrire chaque geste reconnu sur la sortie d'erreur (`--trace`).
    pub journal: bool,
    /// L'appui long fait-il un clic droit ? Faux pendant qu'une fenêtre de
    /// menu est ouverte (le clic droit y annule : un doigt resté posé sur
    /// un curseur de VOLUME ne doit pas refermer l'écran). Réglé par la
    /// boucle à chaque image.
    pub appui_long: bool,
}

impl Tactile {
    pub fn new(fenetre: *mut SDL_Window) -> Tactile {
        Tactile { fenetre, doigts: Vec::new(), annule: false, saut: false, journal: false, appui_long: true }
    }

    /// Un seul doigt posé (bouton gauche tenu : curseurs de VOLUME).
    pub fn tenu(&self) -> bool {
        self.doigts.len() == 1 && !self.saut
    }

    fn taille(&self) -> (f32, f32) {
        let (mut l, mut h) = (0, 0);
        unsafe { SDL_GetWindowSize(self.fenetre, &mut l, &mut h) };
        (l.max(1) as f32, h.max(1) as f32)
    }

    fn id_fenetre(&self) -> SDL_WindowID {
        unsafe { SDL_GetWindowID(self.fenetre) }
    }

    fn pousser(mut ev: SDL_Event) {
        unsafe { SDL_PushEvent(&mut ev) };
    }

    fn mouvement(&mut self, p: (f32, f32)) {
        let mut ev: SDL_Event = unsafe { zeroed() };
        ev.motion = SDL_MouseMotionEvent {
            r#type: SDL_EVENT_MOUSE_MOTION,
            timestamp: unsafe { SDL_GetTicksNS() },
            windowID: self.id_fenetre(),
            x: p.0,
            y: p.1,
            ..Default::default()
        };
        Self::pousser(ev);
    }

    fn bouton(&mut self, p: (f32, f32), bouton: u8) {
        if self.journal {
            eprintln!("[tactile] clic {} en ({:.0}, {:.0})", if bouton == SDL_BUTTON_LEFT as u8 { "gauche" } else { "droit" }, p.0, p.1);
        }
        self.mouvement(p);
        for bas in [true, false] {
            let mut ev: SDL_Event = unsafe { zeroed() };
            ev.button = SDL_MouseButtonEvent {
                r#type: if bas { SDL_EVENT_MOUSE_BUTTON_DOWN } else { SDL_EVENT_MOUSE_BUTTON_UP },
                timestamp: unsafe { SDL_GetTicksNS() },
                windowID: self.id_fenetre(),
                button: bouton,
                down: bas,
                clicks: 1,
                x: p.0,
                y: p.1,
                ..Default::default()
            };
            Self::pousser(ev);
        }
    }

    fn molette(&mut self, p: (f32, f32), crans: f32) {
        if self.journal {
            eprintln!("[tactile] molette {crans:+} en ({:.0}, {:.0})", p.0, p.1);
        }
        let mut ev: SDL_Event = unsafe { zeroed() };
        ev.wheel = SDL_MouseWheelEvent {
            r#type: SDL_EVENT_MOUSE_WHEEL,
            timestamp: unsafe { SDL_GetTicksNS() },
            windowID: self.id_fenetre(),
            y: crans,
            integer_y: crans as i32,
            direction: SDL_MOUSEWHEEL_NORMAL,
            mouse_x: p.0,
            mouse_y: p.1,
            ..Default::default()
        };
        Self::pousser(ev);
    }

    fn touche_ctrl(&mut self, bas: bool) {
        if self.saut == bas {
            return;
        }
        self.saut = bas;
        if self.journal {
            eprintln!("[tactile] saut {}", if bas { "tenu" } else { "relâché" });
        }
        let mut ev: SDL_Event = unsafe { zeroed() };
        ev.key = SDL_KeyboardEvent {
            r#type: if bas { SDL_EVENT_KEY_DOWN } else { SDL_EVENT_KEY_UP },
            timestamp: unsafe { SDL_GetTicksNS() },
            windowID: self.id_fenetre(),
            scancode: SDL_SCANCODE_LCTRL,
            key: SDLK_LCTRL,
            r#mod: if bas { SDL_KMOD_LCTRL } else { SDL_KMOD_NONE },
            down: bas,
            ..Default::default()
        };
        Self::pousser(ev);
    }

    /// Traite un événement avant la boucle du moteur. Rend `true` s'il est
    /// consommé (doigts) : la boucle l'ignore alors, et reçoit à la place
    /// les événements de souris ou de clavier poussés.
    pub fn evenement(&mut self, ev: &SDL_Event) -> bool {
        let t = unsafe { ev.r#type };
        let doigt = t == SDL_EVENT_FINGER_DOWN.0
            || t == SDL_EVENT_FINGER_UP.0
            || t == SDL_EVENT_FINGER_MOTION.0
            || t == SDL_EVENT_FINGER_CANCELED.0;
        if !doigt {
            return false;
        }
        let f = unsafe { ev.tfinger };
        let (l, h) = self.taille();
        let p = (f.x * l, f.y * h);
        let maintenant = unsafe { SDL_GetTicks() };
        if t == SDL_EVENT_FINGER_DOWN.0 {
            self.doigts.retain(|d| d.id != f.fingerID);
            self.doigts.push(Doigt { id: f.fingerID, depart: p, pos: p, debut_ms: maintenant, glisse: false, ancre_y: p.1 });
            if self.doigts.len() == 1 {
                self.annule = false;
                self.mouvement(p);
            } else {
                self.annule = true;
                self.touche_ctrl(true);
            }
        } else if t == SDL_EVENT_FINGER_MOTION.0 {
            let tol = TOLERANCE * l.min(h);
            // Pixels de fenêtre par cran : l'image de 480 lignes occupe
            // au plus la hauteur de la fenêtre (bandes noires à côté).
            let cran = CRAN_JEU * (h / 480.0).min(l / 640.0);
            let seul = self.doigts.len() == 1;
            let mut crans = 0.0;
            if let Some(d) = self.doigts.iter_mut().find(|d| d.id == f.fingerID) {
                d.pos = p;
                if !d.glisse && (p.0 - d.depart.0).hypot(p.1 - d.depart.1) > tol {
                    d.glisse = true;
                    d.ancre_y = p.1;
                }
                if d.glisse && seul {
                    crans = ((p.1 - d.ancre_y) / cran).trunc();
                    d.ancre_y += crans * cran;
                }
            }
            if self.doigts.iter().any(|d| d.glisse) {
                self.annule = true;
            }
            if seul {
                self.mouvement(p);
                if crans != 0.0 {
                    self.molette(p, crans);
                }
            }
        } else {
            let seul = self.doigts.len() == 1;
            let annule = self.annule || t == SDL_EVENT_FINGER_CANCELED.0;
            self.doigts.retain(|d| d.id != f.fingerID);
            if seul && !annule {
                self.bouton(p, SDL_BUTTON_LEFT as u8);
            }
            if self.doigts.is_empty() {
                self.touche_ctrl(false);
                self.annule = false;
            }
        }
        true
    }

    /// À appeler à chaque image : rend l'appui long quand le doigt est resté
    /// posé assez longtemps.
    pub fn image(&mut self) {
        if self.annule || self.doigts.len() != 1 || !self.appui_long {
            return;
        }
        let d = self.doigts[0];
        if unsafe { SDL_GetTicks() } >= d.debut_ms + APPUI_LONG_MS {
            self.annule = true;
            self.bouton(d.pos, SDL_BUTTON_RIGHT as u8);
        }
    }
}

/// Temps passé en arrière-plan, à retirer de l'horloge du jeu.
///
/// SDL ne met pas les événements d'arrière-plan dans la file : ils ne
/// passent que par les observateurs (`SDL_AddEventWatch`), appelés sur le
/// fil qui pompe les événements, ici le fil du jeu.
pub struct Pause {
    _prive: (),
}

/// Début de la pause en cours (ms, `SDL_GetTicks`), 0 sinon.
static PAUSE_DEPUIS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
/// L'app vient de passer en arrière-plan (pas encore rendu par
/// `Pause::arriere_plan`).
static ARRIERE_PLAN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Durée des pauses finies, pas encore rendue par `Pause::prendre`.
static PAUSE_CUMUL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

unsafe extern "C" fn observer(_: *mut std::ffi::c_void, ev: *mut SDL_Event) -> bool {
    use std::sync::atomic::Ordering::SeqCst;
    let t = unsafe { (*ev).r#type };
    let maintenant = unsafe { SDL_GetTicks() }.max(1);
    if t == SDL_EVENT_WILL_ENTER_BACKGROUND.0 || t == SDL_EVENT_DID_ENTER_BACKGROUND.0 {
        if PAUSE_DEPUIS.compare_exchange(0, maintenant, SeqCst, SeqCst).is_ok() {
            ARRIERE_PLAN.store(true, SeqCst);
        }
    } else if t == SDL_EVENT_WILL_ENTER_FOREGROUND.0 || t == SDL_EVENT_DID_ENTER_FOREGROUND.0 {
        let d = PAUSE_DEPUIS.swap(0, SeqCst);
        if d > 0 {
            PAUSE_CUMUL.fetch_add(maintenant.saturating_sub(d), SeqCst);
        }
    }
    true
}

impl Pause {
    /// Installe l'observateur (après `SDL_Init`).
    pub fn installer() -> Pause {
        unsafe { SDL_AddEventWatch(Some(observer), std::ptr::null_mut()) };
        Pause { _prive: () }
    }

    /// Vrai une fois après chaque passage en arrière-plan. SDL rend la main
    /// à la boucle une dernière fois avant de la bloquer (fin du tour de
    /// `SDL_PollEvent` où la pause a été vue, voir `Android_PumpEvents`) :
    /// c'est là qu'il faut écrire ce qui doit survivre si Android tue l'app.
    pub fn arriere_plan(&mut self) -> bool {
        ARRIERE_PLAN.swap(false, std::sync::atomic::Ordering::SeqCst)
    }

    /// Rend la durée des pauses finies depuis le dernier appel (ms).
    pub fn prendre(&mut self) -> Option<u64> {
        match PAUSE_CUMUL.swap(0, std::sync::atomic::Ordering::SeqCst) {
            0 => None,
            ms => Some(ms),
        }
    }
}

impl Drop for Pause {
    fn drop(&mut self) {
        unsafe { SDL_RemoveEventWatch(Some(observer), std::ptr::null_mut()) };
    }
}

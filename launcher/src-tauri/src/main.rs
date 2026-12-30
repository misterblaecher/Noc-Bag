#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Pont entre l'interface et le moteur. L'interface ne donne jamais de chemin ni d'adresse : seulement des noms connus.
use base64::Engine;
use noyau::{
    config::{self, Config},
    env::Env,
    erreur::{Erreur, Resultat},
    etat::Etat,
    fichiers,
    installation::{self, Gardes},
    officiel, serveur,
};
use serde::Serialize;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering::SeqCst},
        Mutex,
    },
    time::Duration,
};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;

const SITE: &str = "https://misterblaecher.github.io/Noc-Bag/";

struct App {
    env: Env,
    etat: Mutex<Etat>,
    config: Mutex<(Config, bool)>,
    occupe: AtomicBool,
    essai: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Vue {
    config: Config,
    /// Faux tant que le site n'a jamais répondu : l'adresse est alors inconnue, pas « fermée ».
    connue: bool,
    situation: installation::Situation,
    profil: String,
    memoire: u32,
    memoire_a_la_main: bool,
    memoire_pc: u32,
    conseil: String,
    dossier: String,
    version: &'static str,
    nouvelle_version: bool,
}

/// Une seule opération à la fois sur les fichiers.
struct Verrou<'a>(&'a AtomicBool);
impl<'a> Verrou<'a> {
    fn prendre(app: &'a App) -> Resultat<Self> {
        if app.occupe.swap(true, SeqCst) {
            return Err(Erreur::new("occupe", "Déjà en cours.", "Une opération est en cours.", "Attends qu’elle se termine."));
        }
        Ok(Self(&app.occupe))
    }
}
impl Drop for Verrou<'_> {
    fn drop(&mut self) {
        self.0.store(false, SeqCst);
    }
}

fn numero(v: &str) -> Vec<u32> {
    v.split('.').map(|x| x.parse().unwrap_or(0)).collect()
}

impl App {
    fn vue(&self) -> Vue {
        let e = self.etat.lock().unwrap().clone();
        let (config, connue) = self.config.lock().unwrap().clone();
        let memoire_pc = fichiers::memoire_go();
        Vue {
            situation: installation::situation(&self.env, &e, &config),
            memoire: installation::memoire(&e, &config),
            memoire_a_la_main: e.memoire.is_some(),
            memoire_pc,
            conseil: config.conseil(memoire_pc).into(),
            dossier: e.jeu(&self.env).display().to_string(),
            version: env!("CARGO_PKG_VERSION"),
            nouvelle_version: numero(&config.launcher.version) > numero(env!("CARGO_PKG_VERSION")),
            profil: config.profil(&e.profil).id.clone(),
            connue,
            config,
        }
    }
    /// Travaille sur une copie, puis garde l'état même en cas d'échec : c'est ce qui permet la reprise.
    fn avec<T>(&self, quoi: &str, f: impl FnOnce(&mut Etat, &Config) -> Resultat<T>) -> Resultat<T> {
        let _v = Verrou::prendre(self)?;
        let mut e = self.etat.lock().unwrap().clone();
        let c = self.config.lock().unwrap().0.clone();
        fichiers::noter(&self.env.donnees, &format!("{quoi} : début (profil {})", e.profil));
        let r = f(&mut e, &c);
        *self.etat.lock().unwrap() = e;
        match &r {
            Ok(_) => fichiers::noter(&self.env.donnees, &format!("{quoi} : terminé")),
            Err(x) => fichiers::noter(&self.env.donnees, &format!("{quoi} : {x}")),
        }
        r
    }
    fn ouvrir_officiel(&self, o: &noyau::env::Officiel) -> Resultat<()> {
        if self.essai { Ok(()) } else { officiel::ouvrir(o) }
    }
}

fn icone() -> String {
    format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(include_bytes!("../icons/profil.png")))
}

async fn fond<T: Send + 'static>(app: AppHandle, f: impl FnOnce(&AppHandle, &App) -> T + Send + 'static) -> T {
    tauri::async_runtime::spawn_blocking(move || f(&app, &app.state::<App>())).await.expect("tâche de fond")
}

#[tauri::command]
fn vue(app: State<App>) -> Vue {
    app.vue()
}

/// Relit launcher.json sur le site. Faux si le launcher garde sa copie locale.
#[tauri::command]
async fn rafraichir(app: AppHandle) -> bool {
    fond(app, |_, a| match config::distante(&a.env) {
        Ok(c) => {
            *a.config.lock().unwrap() = (c, true);
            true
        }
        Err(e) => {
            fichiers::noter(&a.env.donnees, &format!("launcher.json : {e}"));
            false
        }
    })
    .await
}

#[tauri::command]
async fn etat_serveur(app: AppHandle) -> serveur::EtatServeur {
    fond(app, |_, a| {
        let adresse = a.config.lock().unwrap().0.serveur.adresse.clone();
        serveur::interroger(&adresse, Duration::from_secs(5))
    })
    .await
}

#[tauri::command]
async fn installer(app: AppHandle, complet: bool) -> Resultat<Gardes> {
    fond(app, move |h, a| {
        // On installe avec les informations du moment. Sans Internet, la dernière copie reçue du site suffit.
        match config::distante(&a.env) {
            Ok(c) => *a.config.lock().unwrap() = (c, true),
            Err(e) if !a.config.lock().unwrap().1 => return Err(e),
            Err(e) => fichiers::noter(&a.env.donnees, &format!("launcher.json : {e}")),
        }
        let mut dernier = std::time::Instant::now() - Duration::from_secs(1);
        let mut etape = "";
        a.avec(if complet { "Réparation" } else { "Installation" }, |e, c| {
            installation::installer(&a.env, e, c, &icone(), complet, &|o| a.ouvrir_officiel(o), &mut |x| {
                // Assez d'étapes pour l'œil, pas assez pour noyer l'interface.
                if x.etape != etape || dernier.elapsed() > Duration::from_millis(60) || x.valeur >= 1.0 {
                    etape = x.etape;
                    dernier = std::time::Instant::now();
                    let _ = h.emit("avancement", x);
                }
            })
        })
    })
    .await
}

#[tauri::command]
async fn jouer(app: AppHandle) -> Resultat<Gardes> {
    fond(app, |_, a| a.avec("Jouer", |e, c| installation::jouer(&a.env, e, c, &icone(), &|o| a.ouvrir_officiel(o)))).await
}

#[tauri::command]
fn choisir_profil(app: State<App>, id: String) -> Resultat<Vue> {
    app.avec("Profil", |e, c| {
        e.profil = c.profil(&id).id.clone();
        e.enregistrer(&app.env)
    })?;
    Ok(app.vue())
}

/// `None` revient à la mémoire conseillée par le profil.
#[tauri::command]
fn choisir_memoire(app: State<App>, go: Option<u32>) -> Resultat<Vue> {
    app.avec("Mémoire", |e, _| {
        e.memoire = go.map(|g| g.clamp(2, fichiers::memoire_go().saturating_sub(2).clamp(2, 32)));
        // Réglage fait ici, exprès : il passe devant une valeur posée plus tôt dans le launcher officiel.
        e.ecrit.memoire = noyau::profils::memoire_actuelle(&app.env).or(e.ecrit.memoire);
        e.enregistrer(&app.env)
    })?;
    Ok(app.vue())
}

#[tauri::command]
async fn choisir_dossier(app: AppHandle) -> Resultat<Vue> {
    fond(app, |h, a| {
        if let Some(d) = h.dialog().file().set_title("Où installer le jeu ?").blocking_pick_folder().and_then(|d| d.into_path().ok()) {
            a.avec("Dossier", |e, _| {
                let nouveau = installation::dossier_choisi(&a.env, &d)?;
                if nouveau != e.jeu(&a.env) {
                    e.dossier = Some(nouveau);
                    // Les fichiers du jeu sont à refaire dans le nouveau dossier ; ce qu'on y a écrit repart de zéro.
                    e.installe = None;
                    e.ecrit = noyau::etat::Ecrit { neoforge: std::mem::take(&mut e.ecrit.neoforge), memoire: e.ecrit.memoire, ..Default::default() };
                }
                e.enregistrer(&a.env)
            })?;
        }
        Ok(a.vue())
    })
    .await
}

#[tauri::command]
async fn desinstaller(app: AppHandle, tout: bool) -> Resultat<bool> {
    fond(app, move |_, a| a.avec("Désinstallation", |e, _| installation::desinstaller(&a.env, e, tout))).await
}

#[tauri::command]
async fn ouvrir(app: AppHandle, cible: String) -> Resultat<()> {
    fond(app, move |_, a| {
        let c = a.config.lock().unwrap().0.clone();
        let e = a.etat.lock().unwrap().clone();
        let lien = match cible.as_str() {
            "site" => SITE.to_string(),
            "carte" => format!("{SITE}carte.html"),
            "encyclopedie" => format!("{SITE}encyclopedie.html"),
            "regles" => format!("{SITE}regles.html"),
            "version" => "https://github.com/misterblaecher/Noc-Bag/releases/latest".into(),
            "minecraft" => "https://www.minecraft.net/download".into(),
            "discord" if !c.discord.is_empty() => c.discord,
            "officiel" => return a.ouvrir_officiel(&officiel::trouver(&a.env)?),
            "journaux" | "dossier" => {
                let d = if cible == "dossier" { e.jeu(&a.env) } else { a.env.donnees.join("journaux") };
                if !d.is_dir() && cible == "dossier" {
                    return Err(Erreur::new("dossier-vide", "Rien à ouvrir.", "Le jeu n’est pas encore installé.", "Installe-le depuis l’écran Jouer."));
                }
                fichiers::creer(&d)?;
                return tauri_plugin_opener::open_path(&d, None::<&str>).map_err(|x| Erreur::new("ouvrir", "Dossier inaccessible.", "Windows n’a pas pu ouvrir ce dossier.", format!("Ouvre-le à la main : {}", d.display())).detail(x));
            }
            _ => return Ok(()),
        };
        tauri_plugin_opener::open_url(&lien, None::<&str>)
            .map_err(|x| Erreur::new("ouvrir", "Lien inaccessible.", "Windows n’a pas pu ouvrir ton navigateur.", format!("Va sur {lien}")).detail(x))
    })
    .await
}

/// Version de développement seulement : `NOCBAG_FAUX_PC` et `NOCBAG_FAUX_WEB` remplacent le vrai PC et le vrai réseau.
fn environnement() -> (Env, bool) {
    #[allow(unused_mut)]
    let mut env = Env::systeme();
    #[cfg(debug_assertions)]
    if let (Some(r), Ok(web)) = (std::env::var_os("NOCBAG_FAUX_PC").map(std::path::PathBuf::from), std::env::var("NOCBAG_FAUX_WEB")) {
        env.minecraft = r.join(".minecraft");
        env.donnees = r.join("donnees");
        env.jeu_defaut = r.join("jeu");
        env.officiels = vec![noyau::env::Officiel::Programme(r.join("MinecraftLauncher.exe"))];
        env.urls = noyau::env::Urls {
            config: format!("{web}/launcher.json"),
            neoforge: format!("{web}/neoforge"),
            modrinth: format!("{web}/modrinth"),
            adoptium: format!("{web}/adoptium"),
            permis: vec![format!("{web}/")],
        };
        env.presse = true;
        return (env, true);
    }
    (env, false)
}

fn main() {
    let (env, essai) = environnement();
    let deja = env.donnees.join("cache/launcher.json").is_file();
    let app = App { etat: Mutex::new(Etat::lire(&env)), config: Mutex::new((config::locale(&env), deja)), occupe: AtomicBool::new(false), essai, env };
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|h, _, _| {
            if let Some(f) = h.get_webview_window("main") {
                let _ = f.unminimize();
                let _ = f.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .manage(app)
        .invoke_handler(tauri::generate_handler![vue, rafraichir, etat_serveur, installer, jouer, choisir_profil, choisir_memoire, choisir_dossier, desinstaller, ouvrir])
        .run(tauri::generate_context!())
        .expect("démarrage du launcher");
}

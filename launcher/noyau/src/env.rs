//! Tous les chemins et toutes les adresses passent par ici. Les tests fournissent les leurs.
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Env {
    /// Dossier `.minecraft` du launcher officiel.
    pub minecraft: PathBuf,
    /// Données du launcher : état, cache, journaux, Java portable.
    pub donnees: PathBuf,
    /// Dossier de jeu proposé par défaut.
    pub jeu_defaut: PathBuf,
    /// Emplacements où chercher le launcher officiel.
    pub officiels: Vec<Officiel>,
    /// Exécutables Java à essayer, dans l'ordre.
    pub javas: Vec<PathBuf>,
    pub urls: Urls,
    /// Vrai si une seule tentative réseau suffit (tests).
    pub presse: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Officiel {
    /// Exécutable classique.
    Programme(PathBuf),
    /// Application du Microsoft Store : dossier témoin et identifiant à ouvrir.
    Store { temoin: PathBuf, id: String },
}

#[derive(Debug, Clone)]
pub struct Urls {
    pub config: String,
    pub neoforge: String,
    pub modrinth: String,
    pub adoptium: String,
    /// Débuts d'adresse acceptés pour un téléchargement. Tout le reste est refusé.
    pub permis: Vec<String>,
}

pub const STORE: &str = "Microsoft.4297127D64EC6_8wekyb3d8bbwe";

impl Default for Urls {
    fn default() -> Self {
        Self {
            config: "https://misterblaecher.github.io/Noc-Bag/launcher.json".into(),
            neoforge: "https://maven.neoforged.net/releases/net/neoforged/neoforge".into(),
            modrinth: "https://api.modrinth.com/v2".into(),
            adoptium: "https://api.adoptium.net/v3".into(),
            permis: [
                "https://maven.neoforged.net/releases/",
                "https://cdn.modrinth.com/data/",
                "https://github.com/adoptium/",
            ]
            .map(String::from)
            .to_vec(),
        }
    }
}

impl Env {
    pub fn systeme() -> Self {
        let var = |n: &str| std::env::var_os(n).map(PathBuf::from);
        let maison = var("USERPROFILE").or_else(|| var("HOME")).unwrap_or_default();
        let itinerant = var("APPDATA").unwrap_or_else(|| maison.join("AppData/Roaming"));
        let local = var("LOCALAPPDATA").unwrap_or_else(|| maison.join("AppData/Local"));
        let minecraft = itinerant.join(".minecraft");
        let paquet = local.join("Packages").join(STORE);

        let mut officiels = vec![];
        for p in registre_officiel().into_iter().chain(
            ["ProgramFiles(x86)", "ProgramFiles"]
                .iter()
                .filter_map(|v| var(v))
                .map(|p| p.join("Minecraft Launcher").join("MinecraftLauncher.exe")),
        ) {
            officiels.push(Officiel::Programme(p));
        }
        officiels.insert(0, Officiel::Store { temoin: paquet.clone(), id: format!("{STORE}!Minecraft") });

        let exe = if cfg!(windows) { "java.exe" } else { "java" };
        let donnees = local.join("Noc-Bag");
        let mut javas = vec![donnees.join("java").join("bin").join(exe)];
        let delta = Path::new("runtime/java-runtime-delta/windows-x64/java-runtime-delta/bin").join(exe);
        javas.push(paquet.join("LocalCache/Local").join(&delta));
        for v in ["ProgramFiles(x86)", "ProgramFiles"] {
            if let Some(p) = var(v) {
                javas.push(p.join("Minecraft Launcher").join(&delta));
            }
        }
        javas.push(minecraft.join(&delta));
        if let Some(j) = var("JAVA_HOME") {
            javas.push(j.join("bin").join(exe));
        }
        if let Some(chemins) = std::env::var_os("PATH") {
            javas.extend(std::env::split_paths(&chemins).map(|p| p.join(exe)).filter(|p| p.is_file()));
        }
        Self { minecraft, donnees, jeu_defaut: itinerant.join(".noc-bag"), officiels, javas, urls: Urls::default(), presse: false }
    }
}

#[cfg(windows)]
fn registre_officiel() -> Vec<PathBuf> {
    use winreg::{enums::*, RegKey};
    [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER]
        .into_iter()
        .filter_map(|r| {
            RegKey::predef(r).open_subkey_with_flags(r"SOFTWARE\Mojang\InstalledProducts\Minecraft Launcher", KEY_READ | KEY_WOW64_32KEY).ok()
        })
        .filter_map(|k| k.get_value::<String, _>("InstallExeLocation").ok().or_else(|| k.get_value("InstallLocation").ok()))
        .map(|p| {
            let p = PathBuf::from(p);
            if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) { p } else { p.join("MinecraftLauncher.exe") }
        })
        .collect()
}
#[cfg(not(windows))]
fn registre_officiel() -> Vec<PathBuf> {
    vec![]
}

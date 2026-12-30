//! Faux PC : `.minecraft`, launcher officiel et sources de téléchargement, dans un dossier temporaire.
#![allow(dead_code)]
use noyau::{
    config::Config,
    env::{Env, Officiel, Urls},
    erreur::Resultat,
    etat::Etat,
    installation::{self, Gardes},
};
use sha2::Digest;
use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    path::PathBuf,
    sync::{atomic::{AtomicUsize, Ordering::SeqCst}, Arc, Mutex},
};

#[derive(Default, Clone)]
pub struct Reponse {
    pub corps: Vec<u8>,
    /// Coupe la connexion après ce nombre d'octets, tant qu'il reste des coupures.
    pub coupe: Option<usize>,
    pub coupures: usize,
}

pub struct Web {
    pub base: String,
    pub pages: Arc<Mutex<HashMap<String, Reponse>>>,
    pub demandes: Arc<Mutex<Vec<String>>>,
}

impl Web {
    pub fn new() -> Self {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let pages: Arc<Mutex<HashMap<String, Reponse>>> = Default::default();
        let demandes: Arc<Mutex<Vec<String>>> = Default::default();
        let (p, d) = (pages.clone(), demandes.clone());
        std::thread::spawn(move || {
            for f in l.incoming().flatten() {
                let (p, d) = (p.clone(), d.clone());
                std::thread::spawn(move || {
                    let mut f = f;
                    let mut lignes = vec![];
                    for l in BufReader::new(f.try_clone().unwrap()).lines().map_while(Result::ok) {
                        if l.is_empty() { break }
                        lignes.push(l);
                    }
                    let Some(chemin) = lignes.first().and_then(|l| l.split(' ').nth(1)).map(|c| c.split('?').next().unwrap().to_string()) else { return };
                    let debut: usize = lignes.iter().find_map(|l| l.to_lowercase().strip_prefix("range: bytes=").map(|r| r.trim_end_matches('-').parse().unwrap())).unwrap_or(0);
                    d.lock().unwrap().push(if debut > 0 { format!("{chemin}@{debut}") } else { chemin.clone() });
                    let (corps, coupe) = {
                        let mut p = p.lock().unwrap();
                        let Some(r) = p.get_mut(&chemin) else {
                            let _ = write!(f, "HTTP/1.1 404 X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                            return;
                        };
                        let coupe = if r.coupures > 0 { r.coupures -= 1; r.coupe } else { None };
                        (r.corps.clone(), coupe)
                    };
                    let reste = &corps[debut.min(corps.len())..];
                    let _ = write!(f, "HTTP/1.1 {} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", if debut > 0 { 206 } else { 200 }, reste.len());
                    let _ = f.write_all(&reste[..coupe.unwrap_or(reste.len()).min(reste.len())]);
                });
            }
        });
        Self { base, pages, demandes }
    }
    pub fn poser(&self, chemin: &str, corps: impl Into<Vec<u8>>) {
        self.pages.lock().unwrap().insert(chemin.into(), Reponse { corps: corps.into(), ..Default::default() });
    }
    pub fn vues(&self, bout: &str) -> usize {
        self.demandes.lock().unwrap().iter().filter(|d| d.contains(bout)).count()
    }
}

pub fn zip(fichiers: &[(&str, &[u8], u32)]) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
    for (n, c, m) in fichiers {
        z.start_file(*n, zip::write::SimpleFileOptions::default().unix_permissions(*m)).unwrap();
        z.write_all(c).unwrap();
    }
    z.finish().unwrap().into_inner()
}

pub const FAUX: &[u8] = include_bytes!("../faux-neoforge/faux.jar");
pub const PROFILS: &str = r#"{"profiles":{"abc":{"name":"Mon monde","type":"custom","lastVersionId":"1.20.1","javaArgs":"-Xmx3G"}},"settings":{"locale":"fr-fr"},"version":3}"#;

pub struct Pc {
    pub tmp: tempfile::TempDir,
    pub env: Env,
    pub web: Web,
    pub config: Config,
    pub etat: Etat,
    pub ouvertures: AtomicUsize,
    pub etapes: Vec<(String, f64)>,
    pub jar: Vec<u8>,
}

impl Pc {
    /// Chemin avec espaces, accents et apostrophe : le cas le plus pénible par défaut.
    pub fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let r = tmp.path().join("Élodie d’Août & Cie");
        let web = Web::new();
        let minecraft = r.join("AppData/Roaming/.minecraft");
        std::fs::create_dir_all(&minecraft).unwrap();
        std::fs::write(minecraft.join("launcher_profiles.json"), PROFILS).unwrap();
        let exe = r.join("Minecraft Launcher/MinecraftLauncher.exe");
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::write(&exe, "").unwrap();
        let java = std::env::split_paths(&std::env::var_os("PATH").unwrap()).map(|p| p.join(if cfg!(windows) { "java.exe" } else { "java" })).find(|p| p.is_file());

        let mut config = Config::lire(include_str!("../../../launcher-secours.json")).unwrap();
        config.serveur.adresse = "jeu.exemple.fr:25566".into();
        let jar = zip(&[("META-INF/neoforge.mods.toml", b"modId=\"automodpack\"", 0o644), ("gros.bin", &(0..60_000u32).flat_map(|n| n.wrapping_mul(2654435761).to_le_bytes()).collect::<Vec<_>>(), 0o644)]);
        let env = Env {
            donnees: r.join("AppData/Local/Noc-Bag"),
            jeu_defaut: r.join("AppData/Roaming/.noc-bag"),
            officiels: vec![Officiel::Programme(exe)],
            javas: java.into_iter().collect(),
            urls: Urls { config: format!("{}/launcher.json", web.base), neoforge: format!("{}/neoforge", web.base), modrinth: format!("{}/modrinth", web.base), adoptium: format!("{}/adoptium", web.base), permis: vec![format!("{}/", web.base)] },
            presse: true,
            minecraft,
        };
        let mut pc = Self { tmp, env, web, config, etat: Etat::default(), ouvertures: AtomicUsize::new(0), etapes: vec![], jar: vec![] };
        pc.publier_automodpack(jar);
        let n = "/neoforge/21.1.269/neoforge-21.1.269-installer.jar";
        pc.web.poser(n, FAUX);
        pc.web.poser(&format!("{n}.sha256"), hex::encode(sha2::Sha256::digest(FAUX)));
        pc
    }
    pub fn publier_automodpack(&mut self, jar: Vec<u8>) {
        let h = hex::encode(sha2::Sha512::digest(&jar));
        self.config.versions.automodpack_sha512 = h.clone();
        self.web.poser(&format!("/modrinth/version_file/{h}"), serde_json::json!({"files":[{"url":format!("{}/cdn/amp.jar", self.web.base),"hashes":{"sha512":h}}]}).to_string());
        self.web.poser("/cdn/amp.jar", jar.clone());
        self.jar = jar;
    }
    pub fn installer(&mut self) -> Resultat<Gardes> { self.lancer(false) }
    pub fn lancer(&mut self, complet: bool) -> Resultat<Gardes> {
        let (o, etapes) = (&self.ouvertures, &mut self.etapes);
        etapes.clear();
        installation::installer(&self.env, &mut self.etat, &self.config, "icone", complet, &|_| { o.fetch_add(1, SeqCst); Ok(()) }, &mut |a| etapes.push((a.etape.into(), a.valeur)))
    }
    pub fn jouer(&mut self) -> Resultat<Gardes> {
        let o = &self.ouvertures;
        installation::jouer(&self.env, &mut self.etat, &self.config, "icone", &|_| { o.fetch_add(1, SeqCst); Ok(()) })
    }
    pub fn situation(&self) -> installation::Situation { installation::situation(&self.env, &self.etat, &self.config) }
    pub fn jeu(&self) -> PathBuf { self.etat.jeu(&self.env) }
    pub fn lire(&self, f: &str) -> String { std::fs::read_to_string(self.jeu().join(f)).unwrap() }
    pub fn profils(&self) -> serde_json::Value { serde_json::from_slice(&std::fs::read(self.env.minecraft.join("launcher_profiles.json")).unwrap()).unwrap() }
}

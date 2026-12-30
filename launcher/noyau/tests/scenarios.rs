mod commun;
use commun::*;
use noyau::{config, etat::Etat, installation::{self, Situation::*}, java, nbt, serveur::{self, EtatServeur}};
use std::{fs, io::{Read, Write}, path::Path, sync::atomic::Ordering::SeqCst, time::Duration};

#[test]
fn premiere_installation() {
    let mut pc = Pc::new();
    assert_eq!(pc.situation(), Installer);
    let g = pc.installer().unwrap();
    assert_eq!(g, Default::default());
    assert_eq!(pc.situation(), Jouer);
    assert_eq!(pc.ouvertures.load(SeqCst), 1);

    let p = pc.profils();
    assert_eq!(p["profiles"]["abc"]["name"], "Mon monde", "les autres profils restent");
    assert_eq!(p["settings"]["locale"], "fr-fr");
    let n = &p["profiles"]["noc-bag"];
    assert_eq!(n["lastVersionId"], "neoforge-21.1.269");
    assert_eq!(Path::new(n["gameDir"].as_str().unwrap()), pc.jeu());
    assert!(n["javaArgs"].as_str().unwrap().starts_with("-Xmx6G "));
    assert_eq!(fs::read_to_string(pc.env.donnees.join("sauvegardes/launcher_profiles.origine.json")).unwrap(), PROFILS);
    assert!(p["profiles"].as_object().unwrap().len() == 2, "le profil posé par l'installateur NeoForge n'arrive pas chez le joueur");

    assert!(pc.env.minecraft.join("versions/neoforge-21.1.269/neoforge-21.1.269.json").is_file());
    assert_eq!(fs::read(pc.jeu().join("mods/automodpack-5.0.0-rc.3.jar")).unwrap(), pc.jar);
    let o = pc.lire("options.txt");
    for l in ["version:3955", "renderDistance:10", "simulationDistance:6", "renderClouds:\"fast\"", "graphicsMode:1", "particles:1"] {
        assert!(o.lines().any(|x| x == l), "{l} absent de {o}");
    }
    let s = nbt::decoder(&fs::read(pc.jeu().join("servers.dat")).unwrap()).unwrap();
    assert!(format!("{s:?}").contains(&format!("{:?}", "jeu.exemple.fr:25566".as_bytes())));
    let b: serde_json::Value = serde_json::from_str(&pc.lire("automodpack/automodpack-bootstrap.json")).unwrap();
    assert_eq!(b["origin"], "jeu.exemple.fr:25566");
    assert!(b.get("secret").is_none());
    let sel: serde_json::Value = serde_json::from_str(&pc.lire("automodpack/client/selections.json")).unwrap();
    assert_eq!(sel["selections"]["q452n4p"]["requestedGroups"], serde_json::json!(["normal"]));

    assert!(pc.etapes.windows(2).all(|w| w[1].1 >= w[0].1 - 1e-9), "l'avancement ne recule jamais : {:?}", pc.etapes);
    assert!((pc.etapes.last().unwrap().1 - 1.0).abs() < 1e-9);
}

#[test]
fn relance_sans_rien_refaire() {
    let mut pc = Pc::new();
    pc.installer().unwrap();
    let avant = pc.web.demandes.lock().unwrap().len();
    pc.etat = Etat::lire(&pc.env);
    pc.installer().unwrap();
    assert_eq!(pc.web.demandes.lock().unwrap().len(), avant, "aucun nouveau téléchargement");
    assert_eq!(pc.situation(), Jouer);
    let s = fs::read(pc.jeu().join("servers.dat")).unwrap();
    pc.jouer().unwrap();
    assert_eq!(fs::read(pc.jeu().join("servers.dat")).unwrap(), s, "le serveur n'est pas ajouté deux fois");
}

#[test]
fn coupure_pendant_un_telechargement_puis_reprise() {
    let mut pc = Pc::new();
    {
        let mut p = pc.web.pages.lock().unwrap();
        let r = p.get_mut("/cdn/amp.jar").unwrap();
        (r.coupe, r.coupures) = (Some(50_000), 2);
    }
    let e = pc.installer().unwrap_err();
    assert_eq!(e.code, "reseau");
    assert!(!pc.jeu().join("mods/automodpack-5.0.0-rc.3.jar").exists(), "pas de fichier incomplet dans mods");
    assert!(!noyau::profils::present(&pc.env), "le launcher officiel n'est pas modifié avant la fin");
    assert_eq!(pc.situation(), Installer);
    let neo = pc.web.vues("installer.jar");

    pc.etat = Etat::lire(&pc.env); // comme après avoir fermé le launcher
    pc.installer().unwrap();
    assert_eq!(pc.web.vues("installer.jar"), neo, "NeoForge n'est pas refait");
    assert!(pc.web.vues("amp.jar@100000") == 1, "reprise au bon endroit : {:?}", pc.web.demandes.lock().unwrap());
    assert_eq!(pc.situation(), Jouer);
}

#[test]
fn coupure_pendant_neoforge() {
    let mut pc = Pc::new();
    fs::create_dir_all(&pc.env.donnees).unwrap();
    let panne = pc.env.donnees.join("panne-reseau");
    fs::write(&panne, "").unwrap();
    assert_eq!(pc.installer().unwrap_err().code, "reseau");
    assert!(!pc.env.minecraft.join("versions").exists() && !pc.env.minecraft.join("libraries").exists(), "rien d'incomplet dans .minecraft");
    fs::remove_file(panne).unwrap();
    pc.installer().unwrap();
    assert_eq!(pc.situation(), Jouer);
}

#[test]
fn aucun_reseau() {
    let mut pc = Pc::new();
    pc.web.pages.lock().unwrap().clear();
    pc.env.urls.config = "http://127.0.0.1:9/launcher.json".into();
    pc.env.urls.neoforge = "http://127.0.0.1:9".into();
    assert_eq!(config::distante(&pc.env).unwrap_err().code, "reseau");
    assert_eq!(pc.installer().unwrap_err().code, "reseau");
    assert_eq!(config::locale(&pc.env).versions.neoforge, "21.1.269");
}

#[test]
fn hors_ligne_mais_installe_on_peut_jouer() {
    let mut pc = Pc::new();
    pc.installer().unwrap();
    pc.web.pages.lock().unwrap().clear();
    assert_eq!(pc.situation(), Jouer);
    pc.jouer().unwrap();
}

#[test]
fn cache_de_la_configuration() {
    let pc = Pc::new();
    let mut c = pc.config.clone();
    c.serveur.adresse = "autre.exemple.fr".into();
    pc.web.poser("/launcher.json", serde_json::to_vec(&c).unwrap());
    config::distante(&pc.env).unwrap();
    pc.web.poser("/launcher.json", "{ pas du json");
    assert_eq!(config::distante(&pc.env).unwrap_err().code, "config");
    assert_eq!(config::locale(&pc.env).serveur.adresse, "autre.exemple.fr", "une erreur sur le site ne remplace pas le cache");
}

#[test]
fn fichier_corrompu_refuse() {
    let mut pc = Pc::new();
    let mut mauvais = pc.jar.clone();
    mauvais[1000] ^= 1;
    pc.web.poser("/cdn/amp.jar", mauvais);
    assert_eq!(pc.installer().unwrap_err().code, "empreinte");
    assert!(!pc.jeu().join("mods").exists());
    assert!(fs::read_dir(pc.env.donnees.join("telechargements")).unwrap().next().is_none(), "le mauvais fichier est supprimé");
    let bon = pc.jar.clone();
    pc.web.poser("/cdn/amp.jar", bon);
    pc.installer().unwrap();
}

#[test]
fn installateur_neoforge_corrompu_jamais_execute() {
    let mut pc = Pc::new();
    pc.web.poser("/neoforge/21.1.269/neoforge-21.1.269-installer.jar", "piège");
    assert_eq!(pc.installer().unwrap_err().code, "empreinte");
    assert!(!pc.env.donnees.join("atelier").exists());
}

#[test]
fn source_non_officielle_refusee() {
    let mut pc = Pc::new();
    pc.env.urls.permis = vec!["https://cdn.modrinth.com/data/".into()];
    assert_eq!(pc.installer().unwrap_err().code, "source");
}

#[test]
fn fichiers_abimes_apres_coup() {
    let mut pc = Pc::new();
    pc.installer().unwrap();
    fs::write(pc.jeu().join("mods/automodpack-5.0.0-rc.3.jar"), "cassé").unwrap();
    assert_eq!(pc.situation(), Installer);
    pc.installer().unwrap();
    assert_eq!(fs::read(pc.jeu().join("mods/automodpack-5.0.0-rc.3.jar")).unwrap(), pc.jar);

    // Même taille, contenu différent : seul « Réparer » relit tout.
    let lib = pc.env.minecraft.join("libraries/net/exemple/lib/1/lib-1.jar");
    fs::write(&lib, "bibliothequE").unwrap();
    pc.lancer(true).unwrap();
    assert_eq!(fs::read_to_string(lib).unwrap(), "bibliotheque");
}

#[test]
fn automodpack_mis_a_jour_par_lui_meme_est_garde() {
    let mut pc = Pc::new();
    pc.installer().unwrap();
    let f = pc.jeu().join("mods/automodpack-5.0.0-rc.3.jar");
    let autre = zip(&[("META-INF/neoforge.mods.toml", b"version suivante", 0o644)]);
    fs::write(&f, &autre).unwrap();
    assert_eq!(pc.situation(), Jouer);
    pc.installer().unwrap();
    assert_eq!(fs::read(&f).unwrap(), autre);
    // Nouvelle version publiée : elle remplace l'ancienne, sans doublon.
    pc.publier_automodpack(zip(&[("a", b"rc.4", 0o644)]));
    pc.config.versions.automodpack = "5.0.0-rc.4".into();
    assert_eq!(pc.situation(), MettreAJour);
    pc.installer().unwrap();
    assert!(!f.exists() && pc.jeu().join("mods/automodpack-5.0.0-rc.4.jar").exists());
}

#[cfg(unix)]
#[test]
fn java_absent() {
    let mut pc = Pc::new();
    let vrai = pc.env.javas[0].clone();
    let portable = pc.env.donnees.join("java/bin/java");
    pc.env.javas = vec![portable.clone()];
    let z = zip(&[("jdk-21-jre/bin/java", format!("#!/bin/sh\nexec '{}' \"$@\"\n", vrai.display()).as_bytes(), 0o755), ("jdk-21-jre/../../evade", b"x", 0o644)]);
    let h = { use sha2::Digest; hex::encode(sha2::Sha256::digest(&z)) };
    pc.web.poser("/cdn/jre.zip", z);
    pc.web.poser("/adoptium/assets/latest/21/hotspot", serde_json::json!([{"binary":{"package":{"link":format!("{}/cdn/jre.zip", pc.web.base),"checksum":h}}}]).to_string());
    pc.installer().unwrap();
    assert!(java::version(&portable).unwrap() >= 21);
    assert!(pc.etapes.iter().any(|e| e.0 == "Téléchargement de Java 21"));
    fn evade(d: &Path) -> bool { fs::read_dir(d).unwrap().flatten().any(|e| e.file_name() == "evade" || (e.path().is_dir() && evade(&e.path()))) }
    assert!(!evade(pc.tmp.path()), "une archive piégée ne sort pas de son dossier");
    assert_eq!(pc.situation(), Jouer);
}

#[test]
fn launcher_officiel_absent_ou_neuf() {
    let mut pc = Pc::new();
    let f = pc.env.minecraft.join("launcher_profiles.json");
    fs::remove_file(&f).unwrap();
    let e = pc.installer().unwrap_err();
    assert_eq!((e.code, e.aide), ("officiel-neuf", Some("officiel")));
    pc.env.officiels.clear();
    let e = pc.installer().unwrap_err();
    assert_eq!((e.code, e.aide), ("officiel-absent", Some("minecraft")));
    assert!(pc.web.demandes.lock().unwrap().is_empty() && !pc.jeu().exists(), "rien n'est fait avant la vérification");
}

#[test]
fn profils_illisibles_intacts() {
    let mut pc = Pc::new();
    let f = pc.env.minecraft.join("launcher_profiles.json");
    fs::write(&f, "{abîmé").unwrap();
    assert_eq!(pc.installer().unwrap_err().code, "profils-illisibles");
    assert_eq!(fs::read_to_string(&f).unwrap(), "{abîmé");
}

#[test]
fn les_choix_du_joueur_restent() {
    let mut pc = Pc::new();
    pc.installer().unwrap();
    // En jeu : distance 12, autres réglages, un second serveur ; dans le launcher officiel : 7 Go ; dans AutoModpack : Ultra.
    let o = pc.lire("options.txt").replace("renderDistance:10", "renderDistance:12") + "fov:0.5\n";
    fs::write(pc.jeu().join("options.txt"), o).unwrap();
    let mut p = pc.profils();
    let a = p["profiles"]["noc-bag"]["javaArgs"].as_str().unwrap().replace("6G", "7G");
    p["profiles"]["noc-bag"]["javaArgs"] = a.into();
    p["profiles"]["noc-bag"]["name"] = "Mon Noc-Bag".into();
    fs::write(pc.env.minecraft.join("launcher_profiles.json"), p.to_string()).unwrap();
    let f = pc.jeu().join("automodpack/client/selections.json");
    fs::write(&f, pc.lire("automodpack/client/selections.json").replace("\"normal\"", "\"normal\",\"ultra\"")).unwrap();

    pc.etat.profil = "leger".into();
    let g = pc.jouer().unwrap();
    assert_eq!((g.options, g.memoire, g.groupes), (vec!["renderDistance".to_string()], Some(7), true));
    let o = pc.lire("options.txt");
    assert!(o.contains("renderDistance:12") && o.contains("fov:0.5") && o.contains("simulationDistance:5") && o.contains("renderClouds:\"false\""));
    assert!(pc.profils()["profiles"]["noc-bag"]["javaArgs"].as_str().unwrap().contains("-Xmx7G"));
    assert_eq!(pc.profils()["profiles"]["noc-bag"]["name"], "Mon Noc-Bag");
    assert!(pc.lire("automodpack/client/selections.json").contains("ultra"));
}

#[test]
fn changer_de_profil() {
    let mut pc = Pc::new();
    pc.installer().unwrap();
    for (id, distance, go, groupes) in [("ultra", 16, 8, vec!["normal", "ultra"]), ("leger", 6, 4, vec!["leger"]), ("normal", 10, 6, vec!["normal"])] {
        pc.etat.profil = id.into();
        assert_eq!(pc.jouer().unwrap(), Default::default());
        assert!(pc.lire("options.txt").contains(&format!("renderDistance:{distance}\n")));
        assert!(pc.profils()["profiles"]["noc-bag"]["javaArgs"].as_str().unwrap().contains(&format!("-Xmx{go}G")));
        let s: serde_json::Value = serde_json::from_str(&pc.lire("automodpack/client/selections.json")).unwrap();
        assert_eq!(s["selections"]["q452n4p"]["requestedGroups"], serde_json::json!(groupes));
    }
}

#[test]
fn nouvelle_adresse() {
    let mut pc = Pc::new();
    pc.installer().unwrap();
    fs::remove_file(pc.jeu().join("automodpack/automodpack-bootstrap.json")).unwrap(); // AutoModpack l'a importé
    pc.jouer().unwrap();
    assert!(!pc.jeu().join("automodpack/automodpack-bootstrap.json").exists());
    pc.config.serveur.adresse = String::new();
    assert_eq!(pc.situation(), Jouer, "serveur fermé : rien à mettre à jour");
    pc.config.serveur.adresse = "nouveau.exemple.fr:25570".into();
    assert_eq!(pc.situation(), MettreAJour);
    pc.installer().unwrap();
    let s = format!("{:?}", nbt::decoder(&fs::read(pc.jeu().join("servers.dat")).unwrap()).unwrap());
    assert!(s.contains(&format!("{:?}", "nouveau.exemple.fr:25570".as_bytes())) && !s.contains(&format!("{:?}", "jeu.exemple.fr:25566".as_bytes())));
    assert!(pc.lire("automodpack/automodpack-bootstrap.json").contains("nouveau.exemple.fr"));
}

#[test]
fn etat_du_serveur() {
    let court = Duration::from_millis(800);
    assert_eq!(serveur::interroger("", court), EtatServeur::Ferme);
    assert_eq!(serveur::interroger("127.0.0.1:9", court), EtatServeur::HorsLigne);
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let a = l.local_addr().unwrap().to_string();
    std::thread::spawn(move || {
        let (mut f, _) = l.accept().unwrap();
        let mut b = [0; 256];
        let _ = f.read(&mut b);
        let t = br#"{"players":{"online":3,"max":20}}"#;
        let mut r = vec![t.len() as u8 + 2, 0, t.len() as u8];
        r.extend(t);
        f.write_all(&r).unwrap();
        // Un second serveur muet ne bloque pas le launcher.
        let _muet = l.accept();
        std::thread::sleep(Duration::from_secs(5));
    });
    assert_eq!(serveur::interroger(&a, court), EtatServeur::EnLigne { joueurs: 3, max: 20 });
    let t = std::time::Instant::now();
    assert_eq!(serveur::interroger(&a, court), EtatServeur::HorsLigne);
    assert!(t.elapsed() < Duration::from_secs(3));
}

#[test]
fn configuration_piegee_refusee() {
    let bon = include_str!("../../launcher-secours.json");
    assert!(config::Config::lire(bon).is_ok());
    for (de, vers) in [
        ("\"neoforge\": \"21.1.269\"", "\"neoforge\": \"../../x\""),
        ("\"pack\": \"q452n4p\"", "\"pack\": \"../abcd\""),
        ("\"adresse\": \"\"", "\"adresse\": \"a b;rm\""),
        ("\"discord\": \"\"", "\"discord\": \"https://discord.gg.pirate.fr/x\""),
        ("\"particles\": 1", "\"particles\": \"1\\nkey:x\""),
        ("\"format\": 1", "\"format\": 2"),
    ] {
        assert!(bon.contains(de), "{de}");
        assert!(config::Config::lire(&bon.replacen(de, vers, 1)).is_err(), "{vers}");
    }
}

/// Le fichier publié sur le site doit rester lisible : à vérifier avant chaque publication.
#[test]
fn launcher_json_du_site() {
    let f = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../website/launcher.json");
    if let Ok(t) = fs::read_to_string(&f) {
        let c = config::Config::lire(&t).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((c.conseil(8), c.conseil(16), c.conseil(32)), ("leger", "normal", "ultra"));
    }
}

#[test]
fn dossier_choisi_par_le_joueur() {
    let mut pc = Pc::new();
    let d = pc.tmp.path().join("Mes Jeux été");
    fs::create_dir_all(&d).unwrap();
    fs::write(d.join("important.txt"), "à moi").unwrap();
    let jeu = installation::dossier_choisi(&pc.env, &d).unwrap();
    assert_eq!(jeu, d.join("Noc-Bag"));
    assert!(installation::dossier_choisi(&pc.env, &pc.env.minecraft.join("mods")).is_err());
    pc.etat.dossier = Some(jeu.clone());
    pc.installer().unwrap();
    assert!(jeu.join("options.txt").is_file());
    installation::desinstaller(&pc.env, &mut pc.etat, true).unwrap();
    assert!(!jeu.exists() && d.join("important.txt").exists());
}

#[test]
fn desinstallation_propre() {
    let mut pc = Pc::new();
    pc.installer().unwrap();
    fs::create_dir_all(pc.jeu().join("saves/Monde")).unwrap();
    assert!(installation::desinstaller(&pc.env, &mut pc.etat, false).unwrap());
    assert!(pc.jeu().join("saves/Monde").is_dir() && !pc.jeu().join("mods").exists());
    let p = pc.profils();
    assert!(p["profiles"].get("noc-bag").is_none());
    assert_eq!(p["profiles"]["abc"]["name"], "Mon monde");
    assert!(!pc.env.minecraft.join("versions/neoforge-21.1.269").exists());
    assert_eq!(pc.situation(), Installer);
    pc.installer().unwrap();
    assert!(pc.jeu().join("saves/Monde").is_dir());
}

#[test]
fn desinstaller_garde_neoforge_si_un_autre_profil_l_utilise() {
    let mut pc = Pc::new();
    pc.installer().unwrap();
    let mut p = pc.profils();
    p["profiles"]["abc"]["lastVersionId"] = "neoforge-21.1.269".into();
    fs::write(pc.env.minecraft.join("launcher_profiles.json"), p.to_string()).unwrap();
    installation::desinstaller(&pc.env, &mut pc.etat, true).unwrap();
    assert!(pc.env.minecraft.join("versions/neoforge-21.1.269").is_dir());
}

/// Laisse un dossier de jeu complet dans `NOCBAG_ESSAI`, pour le relire avec le vrai AutoModpack.
#[test]
#[ignore = "outil de vérification manuelle"]
fn produire() {
    let mut pc = Pc::new();
    pc.etat.dossier = Some(std::env::var_os("NOCBAG_ESSAI").expect("NOCBAG_ESSAI").into());
    pc.etat.profil = "ultra".into();
    pc.installer().unwrap();
}

/// Vrais téléchargements NeoForge, Modrinth et Java, dans un faux `.minecraft`. Lancé par GitHub Actions sous Windows.
#[test]
#[ignore = "réseau réel : cargo test -p noyau -- --ignored"]
fn reel() {
    let mut pc = Pc::new();
    pc.config = config::Config::lire(include_str!("../../launcher-secours.json")).unwrap();
    pc.config.serveur.adresse = "jeu.exemple.fr:25566".into();
    pc.env.urls = Default::default();
    pc.env.presse = false;
    if cfg!(windows) {
        pc.env.javas = vec![pc.env.donnees.join("java/bin/java.exe")]; // Force l'installation de Java portable.
    }
    pc.installer().unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(pc.situation(), Jouer);
    assert!(noyau::neoforge::en_place(&pc.env, "21.1.269", true));
}

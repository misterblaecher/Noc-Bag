package fr.nocbag.carte;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStreamReader;
import java.io.Reader;
import java.io.Writer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Properties;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.function.Consumer;
import net.minecraft.ChatFormatting;
import net.minecraft.commands.CommandSourceStack;
import net.minecraft.commands.Commands;
import net.minecraft.network.chat.ClickEvent;
import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.MutableComponent;
import net.minecraft.server.MinecraftServer;
import net.minecraft.world.level.storage.LevelResource;
import net.neoforged.api.distmarker.Dist;
import net.neoforged.fml.ModList;
import net.neoforged.fml.common.Mod;
import net.neoforged.fml.loading.FMLPaths;
import net.neoforged.neoforge.common.NeoForge;
import net.neoforged.neoforge.event.RegisterCommandsEvent;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/** Commande /carte : dessine le monde exploré et le publie sur le site. Mod serveur, rien à installer côté joueur. */
@Mod(value = "nocbag_carte", dist = Dist.DEDICATED_SERVER)
public final class CarteMod {
    private static final Logger LOG = LoggerFactory.getLogger("Carte");
    private final AtomicBoolean enCours = new AtomicBoolean();

    public CarteMod() {
        NeoForge.EVENT_BUS.addListener(this::commandes);
    }

    private void commandes(RegisterCommandsEvent e) {
        e.getDispatcher().register(Commands.literal("carte").requires(s -> s.hasPermission(3))
            .executes(c -> mettreAJour(c.getSource()))
            .then(Commands.literal("maj").executes(c -> mettreAJour(c.getSource())))
            .then(Commands.literal("remplir").executes(c -> remplir(c.getSource(), false))
                .then(Commands.literal("confirmer").executes(c -> remplir(c.getSource(), true)))));
    }

    private int mettreAJour(CommandSourceStack source) {
        if (!enCours.compareAndSet(false, true)) return refuser(source, "Une mise à jour de la carte est déjà en cours.");
        MinecraftServer serveur = source.getServer();
        dire(source, "Sauvegarde du monde, puis dessin de la carte…");
        serveur.saveEverything(true, true, true);
        lancer(source, List.of("--publier"), ligne -> { if (ligne.startsWith("» ")) dire(source, ligne.substring(2)); }, code -> {
            if (code != 0) { refuser(source, "La carte n'a pas pu être publiée. Détails dans la console du serveur."); return; }
            String site = reglages().getProperty("site", "");
            if (site.isBlank()) return;
            source.sendSuccess(() -> prefixe().append(Component.literal("Ouvrir la carte").withStyle(s -> s.withUnderlined(true)
                .withClickEvent(new ClickEvent(ClickEvent.Action.OPEN_URL, site)))), false);
        });
        return 1;
    }

    /** Génère le terrain manquant du carré avec Chunky. */
    private int remplir(CommandSourceStack source, boolean confirme) {
        if (!ModList.get().isLoaded("chunky")) return refuser(source, "Le mod Chunky est nécessaire pour remplir la carte.");
        if (!enCours.compareAndSet(false, true)) return refuser(source, "Une mise à jour de la carte est déjà en cours.");
        source.getServer().saveEverything(true, true, true);
        int[][] carre = new int[1][];
        lancer(source, List.of("--mesurer"), ligne -> {
            if (!ligne.startsWith("CARRE ")) return;
            String[] m = ligne.split(" ");
            carre[0] = new int[] {Integer.parseInt(m[1]), Integer.parseInt(m[2]), Integer.parseInt(m[3])};
        }, code -> {
            if (code != 0 || carre[0] == null) { refuser(source, "Impossible de mesurer la zone explorée. Détails dans la console du serveur."); return; }
            int x = carre[0][0], z = carre[0][1], r = carre[0][2];
            long chunks = (long) Math.pow(Math.ceil(r / 8.0), 2);
            if (!confirme) {
                dire(source, String.format("Le carré fait %d blocs de côté, soit environ %,d chunks à générer ou vérifier. C'est long et cela charge le serveur.", r * 2, chunks));
                dire(source, "Pour lancer : /carte remplir confirmer. Fais-le quand personne ne joue.");
                return;
            }
            for (String c : List.of("chunky world minecraft:overworld", "chunky shape square", "chunky center " + x + " " + z, "chunky radius " + r, "chunky start")) {
                source.getServer().getCommands().performPrefixedCommand(source, c);
            }
            dire(source, "Génération lancée. /chunky pause pour l'arrêter, /chunky continue pour reprendre. Tape /carte quand elle est finie.");
        });
        return 1;
    }

    private void lancer(CommandSourceStack source, List<String> options, Consumer<String> ligne, Consumer<Integer> fin) {
        MinecraftServer serveur = source.getServer();
        Properties p = reglages();
        List<String> commande = new ArrayList<>(List.of(p.getProperty("node"), p.getProperty("script"), serveur.getWorldPath(LevelResource.ROOT).toAbsolutePath().normalize().toString()));
        commande.addAll(options);
        Thread t = new Thread(() -> {
            int code = -1;
            try {
                Process proc = new ProcessBuilder(commande).redirectErrorStream(true).start();
                proc.getOutputStream().close();
                try (BufferedReader lecteur = new BufferedReader(new InputStreamReader(proc.getInputStream(), StandardCharsets.UTF_8))) {
                    for (String l; (l = lecteur.readLine()) != null;) {
                        String texte = l;
                        LOG.info(texte);
                        serveur.execute(() -> ligne.accept(texte));
                    }
                }
                code = proc.waitFor();
            } catch (IOException ex) {
                LOG.error("Node.js ou le script de carte est introuvable. Vérifie config/nocbag-carte.properties", ex);
            } catch (InterruptedException ex) {
                Thread.currentThread().interrupt();
            } finally {
                int resultat = code;
                enCours.set(false);
                serveur.execute(() -> fin.accept(resultat));
            }
        }, "Carte du site");
        t.setDaemon(true);
        t.start();
    }

    private static Properties reglages() {
        Properties p = new Properties();
        p.setProperty("node", "node");
        p.setProperty("script", "C:/Users/miste/Documents/GitHub/Noc-Bag/website/outils/carte.mjs");
        p.setProperty("site", "https://misterblaecher.github.io/Noc-Bag/carte.html");
        Path f = FMLPaths.CONFIGDIR.get().resolve("nocbag-carte.properties");
        try {
            if (Files.exists(f)) {
                try (Reader r = Files.newBufferedReader(f)) { p.load(r); }
            } else {
                try (Writer w = Files.newBufferedWriter(f)) { p.store(w, "Commande /carte. Utilise / dans les chemins, pas \\"); }
            }
        } catch (IOException ex) {
            LOG.warn("Réglages de la carte illisibles, valeurs par défaut utilisées", ex);
        }
        return p;
    }

    private static MutableComponent prefixe() {
        return Component.literal("[Carte] ").withStyle(ChatFormatting.RED);
    }

    private static void dire(CommandSourceStack source, String texte) {
        source.sendSuccess(() -> prefixe().append(Component.literal(texte).withStyle(ChatFormatting.WHITE)), false);
    }

    private static int refuser(CommandSourceStack source, String texte) {
        source.sendFailure(Component.literal(texte));
        return 0;
    }
}

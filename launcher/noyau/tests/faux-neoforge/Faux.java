import java.nio.file.*;

/** Imite l'installateur de NeoForge : mêmes arguments, mêmes messages, mêmes emplacements. */
public class Faux {
    public static void main(String[] a) throws Exception {
        if (!a[0].equals("--install-client")) System.exit(2);
        Path mc = Path.of(a[1]);
        if (!Files.isRegularFile(mc.resolve("launcher_profiles.json"))) {
            System.out.println("There is no minecraft launcher profile");
            System.exit(1);
        }
        Path lib = mc.resolve("libraries/net/exemple/lib/1/lib-1.jar");
        Files.createDirectories(lib.getParent());
        System.out.println("Considering library net.exemple:lib:1");
        Files.writeString(lib, "bibliotheque");
        if (Files.exists(Path.of("..", "panne-reseau"))) {
            System.out.println("java.net.UnknownHostException: libraries.minecraft.net");
            System.exit(1);
        }
        Path client = mc.resolve("libraries/net/neoforged/neoforge/21.1.269/neoforge-21.1.269-client.jar");
        Files.createDirectories(client.getParent());
        Files.writeString(client, "client");
        Path v = mc.resolve("versions/neoforge-21.1.269/neoforge-21.1.269.json");
        Files.createDirectories(v.getParent());
        Files.writeString(v, "{\"id\":\"neoforge-21.1.269\",\"inheritsFrom\":\"1.21.1\"}");
        System.out.println("Injecting profile");
    }
}

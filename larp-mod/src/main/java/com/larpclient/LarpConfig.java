package com.larpclient;

import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import net.fabricmc.loader.api.FabricLoader;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.LinkedHashMap;
import java.util.Map;

public final class LarpConfig {
    public enum Theme {
        MONOCHROME("Monochrome", 0xFFEAECEF, 0xFF9EA5B0, 0xFF1D1F26),
        LEAN_PURPLE("Purple", 0xFFB86BFF, 0xFF7B3FE4, 0xFF3A1658),
        ICE_BLUE("Ice Blue", 0xFF56CCF2, 0xFF2F80ED, 0xFF12365A),
        BITCOIN_GOLD("Bitcoin Gold", 0xFFF7931A, 0xFFFFC145, 0xFF3D2406),
        CRIMSON("Crimson", 0xFFFF4D6D, 0xFFC9184A, 0xFF4A1222);

        public final String label;
        public final int primary;
        public final int secondary;
        public final int tint;

        Theme(String label, int primary, int secondary, int tint) {
            this.label = label;
            this.primary = primary;
            this.secondary = secondary;
            this.tint = tint;
        }
    }

    public enum TimeMode {
        OFF("World", 0L),
        MIDNIGHT("Midnight", 18000L),
        SUNSET("Sunset", 12800L),
        DAY("Day", 6000L);

        public final String label;
        public final long ticks;

        TimeMode(String label, long ticks) {
            this.label = label;
            this.ticks = ticks;
        }
    }

    public enum Category {
        HUD("HUD"),
        VISUAL("Visual & Larp"),
        CRYPTO("Crypto & Aura"),
        RENDER("Render & UI");

        public final String label;

        Category(String label) {
            this.label = label;
        }
    }

    public static final class Module {
        public final String name;
        public final String desc;
        public final Category category;
        public boolean enabled;

        public Module(String name, String desc, Category category, boolean enabled) {
            this.name = name;
            this.desc = desc;
            this.category = category;
            this.enabled = enabled;
        }
    }

    private static final Gson GSON = new GsonBuilder().setPrettyPrinting().create();
    private static final Path CONFIG_PATH = FabricLoader.getInstance().getConfigDir().resolve("abyssalclient.json");

    public static final Map<String, Module> MODULES = new LinkedHashMap<>();
    public static Theme theme = Theme.MONOCHROME;
    public static TimeMode timeMode = TimeMode.OFF;
    public static boolean splashOnStartup = true;
    public static boolean splashDismissed = false;
    public static float zoomFactor = 0.28f;

    public static int wmX = 8, wmY = 8;
    public static int ksX = 10, ksY = -96;
    public static int thOffsetX = 16, thOffsetY = 16;

    static {
        // HUD
        reg("ArrayList", "Active modules list", Category.HUD, true);
        reg("Watermark", "Client badge, FPS, BPS & coords", Category.HUD, true);
        reg("Keystrokes", "WASD, Space & LMB/RMB CPS", Category.HUD, true);
        reg("TargetHUD", "Sleek target HP & distance card", Category.HUD, true);
        reg("CustomCrosshair", "Minimal reactive crosshair", Category.HUD, true);
        reg("DamageMarkers", "Floating hit popups & crypto tags", Category.HUD, true);
        // Visual & World FX (off by default on new instances)
        reg("SkyCubes", "Floating 3D wireframe cubes in sky", Category.VISUAL, false);
        reg("WorldColor", "Custom sky & horizon tint dome", Category.VISUAL, false);
        reg("PlayerTrail", "3D ribbon trail behind player", Category.VISUAL, false);
        reg("JumpFX", "Expanding 3D ring on jump", Category.VISUAL, false);
        reg("HitFX", "3D shockwave & sparks on hit", Category.VISUAL, false);
        reg("AmbientParticles", "Floating glow specks in world", Category.VISUAL, false);
        reg("BlockOverlay", "Clean glowing target block box", Category.VISUAL, false);
        // Crypto & Aura (off by default on new instances)
        reg("CryptoCoins", "3D Bitcoin & ETH floating in sky", Category.CRYPTO, false);
        reg("BitcoinAura", "Orbiting 3D Bitcoin coins (F5)", Category.CRYPTO, false);
        reg("ChinaHat", "Glowing 3D halo crown above head (F5)", Category.CRYPTO, false);
        // Render & UI
        reg("CleanMenus", "Abyssal aesthetic on all vanilla menus", Category.RENDER, true);
        reg("Zoom+", "Hold C for smooth camera zoom", Category.RENDER, true);
        reg("Fullbright", "Maximum gamma visibility", Category.RENDER, false);
        reg("NoHurtCam", "Remove screen shake on damage", Category.RENDER, true);
    }

    private static void reg(String name, String desc, Category cat, boolean def) {
        MODULES.put(name, new Module(name, desc, cat, def));
    }

    public static boolean isEnabled(String name) {
        Module m = MODULES.get(name);
        return m != null && m.enabled;
    }

    public static void toggle(String name) {
        Module m = MODULES.get(name);
        if (m != null) {
            m.enabled = !m.enabled;
            save();
        }
    }

    public static void cycleTheme() {
        Theme[] vals = Theme.values();
        theme = vals[(theme.ordinal() + 1) % vals.length];
        save();
    }

    public static void cycleTime() {
        TimeMode[] vals = TimeMode.values();
        timeMode = vals[(timeMode.ordinal() + 1) % vals.length];
        save();
    }

    private static final class Saved {
        String theme = "MONOCHROME";
        String timeMode = "MIDNIGHT";
        boolean splashOnStartup = true;
        float zoomFactor = 0.28f;
        int wmX = 8, wmY = 8;
        int ksX = 10, ksY = -96;
        int thOffsetX = 16, thOffsetY = 16;
        Map<String, Boolean> modules = new LinkedHashMap<>();
    }

    public static void load() {
        try {
            if (!Files.exists(CONFIG_PATH)) {
                save();
                return;
            }
            Saved s = GSON.fromJson(Files.readString(CONFIG_PATH), Saved.class);
            if (s == null) return;
            try {
                theme = Theme.valueOf(s.theme);
            } catch (Exception ignored) {}
            try {
                timeMode = TimeMode.valueOf(s.timeMode);
            } catch (Exception ignored) {}
            splashOnStartup = s.splashOnStartup;
            if (s.zoomFactor >= 0.12f && s.zoomFactor <= 0.65f) {
                zoomFactor = s.zoomFactor;
            }
            wmX = s.wmX;
            wmY = s.wmY;
            ksX = s.ksX;
            ksY = s.ksY;
            thOffsetX = s.thOffsetX;
            thOffsetY = s.thOffsetY;
            if (s.modules != null) {
                for (Map.Entry<String, Boolean> e : s.modules.entrySet()) {
                    Module m = MODULES.get(e.getKey());
                    if (m != null && e.getValue() != null) {
                        m.enabled = e.getValue();
                    }
                }
            }
        } catch (Exception ignored) {}
    }

    public static void save() {
        try {
            Saved s = new Saved();
            s.theme = theme.name();
            s.timeMode = timeMode.name();
            s.splashOnStartup = splashOnStartup;
            s.zoomFactor = zoomFactor;
            s.wmX = wmX;
            s.wmY = wmY;
            s.ksX = ksX;
            s.ksY = ksY;
            s.thOffsetX = thOffsetX;
            s.thOffsetY = thOffsetY;
            for (Module m : MODULES.values()) {
                s.modules.put(m.name, m.enabled);
            }
            Files.createDirectories(CONFIG_PATH.getParent());
            Files.writeString(CONFIG_PATH, GSON.toJson(s));
        } catch (Exception ignored) {}
    }
}

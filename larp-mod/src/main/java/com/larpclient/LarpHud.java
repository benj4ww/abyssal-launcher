package com.larpclient;

import net.minecraft.client.MinecraftClient;
import net.minecraft.client.font.TextRenderer;
import net.minecraft.client.gui.DrawContext;
import net.minecraft.client.gui.PlayerSkinDrawer;
import net.minecraft.client.network.AbstractClientPlayerEntity;
import net.minecraft.client.render.RenderTickCounter;
import net.minecraft.entity.LivingEntity;
import net.minecraft.util.hit.EntityHitResult;

import java.util.ArrayDeque;
import java.util.Comparator;
import java.util.Deque;
import java.util.List;

public final class LarpHud {
    private static final Deque<Long> LMB_CLICKS = new ArrayDeque<>();
    private static final Deque<Long> RMB_CLICKS = new ArrayDeque<>();
    private static LivingEntity lastTarget = null;
    private static long lastTargetMs = 0L;
    private static float smoothHp = 20f;
    private static long lastHitHudMs = 0L;

    public static void recordClick(int button) {
        long now = System.currentTimeMillis();
        if (button == 0) {
            LMB_CLICKS.addLast(now);
            lastHitHudMs = now;
        } else if (button == 1) {
            RMB_CLICKS.addLast(now);
        }
    }

    public static void onAttackEntity(LivingEntity target) {
        lastTarget = target;
        lastTargetMs = System.currentTimeMillis();
        lastHitHudMs = lastTargetMs;
    }

    private static int countCps(Deque<Long> q, long now) {
        while (!q.isEmpty() && now - q.peekFirst() > 1000L) {
            q.removeFirst();
        }
        return q.size();
    }

    public static void render(DrawContext ctx, RenderTickCounter tickCounter) {
        MinecraftClient mc = MinecraftClient.getInstance();
        if (mc.player == null || mc.options.hudHidden) return;
        if (mc.currentScreen instanceof LarpSplashScreen || mc.currentScreen instanceof LarpTitleScreen) return;

        TextRenderer tr = mc.textRenderer;
        int sw = mc.getWindow().getScaledWidth();
        int sh = mc.getWindow().getScaledHeight();
        int accent = LarpConfig.theme.primary;
        long now = System.currentTimeMillis();

        if (mc.crosshairTarget instanceof EntityHitResult ehr && ehr.getEntity() instanceof LivingEntity le && le.isAlive()) {
            lastTarget = le;
            lastTargetMs = now;
        }
        if (lastTarget != null && (!lastTarget.isAlive() || now - lastTargetMs > 2200L)) {
            lastTarget = null;
        }

        // 0. World-projected DamageMarkers / Crypto popups
        if (LarpConfig.isEnabled("DamageMarkers")) {
            for (LarpWorldFx.ProjectedMarker pm : LarpWorldFx.PROJECTED_MARKERS) {
                int a = (int) (Math.max(0.05f, Math.min(1f, pm.alpha())) * 255);
                int rgb = pm.gold() ? 0xF7931A : (accent & 0x00FFFFFF);
                ctx.drawCenteredTextWithShadow(tr, pm.text(), (int) pm.screenX(), (int) pm.screenY(), (a << 24) | rgb);
            }
        }

        // 1. Watermark + XYZ + FPS + BPS (Draggable)
        if (LarpConfig.isEnabled("Watermark")) {
            int wx = LarpConfig.wmX;
            int wy = LarpConfig.wmY;
            WaveBg.drawRoundedCard(ctx, wx, wy, 158, 22, 0xCC101217, 0x26FFFFFF);
            WaveBg.drawStarEmblem(ctx, wx + 12f, wy + 11f, 5.5f, 1.2f, accent & 0xFFFFFF, 0.95f, 0f);
            ctx.drawTextWithShadow(tr, "Abyssal Client", wx + 22, wy + 7, 0xFFF2F4F8);
            String fpsStr = mc.getCurrentFps() + " fps";
            ctx.drawTextWithShadow(tr, fpsStr, wx + 152 - tr.getWidth(fpsStr), wy + 7, accent);

            double dx = mc.player.getX() - mc.player.prevX;
            double dz = mc.player.getZ() - mc.player.prevZ;
            double bps = Math.hypot(dx, dz) * 20.0;
            String info = String.format("XYZ %.0f, %.0f, %.0f  |  %.1f bps", mc.player.getX(), mc.player.getY(), mc.player.getZ(), bps);
            int xw = tr.getWidth(info) + 10;
            WaveBg.drawRoundedCard(ctx, wx, wy + 26, xw, 16, 0xAA101217, 0x1EFFFFFF);
            ctx.drawTextWithShadow(tr, info, wx + 5, wy + 30, 0xFFB0B6C2);
        }

        // 2. ArrayList (Top-Right)
        if (LarpConfig.isEnabled("ArrayList")) {
            List<LarpConfig.Module> active = LarpConfig.MODULES.values().stream()
                    .filter(m -> m.enabled)
                    .sorted(Comparator.comparingInt((LarpConfig.Module m) -> tr.getWidth(m.name)).reversed())
                    .toList();

            int y = 8;
            for (LarpConfig.Module m : active) {
                int mw = tr.getWidth(m.name);
                int x = sw - mw - 14;
                ctx.fill(x - 5, y, sw - 8, y + 12, 0xB80E1015);
                ctx.fill(sw - 8, y, sw - 6, y + 12, accent);
                ctx.drawTextWithShadow(tr, m.name, x, y + 2, 0xFFF2F4F8);
                y += 12;
            }
        }

        // 3. Keystrokes + CPS (Draggable)
        if (LarpConfig.isEnabled("Keystrokes")) {
            int bx = LarpConfig.ksX;
            int by = LarpConfig.ksY < 0 ? sh + LarpConfig.ksY : LarpConfig.ksY;
            int ks = 22;
            int kg = 2;

            drawKey(ctx, tr, bx + ks + kg, by, ks, ks, "W", mc.options.forwardKey.isPressed(), accent);
            drawKey(ctx, tr, bx, by + ks + kg, ks, ks, "A", mc.options.leftKey.isPressed(), accent);
            drawKey(ctx, tr, bx + ks + kg, by + ks + kg, ks, ks, "S", mc.options.backKey.isPressed(), accent);
            drawKey(ctx, tr, bx + (ks + kg) * 2, by + ks + kg, ks, ks, "D", mc.options.rightKey.isPressed(), accent);

            int rowW = ks * 3 + kg * 2;
            int halfW = (rowW - kg) / 2;
            int lmbCps = countCps(LMB_CLICKS, now);
            int rmbCps = countCps(RMB_CLICKS, now);
            drawKey(ctx, tr, bx, by + (ks + kg) * 2, halfW, 18, "LMB " + lmbCps, mc.options.attackKey.isPressed(), accent);
            drawKey(ctx, tr, bx + halfW + kg, by + (ks + kg) * 2, halfW, 18, "RMB " + rmbCps, mc.options.useKey.isPressed(), accent);
            drawKey(ctx, tr, bx, by + (ks + kg) * 2 + 20, rowW, 14, "---", mc.options.jumpKey.isPressed(), accent);
        }

        // 4. TargetHUD
        if (LarpConfig.isEnabled("TargetHUD") && lastTarget != null) {
            int tw = 156;
            int th = 42;
            int tx = sw / 2 + LarpConfig.thOffsetX;
            int ty = sh / 2 + LarpConfig.thOffsetY;
            WaveBg.drawRoundedCard(ctx, tx, ty, tw, th, 0xD0111318, 0x38FFFFFF);

            String rawName = lastTarget.getName().getString();
            if (rawName.isEmpty()) rawName = "Target";

            if (lastTarget instanceof AbstractClientPlayerEntity acp) {
                PlayerSkinDrawer.draw(ctx, acp.getSkinTextures(), tx + 6, ty + 7, 28);
            } else {
                WaveBg.drawRoundedCard(ctx, tx + 6, ty + 7, 28, 28, 0xFF1B1E26, 0x26FFFFFF);
                String initial = rawName.substring(0, 1).toUpperCase();
                ctx.drawCenteredTextWithShadow(tr, initial, tx + 20, ty + 17, accent);
            }

            String name = rawName;
            if (tr.getWidth(name) > 88) {
                name = tr.trimToWidth(name, 84) + "..";
            }
            float hp = Math.max(0f, lastTarget.getHealth());
            float maxHp = Math.max(1f, lastTarget.getMaxHealth());
            smoothHp += (hp - smoothHp) * 0.25f;
            float dist = mc.player.distanceTo(lastTarget);

            ctx.drawTextWithShadow(tr, name, tx + 40, ty + 7, 0xFFF2F4F8);
            String meta = String.format("%.1f HP  ·  %.1fm", hp, dist);
            ctx.drawTextWithShadow(tr, meta, tx + 40, ty + 19, 0xFFA4AAB6);

            int barX = tx + 40;
            int barY = ty + 31;
            int barW = tw - 48;
            ctx.fill(barX, barY, barX + barW, barY + 4, 0xFF1E222B);
            int fillW = (int) (barW * Math.min(1f, smoothHp / maxHp));
            ctx.fill(barX, barY, barX + fillW, barY + 4, accent);
        }

        // 5. Custom Crosshair
        if (LarpConfig.isEnabled("CustomCrosshair") && mc.options.getPerspective().isFirstPerson()) {
            int cx = sw / 2;
            int cy = sh / 2;
            boolean hitBoost = (now - lastHitHudMs) < 120L;
            int gap = hitBoost ? 4 : 2;
            int len = 4;
            int col = hitBoost ? accent : 0xEEFFFFFF;
            ctx.fill(cx - gap - len, cy, cx - gap, cy + 1, col);
            ctx.fill(cx + gap + 1, cy, cx + gap + 1 + len, cy + 1, col);
            ctx.fill(cx, cy - gap - len, cx + 1, cy - gap, col);
            ctx.fill(cx, cy + gap + 1, cx + 1, cy + gap + 1 + len, col);
            ctx.fill(cx, cy, cx + 1, cy + 1, 0xFFFFFFFF);
        }
    }

    private static void drawKey(DrawContext ctx, TextRenderer tr, int x, int y, int w, int h, String label, boolean pressed, int accent) {
        int bg = pressed ? (0xBB000000 | (accent & 0x00FFFFFF)) : 0xA8101217;
        int border = pressed ? accent : 0x26FFFFFF;
        WaveBg.drawRoundedCard(ctx, x, y, w, h, bg, border);
        int textCol = pressed ? 0xFF0E0F13 : 0xFFEAECEF;
        ctx.drawCenteredTextWithShadow(tr, label, x + w / 2, y + (h - 8) / 2, textCol);
    }
}

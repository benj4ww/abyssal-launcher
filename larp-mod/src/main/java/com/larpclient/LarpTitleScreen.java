package com.larpclient;

import com.mojang.authlib.GameProfile;
import com.mojang.blaze3d.systems.RenderSystem;
import net.minecraft.client.gui.DrawContext;
import net.minecraft.client.gui.screen.Screen;
import net.minecraft.client.gui.screen.multiplayer.MultiplayerScreen;
import net.minecraft.client.gui.screen.option.OptionsScreen;
import net.minecraft.client.gui.screen.world.SelectWorldScreen;
import net.minecraft.client.render.DiffuseLighting;
import net.minecraft.client.render.entity.model.EntityModelLayers;
import net.minecraft.client.render.entity.model.PlayerEntityModel;
import net.minecraft.client.util.SkinTextures;
import net.minecraft.entity.player.PlayerEntity;
import net.minecraft.text.Text;
import net.minecraft.util.math.RotationAxis;

import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.UUID;
import java.util.function.Supplier;

public class LarpTitleScreen extends Screen {
    private record MenuItem(String label, Runnable action) {}

    private final List<MenuItem> items = new ArrayList<>();
    private PlayerEntityModel<PlayerEntity> previewWide;
    private PlayerEntityModel<PlayerEntity> previewSlim;
    private Supplier<SkinTextures> skinSupplier;
    private long openTimeMs;
    private long waveUntilMs;
    private int emoteIndex = 0;

    public LarpTitleScreen() {
        super(Text.literal("Abyssal Client"));
        this.openTimeMs = System.currentTimeMillis();
    }

    @Override
    protected void init() {
        items.clear();
        items.add(new MenuItem("Singleplayer", () -> client.setScreen(new SelectWorldScreen(this))));
        items.add(new MenuItem("Multiplayer", () -> client.setScreen(new MultiplayerScreen(this))));
        items.add(new MenuItem("Minecraft Settings", () -> client.setScreen(new OptionsScreen(this, client.options))));
        items.add(new MenuItem("Client", () -> client.setScreen(new LarpClickGuiScreen(this))));
        items.add(new MenuItem("Quit Game", () -> client.scheduleStop()));

        try {
            if (this.client != null) {
                UUID uuid = this.client.getSession().getUuidOrNull();
                String uname = this.client.getSession().getUsername();
                if (uuid == null) {
                    uuid = UUID.nameUUIDFromBytes(("OfflinePlayer:" + uname).getBytes(StandardCharsets.UTF_8));
                }
                this.skinSupplier = this.client.getSkinProvider().getSkinTexturesSupplier(new GameProfile(uuid, uname));
                this.previewWide = new PlayerEntityModel<>(
                        this.client.getEntityModelLoader().getModelPart(EntityModelLayers.PLAYER),
                        false
                );
                this.previewSlim = new PlayerEntityModel<>(
                        this.client.getEntityModelLoader().getModelPart(EntityModelLayers.PLAYER_SLIM),
                        true
                );
            }
        } catch (Exception ignored) {
            this.previewWide = null;
            this.previewSlim = null;
        }
    }

    @Override
    public void render(DrawContext ctx, int mouseX, int mouseY, float delta) {
        int w = this.width;
        int h = this.height;

        WaveBg.drawBackdrop(ctx, w, h, true);

        float cx = w * 0.5f;
        int headerY = (int) (h * 0.20f);
        int accent = LarpConfig.theme.primary;
        int accentRgb = accent & 0xFFFFFF;

        // Top-left OneClient profile pill
        if (this.client != null) {
            String uname = this.client.getSession().getUsername();
            String badge = "● " + uname;
            int bw = this.textRenderer.getWidth(badge) + 16;
            WaveBg.drawRoundedCard(ctx, 12, 12, bw, 20, 0xCC111622, 0x33FFFFFF);
            ctx.drawTextWithShadow(this.textRenderer, badge, 20, 18, accent);
        }

        // Star emblem + Abyssal OneClient title
        WaveBg.drawStarEmblem(ctx, cx - 68f, headerY + 4f, 13.0f, 1.9f, accentRgb, 0.98f, 0f);
        ctx.getMatrices().push();
        ctx.getMatrices().translate(cx + 12f, headerY - 4f, 0f);
        ctx.getMatrices().scale(1.45f, 1.45f, 1f);
        ctx.drawCenteredTextWithShadow(this.textRenderer, "Abyssal Client", 0, 0, 0xFFF4F7FC);
        ctx.getMatrices().pop();
        ctx.drawCenteredTextWithShadow(this.textRenderer, "ABYSSAL · FABRIC 1.21.1", (int) cx + 10, headerY + 14, accent);

        // OneClient Polyglass rounded button cards
        int btnW = 196;
        int btnH = 24;
        int gap = 6;
        int bx = (int) cx - btnW / 2;
        int startY = (int) (h * 0.36f);
        for (int i = 0; i < items.size(); i++) {
            int y = startY + i * (btnH + gap);
            boolean hovered = mouseX >= bx && mouseX <= bx + btnW && mouseY >= y && mouseY <= y + btnH;
            boolean primary = (i == 0);
            int bg = primary
                    ? (hovered ? (0xEE000000 | accentRgb) : (0xCC000000 | accentRgb))
                    : (hovered ? 0xDD1D2434 : 0xBB111622);
            int border = hovered ? (0xAA000000 | accentRgb) : 0x30FFFFFF;
            WaveBg.drawRoundedCard(ctx, bx, y, btnW, btnH, bg, border);
            int txtCol = primary ? 0xFFFFFFFF : (hovered ? 0xFFFFFFFF : 0xFFD0D6E2);
            ctx.drawCenteredTextWithShadow(this.textRenderer, items.get(i).label(), (int) cx, y + 8, txtCol);
        }

        // Bottom-left theme toggle button
        String themeTxt = "Theme: " + LarpConfig.theme.label;
        int tw = this.textRenderer.getWidth(themeTxt) + 16;
        boolean themeHover = mouseX >= 12 && mouseX <= 12 + tw && mouseY >= h - 28 && mouseY <= h - 8;
        WaveBg.drawRoundedCard(ctx, 12, h - 28, tw, 20, themeHover ? 0xCC1E2535 : 0xAA111622, themeHover ? accent : 0x28FFFFFF);
        ctx.drawTextWithShadow(this.textRenderer, themeTxt, 20, h - 22, themeHover ? 0xFFFFFFFF : accent);

        // Right-side 3D player skin facing the viewer and looking toward cursor
        drawPlayerPreview(ctx, (int) (w * 0.82f), (int) (h * 0.62f), 46, mouseX, mouseY);
    }

    private void drawPlayerPreview(DrawContext ctx, int targetX, int targetY, int scale, int mouseX, int mouseY) {
        if (this.skinSupplier == null || this.client == null) return;
        SkinTextures st = this.skinSupplier.get();
        if (st == null) return;
        PlayerEntityModel<PlayerEntity> previewModel = st.model() == SkinTextures.Model.SLIM ? this.previewSlim : this.previewWide;
        if (previewModel == null) return;
        var skinTex = st.texture();
        float t = WaveBg.elapsed();

        long now = System.currentTimeMillis();
        float runElapsed = (now - this.openTimeMs) / 1000.0f;
        float runDur = 1.35f;
        float p = Math.max(0f, Math.min(1f, runElapsed / runDur));
        float ease = 1f - (1f - p) * (1f - p) * (1f - p);
        boolean running = p < 0.995f;

        int startX = this.width + 60;
        int x = (int) (startX + (targetX - startX) * ease);
        float runBob = running ? Math.abs((float) Math.sin(runElapsed * 14.0f)) * 4.5f : 0f;
        float waveElapsed = (this.waveUntilMs - now) / 1000.0f;
        boolean waving = waveElapsed > 0f;
        float jumpOffset = waving ? Math.abs((float) Math.sin(waveElapsed * Math.PI * 2.0f)) * 10.0f : 0f;
        int y = (int) (targetY - runBob - jumpOffset);

        boolean hovered = !running && Math.abs(mouseX - x) < 38 && mouseY >= y - 55 && mouseY <= y + 85;

        float yaw = Math.max(-40f, Math.min(40f, (mouseX - x) / 5.0f)) + (float) Math.sin(t * 0.7) * 4.0f;
        float pitch = Math.max(-24f, Math.min(24f, (mouseY - (y - scale * 0.3f)) / 6.0f));
        float runTurn = running ? (1f - ease) * 65f : 0f;
        float spinTurn = (waving && emoteIndex == 1) ? (1f - waveElapsed) * 360f : 0f;

        // Soft layered floor shadow directly beneath feet (feet are at +1.5 * scale below neck origin)
        int feetY = targetY + (int) (1.5f * scale);
        ctx.fill(x - 32, feetY - 2, x + 32, feetY + 6, 0x28000000);
        ctx.fill(x - 22, feetY - 1, x + 22, feetY + 4, 0x44000000);

        ctx.getMatrices().push();
        ctx.getMatrices().translate(x, y, 80f);
        ctx.getMatrices().scale(scale, scale, -scale);
        // 0 degrees faces the camera (+Z after negative Z scale); negate yaw so left/right matches cursor
        ctx.getMatrices().multiply(RotationAxis.POSITIVE_Y.rotationDegrees(yaw * 0.45f + runTurn + spinTurn));

        previewModel.child = false;
        previewModel.head.yaw = running ? 0.25f : -yaw * 0.015f;
        previewModel.head.pitch = running ? 0.08f : pitch * 0.015f;
        previewModel.head.roll = hovered ? (float) Math.sin(t * 3.0f) * 0.08f : 0f;
        previewModel.hat.yaw = previewModel.head.yaw;
        previewModel.hat.pitch = previewModel.head.pitch;
        previewModel.hat.roll = previewModel.head.roll;

        if (running) {
            float swing = (float) Math.sin(runElapsed * 14.0f) * 0.85f;
            previewModel.rightArm.pitch = -swing;
            previewModel.leftArm.pitch = swing;
            previewModel.rightLeg.pitch = swing;
            previewModel.leftLeg.pitch = -swing;
        } else if (waving) {
            float cheer = -2.6f + (float) Math.sin(t * 14.0f) * 0.35f;
            previewModel.rightArm.pitch = cheer;
            previewModel.leftArm.pitch = cheer;
            previewModel.rightLeg.pitch = 0f;
            previewModel.leftLeg.pitch = 0f;
        } else if (hovered) {
            float waveAngle = -2.4f + (float) Math.sin(t * 10.0f) * 0.35f;
            previewModel.rightArm.pitch = waveAngle;
            previewModel.leftArm.pitch = -(float) Math.sin(t * 1.4) * 0.05f;
            previewModel.rightLeg.pitch = 0f;
            previewModel.leftLeg.pitch = 0f;
        } else {
            previewModel.rightArm.pitch = (float) Math.sin(t * 1.4) * 0.05f;
            previewModel.leftArm.pitch = -(float) Math.sin(t * 1.4) * 0.05f;
            previewModel.rightLeg.pitch = 0f;
            previewModel.leftLeg.pitch = 0f;
        }
        previewModel.rightSleeve.pitch = previewModel.rightArm.pitch;
        previewModel.leftSleeve.pitch = previewModel.leftArm.pitch;
        previewModel.rightPants.pitch = previewModel.rightLeg.pitch;
        previewModel.leftPants.pitch = previewModel.leftLeg.pitch;

        DiffuseLighting.disableGuiDepthLighting();
        RenderSystem.enableDepthTest();
        var consumers = this.client.getBufferBuilders().getEntityVertexConsumers();
        var vc = consumers.getBuffer(previewModel.getLayer(skinTex));
        previewModel.render(ctx.getMatrices(), vc, 0xF000F0, net.minecraft.client.render.OverlayTexture.DEFAULT_UV);
        consumers.draw();
        drawFaceExpression(ctx, previewModel, running, hovered, waving, t);
        RenderSystem.disableDepthTest();
        DiffuseLighting.enableGuiDepthLighting();
        ctx.getMatrices().pop();

        if (waving) {
            String msg = switch (emoteIndex) {
                case 0 -> "Let's play! ✦";
                case 1 -> "360° Spin!";
                default -> "Abyssal ON!";
            };
            int bw = this.textRenderer.getWidth(msg) + 14;
            int by = y - 58 - (int) ((1f - waveElapsed) * 8f);
            WaveBg.drawRoundedCard(ctx, x - bw / 2, by, bw, 18, 0xDD111622, LarpConfig.theme.primary);
            ctx.drawCenteredTextWithShadow(this.textRenderer, msg, x, by + 5, 0xFFFFFFFF);
        } else if (hovered) {
            String hint = "Click me!";
            int bw = this.textRenderer.getWidth(hint) + 14;
            WaveBg.drawRoundedCard(ctx, x - bw / 2, y - 56, bw, 18, 0xCC111622, LarpConfig.theme.primary);
            ctx.drawCenteredTextWithShadow(this.textRenderer, hint, x, y - 51, LarpConfig.theme.primary);
        }
    }

    private void drawFaceExpression(DrawContext ctx, PlayerEntityModel<PlayerEntity> model,
                                    boolean running, boolean hovered, boolean waving, float t) {
        ctx.getMatrices().push();
        ctx.getMatrices().multiply(RotationAxis.POSITIVE_Y.rotation(model.head.yaw));
        ctx.getMatrices().multiply(RotationAxis.POSITIVE_X.rotation(model.head.pitch));
        ctx.getMatrices().multiply(RotationAxis.POSITIVE_Z.rotation(model.head.roll));
        // Front of the 8x8x8 head cube (+Z faces camera after negative Z scale)
        ctx.getMatrices().translate(0f, 0f, 0.262f);
        ctx.getMatrices().scale(0.0625f, 0.0625f, 0.0625f);
        RenderSystem.disableDepthTest();

        boolean blink = !running && !waving && (t % 3.6f) > 3.44f;
        int eyeCol = 0xFF10141E;
        int shineCol = 0xFF00F5D4;
        int blushCol = 0x88FF6B9D;

        if (waving) {
            // Happy ^ ^ eyes + blush + smile
            ctx.fill(-3, -4, -1, -3, eyeCol);
            ctx.fill(1, -4, 3, -3, eyeCol);
            ctx.fill(-3, -2, -2, -1, blushCol);
            ctx.fill(2, -2, 3, -1, blushCol);
            ctx.fill(-1, -1, 1, 0, eyeCol);
        } else if (blink) {
            // Closed eyes
            ctx.fill(-3, -3, -1, -2, eyeCol);
            ctx.fill(1, -3, 3, -2, eyeCol);
        } else if (hovered) {
            // Curious / sparkling eyes
            ctx.fill(-3, -4, -1, -2, eyeCol);
            ctx.fill(1, -4, 3, -2, eyeCol);
            ctx.fill(-3, -4, -2, -3, shineCol);
            ctx.fill(1, -4, 2, -3, shineCol);
            ctx.fill(-1, -1, 1, 0, 0xCC10141E);
        } else if (running) {
            // Determined brows
            ctx.fill(-3, -5, -1, -4, eyeCol);
            ctx.fill(1, -5, 3, -4, eyeCol);
        }
        ctx.getMatrices().pop();
    }

    @Override
    public boolean mouseClicked(double mouseX, double mouseY, int button) {
        if (button != 0) return super.mouseClicked(mouseX, mouseY, button);
        int w = this.width;
        int h = this.height;
        float cx = w * 0.5f;
        int btnW = 196;
        int btnH = 24;
        int gap = 6;
        int bx = (int) cx - btnW / 2;
        int startY = (int) (h * 0.36f);

        for (int i = 0; i < items.size(); i++) {
            int y = startY + i * (btnH + gap);
            if (mouseX >= bx && mouseX <= bx + btnW && mouseY >= y && mouseY <= y + btnH) {
                items.get(i).action().run();
                return true;
            }
        }

        String themeTxt = "Theme: " + LarpConfig.theme.label;
        int tw = this.textRenderer.getWidth(themeTxt) + 16;
        if (mouseX >= 12 && mouseX <= 12 + tw && mouseY >= h - 28 && mouseY <= h - 8) {
            LarpConfig.cycleTheme();
            return true;
        }

        int px = (int) (w * 0.82f);
        int py = (int) (h * 0.62f);
        if (Math.abs(mouseX - px) < 38 && mouseY >= py - 55 && mouseY <= py + 85) {
            this.emoteIndex = (this.emoteIndex + 1) % 3;
            this.waveUntilMs = System.currentTimeMillis() + 1100L;
            return true;
        }
        return super.mouseClicked(mouseX, mouseY, button);
    }

    @Override
    public boolean shouldCloseOnEsc() {
        return false;
    }
}

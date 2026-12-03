package com.larpclient;

import net.minecraft.client.gui.DrawContext;
import net.minecraft.client.gui.screen.Screen;
import net.minecraft.text.Text;

import java.util.ArrayList;
import java.util.List;

public class LarpClickGuiScreen extends Screen {
    private final Screen parent;
    private String draggingHud = null;
    private int dragStartMouseX, dragStartMouseY;
    private int dragStartValX, dragStartValY;

    public LarpClickGuiScreen(Screen parent) {
        super(Text.literal("Abyssal Client"));
        this.parent = parent;
    }

    @Override
    public void render(DrawContext ctx, int mouseX, int mouseY, float delta) {
        int w = this.width;
        int h = this.height;

        if (this.client != null && this.client.world == null) {
            WaveBg.drawBackdrop(ctx, w, h, true);
        } else {
            ctx.fillGradient(0, 0, w, h, 0xAA0A0B0E, 0xCC0D0E13);
        }

        int colW = 118;
        int gap = 10;
        LarpConfig.Category[] cats = LarpConfig.Category.values();
        int totalW = cats.length * colW + (cats.length - 1) * gap;
        int startX = (w - totalW) / 2;
        int topY = 52;

        // Top header bar
        WaveBg.drawStarEmblem(ctx, w * 0.5f - 64f, 26f, 9f, 1.5f, LarpConfig.theme.primary & 0xFFFFFF, 0.95f, 0f);
        ctx.drawCenteredTextWithShadow(this.textRenderer, "Abyssal Client  |  Modules", w / 2 + 10, 22, 0xFFF2F4F8);

        // Theme selector pill top-right
        String themeStr = "Theme: " + LarpConfig.theme.label;
        int tw = this.textRenderer.getWidth(themeStr) + 16;
        int tx = w - tw - 16;
        boolean tHover = mouseX >= tx && mouseX <= tx + tw && mouseY >= 16 && mouseY <= 36;
        WaveBg.drawRoundedCard(ctx, tx, 16, tw, 20, tHover ? 0xCC22252E : 0xAA14161C, 0x44FFFFFF);
        ctx.drawTextWithShadow(this.textRenderer, themeStr, tx + 8, 22, LarpConfig.theme.primary);

        // Category columns
        for (int c = 0; c < cats.length; c++) {
            LarpConfig.Category cat = cats[c];
            int cx = startX + c * (colW + gap);

            List<LarpConfig.Module> mods = new ArrayList<>();
            for (LarpConfig.Module m : LarpConfig.MODULES.values()) {
                if (m.category == cat) mods.add(m);
            }

            int panelH = 26 + mods.size() * 24 + 6;
            WaveBg.drawRoundedCard(ctx, cx, topY, colW, panelH, 0xDD111318, 0x26FFFFFF);
            ctx.fill(cx + 1, topY + 23, cx + colW - 1, topY + 24, 0x22FFFFFF);
            ctx.drawTextWithShadow(this.textRenderer, cat.label, cx + 8, topY + 8, 0xFFF2F4F8);

            for (int i = 0; i < mods.size(); i++) {
                LarpConfig.Module m = mods.get(i);
                int my = topY + 28 + i * 24;
                boolean hover = mouseX >= cx + 4 && mouseX <= cx + colW - 4 && mouseY >= my && mouseY <= my + 20;

                int bg = m.enabled
                        ? (hover ? 0x44FFFFFF : 0x22FFFFFF)
                        : (hover ? 0x22FFFFFF : 0x00000000);
                if (bg != 0) {
                    ctx.fill(cx + 4, my, cx + colW - 4, my + 20, bg);
                }
                if (m.enabled) {
                    ctx.fill(cx + 4, my + 3, cx + 6, my + 17, LarpConfig.theme.primary);
                }

                int textCol = m.enabled ? 0xFFFFFFFF : 0xFF8B919D;
                ctx.drawTextWithShadow(this.textRenderer, m.name, cx + 11, my + 6, textCol);

                if (hover) {
                    ctx.drawCenteredTextWithShadow(this.textRenderer, m.desc, w / 2, h - 54, 0xFFB0B6C2);
                }
            }
        }

        // Bottom Controls Bar (Zoom + TimeChanger + Splash + Reset HUD)
        int barW = 430;
        int barX = (w - barW) / 2;
        int barY = h - 38;
        WaveBg.drawRoundedCard(ctx, barX, barY, barW, 24, 0xCC111318, 0x26FFFFFF);

        String zoomTxt = String.format("Zoom %.0f%%", (1.0f / LarpConfig.zoomFactor) * 100f);
        ctx.drawTextWithShadow(this.textRenderer, zoomTxt, barX + 10, barY + 8, 0xFFD0D4DC);

        WaveBg.drawRoundedCard(ctx, barX + 82, barY + 4, 18, 16, 0x55222630, 0x33FFFFFF);
        ctx.drawCenteredTextWithShadow(this.textRenderer, "-", barX + 91, barY + 8, 0xFFFFFFFF);
        WaveBg.drawRoundedCard(ctx, barX + 104, barY + 4, 18, 16, 0x55222630, 0x33FFFFFF);
        ctx.drawCenteredTextWithShadow(this.textRenderer, "+", barX + 113, barY + 8, 0xFFFFFFFF);

        String timeTxt = "Sky: " + LarpConfig.timeMode.label;
        WaveBg.drawRoundedCard(ctx, barX + 132, barY + 4, 96, 16, 0x55222630, 0x33FFFFFF);
        ctx.drawCenteredTextWithShadow(this.textRenderer, timeTxt, barX + 180, barY + 8, LarpConfig.theme.primary);

        String spTxt = "Splash: " + (LarpConfig.splashOnStartup ? "ON" : "OFF");
        WaveBg.drawRoundedCard(ctx, barX + 236, barY + 4, 82, 16, 0x55222630, 0x33FFFFFF);
        ctx.drawCenteredTextWithShadow(this.textRenderer, spTxt, barX + 277, barY + 8, LarpConfig.splashOnStartup ? 0xFFFFFFFF : 0xFF8B919D);

        WaveBg.drawRoundedCard(ctx, barX + 326, barY + 4, 94, 16, 0x55222630, 0x33FFFFFF);
        ctx.drawCenteredTextWithShadow(this.textRenderer, "Reset HUD", barX + 373, barY + 8, 0xFFA4AAB6);

        if (this.client != null && this.client.world != null) {
            int wmX = LarpConfig.wmX, wmY = LarpConfig.wmY;
            WaveBg.drawRoundedCard(ctx, wmX - 1, wmY - 1, 160, 24, 0x22000000, 0x88FFFFFF);
            int ksX = LarpConfig.ksX, ksY = LarpConfig.ksY < 0 ? h + LarpConfig.ksY : LarpConfig.ksY;
            WaveBg.drawRoundedCard(ctx, ksX - 1, ksY - 1, 72, 86, 0x22000000, 0x88FFFFFF);
        }

        if (this.parent != null) {
            boolean bHover = mouseX >= 16 && mouseX <= 84 && mouseY >= 16 && mouseY <= 36;
            WaveBg.drawRoundedCard(ctx, 16, 16, 68, 20, bHover ? 0xCC22252E : 0xAA14161C, 0x33FFFFFF);
            ctx.drawCenteredTextWithShadow(this.textRenderer, "< Back", 50, 22, 0xFFF2F4F8);
        }
    }

    @Override
    public boolean mouseClicked(double mouseX, double mouseY, int button) {
        if (button != 0) return super.mouseClicked(mouseX, mouseY, button);
        int w = this.width;
        int h = this.height;

        if (this.parent != null && mouseX >= 16 && mouseX <= 84 && mouseY >= 16 && mouseY <= 36) {
            this.client.setScreen(this.parent);
            return true;
        }

        String themeStr = "Theme: " + LarpConfig.theme.label;
        int tw = this.textRenderer.getWidth(themeStr) + 16;
        int tx = w - tw - 16;
        if (mouseX >= tx && mouseX <= tx + tw && mouseY >= 16 && mouseY <= 36) {
            LarpConfig.cycleTheme();
            return true;
        }

        int barW = 430;
        int barX = (w - barW) / 2;
        int barY = h - 38;
        if (mouseY >= barY + 4 && mouseY <= barY + 20) {
            if (mouseX >= barX + 82 && mouseX <= barX + 100) {
                LarpConfig.zoomFactor = Math.min(0.55f, LarpConfig.zoomFactor + 0.04f);
                LarpConfig.save();
                return true;
            }
            if (mouseX >= barX + 104 && mouseX <= barX + 122) {
                LarpConfig.zoomFactor = Math.max(0.14f, LarpConfig.zoomFactor - 0.04f);
                LarpConfig.save();
                return true;
            }
            if (mouseX >= barX + 132 && mouseX <= barX + 228) {
                LarpConfig.cycleTime();
                return true;
            }
            if (mouseX >= barX + 236 && mouseX <= barX + 318) {
                LarpConfig.splashOnStartup = !LarpConfig.splashOnStartup;
                LarpConfig.save();
                return true;
            }
            if (mouseX >= barX + 326 && mouseX <= barX + 420) {
                LarpConfig.wmX = 8;
                LarpConfig.wmY = 8;
                LarpConfig.ksX = 10;
                LarpConfig.ksY = -96;
                LarpConfig.thOffsetX = 16;
                LarpConfig.thOffsetY = 16;
                LarpConfig.save();
                return true;
            }
        }

        if (this.client != null && this.client.world != null) {
            if (mouseX >= LarpConfig.wmX && mouseX <= LarpConfig.wmX + 158 && mouseY >= LarpConfig.wmY && mouseY <= LarpConfig.wmY + 22) {
                draggingHud = "wm";
                dragStartMouseX = (int) mouseX;
                dragStartMouseY = (int) mouseY;
                dragStartValX = LarpConfig.wmX;
                dragStartValY = LarpConfig.wmY;
                return true;
            }
            int ksY = LarpConfig.ksY < 0 ? h + LarpConfig.ksY : LarpConfig.ksY;
            if (mouseX >= LarpConfig.ksX && mouseX <= LarpConfig.ksX + 70 && mouseY >= ksY && mouseY <= ksY + 84) {
                draggingHud = "ks";
                dragStartMouseX = (int) mouseX;
                dragStartMouseY = (int) mouseY;
                dragStartValX = LarpConfig.ksX;
                dragStartValY = ksY;
                return true;
            }
        }

        int colW = 118;
        int gap = 10;
        LarpConfig.Category[] cats = LarpConfig.Category.values();
        int totalW = cats.length * colW + (cats.length - 1) * gap;
        int startX = (w - totalW) / 2;
        int topY = 52;

        for (int c = 0; c < cats.length; c++) {
            LarpConfig.Category cat = cats[c];
            int cx = startX + c * (colW + gap);
            List<LarpConfig.Module> mods = new ArrayList<>();
            for (LarpConfig.Module m : LarpConfig.MODULES.values()) {
                if (m.category == cat) mods.add(m);
            }
            for (int i = 0; i < mods.size(); i++) {
                int my = topY + 28 + i * 24;
                if (mouseX >= cx + 4 && mouseX <= cx + colW - 4 && mouseY >= my && mouseY <= my + 20) {
                    LarpConfig.toggle(mods.get(i).name);
                    return true;
                }
            }
        }
        return super.mouseClicked(mouseX, mouseY, button);
    }

    @Override
    public boolean mouseDragged(double mouseX, double mouseY, int button, double deltaX, double deltaY) {
        if (draggingHud != null) {
            int dx = (int) mouseX - dragStartMouseX;
            int dy = (int) mouseY - dragStartMouseY;
            if ("wm".equals(draggingHud)) {
                LarpConfig.wmX = Math.max(4, Math.min(this.width - 150, dragStartValX + dx));
                LarpConfig.wmY = Math.max(4, Math.min(this.height - 44, dragStartValY + dy));
            } else if ("ks".equals(draggingHud)) {
                LarpConfig.ksX = Math.max(4, Math.min(this.width - 76, dragStartValX + dx));
                LarpConfig.ksY = Math.max(4, Math.min(this.height - 90, dragStartValY + dy));
            }
            return true;
        }
        return super.mouseDragged(mouseX, mouseY, button, deltaX, deltaY);
    }

    @Override
    public boolean mouseReleased(double mouseX, double mouseY, int button) {
        if (draggingHud != null) {
            draggingHud = null;
            LarpConfig.save();
            return true;
        }
        return super.mouseReleased(mouseX, mouseY, button);
    }

    @Override
    public void close() {
        if (this.client != null) {
            this.client.setScreen(this.parent);
        }
    }

    @Override
    public boolean shouldPause() {
        return false;
    }
}

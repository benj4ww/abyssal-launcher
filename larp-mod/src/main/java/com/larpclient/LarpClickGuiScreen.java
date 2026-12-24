package com.larpclient;

import net.minecraft.client.gui.DrawContext;
import net.minecraft.client.gui.screen.Screen;
import net.minecraft.text.Text;

import java.util.ArrayList;
import java.util.List;

/**
 * OneConfig / Polyglass-inspired in-game module & HUD configuration screen.
 * Left sidebar with categories + top search bar + modern 2-column toggle cards with pill switches.
 */
public class LarpClickGuiScreen extends Screen {
    private final Screen parent;
    private LarpConfig.Category selectedCat = null; // null = All
    private String search = "";
    private boolean searchFocused = false;
    private double scrollY = 0;

    private String draggingHud = null;
    private int dragStartMouseX, dragStartMouseY;
    private int dragStartValX, dragStartValY;

    public LarpClickGuiScreen(Screen parent) {
        super(Text.literal("Abyssal OneConfig"));
        this.parent = parent;
    }

    private int winW() { return Math.min(540, Math.max(300, this.width - 28)); }
    private int winH() { return Math.min(340, Math.max(200, this.height - 28)); }
    private int winX() { return (this.width - winW()) / 2; }
    private int winY() { return (this.height - winH()) / 2; }
    private int sideW() { return winW() >= 420 ? 124 : 92; }

    private List<LarpConfig.Module> filteredModules() {
        List<LarpConfig.Module> out = new ArrayList<>();
        String q = search.trim().toLowerCase();
        for (LarpConfig.Module m : LarpConfig.MODULES.values()) {
            if (selectedCat != null && m.category != selectedCat) continue;
            if (!q.isEmpty() && !m.name.toLowerCase().contains(q) && !m.desc.toLowerCase().contains(q)) continue;
            out.add(m);
        }
        return out;
    }

    @Override
    public void render(DrawContext ctx, int mouseX, int mouseY, float delta) {
        int w = this.width;
        int h = this.height;
        int accent = LarpConfig.theme.primary;
        int accentRgb = accent & 0xFFFFFF;

        // Subtle Polyglass dark backdrop
        if (this.client != null && this.client.world == null) {
            WaveBg.drawBackdrop(ctx, w, h, true);
        } else {
            ctx.fillGradient(0, 0, w, h, 0x8807090F, 0xBB0B0E17);
        }

        int wx = winX(), wy = winY(), ww = winW(), wh = winH();
        int sw = sideW();

        // Main Polyglass window container
        WaveBg.drawRoundedCard(ctx, wx, wy, ww, wh, 0xEA0F131C, 0x3AFFFFFF);
        // Left sidebar surface
        ctx.fill(wx + 1, wy + 1, wx + sw, wy + wh - 1, 0xEE0B0E15);
        ctx.fill(wx + sw, wy + 1, wx + sw + 1, wy + wh - 1, 0x22FFFFFF);

        // Sidebar Brand Header
        WaveBg.drawStarEmblem(ctx, wx + 18f, wy + 20f, 8.5f, 1.5f, accentRgb, 0.98f, 0f);
        ctx.drawTextWithShadow(this.textRenderer, "Abyssal", wx + 32, wy + 13, 0xFFF4F7FC);
        ctx.drawTextWithShadow(this.textRenderer, "ONECONFIG", wx + 32, wy + 23, accent);

        // Sidebar Categories
        int catY = wy + 44;
        drawSideItem(ctx, wx + 8, catY, sw - 16, "All Modules", selectedCat == null, mouseX, mouseY, accent);
        catY += 24;
        for (LarpConfig.Category cat : LarpConfig.Category.values()) {
            String lbl = this.textRenderer.trimToWidth(cat.label, sw - 26);
            drawSideItem(ctx, wx + 8, catY, sw - 16, lbl, selectedCat == cat, mouseX, mouseY, accent);
            catY += 24;
        }

        // Sidebar bottom controls (Theme + Back/Close)
        int botY = wy + wh - 76;
        ctx.fill(wx + 10, botY - 6, wx + sw - 10, botY - 5, 0x1EFFFFFF);
        String themeTxt = "Theme: " + LarpConfig.theme.label;
        boolean thHover = mouseX >= wx + 8 && mouseX <= wx + sw - 8 && mouseY >= botY && mouseY <= botY + 20;
        WaveBg.drawRoundedCard(ctx, wx + 8, botY, sw - 16, 20, thHover ? 0x5522293A : 0x33161B26, 0x33FFFFFF);
        ctx.drawCenteredTextWithShadow(this.textRenderer, this.textRenderer.trimToWidth(themeTxt, sw - 22), wx + sw / 2, botY + 6, accent);

        boolean rstHover = mouseX >= wx + 8 && mouseX <= wx + sw - 8 && mouseY >= botY + 24 && mouseY <= botY + 44;
        WaveBg.drawRoundedCard(ctx, wx + 8, botY + 24, sw - 16, 20, rstHover ? 0x5522293A : 0x33161B26, 0x26FFFFFF);
        ctx.drawCenteredTextWithShadow(this.textRenderer, "Reset HUD", wx + sw / 2, botY + 30, 0xFFB8C0CE);

        boolean bkHover = mouseX >= wx + 8 && mouseX <= wx + sw - 8 && mouseY >= botY + 48 && mouseY <= botY + 68;
        WaveBg.drawRoundedCard(ctx, wx + 8, botY + 48, sw - 16, 20, bkHover ? 0x5522293A : 0x33161B26, 0x26FFFFFF);
        ctx.drawCenteredTextWithShadow(this.textRenderer, this.parent != null ? "< Back" : "Close", wx + sw / 2, botY + 54, 0xFFE8ECF4);

        // Right Content Top Bar: Search box + Sky + Zoom + Splash pills
        int cx = wx + sw + 12;
        int cw = ww - sw - 24;
        int topY = wy + 12;

        int searchW = Math.max(90, cw - 156);
        WaveBg.drawRoundedCard(ctx, cx, topY, searchW, 20, 0xCC141925, searchFocused ? accent : 0x30FFFFFF);
        String searchDisp = search.isEmpty() ? (searchFocused ? "|" : "Search modules...") : (search + (searchFocused ? "|" : ""));
        ctx.drawTextWithShadow(this.textRenderer, this.textRenderer.trimToWidth(searchDisp, searchW - 14), cx + 7, topY + 6,
                search.isEmpty() ? 0xFF6E7789 : 0xFFFFFFFF);

        // Sky pill
        int skyX = cx + searchW + 6;
        WaveBg.drawRoundedCard(ctx, skyX, topY, 74, 20, 0x551A2030, 0x33FFFFFF);
        ctx.drawCenteredTextWithShadow(this.textRenderer, "Sky:" + LarpConfig.timeMode.label, skyX + 37, topY + 6, accent);

        // Zoom - / + pill
        int zX = skyX + 78;
        WaveBg.drawRoundedCard(ctx, zX, topY, 34, 20, 0x551A2030, 0x33FFFFFF);
        ctx.drawCenteredTextWithShadow(this.textRenderer, "-", zX + 17, topY + 6, 0xFFFFFFFF);
        WaveBg.drawRoundedCard(ctx, zX + 38, topY, 34, 20, 0x551A2030, 0x33FFFFFF);
        ctx.drawCenteredTextWithShadow(this.textRenderer, "+", zX + 55, topY + 6, 0xFFFFFFFF);

        // Scrollable 2-Column Module Cards Grid
        int listTop = topY + 28;
        int listBottom = wy + wh - 12;
        int listH = Math.max(40, listBottom - listTop);

        List<LarpConfig.Module> mods = filteredModules();
        int cols = cw >= 270 ? 2 : 1;
        int gap = 8;
        int cardW = (cw - (cols - 1) * gap) / cols;
        int cardH = 44;
        int rows = (mods.size() + cols - 1) / cols;
        int totalH = rows * (cardH + gap);
        int maxScroll = Math.max(0, totalH - listH);
        scrollY = Math.max(0, Math.min(maxScroll, scrollY));
        int sy = (int) scrollY;

        ctx.enableScissor(cx - 2, listTop, cx + cw + 4, listBottom);
        for (int i = 0; i < mods.size(); i++) {
            LarpConfig.Module m = mods.get(i);
            int r = i / cols;
            int col = i % cols;
            int mx = cx + col * (cardW + gap);
            int my = listTop + r * (cardH + gap) - sy;
            if (my + cardH < listTop || my > listBottom) continue;

            boolean inClip = mouseY >= listTop && mouseY <= listBottom;
            boolean hover = inClip && mouseX >= mx && mouseX <= mx + cardW && mouseY >= my && mouseY <= my + cardH;
            int bg = hover ? 0xDD1B2232 : 0xCC141925;
            int border = m.enabled ? (0x88000000 | accentRgb) : (hover ? 0x44FFFFFF : 0x22FFFFFF);
            WaveBg.drawRoundedCard(ctx, mx, my, cardW, cardH, bg, border);

            // Title & Description clipped away from right pill toggle
            int maxTextW = Math.max(40, cardW - 44);
            ctx.drawTextWithShadow(this.textRenderer, this.textRenderer.trimToWidth(m.name, maxTextW),
                    mx + 10, my + 9, m.enabled ? 0xFFFFFFFF : 0xFFA2AAB8);
            ctx.drawTextWithShadow(this.textRenderer, this.textRenderer.trimToWidth(m.desc, maxTextW),
                    mx + 10, my + 24, 0xFF6F7889);

            // OneConfig Pill Toggle Switch on right
            int swX = mx + cardW - 30;
            int swY = my + 16;
            int trackCol = m.enabled ? accent : 0xFF2B3242;
            WaveBg.drawRoundedCard(ctx, swX, swY, 22, 12, trackCol, 0x33FFFFFF);
            int knobX = m.enabled ? swX + 12 : swX + 2;
            ctx.fill(knobX, swY + 2, knobX + 8, swY + 10, m.enabled ? 0xFF0A0D14 : 0xFFD2D8E4);
        }
        ctx.disableScissor();

        // Scrollbar
        if (maxScroll > 0) {
            int trackX = cx + cw + 4;
            int thumbH = Math.max(18, (int) ((listH / (float) totalH) * listH));
            int thumbY = listTop + (int) ((scrollY / maxScroll) * (listH - thumbH));
            ctx.fill(trackX, listTop, trackX + 2, listBottom, 0x22FFFFFF);
            ctx.fill(trackX, thumbY, trackX + 2, thumbY + thumbH, accent);
        }

        // Draggable HUD outlines when in-world
        if (this.client != null && this.client.world != null) {
            int wmX = LarpConfig.wmX, wmY = LarpConfig.wmY;
            WaveBg.drawRoundedCard(ctx, wmX - 1, wmY - 1, 160, 24, 0x22000000, 0x88FFFFFF);
            int ksX = LarpConfig.ksX, ksY = LarpConfig.ksY < 0 ? h + LarpConfig.ksY : LarpConfig.ksY;
            WaveBg.drawRoundedCard(ctx, ksX - 1, ksY - 1, 72, 86, 0x22000000, 0x88FFFFFF);
        }
    }

    private void drawSideItem(DrawContext ctx, int x, int y, int w, String label, boolean active, int mx, int my, int accent) {
        boolean hover = mx >= x && mx <= x + w && my >= y && my <= y + 20;
        int bg = active ? (0x33000000 | (accent & 0xFFFFFF)) : (hover ? 0x22FFFFFF : 0x00000000);
        int border = active ? (0x77000000 | (accent & 0xFFFFFF)) : 0x00000000;
        if (bg != 0) WaveBg.drawRoundedCard(ctx, x, y, w, 20, bg, border);
        if (active) ctx.fill(x + 2, y + 4, x + 4, y + 16, accent);
        ctx.drawTextWithShadow(this.textRenderer, label, x + 9, y + 6, active ? 0xFFFFFFFF : 0xFF9EA6B6);
    }

    @Override
    public boolean charTyped(char chr, int modifiers) {
        if (searchFocused && chr >= 32 && chr != 127) {
            search += chr;
            scrollY = 0;
            return true;
        }
        return super.charTyped(chr, modifiers);
    }

    @Override
    public boolean keyPressed(int keyCode, int scanCode, int modifiers) {
        if (searchFocused) {
            if (keyCode == 259 && !search.isEmpty()) { // Backspace
                search = search.substring(0, search.length() - 1);
                scrollY = 0;
                return true;
            }
            if (keyCode == 256) { // Esc unfocuses first
                searchFocused = false;
                return true;
            }
        }
        return super.keyPressed(keyCode, scanCode, modifiers);
    }

    @Override
    public boolean mouseScrolled(double mouseX, double mouseY, double horizontalAmount, double verticalAmount) {
        scrollY -= verticalAmount * 26;
        return true;
    }

    @Override
    public boolean mouseClicked(double mouseX, double mouseY, int button) {
        if (button != 0) return super.mouseClicked(mouseX, mouseY, button);
        int wx = winX(), wy = winY(), ww = winW(), wh = winH();
        int sw = sideW();
        int cx = wx + sw + 12;
        int cw = ww - sw - 24;
        int topY = wy + 12;
        int searchW = Math.max(90, cw - 156);

        // Search box focus
        searchFocused = mouseX >= cx && mouseX <= cx + searchW && mouseY >= topY && mouseY <= topY + 20;
        if (searchFocused) return true;

        // Sky / Zoom buttons
        int skyX = cx + searchW + 6;
        if (mouseY >= topY && mouseY <= topY + 20) {
            if (mouseX >= skyX && mouseX <= skyX + 74) {
                LarpConfig.cycleTime();
                return true;
            }
            int zX = skyX + 78;
            if (mouseX >= zX && mouseX <= zX + 34) {
                LarpConfig.zoomFactor = Math.min(0.55f, LarpConfig.zoomFactor + 0.04f);
                LarpConfig.save();
                return true;
            }
            if (mouseX >= zX + 38 && mouseX <= zX + 72) {
                LarpConfig.zoomFactor = Math.max(0.14f, LarpConfig.zoomFactor - 0.04f);
                LarpConfig.save();
                return true;
            }
        }

        // Sidebar categories
        int catY = wy + 44;
        if (mouseX >= wx + 8 && mouseX <= wx + sw - 8) {
            if (mouseY >= catY && mouseY <= catY + 20) {
                selectedCat = null;
                scrollY = 0;
                return true;
            }
            catY += 24;
            for (LarpConfig.Category cat : LarpConfig.Category.values()) {
                if (mouseY >= catY && mouseY <= catY + 20) {
                    selectedCat = cat;
                    scrollY = 0;
                    return true;
                }
                catY += 24;
            }

            int botY = wy + wh - 76;
            if (mouseY >= botY && mouseY <= botY + 20) {
                LarpConfig.cycleTheme();
                return true;
            }
            if (mouseY >= botY + 24 && mouseY <= botY + 44) {
                LarpConfig.wmX = 8; LarpConfig.wmY = 8;
                LarpConfig.ksX = 10; LarpConfig.ksY = -96;
                LarpConfig.thOffsetX = 16; LarpConfig.thOffsetY = 16;
                LarpConfig.save();
                return true;
            }
            if (mouseY >= botY + 48 && mouseY <= botY + 68) {
                if (this.client != null) this.client.setScreen(this.parent);
                return true;
            }
        }

        // Module card clicks
        int listTop = topY + 28;
        int listBottom = wy + wh - 12;
        if (mouseY >= listTop && mouseY <= listBottom && mouseX >= cx && mouseX <= cx + cw) {
            List<LarpConfig.Module> mods = filteredModules();
            int cols = cw >= 270 ? 2 : 1;
            int gap = 8;
            int cardW = (cw - (cols - 1) * gap) / cols;
            int cardH = 44;
            int sy = (int) scrollY;
            for (int i = 0; i < mods.size(); i++) {
                int r = i / cols;
                int col = i % cols;
                int mx = cx + col * (cardW + gap);
                int my = listTop + r * (cardH + gap) - sy;
                if (mouseX >= mx && mouseX <= mx + cardW && mouseY >= my && mouseY <= my + cardH) {
                    LarpConfig.toggle(mods.get(i).name);
                    return true;
                }
            }
        }

        // HUD drag outside window
        if (this.client != null && this.client.world != null) {
            if (mouseX >= LarpConfig.wmX && mouseX <= LarpConfig.wmX + 158 && mouseY >= LarpConfig.wmY && mouseY <= LarpConfig.wmY + 22) {
                draggingHud = "wm";
                dragStartMouseX = (int) mouseX; dragStartMouseY = (int) mouseY;
                dragStartValX = LarpConfig.wmX; dragStartValY = LarpConfig.wmY;
                return true;
            }
            int ksY = LarpConfig.ksY < 0 ? this.height + LarpConfig.ksY : LarpConfig.ksY;
            if (mouseX >= LarpConfig.ksX && mouseX <= LarpConfig.ksX + 70 && mouseY >= ksY && mouseY <= ksY + 84) {
                draggingHud = "ks";
                dragStartMouseX = (int) mouseX; dragStartMouseY = (int) mouseY;
                dragStartValX = LarpConfig.ksX; dragStartValY = ksY;
                return true;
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
        if (this.client != null) this.client.setScreen(this.parent);
    }

    @Override
    public boolean shouldPause() {
        return false;
    }
}

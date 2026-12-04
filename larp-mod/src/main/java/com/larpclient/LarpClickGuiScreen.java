package com.larpclient;

import net.minecraft.client.gui.DrawContext;
import net.minecraft.client.gui.screen.Screen;
import net.minecraft.text.Text;

import java.util.ArrayList;
import java.util.List;

public class LarpClickGuiScreen extends Screen {
    private static final int COL_W = 118;
    private static final int GAP = 10;
    private static final int ROW_H = 24;
    private static final int TOP_Y = 48;
    private static final int BAR_W = 430;
    private static final int BAR_H = 24;

    private record Panel(LarpConfig.Category cat, int x, int y, int h, List<LarpConfig.Module> mods) {}

    private final Screen parent;
    private String draggingHud = null;
    private int dragStartMouseX, dragStartMouseY;
    private int dragStartValX, dragStartValY;
    private double scrollY = 0;

    public LarpClickGuiScreen(Screen parent) {
        super(Text.literal("Abyssal Client"));
        this.parent = parent;
    }

    // ---------- Layout helpers ----------

    private int barScaleWidth() {
        return Math.min(BAR_W, this.width - 16);
    }

    private float barScale() {
        return Math.max(0.4f, barScaleWidth() / (float) BAR_W);
    }

    private int barX() {
        return (this.width - barScaleWidth()) / 2;
    }

    private int barY() {
        return this.height - (int) (BAR_H * barScale()) - 10;
    }

    /** Bottom edge of the scrollable module area. */
    private int contentBottom() {
        return barY() - 18;
    }

    /** Builds a wrapping grid of category panels; y values are unscrolled. */
    private List<Panel> layout() {
        LarpConfig.Category[] cats = LarpConfig.Category.values();
        int avail = Math.max(COL_W, this.width - 20);
        int perRow = Math.max(1, Math.min(cats.length, (avail + GAP) / (COL_W + GAP)));

        List<Panel> out = new ArrayList<>();
        int y = TOP_Y;
        for (int start = 0; start < cats.length; start += perRow) {
            int count = Math.min(perRow, cats.length - start);
            int rowW = count * COL_W + (count - 1) * GAP;
            int x0 = (this.width - rowW) / 2;
            int rowMaxH = 0;
            for (int i = 0; i < count; i++) {
                LarpConfig.Category cat = cats[start + i];
                List<LarpConfig.Module> mods = new ArrayList<>();
                for (LarpConfig.Module m : LarpConfig.MODULES.values()) {
                    if (m.category == cat) mods.add(m);
                }
                int h = 26 + mods.size() * ROW_H + 6;
                out.add(new Panel(cat, x0 + i * (COL_W + GAP), y, h, mods));
                rowMaxH = Math.max(rowMaxH, h);
            }
            y += rowMaxH + GAP;
        }
        return out;
    }

    private int contentHeight(List<Panel> panels) {
        int bottom = TOP_Y;
        for (Panel p : panels) bottom = Math.max(bottom, p.y + p.h);
        return bottom - TOP_Y;
    }

    private void clampScroll(List<Panel> panels) {
        int visible = contentBottom() - TOP_Y;
        int max = Math.max(0, contentHeight(panels) - visible);
        scrollY = Math.max(0, Math.min(max, scrollY));
    }

    // ---------- Render ----------

    @Override
    public void render(DrawContext ctx, int mouseX, int mouseY, float delta) {
        int w = this.width;
        int h = this.height;

        if (this.client != null && this.client.world == null) {
            WaveBg.drawBackdrop(ctx, w, h, true);
        } else {
            ctx.fillGradient(0, 0, w, h, 0xAA0A0B0E, 0xCC0D0E13);
        }

        // Header: back button (left), title (center), theme pill (right)
        boolean hasBack = this.parent != null;
        if (hasBack) {
            boolean bHover = mouseX >= 12 && mouseX <= 72 && mouseY >= 12 && mouseY <= 32;
            WaveBg.drawRoundedCard(ctx, 12, 12, 60, 20, bHover ? 0xCC22252E : 0xAA14161C, 0x33FFFFFF);
            ctx.drawCenteredTextWithShadow(this.textRenderer, "< Back", 42, 18, 0xFFF2F4F8);
        }

        String themeStr = "Theme: " + LarpConfig.theme.label;
        int tw = this.textRenderer.getWidth(themeStr) + 16;
        int tx = w - tw - 12;
        boolean tHover = mouseX >= tx && mouseX <= tx + tw && mouseY >= 12 && mouseY <= 32;
        WaveBg.drawRoundedCard(ctx, tx, 12, tw, 20, tHover ? 0xCC22252E : 0xAA14161C, 0x44FFFFFF);
        ctx.drawTextWithShadow(this.textRenderer, themeStr, tx + 8, 18, LarpConfig.theme.primary);

        // Title only if it fits between back button and theme pill
        String title = "Abyssal Client  |  Modules";
        int titleW = this.textRenderer.getWidth(title) + 24;
        int leftLimit = hasBack ? 80 : 12;
        if (w / 2 - titleW / 2 > leftLimit && w / 2 + titleW / 2 < tx - 8) {
            WaveBg.drawStarEmblem(ctx, w * 0.5f - titleW / 2f + 6f, 22f, 8f, 1.4f, LarpConfig.theme.primary & 0xFFFFFF, 0.95f, 0f);
            ctx.drawCenteredTextWithShadow(this.textRenderer, title, w / 2 + 8, 18, 0xFFF2F4F8);
        } else if (w / 2 - 40 > leftLimit && w / 2 + 40 < tx - 8) {
            ctx.drawCenteredTextWithShadow(this.textRenderer, "Modules", w / 2, 18, 0xFFF2F4F8);
        }

        // Module grid (scrollable + clipped so it never overlaps the header or bottom bar)
        List<Panel> panels = layout();
        clampScroll(panels);
        int clipTop = TOP_Y - 4;
        int clipBottom = contentBottom();
        int sy = (int) scrollY;
        String hoverDesc = null;

        ctx.enableScissor(0, clipTop, w, clipBottom);
        for (Panel p : panels) {
            int py = p.y - sy;
            if (py > clipBottom || py + p.h < clipTop) continue;
            WaveBg.drawRoundedCard(ctx, p.x, py, COL_W, p.h, 0xDD111318, 0x26FFFFFF);
            ctx.fill(p.x + 1, py + 23, p.x + COL_W - 1, py + 24, 0x22FFFFFF);
            ctx.drawTextWithShadow(this.textRenderer, p.cat.label, p.x + 8, py + 8, 0xFFF2F4F8);

            for (int i = 0; i < p.mods.size(); i++) {
                LarpConfig.Module m = p.mods.get(i);
                int my = py + 28 + i * ROW_H;
                boolean inClip = mouseY >= clipTop && mouseY <= clipBottom;
                boolean hover = inClip && mouseX >= p.x + 4 && mouseX <= p.x + COL_W - 4 && mouseY >= my && mouseY <= my + 20;

                int bg = m.enabled
                        ? (hover ? 0x44FFFFFF : 0x22FFFFFF)
                        : (hover ? 0x22FFFFFF : 0x00000000);
                if (bg != 0) ctx.fill(p.x + 4, my, p.x + COL_W - 4, my + 20, bg);
                if (m.enabled) ctx.fill(p.x + 4, my + 3, p.x + 6, my + 17, LarpConfig.theme.primary);

                int textCol = m.enabled ? 0xFFFFFFFF : 0xFF8B919D;
                ctx.drawTextWithShadow(this.textRenderer, m.name, p.x + 11, my + 6, textCol);
                if (hover) hoverDesc = m.desc;
            }
        }
        ctx.disableScissor();

        // Scrollbar if content overflows
        int visible = clipBottom - TOP_Y;
        int total = contentHeight(panels);
        if (total > visible && visible > 20) {
            int trackX = w - 5;
            int thumbH = Math.max(16, (int) ((visible / (float) total) * visible));
            int thumbY = TOP_Y + (int) ((scrollY / (total - visible)) * (visible - thumbH));
            ctx.fill(trackX, TOP_Y, trackX + 2, clipBottom, 0x22FFFFFF);
            ctx.fill(trackX, thumbY, trackX + 2, thumbY + thumbH, LarpConfig.theme.primary);
        }

        // Description line between grid and bottom bar
        if (hoverDesc != null) {
            String desc = this.textRenderer.trimToWidth(hoverDesc, w - 20);
            ctx.drawCenteredTextWithShadow(this.textRenderer, desc, w / 2, clipBottom + 5, 0xFFB0B6C2);
        }

        renderBottomBar(ctx);

        if (this.client != null && this.client.world != null) {
            int wmX = LarpConfig.wmX, wmY = LarpConfig.wmY;
            WaveBg.drawRoundedCard(ctx, wmX - 1, wmY - 1, 160, 24, 0x22000000, 0x88FFFFFF);
            int ksX = LarpConfig.ksX, ksY = LarpConfig.ksY < 0 ? h + LarpConfig.ksY : LarpConfig.ksY;
            WaveBg.drawRoundedCard(ctx, ksX - 1, ksY - 1, 72, 86, 0x22000000, 0x88FFFFFF);
        }
    }

    private void renderBottomBar(DrawContext ctx) {
        float s = barScale();
        ctx.getMatrices().push();
        ctx.getMatrices().translate(barX(), barY(), 0f);
        ctx.getMatrices().scale(s, s, 1f);

        WaveBg.drawRoundedCard(ctx, 0, 0, BAR_W, BAR_H, 0xCC111318, 0x26FFFFFF);

        String zoomTxt = String.format("Zoom %.0f%%", (1.0f / LarpConfig.zoomFactor) * 100f);
        ctx.drawTextWithShadow(this.textRenderer, zoomTxt, 10, 8, 0xFFD0D4DC);

        WaveBg.drawRoundedCard(ctx, 82, 4, 18, 16, 0x55222630, 0x33FFFFFF);
        ctx.drawCenteredTextWithShadow(this.textRenderer, "-", 91, 8, 0xFFFFFFFF);
        WaveBg.drawRoundedCard(ctx, 104, 4, 18, 16, 0x55222630, 0x33FFFFFF);
        ctx.drawCenteredTextWithShadow(this.textRenderer, "+", 113, 8, 0xFFFFFFFF);

        String timeTxt = "Sky: " + LarpConfig.timeMode.label;
        WaveBg.drawRoundedCard(ctx, 132, 4, 96, 16, 0x55222630, 0x33FFFFFF);
        ctx.drawCenteredTextWithShadow(this.textRenderer, timeTxt, 180, 8, LarpConfig.theme.primary);

        String spTxt = "Splash: " + (LarpConfig.splashOnStartup ? "ON" : "OFF");
        WaveBg.drawRoundedCard(ctx, 236, 4, 82, 16, 0x55222630, 0x33FFFFFF);
        ctx.drawCenteredTextWithShadow(this.textRenderer, spTxt, 277, 8, LarpConfig.splashOnStartup ? 0xFFFFFFFF : 0xFF8B919D);

        WaveBg.drawRoundedCard(ctx, 326, 4, 94, 16, 0x55222630, 0x33FFFFFF);
        ctx.drawCenteredTextWithShadow(this.textRenderer, "Reset HUD", 373, 8, 0xFFA4AAB6);

        ctx.getMatrices().pop();
    }

    // ---------- Input ----------

    @Override
    public boolean mouseScrolled(double mouseX, double mouseY, double horizontalAmount, double verticalAmount) {
        scrollY -= verticalAmount * 24;
        clampScroll(layout());
        return true;
    }

    @Override
    public boolean mouseClicked(double mouseX, double mouseY, int button) {
        if (button != 0) return super.mouseClicked(mouseX, mouseY, button);
        int w = this.width;
        int h = this.height;

        if (this.parent != null && mouseX >= 12 && mouseX <= 72 && mouseY >= 12 && mouseY <= 32) {
            this.client.setScreen(this.parent);
            return true;
        }

        String themeStr = "Theme: " + LarpConfig.theme.label;
        int tw = this.textRenderer.getWidth(themeStr) + 16;
        int tx = w - tw - 12;
        if (mouseX >= tx && mouseX <= tx + tw && mouseY >= 12 && mouseY <= 32) {
            LarpConfig.cycleTheme();
            return true;
        }

        // Bottom bar (convert to unscaled local coords)
        float s = barScale();
        double lx = (mouseX - barX()) / s;
        double ly = (mouseY - barY()) / s;
        if (lx >= 0 && lx <= BAR_W && ly >= 4 && ly <= 20) {
            if (lx >= 82 && lx <= 100) {
                LarpConfig.zoomFactor = Math.min(0.55f, LarpConfig.zoomFactor + 0.04f);
                LarpConfig.save();
                return true;
            }
            if (lx >= 104 && lx <= 122) {
                LarpConfig.zoomFactor = Math.max(0.14f, LarpConfig.zoomFactor - 0.04f);
                LarpConfig.save();
                return true;
            }
            if (lx >= 132 && lx <= 228) {
                LarpConfig.cycleTime();
                return true;
            }
            if (lx >= 236 && lx <= 318) {
                LarpConfig.splashOnStartup = !LarpConfig.splashOnStartup;
                LarpConfig.save();
                return true;
            }
            if (lx >= 326 && lx <= 420) {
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

        // Module toggles (only inside the visible clipped area)
        if (mouseY >= TOP_Y - 4 && mouseY <= contentBottom()) {
            List<Panel> panels = layout();
            clampScroll(panels);
            int sy = (int) scrollY;
            for (Panel p : panels) {
                for (int i = 0; i < p.mods.size(); i++) {
                    int my = p.y - sy + 28 + i * ROW_H;
                    if (mouseX >= p.x + 4 && mouseX <= p.x + COL_W - 4 && mouseY >= my && mouseY <= my + 20) {
                        LarpConfig.toggle(p.mods.get(i).name);
                        return true;
                    }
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

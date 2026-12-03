package com.larpclient;

import net.minecraft.client.gui.DrawContext;
import net.minecraft.client.gui.screen.Screen;
import net.minecraft.text.Text;

public class LarpSplashScreen extends Screen {
    private boolean closing = false;
    private float closeStart = 0f;

    public LarpSplashScreen() {
        super(Text.literal("Abyssal Client"));
    }

    @Override
    public void render(DrawContext ctx, int mouseX, int mouseY, float delta) {
        int w = this.width;
        int h = this.height;
        WaveBg.drawBackdrop(ctx, w, h, false);

        float t = WaveBg.elapsed();
        float alpha = 1.0f;
        if (closing) {
            float p = (t - closeStart) / 0.32f;
            if (p >= 1.0f) {
                LarpConfig.splashDismissed = true;
                if (this.client != null) {
                    this.client.setScreen(new LarpTitleScreen());
                }
                return;
            }
            alpha = 1.0f - p;
        }

        float cx = w * 0.5f;
        float cy = h * 0.44f;

        // Soft ambient glow behind the star
        WaveBg.drawStarEmblem(ctx, cx, cy, 27f, 6.0f, 0xFFFFFF, 0.08f * alpha, 0f);
        WaveBg.drawStarEmblem(ctx, cx, cy, 26f, 2.6f, 0xFFFFFF, 0.95f * alpha, 0f);

        int whiteA = ((int) (245 * alpha) << 24) | 0xF2F4F8;
        int subA = ((int) ((130 + 75 * Math.sin(t * 2.6)) * alpha) << 24) | 0xA8B0BC;

        ctx.getMatrices().push();
        ctx.getMatrices().translate(cx, cy + 44f, 0f);
        ctx.getMatrices().scale(1.45f, 1.45f, 1f);
        ctx.drawCenteredTextWithShadow(this.textRenderer, "Abyssal Client", 0, 0, whiteA);
        ctx.getMatrices().pop();

        ctx.drawCenteredTextWithShadow(this.textRenderer, "Press to enter", (int) cx, (int) (cy + 70), subA);
    }

    private void dismiss() {
        if (!closing) {
            closing = true;
            closeStart = WaveBg.elapsed();
        }
    }

    @Override
    public boolean mouseClicked(double mouseX, double mouseY, int button) {
        dismiss();
        return true;
    }

    @Override
    public boolean keyPressed(int keyCode, int scanCode, int modifiers) {
        dismiss();
        return true;
    }

    @Override
    public boolean shouldPause() {
        return false;
    }
}

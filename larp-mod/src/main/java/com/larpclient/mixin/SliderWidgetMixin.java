package com.larpclient.mixin;

import com.larpclient.LarpConfig;
import com.larpclient.WaveBg;
import net.minecraft.client.MinecraftClient;
import net.minecraft.client.gui.DrawContext;
import net.minecraft.client.gui.widget.ClickableWidget;
import net.minecraft.client.gui.widget.SliderWidget;
import net.minecraft.text.Text;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(SliderWidget.class)
public abstract class SliderWidgetMixin extends ClickableWidget {
    @Shadow protected double value;

    protected SliderWidgetMixin(int x, int y, int width, int height, Text message) {
        super(x, y, width, height, message);
    }

    @Inject(method = "renderWidget", at = @At("HEAD"), cancellable = true)
    private void abyssal$modernSlider(DrawContext context, int mouseX, int mouseY, float delta, CallbackInfo ci) {
        if (!LarpConfig.isEnabled("CleanMenus")) return;
        MinecraftClient mc = MinecraftClient.getInstance();

        int x = this.getX();
        int y = this.getY();
        int w = this.getWidth();
        int h = this.getHeight();
        boolean hov = this.active && this.isSelected();

        int bg = 0xCC111319;
        int border = hov ? ((LarpConfig.theme.primary & 0x00FFFFFF) | 0xAA000000) : 0x26FFFFFF;
        WaveBg.drawRoundedCard(context, x, y, w, h, bg, border);

        // Filled progress track
        double clamped = Math.max(0.0, Math.min(1.0, this.value));
        int fillW = Math.max(0, (int) ((w - 4) * clamped));
        int accent = LarpConfig.theme.primary;
        if (fillW > 0) {
            context.fill(x + 2, y + 2, x + 2 + fillW, y + h - 2, (accent & 0x00FFFFFF) | 0x33000000);
            context.fill(x + 2, y + h - 3, x + 2 + fillW, y + h - 2, accent);
        }

        // Sleek vertical thumb indicator
        int thumbX = x + 3 + (int) ((w - 8) * clamped);
        context.fill(thumbX, y + 3, thumbX + 3, y + h - 3, hov ? 0xFFFFFFFF : accent);

        int textCol = !this.active ? 0xFF666B75 : (hov ? 0xFFFFFFFF : 0xFFD8DCE4);
        this.drawScrollableText(context, mc.textRenderer, 2, textCol);
        ci.cancel();
    }
}

package com.larpclient.mixin;

import com.larpclient.LarpConfig;
import com.larpclient.WaveBg;
import net.minecraft.client.MinecraftClient;
import net.minecraft.client.gui.DrawContext;
import net.minecraft.client.gui.widget.ButtonWidget;
import net.minecraft.client.gui.widget.ClickableWidget;
import net.minecraft.client.gui.widget.PressableWidget;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(PressableWidget.class)
public abstract class PressableWidgetMixin extends ClickableWidget {
    protected PressableWidgetMixin(int x, int y, int width, int height, net.minecraft.text.Text message) {
        super(x, y, width, height, message);
    }

    @Shadow public abstract void drawMessage(DrawContext context, net.minecraft.client.font.TextRenderer textRenderer, int color);

    @Inject(method = "renderWidget", at = @At("HEAD"), cancellable = true)
    private void larp$modernButton(DrawContext context, int mouseX, int mouseY, float delta, CallbackInfo ci) {
        if (!LarpConfig.isEnabled("CleanMenus")) return;
        MinecraftClient mc = MinecraftClient.getInstance();
        if (!((Object) this instanceof ButtonWidget)) return;
        // Skip small icon-only buttons inside inventory/recipe book if inside a handled screen
        if (mc.currentScreen instanceof net.minecraft.client.gui.screen.ingame.HandledScreen<?>) return;

        int x = this.getX();
        int y = this.getY();
        int w = this.getWidth();
        int h = this.getHeight();
        boolean hov = this.active && this.isSelected();

        int bg = !this.active ? 0x88101217 : (hov ? 0xDD1F222C : 0xBB13151B);
        int border = !this.active ? 0x18FFFFFF : (hov ? ((LarpConfig.theme.primary & 0x00FFFFFF) | 0xAA000000) : 0x26FFFFFF);
        WaveBg.drawRoundedCard(context, x, y, w, h, bg, border);
        if (hov) {
            context.fill(x + 6, y + h - 2, x + w - 6, y + h - 1, LarpConfig.theme.primary);
        }

        int textCol = !this.active ? 0xFF666B75 : (hov ? 0xFFFFFFFF : 0xFFD8DCE4);
        this.drawMessage(context, mc.textRenderer, textCol);
        ci.cancel();
    }
}

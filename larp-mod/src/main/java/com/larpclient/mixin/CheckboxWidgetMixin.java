package com.larpclient.mixin;

import com.larpclient.LarpConfig;
import com.larpclient.WaveBg;
import net.minecraft.client.MinecraftClient;
import net.minecraft.client.gui.DrawContext;
import net.minecraft.client.gui.widget.CheckboxWidget;
import net.minecraft.client.gui.widget.PressableWidget;
import net.minecraft.text.Text;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(CheckboxWidget.class)
public abstract class CheckboxWidgetMixin extends PressableWidget {
    @Shadow private boolean checked;

    protected CheckboxWidgetMixin(int x, int y, int width, int height, Text message) {
        super(x, y, width, height, message);
    }

    @Inject(method = "renderWidget", at = @At("HEAD"), cancellable = true)
    private void abyssal$modernCheckbox(DrawContext context, int mouseX, int mouseY, float delta, CallbackInfo ci) {
        if (!LarpConfig.isEnabled("CleanMenus")) return;
        MinecraftClient mc = MinecraftClient.getInstance();

        int x = this.getX();
        int y = this.getY();
        int box = 16;
        int by = y + (this.getHeight() - box) / 2;
        boolean hov = this.active && this.isSelected();
        int accent = LarpConfig.theme.primary;

        int bg = this.checked ? ((accent & 0x00FFFFFF) | 0x44000000) : 0xCC13151B;
        int border = this.checked ? accent : (hov ? 0x88FFFFFF : 0x33FFFFFF);
        WaveBg.drawRoundedCard(context, x, by, box, box, bg, border);
        if (this.checked) {
            context.fill(x + 4, by + 4, x + box - 4, by + box - 4, accent);
        }

        int textCol = !this.active ? 0xFF666B75 : 0xFFEAECEF;
        context.drawTextWithShadow(mc.textRenderer, this.getMessage(), x + box + 6, y + (this.getHeight() - 8) / 2, textCol);
        ci.cancel();
    }
}

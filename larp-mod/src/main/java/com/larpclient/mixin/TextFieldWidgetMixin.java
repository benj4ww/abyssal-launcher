package com.larpclient.mixin;

import com.larpclient.LarpConfig;
import net.minecraft.client.gui.DrawContext;
import net.minecraft.client.gui.widget.ClickableWidget;
import net.minecraft.client.gui.widget.TextFieldWidget;
import net.minecraft.text.Text;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(TextFieldWidget.class)
public abstract class TextFieldWidgetMixin extends ClickableWidget {
    @Shadow public abstract boolean drawsBackground();

    protected TextFieldWidgetMixin(int x, int y, int width, int height, Text message) {
        super(x, y, width, height, message);
    }

    @Inject(method = "renderWidget", at = @At("TAIL"))
    private void abyssal$modernFieldBorder(DrawContext context, int mouseX, int mouseY, float delta, CallbackInfo ci) {
        if (!LarpConfig.isEnabled("CleanMenus") || !this.drawsBackground()) return;
        int x = this.getX();
        int y = this.getY();
        int w = this.getWidth();
        int h = this.getHeight();
        int border = this.isFocused() ? LarpConfig.theme.primary : 0x33FFFFFF;
        // Overdraw vanilla harsh white/gray 1px border cleanly
        context.fill(x - 1, y - 1, x + w + 1, y, border);
        context.fill(x - 1, y + h, x + w + 1, y + h + 1, border);
        context.fill(x - 1, y, x, y + h, border);
        context.fill(x + w, y, x + w + 1, y + h, border);
    }
}

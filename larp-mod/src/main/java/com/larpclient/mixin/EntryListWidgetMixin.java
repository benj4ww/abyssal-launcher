package com.larpclient.mixin;

import com.larpclient.LarpConfig;
import com.larpclient.WaveBg;
import net.minecraft.client.MinecraftClient;
import net.minecraft.client.gui.DrawContext;
import net.minecraft.client.gui.widget.EntryListWidget;
import org.spongepowered.asm.mixin.Final;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(EntryListWidget.class)
public abstract class EntryListWidgetMixin {
    @Shadow @Final protected MinecraftClient client;

    @Inject(method = "drawMenuListBackground", at = @At("HEAD"), cancellable = true)
    private void larp$cleanListBg(DrawContext context, CallbackInfo ci) {
        if (LarpConfig.isEnabled("CleanMenus") && this.client != null) {
            EntryListWidget<?> self = (EntryListWidget<?>) (Object) this;
            context.fill(self.getX(), self.getY(), self.getRight(), self.getBottom(), 0x580C0D12);
            ci.cancel();
        }
    }

    @Inject(method = "drawHeaderAndFooterSeparators", at = @At("HEAD"), cancellable = true)
    private void larp$cleanSeparators(DrawContext context, CallbackInfo ci) {
        if (LarpConfig.isEnabled("CleanMenus") && this.client != null) {
            EntryListWidget<?> self = (EntryListWidget<?>) (Object) this;
            int accent = (LarpConfig.theme.primary & 0x00FFFFFF) | 0x44000000;
            context.fill(self.getX(), self.getY(), self.getRight(), self.getY() + 1, accent);
            context.fill(self.getX(), self.getBottom() - 1, self.getRight(), self.getBottom(), accent);
            ci.cancel();
        }
    }

    @Inject(method = "drawSelectionHighlight", at = @At("HEAD"), cancellable = true)
    private void abyssal$modernSelection(DrawContext context, int y, int entryWidth, int entryHeight, int borderColor, int fillColor, CallbackInfo ci) {
        if (!LarpConfig.isEnabled("CleanMenus")) return;
        EntryListWidget<?> self = (EntryListWidget<?>) (Object) this;
        int left = self.getRowLeft() - 3;
        int right = left + entryWidth + 4;
        int accent = LarpConfig.theme.primary;
        WaveBg.drawRoundedCard(context, left, y - 2, right - left, entryHeight + 4, 0x771A1D26, (accent & 0x00FFFFFF) | 0x88000000);
        context.fill(left + 1, y, left + 3, y + entryHeight, accent);
        ci.cancel();
    }
}

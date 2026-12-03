package com.larpclient.mixin;

import com.larpclient.LarpClickGuiScreen;
import com.larpclient.LarpConfig;
import com.larpclient.LarpSplashScreen;
import com.larpclient.LarpTitleScreen;
import com.larpclient.WaveBg;
import net.minecraft.client.MinecraftClient;
import net.minecraft.client.gui.DrawContext;
import net.minecraft.client.gui.screen.Screen;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(Screen.class)
public abstract class ScreenMixin {
    @Shadow public int width;
    @Shadow public int height;
    @Shadow protected MinecraftClient client;

    @Inject(method = "renderPanoramaBackground", at = @At("HEAD"), cancellable = true)
    private void larp$customMenuBg(DrawContext context, float delta, CallbackInfo ci) {
        if (LarpConfig.isEnabled("CleanMenus")) {
            WaveBg.drawBackdrop(context, this.width, this.height, true);
            ci.cancel();
        }
    }

    @Inject(method = "renderDarkening(Lnet/minecraft/client/gui/DrawContext;)V", at = @At("HEAD"), cancellable = true)
    private void larp$softDarkening(DrawContext context, CallbackInfo ci) {
        if (LarpConfig.isEnabled("CleanMenus") && this.client != null && this.client.world == null) {
            context.fill(0, 0, this.width, this.height, 0x380A0B0F);
            ci.cancel();
        }
    }

    @Inject(method = "renderDarkening(Lnet/minecraft/client/gui/DrawContext;IIII)V", at = @At("HEAD"), cancellable = true)
    private void larp$softDarkeningRect(DrawContext context, int x, int y, int width, int height, CallbackInfo ci) {
        if (LarpConfig.isEnabled("CleanMenus") && this.client != null && this.client.world == null) {
            context.fill(x, y, x + width, y + height, 0x440A0B0F);
            ci.cancel();
        }
    }

    @Inject(method = "renderInGameBackground", at = @At("HEAD"), cancellable = true)
    private void larp$inGameDarkBg(DrawContext context, CallbackInfo ci) {
        if (LarpConfig.isEnabled("CleanMenus")) {
            context.fillGradient(0, 0, this.width, this.height, 0xAA0A0B0F, 0xCC0D0F14);
            ci.cancel();
        }
    }

    @Inject(method = "render", at = @At("TAIL"))
    private void abyssal$menuCornerBrand(DrawContext context, int mouseX, int mouseY, float delta, CallbackInfo ci) {
        if (!LarpConfig.isEnabled("CleanMenus")) return;
        Object self = this;
        if (self instanceof LarpSplashScreen || self instanceof LarpTitleScreen || self instanceof LarpClickGuiScreen) return;
        if (self instanceof net.minecraft.client.gui.screen.ingame.HandledScreen<?>) return;
        if (this.client != null && this.client.world == null) {
            WaveBg.drawStarEmblem(context, 18f, 16f, 6.5f, 1.3f, LarpConfig.theme.primary & 0xFFFFFF, 0.85f, 0f);
            context.drawTextWithShadow(this.client.textRenderer, "Abyssal", 29, 12, 0xAAFFFFFF);
        }
    }
}

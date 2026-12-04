package com.larpclient.mixin;

import com.larpclient.LarpConfig;
import com.larpclient.LarpSplashScreen;
import com.larpclient.LarpTitleScreen;
import net.minecraft.client.MinecraftClient;
import net.minecraft.client.gui.screen.Screen;
import net.minecraft.client.gui.screen.TitleScreen;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.ModifyVariable;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(MinecraftClient.class)
public class MinecraftClientMixin {
    @ModifyVariable(method = "setScreen", at = @At("HEAD"), argsOnly = true)
    private Screen larp$replaceTitleScreen(Screen screen) {
        if (screen instanceof TitleScreen) {
            if (LarpConfig.splashOnStartup && !LarpConfig.splashDismissed) {
                return new LarpSplashScreen();
            }
            return new LarpTitleScreen();
        }
        return screen;
    }

    /**
     * Safety net: some code paths (disconnect / world-join failure / other mods)
     * can end up showing the vanilla TitleScreen without going through setScreen.
     * If that happens, swap it for the Abyssal title screen on the next tick.
     */
    @Inject(method = "tick", at = @At("HEAD"))
    private void larp$enforceTitleScreen(CallbackInfo ci) {
        MinecraftClient self = (MinecraftClient) (Object) this;
        if (self.currentScreen instanceof TitleScreen && self.world == null) {
            self.setScreen(new LarpTitleScreen());
        }
    }
}

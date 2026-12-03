package com.larpclient.mixin;

import com.larpclient.LarpConfig;
import com.larpclient.LarpSplashScreen;
import com.larpclient.LarpTitleScreen;
import net.minecraft.client.MinecraftClient;
import net.minecraft.client.gui.screen.Screen;
import net.minecraft.client.gui.screen.TitleScreen;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.ModifyVariable;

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
}

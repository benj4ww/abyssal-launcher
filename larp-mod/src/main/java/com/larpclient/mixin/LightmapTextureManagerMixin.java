package com.larpclient.mixin;

import com.larpclient.LarpConfig;
import net.minecraft.client.render.LightmapTextureManager;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.ModifyArg;

@Mixin(LightmapTextureManager.class)
public class LightmapTextureManagerMixin {
    @ModifyArg(
            method = "update",
            at = @At(value = "INVOKE", target = "Lnet/minecraft/client/texture/NativeImage;setColor(III)V"),
            index = 2
    )
    private int larp$fullbright(int color) {
        return LarpConfig.isEnabled("Fullbright") ? 0xFFFFFFFF : color;
    }
}

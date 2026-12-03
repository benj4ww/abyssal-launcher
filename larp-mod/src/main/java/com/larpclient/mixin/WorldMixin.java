package com.larpclient.mixin;

import com.larpclient.LarpConfig;
import net.minecraft.client.world.ClientWorld;
import net.minecraft.world.World;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

@Mixin(World.class)
public class WorldMixin {
    @Inject(method = "getTimeOfDay", at = @At("RETURN"), cancellable = true)
    private void larp$timeChanger(CallbackInfoReturnable<Long> cir) {
        if ((Object) this instanceof ClientWorld && LarpConfig.timeMode != LarpConfig.TimeMode.OFF) {
            cir.setReturnValue(LarpConfig.timeMode.ticks);
        }
    }
}

package com.larpclient.mixin;

import com.larpclient.LarpClientMod;
import com.larpclient.LarpHud;
import net.minecraft.client.Mouse;
import org.lwjgl.glfw.GLFW;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.ModifyVariable;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(Mouse.class)
public class MouseMixin {
    @Inject(method = "onMouseButton", at = @At("HEAD"))
    private void larp$trackClicks(long window, int button, int action, int mods, CallbackInfo ci) {
        if (action == GLFW.GLFW_PRESS) {
            LarpHud.recordClick(button);
        }
    }

    @ModifyVariable(method = "updateMouse", at = @At("STORE"), ordinal = 2)
    private double larp$zoomSensitivity(double sensitivity) {
        return LarpClientMod.isZooming() ? sensitivity * 0.35 : sensitivity;
    }
}

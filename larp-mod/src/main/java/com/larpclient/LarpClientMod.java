package com.larpclient;

import net.fabricmc.api.ClientModInitializer;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.fabricmc.fabric.api.client.keybinding.v1.KeyBindingHelper;
import net.fabricmc.fabric.api.client.rendering.v1.HudRenderCallback;
import net.fabricmc.fabric.api.client.rendering.v1.WorldRenderEvents;
import net.fabricmc.fabric.api.event.player.AttackEntityCallback;
import net.minecraft.client.MinecraftClient;
import net.minecraft.client.option.KeyBinding;
import net.minecraft.client.util.InputUtil;
import net.minecraft.entity.LivingEntity;
import net.minecraft.util.ActionResult;
import org.lwjgl.glfw.GLFW;

public class LarpClientMod implements ClientModInitializer {
    public static KeyBinding guiKey;
    public static KeyBinding zoomKey;
    private static float currentZoomMult = 1.0f;
    private static long lastFovNs = System.nanoTime();
    private static boolean titleSet = false;

    public static boolean isZooming() {
        if (!LarpConfig.isEnabled("Zoom+")) return false;
        MinecraftClient mc = MinecraftClient.getInstance();
        if (mc.currentScreen != null || mc.getWindow() == null) return false;
        if (zoomKey == null) return false;
        if (zoomKey.isPressed()) return true;
        // Fallback direct GLFW check so conflicting mods cannot swallow the zoom key
        InputUtil.Key bound = KeyBindingHelper.getBoundKeyOf(zoomKey);
        return bound.getCategory() == InputUtil.Type.KEYSYM
                && bound.getCode() > 0
                && InputUtil.isKeyPressed(mc.getWindow().getHandle(), bound.getCode());
    }

    public static void tickZoomAnimation() {
        long now = System.nanoTime();
        float dt = Math.min(0.05f, (now - lastFovNs) / 1_000_000_000.0f);
        lastFovNs = now;
        float target = isZooming() ? LarpConfig.zoomFactor : 1.0f;
        float alpha = 1.0f - (float) Math.exp(-dt * 18.0f);
        currentZoomMult += (target - currentZoomMult) * alpha;
    }

    public static double applyZoomFov(double baseFov) {
        return baseFov * currentZoomMult;
    }

    @Override
    public void onInitializeClient() {
        LarpConfig.load();

        guiKey = KeyBindingHelper.registerKeyBinding(new KeyBinding(
                "ClickGUI",
                InputUtil.Type.KEYSYM,
                GLFW.GLFW_KEY_RIGHT_SHIFT,
                "Abyssal Client"
        ));
        zoomKey = KeyBindingHelper.registerKeyBinding(new KeyBinding(
                "Zoom+",
                InputUtil.Type.KEYSYM,
                GLFW.GLFW_KEY_C,
                "Abyssal Client"
        ));

        ClientTickEvents.END_CLIENT_TICK.register(client -> {
            if (!titleSet && client.getWindow() != null) {
                titleSet = true;
                client.getWindow().setTitle("Abyssal Client 1.21.1");
            }
            while (guiKey.wasPressed()) {
                if (client.currentScreen == null) {
                    client.setScreen(new LarpClickGuiScreen(null));
                }
            }
            LarpWorldFx.onClientTick(client);
        });

        AttackEntityCallback.EVENT.register((player, world, hand, entity, hitResult) -> {
            if (world.isClient) {
                LarpWorldFx.onHitEntity(entity);
                if (entity instanceof LivingEntity le) {
                    LarpHud.onAttackEntity(le);
                }
            }
            return ActionResult.PASS;
        });

        HudRenderCallback.EVENT.register(LarpHud::render);
        WorldRenderEvents.AFTER_TRANSLUCENT.register(LarpWorldFx::render);
    }
}

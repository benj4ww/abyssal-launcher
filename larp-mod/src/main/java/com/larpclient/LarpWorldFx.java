package com.larpclient;

import com.mojang.blaze3d.systems.RenderSystem;
import net.fabricmc.fabric.api.client.rendering.v1.WorldRenderContext;
import net.minecraft.client.MinecraftClient;
import net.minecraft.client.render.BufferBuilder;
import net.minecraft.client.render.BufferRenderer;
import net.minecraft.client.render.BuiltBuffer;
import net.minecraft.client.render.GameRenderer;
import net.minecraft.client.render.Tessellator;
import net.minecraft.client.render.VertexFormat;
import net.minecraft.client.render.VertexFormats;
import net.minecraft.entity.Entity;
import net.minecraft.util.hit.BlockHitResult;
import net.minecraft.util.math.BlockPos;
import net.minecraft.util.math.MathHelper;
import net.minecraft.util.math.Vec3d;
import org.joml.Matrix4f;
import org.joml.Vector4f;

import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Deque;
import java.util.List;
import java.util.Random;

/**
 * Zero-allocation, 2-pass sequential batched 3D Visual FX renderer (TRIANGLES then DEBUG_LINES).
 * WorldColor is handled at zero GPU fillrate via ClientWorldMixin + BackgroundRendererMixin.
 */
public final class LarpWorldFx {
    private record TrailPoint(Vec3d pos, long ms) {}
    private record RingFx(Vec3d pos, long startMs, long durationMs, float maxRadius) {}
    private record Spark(double x, double y, double z, double vx, double vy, double vz, long startMs, long lifeMs, boolean gold) {}
    public record HitMarkerWorld(double x, double y, double z, String text, long startMs, boolean gold) {}
    public record ProjectedMarker(float screenX, float screenY, String text, float alpha, boolean gold) {}

    private static final Deque<TrailPoint> TRAIL = new ArrayDeque<>();
    private static final List<RingFx> RINGS = new ArrayList<>();
    private static final List<Spark> SPARKS = new ArrayList<>();
    private static final List<Spark> AMBIENT = new ArrayList<>();
    private static final List<HitMarkerWorld> HIT_MARKERS = new ArrayList<>();
    public static volatile List<ProjectedMarker> PROJECTED_MARKERS = List.of();
    private static final Random RNG = new Random();
    private static boolean wasOnGround = true;

    private static final float[] CUBE_X = new float[8];
    private static final float[] CUBE_Y = new float[8];
    private static final float[] CUBE_Z = new float[8];
    private static final float[] ETH_X = new float[4];
    private static final float[] ETH_Z = new float[4];
    private static final Matrix4f SCRATCH_VP = new Matrix4f();
    private static final Vector4f SCRATCH_V4 = new Vector4f();
    private static final int[][] CUBE_EDGES = {
            {0, 1}, {1, 3}, {3, 2}, {2, 0},
            {4, 5}, {5, 7}, {7, 6}, {6, 4},
            {0, 4}, {1, 5}, {2, 6}, {3, 7}
    };
    private static final float[][] B_SEGS = {
            {-0.22f, -0.45f, -0.22f,  0.45f},
            {-0.10f,  0.45f, -0.10f,  0.58f},
            { 0.10f,  0.45f,  0.10f,  0.58f},
            {-0.10f, -0.45f, -0.10f, -0.58f},
            { 0.10f, -0.45f,  0.10f, -0.58f},
            {-0.22f,  0.45f,  0.18f,  0.45f},
            { 0.18f,  0.45f,  0.26f,  0.22f},
            { 0.26f,  0.22f,  0.16f,  0.02f},
            {-0.22f,  0.02f,  0.20f,  0.02f},
            { 0.20f,  0.02f,  0.30f, -0.22f},
            { 0.30f, -0.22f,  0.20f, -0.45f},
            { 0.20f, -0.45f, -0.22f, -0.45f},
    };

    public static void onClientTick(MinecraftClient mc) {
        if (mc.player == null || mc.world == null) {
            TRAIL.clear();
            RINGS.clear();
            SPARKS.clear();
            AMBIENT.clear();
            HIT_MARKERS.clear();
            PROJECTED_MARKERS = List.of();
            return;
        }
        long now = System.currentTimeMillis();

        if (LarpConfig.isEnabled("PlayerTrail")) {
            Vec3d p = mc.player.getPos().add(0, 0.2, 0);
            if (TRAIL.isEmpty() || TRAIL.peekLast().pos().squaredDistanceTo(p) > 0.014) {
                TRAIL.addLast(new TrailPoint(p, now));
            }
            while (!TRAIL.isEmpty() && now - TRAIL.peekFirst().ms() > 780L) {
                TRAIL.removeFirst();
            }
        } else {
            TRAIL.clear();
        }

        boolean onGround = mc.player.isOnGround();
        if (LarpConfig.isEnabled("JumpFX") && wasOnGround && !onGround && mc.player.getVelocity().y > 0.2) {
            RINGS.add(new RingFx(mc.player.getPos().add(0, 0.04, 0), now, 680L, 1.55f));
        }
        wasOnGround = onGround;

        if (LarpConfig.isEnabled("AmbientParticles") && AMBIENT.size() < 36) {
            Vec3d base = mc.player.getPos();
            for (int i = 0; i < 2; i++) {
                double rx = base.x + (RNG.nextDouble() - 0.5) * 18.0;
                double ry = base.y + RNG.nextDouble() * 7.0;
                double rz = base.z + (RNG.nextDouble() - 0.5) * 18.0;
                AMBIENT.add(new Spark(rx, ry, rz,
                        (RNG.nextDouble() - 0.5) * 0.015,
                        0.008 + RNG.nextDouble() * 0.015,
                        (RNG.nextDouble() - 0.5) * 0.015,
                        now, 2400L + RNG.nextInt(1400),
                        LarpConfig.isEnabled("CryptoCoins") && RNG.nextFloat() > 0.65f));
            }
        }
        AMBIENT.removeIf(s -> now - s.startMs() > s.lifeMs());
        SPARKS.removeIf(s -> now - s.startMs() > s.lifeMs());
        RINGS.removeIf(r -> now - r.startMs() > r.durationMs());
        HIT_MARKERS.removeIf(m -> now - m.startMs() > 950L);
    }

    public static void onHitEntity(Entity target) {
        long now = System.currentTimeMillis();
        Vec3d center = target.getPos().add(0, target.getHeight() * 0.55, 0);
        if (LarpConfig.isEnabled("HitFX")) {
            RINGS.add(new RingFx(target.getPos().add(0, 0.12, 0), now, 540L, 1.85f));
            boolean crypto = LarpConfig.isEnabled("CryptoCoins") || LarpConfig.isEnabled("BitcoinAura");
            for (int i = 0; i < 16; i++) {
                SPARKS.add(new Spark(
                        center.x, center.y, center.z,
                        (RNG.nextDouble() - 0.5) * 0.18,
                        RNG.nextDouble() * 0.16,
                        (RNG.nextDouble() - 0.5) * 0.18,
                        now, 580L,
                        crypto && (i % 2 == 0)
                ));
            }
        }
        if (LarpConfig.isEnabled("DamageMarkers")) {
            String tag = LarpConfig.isEnabled("CryptoCoins") ? "+1 BTC" : "HIT";
            HIT_MARKERS.add(new HitMarkerWorld(
                    center.x + (RNG.nextDouble() - 0.5) * 0.4,
                    center.y + 0.35,
                    center.z + (RNG.nextDouble() - 0.5) * 0.4,
                    tag,
                    now,
                    LarpConfig.isEnabled("CryptoCoins")
            ));
        }
    }

    public static void render(WorldRenderContext ctx) {
        MinecraftClient mc = MinecraftClient.getInstance();
        if (mc.player == null || mc.world == null) return;

        Vec3d cam = ctx.camera().getPos();
        Matrix4f mat = ctx.matrixStack().peek().getPositionMatrix();
        long now = System.currentTimeMillis();
        float t = WaveBg.elapsed();
        float tickDelta = ctx.tickCounter().getTickDelta(false);

        int col = LarpConfig.theme.primary;
        float r = ((col >> 16) & 0xFF) / 255f;
        float g = ((col >> 8) & 0xFF) / 255f;
        float b = (col & 0xFF) / 255f;

        if (LarpConfig.isEnabled("DamageMarkers") && !HIT_MARKERS.isEmpty()) {
            SCRATCH_VP.set(RenderSystem.getProjectionMatrix()).mul(mat);
            int sw = mc.getWindow().getScaledWidth();
            int sh = mc.getWindow().getScaledHeight();
            List<ProjectedMarker> out = new ArrayList<>(HIT_MARKERS.size());
            for (HitMarkerWorld hm : HIT_MARKERS) {
                float p = (now - hm.startMs()) / 950f;
                SCRATCH_V4.set(
                        (float) (hm.x() - cam.x),
                        (float) (hm.y() + p * 0.85 - cam.y),
                        (float) (hm.z() - cam.z),
                        1.0f
                ).mul(SCRATCH_VP);
                if (SCRATCH_V4.w > 0.05f) {
                    float sx = (SCRATCH_V4.x / SCRATCH_V4.w * 0.5f + 0.5f) * sw;
                    float sy = (0.5f - SCRATCH_V4.y / SCRATCH_V4.w * 0.5f) * sh;
                    out.add(new ProjectedMarker(sx, sy, hm.text(), 1.0f - p, hm.gold()));
                }
            }
            PROJECTED_MARKERS = out;
        } else if (!PROJECTED_MARKERS.isEmpty()) {
            PROJECTED_MARKERS = List.of();
        }

        boolean thirdPerson = !mc.options.getPerspective().isFirstPerson();
        double px = 0, py = 0, pz = 0;
        if (thirdPerson) {
            px = MathHelper.lerp(tickDelta, mc.player.prevX, mc.player.getX()) - cam.x;
            py = MathHelper.lerp(tickDelta, mc.player.prevY, mc.player.getY()) - cam.y;
            pz = MathHelper.lerp(tickDelta, mc.player.prevZ, mc.player.getZ()) - cam.z;
        }

        BlockPos targetBlock = null;
        if (LarpConfig.isEnabled("BlockOverlay") && mc.crosshairTarget instanceof BlockHitResult bhr) {
            BlockPos bp = bhr.getBlockPos();
            if (!mc.world.getBlockState(bp).isAir()) {
                targetBlock = bp;
            }
        }

        RenderSystem.enableBlend();
        RenderSystem.defaultBlendFunc();
        RenderSystem.enableDepthTest();
        RenderSystem.depthMask(false);
        RenderSystem.disableCull();
        RenderSystem.setShader(GameRenderer::getPositionColorProgram);

        // =====================================================================
        // PASS 1: ALL TRIANGLES IN ONE DRAW CALL
        // =====================================================================
        BufferBuilder tris = Tessellator.getInstance().begin(VertexFormat.DrawMode.TRIANGLES, VertexFormats.POSITION_COLOR);
        if (LarpConfig.isEnabled("CryptoCoins")) {
            for (int i = 0; i < 8; i++) {
                double angle = i * (Math.PI * 2.0 / 8.0) - t * 0.045;
                double dist = 28.0 + (i % 2) * 12.0;
                float cx = (float) (Math.cos(angle) * dist);
                float cy = 12.0f + (i % 3) * 5.0f + (float) Math.sin(t * 1.1 + i * 1.3) * 1.6f;
                float cz = (float) (Math.sin(angle) * dist);
                if (i % 2 == 0) {
                    emitBitcoinDiscTris(tris, mat, cx, cy, cz, 2.2f, t * 1.3f + i);
                } else {
                    emitEthCrystalTris(tris, mat, cx, cy, cz, 1.9f, t * 1.1f + i, 0.25f, 0.75f, 1.0f);
                }
            }
        }
        if (thirdPerson) {
            if (LarpConfig.isEnabled("ChinaHat")) {
                emitChinaHatTris(tris, mat, (float) px, (float) (py + mc.player.getHeight() + 0.14), (float) pz, 0.56f, 0.30f, r, g, b);
            }
            if (LarpConfig.isEnabled("BitcoinAura")) {
                for (int i = 0; i < 3; i++) {
                    float a = t * 2.4f + i * (float) (Math.PI * 2.0 / 3.0);
                    float ox = (float) px + (float) Math.cos(a) * 0.95f;
                    float oy = (float) py + 1.0f + (float) Math.sin(t * 3.0f + i) * 0.18f;
                    float oz = (float) pz + (float) Math.sin(a) * 0.95f;
                    emitBitcoinDiscTris(tris, mat, ox, oy, oz, 0.24f, t * 3.2f + i);
                }
            }
            if (LarpConfig.isEnabled("PlayerTrail") && TRAIL.size() >= 2) {
                int total = TRAIL.size();
                int idx = 0;
                float prevX = 0, prevY = 0, prevZ = 0, prevA = 0;
                for (TrailPoint tp : TRAIL) {
                    float frac = (float) idx / Math.max(1, total - 1);
                    float x = (float) (tp.pos().x - cam.x);
                    float y = (float) (tp.pos().y - cam.y);
                    float z = (float) (tp.pos().z - cam.z);
                    float aBot = frac * 0.65f;
                    if (idx > 0) {
                        float prevTopA = prevA * 0.08f;
                        float curTopA = aBot * 0.08f;
                        tris.vertex(mat, prevX, prevY, prevZ).color(r, g, b, prevA);
                        tris.vertex(mat, prevX, prevY + 0.65f, prevZ).color(r, g, b, prevTopA);
                        tris.vertex(mat, x, y + 0.65f, z).color(r, g, b, curTopA);

                        tris.vertex(mat, prevX, prevY, prevZ).color(r, g, b, prevA);
                        tris.vertex(mat, x, y + 0.65f, z).color(r, g, b, curTopA);
                        tris.vertex(mat, x, y, z).color(r, g, b, aBot);
                    }
                    prevX = x; prevY = y; prevZ = z; prevA = aBot;
                    idx++;
                }
            }
        }
        if (!RINGS.isEmpty()) {
            final int segs = 24;
            for (RingFx rf : RINGS) {
                float p = Math.min(1f, (float) (now - rf.startMs()) / rf.durationMs());
                float outerR = 0.25f + p * rf.maxRadius();
                float innerR = Math.max(0.05f, outerR - 0.22f);
                float a = (1f - p) * 0.75f;
                float rx = (float) (rf.pos().x - cam.x);
                float ry = (float) (rf.pos().y - cam.y);
                float rz = (float) (rf.pos().z - cam.z);
                for (int i = 0; i < segs; i++) {
                    double a0 = i * (Math.PI * 2.0 / segs);
                    double a1 = (i + 1) * (Math.PI * 2.0 / segs);
                    float c0 = (float) Math.cos(a0), s0 = (float) Math.sin(a0);
                    float c1 = (float) Math.cos(a1), s1 = (float) Math.sin(a1);

                    tris.vertex(mat, rx + c0 * innerR, ry, rz + s0 * innerR).color(r, g, b, 0f);
                    tris.vertex(mat, rx + c0 * outerR, ry, rz + s0 * outerR).color(r, g, b, a);
                    tris.vertex(mat, rx + c1 * outerR, ry, rz + s1 * outerR).color(r, g, b, a);

                    tris.vertex(mat, rx + c0 * innerR, ry, rz + s0 * innerR).color(r, g, b, 0f);
                    tris.vertex(mat, rx + c1 * outerR, ry, rz + s1 * outerR).color(r, g, b, a);
                    tris.vertex(mat, rx + c1 * innerR, ry, rz + s1 * innerR).color(r, g, b, 0f);
                }
            }
        }
        if (targetBlock != null) {
            float x0 = (float) (targetBlock.getX() - cam.x) - 0.003f;
            float y0 = (float) (targetBlock.getY() - cam.y) - 0.003f;
            float z0 = (float) (targetBlock.getZ() - cam.z) - 0.003f;
            emitBoxFacesAsTris(tris, mat, x0, y0, z0, x0 + 1.006f, y0 + 1.006f, z0 + 1.006f, r, g, b, 0.14f);
        }
        BuiltBuffer builtTris = tris.endNullable();
        if (builtTris != null) {
            BufferRenderer.drawWithGlobalProgram(builtTris);
        }

        // =====================================================================
        // PASS 2: ALL DEBUG_LINES IN ONE DRAW CALL (after Pass 1 finishes!)
        // =====================================================================
        BufferBuilder lines = Tessellator.getInstance().begin(VertexFormat.DrawMode.DEBUG_LINES, VertexFormats.POSITION_COLOR);
        if (LarpConfig.isEnabled("SkyCubes")) {
            for (int i = 0; i < 10; i++) {
                double angle = i * (Math.PI * 2.0 / 10.0) + t * 0.03;
                double dist = 46.0 + (i % 3) * 14.0;
                float cx = (float) (Math.cos(angle) * dist);
                float cy = 24.0f + (i % 4) * 7.0f + (float) Math.sin(t * 0.8 + i) * 2.2f;
                float cz = (float) (Math.sin(angle) * dist);
                float size = 2.5f + (i % 3) * 1.1f;
                emitRotatedWireCube(lines, mat, cx, cy, cz, size, t * 0.55f + i, t * 0.35f + i * 0.7f, r, g, b, 0.65f);
            }
        }
        if (LarpConfig.isEnabled("CryptoCoins")) {
            for (int i = 0; i < 8; i++) {
                double angle = i * (Math.PI * 2.0 / 8.0) - t * 0.045;
                double dist = 28.0 + (i % 2) * 12.0;
                float cx = (float) (Math.cos(angle) * dist);
                float cy = 12.0f + (i % 3) * 5.0f + (float) Math.sin(t * 1.1 + i * 1.3) * 1.6f;
                float cz = (float) (Math.sin(angle) * dist);
                if (i % 2 == 0) {
                    emitBitcoinLines(lines, mat, cx, cy, cz, 2.2f, t * 1.3f + i);
                } else {
                    emitEthCrystalLines(lines, mat, cx, cy, cz, 1.9f, t * 1.1f + i);
                }
            }
        }
        if (thirdPerson) {
            if (LarpConfig.isEnabled("ChinaHat")) {
                emitChinaHatLines(lines, mat, (float) px, (float) (py + mc.player.getHeight() + 0.14), (float) pz, 0.56f, r, g, b);
            }
            if (LarpConfig.isEnabled("BitcoinAura")) {
                for (int i = 0; i < 3; i++) {
                    float a = t * 2.4f + i * (float) (Math.PI * 2.0 / 3.0);
                    float ox = (float) px + (float) Math.cos(a) * 0.95f;
                    float oy = (float) py + 1.0f + (float) Math.sin(t * 3.0f + i) * 0.18f;
                    float oz = (float) pz + (float) Math.sin(a) * 0.95f;
                    emitBitcoinLines(lines, mat, ox, oy, oz, 0.24f, t * 3.2f + i);
                }
            }
        }
        if (!AMBIENT.isEmpty() || !SPARKS.isEmpty()) {
            emitSparks(lines, mat, cam, AMBIENT, now, 0.06f, r, g, b, 0.6f);
            emitSparks(lines, mat, cam, SPARKS, now, 0.09f, r, g, b, 0.95f);
        }
        if (targetBlock != null) {
            float x0 = (float) (targetBlock.getX() - cam.x) - 0.003f;
            float y0 = (float) (targetBlock.getY() - cam.y) - 0.003f;
            float z0 = (float) (targetBlock.getZ() - cam.z) - 0.003f;
            emitBoxEdges(lines, mat, x0, y0, z0, x0 + 1.006f, y0 + 1.006f, z0 + 1.006f, r, g, b, 0.85f);
        }
        BuiltBuffer builtLines = lines.endNullable();
        if (builtLines != null) {
            BufferRenderer.drawWithGlobalProgram(builtLines);
        }

        RenderSystem.depthMask(true);
        RenderSystem.enableCull();
        RenderSystem.disableBlend();
    }

    private static void emitBitcoinDiscTris(BufferBuilder tris, Matrix4f mat, float cx, float cy, float cz, float rad, float rotY) {
        float cos = (float) Math.cos(rotY);
        float sin = (float) Math.sin(rotY);
        final int segs = 12;
        for (int i = 0; i < segs; i++) {
            double a0 = i * (Math.PI * 2.0 / segs);
            double a1 = (i + 1) * (Math.PI * 2.0 / segs);
            float x0 = (float) Math.cos(a0) * rad, y0 = (float) Math.sin(a0) * rad;
            float x1 = (float) Math.cos(a1) * rad, y1 = (float) Math.sin(a1) * rad;
            tris.vertex(mat, cx, cy, cz).color(0.97f, 0.58f, 0.10f, 0.55f);
            tris.vertex(mat, cx + x0 * cos, cy + y0, cz + x0 * sin).color(1.0f, 0.78f, 0.22f, 0.40f);
            tris.vertex(mat, cx + x1 * cos, cy + y1, cz + x1 * sin).color(1.0f, 0.78f, 0.22f, 0.40f);
        }
    }

    private static void emitBitcoinLines(BufferBuilder lines, Matrix4f mat, float cx, float cy, float cz, float rad, float rotY) {
        float cos = (float) Math.cos(rotY);
        float sin = (float) Math.sin(rotY);
        final int segs = 12;
        for (int i = 0; i < segs; i++) {
            double a0 = i * (Math.PI * 2.0 / segs);
            double a1 = (i + 1) * (Math.PI * 2.0 / segs);
            float x0 = (float) Math.cos(a0) * rad, y0 = (float) Math.sin(a0) * rad;
            float x1 = (float) Math.cos(a1) * rad, y1 = (float) Math.sin(a1) * rad;
            lines.vertex(mat, cx + x0 * cos, cy + y0, cz + x0 * sin).color(1.0f, 0.85f, 0.30f, 0.95f);
            lines.vertex(mat, cx + x1 * cos, cy + y1, cz + x1 * sin).color(1.0f, 0.85f, 0.30f, 0.95f);
        }
        for (float[] s : B_SEGS) {
            float x0 = s[0] * rad, y0 = s[1] * rad;
            float x1 = s[2] * rad, y1 = s[3] * rad;
            lines.vertex(mat, cx + x0 * cos, cy + y0, cz + x0 * sin).color(1.0f, 0.98f, 0.85f, 0.98f);
            lines.vertex(mat, cx + x1 * cos, cy + y1, cz + x1 * sin).color(1.0f, 0.98f, 0.85f, 0.98f);
        }
    }

    private static void emitEthCrystalTris(BufferBuilder tris, Matrix4f mat, float cx, float cy, float cz, float size, float rotY, float r, float g, float b) {
        float cos = (float) Math.cos(rotY);
        float sin = (float) Math.sin(rotY);
        float w = size * 0.58f;
        float h = size * 1.15f;
        ETH_X[0] =  w * cos; ETH_Z[0] =  w * sin;
        ETH_X[1] = -w * sin; ETH_Z[1] =  w * cos;
        ETH_X[2] = -w * cos; ETH_Z[2] = -w * sin;
        ETH_X[3] =  w * sin; ETH_Z[3] = -w * cos;

        for (int i = 0; i < 4; i++) {
            int n = (i + 1) & 3;
            float ax = ETH_X[i], az = ETH_Z[i];
            float nx = ETH_X[n], nz = ETH_Z[n];
            tris.vertex(mat, cx, cy + h, cz).color(r, g, b, 0.55f);
            tris.vertex(mat, cx + ax, cy, cz + az).color(r * 0.7f, g * 0.8f, b, 0.30f);
            tris.vertex(mat, cx + nx, cy, cz + nz).color(r * 0.7f, g * 0.8f, b, 0.30f);

            tris.vertex(mat, cx, cy - h, cz).color(r * 0.6f, g * 0.7f, b, 0.50f);
            tris.vertex(mat, cx + nx, cy, cz + nz).color(r * 0.7f, g * 0.8f, b, 0.30f);
            tris.vertex(mat, cx + ax, cy, cz + az).color(r * 0.7f, g * 0.8f, b, 0.30f);
        }
    }

    private static void emitEthCrystalLines(BufferBuilder lines, Matrix4f mat, float cx, float cy, float cz, float size, float rotY) {
        float cos = (float) Math.cos(rotY);
        float sin = (float) Math.sin(rotY);
        float w = size * 0.58f;
        float h = size * 1.15f;
        ETH_X[0] =  w * cos; ETH_Z[0] =  w * sin;
        ETH_X[1] = -w * sin; ETH_Z[1] =  w * cos;
        ETH_X[2] = -w * cos; ETH_Z[2] = -w * sin;
        ETH_X[3] =  w * sin; ETH_Z[3] = -w * cos;

        for (int i = 0; i < 4; i++) {
            int n = (i + 1) & 3;
            float ax = ETH_X[i], az = ETH_Z[i];
            float nx = ETH_X[n], nz = ETH_Z[n];
            lines.vertex(mat, cx, cy + h, cz).color(0.75f, 0.95f, 1.0f, 0.95f);
            lines.vertex(mat, cx + ax, cy, cz + az).color(0.75f, 0.95f, 1.0f, 0.95f);
            lines.vertex(mat, cx, cy - h, cz).color(0.75f, 0.95f, 1.0f, 0.95f);
            lines.vertex(mat, cx + ax, cy, cz + az).color(0.75f, 0.95f, 1.0f, 0.95f);
            lines.vertex(mat, cx + ax, cy, cz + az).color(0.75f, 0.95f, 1.0f, 0.95f);
            lines.vertex(mat, cx + nx, cy, cz + nz).color(0.75f, 0.95f, 1.0f, 0.95f);
        }
    }

    private static void emitChinaHatTris(BufferBuilder tris, Matrix4f mat, float cx, float cy, float cz, float rad, float height, float r, float g, float b) {
        final int segs = 20;
        for (int i = 0; i < segs; i++) {
            double a0 = i * (Math.PI * 2.0 / segs);
            double a1 = (i + 1) * (Math.PI * 2.0 / segs);
            float x0 = cx + (float) Math.cos(a0) * rad, z0 = cz + (float) Math.sin(a0) * rad;
            float x1 = cx + (float) Math.cos(a1) * rad, z1 = cz + (float) Math.sin(a1) * rad;
            tris.vertex(mat, cx, cy + height, cz).color(r, g, b, 0.65f);
            tris.vertex(mat, x0, cy, z0).color(r, g, b, 0.22f);
            tris.vertex(mat, x1, cy, z1).color(r, g, b, 0.22f);
        }
    }

    private static void emitChinaHatLines(BufferBuilder lines, Matrix4f mat, float cx, float cy, float cz, float rad, float r, float g, float b) {
        final int segs = 20;
        for (int i = 0; i < segs; i++) {
            double a0 = i * (Math.PI * 2.0 / segs);
            double a1 = (i + 1) * (Math.PI * 2.0 / segs);
            float x0 = cx + (float) Math.cos(a0) * rad, z0 = cz + (float) Math.sin(a0) * rad;
            float x1 = cx + (float) Math.cos(a1) * rad, z1 = cz + (float) Math.sin(a1) * rad;
            lines.vertex(mat, x0, cy, z0).color(r, g, b, 0.92f);
            lines.vertex(mat, x1, cy, z1).color(r, g, b, 0.92f);
        }
    }

    private static void emitSparks(BufferBuilder buf, Matrix4f mat, Vec3d cam, List<Spark> list, long now, float size, float r, float g, float b, float maxAlpha) {
        for (Spark s : list) {
            float age = (now - s.startMs()) / (float) s.lifeMs();
            float a = (1f - age) * maxAlpha;
            float ticks = (now - s.startMs()) * 0.02f;
            float px = (float) (s.x + s.vx * ticks - cam.x);
            float py = (float) (s.y + s.vy * ticks - cam.y);
            float pz = (float) (s.z + s.vz * ticks - cam.z);

            float cr = s.gold() ? 1.0f : r;
            float cg = s.gold() ? 0.72f : g;
            float cb = s.gold() ? 0.15f : b;

            buf.vertex(mat, px - size, py, pz).color(cr, cg, cb, a);
            buf.vertex(mat, px + size, py, pz).color(cr, cg, cb, a);
            buf.vertex(mat, px, py - size, pz).color(cr, cg, cb, a);
            buf.vertex(mat, px, py + size, pz).color(cr, cg, cb, a);
            buf.vertex(mat, px, py, pz - size).color(cr, cg, cb, a);
            buf.vertex(mat, px, py, pz + size).color(cr, cg, cb, a);
        }
    }

    private static void emitRotatedWireCube(BufferBuilder buf, Matrix4f mat, float cx, float cy, float cz, float half, float rotY, float rotX, float r, float g, float b, float a) {
        float cy1 = (float) Math.cos(rotY), sy1 = (float) Math.sin(rotY);
        float cx1 = (float) Math.cos(rotX), sx1 = (float) Math.sin(rotX);

        for (int i = 0; i < 8; i++) {
            float x = ((i & 1) == 0 ? -half : half);
            float y = ((i & 2) == 0 ? -half : half);
            float z = ((i & 4) == 0 ? -half : half);
            float y2 = y * cx1 - z * sx1;
            float z2 = y * sx1 + z * cx1;
            CUBE_X[i] = cx + x * cy1 + z2 * sy1;
            CUBE_Y[i] = cy + y2;
            CUBE_Z[i] = cz - x * sy1 + z2 * cy1;
        }
        for (int[] e : CUBE_EDGES) {
            buf.vertex(mat, CUBE_X[e[0]], CUBE_Y[e[0]], CUBE_Z[e[0]]).color(r, g, b, a);
            buf.vertex(mat, CUBE_X[e[1]], CUBE_Y[e[1]], CUBE_Z[e[1]]).color(r, g, b, a);
        }
    }

    private static void emitBoxEdges(BufferBuilder buf, Matrix4f mat, float x0, float y0, float z0, float x1, float y1, float z1, float r, float g, float b, float a) {
        CUBE_X[0] = x0; CUBE_Y[0] = y0; CUBE_Z[0] = z0;
        CUBE_X[1] = x1; CUBE_Y[1] = y0; CUBE_Z[1] = z0;
        CUBE_X[2] = x1; CUBE_Y[2] = y0; CUBE_Z[2] = z1;
        CUBE_X[3] = x0; CUBE_Y[3] = y0; CUBE_Z[3] = z1;
        CUBE_X[4] = x0; CUBE_Y[4] = y1; CUBE_Z[4] = z0;
        CUBE_X[5] = x1; CUBE_Y[5] = y1; CUBE_Z[5] = z0;
        CUBE_X[6] = x1; CUBE_Y[6] = y1; CUBE_Z[6] = z1;
        CUBE_X[7] = x0; CUBE_Y[7] = y1; CUBE_Z[7] = z1;
        for (int[] e : CUBE_EDGES) {
            buf.vertex(mat, CUBE_X[e[0]], CUBE_Y[e[0]], CUBE_Z[e[0]]).color(r, g, b, a);
            buf.vertex(mat, CUBE_X[e[1]], CUBE_Y[e[1]], CUBE_Z[e[1]]).color(r, g, b, a);
        }
    }

    private static void emitQuadAsTris(BufferBuilder buf, Matrix4f mat, float x0, float y0, float z0, float x1, float y1, float z1, float x2, float y2, float z2, float x3, float y3, float z3, float r, float g, float b, float a) {
        buf.vertex(mat, x0, y0, z0).color(r, g, b, a);
        buf.vertex(mat, x1, y1, z1).color(r, g, b, a);
        buf.vertex(mat, x2, y2, z2).color(r, g, b, a);

        buf.vertex(mat, x0, y0, z0).color(r, g, b, a);
        buf.vertex(mat, x2, y2, z2).color(r, g, b, a);
        buf.vertex(mat, x3, y3, z3).color(r, g, b, a);
    }

    private static void emitBoxFacesAsTris(BufferBuilder buf, Matrix4f mat, float x0, float y0, float z0, float x1, float y1, float z1, float r, float g, float b, float a) {
        emitQuadAsTris(buf, mat, x0, y0, z0, x1, y0, z0, x1, y0, z1, x0, y0, z1, r, g, b, a);
        emitQuadAsTris(buf, mat, x0, y1, z0, x0, y1, z1, x1, y1, z1, x1, y1, z0, r, g, b, a);
        emitQuadAsTris(buf, mat, x0, y0, z0, x0, y1, z0, x1, y1, z0, x1, y0, z0, r, g, b, a);
        emitQuadAsTris(buf, mat, x0, y0, z1, x1, y0, z1, x1, y1, z1, x0, y1, z1, r, g, b, a);
        emitQuadAsTris(buf, mat, x0, y0, z0, x0, y0, z1, x0, y1, z1, x0, y1, z0, r, g, b, a);
        emitQuadAsTris(buf, mat, x1, y0, z0, x1, y1, z0, x1, y1, z1, x1, y0, z1, r, g, b, a);
    }
}

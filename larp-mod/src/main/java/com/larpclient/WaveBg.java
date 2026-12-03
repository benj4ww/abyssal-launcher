package com.larpclient;

import com.mojang.blaze3d.systems.RenderSystem;
import net.minecraft.client.gui.DrawContext;
import net.minecraft.client.render.BufferBuilder;
import net.minecraft.client.render.BufferRenderer;
import net.minecraft.client.render.BuiltBuffer;
import net.minecraft.client.render.GameRenderer;
import net.minecraft.client.render.Tessellator;
import net.minecraft.client.render.VertexFormat;
import net.minecraft.client.render.VertexFormats;
import org.joml.Matrix4f;

/**
 * Batched 3-draw-call monochrome wave & star backdrop renderer (zero per-frame heap allocations).
 */
public final class WaveBg {
    private static final long START_MS = System.currentTimeMillis();
    private static final float[] TRI_X = new float[3];
    private static final float[] TRI_Y = new float[3];

    public static float elapsed() {
        return (System.currentTimeMillis() - START_MS) / 1000.0f;
    }

    public static void drawBackdrop(DrawContext ctx, int w, int h, boolean waves) {
        ctx.fillGradient(0, 0, w, h, 0xFF0E0F13, 0xFF15171D);
        if (!waves) return;

        float t = elapsed();
        Matrix4f mat = ctx.getMatrices().peek().getPositionMatrix();
        RenderSystem.enableBlend();
        RenderSystem.defaultBlendFunc();
        RenderSystem.disableCull();
        RenderSystem.setShader(GameRenderer::getPositionColorProgram);

        final int bands = 6;
        final int steps = 22;

        // Pass 1: Batched TRIANGLES for all 12 wave ribbons
        BufferBuilder tris = Tessellator.getInstance().begin(VertexFormat.DrawMode.TRIANGLES, VertexFormats.POSITION_COLOR);
        for (int side = 0; side < 2; side++) {
            float wallX = side == 0 ? 0f : (float) w;
            for (int b = 0; b < bands; b++) {
                float depth = (float) (bands - b) / bands;
                float a = (24 + b * 8) / 255f;
                float aEdge = a * 0.55f;
                int gray = 22 + b * 4;
                float r = gray / 255f;
                float g = (gray + 2) / 255f;
                float bl = (gray + 5) / 255f;

                float prevY = 0f;
                float prevEdge = 0f;
                for (int i = 0; i <= steps; i++) {
                    float fy = (float) i / steps;
                    float y = fy * h;
                    float wave = (float) (Math.sin(fy * 4.5 + t * 0.45 + b * 0.65 + side * 2.0) * 26.0
                            + Math.cos(fy * 2.2 - t * 0.3 + b) * 14.0);
                    float offset = (w * 0.25f) * depth + wave;
                    float px = side == 0 ? Math.max(4f, offset) : Math.min(w - 4f, w - offset);

                    if (i > 0) {
                        tris.vertex(mat, wallX, prevY, 0).color(r, g, bl, a);
                        tris.vertex(mat, prevEdge, prevY, 0).color(r, g, bl, aEdge);
                        tris.vertex(mat, px, y, 0).color(r, g, bl, aEdge);

                        tris.vertex(mat, wallX, prevY, 0).color(r, g, bl, a);
                        tris.vertex(mat, px, y, 0).color(r, g, bl, aEdge);
                        tris.vertex(mat, wallX, y, 0).color(r, g, bl, a);
                    }
                    prevY = y;
                    prevEdge = px;
                }
            }
        }
        BuiltBuffer builtTris = tris.endNullable();
        if (builtTris != null) {
            BufferRenderer.drawWithGlobalProgram(builtTris);
        }

        // Pass 2: Batched DEBUG_LINES for all 12 rim highlights (must follow draw of Pass 1)
        BufferBuilder lines = Tessellator.getInstance().begin(VertexFormat.DrawMode.DEBUG_LINES, VertexFormats.POSITION_COLOR);
        for (int side = 0; side < 2; side++) {
            for (int b = 0; b < bands; b++) {
                float depth = (float) (bands - b) / bands;
                float rimA = 0.045f + b * 0.01f;
                float prevY = 0f;
                float prevEdge = 0f;
                for (int i = 0; i <= steps; i++) {
                    float fy = (float) i / steps;
                    float y = fy * h;
                    float wave = (float) (Math.sin(fy * 4.5 + t * 0.45 + b * 0.65 + side * 2.0) * 26.0
                            + Math.cos(fy * 2.2 - t * 0.3 + b) * 14.0);
                    float offset = (w * 0.25f) * depth + wave;
                    float px = side == 0 ? Math.max(4f, offset) : Math.min(w - 4f, w - offset);
                    if (i > 0) {
                        lines.vertex(mat, prevEdge, prevY, 0).color(1f, 1f, 1f, rimA);
                        lines.vertex(mat, px, y, 0).color(1f, 1f, 1f, rimA);
                    }
                    prevY = y;
                    prevEdge = px;
                }
            }
        }
        BuiltBuffer builtLines = lines.endNullable();
        if (builtLines != null) {
            BufferRenderer.drawWithGlobalProgram(builtLines);
        }

        // Pass 3: Batched QUADS for all 12 drifting geometric stars
        BufferBuilder quads = Tessellator.getInstance().begin(VertexFormat.DrawMode.QUADS, VertexFormats.POSITION_COLOR);
        for (int i = 0; i < 12; i++) {
            float seed = i * 17.3f;
            boolean right = (i % 2 == 1);
            float baseX = right ? w * (0.77f + (i % 4) * 0.055f) : w * (0.04f + (i % 4) * 0.055f);
            float y = ((seed * 41.0f + t * (8.0f + (i % 3) * 4.0f)) % (h + 40)) - 20;
            float pulse = 0.08f + 0.07f * (float) Math.sin(t * 1.4f + seed);
            emitStarQuads(quads, mat, baseX, y, 6.0f + (i % 3) * 2.0f, 1.0f, 1f, 1f, 1f, pulse, t * 0.3f + seed);
        }
        BuiltBuffer builtQuads = quads.endNullable();
        if (builtQuads != null) {
            BufferRenderer.drawWithGlobalProgram(builtQuads);
        }

        RenderSystem.enableCull();
        RenderSystem.disableBlend();
    }

    public static void drawStarEmblem(DrawContext ctx, float cx, float cy, float radius, float thickness, int rgb, float alpha, float rotOffset) {
        if (alpha <= 0.005f) return;
        Matrix4f mat = ctx.getMatrices().peek().getPositionMatrix();
        RenderSystem.enableBlend();
        RenderSystem.defaultBlendFunc();
        RenderSystem.disableCull();
        RenderSystem.setShader(GameRenderer::getPositionColorProgram);

        float r = ((rgb >> 16) & 0xFF) / 255f;
        float g = ((rgb >> 8) & 0xFF) / 255f;
        float b = (rgb & 0xFF) / 255f;

        BufferBuilder quads = Tessellator.getInstance().begin(VertexFormat.DrawMode.QUADS, VertexFormats.POSITION_COLOR);
        emitStarQuads(quads, mat, cx, cy, radius, thickness, r, g, b, alpha, rotOffset);
        BuiltBuffer built = quads.endNullable();
        if (built != null) {
            BufferRenderer.drawWithGlobalProgram(built);
        }
        RenderSystem.enableCull();
    }

    private static void emitStarQuads(BufferBuilder buf, Matrix4f mat, float cx, float cy, float radius, float thickness, float r, float g, float b, float alpha, float rotOffset) {
        for (int tri = 0; tri < 2; tri++) {
            float baseAngle = (tri == 0 ? -(float) Math.PI / 2f : (float) Math.PI / 2f) + rotOffset;
            for (int k = 0; k < 3; k++) {
                double ang = baseAngle + k * (Math.PI * 2.0 / 3.0);
                TRI_X[k] = cx + (float) Math.cos(ang) * radius;
                TRI_Y[k] = cy + (float) Math.sin(ang) * radius;
            }
            for (int k = 0; k < 3; k++) {
                int next = (k + 1) % 3;
                emitThickLine(buf, mat, TRI_X[k], TRI_Y[k], TRI_X[next], TRI_Y[next], thickness, r, g, b, alpha);
            }
        }
    }

    private static void emitThickLine(BufferBuilder buf, Matrix4f mat, float x1, float y1, float x2, float y2, float thickness, float r, float g, float b, float a) {
        float dx = x2 - x1;
        float dy = y2 - y1;
        float len = (float) Math.hypot(dx, dy);
        if (len < 0.001f) return;
        float nx = (-dy / len) * (thickness * 0.5f);
        float ny = (dx / len) * (thickness * 0.5f);

        buf.vertex(mat, x1 - nx, y1 - ny, 0).color(r, g, b, a);
        buf.vertex(mat, x1 + nx, y1 + ny, 0).color(r, g, b, a);
        buf.vertex(mat, x2 + nx, y2 + ny, 0).color(r, g, b, a);
        buf.vertex(mat, x2 - nx, y2 - ny, 0).color(r, g, b, a);
    }

    public static void drawRoundedCard(DrawContext ctx, int x, int y, int w, int h, int bgColor, int borderColor) {
        ctx.fill(x + 1, y, x + w - 1, y + h, bgColor);
        ctx.fill(x, y + 1, x + 1, y + h - 1, bgColor);
        ctx.fill(x + w - 1, y + 1, x + w, y + h - 1, bgColor);
        ctx.fill(x + 1, y, x + w - 1, y + 1, borderColor);
        ctx.fill(x + 1, y + h - 1, x + w - 1, y + h, borderColor);
        ctx.fill(x, y + 1, x + 1, y + h - 1, borderColor);
        ctx.fill(x + w - 1, y + 1, x + w, y + h - 1, borderColor);
    }
}

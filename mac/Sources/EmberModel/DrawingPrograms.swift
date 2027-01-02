// The small programs that run on the graphics card. They calculate the same
// light as web/renderer.js, so both apps look alike. Change them together.

let drawingPrograms = """
#include <metal_stdlib>
using namespace metal;

// One point as the engine writes it: 12 numbers in a row.
struct EnginePoint {
    packed_float3 position;
    packed_float3 normal;
    packed_float2 uv;
    packed_float3 color;
    float shine;
};

// This must match DrawingSettings in Renderer.swift.
struct DrawingSettings {
    float4x4 viewMatrix;
    float4 eye;
    float4 fixedColor;
    float4 backgroundBright;
    float4 backgroundMiddle;
    float4 backgroundDark;
    int shading;
    int showsChecker;
    int isFlat;
    int usesFixedColor;
    float fadeDistance;
};

struct SurfacePoint {
    float4 screenPosition [[position]];
    float3 scenePosition;
    float3 normal;
    float2 uv;
    float3 color;
    float shine;
};

vertex SurfacePoint placeSurface(uint index [[vertex_id]],
                                 const device EnginePoint *points [[buffer(0)]],
                                 constant DrawingSettings &settings [[buffer(1)]]) {
    EnginePoint point = points[index];
    SurfacePoint result;
    result.screenPosition = settings.viewMatrix * float4(float3(point.position), 1.0);
    result.scenePosition = point.position;
    result.normal = point.normal;
    result.uv = point.uv;
    result.color = point.color;
    result.shine = point.shine;
    return result;
}

// A pretend studio: bright softbox above, dim floor below.
float3 studioLight(float3 direction) {
    float sky = smoothstep(-0.15, 0.95, direction.z);
    float softbox = smoothstep(0.55, 0.80, dot(direction, normalize(float3(-0.55, -0.55, 0.65))));
    float strip = smoothstep(0.86, 0.95, dot(direction, normalize(float3(0.85, -0.35, 0.25))));
    return float3(0.05 + 0.40 * sky + 1.5 * softbox + 0.8 * strip);
}

fragment float4 colorSurface(SurfacePoint point [[stage_in]],
                             bool isFrontFacing [[front_facing]],
                             constant DrawingSettings &settings [[buffer(1)]]) {
    float3 color = pow(point.color, float3(2.2));
    if (settings.showsChecker != 0) {
        float2 squares = floor(point.uv * 48.0);
        float isLight = fmod(abs(squares.x + squares.y), 2.0);
        color *= mix(0.55, 1.35, isLight);
    }
    if (settings.isFlat != 0) {
        return float4(pow(color, float3(1.0 / 2.2)), 1.0);
    }

    float3 toEye = normalize(settings.eye.xyz - point.scenePosition);
    float3 normal = normalize(point.normal);
    if (dot(normal, toEye) < 0.0 && !isFrontFacing) {
        normal = -normal;
    }
    float key = max(dot(normal, normalize(float3(-0.45, -0.65, 0.75))), 0.0);
    float side = max(dot(normal, normalize(float3(0.9, -0.1, 0.25))), 0.0);
    float front = max(dot(normal, toEye), 0.0);
    float sky = 0.5 + 0.5 * normal.z;
    float3 light = float3(0.05 + 0.13 * sky + 0.95 * key + 0.22 * side + 0.13 * front);
    float3 result = color * light;

    // 1 is Solid and 3 is Lit, as in the Shading list in AppModel.swift.
    if (settings.shading == 1) {
        result = color * (0.35 + 0.65 * front);
    }
    if (settings.shading == 3) {
        float3 reflected = studioLight(reflect(-toEye, normal));
        float edge = pow(1.0 - front, 4.0);
        float metal = smoothstep(0.90, 0.95, point.shine);
        float3 polished = color * light * (1.0 - metal * 0.75);
        polished += reflected * mix(float3(point.shine * 0.10 + edge * 0.18), color * 1.7 + edge * 0.35, metal);
        result = polished;
    }
    // A little brighter and cooler, to stand out from the grey background.
    result *= float3(1.10, 1.12, 1.15);
    // Keeps very bright places from turning into flat white.
    result = result / (1.0 + result * 0.35);
    return float4(pow(result, float3(1.0 / 2.2)), 1.0);
}

struct LinePoint {
    float4 screenPosition [[position]];
    float3 scenePosition;
    float3 color;
    float clearness;
};

vertex LinePoint placeLine(uint index [[vertex_id]],
                           const device EnginePoint *points [[buffer(0)]],
                           constant DrawingSettings &settings [[buffer(1)]]) {
    EnginePoint point = points[index];
    LinePoint result;
    result.screenPosition = settings.viewMatrix * float4(float3(point.position), 1.0);
    result.scenePosition = point.position;
    result.color = point.color;
    // Lines and handles use this number for how see-through they are.
    result.clearness = point.shine;
    return result;
}

fragment float4 colorLine(LinePoint point [[stage_in]],
                          constant DrawingSettings &settings [[buffer(1)]]) {
    if (settings.usesFixedColor != 0) {
        return settings.fixedColor;
    }
    // The floor fades out with distance from the middle of the scene.
    float fade = 1.0;
    if (settings.fadeDistance > 0.0) {
        fade = 1.0 - smoothstep(0.3, 1.0, length(point.scenePosition.xy) / settings.fadeDistance);
    }
    return float4(point.color, fade * (1.0 - point.clearness));
}

struct BackgroundPoint {
    float4 screenPosition [[position]];
    // From 0 to 1, starting at the bottom left of the view.
    float2 place;
};

// One triangle big enough to cover the whole view, for the background.
vertex BackgroundPoint placeBackground(uint index [[vertex_id]]) {
    float2 corners[3] = { float2(-1, -1), float2(3, -1), float2(-1, 3) };
    BackgroundPoint result;
    result.screenPosition = float4(corners[index], 0.0, 1.0);
    result.place = corners[index] * 0.5 + 0.5;
    return result;
}

fragment float4 colorBackground(BackgroundPoint point [[stage_in]],
                                constant DrawingSettings &settings [[buffer(1)]]) {
    if (settings.usesFixedColor != 0) {
        return settings.fixedColor;
    }
    // Brightest behind the model, and darker toward the edges of the view.
    float3 bright = settings.backgroundBright.rgb;
    float3 middle = settings.backgroundMiddle.rgb;
    float3 dark = settings.backgroundDark.rgb;
    const float middleDistance = 0.52;
    float fromCenter = length((point.place - float2(0.48, 0.58)) / float2(0.70, 0.75));
    float3 color = mix(bright, middle, clamp(fromCenter / middleDistance, 0.0, 1.0));
    color = mix(color, dark, clamp((fromCenter - middleDistance) / (1.0 - middleDistance), 0.0, 1.0));
    return float4(color, 1.0);
}
"""

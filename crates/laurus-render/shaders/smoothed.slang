import shared.buffered;
import shared.scattering;
import shared.shape;
import shared.viewed;
import shared.wire;
import shared.world;

static const float KERNEL[3] = { 0.375, 0.25, 0.0625 };
static const int FARTHEST_TAP = 2;
static const float SPREAD_OF_LIGHT = 2.0;
static const float SPREAD_BEHIND_GLASS = 8.0;
static const float HEED_OF_A_NEIGHBOUR_WHILE_STILL = 0.1;
static const float A_MOVE_IN_PIXELS = 0.5;
static const float SHARPEST = 128.0;
static const float SHARPEST_OF_A_MIRROR = 800.0;
static const float SHARPEST_WHILE_YOUNG = 8.0;
static const float FRAMES_OF_YOUTH = 16.0;
static const float PIXELS_A_LOBE_SPREADS_OVER = 160.0;
static const float PIXELS_A_LOBE_SPREADS_OVER_BEHIND_GLASS = 2.0;
static const float PIXELS_A_LOBE_SPREADS_OVER_WHILE_YOUNG = 6.0;
static const float PIXELS_A_LOBE_SPREADS_OVER_WHILE_MOVING = 2.0;

struct Smoothing
{
    uint step;
};

[[vk::binding(20, 0)]] Texture2D<float4> scatteredLight;
[[vk::binding(21, 0)]] Texture2D<float4> mirroredLight;
[[vk::binding(22, 0)]] RWTexture2D<float4> scatteredNow;
[[vk::binding(23, 0)]] RWTexture2D<float4> mirroredNow;
[[vk::binding(24, 0)]] Texture2D<float4> moments;
[[vk::binding(25, 0)]] Texture2D<float4> motion;
[[vk::push_constant]] Smoothing smoothing;

float squareOf(float value)
{
    return value * value;
}

bool isAPane(int2 pixel, float roughness)
{
    Surface surface;

    surface.transmitsAs(diffuse[pixel].a);

    return roughness < SMOOTH_AS_A_MIRROR && surface.transmission > 0.0 && !surface.waved;
}

struct Around
{
    float2 variance;
    float2 brightest;
    float2 nextBrightest;
};

Around aroundOf(int2 pixel)
{
    static const float NEAR[2] = { 0.5, 0.25 };

    Around around;

    around.variance = 0.0;
    around.brightest = 0.0;
    around.nextBrightest = 0.0;

    for (int y = -1; y <= 1; y++)
    {
        for (int x = -1; x <= 1; x++)
        {
            int2 at = clamp(pixel + int2(x, y), int2(0), int2(frame.size) - 1);

            float4 scattered = scatteredLight[at];
            float4 mirrored = mirroredLight[at];
            float2 deviation = float2(scattered.a, mirrored.a);

            around.variance += deviation * deviation * (NEAR[abs(x)] * NEAR[abs(y)]);

            if (x != 0 || y != 0)
            {
                float2 bright = float2(luminance(scattered.rgb), luminance(mirrored.rgb));

                around.nextBrightest = max(around.nextBrightest, min(around.brightest, bright));
                around.brightest = max(around.brightest, bright);
            }
        }
    }

    return around;
}

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint2 pixel = thread.xy;

    if (any(pixel >= frame.size))
    {
        return;
    }

    float far = away[pixel];
    float4 scattered = scatteredLight[pixel];
    float4 mirrored = mirroredLight[pixel];

    if (far <= 0.0)
    {
        scatteredNow[pixel] = 0.0;
        mirroredNow[pixel] = 0.0;

        return;
    }

    float4 turned = facing[pixel];
    float3 normal = unfolded(turned.xy);
    float3 plane = unfolded(turned.zw);
    float3 place = throughPixel(float2(pixel) + 0.5 - frame.jitter) * far;
    float roughness = specular[pixel].a;
    bool isBehindGlass = isAPane(int2(pixel), roughness);
    Around around = aroundOf(int2(pixel));
    float2 deviation = sqrt(max(around.variance, 0.0))
        * float2(SPREAD_OF_LIGHT, isBehindGlass ? SPREAD_BEHIND_GLASS : SPREAD_OF_LIGHT);
    float2 own = float2(luminance(scattered.rgb), luminance(mirrored.rgb));
    float2 held = min(around.nextBrightest / max(own, 1e-6), 1.0);

    held.y = roughness < SMOOTH_AS_A_MIRROR ? 1.0 : held.y;
    held = isOfAWire(int2(pixel)) ? min(around.brightest / max(own, 1e-6), 1.0) : held;
    scattered.rgb *= held.x;
    mirrored.rgb *= held.y;
    own *= held;

    float within = frame.angleOfAPixel * far * float(smoothing.step) * 0.5;
    float sharpness = max(
        lerp(SHARPEST, 16.0, saturate(roughness)),
        min(1.0 / max(squareOf(roughness * roughness), 1e-6), SHARPEST_OF_A_MIRROR));
    float2 grown = saturate((moments[pixel].zw - 1.0) / FRAMES_OF_YOUTH);
    float mirrors = max(grown.y, saturate(1.0 - roughness / SMOOTH_AS_A_MIRROR));
    float moves = saturate(length(motion[pixel].xy) / A_MOVE_IN_PIXELS);
    float lobe = max(
        max(roughness * roughness * PIXELS_A_LOBE_SPREADS_OVER, isBehindGlass ? PIXELS_A_LOBE_SPREADS_OVER_BEHIND_GLASS : 0.0),
        max(
            PIXELS_A_LOBE_SPREADS_OVER_WHILE_YOUNG * (1.0 - grown.y),
            PIXELS_A_LOBE_SPREADS_OVER_WHILE_MOVING * moves));
    float2 heed = smoothing.step == 1
        ? lerp(1.0, HEED_OF_A_NEIGHBOUR_WHILE_STILL, grown * (1.0 - moves))
        : float2(1.0);
    float2 together = 1.0;
    float4 scatteredSum = float4(scattered.rgb, scattered.a * scattered.a);
    float4 mirroredSum = float4(mirrored.rgb, mirrored.a * mirrored.a);

    for (int y = -2; y <= 2; y++)
    {
        for (int x = -2; x <= 2; x++)
        {
            int2 aside = int2(x, y) * int(smoothing.step);
            int2 at = int2(pixel) + aside;

            if ((x == 0 && y == 0) || abs(x) + abs(y) > FARTHEST_TAP || any(at < 0) || any(at >= int2(frame.size)))
            {
                continue;
            }

            float theirs = away[at];

            if (theirs <= 0.0)
            {
                continue;
            }

            float4 other = facing[at];
            float3 otherPlace = throughPixel(float2(at) + 0.5 - frame.jitter) * theirs;
            float off = abs(dot(otherPlace - place, plane)) / within;
            float alike = saturate(dot(unfolded(other.xy), normal));
            float young = pow(saturate(dot(unfolded(other.zw), plane)), SHARPEST_WHILE_YOUNG);
            float4 scatteredThere = scatteredLight[at];
            float4 mirroredThere = mirroredLight[at];
            float2 bright = float2(luminance(scatteredThere.rgb), luminance(mirroredThere.rgb));
            float2 apart = abs(bright - own) / (deviation + 1e-4 + own * 0.02) * grown;
            float near = KERNEL[abs(x)] * KERNEL[abs(y)] / (KERNEL[0] * KERNEL[0]) * exp(-off * off * 4.0);
            float beyond = length(float2(aside)) / max(lobe, 1e-3);
            float2 shares = heed * float2(
                near * young * lerp(1.0, pow(alike, 32.0), grown.x) * exp(-apart.x),
                near * pow(young, 1.0 - mirrors) * pow(alike, sharpness * mirrors) * exp(-apart.y - beyond * beyond)
                    * exp(-abs(specular[at].a - roughness) * 12.0));

            scatteredSum += float4(scatteredThere.rgb * shares.x, squareOf(scatteredThere.a * shares.x));
            mirroredSum += float4(mirroredThere.rgb * shares.y, squareOf(mirroredThere.a * shares.y));
            together += shares;
        }
    }

    scatteredNow[pixel] = toTheNearestHalf(float4(scatteredSum.rgb, sqrt(scatteredSum.a)) / together.x);
    mirroredNow[pixel] = toTheNearestHalf(float4(mirroredSum.rgb, sqrt(mirroredSum.a)) / together.y);
}

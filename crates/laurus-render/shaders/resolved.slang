import shared.buffered;
import shared.scattering;
import shared.viewed;
import shared.wire;

static const float PRESSED = 0.5;
static const int PIXELS_ABOUT = 1;
static const int PIXELS_ABOUT_A_WIRE = 2;
static const float PRESSED_ON_A_WIRE = 0.1;
static const float LEAST_NEW_LIGHT = 0.034;
static const float LEAST_NEW_LIGHT_ON_THE_MOVE = 0.08;
static const float MOST_FRAMES = 32.0;
static const float MOST_NEW_LIGHT = 0.2;
static const float LEAST_NEW_LIGHT_FROM_AFAR = 0.02;
static const float FAST_IN_PIXELS = 20.0;
static const float SPREADS_KEPT = 1.25;
static const float SPREADS_KEPT_ON_A_WIRE = 1000.0;
static const float SPREADS_KEPT_ON_A_WIRE_ON_THE_MOVE = 5.0;
static const float SHARPNESS_OF_A_PIXEL = 7.0;
static const float SHARPNESS_OF_A_PIXEL_ON_THE_MOVE = 2.6;
static const float ON_THE_MOVE_IN_PIXELS = 1.0;
static const float ADRIFT_IN_PIXELS = 0.1;
static const float ALONG_A_WIRE = 0.02;
static const float JUST_IN_FRONT = 0.02;

struct Resolving
{
    uint remembers;
};

[[vk::binding(20, 0)]] Texture2D<float4> light;
[[vk::binding(21, 0)]] Texture2D<float4> had;
[[vk::binding(22, 0)]] Texture2D<float4> motion;
[[vk::binding(23, 0)]] Texture2D<float4> metered;
[[vk::binding(24, 0)]] SamplerState smooth;
[[vk::binding(25, 0)]] RWTexture2D<float4> resolved;
[[vk::push_constant]] Resolving resolving;

float3 pressed(float3 found, float shown)
{
    return found / (1.0 + luminance(found) * shown);
}

float3 released(float3 found, float shown)
{
    return found / max(1.0 - luminance(found) * shown, 1e-3);
}

float3 recalled(float2 at)
{
    float2 size = float2(frame.shown);
    float2 middle = floor(at - 0.5) + 0.5;
    float2 part = at - middle;
    float2 w0 = part * (-0.5 + part * (1.0 - 0.5 * part));
    float2 w1 = 1.0 + part * part * (-2.5 + 1.5 * part);
    float2 w2 = part * (0.5 + part * (2.0 - 1.5 * part));
    float2 w3 = part * part * (-0.5 + 0.5 * part);
    float2 w12 = w1 + w2;
    float2 at12 = (middle + w2 / w12) / size;
    float2 at0 = (middle - 1.0) / size;
    float2 at3 = (middle + 2.0) / size;
    float2 places[5] = { at12, float2(at12.x, at0.y), float2(at0.x, at12.y), float2(at3.x, at12.y), float2(at12.x, at3.y) };
    float shares[5] = { w12.x * w12.y, w12.x * w0.y, w0.x * w12.y, w3.x * w12.y, w12.x * w3.y };
    float3 sum = 0.0;
    float3 least = MOST_LIGHT;
    float3 most = 0.0;
    float together = 0.0;

    for (uint tap = 0; tap < 5; tap++)
    {
        float3 found = had.SampleLevel(smooth, places[tap], 0.0).rgb;

        sum += found * shares[tap];
        together += shares[tap];
    }

    float3 four[4];

    for (uint one = 0; one < 4; one++)
    {
        int2 beside = clamp(int2(middle) + int2(one & 1, one >> 1), int2(0), int2(frame.shown) - 1);
        float3 found = had[beside].rgb;

        four[one] = found;
        least = min(least, found);
        most = max(most, found);
    }

    float3 between = lerp(lerp(four[0], four[1], part.x), lerp(four[2], four[3], part.x), part.y);
    float3 cubic = sum / together;

    return select(cubic < least || cubic > most, between, cubic);
}

int2 nearestAbout(int2 pixel)
{
    float nearest = 0.0;
    int2 front = pixel;

    for (int y = -1; y <= 1; y++)
    {
        for (int x = -1; x <= 1; x++)
        {
            int2 from = clamp(pixel + int2(x, y), int2(0), int2(frame.size) - 1);
            float far = away[from];

            if (far > 0.0 && (nearest <= 0.0 || far < nearest * (1.0 - JUST_IN_FRONT)))
            {
                nearest = far;
                front = from;
            }
        }
    }

    return front;
}

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint2 pixel = thread.xy;

    if (any(pixel >= frame.shown))
    {
        return;
    }

    float2 grown = float2(frame.shown) / float2(frame.size);
    float2 at = (float2(pixel) + 0.5) / grown;
    int2 traced = clamp(int2(floor(at + frame.jitter)), int2(0), int2(frame.size) - 1);
    float moves = saturate(length(motion[traced].xy) / ON_THE_MOVE_IN_PIXELS);
    float sharpness = lerp(SHARPNESS_OF_A_PIXEL, SHARPNESS_OF_A_PIXEL_ON_THE_MOVE, moves);
    float3 sum = 0.0;
    float together = 0.0;
    float closest = 0.0;
    float3 mean = 0.0;
    float3 square = 0.0;
    int2 front = nearestAbout(traced);
    bool isWire = isOfAWire(front);
    int about = isWire ? PIXELS_ABOUT_A_WIRE : PIXELS_ABOUT;
    float pixelsAbout = 0.0;
    float shown = shownBy(metered[uint2(0, 0)].r) * (isWire ? PRESSED_ON_A_WIRE : PRESSED);

    for (int y = -about; y <= about; y++)
    {
        for (int x = -about; x <= about; x++)
        {
            int2 from = clamp(traced + int2(x, y), int2(0), int2(frame.size) - 1);
            float3 found = pressed(light[from].rgb, shown);
            float2 off = float2(traced + int2(x, y)) + 0.5 - frame.jitter - at;
            float share = exp(-sharpness * dot(off, off));

            sum += found * share;
            together += share;
            closest = max(closest, exp(-sharpness * dot(off * grown, off * grown)));

            if (all(abs(int2(x, y)) <= PIXELS_ABOUT) || abs(away[from] - away[front]) < ALONG_A_WIRE * away[front])
            {
                mean += found;
                square += found * found;
                pixelsAbout += 1.0;
            }
        }
    }

    float3 now = sum / together;

    mean /= pixelsAbout;
    square /= pixelsAbout;

    float2 moved = motion[front].xy * grown;
    float2 was = float2(pixel) + 0.5 + moved;

    if (resolving.remembers == 0 || any(was < 0.0) || any(was >= float2(frame.shown)))
    {
        resolved[pixel] = toTheNearestHalf(float4(released(now, shown), 1.0));

        return;
    }

    float3 past = pressed(recalled(was) * (frame.exposure / frame.exposureBefore), shown);
    float drifts = saturate(length(motion[front].xy) / ADRIFT_IN_PIXELS);
    float spreads = isWire ? lerp(SPREADS_KEPT_ON_A_WIRE, SPREADS_KEPT_ON_A_WIRE_ON_THE_MOVE, drifts) : SPREADS_KEPT;
    float3 reach = sqrt(max(square - mean * mean, 0.0)) * spreads + 1e-5;
    float3 off = (past - mean) / reach;
    float most = max(abs(off.x), max(abs(off.y), abs(off.z)));

    if (most > 1.0)
    {
        past = mean + (past - mean) / most;
    }

    float frames = min(had[min(uint2(was), frame.shown - 1)].a + 1.0, MOST_FRAMES);
    float least = lerp(LEAST_NEW_LIGHT, LEAST_NEW_LIGHT_ON_THE_MOVE, moves);
    float share = lerp(least, MOST_NEW_LIGHT, saturate(length(moved) / FAST_IN_PIXELS));

    share = max(share, 1.0 / frames);
    share *= frame.shown.y > frame.size.y ? closest : 1.0;
    share = max(share, LEAST_NEW_LIGHT_FROM_AFAR);

    resolved[pixel] = toTheNearestHalf(float4(released(lerp(past, now, share), shown), frames));
}

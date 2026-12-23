import shared.buffered;
import shared.remembered;
import shared.scattering;
import shared.shape;
import shared.viewed;

static const float MOST_FRAMES = 32.0;
static const float MOST_FRAMES_ON_THE_MOVE = 8.0;
static const float ON_THE_MOVE_IN_PIXELS = 0.25;
static const float ALL_OF_THE_SUN = 1.0;
static const float FRAMES_BEFORE_A_PIXEL_STANDS_ALONE = 1.0;
static const float CHANGED = 0.25;
static const float ON_ONE_PLANE = 0.02;

struct Shading
{
    uint remembers;
};

[[vk::binding(20, 0)]] Texture2D<float4> sunReached;
[[vk::binding(21, 0)]] Texture2D<float4> sunBefore;
[[vk::binding(22, 0)]] RWTexture2D<float4> sunNow;
[[vk::push_constant]] Shading shading;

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

    if (far <= 0.0 || frame.sunShines == 0)
    {
        sunNow[pixel] = 0.0;

        return;
    }

    float3 turned = unfolded(facing[pixel].zw);
    float3 place = throughPixel(float2(pixel) + 0.5 - frame.jitter) * far;
    float3 own = sunReached[pixel].rgb;
    float3 mean = 0.0;
    float square = 0.0;
    float together = 0.0;

    for (int y = -1; y <= 1; y++)
    {
        for (int x = -1; x <= 1; x++)
        {
            int2 at = clamp(int2(pixel) + int2(x, y), int2(0), int2(frame.size) - 1);
            float theirs = away[at];
            float3 there = throughPixel(float2(at) + 0.5 - frame.jitter) * theirs;

            if (theirs <= 0.0 || abs(dot(there - place, turned)) > ON_ONE_PLANE * far)
            {
                continue;
            }

            float3 found = sunReached[at].rgb;

            mean += found;
            square += luminance(found) * luminance(found);
            together += 1.0;
        }
    }

    mean = together > 0.0 ? mean / together : own;
    square = together > 0.0 ? square / together : luminance(own) * luminance(own);

    float around = luminance(mean);
    float spread = sqrt(max(square - around * around, 0.0));
    float3 past = 0.0;
    float frames = 0.0;
    float moves = 0.0;

    if (shading.remembers != 0)
    {
        float4 moved = motion[pixel];
        Taps taps = tapsAt(float2(pixel) + 0.5 + moved.xy, moved.z, turned, false);
        float4 held = 0.0;

        for (uint tap = 0; tap < 4; tap++)
        {
            held += sunBefore[taps.at[tap]] * taps.shares[tap];
        }

        bool changed = abs(luminance(held.rgb) - around) > 2.0 * spread + CHANGED;

        moves = saturate(length(moved.xy) / ON_THE_MOVE_IN_PIXELS);

        float reach = lerp(ALL_OF_THE_SUN, spread, moves);

        past = clamp(held.rgb, mean - reach, mean + reach);
        frames = taps.together > 0.0 && !changed ? held.a : 0.0;
    }

    float alone = saturate(frames / FRAMES_BEFORE_A_PIXEL_STANDS_ALONE);

    frames = min(frames + 1.0, lerp(MOST_FRAMES, MOST_FRAMES_ON_THE_MOVE, moves));
    sunNow[pixel] = toTheNearestHalf(float4(
        lerp(past, lerp(mean, own, alone), 1.0 / frames),
        frames));
}

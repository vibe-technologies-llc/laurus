import shared.buffered;
import shared.fog;
import shared.haze;
import shared.starlit;
import shared.veiled;
import shared.viewed;

[[vk::binding(20, 0)]] Texture2D<float4> resolved;
[[vk::binding(21, 0)]] RWTexture2D<float4> starred;
[[vk::binding(22, 0)]] Texture2D<float4> puffed;

struct Starring
{
    uint behindPuffs;
};

[[vk::push_constant]] Starring starring;

float openTo(int2 traced)
{
    float open = 0.0;

    for (int tap = 0; tap < 9; tap++)
    {
        int2 at = clamp(traced + int2(tap % 3, tap / 3) - 1, int2(0), int2(frame.size) - 1);

        open += away[at] <= 0.0 ? 1.0 / 9.0 : 0.0;
    }

    return open * open;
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
    float2 traced = floor(at + frame.jitter);
    float open = openTo(int2(traced));
    float3 light = resolved[pixel].rgb;

    if (open > 0.0)
    {
        float3 along = normalize(throughPixel(at));

        open *= starring.behindPuffs != 0 ? saturate(1.0 - puffed[uint2(clamp(traced, float2(0.0), float2(frame.size) - 1.0))].a) : 1.0;
        open *= clearOver(0.0, along, metresOfNothing(0.0, along));
        open *= frame.clouds.there != 0 ? cloudsSeenBy(traced, 0.0, along).passed : 1.0;
        light += starsSeen(along, frame.angleOfAPixel / grown.y) * open;
    }

    starred[pixel] = toTheNearestHalf(float4(sound(light, MOST_LIGHT), 1.0));
}

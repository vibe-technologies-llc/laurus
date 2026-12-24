import shared.buffered;
import shared.chance;
import shared.fog;
import shared.lighting;
import shared.viewed;
import shared.wanting;

[[vk::binding(9, 0)]] Texture2D<float4> metered;
[[vk::binding(15, 0)]] RWTexture2D<float4> straight;
[[vk::binding(16, 0)]] RWTexture2D<float4> around;
[[vk::binding(17, 0)]] RWTexture2D<float> share;

float keptOf(float3 light, float most)
{
    float brightest = max(light.r, max(light.g, light.b));

    return brightest > most ? most / brightest : 1.0;
}

void fogs<let LIGHT_SEEPS : bool>(uint3 thread)
{
    uint2 size;

    straight.GetDimensions(size.x, size.y);

    if (any(thread.xy >= size))
    {
        return;
    }

    takesItsTurnToTell(thread.xy);

    uint2 pixel = pixelWhoseFogIsMet(thread.xy);
    float3 through = throughPixel(float2(pixel) + 0.5 - frame.jitter);
    float far = metresTo(pixel, through);
    Chance chance = Chance.of(pixel, frame.index, 5);
    float shown = shownBy(metered[uint2(0, 0)].g);
    float most = min(frame.brightest / max(shown, 1e-6), MOST_LIGHT);
    bool looksAround = fogLooksAround(thread.xy) && frame.bounces > 0;
    Glimpsed found = scatteredTowardTheEye<LIGHT_SEEPS>(
        normalize(through),
        far,
        looksAround ? frame.bounces : 0,
        chance);

    share[thread.xy] = found.share;
    straight[thread.xy] = toTheNearestHalf(float4(sound(found.straight, MOST_LIGHT), found.far));
    around[thread.xy] = looksAround
        ? toTheNearestHalf(float4(sound(found.around * float(TURNS_AROUND_THE_FOG), MOST_LIGHT), keptOf(found.around, most)))
        : float4(0.0);
    tallysTheRays(pixel);
    tellsWhatTheRaysMet();
}

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    fogs<false>(thread);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void seepingMain(uint3 thread : SV_DispatchThreadID)
{
    fogs<true>(thread);
}

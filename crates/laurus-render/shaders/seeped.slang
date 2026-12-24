import shared.buffered;
import shared.chance;
import shared.filled;
import shared.lighting;
import shared.scattering;
import shared.shape;
import shared.viewed;
import shared.wanting;
import shared.world;

static const uint STREAM_OF_WHAT_SEEPS = 31;

[[vk::binding(17, 0)]] Texture2D<float4> metered;
[[vk::binding(18, 0)]] RWTexture2D<float4> seeped;

float4 seepedTo(uint2 pixel, float far, inout Chance chance)
{
    float3 through = throughPixel(float2(pixel) + 0.5 - frame.jitter);
    uint instance = instanceSeenAt(pixel);
    Surface surface = filledSurfaceAt(pixel, through * far);
    Seeping seeping = Seeping.of(surface.seeps);
    float3 entered = surface.place;
    float width = metresOfAShownPixel(length(surface.place));
    float3 came = leavesElsewhere(instance, surface, width, chance) / max(seeping.givesBack, LEAST_GIVEN_BACK);
    float aside = length(surface.place - entered) / seeping.farthest();

    if (all(came <= 0.0))
    {
        return 0.0;
    }

    Lobes lobes = lobesOf(surface, surface.normal);
    float3 found = arrivingAt(surface, lobes, frame.candidates, chance);
    Scattered next = scattered(surface, lobes, chance);

    if (frame.bounces > 0 && any(next.weight > 0.0))
    {
        float most = frame.brightest / max(shownBy(metered[uint2(0, 0)].g), 1e-6);
        Ray ray = leaving(instance, surface, next, far);

        found += sound(next.weight * gatheredAlong<true>(ray, frame.bounces - 1, chance).light, most);
    }

    return float4(sound(came * found, MOST_LIGHT), min(aside, MOST_LIGHT));
}

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint2 pixel = pixelWhoseTurnItIs(thread.xy);

    if (any(pixel >= frame.size))
    {
        return;
    }

    float far = away[pixel];

    if (far <= 0.0 || !lightSeepsAt(pixel))
    {
        seeped[pixel] = 0.0;

        return;
    }

    takesItsTurnToTell(thread.xy);

    Chance chance = Chance.of(pixel, frame.index, STREAM_OF_WHAT_SEEPS);

    seeped[pixel] = toTheNearestHalf(seepedTo(pixel, far, chance));
    tallysTheRays(pixel);
    tellsWhatTheRaysMet();
}

import shared.buffered;
import shared.chance;
import shared.filled;
import shared.lighting;
import shared.mapped;
import shared.scattering;
import shared.shape;
import shared.viewed;
import shared.world;

static const uint STREAM_OF_WHAT_SINKS = 32;

[[vk::binding(20, 0)]] RWTexture2D<float4> sunk;

float3 arrivingAtAWhite<let STAINED : bool>(uint2 pixel, float ahead, Surface surface, float metresClear)
{
    Lobes lobes = lobesOf(surface, surface.normal);

    return fromTheSun<STAINED>(surface, lobes)
        + fromTheLamps<STAINED>(pixel, ahead, surface, lobes)
        + fromAround(surface, lobes, metresClear).light;
}

float3 sunkAt<let STAINED : bool>(uint2 pixel, float far)
{
    Surface surface = surfaceAt(pixel, throughPixel(float2(pixel) + 0.5 - frame.jitter) * far);
    Seeping seeping = Seeping.of(surface.seeps);
    Chance chance = Chance.of(pixel, frame.index, STREAM_OF_WHAT_SINKS);
    float width = metresOfAShownPixel(length(surface.place));
    Surface beyond = surface;
    float metres = goesStraightThrough(instanceSeenAt(pixel), beyond, width, chance);
    Passage passage = Passage.over(seeping, metres);

    isLeftWhite(surface);

    float3 found = arrivingAtAWhite<STAINED>(pixel, far, surface, length(surface.place)) * passage.givesBack;

    if (all(passage.letsThrough <= 0.0))
    {
        return found;
    }

    isLeftWhite(beyond);

    float3 at = onTheScreen(beyond.place);
    uint2 behind = uint2(clamp(at.xy, 0.0, float2(frame.size) - 1.0));

    return found + arrivingAtAWhite<STAINED>(behind, 1.0 / at.z, beyond, metres) * passage.letsThrough;
}

void sinks<let STAINED : bool>(uint2 pixel)
{
    if (any(pixel >= frame.size))
    {
        return;
    }

    float far = away[pixel];

    sunk[pixel] = far > 0.0 && lightSeepsAt(pixel)
        ? toTheNearestHalf(float4(sound(sunkAt<STAINED>(pixel, far), MOST_LIGHT), 1.0))
        : float4(0.0);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    sinks<false>(thread.xy);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void stainedMain(uint3 thread : SV_DispatchThreadID)
{
    sinks<true>(thread.xy);
}

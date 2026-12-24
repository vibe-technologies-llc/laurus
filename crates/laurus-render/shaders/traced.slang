import shared.buffered;
import shared.chance;
import shared.filled;
import shared.fog;
import shared.haze;
import shared.viewed;
import shared.wanting;
import shared.lighting;
import shared.overcast;
import shared.scattering;
import shared.shape;
import shared.starlit;
import shared.world;

[[vk::binding(9, 0)]] Texture2D<float4> metered;
[[vk::binding(15, 0)]] RWTexture2D<float4> light;

void traces<let LIGHT_SEEPS : bool>(uint3 thread)
{
    uint2 pixel = thread.xy;

    if (any(pixel >= frame.size))
    {
        return;
    }

    takesItsTurnToTell(thread.xy);

    float3 through = throughPixel(float2(pixel) + 0.5 - frame.jitter);
    float3 along = normalize(through);
    float far = away[pixel];

    Chance chance = Chance.of(pixel, frame.index, 1);
    float shown = shownBy(metered[uint2(0, 0)].g);
    float most = frame.brightest / max(shown, 1e-6);
    float metres = metresTo(pixel, through);
    Fogged fogged = Fogged.notAtAll();
    Clouded clouded = Clouded.notAtAll();
    float3 fog = 0.0;

    if (thereIsFog())
    {
        fogged = foggedBefore(along, metres);

        Glimpsed found = scatteredTowardTheEye<LIGHT_SEEPS>(along, metres, frame.bounces, chance);

        fog = sound(found.straight + found.around, most);
    }

    if (frame.clouds.there != 0)
    {
        clouded = cloudsBefore(along, metres, chance.one());
    }

    if (far <= 0.0)
    {
        light[pixel] = float4(
            sound(throughCloudsAndFog(beyondTheAir(along), clouded, along, fogged, fog), MOST_LIGHT),
            1.0);
        tallysTheRays(pixel);
        tellsWhatTheRaysMet();

        return;
    }

    Surface surface = filledSurfaceAt(pixel, through * far);
    Lobes lobes = lobesOf(surface, -along);
    float3 glowing = surface.glow;
    float3 goesOn = 1.0;

    if (LIGHT_SEEPS && anySeeps())
    {
        goesOn = maySeep(instanceSeenAt(pixel), surface, lobes, metresOfAShownPixel(metres), chance);
    }

    float3 found = arrivingAt(surface, lobes, frame.candidates, chance);
    Scattered next = scattered(surface, lobes, chance);

    if (frame.bounces > 0 && any(next.weight > 0.0))
    {
        Ray ray = leaving(instanceSeenAt(pixel), surface, next, far);
        uint bounces = frame.bounces - (next.passesThrough ? 0 : 1);

        found += sound(next.weight * gatheredAlong<LIGHT_SEEPS>(ray, bounces, chance).light, most);
    }

    found = hazedBefore(along, metres).over(glowing + goesOn * found);
    light[pixel] = float4(sound(throughCloudsAndFog(found, clouded, along, fogged, fog), MOST_LIGHT), 1.0);
    tallysTheRays(pixel);
    tellsWhatTheRaysMet();
}

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    traces<false>(thread);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void seepingMain(uint3 thread : SV_DispatchThreadID)
{
    traces<true>(thread);
}

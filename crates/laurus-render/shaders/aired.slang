import shared.buffered;
import shared.chance;
import shared.fog;
import shared.glanced;
import shared.harmonics;
import shared.haze;
import shared.overcast;
import shared.scattering;
import shared.shape;
import shared.skied;
import shared.veiled;
import shared.viewed;
import shared.world;

public struct Airing
{
    public uint inFloats;
    public uint glances;
};

static const uint STREAM_OF_THE_GLANCES = 21;
static const float LEAST_MIRRORED = 0.004;

[[vk::binding(20, 0)]] RWTexture2D<float4> light;
[[vk::binding(22, 0)]] Texture2D<float4> lit;
[[vk::binding(23, 0)]] Texture2D<float4> ahead;
[[vk::push_constant]] Airing airing;

float3 mirroredBesides(uint2 pixel, Surface surface, Lobes lobes)
{
    float3 mirroring = mirroringOf(surface, lobes);

    if (airing.glances == 0 || surface.roughness >= ROUGHEST_GLANCED || luminance(mirroring) < LEAST_MIRRORED)
    {
        return 0.0;
    }

    Chance chance = Chance.of(pixel, frame.index, STREAM_OF_THE_GLANCES);
    Glanced glanced = glancedFrom(surface, lobes, lit, chance);

    return mirroring * (glanced.light - ahead[pixel].rgb) * glanced.share;
}

float3 foggedLight(Met met, float3 along)
{
    float3 sun = sunlightAt(along * met.far) * met.phase(dot(along, frame.towardTheSun));

    return met.colour() * (sun + meanGivenTheFirst(harmonics[0].rgb));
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

    float3 through = throughPixel(float2(pixel) + 0.5 - frame.jitter);
    float3 along = normalize(through);
    float far = away[pixel];
    float3 found = lit[pixel].rgb;

    if (far > 0.0)
    {
        Surface surface = surfaceAt(pixel, through * far);
        Lobes lobes = lobesOf(surface, -along);

        found = max(found + mirroredBesides(pixel, surface, lobes), 0.0);
        found = hazedBefore(along, far * length(through)).over(found);
    }

    Fogged fogged = Fogged.notAtAll();
    float3 fog = 0.0;

    if (thereIsFog())
    {
        Met met = metInTheMiddle(0.0, along, metresTo(pixel, through));

        fogged.share = met.share;
        fogged.far = met.far;
        fogged.air = hazedBefore(along, met.far);
        fog = foggedLight(met, along);
    }

    found = frame.clouds.there != 0
        ? throughCloudsAndFog(found, cloudsSeenBy(float2(pixel), far, along), along, fogged, fog)
        : fogged.over(found, fog);

    float4 whole = float4(sound(found, MOST_LIGHT), 1.0);

    light[pixel] = airing.inFloats != 0 ? whole : toTheNearestHalf(whole);
}

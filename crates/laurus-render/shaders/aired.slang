import shared.buffered;
import shared.chance;
import shared.fog;
import shared.glanced;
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
static const float ALIKE = 12.0;
static const float LEAST_MIRRORED = 0.004;
static const uint TAPS_OF_THE_AIR = 4;
static const float AIR_REACHES = 2.0;

[[vk::binding(20, 0)]] RWTexture2D<float4> light;
[[vk::binding(22, 0)]] Texture2D<float4> lit;
[[vk::binding(23, 0)]] Texture2D<float4> ahead;
[[vk::binding(24, 0)]] Texture2D<float4> shafts;
[[vk::push_constant]] Airing airing;

float3 mirroredBesides(uint2 pixel, Surface surface, Lobes lobes)
{
    float3 mirroring = mirroringOf(surface, lobes);

    if (surface.hidesUnderASmootherCoat())
    {
        mirroring = lobes.coatWhole;
        lobes = lobes.asItsCoat();
        surface.roughness = surface.roughnessOfTheSmoothest();
    }

    if (airing.glances == 0 || surface.roughness >= ROUGHEST_GLANCED || luminance(mirroring) < LEAST_MIRRORED)
    {
        return 0.0;
    }

    Chance chance = Chance.of(pixel, frame.index, STREAM_OF_THE_GLANCES);
    Glanced glanced = glancedFrom(surface, lobes, lit, chance);

    return mirroring * (glanced.light - ahead[pixel].rgb) * glanced.share;
}

float3 airSeenBy(uint2 pixel, float share)
{
    int2 size;

    shafts.GetDimensions(size.x, size.y);

    float2 at = (float2(pixel) + 0.5) * 0.5 - 0.5;
    int2 corner = int2(floor(at));
    float3 sum = 0.0;
    float together = 0.0;

    for (uint tap = 0; tap < TAPS_OF_THE_AIR * TAPS_OF_THE_AIR; tap++)
    {
        int2 beside = corner + int2(tap % TAPS_OF_THE_AIR, tap / TAPS_OF_THE_AIR) - 1;
        float4 one = shafts[clamp(beside, int2(0), size - 1)];
        float2 near = AIR_REACHES - abs(float2(beside) - at);
        float weight = (near.x * near.y + 1e-3)
            * (one.a > 0.0 ? exp(-ALIKE * abs(one.a - share)) : 1e-6);

        sum += one.rgb * weight;
        together += weight;
    }

    return sum / together;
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
        fogged = foggedBefore(along, metresTo(pixel, through));
        fog = fogged.share > 0.0 ? airSeenBy(pixel, fogged.share) : float3(0.0);
    }

    found = frame.clouds.there != 0
        ? throughCloudsAndFog(found, cloudsSeenBy(float2(pixel), far, along), along, fogged, fog)
        : fogged.over(found, fog);

    float4 whole = float4(sound(found, MOST_LIGHT), 1.0);

    light[pixel] = airing.inFloats != 0 ? whole : toTheNearestHalf(whole);
}

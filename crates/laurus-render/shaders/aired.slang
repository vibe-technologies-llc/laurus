import shared.buffered;
import shared.chance;
import shared.fog;
import shared.glanced;
import shared.haze;
import shared.overcast;
import shared.scattering;
import shared.shape;
import shared.veiled;
import shared.viewed;
import shared.world;

public struct Airing
{
    public uint inFloats;
    public uint glances;
};

static const float ALIKE = 12.0;
static const uint TAPS_OF_THE_AIR = 4;
static const float AIR_REACHES = 2.0;
static const uint TAPS_OF_A_MIRROR = 8;
static const uint STREAM_OF_THE_TAPS = 23;
static const float GOLDEN_TURN = 2.39996323;
static const float NARROWEST_GATHERED = 1.0;
static const float WIDEST_GATHERED = 3.0;
static const float ALPHA_GATHERED_WIDEST = 0.08;
static const float PIXELS_OFF_THE_PLANE = 3.0;
static const float LEAST_ALPHA_ALIKE = 0.05;
static const float LEAST_GATHERED = 1e-6;

[[vk::binding(20, 0)]] RWTexture2D<float4> light;
[[vk::binding(22, 0)]] Texture2D<float4> lit;
[[vk::binding(23, 0)]] Texture2D<float4> ahead;
[[vk::binding(24, 0)]] Texture2D<float4> shafts;
[[vk::binding(25, 0)]] Texture2D<float4> mirrored;
[[vk::binding(26, 0)]] Texture2D<float4> glimpsed;
[[vk::push_constant]] Airing airing;

struct Gathered
{
    float3 light;
    float together;
};

float alikeAsMirrors(uint2 pixel, Surface surface, float alpha, float far)
{
    float there = away[pixel];

    if (there <= 0.0)
    {
        return 0.0;
    }

    float3 place = throughPixel(float2(pixel) + 0.5 - frame.jitter) * there;
    float off = abs(dot(place - surface.place, surface.facing)) / (far * frame.angleOfAPixel * PIXELS_OFF_THE_PLANE);
    float leaned = 1.0 - dot(unfolded(facing[pixel].xy), surface.normal);

    float alike = alpha + LEAST_ALPHA_ALIKE;

    return exp(-off * off - leaned / (alike * alike));
}

Gathered gatheredAbout(uint2 pixel, Mirror mirror, float far)
{
    int2 size;

    mirrored.GetDimensions(size.x, size.y);

    float2 at = (float2(pixel) - float2(theOneOfFour(uint2(0)))) * 0.5;
    int2 corner = int2(floor(at));
    float alpha = mirror.alphaTheWiderWay();
    float heldBack = mirror.isSharp() ? luminance(mirror.gives) : 0.0;
    float wide = lerp(NARROWEST_GATHERED, WIDEST_GATHERED, saturate(alpha / ALPHA_GATHERED_WIDEST));
    Chance chance = Chance.of(pixel, frame.index, STREAM_OF_THE_TAPS);
    float turned = chance.one() * 2.0 * PI;
    Gathered gathered;

    gathered.light = 0.0;
    gathered.together = 0.0;

    for (uint tap = 0; tap < TAPS_OF_A_MIRROR; tap++)
    {
        bool isBeside = tap < 4;
        float around = GOLDEN_TURN * float(tap) + turned;
        float out = wide * sqrt(max(float(tap) - 3.5, 0.0) / 4.0);
        int2 one = isBeside
            ? corner + int2(tap & 1, tap >> 1)
            : int2(round(at + out * float2(cos(around), sin(around))));

        if (any(one < 0) || any(one >= size))
        {
            continue;
        }

        float4 found = mirrored[one];
        float2 near = 1.0 - abs(float2(one) - at) / (wide + 0.5);
        float weight = max(near.x, 0.0) * max(near.y, 0.0) + 1e-3;

        if (found.a > 0.0)
        {
            weight *= alikeAsMirrors(theOneOfFour(uint2(one)), mirror.surface, alpha, far)
                / (1.0 + luminance(found.rgb) * heldBack);
            gathered.light += found.rgb * weight;
            gathered.together += weight;
        }
    }

    return gathered;
}

float4 mirroredAt(uint2 pixel, Mirror mirror, float far)
{
    uint2 size;

    mirrored.GetDimensions(size.x, size.y);

    if (all(size == frame.size))
    {
        return mirrored[pixel];
    }

    float4 glimpse = glimpsed[pixel];
    Gathered gathered = gatheredAbout(pixel, mirror, far);

    if (gathered.together <= LEAST_GATHERED)
    {
        return glimpse;
    }

    float3 light = gathered.light / gathered.together;

    return float4(lerp(light, glimpse.rgb, glimpse.a / mirror.shows), mirror.shows);
}

float3 mirroredBesides(uint2 pixel, Surface surface, Lobes lobes, float far)
{
    if (airing.glances == 0)
    {
        return 0.0;
    }

    Mirror mirror = Mirror.of(surface, lobes);

    if (mirror.shows <= 0.0)
    {
        return 0.0;
    }

    float4 found = mirroredAt(pixel, mirror, far);

    return mirror.gives * (found.rgb - ahead[pixel].rgb) * found.a;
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

        found = max(found + mirroredBesides(pixel, surface, lobes, far), 0.0);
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

import shared.buffered;
import shared.fog;
import shared.harmonics;
import shared.haze;
import shared.lighting;
import shared.overcast;
import shared.scattering;
import shared.shape;
import shared.starlit;
import shared.veiled;
import shared.viewed;
import shared.world;

public struct Cascade
{
    public float4x4 clipFromWorld;
    public float texel;
    public float reach;
    public float fadesFrom;
};

public struct Shining
{
    public uint lamps;
    public uint shadowed;
    public uint starry;
};

static const int TEXELS_OF_THE_FILTER = 4;
static const float WEIGHT_OF_THE_FILTER = 9.0;
static const float TEXELS_THE_FILTER_REACHES = 2.0;
static const float TEXELS_LIFTED_STRAIGHT = 0.5;
static const float NEAREST_A_LAMP = 1e-4;

[[vk::binding(20, 0)]] RWTexture2D<float4> light;
[[vk::binding(21, 0)]] StructuredBuffer<float4> harmonics;
[[vk::binding(22, 0)]] StructuredBuffer<Cascade> cascades;
[[vk::binding(23, 0)]] Texture2D<float> nearestCascade;
[[vk::binding(24, 0)]] Texture2D<float> nearCascade;
[[vk::binding(25, 0)]] Texture2D<float> farCascade;
[[vk::binding(26, 0)]] Texture2D<float> farthestCascade;
[[vk::push_constant]] Shining shining;

float heldIn(uint cascade, int2 texel)
{
    switch (cascade)
    {
        case 0:
            return nearestCascade[texel];
        case 1:
            return nearCascade[texel];
        case 2:
            return farCascade[texel];
        default:
            return farthestCascade[texel];
    }
}

float litIn(uint index, float3 place)
{
    int2 size;

    nearestCascade.GetDimensions(size.x, size.y);

    float4 clip = mul(cascades[index].clipFromWorld, float4(place, 1.0));
    float2 at = (clip.xy * 0.5 + 0.5) * float2(size) - 0.5;
    float2 part = at - floor(at);
    int2 corner = int2(floor(at)) - 1;
    float across[TEXELS_OF_THE_FILTER] = { 1.0 - part.x, 1.0, 1.0, part.x };
    float down[TEXELS_OF_THE_FILTER] = { 1.0 - part.y, 1.0, 1.0, part.y };
    float lit = 0.0;

    for (int row = 0; row < TEXELS_OF_THE_FILTER; row++)
    {
        for (int column = 0; column < TEXELS_OF_THE_FILTER; column++)
        {
            int2 texel = corner + int2(column, row);
            bool within = all(texel >= 0) && all(texel < size);
            float nearer = within ? heldIn(index, texel) : 0.0;

            lit += clip.z >= nearer ? across[column] * down[row] : 0.0;
        }
    }

    return lit / WEIGHT_OF_THE_FILTER;
}

float3 liftedToward(Surface surface, float3 toward, float texel)
{
    float3 side = dot(surface.facing, toward) >= 0.0 ? surface.facing : -surface.facing;
    float cosine = saturate(dot(side, toward));
    float sine = sqrt(1.0 - cosine * cosine);

    return surface.place + side * (texel * (TEXELS_THE_FILTER_REACHES * sine + TEXELS_LIFTED_STRAIGHT));
}

float litInCascade(uint index, Surface surface, float3 toward)
{
    return litIn(index, liftedToward(surface, toward, cascades[index].texel));
}

float sunReaching(Surface surface, float3 toward)
{
    if (shining.shadowed == 0)
    {
        return 1.0;
    }

    uint count;
    uint stride;

    cascades.GetDimensions(count, stride);

    float ahead = dot(surface.place, frame.forward);

    for (uint index = 0; index < count; index++)
    {
        Cascade cascade = cascades[index];

        if (ahead > cascade.reach)
        {
            continue;
        }

        float lit = litInCascade(index, surface, toward);

        if (ahead <= cascade.fadesFrom)
        {
            return lit;
        }

        float share = (ahead - cascade.fadesFrom) / (cascade.reach - cascade.fadesFrom);
        float beyond = index + 1 < count ? litInCascade(index + 1, surface, toward) : 1.0;

        return lerp(lit, beyond, share);
    }

    return 1.0;
}

float3 fromTheSun(Surface surface, Lobes lobes)
{
    float3 toward = frame.towardTheSun;

    if (!surface.mayBeLitFrom(toward))
    {
        return 0.0;
    }

    float3 sunlight = sunlightAt(surface.place);

    if (luminance(sunlight) <= 0.0)
    {
        return 0.0;
    }

    return sunlight * scatteredBy(lobes, toward) * sunReaching(surface, toward);
}

float3 fromTheLamps(Surface surface, Lobes lobes)
{
    float3 found = 0.0;

    for (uint index = 0; index < shining.lamps; index++)
    {
        Lamp lamp = lamps[index];
        float3 to = lamp.position - surface.place;
        float squared = dot(to, to);

        if (squared <= lamp.radius * lamp.radius)
        {
            continue;
        }

        float3 toward = to * rsqrt(squared);

        if (!surface.mayBeLitFrom(toward))
        {
            continue;
        }

        float aimed = saturate((dot(-toward, lamp.toward) - lamp.cosineOfTheEdge) * lamp.sharpness);

        found += lamp.candela * (aimed * aimed / max(squared, NEAREST_A_LAMP)) * scatteredBy(lobes, toward);
    }

    return found;
}

float3 skyBy(float3 along, float3 weights)
{
    Terms terms = Terms.toward(along);
    float3 found = 0.0;

    for (uint term = 0; term < TERMS; term++)
    {
        found += harmonics[term].rgb * (terms.of[term] * weights[bandOf(term)]);
    }

    return max(found, 0.0);
}

float3 irradianceOn(float3 normal)
{
    return skyBy(normal, float3(cosineOfTheBand(0), cosineOfTheBand(1), cosineOfTheBand(2)));
}

float3 fromTheSky(Surface surface, Lobes lobes)
{
    float3 diffused = lobes.diffuse
        * ((1.0 - lobes.letsThrough) * irradianceOn(lobes.normal) + lobes.letsThrough * irradianceOn(-lobes.normal))
        / PI;
    float3 mirrored = reflect(-lobes.from, lobes.normal);
    float3 spread = lerp(float3(1.0), float3(cosineOfTheBand(0), cosineOfTheBand(1), cosineOfTheBand(2)) / PI, saturate(lobes.alpha));

    float3 mirroring = surface.transmission > 0.0 ? float3(lobes.reflected) : specularShareOf(surface, lobes.from);

    return diffused + mirroring * skyBy(mirrored, spread);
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
    float3 found;

    if (far <= 0.0)
    {
        found = skyToward(along).rgb + sunToward(0.0, along);
        found = frame.clouds.there != 0 ? skyPastTheClouds(along, found) : found;
        found += shining.starry != 0 ? starsSeen(along, frame.angleOfAPixel) : float3(0.0);
    }
    else
    {
        Surface surface = surfaceAt(pixel, through * far);
        Lobes lobes = lobesOf(surface, -along);

        found = surface.glow + fromTheSun(surface, lobes) + fromTheLamps(surface, lobes) + fromTheSky(surface, lobes);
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

    light[pixel] = float4(sound(found, MOST_LIGHT), 1.0);
}

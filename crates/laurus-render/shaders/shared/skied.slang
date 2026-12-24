module skied;

import shared.harmonics;
import shared.haze;
import shared.overcast;
import shared.pictured;
import shared.scattering;
import shared.shape;
import shared.viewed;
import shared.world;

static const float ALPHA_THAT_SMOOTHS_THE_SKY = 0.3;
static const float SHARE_OF_THE_GRAIN_A_TAP_SMOOTHS = 0.25;
static const uint TAPS_ALONG_A_GRAIN = 5;
static const float LEANS_ALONG_A_GRAIN[TAPS_ALONG_A_GRAIN] = { -1.3333, -0.4364, 0.0, 0.4364, 1.3333 };

[[vk::binding(21, 0)]] public StructuredBuffer<float4> harmonics;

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

public float3 irradianceOn(float3 normal)
{
    return skyBy(normal, float3(cosineOfTheBand(0), cosineOfTheBand(1), cosineOfTheBand(2)));
}

public float3 skyMirrored(float3 mirrored, float alpha)
{
    float smoothed = saturate(alpha / ALPHA_THAT_SMOOTHS_THE_SKY);
    float3 sharp = 0.0;

    if (smoothed < 1.0)
    {
        sharp = skyToward(mirrored, max(frame.angleOfAPixel, alpha * RADIANS_MIRRORED_FOR_AN_ALPHA)).rgb;
        sharp = frame.clouds.there != 0 ? skyThroughTheClouds(0.0, mirrored, sharp, false, 0.5) : sharp;
    }

    float3 spread = lerp(
        float3(1.0),
        float3(cosineOfTheBand(0), cosineOfTheBand(1), cosineOfTheBand(2)) / PI,
        saturate(alpha));

    return lerp(sharp, skyBy(mirrored, spread), smoothed);
}

public float3 skyMirroredBy(Lobes lobes, float3 mirrored)
{
    if (!lobes.hasAGrain())
    {
        return skyMirrored(mirrored, lobes.alpha);
    }

    float narrowed = max(lobes.alpha, lobes.alphaAlong * SHARE_OF_THE_GRAIN_A_TAP_SMOOTHS);
    float3 sum = 0.0;
    float together = 0.0;

    for (uint tap = 0; tap < TAPS_ALONG_A_GRAIN; tap++)
    {
        float3 leaned = lobes.normal + lobes.along * (lobes.alphaAlong * LEANS_ALONG_A_GRAIN[tap]);
        float3 toward = reflect(-lobes.from, normalize(leaned));
        float leaves = max(dot(lobes.from, leaned), 0.0) * passedAmongFacets(lobes, toward);

        if (leaves > 0.0)
        {
            sum += skyMirrored(toward, narrowed) * leaves;
            together += leaves;
        }
    }

    return together > 0.0 ? sum / together : skyMirrored(mirrored, narrowed);
}

public float3 mirroringOf(Surface surface, Lobes lobes)
{
    if (surface.isPolished())
    {
        return lobes.whole;
    }

    return surface.transmission > 0.0 ? float3(lobes.reflected) : specularShareOf(surface, lobes.from);
}

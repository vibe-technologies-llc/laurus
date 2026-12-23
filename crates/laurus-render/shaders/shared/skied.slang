module skied;

import shared.harmonics;
import shared.haze;
import shared.overcast;
import shared.scattering;
import shared.shape;
import shared.viewed;
import shared.world;

static const float ALPHA_THAT_SMOOTHS_THE_SKY = 0.3;
static const float RADIANS_MIRRORED_FOR_AN_ALPHA = 2.0;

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

public float3 mirroringOf(Surface surface, Lobes lobes)
{
    return surface.transmission > 0.0 ? float3(lobes.reflected) : specularShareOf(surface, lobes.from);
}

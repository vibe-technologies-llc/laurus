import shared.buffered;
import shared.chance;
import shared.haze;
import shared.layered;
import shared.lighting;
import shared.overcast;
import shared.paned;
import shared.resolving;
import shared.scattering;
import shared.shape;
import shared.viewed;
import shared.world;

static const float FARTHEST_HIT = 1000.0;

[[vk::binding(9, 0)]] Texture2D<uint2> seen;
[[vk::binding(17, 0)]] Texture2D<float4> metered;
[[vk::binding(18, 0)]] Texture2D<float4> shares;
[[vk::binding(19, 0)]] RWTexture2D<float4> scatteredLight;
[[vk::binding(20, 0)]] RWTexture2D<float4> mirroredLight;

float4 lightOn<let LIGHT_SEEPS : bool>(uint2 layer, uint way, float2 at, float3 along, float most, inout Chance chance)
{
    Surface surface = coveredBy<true, true>(layer, at, along).surface;
    float3 toward = normalize(along);

    surface.transmission = 0.0;
    surface.polish = 0;

    Lobes lobes = lobesOf(surface, -toward);
    float mirrored = max(lobes.reflected, 1e-3);

    lobes.through = 0.0;
    lobes.oftenThrough = 0.0;
    lobes.sheen = 0.0;
    lobes.shareOfSheen = 0.0;

    if (way == SCATTERS)
    {
        lobes.diffuse = 1.0;
        lobes.specular = 0.0;
        lobes.brightened = 1.0;
        lobes.shareOfSpecular = 0.0;
    }
    else
    {
        lobes.diffuse = 0.0;
        lobes.shareOfSpecular = 1.0;
    }

    float3 light = arrivingAt(surface, lobes, max(frame.candidates / 2, 1), chance);
    float far = FARTHEST_HIT;
    Scattered next = scattered(surface, lobes, chance);

    if (frame.bounces > 0 && any(next.weight > 0.0))
    {
        Along gathered = gatheredAlong<LIGHT_SEEPS>(
            leaving(NO_WATER, surface, next, dot(surface.place, frame.forward)),
            frame.bounces - 1,
            chance);
        float3 found = sound(next.weight * gathered.light, MOST_LIGHT);

        light += found * min(1.0, most / max(luminance(found), 1e-6));
        far = min(gathered.far, FARTHEST_HIT);
    }

    return float4(sound(way == SCATTERS ? light : light / mirrored, MOST_LIGHT), far);
}

void glints<let LIGHT_SEEPS : bool>(uint3 thread)
{
    uint2 block = thread.xy;

    if (any(block >= (frame.size + 1) / 2))
    {
        return;
    }

    uint2 pixel = theOneOfFour(block);
    float4 share = shares[pixel];

    scatteredLight[block] = NOT_TRACED;
    mirroredLight[block] = NOT_TRACED;

    if (all(share <= 0.0))
    {
        return;
    }

    float2 at = float2(pixel) + 0.5 - frame.jitter;
    float3 along = throughPixel(at);
    Layers layers = layersBefore(pixel, seen[pixel], at, along);
    Chance chance = Chance.of(pixel, frame.index, 6);
    uint way = chance.one() < chanceToScatter(share) ? SCATTERS : MIRRORS;
    float most = frame.brightest / max(shownBy(metered[uint2(0, 0)].g), 1e-6);
    float4 light = toTheNearestHalf(lightOn<LIGHT_SEEPS>(layers.chosen[way], way, at, along, most, chance));

    if (way == SCATTERS)
    {
        scatteredLight[block] = light;
    }
    else
    {
        mirroredLight[block] = light;
    }

    tallysTheRays(pixel);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    glints<false>(thread);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void seepingMain(uint3 thread : SV_DispatchThreadID)
{
    glints<true>(thread);
}

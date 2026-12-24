import shared.cloud;
import shared.resolving;
import shared.fog;
import shared.pictured;
import shared.viewed;
import shared.shape;
import shared.wanting;
import shared.wearing;
import shared.world;

[[vk::binding(5, 0)]] Texture2D<uint2> seen;
[[vk::binding(6, 0)]] RWTexture2D<float4> diffuse;
[[vk::binding(7, 0)]] RWTexture2D<float4> specular;
[[vk::binding(8, 0)]] RWTexture2D<float4> glow;
[[vk::binding(9, 0)]] RWTexture2D<float4> facing;
[[vk::binding(10, 0)]] RWTexture2D<float> away;
[[vk::binding(11, 0)]] RWTexture2D<float4> motion;
[[vk::binding(66, 0)]] RWTexture2D<uint> sheens;
[[vk::binding(68, 0)]] RWTexture2D<uint2> seepings;
[[vk::binding(72, 0)]] RWTexture2D<uint2> polishes;

static const float MOST_IN_A_HALF = 60000.0;
static const float DEEP_IN_THE_CLOUDS = 0.3;

float4 whereTheSkyWas(float3 along)
{
    Crossing crossing = crossingTheClouds(0.0, normalize(along), WITHOUT_END);

    if (frame.clouds.there == 0 || !crossing.isAny())
    {
        return float4(along, 0.0);
    }

    float far = lerp(crossing.near, crossing.far, DEEP_IN_THE_CLOUDS);
    float3 drifted = float3(frame.clouds.drifted.x, 0.0, frame.clouds.drifted.y);

    return float4(normalize(along) * max(far, 1.0) - drifted, 1.0);
}

float radiansOfTheSkyIn(Surface surface)
{
    float alpha = surface.transmission > 0.0 ? 0.0 : surface.roughnessOfTheSmoothest() * surface.roughnessOfTheSmoothest();

    return max(frame.angleOfAPixel, alpha * RADIANS_MIRRORED_FOR_AN_ALPHA);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    resolves<false, false>(thread.xy);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void decalledMain(uint3 thread : SV_DispatchThreadID)
{
    resolves<true, false>(thread.xy);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void weatheredMain(uint3 thread : SV_DispatchThreadID)
{
    resolves<true, true>(thread.xy);
}

void resolves<let SHOWS_DECALS : bool, let SHOWS_WEATHER : bool>(uint2 pixel)
{
    if (any(pixel >= frame.size))
    {
        return;
    }

    uint2 found = seen[pixel];
    float2 at = float2(pixel) + 0.5 - frame.jitter;
    float3 along = throughPixel(at);

    takesItsTurnToTell(pixel);

    if (found.x == 0)
    {
        float4 before = mul(frame.clipFromWorldBefore, whereTheSkyWas(along));

        diffuse[pixel] = 0.0;
        specular[pixel] = 0.0;
        glow[pixel] = 0.0;
        facing[pixel] = 0.0;
        away[pixel] = 0.0;
        motion[pixel] = before.w > 0.0
            ? float4((before.xy / before.w * 0.5 + 0.5) * float2(frame.size) - at, 0.0, 0.0)
            : float4(0.0);
        tellsHowFineTheSkyIsWanted(frame.angleOfAPixel, BY_PIXELS);

        if (frame.sheens != 0)
        {
            sheens[pixel] = 0;
        }

        if (frame.seeps != 0)
        {
            seepings[pixel] = 0;
        }

        if (frame.polished != 0)
        {
            polishes[pixel] = 0;
        }

        return;
    }

    Covered covered = coveredBy<SHOWS_DECALS, SHOWS_WEATHER>(found, at, along);
    Surface surface = covered.surface;

    tellsWhatAPixelWants(covered.material, covered.laying);
    tellsHowFineTheSkyIsWanted(radiansOfTheSkyIn(surface), BY_RAYS);

    surface.partsWithWhatSeeps(metresOfAShownPixel(length(surface.place)));

    diffuse[pixel] = float4(surface.diffuse, transmissionOf(surface));
    specular[pixel] = float4(surface.specular, surface.roughnessOfTheSmoothest());
    glow[pixel] = float4(
        min(surface.glow, MOST_IN_A_HALF),
        found.y < covered.instance.coarseFrom
            ? surface.bulge
            : -(surface.bulge + metresOfAShownPixel(length(surface.place))));
    facing[pixel] = float4(folded(surface.normal), folded(surface.facing));
    away[pixel] = dot(surface.place, frame.forward);
    motion[pixel] = float4(covered.moved(at), 0.0);

    if (frame.sheens != 0)
    {
        sheens[pixel] = surface.sheen;
    }

    if (frame.seeps != 0)
    {
        seepings[pixel] = surface.seeps;
    }

    if (frame.polished != 0)
    {
        polishes[pixel] = surface.polishBesideTheSmoothest();
    }
}

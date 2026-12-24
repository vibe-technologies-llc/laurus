import shared.buffered;
import shared.chance;
import shared.filled;
import shared.fog;
import shared.gazing;
import shared.haze;
import shared.lighting;
import shared.mapped;
import shared.overcast;
import shared.scattering;
import shared.shape;
import shared.viewed;
import shared.world;

static const uint STREAM_OF_WHAT_IS_BEYOND = 22;
static const uint PANES_SEEN_THROUGH = 6;

[[vk::binding(20, 0)]] RWTexture2D<float4> beheld;

float3 sunByARay(Surface surface, Lobes lobes, inout Chance chance)
{
    float3 toward = somewhereInTheSun(chance);

    if (!surface.mayBeLitFrom(toward) || dot(surface.normal, toward) <= 0.0)
    {
        return 0.0;
    }

    return sunlightAt(surface.place)
        * scatteredBy(lobes, toward)
        * reaching(surface.leftToward(toward), toward, WITHOUT_END, chance);
}

struct ThroughGlass<let STAINED : bool> : IMetByAGaze
{
    float3 skyFrom(float3 from, float3 along, inout Chance chance)
    {
        return skySeenFrom(from, along, skyFromAt(from, along, frame.angleOfAPixel) + sunToward(from, along));
    }

    Known knownAt(Reached reached, float3 along, Material material)
    {
        return Known.nothing();
    }

    float3 fogOfTheLampsAlong(float3 from, float3 along, float reach, float width, inout Chance chance)
    {
        return 0.0;
    }

    float glowLeftToIt(Instance instance, Triangle triangle, uint number, float3 along, float far)
    {
        return 1.0;
    }

    float3 lightOn(Filling filling, Surface surface, Lobes lobes, float far, inout Chance chance)
    {
        float3 seen = onTheScreen(surface.place);
        uint2 pixel = uint2(clamp(seen.xy, 0.0, float2(frame.size) - 1.0));

        return sunByARay(surface, lobes, chance)
            + fromTheLampsPast<STAINED>(filling.passedDownTo(surface.place), pixel, 1.0 / seen.z, surface, lobes)
            + fromAround(surface, lobes, far).light;
    }
};

float3 foundBeyond<let STAINED : bool>(uint2 pixel)
{
    float far = away[pixel];
    float3 through = throughPixel(float2(pixel) + 0.5 - frame.jitter);
    float3 along = normalize(through);
    Surface surface = surfaceAt(pixel, through * far);
    bool isGrazed = isGrazedByTheSun(surface);

    if (!isGrazed && surface.transmission <= 0.0)
    {
        return 0.0;
    }

    Lobes lobes = lobesOf(surface, -along);
    Chance chance = Chance.of(pixel, frame.index, STREAM_OF_WHAT_IS_BEYOND);
    float3 found = isGrazed ? sunByARay(surface, lobes, chance) : float3(0.0);

    if (lobes.through >= LEAST_LET_THROUGH)
    {
        Surface filled = filledSurfaceAt(pixel, surface.place);

        Gaze gaze = Gaze.throughTheAir(surface.place, along, frame.angleOfAPixel * far);

        if (gaze.goesInto(filled, lobes, chance))
        {
            ThroughGlass<STAINED> met = {};

            found += seenAlong<ThroughGlass<STAINED>, STAINED>(met, gaze, PANES_SEEN_THROUGH, chance);
        }
    }

    return found;
}

void looks<let STAINED : bool>(uint2 pixel)
{
    if (any(pixel >= frame.size))
    {
        return;
    }

    beheld[pixel] = float4(away[pixel] > 0.0 ? sound(foundBeyond<STAINED>(pixel), MOST_LIGHT) : float3(0.0), 1.0);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    looks<false>(thread.xy);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void stainedMain(uint3 thread : SV_DispatchThreadID)
{
    looks<true>(thread.xy);
}

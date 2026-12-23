import shared.buffered;
import shared.chance;
import shared.wearing;
import shared.weathering;
import shared.filled;
import shared.fog;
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
static const float LEAST_LET_THROUGH = 0.005;
static const float LEAST_FOG_SEEN = 0.004;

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

struct Filling
{
    float3 surface;
    float3 outward;
    float3 absorbed;
    bool isInside;

    static Filling by(Surface surface)
    {
        Filling filling;

        filling.surface = surface.place;
        filling.outward = surface.within ? -surface.facing : surface.facing;
        filling.isInside = surface.solid && !surface.within;
        filling.absorbed = filling.isInside ? surface.absorbed : float3(0.0);

        return filling;
    }

    float3 passedOver(float metres)
    {
        return exp(-absorbed * metres);
    }

    float3 passedDownTo(float3 place)
    {
        return passedOver(isInside ? max(dot(surface - place, outward), 0.0) : 0.0);
    }
};

float3 givenBackWithin<let STAINED : bool>(Filling filling, Surface surface, Lobes lobes, float far, inout Chance chance)
{
    float3 seen = onTheScreen(surface.place);
    uint2 pixel = uint2(clamp(seen.xy, 0.0, float2(frame.size) - 1.0));

    return sunByARay(surface, lobes, chance)
        + fromTheLampsPast<STAINED>(filling.passedDownTo(surface.place), pixel, 1.0 / seen.z, surface, lobes)
        + fromAround(surface, lobes, far).light;
}

float3 fogSeenFrom<let STAINED : bool>(float3 from, float3 along, float reach)
{
    if (!thereIsFog())
    {
        return 0.0;
    }

    Met met = metInTheMiddle(from, along, reach);

    if (met.share <= LEAST_FOG_SEEN)
    {
        return 0.0;
    }

    return met.colour() * scatteredWithoutLamps<STAINED>(met, from + along * met.far, along) * met.share;
}

float3 skySeenFrom(float3 from, float3 along)
{
    float3 sky = skyFromAt(from, along, frame.angleOfAPixel) + sunToward(from, along);

    return frame.clouds.there != 0 ? skyThroughTheClouds(from, along, sky, false, 0.5) : sky;
}

float3 seenThrough<let STAINED : bool>(Surface surface, Lobes lobes, float width, inout Chance chance)
{
    float3 along = -lobes.from;
    float3 through = 1.0;
    float3 found = 0.0;

    for (uint pane = 0; pane < PANES_SEEN_THROUGH; pane++)
    {
        float3 toward = passingInto(surface, lobes, chance);
        bool isTurnedBack = all(toward == 0.0);

        through *= isTurnedBack ? float3(1.0) : surface.tintsWhatPasses() * lobes.through;
        along = isTurnedBack ? reflect(along, surface.normal) : toward;

        if (luminance(through) < LEAST_LET_THROUGH)
        {
            return found;
        }

        float3 from = surface.leftFrom(!isTurnedBack);
        Filling filling = Filling.by(surface);

        if (isTurnedBack)
        {
            filling.isInside = true;
            filling.absorbed = surface.absorbed;
        }

        Struck hit = struck(from, along, width, chance);
        float reach = hit.anything ? hit.far : metresOfNothing(from, along);

        if (filling.isInside)
        {
            through *= filling.passedOver(reach);
        }
        else
        {
            Hazed air = hazedAlong(from, along, reach);

            found += hit.anything ? through * air.light : float3(0.0);
            found += through * fogSeenFrom<STAINED>(from, along, reach);
            through *= (hit.anything ? air.passed : float3(1.0)) * clearOver(from, along, reach);
        }

        if (!hit.anything)
        {
            return found + through * skySeenFrom(from, along);
        }

        Instance instance = instances[hit.instance];
        Material material = tinted(materials[instance.material], instance, hit.triangle, hit.between);
        Triangle triangle = triangleOf(instance, hit.triangle);
        Reached reached = reachedIn(instance, triangle, hit.between);
        Bared bared;

        width += frame.angleOfAPixel * hit.far;
        surface = surfaceOf(instance, reached, material, layingAlong(instance, hit, reached, width, along), -along, bared);
        wearsItsDecals(
            surface,
            bared,
            hit.instance,
            Footprint.ofARay(width / max(abs(dot(surface.facing, along)), 0.1)),
            -along);
        wearsTheWeather(surface, bared, hit.instance, width / max(abs(dot(surface.facing, along)), 0.1), -along);
        lobes = lobesOf(surface, -along);
        found += through * (surface.glow + givenBackWithin<STAINED>(filling, surface, lobes, hit.far, chance));

        if (lobes.through < LEAST_LET_THROUGH)
        {
            return found;
        }
    }

    return found;
}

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

        found += seenThrough<STAINED>(filled, lobes, frame.angleOfAPixel * far, chance);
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

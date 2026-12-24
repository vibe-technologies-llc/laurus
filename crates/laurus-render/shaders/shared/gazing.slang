module gazing;

import shared.chance;
import shared.haze;
import shared.lighting;
import shared.mapped;
import shared.overcast;
import shared.scattering;
import shared.shape;
import shared.viewed;
import shared.wearing;
import shared.weathering;
import shared.world;

public static const float LEAST_LET_THROUGH = 0.005;

public struct Filling
{
    public float3 surface;
    public float3 outward;
    public float3 absorbed;
    public bool isInside;

    public static Filling air()
    {
        Filling filling;

        filling.surface = 0.0;
        filling.outward = float3(0.0, 1.0, 0.0);
        filling.absorbed = 0.0;
        filling.isInside = false;

        return filling;
    }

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

    public float3 passedDownTo(float3 place)
    {
        return passedOver(isInside ? max(dot(surface - place, outward), 0.0) : 0.0);
    }
};

public float3 skySeenFrom(float3 from, float3 along, float3 found)
{
    return frame.clouds.there != 0 ? skyThroughTheClouds(from, along, found, false, 0.5) : found;
}

public struct Known
{
    public float3 light;
    public float share;

    public static Known nothing()
    {
        Known known;

        known.light = 0.0;
        known.share = 0.0;

        return known;
    }
};

public interface IMetByAGaze
{
    float3 skyFrom(float3 from, float3 along, inout Chance chance);
    Known knownAt(Reached reached, float3 along, Material material);
    float3 fogOfTheLampsAlong(float3 from, float3 along, float reach, float width, inout Chance chance);
    float glowLeftToIt(Instance instance, Triangle triangle, uint number, float3 along, float far);
    float3 lightOn(Filling filling, Surface surface, Lobes lobes, float far, inout Chance chance);
};

public struct Gaze
{
    public float3 from;
    public float3 along;
    public float3 through;
    public float width;
    public float gone;
    public Filling filling;

    public static Gaze throughTheAir(float3 from, float3 along, float width)
    {
        Gaze gaze;

        gaze.from = from;
        gaze.along = along;
        gaze.through = 1.0;
        gaze.width = width;
        gaze.gone = 0.0;
        gaze.filling = Filling.air();

        return gaze;
    }

    [mutating]
    public bool goesInto(Surface surface, Lobes lobes, inout Chance chance)
    {
        float3 toward = passingInto(surface, lobes, chance);
        bool isTurnedBack = all(toward == 0.0);

        through *= isTurnedBack ? float3(1.0) : surface.tintsWhatPasses() * lobes.through;
        along = isTurnedBack ? reflect(along, surface.normal) : toward;
        from = surface.leftFrom(!isTurnedBack);
        filling = Filling.by(surface);

        if (isTurnedBack)
        {
            filling.isInside = true;
            filling.absorbed = surface.absorbed;
        }

        return luminance(through) >= LEAST_LET_THROUGH;
    }
};

public float3 seenAlong<T : IMetByAGaze, let STAINED : bool>(T met, Gaze first, uint most, inout Chance chance)
{
    Gaze gaze = first;
    float3 found = 0.0;

    for (uint pane = 0; pane < most; pane++)
    {
        float3 along = gaze.along;
        Struck hit = struck(gaze.from, along, gaze.width, chance);
        float reach = hit.anything ? hit.far : metresOfNothing(gaze.from, along);

        if (gaze.filling.isInside)
        {
            gaze.through *= gaze.filling.passedOver(reach);
        }
        else
        {
            Before before = Before.along<STAINED>(gaze.from, along, reach, !hit.anything);

            found += gaze.through
                * (before.light + met.fogOfTheLampsAlong(gaze.from, along, reach, gaze.width, chance));
            gaze.through *= before.passes;
        }

        if (!hit.anything)
        {
            return found + gaze.through * met.skyFrom(gaze.from, along, chance);
        }

        Instance instance = instances[hit.instance];
        Material material = tinted(materials[instance.material], instance, hit.triangle, hit.between);
        Triangle triangle = triangleOf(instance, hit.triangle);
        Reached reached = reachedIn(instance, triangle, hit.between);
        Known known = met.knownAt(reached, along, material);

        found += gaze.through * known.light * known.share;
        gaze.through *= 1.0 - known.share;

        if (known.share >= 1.0)
        {
            return found;
        }

        gaze.width += frame.angleOfAPixel * hit.far;
        gaze.gone += hit.far;

        Bared bared;
        Surface surface = surfaceOf(
            instance,
            reached,
            material,
            layingAlong(instance, hit, reached, gaze.width, along),
            -along,
            bared);
        float across = gaze.width / max(abs(dot(surface.facing, along)), 0.1);

        wearsItsDecals(surface, bared, hit.instance, Footprint.ofARay(across), -along);
        wearsTheWeather(surface, bared, hit.instance, across, -along);

        Lobes lobes = lobesOf(surface, -along);

        if (any(surface.glow > 0.0))
        {
            found += gaze.through
                * surface.glow
                * met.glowLeftToIt(instance, triangle, hit.triangle, along, gaze.gone);
        }

        found += gaze.through * met.lightOn(gaze.filling, surface, lobes, hit.far, chance);

        if (lobes.through < LEAST_LET_THROUGH || !gaze.goesInto(surface, lobes, chance))
        {
            return found;
        }
    }

    return found;
}

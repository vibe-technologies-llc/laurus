module reservoir;

import shared.drawing;
import shared.lighting;
import shared.scattering;
import shared.shape;
import shared.shedding;
import shared.world;

static const float STEPS_OF_A_HALF_WORD = 65535.0;
static const float MOST_A_HALF_HOLDS = 65504.0;

public struct Reservoir
{
    public uint light;
    public uint at;
    public float weight;
    public uint strengthAndCount;

    public static Reservoir none()
    {
        Reservoir held;

        held.light = NO_LIGHT;
        held.at = 0;
        held.weight = 0.0;
        held.strengthAndCount = 0;

        return held;
    }

    [mutating]
    public void holds(float strength, float count)
    {
        strengthAndCount = packHalf2x16(float2(min(strength, MOST_A_HALF_HOLDS), count));
    }

    public float strength()
    {
        return unpackHalf2x16ToFloat(strengthAndCount).x;
    }

    public float count()
    {
        return unpackHalf2x16ToFloat(strengthAndCount).y;
    }
};

public struct Wanted
{
    public float3 light;
    public float3 toward;
    public float far;
    public float strength;

    public static Wanted nothing()
    {
        Wanted wanted;

        wanted.light = 0.0;
        wanted.toward = float3(0.0, 1.0, 0.0);
        wanted.far = 0.0;
        wanted.strength = 0.0;

        return wanted;
    }
};

public uint packedChance(float2 two)
{
    uint2 steps = uint2(saturate(two) * STEPS_OF_A_HALF_WORD + 0.5);

    return steps.x | (steps.y << 16);
}

public float2 unpackedChance(uint two)
{
    return float2(float(two & 0xffff), float(two >> 16)) / STEPS_OF_A_HALF_WORD;
}

Wanted wantedFrom(Offered offered, float heeded, Surface surface, Lobes lobes)
{
    if (offered.densityOfASpot <= 0.0 || !surface.mayBeLitFrom(offered.toward))
    {
        return Wanted.nothing();
    }

    Wanted wanted;

    wanted.light = offered.light * (heeded / offered.densityOfASpot);
    wanted.toward = offered.toward;
    wanted.far = offered.far;
    wanted.strength = luminance(wanted.light * scatteredBy(lobes, offered.toward));

    return wanted;
}

public Wanted wantedOfWhatWasDrawn(Drawn drawn, uint at, Surface surface, Lobes lobes)
{
    Offered offered = offeredByWhatWasDrawn(drawn, unpackedChance(at), Catching.onAPixel(surface.place, surface.facing));

    float heeded = offered.hasAnArea
        ? heededAsALight(
            drawn.share,
            offered.densityOfASpot,
            densityOf(lobes, offered.toward))
        : 1.0;

    return wantedFrom(offered, heeded, surface, lobes);
}

public Wanted wantedOf(Reservoir held, Surface surface, Lobes lobes)
{
    if (held.light == NO_LIGHT)
    {
        return Wanted.nothing();
    }

    Light light = lights[held.light];
    Offered offered = offeredBy(light, unpackedChance(held.at), Catching.onAPixel(surface.place, surface.facing));
    float heeded = 1.0;

    if (offered.hasAnArea)
    {
        float byChance = densityOf(lobes, offered.toward);

        if (!isSeldomFound(byChance, offered.densityOfASpot))
        {
            heeded = heededAsALight(
                shareOfTheTriangle(instances[light.source], light.triangle, surface.stands()),
                offered.densityOfASpot,
                byChance);
        }
    }

    return wantedFrom(offered, heeded, surface, lobes);
}

public struct Choosing
{
    public Reservoir chosen;
    public float strength;
    public float together;

    public static Choosing nothing()
    {
        Choosing choosing;

        choosing.chosen = Reservoir.none();
        choosing.strength = 0.0;
        choosing.together = 0.0;

        return choosing;
    }

    [mutating]
    public bool weighs(Reservoir held, float strength, float weight, float chance)
    {
        if (!(weight > 0.0) || !isfinite(weight))
        {
            return false;
        }

        together += weight;

        if (chance * together >= weight)
        {
            return false;
        }

        chosen = held;
        this.strength = strength;

        return true;
    }

    public Reservoir settledAs(float count)
    {
        Reservoir settled = chosen;

        settled.weight = strength > 0.0 ? together / strength : 0.0;
        settled.holds(strength, count);

        return settled;
    }
};

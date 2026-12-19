module reservoir;

import shared.drawing;
import shared.lighting;
import shared.scattering;
import shared.shape;
import shared.world;

static const float STEPS_OF_A_HALF_WORD = 65535.0;

public struct Reservoir
{
    public uint light;
    public uint at;
    public float weight;
    public float count;
};

public struct Wanted
{
    public float3 light;
    public float3 toward;
    public float far;
    public float strength;

    static Wanted nothing()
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
    Offered offered = offeredByWhatWasDrawn(drawn, unpackedChance(at), surface.place);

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
    Offered offered = offeredBy(light, unpackedChance(held.at), surface.place);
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
    public float count;

    public static Choosing nothing()
    {
        Choosing choosing;

        choosing.chosen.light = NO_LIGHT;
        choosing.chosen.at = 0;
        choosing.chosen.weight = 0.0;
        choosing.chosen.count = 0.0;
        choosing.strength = 0.0;
        choosing.together = 0.0;
        choosing.count = 0.0;

        return choosing;
    }

    [mutating]
    public bool weighs(Reservoir held, float strength, float weight, float count, float chance)
    {
        this.count += count;
        together += weight;

        if (!(weight > 0.0) || chance * together >= weight)
        {
            return false;
        }

        chosen.light = held.light;
        chosen.at = held.at;
        this.strength = strength;

        return true;
    }

    public Reservoir settledOver(float over)
    {
        Reservoir settled = chosen;

        settled.weight = strength > 0.0 && over > 0.0 ? together / (over * strength) : 0.0;
        settled.count = count;

        return settled;
    }
};

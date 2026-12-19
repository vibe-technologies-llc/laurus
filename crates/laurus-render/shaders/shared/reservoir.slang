module reservoir;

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
    public float share;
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

public Wanted wantedOf(Reservoir held, Surface surface, Lobes lobes)
{
    Wanted wanted;

    wanted.light = 0.0;
    wanted.toward = float3(0.0, 1.0, 0.0);
    wanted.far = 0.0;
    wanted.strength = 0.0;
    wanted.share = 1.0;

    if (held.light == NO_LIGHT)
    {
        return wanted;
    }

    Offered offered = offeredBy(held.light, unpackedChance(held.at), surface.place);

    if (offered.density <= 0.0 || !surface.mayBeLitFrom(offered.toward))
    {
        return wanted;
    }

    wanted.light = offered.light;
    wanted.toward = offered.toward;
    wanted.far = offered.far;

    if (offered.hasAnArea)
    {
        wanted.light *= heeded(offered.density, densityOf(lobes, offered.toward));
    }

    wanted.share = lights[held.light].share;
    wanted.light *= wanted.share / offered.density;
    wanted.strength = luminance(wanted.light * scatteredBy(lobes, offered.toward));

    return wanted;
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

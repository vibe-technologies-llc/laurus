module bounce;

import shared.scattering;
import shared.shape;
import shared.world;

static const float STEPS_OF_A_SIGNED_HALF_WORD = 32767.0;
static const float WANTED_FROM_ANYWHERE = 0.05;
static const float MOST_STRETCHED = 10.0;

public struct Bounce
{
    public float3 place;
    public uint facing;
    public uint light;
    public uint lightAndCount;
    public float weight;
    public float strength;

    public static Bounce none()
    {
        Bounce bounce;

        bounce.place = 0.0;
        bounce.facing = 0;
        bounce.light = 0;
        bounce.lightAndCount = 0;
        bounce.weight = 0.0;
        bounce.strength = 0.0;

        return bounce;
    }

    [mutating]
    public void holds(float3 found, float count)
    {
        light = packHalf2x16(found.rg);
        lightAndCount = packHalf2x16(float2(found.b, count));
    }

    public float3 arriving()
    {
        return float3(unpackHalf2x16ToFloat(light), unpackHalf2x16ToFloat(lightAndCount).x);
    }

    public float count()
    {
        return unpackHalf2x16ToFloat(lightAndCount).y;
    }

    public float3 normal()
    {
        int2 steps = int2(int(facing << 16) >> 16, int(facing) >> 16);

        return unfolded(float2(steps) / STEPS_OF_A_SIGNED_HALF_WORD);
    }

    [mutating]
    public void faces(float3 direction)
    {
        int2 steps = int2(round(folded(direction) * STEPS_OF_A_SIGNED_HALF_WORD));

        facing = (uint(steps.x) & 0xffff) | (uint(steps.y) << 16);
    }
};

public float3 reusedBy(Surface surface, Lobes lobes, float3 toward)
{
    return mirrorsSharply(surface)
        ? softOf(lobes, toward) + dulledOf(lobes, toward)
        : scatteredBy(lobes, toward);
}

float3 wantedFromAnywhere(Lobes lobes)
{
    return (lobes.diffuse + lobes.specular + lobes.sheen + lobes.coatWhole) * WANTED_FROM_ANYWHERE;
}

public float strengthOf(Bounce bounce, Surface surface, Lobes lobes)
{
    if (bounce.weight <= 0.0)
    {
        return 0.0;
    }

    float3 toward = normalize(bounce.place - surface.place);

    return surface.mayReach(toward)
        ? luminance(bounce.arriving() * (reusedBy(surface, lobes, toward) + wantedFromAnywhere(lobes)))
        : 0.0;
}

public float stretchedBetween(Bounce bounce, float3 theirs, float3 ours)
{
    float3 normal = bounce.normal();
    float3 fromThem = theirs - bounce.place;
    float3 fromUs = ours - bounce.place;
    float theirSquare = dot(fromThem, fromThem);
    float ourSquare = dot(fromUs, fromUs);
    float theirCosine = abs(dot(normal, fromThem)) / sqrt(theirSquare);
    float ourCosine = abs(dot(normal, fromUs)) / sqrt(ourSquare);
    float stretched = ourCosine * theirSquare / max(theirCosine * ourSquare, 1e-12);

    return stretched > MOST_STRETCHED || stretched < 1.0 / MOST_STRETCHED ? 0.0 : stretched;
}

public struct Merging
{
    public Bounce chosen;
    public float strength;
    public float together;

    public static Merging nothing()
    {
        Merging merging;

        merging.chosen = Bounce.none();
        merging.strength = 0.0;
        merging.together = 0.0;

        return merging;
    }

    [mutating]
    public bool weighs(Bounce bounce, float strength, float weight, float chance)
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

        chosen = bounce;
        this.strength = strength;

        return true;
    }

    public Bounce settledAs(float count)
    {
        Bounce settled = chosen;

        settled.weight = strength > 0.0 ? together / strength : 0.0;
        settled.strength = strength;
        settled.holds(chosen.arriving(), count);

        return settled;
    }
};

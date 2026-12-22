module laidover;

import generated.stillness;
import shared.viewed;

public static const uint NO_THING = 0xffffffff;
public static const uint MOST_OVER_A_PLACE = 8;

static const uint FALLS_ON_SCENERY = 1;
static const uint FALLS_ON_ONE_THING = 2;
static const uint BITS_OF_A_LAYER = 16;
static const uint ONE_LAYER = (1 << BITS_OF_A_LAYER) - 1;

public struct Decal
{
    public float3x4 withinFromWorld;
    public float4 colour;
    public float4 strengths;
    public float roughness;
    public float metalness;
    public float cosineItIsWholeAt;
    public float cosineItIsGoneAt;
    public float fadesOver;
    public uint material;
    public uint fallsOn;
    public uint thing;

    public float3 within(float3 place)
    {
        return mul(withinFromWorld, float4(place, 1.0));
    }

    public float3 rightward()
    {
        return withinFromWorld[0].xyz;
    }

    public float3 upward()
    {
        return withinFromWorld[1].xyz;
    }

    public bool mayFallOn(uint stillness, uint struck)
    {
        bool isTheThing = struck == thing && struck != NO_THING;

        switch (fallsOn)
        {
            case FALLS_ON_SCENERY:
                return isTheThing || stillness != MOVES;
            case FALLS_ON_ONE_THING:
                return isTheThing;
            default:
                return true;
        }
    }

    public float faded(float deep, float3 normal)
    {
        float leans = dot(normal, normalize(withinFromWorld[2].xyz));
        float byLeaning = smoothstep(cosineItIsGoneAt, cosineItIsWholeAt, leans);
        float byDepth = saturate((1.0 - abs(deep)) / fadesOver);

        return leans > 0.0 ? byLeaning * byDepth : 0.0;
    }
};

public struct Twig
{
    public float3 least;
    public uint after;
    public float3 most;
    public uint layers;

    bool holds(float3 place)
    {
        return all(place >= least) && all(place <= most);
    }
};

[[vk::binding(48, 0)]] public StructuredBuffer<Decal> decals;
[[vk::binding(49, 0)]] StructuredBuffer<Twig> twigs;

public struct Uppermost
{
    uint4 pairs;

    static Uppermost none()
    {
        Uppermost uppermost;

        uppermost.pairs = 0;

        return uppermost;
    }

    public uint at(uint place)
    {
        return (pairs[place / 2] >> (place % 2 * BITS_OF_A_LAYER)) & ONE_LAYER;
    }

    [mutating]
    void takes(uint layer)
    {
        uint falling = layer + 1;

        [unroll]
        for (uint pair = 0; pair < 4; pair++)
        {
            uint higher = pairs[pair] & ONE_LAYER;
            uint lower = pairs[pair] >> BITS_OF_A_LAYER;
            uint first = max(higher, falling);
            uint next = min(higher, falling);

            pairs[pair] = first | (max(lower, next) << BITS_OF_A_LAYER);
            falling = min(lower, next);
        }
    }
};

public float3 amongTheDecals(float3 place)
{
    return place + frame.eyeFromTheDecals;
}

public Uppermost uppermostOver(float3 place, uint stillness, uint struck)
{
    Uppermost found = Uppermost.none();
    uint at = 0;

    while (at < frame.twigsOfTheDecals)
    {
        Twig twig = twigs[at];

        if (!twig.holds(place))
        {
            at = twig.after;

            continue;
        }

        at++;

        uint lowest = twig.layers & ONE_LAYER;

        if (lowest == twig.layers >> BITS_OF_A_LAYER
            && decals[lowest].mayFallOn(stillness, struck)
            && all(abs(decals[lowest].within(place)) <= 1.0))
        {
            found.takes(lowest);
        }
    }

    return found;
}

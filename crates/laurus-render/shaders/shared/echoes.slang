module echoes;

import shared.chance;
import shared.probes;
import shared.shape;

public static const uint RAYS_OF_A_PROBE = 64;
public static const uint AIMED_OF_A_PROBE = 16;
public static const uint ECHOES_OF_A_PROBE = RAYS_OF_A_PROBE + AIMED_OF_A_PROBE;

static const float GOLDEN_TURN = 2.39996323;
static const float MOST_IN_A_HALF = 65504.0;
static const float STEPS_OF_A_FOLD = 65535.0;

public struct Lighting
{
    public float3 firstProbe;
    public float spacing;
    public uint slot;
    public uint chance;
    public float share;
    public float shareOfDepth;
    public uint rounds;
};

public struct Echo
{
    public uint2 light;
    public uint2 sky;

    public static Echo ofARay(float3 light, float3 sky, float cells, bool isBehind, bool isOfTheSky)
    {
        Echo echo;

        light = min(light, MOST_IN_A_HALF);
        sky = min(sky, MOST_IN_A_HALF);
        echo.light = uint2(
            packHalf2x16(light.rg),
            packHalf2x16(float2(light.b, isBehind ? -cells : cells)));
        echo.sky = uint2(packHalf2x16(sky.rg), packHalf2x16(float2(sky.b, isOfTheSky ? 1.0 : 0.0)));

        return echo;
    }

    public static Echo aimed(float3 light, float3 along, bool isOfALamp)
    {
        Echo echo = ofARay(light, 0.0, 0.0, false, false);

        uint2 steps = uint2(round((folded(along) * 0.5 + 0.5) * STEPS_OF_A_FOLD));

        echo.sky = uint2(steps.x | (steps.y << 16), isOfALamp ? 1 : 0);

        return echo;
    }

    public float3 lit()
    {
        return float3(unpackHalf2x16ToFloat(light.x), unpackHalf2x16ToFloat(light.y).x);
    }

    public float3 lastlySky()
    {
        return float3(unpackHalf2x16ToFloat(sky.x), unpackHalf2x16ToFloat(sky.y).x);
    }

    public bool isOfTheSky()
    {
        return unpackHalf2x16ToFloat(sky.y).y > 0.0;
    }

    public float cells()
    {
        return unpackHalf2x16ToFloat(light.y).y;
    }

    public bool isOfALamp()
    {
        return sky.y != 0;
    }

    public float3 along()
    {
        return unfolded(float2(float(sky.x & 0xffff), float(sky.x >> 16)) / STEPS_OF_A_FOLD * 2.0 - 1.0);
    }
};

float3 turnedBy(float4 turn, float3 along)
{
    return along + 2.0 * cross(turn.xyz, cross(turn.xyz, along) + turn.w * along);
}

float4 anyTurn(float3 chance)
{
    float one = sqrt(1.0 - chance.x);
    float other = sqrt(chance.x);
    float2 around = 2.0 * PI * chance.yz;

    return float4(one * sin(around.x), one * cos(around.x), other * sin(around.y), other * cos(around.y));
}

public float3 alongTheRay(uint ray, float4 turn)
{
    float height = 1.0 - (2.0 * float(ray) + 1.0) / float(RAYS_OF_A_PROBE);
    float out = sqrt(max(1.0 - height * height, 0.0));
    float around = GOLDEN_TURN * float(ray);

    return turnedBy(turn, float3(out * cos(around), height, out * sin(around)));
}

public float3 placeOfTheProbe(Lighting lighting, uint probe)
{
    return lighting.firstProbe + float3(cellOfTheProbe(probe)) * lighting.spacing;
}

public float4 turnOfTheProbe(Lighting lighting, uint probe)
{
    Chance chance = Chance.of(uint2(probe, lighting.chance), 0, 15);
    float2 two = chance.two();

    return anyTurn(float3(two, chance.one()));
}

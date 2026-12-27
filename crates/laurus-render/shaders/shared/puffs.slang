module puffs;

import shared.harmonics;
import shared.shape;
import shared.viewed;

public static const uint MOMENTS_OF_A_LIFE = 3;
public static const uint LIGHTS_OF_A_PUFF = 5;
public static const uint TERMS_KEPT_OF_AN_EMITTER = TERMS + 1;
public static const uint NO_PICTURE = 0xffffffff;
public static const uint DEAD = 0xffffffff;
public static const uint LIES = 0x80000000;

static const uint BITS_OF_A_PLACE_IN_LINE = 16;
static const float STEPS_OF_FARNESS = 65534.0;
static const float NEAREST_IN_LINE = 0.01;
static const float DOUBLINGS_IN_LINE = 28.0;

public struct Knot
{
    public float3 at;
    public float ago;
    public float4 turned;
    public float3 blown;
    public float births;
    public float3 lagging;
};

public struct Moment
{
    public float3 colour;
    public float half;
    public float3 glow;
    public float opacity;
};

public struct Emitted
{
    public uint firstPuff;
    public uint puffs;
    public uint firstKnot;
    public uint knots;
    public uint firstBirth;
    public uint seed;
    public float life;
    public float varies;
    public float3 half;
    public uint isABox;
    public float3 falls;
    public float drag;
    public float speed;
    public float cosineOfTheSpread;
    public float swirls;
    public float swirlsPerMetre;
    public float3 swirlsFrom;
    public float swirled;
    public float swirledBefore;
    public float spin;
    public float streaks;
    public float ripe;
    public Moment moments[MOMENTS_OF_A_LIFE];
    public float3 blownSince;
    public float since;
    public float3 laggingNow;
    public float ragged;
    public float3 laggingBefore;
    public uint material;
    public uint2 pages;
    public uint slot;
    public uint remembers;
    public uint course;
    public uint carried;
    public float3 stood;
    public float3 stoodBefore;
    public float4 turned;
    public float4 turnedBefore;
};

public struct Puff
{
    public float3 place;
    public float half;
    public float3 placeBefore;
    public float opacity;
    public float3 streak;
    public float turned;
    public float3 colour;
    public float share;
    public float3 glow;
    public uint emitter;
};

public struct Bathed
{
    public float3 lit[LIGHTS_OF_A_PUFF];
    public float3 glow;
    public float3 before;
};

public uint inLine(float ahead, uint number)
{
    float doublings = log2(max(ahead, NEAREST_IN_LINE) / NEAREST_IN_LINE);
    uint nearness = uint(saturate(1.0 - doublings / DOUBLINGS_IN_LINE) * STEPS_OF_FARNESS);

    return (nearness << BITS_OF_A_PLACE_IN_LINE) | number;
}

public uint numberInLine(uint held)
{
    return held & ((1u << BITS_OF_A_PLACE_IN_LINE) - 1);
}

public float3 rightOfTheView()
{
    return normalize(frame.rightward);
}

public float3 upOfTheView()
{
    return -normalize(frame.downward);
}

public float2 onScreen(float4 clip)
{
    return (clip.xy / clip.w * 0.5 + 0.5) * float2(frame.size);
}

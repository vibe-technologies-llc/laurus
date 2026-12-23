module overhead;

import generated.stillness;
import shared.laidover;
import shared.viewed;
import shared.world;

public static const uint TEXELS_ACROSS = 512;
public static const uint TEXELS_ACROSS_WHAT_MOVES = 128;
public static const uint THINGS_KNOWN = 1024;
public static const uint PLACES_A_THING_MAY_HAVE = 4;
public static const float METRES_NEAR = 0.25;
public static const float METRES_FAR = 2.0;
public static const float NOTHING_OVERHEAD = -1e30;

public static const uint FIRST_FAR = TEXELS_ACROSS * TEXELS_ACROSS;
public static const uint FIRST_OF_WHAT_MOVES = FIRST_FAR * 2;

static const uint BITS_OF_A_THING_KNOWN = 10;
static const float LIFTS = 0.35;
static const float LIFTS_MORE_FAR = 1.5;
static const float LIFTS_MORE_A_METRE_AWAY = 0.01;
static const float LEAST_UPWARD_OF_A_SLOPE = 0.3;
static const float A_WALL_UP_TO = 0.5;
static const float SNOW_KEPT_BY_WHAT_IS_NOT_KNOWN = 0.2;
static const float TEXELS_OUT_OF_A_WALL = 2.5;
static const float TEXELS_OUT_OF_A_WALL_FAR = 1.5;
static const float METRES_THE_FAR_TAKES_OVER = 8.0;
static const float SMOOTHED_OVER = 3.0;

[[vk::binding(60, 0)]] StructuredBuffer<uint> roofs;
[[vk::binding(61, 0)]] StructuredBuffer<Opened> opened;

public struct Opened
{
    public uint thing;
    public float open;
    public float bears;
};

struct Sheet
{
    uint first;
    uint across;
    float metres;
    float2 eye;
    float lifts;
    float outward;

    float highestAt(int2 cell)
    {
        uint2 within = uint2(cell) & (across - 1);

        return asfloat(roofs[first + within.y * across + within.x]) - frame.weather.above;
    }

    float reaches()
    {
        return metres * (float(across / 2) - 4.0);
    }

    float hides(float3 place, float3 facing)
    {
        float isAWall = 1.0 - smoothstep(LEAST_UPWARD_OF_A_SLOPE, A_WALL_UP_TO, facing.y);
        float2 aside = facing.xz * (outward * metres * isAWall);
        float2 at = eye + (place.xz + aside) / metres - 0.5;
        int2 corner = int2(floor(at));
        float2 part = at - floor(at);
        float2 slope = facing.y > LEAST_UPWARD_OF_A_SLOPE ? -facing.xz / facing.y : float2(0.0);
        float hidden = 0.0;

        for (int y = -1; y <= 2; y++)
        {
            float down = y < 0 ? 1.0 - part.y : y > 1 ? part.y : 1.0;

            for (int x = -1; x <= 2; x++)
            {
                float over = x < 0 ? 1.0 - part.x : x > 1 ? part.x : 1.0;
                int2 cell = corner + int2(x, y);
                float2 from = (float2(cell) + 0.5 - eye) * metres - place.xz;
                float above = highestAt(cell) - place.y - max(dot(slope, from), 0.0);

                hidden += saturate((above - lifts) / lifts) * down * over;
            }
        }

        return hidden / (SMOOTHED_OVER * SMOOTHED_OVER);
    }
};

Sheet nearSheet()
{
    Sheet sheet = { 0, TEXELS_ACROSS, METRES_NEAR, frame.weather.eyeNear, LIFTS, TEXELS_OUT_OF_A_WALL };

    return sheet;
}

Sheet farSheet(float away)
{
    Sheet sheet = {
        FIRST_FAR,
        TEXELS_ACROSS,
        METRES_FAR,
        frame.weather.eyeFar,
        LIFTS + LIFTS_MORE_FAR + away * LIFTS_MORE_A_METRE_AWAY,
        TEXELS_OUT_OF_A_WALL_FAR };

    return sheet;
}

Sheet sheetOfWhatMoves()
{
    Sheet sheet = {
        FIRST_OF_WHAT_MOVES,
        TEXELS_ACROSS_WHAT_MOVES,
        METRES_NEAR,
        frame.weather.eyeNear,
        LIFTS,
        0.0 };

    return sheet;
}

float farthestOf(float3 place)
{
    return max(abs(place.x), abs(place.z));
}

public uint placeOfAThing(uint thing, uint turn)
{
    return ((thing * 2654435769u >> (32 - BITS_OF_A_THING_KNOWN)) + turn) & (THINGS_KNOWN - 1);
}

public float hiddenByWhatStands(float3 place, float3 facing)
{
    Sheet near = nearSheet();
    float away = farthestOf(place);
    float isFar = saturate((away - near.reaches()) / METRES_THE_FAR_TAKES_OVER + 1.0);
    float hidden = 0.0;

    if (isFar < 1.0)
    {
        hidden += near.hides(place, facing) * (1.0 - isFar);
    }

    if (isFar > 0.0)
    {
        Sheet far = farSheet(away);
        float isBeyond = saturate((away - far.reaches()) / METRES_THE_FAR_TAKES_OVER + 1.0);

        hidden += isBeyond < 1.0 ? far.hides(place, facing) * (isFar * (1.0 - isBeyond)) : 0.0;
    }

    return hidden;
}

float hiddenByWhatMoves(float3 place, float3 facing)
{
    Sheet moving = sheetOfWhatMoves();

    return farthestOf(place) < moving.reaches() ? moving.hides(place, facing) : 0.0;
}

public float highestOver(float3 place)
{
    Sheet near = nearSheet();
    Sheet moving = sheetOfWhatMoves();
    float away = farthestOf(place);
    Sheet sheet = away < near.reaches() ? near : farSheet(away);
    float highest = sheet.highestAt(int2(floor(sheet.eye + place.xz / sheet.metres)));

    return frame.weather.things > 0 && away < moving.reaches()
        ? max(highest, moving.highestAt(int2(floor(moving.eye + place.xz / moving.metres))))
        : highest;
}

public bool standsAlikeAround(float3 place, float strays, out float high)
{
    Sheet near = nearSheet();
    float2 at = near.eye + place.xz / near.metres - 0.5;
    int2 corner = int2(floor(at));
    float2 part = at - floor(at);
    float4 found = float4(
        near.highestAt(corner),
        near.highestAt(corner + int2(1, 0)),
        near.highestAt(corner + int2(0, 1)),
        near.highestAt(corner + int2(1, 1)));

    high = lerp(lerp(found.x, found.y, part.x), lerp(found.z, found.w, part.x), part.y);

    return max(max(found.x, found.y), max(found.z, found.w)) - min(min(found.x, found.y), min(found.z, found.w)) < strays;
}

Opened keptOf(uint thing)
{
    for (uint turn = 0; turn < PLACES_A_THING_MAY_HAVE; turn++)
    {
        uint place = placeOfAThing(thing, turn);

        if (opened[place].thing == thing)
        {
            return opened[place];
        }
    }

    Opened none = { NO_THING, 0.0, SNOW_KEPT_BY_WHAT_IS_NOT_KNOWN };

    return none;
}

public bool movesByItself(uint instance)
{
    return instances[instance].stillness == MOVES && instances[instance].thing != NO_THING;
}

public float opennessOver(uint instance, float3 place, float3 facing)
{
    if (movesByItself(instance) && frame.weather.things > 0)
    {
        Opened kept = keptOf(instances[instance].thing);
        float open = kept.thing == NO_THING ? 1.0 - hiddenByWhatStands(place, facing) : kept.open;

        return open * (1.0 - hiddenByWhatMoves(place, facing));
    }

    return 1.0 - hiddenByWhatStands(place, facing);
}

public float snowBorneBy(uint instance)
{
    return movesByItself(instance) && frame.weather.things > 0
        ? keptOf(instances[instance].thing).bears
        : 1.0;
}

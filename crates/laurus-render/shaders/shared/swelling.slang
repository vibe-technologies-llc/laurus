module swelling;

import shared.shape;
import shared.surf;

public static const uint MOST_WAVES = 128;
public static const uint TRAINS_OF_A_FRAME = MOST_WAVES + MOST_ROLLERS + 1;
public static const float EVERYWHERE_DEEP = 1e6;
public static const float CARRIES_THE_SHORTER_BY = 2.0;
static const float LIFTS_FROM = 1.0;
static const float LIFTS_WHOLLY_FROM = 2.0;
static const float LINES_A_WAVE_NEEDS = 4.0;
static const float LINES_A_WAVE_IS_LOST_AT = 2.0;

public struct Swell
{
    public float2 right;
    public float2 down;
    public float2 fromTheEye;
    public float2 eyeAt;
    public float half;
    public float high;
    public float highBefore;
    public float strength;
    public float strengthBefore;
    public float finest;
    public float apartByDistance;
    public uint intoBefore;
    public uint linesAcross;
    public uint firstLine;
    public uint shore;

    public float apartAt(float2 at)
    {
        float2 away = abs(at - eyeAt);

        return max(finest, max(away.x, away.y) * apartByDistance);
    }
};

float liftsAt(float aMetre)
{
    return smoothstep(LIFTS_FROM, LIFTS_WHOLLY_FROM, 2.0 * PI / aMetre);
}

public float heightOfTheWaves(
    StructuredBuffer<float4> trains,
    uint first,
    float2 place,
    float strength,
    float between,
    float deep)
{
    float2 carried = 0.0;
    float height = 0.0;

    for (uint number = 0; number < MOST_WAVES; number++)
    {
        float4 train = trains[first + number];
        float aMetre = length(train.xy);
        float metres = 2.0 * PI / aMetre;
        float leans = train.w * strength * openAt(aMetre, deep);

        if (metres <= LIFTS_FROM)
        {
            break;
        }

        if (leans <= 0.0)
        {
            continue;
        }

        float radius = leans / aMetre;
        float sine = sin(dot(train.xy, place + carried) + train.z);
        float held = smoothstep(LINES_A_WAVE_IS_LOST_AT, LINES_A_WAVE_NEEDS, metres / between);

        carried += train.xy / aMetre * (radius * CARRIES_THE_SHORTER_BY * sine);
        height += radius * liftsAt(aMetre) * held * sine;
    }

    return height;
}

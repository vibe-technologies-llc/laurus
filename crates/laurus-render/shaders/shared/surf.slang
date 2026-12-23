module surf;

import shared.shape;

public static const uint MOST_ROLLERS = 6;
public static const uint NO_SHORE = 0xffffffff;
public static const uint WORDS_OF_A_SHORE = 5;
public static const uint WORDS_SHORED = 3;
public static const uint IS_IN_TILES = 0;
public static const uint WORDS_BEFORE_THE_TILES = 6;
public static const uint NO_TILE = 0;
static const float DEEPEST = 60.0;
static const float NEAR_WITHIN = 8.0;
static const float PULLS_DOWN = 9.81;
static const float SHALLOWEST = 0.05;
static const float FASTEST = 6.0;
static const float FEELS_THE_GROUND_FROM = 1.5;
static const float FEELS_IT_WHOLLY_FROM = 0.5;
static const float HIGHEST_FOR_ITS_DEPTH = 0.39;
static const float RUNS_UP_BY = 0.3;
static const float RUNS_UP_AT_MOST = 0.15;
static const float LEAST_HIGH = 1e-4;
static const float HEAPS_UP_AT_MOST = 1.6;
static const float SHARE_TO_LEEWARD = 0.25;
static const float LEEWARD_BELOW = -0.5;
static const float WINDWARD_FROM = 0.7;
static const float PEAKS = 0.15;
static const float PEAKS_MORE_BY = 0.3;
static const float2 PEAKS_OVER = float2(0.2, 1.0);
static const float TOPPLES = 0.45;
static const float2 TOPPLES_OVER = float2(0.6, 1.4);
static const float2 DEEP_AND_NEAR_WITHIN = float2(-3.0, 61.0);
static const float2 LEANS_WITHIN = float2(-2.0, 2.0);
static const uint BENDS = 2;
static const float2 BENDS_A_METRE[BENDS] = { float2(0.131, 0.107), float2(-0.223, 0.291) };
static const float BENDS_BY[BENDS] = { 1.1, 0.6 };
static const float BENDS_APART[BENDS] = { 2.1, 4.3 };
static const float2 GUSTS_A_METRE = float2(0.083, -0.157);
static const float GUSTS_BY = 0.25;
static const float LINES_A_ROLLER_NEEDS = 4.0;
static const float LINES_A_ROLLER_IS_LOST_AT = 2.0;
static const float SHARE_OF_A_FOOTPRINT_IT_IS_SMOOTHED_OVER = 0.35;
static const float2 BREAKS_OVER = float2(0.7, 1.15);
static const float FOAMS_AHEAD_OF_THE_CREST = 0.7;
static const float SECONDS_THE_FOAM_OF_A_WAVE_LASTS = 1.3;
static const float FOAM_LEFT_WHERE_WAVES_BREAK = 0.12;
static const float METRES_FOAM_LIES_ABOUT_WHAT_STANDS = 0.3;
static const float FOAM_A_METRE_OF_WAVE = 5.0;
static const float SHARE_OF_IT_THAT_COMES_AND_GOES = 0.6;

float2 twoWithin(uint word, float2 within)
{
    return lerp(float2(within.x), float2(within.y), float2(word & 0xffff, word >> 16) / 65535.0);
}

public struct Shoreline
{
    public uint across;
    public uint along;
    public float apart;
    public float2 from;

    public static Shoreline read(uint across, uint along, uint apart, uint x, uint z)
    {
        Shoreline line;

        line.across = across;
        line.along = along;
        line.apart = asfloat(apart);
        line.from = float2(asfloat(x), asfloat(z));

        return line;
    }
};

public struct Tiles
{
    public uint2 many;
    public float2 from;
    public float metres;

    public __init(uint across, uint along, uint x, uint z, uint apart)
    {
        many = uint2(across, along);
        from = float2(asfloat(x), asfloat(z));
        metres = asfloat(apart);
    }

    public bool reach(float2 fromTheMiddle)
    {
        float2 on = (fromTheMiddle - from) / metres;

        return all(on >= 0.0) && all(on < float2(many));
    }

    public uint under(float2 fromTheMiddle)
    {
        uint2 on = min(uint2(max((fromTheMiddle - from) / metres, 0.0)), many - 1);

        return on.y * many.x + on.x;
    }
};

public struct Shored
{
    public float arrives;
    public float deep;
    public float near;
    public float2 leans;

    public static Shored open()
    {
        Shored shored = {};

        shored.deep = DEEPEST;
        shored.near = NEAR_WITHIN;

        return shored;
    }

    [mutating]
    public void adds(uint3 words, float weighs)
    {
        float2 second = twoWithin(words.y, DEEP_AND_NEAR_WITHIN);

        arrives += asfloat(words.x) * weighs;
        deep += second.x * weighs;
        near += second.y * weighs;
        leans += twoWithin(words.z, LEANS_WITHIN) * weighs;
    }
};

public struct Along
{
    public uint at[4];
    public float weighs[4];

    public __init(Shoreline line, float2 fromTheMiddle)
    {
        float2 last = float2(line.across - 1, line.along - 1);
        float2 place = clamp((fromTheMiddle - line.from) / line.apart, float2(0.0), last);
        float2 low = max(min(floor(place), last - 1.0), float2(0.0));
        float2 share = place - low;
        uint first = uint(low.y) * line.across + uint(low.x);

        at[0] = first;
        at[1] = first + 1;
        at[2] = first + line.across;
        at[3] = first + line.across + 1;
        weighs[0] = (1.0 - share.x) * (1.0 - share.y);
        weighs[1] = share.x * (1.0 - share.y);
        weighs[2] = (1.0 - share.x) * share.y;
        weighs[3] = share.x * share.y;
    }
};

public struct Blowing
{
    public float2 windward;
    public float gusts;
    public float strength;
};

public struct Surged
{
    public float height;
    public float2 slope;
    public float foam;
};

public float openAt(float aMetre, float deep)
{
    return smoothstep(FEELS_IT_WHOLLY_FROM, FEELS_THE_GROUND_FROM, aMetre * max(deep, 0.0));
}

float seenOf(float metres, float between, float across)
{
    float smoothed = 2.0 * PI / metres * across * SHARE_OF_A_FOOTPRINT_IT_IS_SMOOTHED_OVER;

    return smoothstep(LINES_A_ROLLER_IS_LOST_AT, LINES_A_ROLLER_NEEDS, metres / max(between, 1e-3))
        * exp(-0.5 * smoothed * smoothed);
}

public Surged surgedAt(
    float4 rollers[MOST_ROLLERS],
    Blowing blowing,
    Shored shored,
    float2 fromTheMiddle,
    float between,
    float across)
{
    Surged surged;
    float highs[MOST_ROLLERS];
    float shallow = max(shored.deep, 0.0);
    float goes = min(sqrt(PULLS_DOWN * max(shored.deep, SHALLOWEST)), FASTEST);
    float leaning = length(shored.leans);
    float2 shoreward = leaning > 0.0 ? -shored.leans / leaning : float2(0.0);
    float sheltered = lerp(
        SHARE_TO_LEEWARD,
        1.0,
        smoothstep(LEEWARD_BELOW, WINDWARD_FROM, dot(shoreward, blowing.windward)));
    float gust = 1.0 - GUSTS_BY + GUSTS_BY * sin(dot(GUSTS_A_METRE, fromTheMiddle) + blowing.gusts);
    float shares = min(leaning * goes, 1.0) * sheltered * gust * blowing.strength;
    float squared = 0.0;

    surged.height = 0.0;
    surged.slope = 0.0;
    surged.foam = 0.0;

    for (uint number = 0; number < MOST_ROLLERS; number++)
    {
        float4 roller = rollers[number];
        float open = openAt(roller.w, shallow);
        float heaps = clamp(pow(max(roller.w * shallow, 1e-3), -0.25), 1.0, HEAPS_UP_AT_MOST);

        highs[number] = roller.x * shares * heaps * sqrt(max(1.0 - open * open, 0.0));
        squared += highs[number] * highs[number];
    }

    if (squared <= 0.0)
    {
        return surged;
    }

    float together = sqrt(squared);
    float holds = HIGHEST_FOR_ITS_DEPTH * shallow
        + min(RUNS_UP_BY * together, RUNS_UP_AT_MOST)
        + LEAST_HIGH;
    float steep = together / holds;
    float kept = pow(1.0 + steep * steep * steep * steep, -0.25);
    float peaks = PEAKS + PEAKS_MORE_BY * smoothstep(PEAKS_OVER.x, PEAKS_OVER.y, steep);
    float topples = TOPPLES * smoothstep(TOPPLES_OVER.x, TOPPLES_OVER.y, steep);
    float breaks = smoothstep(BREAKS_OVER.x, BREAKS_OVER.y, steep);
    float trails = 0.0;

    for (uint number = 0; number < MOST_ROLLERS; number++)
    {
        float4 roller = rollers[number];
        float radius = highs[number] * kept;

        if (radius <= 0.0)
        {
            continue;
        }

        float turned = roller.y + roller.z * shored.arrives;
        float2 turns = shored.leans * roller.z;

        for (uint one = 0; one < BENDS; one++)
        {
            float at = dot(BENDS_A_METRE[one], fromTheMiddle) + BENDS_APART[one] * float(number);

            turned += BENDS_BY[one] * sin(at);
            turns += BENDS_A_METRE[one] * (BENDS_BY[one] * cos(at));
        }

        float sine = sin(turned);
        float cosine = cos(turned);
        float warped = turned + peaks * sine + topples * (cosine - 1.0);
        float falls = -sin(warped) * (1.0 + peaks * cosine - topples * sine);
        float seen = seenOf(2.0 * PI * goes / roller.z, between, across);

        surged.height += radius * seen * (cos(warped) + 0.5 * peaks);
        surged.slope += turns * (radius * seen * falls);

        float sinceTheCrest = turned - 2.0 * PI * floor(turned / (2.0 * PI));
        float untilTheNext = 2.0 * PI - sinceTheCrest;
        float trail = max(
            exp(-sinceTheCrest / (roller.z * SECONDS_THE_FOAM_OF_A_WAVE_LASTS)),
            1.0 - smoothstep(0.0, FOAMS_AHEAD_OF_THE_CREST, untilTheNext));

        trails += highs[number] * highs[number] / squared * trail;
    }

    float about = exp(-shored.near / METRES_FOAM_LIES_ABOUT_WHAT_STANDS)
        * saturate(together * FOAM_A_METRE_OF_WAVE)
        * lerp(1.0, trails, SHARE_OF_IT_THAT_COMES_AND_GOES);

    surged.foam = saturate(max(
        breaks * lerp(FOAM_LEFT_WHERE_WAVES_BREAK, 1.0, trails) * saturate(together * FOAM_A_METRE_OF_WAVE),
        about));

    return surged;
}

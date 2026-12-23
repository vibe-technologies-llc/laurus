module running;

import shared.shape;
import shared.foam;

public static const float SECONDS_OF_A_ROUND = 4096.0;
public static const float STEPS_OF_A_SPEED = SECONDS_OF_A_ROUND / METRES_FOAM_COMES_ROUND_AFTER;

static const uint RIPPLES = 28;
static const uint RIPPLES_THAT_STAND = 10;
static const float LONGEST_RIPPLE = 2.6;
static const float LEAST_OF_A_RIPPLE = 0.12;
static const float WEIGHT = 9.81;
static const float LEANS_ON_THE_LEVEL = 0.05;
static const float LEANS_BY_THE_FALL = 0.1;
static const float LEANS_MORE_BY_THE_FALL = 2.2;
static const float STANDS_FOR_A_METRE_A_SECOND = 0.045;
static const float2 STANDING_AS_LONG_AS = float2(0.35, 1.3);
static const float STANDING_TURN_BY = 2.3;
static const float SWINGS_FOR_ITS_LEAN = 1.4;
static const float RADIANS_AT_RANDOM = 40.0;
static const float SMOOTHED_OVER = 0.4;
static const float TURNS_AT_RANDOM = 0.61803398875;
static const float WHITE_FROM = 0.05;
static const float WHOLLY_WHITE_FROM = 0.3;
static const float SPEED_OF_WHITE_WATER = 1.2;
static const float LEAST_OF_A_PATCH = 0.45;
static const float2 PATCHES_ACROSS = float2(0.9, 0.55);
static const float2 PATCHES_ALONG = 2.0 * PI / METRES_FOAM_COMES_ROUND_AFTER * float2(5.0, 13.0);

public struct Ran
{
    public float2 leans;
    public float unseen;
    public float foam;
    public float patch;
    public float2 carried;
};

float seenAcross(float2 aMetre, float2 over, float2 under)
{
    float smoothed = length(float2(dot(aMetre, over), dot(aMetre, under))) * SMOOTHED_OVER;

    return exp(-0.5 * smoothed * smoothed);
}

public Ran ranTo(
    float2 at,
    float2 over,
    float2 under,
    float falls,
    uint stepsOfTheSpeed,
    float partOfTheRound,
    float strength)
{
    Ran ran;
    float speed = float(stepsOfTheSpeed) / STEPS_OF_A_SPEED;
    float gone = frac(partOfTheRound * float(stepsOfTheSpeed)) * METRES_FOAM_COMES_ROUND_AFTER;

    ran.leans = 0.0;
    ran.unseen = 0.0;
    ran.carried = float2(at.x, at.y - gone);

    float leansOnTheWay = strength * (LEANS_ON_THE_LEVEL + LEANS_BY_THE_FALL * falls);
    float leansStanding = strength
        * STANDS_FOR_A_METRE_A_SECOND
        * speed
        * (1.0 + LEANS_MORE_BY_THE_FALL * falls);
    float standing = min(2.0 * PI * speed * speed / WEIGHT, LONGEST_RIPPLE);

    for (uint number = 0; number < RIPPLES; number++)
    {
        bool stands = number < RIPPLES_THAT_STAND;
        float share = frac((float(number) + 0.5) * TURNS_AT_RANDOM);
        float other = frac((float(number) + 0.5) * TURNS_AT_RANDOM * TURNS_AT_RANDOM * 7.0);
        float metres = stands
            ? max(standing * lerp(STANDING_AS_LONG_AS.x, STANDING_AS_LONG_AS.y, share), LEAST_OF_A_RIPPLE)
            : LONGEST_RIPPLE * pow(LEAST_OF_A_RIPPLE / LONGEST_RIPPLE, share);
        float wave = 2.0 * PI / metres;
        float aside = (other - 0.5) * (stands ? STANDING_TURN_BY : 2.0 * PI);
        float2 aMetre;
        float reached;

        if (stands)
        {
            aMetre = wave * float2(sin(aside), cos(aside));
            reached = dot(aMetre, at);
        }
        else
        {
            float rounds = round(wave * cos(aside) * METRES_FOAM_COMES_ROUND_AFTER / (2.0 * PI));
            float beats = round(sqrt(WEIGHT * wave) * SECONDS_OF_A_ROUND / (2.0 * PI));

            aMetre = float2(wave * sin(aside), 2.0 * PI * rounds / METRES_FOAM_COMES_ROUND_AFTER);
            reached = dot(aMetre, at)
                - 2.0 * PI * frac(partOfTheRound * (rounds * float(stepsOfTheSpeed) + beats));
        }

        float leans = stands
            ? leansStanding / sqrt(float(RIPPLES_THAT_STAND))
            : leansOnTheWay / sqrt(float(RIPPLES - RIPPLES_THAT_STAND));
        float seen = seenAcross(aMetre, over, under);

        ran.unseen += 0.5 * leans * leans * (1.0 - seen * seen);
        ran.leans += aMetre / max(length(aMetre), 1e-3) * (leans * SWINGS_FOR_ITS_LEAN * seen * cos(reached + share * RADIANS_AT_RANDOM));
    }

    float2 across = ran.carried.x * PATCHES_ACROSS + float2(0.0, 1.7);
    float2 patches = sin(across + 0.8 * sin(ran.carried.y * PATCHES_ALONG.yx) + ran.carried.y * PATCHES_ALONG);
    ran.patch = lerp(LEAST_OF_A_PATCH, 1.0, 0.5 + 0.25 * (patches.x + patches.y));

    ran.foam = smoothstep(WHITE_FROM, WHOLLY_WHITE_FROM, falls)
        * saturate(speed / SPEED_OF_WHITE_WATER)
        * ran.patch;

    return ran;
}

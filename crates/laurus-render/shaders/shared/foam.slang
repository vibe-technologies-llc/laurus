module foam;

import shared.shape;

public static const float METRES_FOAM_COMES_ROUND_AFTER = 64.0;
static const uint SIZES = 3;
static const int CELLS_ACROSS[SIZES] = { 116, 304, 804 };
static const float SHARES[SIZES] = { 0.45, 0.33, 0.22 };
static const float STEEPNESS_OF_THE_SHARES = 10.0;
static const float THINS_OVER = 0.6;
static const float LEAST_THICK = 0.55;
static const float MADE_OUT_BELOW = 0.05;
static const float NOT_MADE_OUT_FROM = 0.3;
static const float BENDS_BY = 0.06;
static const float2 BENDS_AFTER = METRES_FOAM_COMES_ROUND_AFTER / float2(31.0, 83.0);

uint scrambled(uint word)
{
    word = (word ^ (word >> 16)) * 0x7feb352d;
    word = (word ^ (word >> 15)) * 0x846ca68b;

    return word ^ (word >> 16);
}

public float2 middleOf(int2 cell, int across)
{
    uint2 within = uint2(((cell % across) + across) % across);
    uint word = scrambled(within.x + within.y * uint(across) + uint(across) * 0x9e3779b9);

    return float2(word & 0xffff, word >> 16) / 65536.0;
}

float farFromTheMiddles(float2 place, int across)
{
    float2 at = place / METRES_FOAM_COMES_ROUND_AFTER * float(across);
    int2 cell = int2(floor(at));
    float2 within = at - floor(at);
    float least = 8.0;

    for (int down = -1; down <= 1; down++)
    {
        for (int right = -1; right <= 1; right++)
        {
            int2 aside = int2(right, down);
            float2 away = float2(aside) + middleOf(cell + aside, across) - within;

            least = min(least, dot(away, away));
        }
    }

    return 1.0 - exp(-PI * least);
}

float evenly(float mixed)
{
    return 1.0 / (1.0 + exp(-STEEPNESS_OF_THE_SHARES * (mixed - 0.5)));
}

float2 bent(float2 place)
{
    float2 turned = 2.0 * PI * place.yx;

    return place + BENDS_BY * (sin(turned / BENDS_AFTER.x) + sin(turned / BENDS_AFTER.y + 1.3));
}

public float coveredByFoam(float2 place, float amount, float across)
{
    float thick = lerp(LEAST_THICK, 1.0, saturate(amount));
    float blurred = smoothstep(MADE_OUT_BELOW, NOT_MADE_OUT_FROM, across);

    if (amount <= 0.0 || amount >= 1.0 || blurred >= 1.0)
    {
        return saturate(amount) * thick;
    }

    float2 lies = bent(place);
    float mixed = 0.0;

    for (uint size = 0; size < SIZES; size++)
    {
        mixed += farFromTheMiddles(lies, CELLS_ACROSS[size]) * SHARES[size];
    }

    float laced = saturate((evenly(mixed) - 1.0 + amount * (1.0 + THINS_OVER)) / THINS_OVER);

    return lerp(laced, amount, blurred) * thick;
}

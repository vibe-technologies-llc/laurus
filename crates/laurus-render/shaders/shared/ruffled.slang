module ruffled;

import shared.shape;
import shared.foam;

public static const float METRES_RUFFLES_COME_ROUND_AFTER = 4096.0;
static const uint SIZES_OF_A_RUFFLE = 3;
static const int RUFFLES_ACROSS[SIZES_OF_A_RUFFLE] = { 60, 152, 397 };
static const float SHARES_OF_A_RUFFLE[SIZES_OF_A_RUFFLE] = { 0.5, 0.32, 0.18 };
static const float SMOOTH_BELOW = 0.36;
static const float RUFFLED_FROM = 0.64;
static const float2 LEANS_WHERE_SMOOTH_AND_RUFFLED = float2(0.3, 1.45);
static const float RUFFLED_WHOLLY_BELOW = 0.5;
static const float RUFFLED_BELOW = 1.0;

float heldAt(int2 corner, int across)
{
    return middleOf(corner, across).x;
}

float blownAt(float2 place, int across)
{
    float2 at = place / METRES_RUFFLES_COME_ROUND_AFTER * float(across);
    int2 cell = int2(floor(at));
    float2 within = at - floor(at);

    within = within * within * (3.0 - 2.0 * within);

    float upper = lerp(heldAt(cell, across), heldAt(cell + int2(1, 0), across), within.x);
    float lower = lerp(heldAt(cell + int2(0, 1), across), heldAt(cell + int2(1, 1), across), within.x);

    return lerp(upper, lower, within.y);
}

public float ruffledAt(float2 place)
{
    float blown = 0.0;

    for (uint size = 0; size < SIZES_OF_A_RUFFLE; size++)
    {
        blown += blownAt(place, RUFFLES_ACROSS[size]) * SHARES_OF_A_RUFFLE[size];
    }

    return lerp(
        LEANS_WHERE_SMOOTH_AND_RUFFLED.x,
        LEANS_WHERE_SMOOTH_AND_RUFFLED.y,
        smoothstep(SMOOTH_BELOW, RUFFLED_FROM, blown));
}

public float leansWhereRuffled(float ruffled, float metres)
{
    return lerp(ruffled, 1.0, smoothstep(RUFFLED_WHOLLY_BELOW, RUFFLED_BELOW, metres));
}

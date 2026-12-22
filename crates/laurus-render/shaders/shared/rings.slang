module rings;

public static const uint DOUBLINGS_ACROSS = 9;
public static const uint RINGS_ACROSS = 1 << DOUBLINGS_ACROSS;
public static const float METRES_OF_A_RING = 0.125;
public static const uint WORDS_OF_A_RING = 2;
public static const uint NO_RINGS = 0xffffffff;
static const int HALF_ACROSS = int(RINGS_ACROSS / 2);
static const float CALM_FROM = 0.72;
static const float CALM_WHOLLY_FROM = 0.97;

public struct Ringed
{
    public int2 cell;
    public float2 aside;
    public int2 cellBefore;
    public float2 asideBefore;
    public float share;
    public uint before;
    public uint areThere;
};

public struct RingsAbout
{
    public uint at[4];
    public float weighs[4];
    public float there;
};

public uint wrapped(int2 cell)
{
    uint2 within = uint2(cell) & (RINGS_ACROSS - 1);

    return within.y * RINGS_ACROSS + within.x;
}

public int2 fromTheEyesCell(int2 stored, int2 eye)
{
    return int2(uint2(stored - eye + HALF_ACROSS) & (RINGS_ACROSS - 1)) - HALF_ACROSS;
}

public float stirredAt(float2 fromTheEye)
{
    float2 away = abs(fromTheEye) / (float(HALF_ACROSS) * METRES_OF_A_RING);

    return 1.0 - smoothstep(CALM_FROM, CALM_WHOLLY_FROM, max(away.x, away.y));
}

public RingsAbout ringsAbout(int2 cell, float2 aside, float2 fromTheEye)
{
    float2 at = (fromTheEye + aside) / METRES_OF_A_RING - 0.5;
    float2 low = floor(at);
    float2 share = at - low;
    int2 first = cell + int2(low);
    RingsAbout about;

    about.at[0] = wrapped(first);
    about.at[1] = wrapped(first + int2(1, 0));
    about.at[2] = wrapped(first + int2(0, 1));
    about.at[3] = wrapped(first + int2(1, 1));
    about.weighs[0] = (1.0 - share.x) * (1.0 - share.y);
    about.weighs[1] = share.x * (1.0 - share.y);
    about.weighs[2] = (1.0 - share.x) * share.y;
    about.weighs[3] = share.x * share.y;
    about.there = stirredAt(fromTheEye);

    return about;
}

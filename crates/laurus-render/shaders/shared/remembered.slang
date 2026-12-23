module remembered;

import shared.shape;
import shared.viewed;
import shared.world;

static const float ALIKE = 0.9;
static const float TURNED_AS_A_TAP = 0.96;
static const float FARTHEST_APART = 0.04;
static const float LEAST_APART = 0.005;
static const float PIXELS_APART = 2.0;
static const float LEAST_TOGETHER = 0.01;
static const float BEYOND_ANY_BESIDE = 16.0;

[[vk::binding(9, 0)]] public Texture2D<float4> motion;
[[vk::binding(15, 0)]] public Texture2D<float4> facingBefore;
[[vk::binding(16, 0)]] public Texture2D<float> awayBefore;

float2 amongThePixelsBefore(float2 at)
{
    return at * float2(frame.sizeBefore) / float2(frame.size);
}

struct Sought
{
    float expected;
    float within;
    float3 turned;
    float alike;

    static Sought by(float2 at, float expected, float3 turned, float alike)
    {
        float across = abs(dot(normalize(throughPixel(at)), turned));
        Sought sought;

        sought.expected = expected;
        sought.within = expected * min(
            LEAST_APART + PIXELS_APART * frame.angleOfAPixel / max(across, 1e-3),
            FARTHEST_APART);
        sought.turned = turned;
        sought.alike = alike;

        return sought;
    }

    bool isAt(int2 pixel)
    {
        if (any(pixel < 0) || any(pixel >= int2(frame.sizeBefore)))
        {
            return false;
        }

        float far = awayBefore[pixel];

        return far > 0.0
            && abs(far - expected) <= within
            && dot(unfolded(facingBefore[pixel].zw), turned) >= alike;
    }

    bool isBeside(float2 was, out int2 found)
    {
        int2 middle = int2(floor(was));
        float nearest = BEYOND_ANY_BESIDE;

        found = middle;

        for (int y = -1; y <= 1; y++)
        {
            for (int x = -1; x <= 1; x++)
            {
                int2 one = middle + int2(x, y);
                float2 off = float2(one) + 0.5 - was;
                float apart = dot(off, off);

                if (apart < nearest && isAt(one))
                {
                    nearest = apart;
                    found = one;
                }
            }
        }

        return nearest < BEYOND_ANY_BESIDE;
    }
};

public bool wasSeen(uint2 pixel, float3 turned, float2 aside, out uint index)
{
    float4 moved = motion[pixel];
    float2 at = float2(pixel) + 0.5 + moved.xy;
    float2 was = amongThePixelsBefore(at);
    Sought sought = Sought.by(at, moved.z, turned, ALIKE);
    int2 found = int2(floor(was + aside));
    bool isFound = sought.isAt(found);

    index = isFound ? uint(found.y) * frame.sizeBefore.x + uint(found.x) : 0;

    return isFound;
}

public struct Taps
{
    public int2 at[4];
    public float shares[4];
    public float together;
};

public Taps tapsAt(float2 at, float expected, float3 turned, bool isWire)
{
    float2 was = amongThePixelsBefore(at);
    int2 corner = int2(floor(was - 0.5));
    float2 part = frac(was - 0.5);
    Sought sought = Sought.by(at, expected, turned, TURNED_AS_A_TAP);
    Taps taps;

    taps.together = 0.0;

    for (uint tap = 0; tap < 4; tap++)
    {
        int2 aside = int2(tap & 1, tap >> 1);
        int2 one = corner + aside;
        bool isIt = sought.isAt(one);
        float2 near = lerp(1.0 - part, part, float2(aside));

        taps.at[tap] = isIt ? one : int2(0);
        taps.shares[tap] = isIt ? near.x * near.y : 0.0;
        taps.together += taps.shares[tap];
    }

    if (taps.together < LEAST_TOGETHER)
    {
        int2 beside = int2(0);
        bool isBeside = isWire && sought.isBeside(was, beside);

        for (uint tap = 0; tap < 4; tap++)
        {
            taps.at[tap] = isBeside ? beside : int2(0);
            taps.shares[tap] = tap == 0 && isBeside ? 1.0 : 0.0;
        }

        taps.together = isBeside ? 1.0 : 0.0;

        return taps;
    }

    for (uint tap = 0; tap < 4; tap++)
    {
        taps.shares[tap] /= taps.together;
    }

    return taps;
}

public Surface asItWasSeen(Surface surface, uint index)
{
    int2 at = int2(index % frame.sizeBefore.x, index / frame.sizeBefore.x);

    surface.normal = unfolded(facingBefore[at].xy);

    return surface;
}

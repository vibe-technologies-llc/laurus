module remembered;

import shared.shape;
import shared.viewed;

static const float ALIKE = 0.9;
static const float AS_FAR = 0.05;

[[vk::binding(9, 0)]] public Texture2D<float4> motion;
[[vk::binding(15, 0)]] public Texture2D<float4> facingBefore;
[[vk::binding(16, 0)]] public Texture2D<float> awayBefore;

float2 amongThePixelsBefore(float2 at)
{
    return at * float2(frame.sizeBefore) / float2(frame.size);
}

public bool wasSeen(uint2 pixel, float3 turned, float2 aside, out uint index)
{
    float4 moved = motion[pixel];
    float2 was = amongThePixelsBefore(float2(pixel) + 0.5 + moved.xy) + aside;

    index = 0;

    if (any(was < 0.0) || any(was >= float2(frame.sizeBefore)))
    {
        return false;
    }

    uint2 at = uint2(was);
    float far = awayBefore[at];

    index = at.y * frame.sizeBefore.x + at.x;

    return far > 0.0
        && abs(far - moved.z) <= AS_FAR * moved.z
        && dot(unfolded(facingBefore[at].zw), turned) >= ALIKE;
}

public struct Taps
{
    public int2 at[4];
    public float shares[4];
    public float together;
};

public Taps tapsAt(float2 at, float expected, float3 turned)
{
    static const float FARTHEST_OFF_A_TAP = 0.04;
    static const float LEAST_OFF_A_TAP = 0.005;
    static const float PIXELS_OFF_A_TAP = 2.0;
    static const float TURNED_AS_A_TAP = 0.96;
    static const float LEAST_TOGETHER = 0.01;

    float2 was = amongThePixelsBefore(at);
    int2 corner = int2(floor(was - 0.5));
    float2 part = frac(was - 0.5);
    float across = abs(dot(normalize(throughPixel(at)), turned));
    float asFar = min(
        LEAST_OFF_A_TAP + PIXELS_OFF_A_TAP * frame.angleOfAPixel / max(across, 1e-3),
        FARTHEST_OFF_A_TAP);
    Taps taps;

    taps.together = 0.0;

    for (uint tap = 0; tap < 4; tap++)
    {
        int2 aside = int2(tap & 1, tap >> 1);
        int2 one = corner + aside;

        taps.at[tap] = int2(0);
        taps.shares[tap] = 0.0;

        if (any(one < 0) || any(one >= int2(frame.sizeBefore)))
        {
            continue;
        }

        float far = awayBefore[one];

        if (far <= 0.0
            || abs(far - expected) > asFar * expected
            || dot(unfolded(facingBefore[one].zw), turned) < TURNED_AS_A_TAP)
        {
            continue;
        }

        float2 near = lerp(1.0 - part, part, float2(aside));

        taps.at[tap] = one;
        taps.shares[tap] = near.x * near.y;
        taps.together += near.x * near.y;
    }

    if (taps.together < LEAST_TOGETHER)
    {
        taps.together = 0.0;

        return taps;
    }

    for (uint tap = 0; tap < 4; tap++)
    {
        taps.shares[tap] /= taps.together;
    }

    return taps;
}

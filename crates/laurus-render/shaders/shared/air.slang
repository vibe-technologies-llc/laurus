module air;

import generated.colour;
import shared.shape;

public static const float GROUND = 6360.0;
public static const float TOP = 6460.0;
public static const float3 RAYLEIGH = float3(5.802e-3, 13.558e-3, 33.1e-3);
public static const float MIE = 3.996e-3;
public static const float MIE_TAKEN = 4.40e-3;
public static const float3 OZONE = float3(0.650e-3, 1.881e-3, 0.085e-3);
public static const float HEIGHT_OF_THE_EYE = 0.2;

static const float RAYLEIGH_HEIGHT = 8.0;
static const float MIE_HEIGHT = 1.2;
static const float FORWARDNESS = 0.8;

public struct Air
{
    public float3 rayleigh;
    public float mie;
    public float3 taken;
};

public Air airAt(float height, float haze)
{
    float above = max(height - GROUND, 0.0);
    float thin = exp(-above / RAYLEIGH_HEIGHT);
    float low = exp(-above / MIE_HEIGHT) * haze;
    float ozone = max(1.0 - abs(above - 25.0) / 15.0, 0.0);
    Air air;

    air.rayleigh = RAYLEIGH * thin;
    air.mie = MIE * low;
    air.taken = air.rayleigh + MIE_TAKEN * low + OZONE * ozone;

    return air;
}

public float rayleighPhase(float cosine)
{
    return 3.0 / (16.0 * PI) * (1.0 + cosine * cosine);
}

public float miePhase(float cosine)
{
    float squared = FORWARDNESS * FORWARDNESS;
    float below = 1.0 + squared - 2.0 * FORWARDNESS * cosine;

    return 3.0 / (8.0 * PI) * ((1.0 - squared) * (1.0 + cosine * cosine))
        / ((2.0 + squared) * pow(max(below, 1e-4), 1.5));
}

public float toSphere(float3 from, float3 along, float radius)
{
    float nearest = dot(from, along);
    float beneath = nearest * nearest - dot(from, from) + radius * radius;

    if (beneath < 0.0)
    {
        return -1.0;
    }

    float half = sqrt(beneath);
    float near = -nearest - half;

    return near > 0.0 ? near : -nearest + half;
}

public bool strikesTheGround(float3 from, float3 along)
{
    float nearest = dot(from, along);

    return nearest < 0.0 && nearest * nearest - dot(from, from) + GROUND * GROUND >= 0.0;
}

public float2 passedAt(float height, float cosine)
{
    float farthest = sqrt(TOP * TOP - GROUND * GROUND);
    float horizon = sqrt(max(height * height - GROUND * GROUND, 0.0));
    float beneath = height * height * (cosine * cosine - 1.0) + TOP * TOP;
    float out = max(-height * cosine + sqrt(max(beneath, 0.0)), 0.0);
    float nearest = TOP - height;

    return float2((out - nearest) / max(farthest + horizon - nearest, 1e-4), horizon / farthest);
}

public void passedFrom(float2 at, out float height, out float cosine)
{
    float farthest = sqrt(TOP * TOP - GROUND * GROUND);
    float horizon = farthest * at.y;

    height = sqrt(horizon * horizon + GROUND * GROUND);

    float nearest = TOP - height;
    float out = nearest + at.x * (farthest + horizon - nearest);

    cosine = out <= 0.0
        ? 1.0
        : clamp((farthest * farthest - horizon * horizon - out * out) / (2.0 * height * out), -1.0, 1.0);
}

public float2 skyAt(float3 toward, float3 sun)
{
    float around = atan2(toward.z, toward.x) - atan2(sun.z, sun.x);
    float up = asin(clamp(toward.y, -1.0, 1.0)) / (0.5 * PI);

    return float2(frac(around / (2.0 * PI)), 0.5 + 0.5 * signed(up) * sqrt(abs(up)));
}

public float3 skyFrom(float2 at, float3 sun)
{
    float around = at.x * 2.0 * PI + atan2(sun.z, sun.x);
    float bent = at.y * 2.0 - 1.0;
    float up = signed(bent) * bent * bent * 0.5 * PI;

    return float3(cos(up) * cos(around), sin(up), cos(up) * sin(around));
}

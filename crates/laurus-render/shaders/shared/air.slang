module air;

import shared.shape;

public typealias Bands = float2x4;

public struct Dome
{
    public float4 rayleighLow;
    public float4 rayleighHigh;
    public float4 ozoneLow;
    public float4 ozoneHigh;
    public float4 redLow;
    public float4 redHigh;
    public float4 greenLow;
    public float4 greenHigh;
    public float4 blueLow;
    public float4 blueHigh;
    public float3 towardTheSun;
    public float ground;
    public float top;
    public float heightOfTheEye;
    public float rayleighHeight;
    public float mieHeight;
    public float mie;
    public float mieTaken;
    public float forwardness;
    public float ozoneMiddle;
    public float ozoneReach;
    public float reflectance;
};

[[vk::binding(0, 0)]] public ConstantBuffer<Dome> dome;

public struct Air
{
    public Bands rayleigh;
    public float mie;
    public Bands taken;
};

public Air airAt(float height)
{
    float above = max(height - dome.ground, 0.0);
    float low = exp(-above / dome.mieHeight);
    float ozone = max(1.0 - abs(above - dome.ozoneMiddle) / dome.ozoneReach, 0.0);
    Air air;

    air.rayleigh = Bands(dome.rayleighLow, dome.rayleighHigh) * exp(-above / dome.rayleighHeight);
    air.mie = dome.mie * low;
    air.taken = air.rayleigh + Bands(dome.ozoneLow, dome.ozoneHigh) * ozone + dome.mieTaken * low;

    return air;
}

public Bands passingThrough(Bands taken, float length)
{
    return Bands(exp(-taken[0] * length), exp(-taken[1] * length));
}

public Bands heldWithin(Bands taken, Bands left)
{
    return Bands(
        (1.0 - left[0]) / max(taken[0], 1e-7),
        (1.0 - left[1]) / max(taken[1], 1e-7));
}

public float3 seenAsLight(Bands light)
{
    return float3(
        dot(light[0], dome.redLow) + dot(light[1], dome.redHigh),
        dot(light[0], dome.greenLow) + dot(light[1], dome.greenHigh),
        dot(light[0], dome.blueLow) + dot(light[1], dome.blueHigh));
}

public float rayleighPhase(float cosine)
{
    return 3.0 / (16.0 * PI) * (1.0 + cosine * cosine);
}

public float miePhase(float cosine)
{
    float squared = dome.forwardness * dome.forwardness;
    float below = 1.0 + squared - 2.0 * dome.forwardness * cosine;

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

    return nearest < 0.0
        && nearest * nearest - dot(from, from) + dome.ground * dome.ground >= 0.0;
}

public float2 passedAt(float height, float cosine)
{
    float farthest = sqrt(dome.top * dome.top - dome.ground * dome.ground);
    float horizon = sqrt(max(height * height - dome.ground * dome.ground, 0.0));
    float beneath = height * height * (cosine * cosine - 1.0) + dome.top * dome.top;
    float out = max(-height * cosine + sqrt(max(beneath, 0.0)), 0.0);
    float nearest = dome.top - height;

    return float2((out - nearest) / max(farthest + horizon - nearest, 1e-4), horizon / farthest);
}

public void passedFrom(float2 at, out float height, out float cosine)
{
    float farthest = sqrt(dome.top * dome.top - dome.ground * dome.ground);
    float horizon = farthest * at.y;

    height = sqrt(horizon * horizon + dome.ground * dome.ground);

    float nearest = dome.top - height;
    float out = nearest + at.x * (farthest + horizon - nearest);

    cosine = out <= 0.0
        ? 1.0
        : clamp((farthest * farthest - horizon * horizon - out * out) / (2.0 * height * out), -1.0, 1.0);
}

public float2 gatheredAt(float height, float cosine)
{
    return float2(
        0.5 + 0.5 * signed(cosine) * sqrt(abs(cosine)),
        (height - dome.ground) / (dome.top - dome.ground));
}

public float2 gatheredFrom(float2 at)
{
    float bent = at.x * 2.0 - 1.0;

    return float2(
        dome.ground + 0.01 + at.y * (dome.top - dome.ground - 0.02),
        signed(bent) * bent * bent);
}

public Bands tabled(Texture2D<float4> low, Texture2D<float4> high, SamplerState smooth, float2 at)
{
    uint2 size;

    low.GetDimensions(size.x, size.y);

    float2 within = (at * (float2(size) - 1.0) + 0.5) / float2(size);

    return Bands(low.SampleLevel(smooth, within, 0.0), high.SampleLevel(smooth, within, 0.0));
}

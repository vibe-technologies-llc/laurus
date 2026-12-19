module air;

import shared.dome;
import shared.shape;

public typealias Bands = float2x4;

public static const uint MOST_BODIES = 2;

public struct Spread
{
    public float4 redLow;
    public float4 redHigh;
    public float4 greenLow;
    public float4 greenHigh;
    public float4 blueLow;
    public float4 blueHigh;

    public float3 seen(Bands light)
    {
        return float3(
            dot(light[0], redLow) + dot(light[1], redHigh),
            dot(light[0], greenLow) + dot(light[1], greenHigh),
            dot(light[0], blueLow) + dot(light[1], blueHigh));
    }
};

public struct Body
{
    public Spread light;
    public float3 toward;
};

public struct Dome
{
    public float4 rayleighLow;
    public float4 rayleighHigh;
    public float4 ozoneLow;
    public float4 ozoneHigh;
    public Spread evenly;
    public Body bodies[MOST_BODIES];
    public uint shining;
    public float ground;
    public float top;
    public float above;
    public float rayleighHeight;
    public float mieHeight;
    public float mie;
    public float mieTaken;
    public float forwardness;
    public float ozoneMiddle;
    public float ozoneReach;
    public float reflectance;
    public float3 glow;
    public float3 faintestStar;
    public float3 poleOfTheBand;
    public float3 middleOfTheBand;
};

[[vk::binding(0, 0)]] public ConstantBuffer<Dome> dome;

public struct Air
{
    public Bands rayleigh;
    public float mie;
    public Bands taken;
};

public Air airAt(float above)
{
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

public float3 leftOfWhite(Bands through)
{
    return clamp(dome.evenly.seen(through), 0.0, 1.0);
}

public float miePhase(float cosine)
{
    return hazePhase(dome.forwardness, cosine);
}

float toTheHorizonSquared(float above)
{
    return above * (2.0 * dome.ground + above);
}

public bool strikesTheGround(float above, float cosine)
{
    float nearest = (dome.ground + above) * cosine;

    return nearest < 0.0 && nearest * nearest >= toTheHorizonSquared(above);
}

public float toTheEdge(float above, float cosine)
{
    float nearest = (dome.ground + above) * cosine;
    float left = max((dome.top - dome.ground - above) * (dome.top + dome.ground + above), 0.0);
    float root = sqrt(nearest * nearest + left);

    return nearest > 0.0 ? left / (root + nearest) : root - nearest;
}

public float toTheGround(float above, float cosine)
{
    float nearest = -(dome.ground + above) * cosine;
    float squared = toTheHorizonSquared(above);

    return squared / max(nearest + sqrt(max(nearest * nearest - squared, 0.0)), 1e-6);
}

public struct Stood
{
    public float above;
    public float3 up;
};

public Stood stoodAlong(float above, float3 along, float far)
{
    float from = dome.ground + above;
    float grown = toTheHorizonSquared(above) + far * (far + 2.0 * from * along.y);
    float height = sqrt(max(dome.ground * dome.ground + grown, 1.0));
    Stood stood;

    stood.above = max(grown / (height + dome.ground), 0.0);
    stood.up = (float3(0.0, from, 0.0) + along * far) / height;

    return stood;
}

public float2 passedAt(float above, float cosine)
{
    float farthest = sqrt(toTheHorizonSquared(dome.top - dome.ground));
    float horizon = sqrt(toTheHorizonSquared(above));
    float nearest = dome.top - dome.ground - above;

    return float2(
        (toTheEdge(above, cosine) - nearest) / max(farthest + horizon - nearest, 1e-4),
        horizon / farthest);
}

public void passedFrom(float2 at, out float above, out float cosine)
{
    float farthest = sqrt(toTheHorizonSquared(dome.top - dome.ground));
    float horizon = farthest * at.y;

    above = horizon * horizon / (sqrt(horizon * horizon + dome.ground * dome.ground) + dome.ground);

    float nearest = dome.top - dome.ground - above;
    float out = nearest + at.x * (farthest + horizon - nearest);

    cosine = out <= 0.0
        ? 1.0
        : clamp(
            (farthest * farthest - horizon * horizon - out * out) / (2.0 * (dome.ground + above) * out),
            -1.0,
            1.0);
}

public float2 gatheredAt(float above, float cosine)
{
    return float2(
        0.5 + 0.5 * signed(cosine) * sqrt(abs(cosine)),
        sqrt(above / (dome.top - dome.ground)));
}

public float2 gatheredFrom(float2 at)
{
    float bent = at.x * 2.0 - 1.0;

    return float2(
        at.y * at.y * (dome.top - dome.ground) * 0.999,
        signed(bent) * bent * bent);
}

public Bands tabled(Texture2D<float4> low, Texture2D<float4> high, SamplerState smooth, float2 at)
{
    uint2 size;

    low.GetDimensions(size.x, size.y);

    float2 within = (at * (float2(size) - 1.0) + 0.5) / float2(size);

    return Bands(low.SampleLevel(smooth, within, 0.0), high.SampleLevel(smooth, within, 0.0));
}

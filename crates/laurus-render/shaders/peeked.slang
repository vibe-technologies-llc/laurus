import shared.covering;
import shared.display;
import shared.peeking;
import shared.telling;

static const float MIDDLE_GREY = 0.18;
static const float BRIGHTEST_OF_A_COLOUR = 1.0;
static const float TOO_DARK_TO_SEE = 0.25;
static const float FOLLOWS_DOUBLINGS_BEYOND = 8.0;
static const float3 NOT_A_NUMBER = float3(1.0, 0.0, 1.0);

struct Gauge
{
    float lowest;
    float highest;
    float middle;
    float leastOverNothing;
};

[[vk::binding(0, 0)]] Texture2D<float4> what;
[[vk::binding(1, 0)]] Texture2D<float4> gauge;
[[vk::push_constant]] Peeking peeking;

float farthestFromNothing(Gauge gauged)
{
    return max(max(abs(gauged.lowest), abs(gauged.highest)), 1e-30);
}

float3 asOneNumber(float value, Gauge gauged)
{
    if (gauged.lowest < 0.0)
    {
        return ramped(0.5 + 0.5 * value / farthestFromNothing(gauged));
    }

    if (value <= 0.0)
    {
        return float3(0.0, 0.0, 0.0);
    }

    float times = gauged.highest / gauged.leastOverNothing;
    float share = times > FOLLOWS_DOUBLINGS_BEYOND
        ? log2(value / gauged.leastOverNothing) / log2(times)
        : value / farthestFromNothing(gauged);

    return ramped(share);
}

float3 asAWay(float2 way, Gauge gauged)
{
    return asSignal(float3(way / farthestFromNothing(gauged), 0.0) * 0.5 + 0.5);
}

[shader("vertex")]
Varying vertexMain(uint index : SV_VertexID)
{
    return covering(index);
}

[shader("fragment")]
float4 fragmentMain(Varying varying) : SV_Target
{
    uint2 size;
    uint2 at;

    what.GetDimensions(size.x, size.y);

    if (!meets(varying.position.xy, peeking.shown, size, at))
    {
        return float4(0.0, 0.0, 0.0, 0.0);
    }

    float4 measured = gauge[uint2(0, 0)];
    Gauge gauged = { measured.x, measured.y, measured.z, measured.w };
    float4 found = what[at];
    Display display = peeking.display;
    uint2 pixel = uint2(varying.position.xy);

    if (peeking.parts == 1)
    {
        found.gb = 0.0;
    }

    if (any(!isfinite(found.rgb)))
    {
        return float4(encoded(asSignal(NOT_A_NUMBER), display, pixel), IS_THERE);
    }

    if (peeking.parts == 1)
    {
        return float4(encoded(asOneNumber(found.r, gauged), display, pixel), IS_THERE);
    }

    if (peeking.parts == 2)
    {
        return float4(encoded(asAWay(found.rg, gauged), display, pixel), IS_THERE);
    }

    if (gauged.lowest < 0.0)
    {
        float3 signed = found.rgb / max(farthestFromNothing(gauged), 1.0);

        return float4(encoded(asSignal(signed * 0.5 + 0.5), display, pixel), IS_THERE);
    }

    if (gauged.highest >= TOO_DARK_TO_SEE && gauged.highest <= BRIGHTEST_OF_A_COLOUR)
    {
        return float4(encoded(found.rgb, display, pixel), IS_THERE);
    }

    float3 exposed = found.rgb * (MIDDLE_GREY / gauged.middle);

    return float4(signalled(developed(exposed, display), display, pixel), IS_THERE);
}

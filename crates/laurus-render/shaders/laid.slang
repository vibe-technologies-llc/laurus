import shared.covering;
import shared.display;
import shared.signal;

public struct LaidOver
{
    public Display display;
    public float3x3 shownFromBt709;
    public float3x3 corrects;
    public uint2 at;
    public uint2 size;
    public uint isCorrected;
};

[[vk::binding(0, 0)]] Texture2D<float4> under;
[[vk::binding(1, 0)]] Texture2D<float4> over;
[[vk::push_constant]] LaidOver laid;

float3 asNearAsIsShown(float3 colour, float headroom)
{
    float brightest = max(colour.r, max(colour.g, colour.b));
    float least = min(colour.r, min(colour.g, colour.b));

    if (!(brightest > 0.0))
    {
        return float3(0.0, 0.0, 0.0);
    }

    float3 within = least < 0.0
        ? brightest * (colour - least) / (brightest - least)
        : colour;

    return within * min(1.0, max(headroom, 1.0) / brightest);
}

[shader("vertex")]
Varying vertexMain(uint index : SV_VertexID)
{
    return covering(index);
}

[shader("fragment")]
float4 fragmentMain(Varying varying) : SV_Target
{
    uint2 pixel = uint2(varying.position.xy);
    uint2 within = pixel - laid.at;
    bool isInside = all(pixel >= laid.at) && all(within < laid.size);
    float4 top = over[pixel];
    float3 light = isInside
        ? grained(under[within].rgb, laid.display, pixel)
        : float3(0.0, 0.0, 0.0);

    if (any(top > 0.0))
    {
        float covers = top.a > 0.0 ? top.a : 1.0;
        float3 colour = asNearAsIsShown(
            mul(laid.shownFromBt709, offTheSignalCurve(top.rgb / covers)),
            laid.display.headroom);

        light = offTheSignalCurve(onTheSignalCurve(colour) * covers + onTheSignalCurve(light) * (1.0 - top.a));
    }

    if (laid.isCorrected != 0 && isInside)
    {
        light = asNearAsIsShown(mul(laid.corrects, light), laid.display.headroom);
    }

    return float4(signalled(light, laid.display, pixel), 1.0);
}

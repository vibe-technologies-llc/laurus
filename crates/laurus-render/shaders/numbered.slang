import shared.covering;
import shared.display;
import shared.peeking;
import shared.telling;

[[vk::binding(0, 0)]] Texture2D<uint2> what;
[[vk::push_constant]] Peeking peeking;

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

    uint2 numbers = what[at];
    float3 colour = any(numbers != 0)
        ? ofANumber(mixed(numbers.x) + numbers.y)
        : float3(0.0, 0.0, 0.0);

    return float4(encoded(colour, peeking.display, uint2(varying.position.xy)), IS_THERE);
}

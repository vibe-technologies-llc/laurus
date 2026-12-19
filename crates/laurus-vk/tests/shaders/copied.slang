struct Strided
{
    uint first;
    uint apart;
    uint width;
};

[[vk::binding(0, 0)]] StructuredBuffer<uint> heap;
[[vk::binding(1, 0)]] RWTexture2D<float4> into;
[[vk::push_constant]] Strided strided;

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 at : SV_DispatchThreadID)
{
    uint2 size;

    into.GetDimensions(size.x, size.y);

    if (all(at.xy < size))
    {
        uint word = heap[strided.first + (at.y * strided.width + at.x) * strided.apart];

        into[at.xy] = float4(word & 255, word >> 24, 0.0, 1.0);
    }
}

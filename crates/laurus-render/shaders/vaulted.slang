import shared.overcast;
import shared.viewed;

[[vk::binding(44, 0)]] RWTexture2D<float4> vault;

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint2 size;

    vault.GetDimensions(size.x, size.y);

    if (any(thread.xy >= size))
    {
        return;
    }

    float2 at = (float2(thread.xy) + 0.5) / float2(size);

    vault[thread.xy] = heldAround(alongFrom(at), jitterOf(thread.xy));
}

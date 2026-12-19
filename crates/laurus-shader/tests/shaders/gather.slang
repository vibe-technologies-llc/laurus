[[vk::binding(0, 0)]] RWTexture2D<float4> gathered;
[[vk::binding(1, 0)]] Texture2D<float4> type;
[[vk::binding(2, 0)]] Texture2D<float4> unread;

[shader("compute")]
[numthreads(8, 4, 1)]
void computeMain(uint3 at : SV_DispatchThreadID)
{
    gathered[at.xy] = type[at.xy];
}

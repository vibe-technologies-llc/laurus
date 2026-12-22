public struct Finding
{
    public uint2 shownAt;
    public uint2 shown;
    public uint throughPanes;
};

[[vk::binding(0, 0)]] Texture2D<uint2> seen;
[[vk::binding(1, 0)]] Texture2D<float> away;
[[vk::binding(2, 0)]] [[vk::image_format("rgba32f")]] RWTexture2D<float4> found;
[[vk::binding(3, 0)]] Texture2D<float4> facing;
[[vk::binding(4, 0)]] Texture2D<float4> glass;
[[vk::push_constant]] Finding finding;

[shader("compute")]
[numthreads(1, 1, 1)]
void computeMain(uint3 pixel : SV_DispatchThreadID)
{
    uint2 traced;

    seen.GetDimensions(traced.x, traced.y);

    uint2 at = min(uint2((float2(finding.shownAt) + 0.5) / float2(finding.shown) * float2(traced)), traced - 1);

    float4 pane = finding.throughPanes != 0 ? glass[at] : float4(0.0);

    found[pixel.xy] = pane.a > 0.0
        ? float4(float(seen[at].x), pane.zxy)
        : float4(float(seen[at].x), away[at], facing[at].zw);
}

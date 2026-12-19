import shared.hiding;

public struct SightAsked
{
    public float2 at;
    public float2 size;
    public float ahead;
    public uint spare;
};

static const int ACROSS = 4;

[[vk::binding(0, 0)]] Texture2D<float> away;
[[vk::binding(1, 0)]] StructuredBuffer<SightAsked> asked;
[[vk::binding(2, 0)]] [[vk::image_format("rgba32f")]] RWTexture2D<float4> seen;

[shader("compute")]
[numthreads(1, 1, 1)]
void computeMain(uint3 number : SV_DispatchThreadID)
{
    SightAsked sight = asked[number.x];
    float nearest = leastThatHidesNothing(sight.ahead);
    float share = 0.0;
    uint2 size;

    away.GetDimensions(size.x, size.y);

    for (int down = 0; down < ACROSS; down++)
    {
        for (int across = 0; across < ACROSS; across++)
        {
            float2 within = (float2(across, down) + 0.5) / float(ACROSS);
            int2 at = int2((sight.at + sight.size * within) * float2(size));
            float there = away[uint2(clamp(at, int2(0), int2(size) - 1))];

            share += there <= 0.0 || there >= nearest ? 1.0 / float(ACROSS * ACROSS) : 0.0;
        }
    }

    seen[number.xy] = float4(share, 0.0, 0.0, 0.0);
}

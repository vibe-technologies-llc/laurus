import shared.covering;
import shared.hiding;

public struct OutlineInk
{
    public uint colour;
    public float behind;
};

public struct Outlining
{
    public uint2 worldAt;
    public uint2 worldSize;
    public float wide;
};

[[vk::binding(0, 0)]] Texture2D<uint2> silhouettes;
[[vk::binding(1, 0)]] Texture2D<float> away;
[[vk::binding(2, 0)]] StructuredBuffer<OutlineInk> lines;
[[vk::push_constant]] Outlining outlining;

float shareOfWhatStandsAt(int2 at, float ahead, float behind)
{
    uint2 size;

    away.GetDimensions(size.x, size.y);

    int2 middle = int2((float2(at) + 0.5) / float2(outlining.worldSize) * float2(size));
    float least = leastThatHidesNothing(ahead);

    for (int down = -1; down <= 1; down++)
    {
        for (int across = -1; across <= 1; across++)
        {
            float there = away[uint2(clamp(middle + int2(across, down), int2(0), int2(size) - 1))];

            if (there <= 0.0 || there >= least)
            {
                return 1.0;
            }
        }
    }

    return behind;
}

[shader("vertex")]
Varying vertexMain(uint index : SV_VertexID)
{
    return covering(index);
}

[shader("fragment")]
float4 fragmentMain(Varying varying) : SV_Target
{
    int2 here = int2(varying.position.xy) - int2(outlining.worldAt);

    if (any(here < 0) || any(here >= int2(outlining.worldSize)))
    {
        return float4(0.0);
    }

    uint2 own = silhouettes[here];
    float farthest = outlining.wide + 0.5;
    int reach = int(ceil(farthest));
    float nearest = farthest;
    int2 at = here;

    for (int down = -reach; down <= reach; down++)
    {
        for (int across = -reach; across <= reach; across++)
        {
            int2 aside = here + int2(across, down);
            float off = length(float2(across, down));

            if (off >= nearest || any(aside < 0) || any(aside >= int2(outlining.worldSize)))
            {
                continue;
            }

            uint2 there = silhouettes[aside];
            bool isOfAnother = there.x != 0 && there.x != own.x;

            if (isOfAnother && (own.x == 0 || asfloat(there.y) < asfloat(own.y)))
            {
                nearest = off;
                at = aside;
            }
        }
    }

    if (nearest >= farthest)
    {
        return float4(0.0);
    }

    uint2 rim = silhouettes[at];
    OutlineInk line = lines[rim.x - 1];
    uint4 parts = (line.colour >> uint4(0, 8, 16, 24)) & 0xff;
    float share = saturate(farthest - nearest) * shareOfWhatStandsAt(at, asfloat(rim.y), line.behind);

    return float4(parts) / 255.0 * share;
}

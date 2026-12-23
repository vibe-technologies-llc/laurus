import shared.smear;

struct Nearing
{
    uint2 size;
    uint tiles;
};

[[vk::binding(0, 0)]] Texture2D<float2> hurried;
[[vk::binding(1, 0)]] RWTexture2D<float2> neared;
[[vk::push_constant]] Nearing nearing;

bool comesHere(float2 smear, float2 toHere)
{
    float long = length(smear);
    float2 along = smear / max(long, 1e-6);
    float2 across = float2(-along.y, along.x);
    float half = float(PIXELS_OF_A_TILE) * (abs(along.x) + abs(along.y));

    return abs(dot(toHere, along)) <= half + long * 0.5 && abs(dot(toHere, across)) <= half;
}

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    uint2 tile = thread.xy;

    if (any(tile >= nearing.size))
    {
        return;
    }

    float2 longest = hurried[tile];
    int about = int(nearing.tiles);

    for (int y = -about; y <= about; y++)
    {
        for (int x = -about; x <= about; x++)
        {
            int2 at = int2(tile) + int2(x, y);

            if (any(at < 0) || any(at >= int2(nearing.size)))
            {
                continue;
            }

            float2 theirs = hurried[at];

            if (comesHere(theirs, float2(x, y) * float(PIXELS_OF_A_TILE)))
            {
                longest = theLonger(longest, theirs);
            }
        }
    }

    neared[tile] = longest;
}

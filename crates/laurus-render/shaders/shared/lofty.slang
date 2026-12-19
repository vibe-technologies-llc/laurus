module lofty;

import shared.air;

[[vk::binding(1, 0)]] public Texture2D<float4> passedLow;
[[vk::binding(2, 0)]] public Texture2D<float4> passedHigh;
[[vk::binding(3, 0)]] public Texture2D<float4> gatheredLow;
[[vk::binding(4, 0)]] public Texture2D<float4> gatheredHigh;
[[vk::binding(5, 0)]] public SamplerState smooth;

public Bands passedToward(Stood stood, float3 body)
{
    float cosine = dot(stood.up, body);

    return strikesTheGround(stood.above, cosine)
        ? Bands(0.0)
        : tabled(passedLow, passedHigh, smooth, passedAt(stood.above, cosine));
}

public Bands around(Stood stood, float3 body)
{
    return tabled(
        gatheredLow,
        gatheredHigh,
        smooth,
        gatheredAt(stood.above, dot(stood.up, body)));
}

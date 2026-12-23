module stain;

import shared.lighting;

public static const float PAST_NO_PANE = 1.0;
public static const float UNDER_NO_PANE = 60000.0;

[[vk::binding(46, 0)]] SamplerState exact;
[[vk::binding(58, 0)]] public RWTexture2D<float4> stained;

public float farthestOf(Texture2D<float> map, float2 corner)
{
    float2 size;

    map.GetDimensions(size.x, size.y);

    float4 held = map.GatherRed(exact, corner / size);

    return min(min(held.x, held.y), min(held.z, held.w));
}

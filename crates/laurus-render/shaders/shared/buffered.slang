module buffered;

import shared.fog;
import shared.shape;
import shared.viewed;
import shared.world;

public static const float MOST_LIGHT = 60000.0;

[[vk::binding(10, 0)]] public Texture2D<float4> diffuse;
[[vk::binding(11, 0)]] public Texture2D<float4> specular;
[[vk::binding(12, 0)]] public Texture2D<float4> glow;
[[vk::binding(13, 0)]] public Texture2D<float4> facing;
[[vk::binding(14, 0)]] public Texture2D<float> away;

public Surface surfaceAt(uint2 pixel, float3 place)
{
    float4 packed = facing[pixel];
    float4 held = diffuse[pixel];
    float4 mirrored = specular[pixel];
    float4 shining = glow[pixel];
    Surface surface;

    surface.place = place;
    surface.normal = unfolded(packed.xy);
    surface.facing = unfolded(packed.zw);
    surface.diffuse = held.rgb;
    surface.transmitsAs(held.a);
    surface.absorbed = 0.0;
    surface.specular = mirrored.rgb;
    surface.roughness = mirrored.a;
    surface.glow = shining.rgb;
    surface.bulge = shining.a;

    return surface;
}

public float3 sound(float3 found, float most)
{
    if (!all(isfinite(found)))
    {
        return 0.0;
    }

    float brightest = max(found.r, max(found.g, found.b));

    return max(found, 0.0) * (brightest > most ? most / brightest : 1.0);
}

public float4 toTheNearestHalf(float4 value)
{
    static const uint HALF_A_STEP = 0x1000;
    static const uint BITS_A_HALF_LACKS = 0x1fff;

    return asfloat((asuint(value) + HALF_A_STEP) & ~BITS_A_HALF_LACKS);
}

public float metresTo(uint2 pixel, float3 through)
{
    float far = away[pixel];

    return far > 0.0 ? far * length(through) : WITHOUT_END;
}

public float foggedShare(uint2 pixel)
{
    float3 through = throughPixel(float2(pixel) + 0.5 - frame.jitter);

    return 1.0 - clearOver(0.0, normalize(through), metresTo(pixel, through));
}

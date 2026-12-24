module buffered;

import shared.fog;
import shared.haze;
import shared.shape;
import shared.viewed;
import shared.world;

public static const float MOST_LIGHT = 60000.0;

[[vk::binding(10, 0)]] public Texture2D<float4> diffuse;
[[vk::binding(11, 0)]] public Texture2D<float4> specular;
[[vk::binding(12, 0)]] public Texture2D<float4> glow;
[[vk::binding(13, 0)]] public Texture2D<float4> facing;
[[vk::binding(14, 0)]] public Texture2D<float> away;
[[vk::binding(65, 0)]] Texture2D<uint> sheens;
[[vk::binding(67, 0)]] Texture2D<uint2> seepings;
[[vk::binding(71, 0)]] public Texture2D<uint2> polishes;

public bool lightSeepsAt(uint2 pixel)
{
    return anySeeps() && any(seepings[pixel] != 0);
}

public float3 scatteredColourAt(uint2 pixel)
{
    float3 left = diffuse[pixel].rgb;

    return lightSeepsAt(pixel) ? left + Seeping.of(seepings[pixel]).gives() : left;
}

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
    surface.bulge = abs(shining.a);
    surface.strays = max(-shining.a, 0.0);
    surface.sheen = anyHasASheen() ? sheens[pixel] : 0;
    surface.seeps = anySeeps() ? seepings[pixel] : uint2(0);
    surface.polish = 0;

    if (anyIsPolished())
    {
        surface.isPolishedBeside(polishes[pixel], mirrored.a);
    }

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
    static const float LEAST_WITH_ALL_ITS_BITS = 6.103515625e-5;
    static const float STEPS_BELOW_IT = 16777216.0;

    return lerp(
        asfloat((asuint(value) + HALF_A_STEP) & ~BITS_A_HALF_LACKS),
        round(value * STEPS_BELOW_IT) / STEPS_BELOW_IT,
        float4(abs(value) < LEAST_WITH_ALL_ITS_BITS));
}

public float metresTo(uint2 pixel, float3 through)
{
    float far = away[pixel];

    return far > 0.0 ? far * length(through) : metresOfNothing(0.0, normalize(through));
}

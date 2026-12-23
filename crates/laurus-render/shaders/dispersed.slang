import shared.aperture;

static const float LEAST_BLUR = 0.5;
static const float AS_MUCH_AS_IS_SURELY_COVERED = 1.05;

struct Dispersing
{
    uint2 size;
    Aperture aperture;
};

[[vk::binding(0, 0)]] Texture2D<float4> even;
[[vk::binding(1, 0)]] Texture2D<float> wide;
[[vk::binding(2, 0)]] RWTexture2D<float4> behind;
[[vk::binding(3, 0)]] RWTexture2D<float4> before;
[[vk::push_constant]] Dispersing dispersing;

float reaches(float blur, float distance, float between)
{
    return saturate((blur + between * 0.5 - distance) / between);
}

float4 foundAt(int2 pixel, int2 aside)
{
    return even[clamp(pixel + aside, int2(0), int2(dispersing.size) - 1)];
}

int tapsAlong(float radius, int apart)
{
    return int(floor(radius / float(apart) + 0.5));
}

float4 spreadBehind(int2 pixel, float own)
{
    int apart = apartBehind(dispersing.aperture);
    float between = float(apart);
    int taps = tapsAlong(own, apart);
    float4 sum = 0.0;

    for (int y = -taps; y <= taps; y++)
    {
        for (int x = -taps; x <= taps; x++)
        {
            int2 aside = int2(x, y) * apart;
            float distance = length(float2(aside)) / rimToward(dispersing.aperture, float2(-aside));

            if (distance >= own + between * 0.5)
            {
                continue;
            }

            float4 found = foundAt(pixel, aside);
            float blur = min(found.a, own);

            if (blur < LEAST_BLUR)
            {
                continue;
            }

            sum += float4(found.rgb, 1.0) * (reaches(blur, distance, between) / (blur * blur));
        }
    }

    return float4(sum.rgb / sum.a, 1.0);
}

float4 hiddenBehind(int2 pixel, float own, int apart)
{
    int taps = tapsAlong(own, apart);
    float4 sum = 0.0;

    for (int y = -taps; y <= taps; y++)
    {
        for (int x = -taps; x <= taps; x++)
        {
            int2 aside = int2(x, y) * apart;
            float far = float(dot(aside, aside));

            if (far == 0.0 || far > own * own)
            {
                continue;
            }

            float4 found = foundAt(pixel, aside);

            sum += float4(found.rgb, 1.0) * ((1.0 - isBefore(found.a)) / far);
        }
    }

    return sum.a > 0.0 ? float4(sum.rgb / sum.a, 1.0) : float4(0.0);
}

float4 spreadBefore(int2 pixel, float widest, int apart)
{
    float between = float(apart);
    float ofATap = between * between * 2.0 / (A_WHOLE_TURN * shareOfARound(dispersing.aperture));
    int taps = tapsAlong(widest, apart);
    float4 sum = 0.0;

    for (int y = -taps; y <= taps; y++)
    {
        for (int x = -taps; x <= taps; x++)
        {
            int2 aside = int2(x, y) * apart;
            float distance = length(float2(aside)) / rimToward(dispersing.aperture, float2(aside));

            if (distance >= widest + between * 0.5)
            {
                continue;
            }

            float4 found = foundAt(pixel, aside);
            float blur = -found.a;
            float covers = ofATap / (blur * blur + between * between / 12.0);

            sum += float4(found.rgb, 1.0) * (isBefore(found.a) * reaches(blur, distance, between) * covers);
        }
    }

    float covered = min(sum.a * AS_MUCH_AS_IS_SURELY_COVERED, 1.0);

    return sum.a > 0.0 ? float4(sum.rgb / sum.a * covered, covered) : float4(0.0);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void computeMain(uint3 thread : SV_DispatchThreadID)
{
    int2 pixel = int2(thread.xy);

    if (any(thread.xy >= dispersing.size))
    {
        return;
    }

    float own = even[pixel].a;
    float widest = wide[pixel / int(HALF_PIXELS_OF_A_TILE)];
    int apart = apartOver(widest);

    behind[pixel] = own >= LEAST_BLUR
        ? spreadBehind(pixel, own)
        : isBefore(own) > 0.0 ? hiddenBehind(pixel, -own, apart) : float4(0.0);
    before[pixel] = isBefore(-widest) > 0.0 ? spreadBefore(pixel, widest, apart) : float4(0.0);
}

import shared.echoes;
import shared.probes;
import shared.shape;
import shared.slots;

static const uint THREADS = 64;
static const uint TEXELS_OF_DEPTH_A_THREAD = 4;
static const float NARROWNESS_AHEAD = 10.0;
static const float OVER_ALL_OF_THE_LOBE_AHEAD = (NARROWNESS_AHEAD + 1.0) / (2.0 * PI);
static const float NARROWNESS_OF_DEPTH = 50.0;
static const float LEAST_WEIGHT = 1e-6;
static const float BEHIND_AT_MOST = 0.75;
static const float BEHIND_AT_LEAST = 0.5;

[[vk::binding(20, 0)]] StructuredBuffer<Lighting> lighting;
[[vk::binding(21, 0)]] StructuredBuffer<Echo> echoes;
[[vk::binding(22, 0)]] RWTexture2D<float4> around;
[[vk::binding(23, 0)]] RWTexture2D<float4> ahead;
[[vk::binding(24, 0)]] RWTexture2D<float2> far;

groupshared Echo held[THREADS];
groupshared Echo aimed[AIMED_OF_A_PROBE];
groupshared float3 ways[THREADS];
groupshared uint behind;
groupshared uint before;

void remembersTheLight(Lighting lit, uint2 tile, uint thread, float sound)
{
    uint2 texel = uint2(thread % TEXELS_OF_LIGHT, thread / TEXELS_OF_LIGHT);
    float3 toward = alongTheTexel(texel, TEXELS_OF_LIGHT);
    float3 spread = 0.0;
    float3 narrow = 0.0;
    float sky = 0.0;
    float ofTheSpread = 0.0;
    float ofTheNarrow = 0.0;

    [loop]
    for (uint ray = 0; ray < RAYS_OF_A_PROBE; ray++)
    {
        float cosine = dot(ways[ray], toward);

        if (cosine <= 0.0)
        {
            continue;
        }

        Echo echo = held[ray];
        float3 light = echo.lit();
        float3 past = echo.lastlySky();
        float share = pow(cosine, NARROWNESS_AHEAD);

        spread += (light + past) * cosine;
        ofTheSpread += cosine;
        narrow += light * share;
        sky += echo.isOfTheSky() ? share : 0.0;
        ofTheNarrow += share;
    }

    spread /= max(ofTheSpread, LEAST_WEIGHT);
    narrow /= max(ofTheNarrow, LEAST_WEIGHT);
    sky /= max(ofTheNarrow, LEAST_WEIGHT);

    [loop]
    for (uint one = 0; one < AIMED_OF_A_PROBE; one++)
    {
        float cosine = max(dot(aimed[one].along(), toward), 0.0);
        float3 light = aimed[one].lit() / float(AIMED_OF_A_PROBE);

        spread += aimed[one].isOfALamp() ? float3(0.0) : light * (cosine / PI);
        narrow += light * (pow(cosine, NARROWNESS_AHEAD) * OVER_ALL_OF_THE_LOBE_AHEAD);
    }

    uint2 at = tile * TEXELS_OF_LIGHT + texel;
    float4 spreadNow = float4(spread, sound);
    float4 narrowNow = float4(narrow, sky);

    around[at] = lit.share < 1.0 ? lerp(around[at], spreadNow, lit.share) : spreadNow;
    ahead[at] = lit.share < 1.0 ? lerp(ahead[at], narrowNow, lit.share) : narrowNow;
}

void remembersHowFar(Lighting lit, uint2 tile, uint number)
{
    uint2 texel = uint2(number % TEXELS_OF_DEPTH, number / TEXELS_OF_DEPTH);
    float3 toward = alongTheTexel(texel, TEXELS_OF_DEPTH);
    float2 sum = 0.0;
    float together = 0.0;

    [loop]
    for (uint ray = 0; ray < RAYS_OF_A_PROBE; ray++)
    {
        float cosine = dot(ways[ray], toward);
        float share = cosine > 0.0 ? pow(cosine, NARROWNESS_OF_DEPTH) : 0.0;
        float cells = abs(held[ray].cells());

        sum += float2(cells, cells * cells) * share;
        together += share;
    }

    uint2 at = tile * TEXELS_OF_DEPTH + texel;

    if (lit.shareOfDepth >= 1.0)
    {
        far[at] = sum / max(together, LEAST_WEIGHT);
    }
    else if (together > LEAST_WEIGHT)
    {
        far[at] = lerp(far[at], sum / together, lit.shareOfDepth * saturate(together));
    }
}

[shader("compute")]
[numthreads(THREADS, 1, 1)]
void computeMain(uint3 group : SV_GroupID, uint thread : SV_GroupIndex)
{
    uint number = numberOf(group);
    uint count;
    uint stride;

    lighting.GetDimensions(count, stride);

    if (number >= count * PROBES_OF_A_BLOCK)
    {
        return;
    }

    if (thread == 0)
    {
        behind = 0;
        before = 0;
    }

    GroupMemoryBarrierWithGroupSync();

    Lighting lit = lighting[number / PROBES_OF_A_BLOCK];
    uint probe = number % PROBES_OF_A_BLOCK;
    uint2 tile = tileOfTheProbe(lit.slot, probe);
    uint first = number * ECHOES_OF_A_PROBE;
    Echo echo = echoes[first + thread];

    held[thread] = echo;
    ways[thread] = alongTheRay(thread, turnOfTheProbe(lit, probe));

    if (thread < AIMED_OF_A_PROBE)
    {
        aimed[thread] = echoes[first + RAYS_OF_A_PROBE + thread];
    }

    if (echo.cells() < 0.0)
    {
        InterlockedAdd(behind, 1);
    }
    else if (!echo.isOfTheSky())
    {
        InterlockedAdd(before, 1);
    }

    GroupMemoryBarrierWithGroupSync();

    float shareBehind = float(behind) / float(max(behind + before, 1));
    float sound = saturate((BEHIND_AT_MOST - shareBehind) / (BEHIND_AT_MOST - BEHIND_AT_LEAST));

    remembersTheLight(lit, tile, thread, sound);

    [loop]
    for (uint one = 0; one < TEXELS_OF_DEPTH_A_THREAD; one++)
    {
        remembersHowFar(lit, tile, thread * TEXELS_OF_DEPTH_A_THREAD + one);
    }
}

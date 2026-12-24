import shared.buffered;
import shared.fog;
import shared.scattering;
import shared.shape;
import shared.viewed;
import shared.world;
import shared.withholding;

static const float KEPT_OF_THE_PAST = 0.98;
static const uint QUADS_FOR_ONE_THAT_SAYS_WHAT_IS_SHOWN = 4;
static const uint PIXELS_OF_A_QUAD = 4;
static const uint THREADS = 32;
static const uint QUADS_ACROSS_A_CELL = PIXELS_OF_A_CELL / 2;
static const uint QUADS_OF_A_THREAD = QUADS_ACROSS_A_CELL * QUADS_ACROSS_A_CELL / THREADS;
static const uint RUNGS_OF_BOTH = 2 * RUNGS;

struct Withholding
{
    uint remembers;
};

[[vk::binding(22, 0)]] Texture2D<float4> freshBounce;
[[vk::binding(23, 0)]] Texture2D<float4> freshFog;
[[vk::binding(24, 0)]] Texture2D<float4> motion;
[[vk::binding(27, 0)]] Texture2D<float4> scatteredLight;
[[vk::binding(28, 0)]] Texture2D<float4> mirroredLight;
[[vk::binding(29, 0)]] Texture2D<float4> fogAround;
[[vk::binding(25, 0)]] StructuredBuffer<Withheld> before;
[[vk::binding(26, 0)]] RWStructuredBuffer<Withheld> now;
[[vk::push_constant]] Withholding withholding;

groupshared Withheld summed[THREADS][RUNGS_OF_BOTH];

struct Remembered
{
    Corners corners;
    float share;

    static Remembered at(uint2 cell)
    {
        uint2 middle = cell * PIXELS_OF_A_CELL + PIXELS_OF_A_CELL / 2;
        uint2 pixel = min(middle, frame.size - 1);
        float2 moved = motion[pixel].xy;
        float2 resized = float2(frame.sizeBefore) / float2(frame.size);
        float2 was = (float2(pixel) + 0.5 + moved) * resized;
        bool isSeen = withholding.remembers != 0 && all(was >= 0.0) && all(was < float2(frame.sizeBefore));
        Remembered remembered;

        remembered.corners = Corners.about((float2(middle) + moved) * resized);
        remembered.share = isSeen ? KEPT_OF_THE_PAST * frame.exposure / frame.exposureBefore : 0.0;

        return remembered;
    }

    Withheld on(uint rung)
    {
        uint2 cells = cellsOver(frame.sizeBefore);
        Withheld past = Withheld.nothing();

        if (share == 0.0)
        {
            return past;
        }

        for (uint tap = 0; tap < 4; tap++)
        {
            int2 aside = int2(tap & 1, tap >> 1);

            past.takesAPartOf(before[indexOf(corners.cell + aside, rung, cells)], corners.shareOf(aside));
        }

        return past;
    }
};

void finds(uint thread, uint firstOfTheLadder, Withheld found, float light)
{
    Rungs lit = Rungs.litBy(light);

    summed[thread][firstOfTheLadder + lit.lower].adds(found, 1.0 - lit.part);
    summed[thread][firstOfTheLadder + lit.upper].adds(found, lit.part);
}

float3 shownOn(uint2 pixel, float3 scattered, float3 mirrored)
{
    float3 through = throughPixel(float2(pixel) + 0.5 - frame.jitter);
    float3 from = -normalize(through);
    Surface surface = surfaceAt(pixel, through * away[pixel]);
    float3 shown = scattered * diffuseShareOf(surface, from);

    return surface.roughness < SMOOTH_AS_A_MIRROR ? shown : shown + mirrored * specularShareOf(surface, from);
}

void findsOnTheSurfaceAt(uint2 pixel, uint thread, float4 bounced, bool saysWhatIsShown)
{
    float3 scattered = scatteredLight[pixel].rgb;
    float3 mirrored = mirroredLight[pixel].rgb;
    Withheld found = Withheld.of(bounced);

    if (saysWhatIsShown)
    {
        found.shown = shownOn(pixel, scattered, mirrored) * float(QUADS_FOR_ONE_THAT_SAYS_WHAT_IS_SHOWN * PIXELS_OF_A_QUAD);
    }

    finds(thread, 0, found, arrivingAt(pixel, scattered, mirrored));
}

void findsInTheFogAt(uint2 quad, uint thread, bool saysWhatIsShown)
{
    float4 fogged = freshFog[quad];

    if (!saysWhatIsShown && (fogged.a <= 0.0 || fogged.a == 1.0))
    {
        return;
    }

    float3 around = fogAround[quad].rgb;
    Withheld found = fogged.a > 0.0 ? Withheld.of(fogged) : Withheld.nothing();

    if (saysWhatIsShown)
    {
        found.shown = around * float(QUADS_FOR_ONE_THAT_SAYS_WHAT_IS_SHOWN);
    }

    finds(thread, RUNGS, found, luminance(around));
}

void findsIn(uint2 quad, uint thread, bool saysWhatIsShown)
{
    uint2 first = quad * 2;
    float4 bounced[PIXELS_OF_A_QUAD];

    [unroll]
    for (uint pixel = 0; pixel < PIXELS_OF_A_QUAD; pixel++)
    {
        bounced[pixel] = freshBounce[first + uint2(pixel & 1, pixel >> 1)];
    }

    bool asks = saysWhatIsShown;

    [loop]
    for (uint pixel = 0; pixel < PIXELS_OF_A_QUAD; pixel++)
    {
        uint2 at = first + uint2(pixel & 1, pixel >> 1);

        if (all(at < frame.size) && hasItsTurn(at) && away[at] > 0.0 && (asks || bounced[pixel].a < 1.0))
        {
            findsOnTheSurfaceAt(at, thread, bounced[pixel], asks);
            asks = false;
        }
    }

    if (thereIsFog() && all(first < frame.size))
    {
        findsInTheFogAt(quad, thread, saysWhatIsShown);
    }
}

[shader("compute")]
[numthreads(THREADS, 1, 1)]
void computeMain(uint3 cell : SV_GroupID, uint thread : SV_GroupIndex)
{
    for (uint rung = 0; rung < RUNGS_OF_BOTH; rung++)
    {
        summed[thread][rung] = Withheld.nothing();
    }

    [loop]
    for (uint nth = 0; nth < QUADS_OF_A_THREAD; nth++)
    {
        bool saysWhatIsShown = (nth + frame.index / frame.turns) % QUADS_FOR_ONE_THAT_SAYS_WHAT_IS_SHOWN == 0;
        uint place = nth * THREADS + thread;
        uint2 quad = uint2(place % QUADS_ACROSS_A_CELL, place / QUADS_ACROSS_A_CELL);

        findsIn(cell.xy * QUADS_ACROSS_A_CELL + quad, thread, saysWhatIsShown);
    }

    GroupMemoryBarrierWithGroupSync();

    if (thread >= RUNGS_OF_BOTH)
    {
        return;
    }

    Remembered past = Remembered.at(cell.xy);
    Withheld sum = Withheld.nothing();

    for (uint other = 0; other < THREADS; other++)
    {
        sum.adds(summed[other][thread], 1.0);
    }

    sum.adds(past.on(thread), past.share);
    now[indexOf(int2(cell.xy), thread, cellsOver(frame.size))] = sum;
}
